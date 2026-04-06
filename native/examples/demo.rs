//! Crystal glass demo — matches the TypeScript Crystal demo.
//!
//! Features: 4 glass shapes, dragging, cursor-aware lighting, egui control panel.
//! Run with: `cargo run --example demo`

use std::sync::Arc;

use crystal::types::{EllipseOptions, PolygonOptions, RectOptions, StarOptions};
use regalia::{Ember, FacetStyle};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

const BACKDROP_PATH: &str = "assets/backdrop.png";

fn main() {
    env_logger::init();
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::default();
    event_loop.run_app(&mut app).expect("event loop error");
}

// ── Controls state ──────────────────────────────────────────────────────

struct Controls {
    frost: f32,
    refraction: f32,
    dispersion: f32,
    splay: f32,
    depth: f32,
    light_intensity: f32,
    light_rotation: f32,
    light_banding: f32,
    edge_width: f32,
    dome_smoothing: f32,
    dome_scale: f32,
    resonance: bool,
    tint_color: [f32; 3],
    tint_opacity: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            frost: 0.5,
            refraction: 0.35,
            dispersion: 0.15,
            splay: 0.0,
            depth: 0.0,
            light_intensity: 0.6,
            light_rotation: 0.6,
            light_banding: 0.5,
            edge_width: 0.05,
            dome_smoothing: 5.0,
            dome_scale: 0.05,
            resonance: false,
            tint_color: [0.545, 0.361, 0.965], // #8b5cf6
            tint_opacity: 0.0,
        }
    }
}

impl Controls {
    fn to_style(&self) -> FacetStyle {
        let mut s = FacetStyle::regular();
        s.frost = self.frost as f64;
        s.refraction = self.refraction as f64;
        s.dispersion = self.dispersion as f64;
        s.splay = self.splay as f64;
        s.depth = self.depth as f64;
        s.light_intensity = self.light_intensity as f64;
        s.light_rotation = self.light_rotation as f64;
        s.light_banding = self.light_banding as f64;
        s.edge_width = self.edge_width as f64;
        s.resonance = self.resonance;
        if self.tint_opacity > 0.001 {
            s.tint = Some(Ember::new(
                self.tint_color[0] as f64,
                self.tint_color[1] as f64,
                self.tint_color[2] as f64,
                1.0,
            ));
            s.tint_opacity = self.tint_opacity as f64;
        } else {
            s.tint = None;
            s.tint_opacity = 0.0;
        }
        s
    }
}

// ── Drag state ──────────────────────────────────────────────────────────

struct DragState {
    element_id: u64,
    start_cursor: [f32; 2],
    start_pos: [f32; 2],
}

// ── GPU state ───────────────────────────────────────────────────────────

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    crystal: crystal::Crystal,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    controls: Controls,
    drag: Option<DragState>,
    cursor_pos: [f32; 2],
    element_ids: Vec<u64>,
}

#[derive(Default)]
struct App {
    gpu: Option<GpuState>,
}

impl App {
    fn init_gpu(&mut self, event_loop: &ActiveEventLoop, window: Arc<Window>) {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window.clone())
            .expect("failed to create surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("no suitable GPU adapter found");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("crystal_demo"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            },
        ))
        .expect("failed to create device");

        let surface_caps = surface.get_capabilities(&adapter);
        // Prefer non-sRGB format to match TypeScript WebGPU behavior.
        // The glass shader does all color math in linear space.
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| !f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        // egui setup
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            surface_format,
            egui_wgpu::RendererOptions::default(),
        );

        // Crystal
        let mut crystal = crystal::Crystal::new(device, queue, surface_format);
        crystal.set_dpr(window.scale_factor() as f32);

        // Load backdrop
        let img = image::open(BACKDROP_PATH)
            .expect("failed to load backdrop image")
            .to_rgba8();
        let (img_w, img_h) = img.dimensions();
        crystal.set_backdrop(img_w, img_h, &img);

        // Create shapes — physical pixel coordinates (winit inner_size is physical on macOS)
        let win_w = width as f32;
        let win_h = height as f32;
        let element_ids = create_elements(&mut crystal, win_w, win_h);

        self.gpu = Some(GpuState {
            window,
            surface,
            surface_config,
            crystal,
            egui_ctx,
            egui_state,
            egui_renderer,
            controls: Controls::default(),
            drag: None,
            cursor_pos: [0.0; 2],
            element_ids,
        });
    }
}

