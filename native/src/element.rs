//! A single glass element with position, size, shape, and material style.

use regalia::{FacetStyle, ShapeDescriptor};

/// A glass element in the Crystal scene graph.
///
/// Each element has a position, dimensions, SDF shape, and material style.
/// Analytic shapes (rect, ellipse, polygon, star) are evaluated in the
/// shader; custom shapes (text, SVG) get a JFA-generated SDF texture.
pub struct CrystalElement {
    /// Unique identifier.
    pub id: u64,
    /// X position (top-left origin).
    pub x: f32,
    /// Y position (top-left origin).
    pub y: f32,
    /// Element width in points.
    pub width: f32,
    /// Element height in points.
    pub height: f32,
    /// SDF shape descriptor.
    pub shape: ShapeDescriptor,
    /// Glass material style.
    pub style: FacetStyle,
    /// Optional JFA-generated SDF texture for custom shapes.
    pub sdf_texture: Option<wgpu::Texture>,
    /// Z-order for compositing (lower = further back).
    pub z_order: u32,
    /// Dome gradient sample width in pixels (1-20, default 5).
    pub dome_smoothing: f32,
    /// Dome curvature scale (0.0-0.10, default 0.05).
    pub dome_scale: f32,
}

impl CrystalElement {
    /// Create a new element at position (0, 0).
    pub fn new(
        id: u64,
        width: f32,
        height: f32,
        shape: ShapeDescriptor,
        style: FacetStyle,
    ) -> Self {
        Self {
            id,
            x: 0.0,
            y: 0.0,
            width,
            height,
            shape,
            style,
            sdf_texture: None,
            z_order: 0,
            dome_smoothing: 5.0,
            dome_scale: 0.05,
        }
    }

    /// Set the element position.
    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
    }

    /// Update the material style.
    pub fn set_style(&mut self, style: FacetStyle) {
        self.style = style;
    }

    /// Element center in screen coordinates.
    pub fn center(&self) -> [f32; 2] {
        [self.x + self.width * 0.5, self.y + self.height * 0.5]
    }
}
