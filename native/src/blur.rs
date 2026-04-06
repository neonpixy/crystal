//! Kawase multi-pass blur using wgpu.
//!
//! Manages ping-pong textures and executes progressive blur passes.
//! Each pass samples center + 4 diagonal offsets, averaging 5 points.
//! 4-14 passes approximate large Gaussian blurs at a fraction of the cost.

use wgpu;
use wgpu::util::DeviceExt;

use crate::types::{frost_to_blur_radius, kawase_pass_offsets, KawaseUniforms};

/// Kawase blur pipeline. Reusable across frames and elements.
pub struct KawaseBlur {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
}

impl KawaseBlur {
    /// Create the blur pipeline for a given texture format.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kawase_blur"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/kawase-blur.wgsl").into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("kawase_blur_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kawase_blur_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kawase_blur_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_kawase_blur"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kawase_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            pipeline,
            sampler,
            bind_group_layout,
        }
    }

    /// Execute Kawase blur on a source texture.
    ///
    /// Uses ping-pong between two provided textures. Returns `true` if
    /// any blur passes were executed, `false` if frost was too low.
    #[allow(clippy::too_many_arguments)]
    pub fn blur(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &wgpu::TextureView,
        ping: &wgpu::Texture,
        pong: &wgpu::Texture,
        width: u32,
        height: u32,
        frost: f32,
    ) -> bool {
        let radius = frost_to_blur_radius(frost);
        let offsets = kawase_pass_offsets(radius);
        if offsets.is_empty() {
            return false;
        }

        let texel_size = [1.0 / width as f32, 1.0 / height as f32];
        let ping_view = ping.create_view(&Default::default());
        let pong_view = pong.create_view(&Default::default());

        let mut read_from_source = true;

        for (i, &offset) in offsets.iter().enumerate() {
            let uniforms = KawaseUniforms {
                texel_size,
                offset,
                _pad: 0.0,
            };
            let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("kawase_uniform_{i}")),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });

            let input_view = if read_from_source {
                source
            } else if i % 2 == 1 {
                &ping_view
            } else {
                &pong_view
            };

            let output_view = if i % 2 == 0 { &ping_view } else { &pong_view };

            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("kawase_bg_{i}")),
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(input_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });

            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some(&format!("kawase_enc_{i}")),
                });

            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&format!("kawase_pass_{i}")),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: output_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &bind_group, &[]);
                pass.draw(0..3, 0..1);
            }

            queue.submit(std::iter::once(encoder.finish()));
            read_from_source = false;
        }

        true
    }

    /// Returns whether the final result is in the ping texture (vs pong)
    /// based on pass count. Odd number of passes = result in ping.
    pub fn result_is_ping(frost: f32) -> bool {
        let radius = frost_to_blur_radius(frost);
        let offsets = kawase_pass_offsets(radius);
        offsets.len() % 2 == 1
    }
}