const PINWHEEL_SVG: &str = r#"<?xml version="1.0" encoding="UTF-8"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs><style>.a{fill:#fd0100}.b{fill:#00df4f}.c{fill:#02aefd}.d{fill:#ce01fd}.e{fill:#fff}.f{fill:#fd8402}.g{fill:#f0bc04}</style></defs><path class="f" d="M336.62,144.64c26.37,0,50.6,9.26,69.7,24.64,3.22,20.78.47,41.83-8.04,61.34-39.46-42.25-101.93-56.19-156.06-33.4,19.69-31.51,54.59-52.58,94.41-52.58Z"/><path class="g" d="M300.34,214.72c46.68,35.56,65.75,96.62,48.8,151.88,21.5-2.42,41.15-10.98,57.18-23.89,3.88-24.99-.79-50.34-13.6-72.53-19.84-34.37-55.38-54.05-92.38-55.46Z"/><path class="a" d="M188.72,214.96c2.24,8.34,5.47,16.23,9.44,23.67,7.29-58.34,50.63-105.53,107-118.58-12.88-17.4-30.16-30.11-49.39-37.51-22.76,8.87-42.79,25.18-55.93,47.93-14.87,25.76-18.83,55.76-11.12,84.5Z"/><path class="b" d="M312.17,381.35c19.86-34.42,19.11-75.08,1.77-107.85-7.34,58.35-50.75,105.53-107.19,118.5,12.79,17.33,29.94,30.03,49.03,37.47,22.95-8.83,43.15-25.22,56.38-48.12Z"/><path class="d" d="M186.9,293.89c8.38,2.24,16.87,3.38,25.33,3.66-24.82-18.65-42.69-44.8-50.85-75.26-3.23-12.03-4.82-24.25-4.82-36.38,0-13.72,2.11-27.33,6.15-40.48-21.44,2.47-41.03,11.03-57.01,23.93-3.91,25.01.75,50.41,13.59,72.64,14.88,25.76,38.89,44.19,67.62,51.89Z"/><path class="c" d="M269.78,314.98c-28.46,12.03-59.88,14.37-90.2,6.25-25.72-6.89-48.32-20.73-65.99-39.78-8.4,19.31-11.14,40.37-7.89,61.19,19.11,15.43,43.38,24.72,69.8,24.72,39.73,0,74.57-20.98,94.28-52.38Z"/><path class="e" d="M255.95,287.78c-5.79,0-11.14-1.67-15.82-4.38l.04-.07c-1.24-.71-2.37-1.55-3.58-2.3-7.5-5.82-12.43-14.82-12.43-25.03h.22c0-1.49.17-2.94.22-4.41,1.39-9.85,7.25-18.19,15.52-22.99l.04.07c1.44-.83,2.94-1.49,4.41-2.25,3.54-1.37,7.36-2.2,11.37-2.2,6.46,0,12.46,1.96,17.48,5.29.15.09.29.19.44.28,8.36,5.73,13.86,15.34,13.86,26.22,0,17.52-14.26,31.78-31.78,31.78Z"/></svg>"#;

