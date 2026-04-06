//! Crystal — the main GPU glass rendering engine.
//!
//! Orchestrates blur, SDF generation, glass compositing, and blit operations
//! to render glass elements over a backdrop texture.

use regalia::{CornerRadii, ShapeDescriptor};

use crate::blit::BlitPipeline;
use crate::blur::KawaseBlur;
use crate::element::CrystalElement;
use crate::glass::GlassPipeline;
use crate::sdf::SdfGenerator;
use crate::raster;
use crate::types::{pack_uniforms, EllipseOptions, PolygonOptions, RectOptions, StarOptions};

/// Crystal — GPU glass rendering engine.
///
/// Create one per window/surface. Feed it a backdrop, create elements,
/// and call `render_all` each frame.
pub struct Crystal {
    device: wgpu::Device,
    queue: wgpu::Queue,
    blur: KawaseBlur,
    blit: BlitPipeline,
    blit_unorm: BlitPipeline,
    glass: GlassPipeline,
    glass_unorm: GlassPipeline,
    sdf_gen: SdfGenerator,

    // Shared textures
    backdrop_tex: Option<wgpu::Texture>,
    ping_tex: Option<wgpu::Texture>,
    pong_tex: Option<wgpu::Texture>,
    dummy_sdf: wgpu::Texture,

    // Per-element rendering textures (reused, resized to max element)
    region_tex: Option<wgpu::Texture>,
    elem_ping: Option<wgpu::Texture>,
    elem_pong: Option<wgpu::Texture>,
    elem_tex_size: (u32, u32),

    // Glass-on-glass compositing
    accum_tex: Option<wgpu::Texture>,
    offscreen_tex: Option<wgpu::Texture>,
    accum_size: (u32, u32),

    // Elements
    elements: Vec<CrystalElement>,
    next_id: u64,

    // Cursor state
    cursor_pos: [f32; 2],
    cursor_active: f32,
    cursor_target: f32,

    // Config
    target_format: wgpu::TextureFormat,
    /// Device pixel ratio (1.0 = standard, 2.0 = Retina).
    dpr: f32,
}

impl Crystal {
    /// Initialize Crystal with an existing wgpu device and queue.
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let blur_format = wgpu::TextureFormat::Rgba8Unorm;
        let blur = KawaseBlur::new(&device, blur_format);
        let blit = BlitPipeline::new(&device, target_format);
        let blit_unorm = BlitPipeline::new(&device, blur_format);
        let glass = GlassPipeline::new(&device, target_format);
        let glass_unorm = GlassPipeline::new(&device, blur_format);
        let sdf_gen = SdfGenerator::new(&device);

