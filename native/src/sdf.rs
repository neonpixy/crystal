//! JFA (Jump Flooding Algorithm) compute pipeline for SDF generation.
//!
//! Generates signed distance field textures from alpha masks (text, SVG, paths).
//! Three compute passes: seed -> flood (iterative) -> distance extraction.

use wgpu;
use wgpu::util::DeviceExt;

use crate::types::JfaUniforms;

/// SDF generator using the Jump Flooding Algorithm.
pub struct SdfGenerator {
    seed_pipeline: wgpu::ComputePipeline,
    flood_pipeline: wgpu::ComputePipeline,
    distance_pipeline: wgpu::ComputePipeline,
    seed_bgl: wgpu::BindGroupLayout,
    flood_bgl: wgpu::BindGroupLayout,
    distance_bgl: wgpu::BindGroupLayout,
}

impl SdfGenerator {
    /// Create the JFA compute pipelines.
    pub fn new(device: &wgpu::Device) -> Self {
        let seed_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jfa_seed"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/jfa-seed.wgsl").into()),
        });
        let flood_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jfa_flood"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/jfa-flood.wgsl").into()),
        });
        let distance_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("jfa_distance"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/jfa-distance.wgsl").into(),
            ),
        });

        // Seed: alpha_mask (texture) + seed_out (storage texture)
        let seed_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jfa_seed_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        // Flood: seed_in (texture) + seed_out (storage) + uniforms
        let flood_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jfa_flood_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Distance: seed_tex (texture) + sdf_out (storage)
        let distance_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("jfa_distance_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        let seed_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jfa_seed_layout"),
            bind_group_layouts: &[&seed_bgl],
            push_constant_ranges: &[],
        });
        let flood_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jfa_flood_layout"),
            bind_group_layouts: &[&flood_bgl],
            push_constant_ranges: &[],
        });
        let distance_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("jfa_distance_layout"),
            bind_group_layouts: &[&distance_bgl],
            push_constant_ranges: &[],
        });

        let seed_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("jfa_seed_pipeline"),
            layout: Some(&seed_layout),
            module: &seed_shader,
            entry_point: Some("cs_jfa_seed"),
            compilation_options: Default::default(),
            cache: None,
        });
        let flood_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("jfa_flood_pipeline"),
            layout: Some(&flood_layout),
            module: &flood_shader,
            entry_point: Some("cs_jfa_flood"),
            compilation_options: Default::default(),
            cache: None,
        });
        let distance_pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("jfa_distance_pipeline"),
                layout: Some(&distance_layout),
                module: &distance_shader,
                entry_point: Some("cs_jfa_distance"),
                compilation_options: Default::default(),
                cache: None,
            });

        Self {
            seed_pipeline,
            flood_pipeline,
            distance_pipeline,
            seed_bgl,
            flood_bgl,
            distance_bgl,
        }
    }

    /// Generate an SDF texture from an alpha mask.
    ///
    /// The alpha mask should be an `Rgba8Unorm` texture where `.a >= 0.5`
    /// means "inside". Returns an `Rgba16Float` texture with:
    /// - `.r` = signed distance (negative inside, positive outside)
    /// - `.a` = height field (dome, 0 at boundary, peaks at center)
    pub fn generate(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        alpha_mask: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> wgpu::Texture {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
        let format = wgpu::TextureFormat::Rgba16Float;

        let seed_a = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jfa_seed_a"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let seed_b = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jfa_seed_b"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let sdf_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jfa_sdf"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });

        let mask_view = alpha_mask.create_view(&Default::default());
        let seed_a_view = seed_a.create_view(&Default::default());
        let seed_b_view = seed_b.create_view(&Default::default());
        let sdf_view = sdf_tex.create_view(&Default::default());

        // Pass 1: Seed — identify boundary pixels
        {
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("jfa_seed_bg"),
                layout: &self.seed_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&mask_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&seed_a_view),
                    },
                ],
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.seed_pipeline);
                pass.set_bind_group(0, &bg, &[]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
            queue.submit(std::iter::once(encoder.finish()));
        }

        // Pass 2: Flood — iterative nearest-boundary propagation
        let max_dim = width.max(height);
        let num_passes = (max_dim as f32).log2().ceil() as u32;
        let mut read_a = true;

        for i in 0..num_passes {
            let step_size = (max_dim / (1 << (i + 1))).max(1) as i32;
            let uniforms = JfaUniforms {
                step_size,
                _pad: [0; 3],
            };
            let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("jfa_flood_uniform_{i}")),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });

            let (in_view, out_view) = if read_a {
                (&seed_a_view, &seed_b_view)
            } else {
                (&seed_b_view, &seed_a_view)
            };

            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("jfa_flood_bg_{i}")),
                layout: &self.flood_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(in_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(out_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform_buf.as_entire_binding(),
                    },
                ],
            });

            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.flood_pipeline);
                pass.set_bind_group(0, &bg, &[]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
            queue.submit(std::iter::once(encoder.finish()));
            read_a = !read_a;
        }

        // Pass 3: Distance extraction
        {
            let final_seed_view = if read_a {
                &seed_a_view
            } else {
                &seed_b_view
            };
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("jfa_distance_bg"),
                layout: &self.distance_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(final_seed_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&sdf_view),
                    },
                ],
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.distance_pipeline);
                pass.set_bind_group(0, &bg, &[]);
                pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
            }
            queue.submit(std::iter::once(encoder.finish()));
        }

        sdf_tex
    }
}