/// Create elements matching the TS demo: text + pinwheel on top, 4 shapes below.
fn create_elements(crystal: &mut crystal::Crystal, win_w: f32, win_h: f32) -> Vec<u64> {
    let mut ids = Vec::new();

    // Load system font for text
    let font_data = include_bytes!("/System/Library/Fonts/SFNS.ttf");

    // ── Top row: "Omninet" glass text + pinwheel SVG ────────────────────

    let title_id = crystal.text("Omninet", font_data, 240.0, FacetStyle::regular());
    ids.push(title_id);

    let pinwheel_id = crystal.svg(PINWHEEL_SVG, 440, 440, FacetStyle::regular());
    ids.push(pinwheel_id);

    // Position top row centered
    {
        let title_w = crystal.element(title_id).unwrap().width;
        let title_h = crystal.element(title_id).unwrap().height;
        let pin_w = crystal.element(pinwheel_id).unwrap().width;
        let pin_h = crystal.element(pinwheel_id).unwrap().height;
        let top_total = title_w + 30.0 + pin_w;
        let top_x = (win_w - top_total) / 2.0;
        let top_y = win_h * 0.12;

        if let Some(el) = crystal.element_mut(title_id) {
            el.set_position(top_x, top_y);
            el.z_order = 10;
        }
        if let Some(el) = crystal.element_mut(pinwheel_id) {
            el.set_position(top_x + title_w + 30.0, top_y - (pin_h - title_h) / 2.0);
            el.z_order = 11;
        }
    }

    // ── Bottom row: rect, circle, hexagon, star ─────────────────────────
    let gap = 40.0;
    let cy = win_h * 0.45;

    // 1. Rounded rect
    let id = crystal.rect(RectOptions {
        width: 480.0,
        height: 360.0,
        corner_radius: 48.0,
        style: FacetStyle::regular(),
        ..Default::default()
    });
    ids.push(id);

    // 2. Circle
    let id = crystal.ellipse(EllipseOptions {
        width: 360.0,
        height: 360.0,
        style: FacetStyle::regular(),
    });
    ids.push(id);

    // 3. Hexagon
    let id = crystal.polygon(PolygonOptions {
        width: 390.0,
        height: 390.0,
        sides: 6,
        corner_radius: 0.0,
        style: FacetStyle::regular(),
    });
    ids.push(id);

    // 4. Star
    let id = crystal.star(StarOptions {
        width: 390.0,
        height: 390.0,
        points: 5,
        inner_radius: 0.42,
        outer_radius: 1.0,
        style: FacetStyle::regular(),
        ..Default::default()
    });
    ids.push(id);

    // Position in a centered row
    let total_w: f32 = ids.iter().map(|id| crystal.element(*id).unwrap().width).sum::<f32>()
        + gap * (ids.len() - 1) as f32;
    let mut cx = (win_w - total_w) / 2.0;
    for (i, &eid) in ids.iter().enumerate() {
        if let Some(el) = crystal.element_mut(eid) {
            el.set_position(cx, cy);
            el.z_order = i as u32;
            cx += el.width + gap;
        }
    }

    ids
}

/// Hit-test: find which element is under the cursor (top-most first).
fn hit_test(crystal: &crystal::Crystal, x: f32, y: f32) -> Option<u64> {
    let mut hits: Vec<_> = crystal
        .elements()
        .iter()
        .filter(|el| {
            x >= el.x && x <= el.x + el.width && y >= el.y && y <= el.y + el.height
        })
        .collect();
    hits.sort_by(|a, b| b.z_order.cmp(&a.z_order));
    hits.first().map(|el| el.id)
}