        // 1x1 dummy SDF texture for analytic shapes (no SDF needed)
        let dummy_sdf = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dummy_sdf"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        Self {
            device,
            queue,
            blur,
            blit,
            blit_unorm,
            glass,
            glass_unorm,
            sdf_gen,
            backdrop_tex: None,
            ping_tex: None,
            pong_tex: None,
            dummy_sdf,
            region_tex: None,
            elem_ping: None,
            elem_pong: None,
            elem_tex_size: (0, 0),
            accum_tex: None,
            offscreen_tex: None,
            accum_size: (0, 0),
            elements: Vec::new(),
            next_id: 1,
            cursor_pos: [0.0; 2],
            cursor_active: 0.0,
            cursor_target: 0.0,
            target_format,
            dpr: 1.0,
        }
    }

    /// Set the backdrop image from raw RGBA pixels.
    ///
    /// Also allocates the blur ping-pong textures at the same dimensions.
    pub fn set_backdrop(&mut self, width: u32, height: u32, rgba_data: &[u8]) {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            tex.as_image_copy(),
            rgba_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        // Blur ping-pong textures
        let blur_desc = wgpu::TextureDescriptor {
            label: Some("blur_ping"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        };
        self.ping_tex = Some(self.device.create_texture(&blur_desc));
        let mut pong_desc = blur_desc;
        pong_desc.label = Some("blur_pong");
        self.pong_tex = Some(self.device.create_texture(&pong_desc));

        self.backdrop_tex = Some(tex);
    }

    /// Create a rectangle glass element. Returns the element ID.
    pub fn rect(&mut self, opts: RectOptions) -> u64 {
        let radii =
            opts.corner_radii
                .unwrap_or_else(|| CornerRadii::uniform(opts.corner_radius as f64));
        let shape = ShapeDescriptor::RoundedRect {
            corner_radii: radii,
            smoothing: opts.smoothing as f64,
        };
        let id = self.next_id;
        self.next_id += 1;
        self.elements
            .push(CrystalElement::new(id, opts.width, opts.height, shape, opts.style));
        id
    }

    /// Create an ellipse glass element. Returns the element ID.
    pub fn ellipse(&mut self, opts: EllipseOptions) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.elements.push(CrystalElement::new(
            id,
            opts.width,
            opts.height,
            ShapeDescriptor::Ellipse,
            opts.style,
        ));
        id
    }

    /// Create a polygon glass element. Returns the element ID.
    pub fn polygon(&mut self, opts: PolygonOptions) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let shape = ShapeDescriptor::Polygon {
            sides: opts.sides,
            corner_radius: opts.corner_radius as f64,
        };
        self.elements
            .push(CrystalElement::new(id, opts.width, opts.height, shape, opts.style));
        id
    }

    /// Create a star glass element. Returns the element ID.
    pub fn star(&mut self, opts: StarOptions) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let shape = ShapeDescriptor::Star {
            points: opts.points,
            inner_radius: opts.inner_radius as f64,
            outer_radius: opts.outer_radius as f64,
            corner_radius: opts.corner_radius as f64,
            inner_corner_radius: opts.inner_corner_radius as f64,
        };
        self.elements
            .push(CrystalElement::new(id, opts.width, opts.height, shape, opts.style));
        id
    }

    /// Create a glass text element. Rasterizes text to an alpha mask, generates
    /// JFA SDF, and creates an element with the text shape.
    ///
    /// Returns the element ID. The element dimensions match the rasterized text.
    pub fn text(
        &mut self,
        text: &str,
        font_data: &[u8],
        font_size: f32,
        style: regalia::FacetStyle,
    ) -> u64 {
        let (w, h, rgba) = raster::rasterize_text(text, font_data, font_size);
        self.create_sdf_element(w, h, &rgba, style)
    }

    /// Create a glass SVG element. Rasterizes SVG to an alpha mask, generates
    /// JFA SDF, and creates an element with the SVG shape.
    ///
    /// Returns the element ID.
    pub fn svg(
        &mut self,
        svg_data: &str,
        width: u32,
        height: u32,
        style: regalia::FacetStyle,
    ) -> u64 {
        let (w, h, rgba) = raster::rasterize_svg(svg_data, width, height);
        self.create_sdf_element(w, h, &rgba, style)
    }

    /// Internal: create an element from an RGBA alpha mask via JFA SDF.
    fn create_sdf_element(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        style: regalia::FacetStyle,
    ) -> u64 {
        // Upload alpha mask as texture
        let mask_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("alpha_mask"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            mask_tex.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );

        // Generate SDF via JFA
        let sdf_tex = self.sdf_gen.generate(&self.device, &self.queue, &mask_tex, width, height);

        // Create element with SDF shape
        let id = self.next_id;
        self.next_id += 1;
        let shape = ShapeDescriptor::RoundedRect {
            corner_radii: CornerRadii::uniform(0.0),
            smoothing: 0.0,
        };
        let mut element = CrystalElement::new(id, width as f32, height as f32, shape, style);
        element.sdf_texture = Some(sdf_tex);
        self.elements.push(element);
        id
    }

    /// Get a mutable reference to an element by ID.
    pub fn element_mut(&mut self, id: u64) -> Option<&mut CrystalElement> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    /// Get an immutable reference to an element by ID.
    pub fn element(&self, id: u64) -> Option<&CrystalElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    /// Remove an element by ID.
    pub fn remove_element(&mut self, id: u64) -> bool {
        let before = self.elements.len();
        self.elements.retain(|e| e.id != id);
        self.elements.len() < before
    }

    /// Set the device pixel ratio (e.g. 2.0 for Retina). Default 1.0.
    /// Call this once after init or when the window moves between displays.
    pub fn set_dpr(&mut self, dpr: f32) {
        self.dpr = dpr.max(1.0);
    }

    /// Get the current device pixel ratio.
    pub fn dpr(&self) -> f32 {
        self.dpr
    }

    /// Update cursor position.
    pub fn set_cursor(&mut self, x: f32, y: f32, active: bool) {
        self.cursor_pos = [x, y];
        self.cursor_target = if active { 1.0 } else { 0.0 };
    }

    /// Tick cursor easing. Call once per frame (in present_scene or manually).
    fn tick_cursor(&mut self) {
        let diff = self.cursor_target - self.cursor_active;
        let rate = if diff > 0.0 { 0.18 } else { 0.08 };
        self.cursor_active += diff * rate;
        if (self.cursor_target - self.cursor_active).abs() < 0.005 {
            self.cursor_active = self.cursor_target;
        }
    }

    /// Generate an SDF texture from an alpha mask and attach it to an element.
    ///
    /// Use this for text, SVG paths, or any custom shape that needs a JFA SDF.
    pub fn set_element_sdf(
        &mut self,
        element_id: u64,
        alpha_mask: &wgpu::Texture,
        width: u32,
        height: u32,
    ) {
        let sdf_tex = self.sdf_gen.generate(&self.device, &self.queue, alpha_mask, width, height);
        if let Some(el) = self.element_mut(element_id) {
            el.sdf_texture = Some(sdf_tex);
        }
    }

    /// Render a single element to the given target texture view.
    ///
    /// Pipeline: backdrop crop -> blur -> glass composite.
    pub fn render_element(&self, element: &CrystalElement, target: &wgpu::TextureView) {
        let backdrop = match &self.backdrop_tex {
            Some(t) => t,
            None => return,
        };
        let ping = match &self.ping_tex {
            Some(t) => t,
            None => return,
        };
        let pong = match &self.pong_tex {
            Some(t) => t,
            None => return,
        };

        let backdrop_view = backdrop.create_view(&Default::default());
        let bd_size = backdrop.size();

        // Step 1: Blur the backdrop
        let blurred = self.blur.blur(
            &self.device,
            &self.queue,
            &backdrop_view,
            ping,
            pong,
            bd_size.width,
            bd_size.height,
            element.style.frost as f32,
        );

        let blurred_view = if blurred {
            if KawaseBlur::result_is_ping(element.style.frost as f32) {
                ping.create_view(&Default::default())
            } else {
                pong.create_view(&Default::default())
            }
        } else {
            backdrop_view
        };

        // Step 2: Glass composite
        let uniforms = pack_uniforms(
            &element.style,
            &element.shape,
            element.width,
            element.height,
            self.cursor_pos,
            self.cursor_active,
            element.center(),
            element.dome_smoothing,
            element.dome_scale,
            element.sdf_texture.is_some(),
        );

        let mask_view = match &element.sdf_texture {
            Some(tex) => tex.create_view(&Default::default()),
            None => self.dummy_sdf.create_view(&Default::default()),
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("glass_render"),
            });

        self.glass.render(
            &self.device,
            &mut encoder,
            &blurred_view,
            &mask_view,
            target,
            &uniforms,
        );

        self.queue.submit(std::iter::once(encoder.finish()));
    }

    /// Render all elements to the given target, sorted by z-order.
    pub fn render_all(&self, target: &wgpu::TextureView) {
        let mut sorted: Vec<&CrystalElement> = self.elements.iter().collect();
        sorted.sort_by_key(|e| e.z_order);

        for element in sorted {
            self.render_element(element, target);
        }
    }

    /// Ensure per-element textures are exactly (w, h). Recreates if size changed.
    fn ensure_elem_textures(&mut self, w: u32, h: u32) {
        if self.elem_tex_size.0 == w && self.elem_tex_size.1 == h {
            return;
        }
        let tw = w;
        let th = h;

        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let make = |label: &str| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage,
                view_formats: &[],
            })
        };

        self.region_tex = Some(make("elem_region"));
        self.elem_ping = Some(make("elem_ping"));
        self.elem_pong = Some(make("elem_pong"));
        self.elem_tex_size = (tw, th);
    }

    /// Ensure accumulation + offscreen textures match surface size.
    fn ensure_accum_textures(&mut self, w: u32, h: u32) {
        if self.accum_size.0 == w && self.accum_size.1 == h {
            return;
        }
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let make = |label: &str| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage,
                view_formats: &[],
            })
        };
        self.accum_tex = Some(make("accum"));
        self.offscreen_tex = Some(make("offscreen"));
        self.accum_size = (w, h);
    }

    /// Present the full scene: backdrop + all glass elements composited onto
    /// the given surface texture view.
    ///
    /// For each element:
    /// 1. Crop the backdrop region behind the element
    /// 2. Blur the cropped region
    /// 3. Glass composite using the blurred region (UVs match element bounds)
    /// 4. Render at the element's position on the surface
    pub fn present_scene(&mut self, surface_view: &wgpu::TextureView, surface_width: u32, surface_height: u32) {
        if self.backdrop_tex.is_none() {
            return;
        }

        self.tick_cursor();
        self.ensure_accum_textures(surface_width, surface_height);

        let backdrop_view = self.backdrop_tex.as_ref().unwrap().create_view(&Default::default());
        let accum_view = self.accum_tex.as_ref().unwrap().create_view(&Default::default());

        let surf_w = surface_width as f32;
        let surf_h = surface_height as f32;

        // Step 1: Blit backdrop → accumulation texture
        {
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("init_accum"),
            });
            self.blit_unorm.blit_clear(
                &self.device, &mut encoder, &backdrop_view, &accum_view,
                [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0],
            );
            self.queue.submit(std::iter::once(encoder.finish()));
        }

        // Step 2: For each element (back to front), composite glass onto accumulation
        let mut sorted_indices: Vec<usize> = (0..self.elements.len()).collect();
        sorted_indices.sort_by_key(|&i| self.elements[i].z_order);

        for idx in sorted_indices {
            let ew = self.elements[idx].width.max(1.0) as u32;
            let eh = self.elements[idx].height.max(1.0) as u32;
            self.ensure_elem_textures(ew, eh);

            let element = &self.elements[idx];
            let src_u = element.x / surf_w;
            let src_v = element.y / surf_h;
            let src_uw = element.width / surf_w;
            let src_vh = element.height / surf_h;

            // a. Crop accumulation (backdrop + previous glass) at element position → region_tex
            //    Textures are exactly element-sized, so dst fills the full texture (0,0,1,1)
            {
                let region_view = self.region_tex.as_ref().unwrap().create_view(&Default::default());
                let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("crop_accum"),
                });
                self.blit_unorm.blit_clear(
                    &self.device, &mut encoder,
                    &accum_view, &region_view,
                    [src_u, src_v, src_uw, src_vh],
                    [0.0, 0.0, 1.0, 1.0],
                );
                self.queue.submit(std::iter::once(encoder.finish()));
            }

            // b. Blur the cropped region
            let region_view = self.region_tex.as_ref().unwrap().create_view(&Default::default());
            let blurred = self.blur.blur(
                &self.device, &self.queue,
                &region_view,
                self.elem_ping.as_ref().unwrap(),
                self.elem_pong.as_ref().unwrap(),
                ew, eh,
                element.style.frost as f32,
            );

            let blurred_view = if blurred {
                if KawaseBlur::result_is_ping(element.style.frost as f32) {
                    self.elem_ping.as_ref().unwrap().create_view(&Default::default())
                } else {
                    self.elem_pong.as_ref().unwrap().create_view(&Default::default())
                }
            } else {
                region_view
            };

            // c. Render glass directly onto accumulation at element position.
            //    The glass pipeline has premultiplied alpha blending, so it
            //    composites correctly over the existing accumulation content.
            //    The viewport restricts rendering to the element's bounds.
            let uniforms = pack_uniforms(
                &element.style, &element.shape,
                element.width, element.height,
                self.cursor_pos, self.cursor_active, element.center(),
                element.dome_smoothing, element.dome_scale,
                element.sdf_texture.is_some(),
            );
            let mask_view = match &element.sdf_texture {
                Some(tex) => tex.create_view(&Default::default()),
                None => self.dummy_sdf.create_view(&Default::default()),
            };
            {
                let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("glass_to_accum"),
                });
                self.glass_unorm.render_at(
                    &self.device, &mut encoder,
                    &blurred_view, &mask_view, &accum_view, &uniforms,
                    element.x, element.y, element.width, element.height,
                );
                self.queue.submit(std::iter::once(encoder.finish()));
            }
        }

        // Step 3: Blit final accumulation → surface
        {
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("present_final"),
            });
            self.blit.blit_clear(
                &self.device, &mut encoder,
                &accum_view, surface_view,
                [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0],
            );
            self.queue.submit(std::iter::once(encoder.finish()));
        }
    }

    /// Get all elements as a slice.
    pub fn elements(&self) -> &[CrystalElement] {
        &self.elements
    }

    /// Get all elements mutably.
    pub fn elements_mut(&mut self) -> &mut Vec<CrystalElement> {
        &mut self.elements
    }

    /// Number of elements in the scene.
    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    /// Access the wgpu device.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Access the wgpu queue.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Access the SDF generator (for advanced use).
    pub fn sdf_generator(&self) -> &SdfGenerator {
        &self.sdf_gen
    }

    /// Access the blit pipeline (for advanced compositing).
    pub fn blit_pipeline(&self) -> &BlitPipeline {
        &self.blit
    }

    /// The texture format this Crystal instance renders to.
    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }
}
