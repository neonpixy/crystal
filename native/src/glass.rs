//! Glass composite render pipeline.
//!
//! Takes a blurred backdrop + SDF mask and produces the final glass effect:
//! refraction, chromatic aberration, frost shimmer, rim lighting, dome
//! highlights, resonance, and tint.

use wgpu;
use wgpu::util::DeviceExt;

use crate::types::GlassUniforms;

/// Glass composite pipeline. Renders a single glass element.
pub struct GlassPipeline {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
}

impl GlassPipeline {
    /// Create the glass composite pipeline for a given target format.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glass_composite"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/glass-composite.wgsl").into(),
            ),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("glass_bgl"),
                entries: &[
                    // @binding(0): blurred backdrop texture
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
                    // @binding(1): sampler
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // @binding(2): GlassUniforms
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // @binding(3): SDF mask texture
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_glass"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_glass_composite"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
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
            label: Some("glass_sampler"),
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

    /// Render a glass element, clearing the target first.
    ///
    /// - `blurred_bg`: the blurred backdrop (from `KawaseBlur`)
    /// - `mask_tex`: SDF mask (from `SdfGenerator`) or a dummy 1x1 for analytic shapes
    /// - `target`: the render target texture view
    /// - `uniforms`: packed `GlassUniforms` from `pack_uniforms`
    pub fn render(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        blurred_bg: &wgpu::TextureView,
        mask_tex: &wgpu::TextureView,
        target: &wgpu::TextureView,
        uniforms: &GlassUniforms,
    ) {
        self.render_inner(
            device,
            encoder,
            blurred_bg,
            mask_tex,
            target,
            uniforms,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            None,
        );
    }

    /// Render a glass element over existing target content (no clear).
    ///
    /// Uses premultiplied alpha blending to composite the glass on top of
    /// whatever is already on the target. Use this when compositing multiple
    /// glass elements onto a shared surface.
    pub fn render_over(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        blurred_bg: &wgpu::TextureView,
        mask_tex: &wgpu::TextureView,
        target: &wgpu::TextureView,
        uniforms: &GlassUniforms,
    ) {
        self.render_inner(
            device,
            encoder,
            blurred_bg,
            mask_tex,
            target,
            uniforms,
            wgpu::LoadOp::Load,
            None,
        );
    }

    /// Render a glass element at a specific position on the target surface.
    ///
    /// The viewport restricts rendering to the element's bounds. Use this
    /// when compositing multiple elements onto a shared surface.
    pub fn render_at(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        blurred_bg: &wgpu::TextureView,
        mask_tex: &wgpu::TextureView,
        target: &wgpu::TextureView,
        uniforms: &GlassUniforms,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) {
        self.render_inner(
            device,
            encoder,
            blurred_bg,
            mask_tex,
            target,
            uniforms,
            wgpu::LoadOp::Load,
            Some((x, y, width, height)),
        );
    }

    fn render_inner(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        blurred_bg: &wgpu::TextureView,
        mask_tex: &wgpu::TextureView,
        target: &wgpu::TextureView,
        uniforms: &GlassUniforms,
        load_op: wgpu::LoadOp<wgpu::Color>,
        viewport: Option<(f32, f32, f32, f32)>,
    ) {
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("glass_uniforms"),
            contents: bytemuck::bytes_of(uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass_bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(blurred_bg),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(mask_tex),
                },
            ],
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("glass_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: load_op,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
        if let Some((x, y, w, h)) = viewport {
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