/// Build the egui control panel.
fn build_ui(ctx: &egui::Context, controls: &mut Controls) -> bool {
    let mut changed = false;

    egui::TopBottomPanel::bottom("controls")
        .frame(egui::Frame::new().fill(egui::Color32::from_rgba_unmultiplied(0, 0, 0, 180)))
        .show(ctx, |ui| {
            ui.spacing_mut().slider_width = 80.0;
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 4.0);
            ui.visuals_mut().widgets.inactive.fg_stroke.color = egui::Color32::from_gray(200);

            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::Slider::new(&mut controls.frost, 0.0..=1.0).text("Frost")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.refraction, 0.0..=1.0).text("Refraction")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.dispersion, 0.0..=1.0).text("Dispersion")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.splay, 0.0..=1.0).text("Splay")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.depth, 0.0..=1.0).text("Depth")).changed();
            });
            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::Slider::new(&mut controls.light_intensity, 0.0..=1.0).text("Light Int.")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.light_rotation, 0.0..=1.0).text("Light Angle")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.light_banding, 0.0..=1.0).text("Light Band")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.edge_width, 0.0..=1.0).text("Edge Width")).changed();
            });
            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::Slider::new(&mut controls.dome_smoothing, 1.0..=20.0).text("Dome Smooth")).changed();
                changed |= ui.add(egui::Slider::new(&mut controls.dome_scale, 0.0..=0.10).text("Dome Scale")).changed();
                changed |= ui.checkbox(&mut controls.resonance, "Resonance").changed();
                changed |= ui.add(egui::Slider::new(&mut controls.tint_opacity, 0.0..=1.0).text("Tint")).changed();
                changed |= ui.color_edit_button_rgb(&mut controls.tint_color).changed();
            });
        });

    changed
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Crystal Glass Demo")
            .with_inner_size(winit::dpi::LogicalSize::new(1600u32, 1000u32));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );
        self.init_gpu(event_loop, window);
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = &mut self.gpu else { return };

        // Let egui handle the event first
        let _egui_response = gpu.egui_state.on_window_event(&gpu.window, &event);
        let egui_wants_pointer = gpu.egui_ctx.wants_pointer_input();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::Resized(new_size) => {
                let w = new_size.width.max(1);
                let h = new_size.height.max(1);
                gpu.surface_config.width = w;
                gpu.surface_config.height = h;
                gpu.surface
                    .configure(gpu.crystal.device(), &gpu.surface_config);
            }

            WindowEvent::CursorMoved { position, .. } => {
                let x = position.x as f32;
                let y = position.y as f32;
                gpu.cursor_pos = [x, y];
                gpu.crystal.set_cursor(x, y, true);

                // Drag
                if let Some(drag) = &gpu.drag {
                    let dx = x - drag.start_cursor[0];
                    let dy = y - drag.start_cursor[1];
                    let eid = drag.element_id;
                    let sx = drag.start_pos[0];
                    let sy = drag.start_pos[1];
                    if let Some(el) = gpu.crystal.element_mut(eid) {
                        el.set_position(sx + dx, sy + dy);
                    }
                }
            }

            WindowEvent::CursorLeft { .. } => {
                gpu.crystal.set_cursor(0.0, 0.0, false);
            }

            WindowEvent::MouseInput { state, button, .. } if !egui_wants_pointer => {
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        let [x, y] = gpu.cursor_pos;
                        if let Some(eid) = hit_test(&gpu.crystal, x, y) {
                            let el = gpu.crystal.element(eid).unwrap();
                            gpu.drag = Some(DragState {
                                element_id: eid,
                                start_cursor: [x, y],
                                start_pos: [el.x, el.y],
                            });
                            // Bring to front
                            let max_z = gpu.crystal.elements().iter().map(|e| e.z_order).max().unwrap_or(0);
                            if let Some(el) = gpu.crystal.element_mut(eid) {
                                el.z_order = max_z + 1;
                            }
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        gpu.drag = None;
                    }
                    _ => {}
                }
            }

            WindowEvent::RedrawRequested => {
                // egui frame
                let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
                let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
                    let changed = build_ui(ctx, &mut gpu.controls);
                    if changed {
                        let style = gpu.controls.to_style();
                        let ds = gpu.controls.dome_smoothing;
                        let dsc = gpu.controls.dome_scale;
                        for el in gpu.crystal.elements_mut().iter_mut() {
                            el.set_style(style.clone());
                            el.dome_smoothing = ds;
                            el.dome_scale = dsc;
                        }
                    }
                });

                gpu.egui_state.handle_platform_output(&gpu.window, full_output.platform_output);

                let tris = gpu.egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
                for (id, delta) in &full_output.textures_delta.set {
                    gpu.egui_renderer
                        .update_texture(gpu.crystal.device(), gpu.crystal.queue(), *id, delta);
                }

                let screen_desc = egui_wgpu::ScreenDescriptor {
                    size_in_pixels: [gpu.surface_config.width, gpu.surface_config.height],
                    pixels_per_point: full_output.pixels_per_point,
                };

                // Get surface texture
                let frame = match gpu.surface.get_current_texture() {
                    Ok(f) => f,
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        gpu.surface
                            .configure(gpu.crystal.device(), &gpu.surface_config);
                        return;
                    }
                    Err(wgpu::SurfaceError::Timeout) => return,
                    Err(e) => {
                        log::error!("surface error: {e:?}");
                        return;
                    }
                };
                let view = frame.texture.create_view(&Default::default());

                // 1. Crystal renders backdrop + glass
                gpu.crystal.present_scene(&view, gpu.surface_config.width, gpu.surface_config.height);

                // 2. egui renders controls on top
                {
                    let mut encoder = gpu.crystal.device().create_command_encoder(
                        &wgpu::CommandEncoderDescriptor { label: Some("egui_encoder") },
                    );
                    gpu.egui_renderer.update_buffers(
                        gpu.crystal.device(),
                        gpu.crystal.queue(),
                        &mut encoder,
                        &tris,
                        &screen_desc,
                    );
                    gpu.crystal.queue().submit(std::iter::once(encoder.finish()));
                }
                {
                    let mut encoder = gpu.crystal.device().create_command_encoder(
                        &wgpu::CommandEncoderDescriptor { label: Some("egui_render") },
                    );
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("egui_pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                            depth_slice: None,
                        })],
                        ..Default::default()
                    });
                    // SAFETY: pass lives as long as encoder, and we submit immediately after
                    let mut pass_static: wgpu::RenderPass<'static> = unsafe {
                        std::mem::transmute(pass)
                    };
                    gpu.egui_renderer.render(&mut pass_static, &tris, &screen_desc);
                    drop(pass_static);
                    gpu.crystal.queue().submit(std::iter::once(encoder.finish()));
                }

                for id in &full_output.textures_delta.free {
                    gpu.egui_renderer.free_texture(id);
                }

                frame.present();
            }

            _ => {}
        }
    }
}
