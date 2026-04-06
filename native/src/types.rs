//! GPU uniform buffers and configuration types.
//!
//! Mirrors the TypeScript Crystal API types and maps Regalia's
//! `FacetStyle` / `ShapeDescriptor` into GPU-ready uniform structs.

use bytemuck::{Pod, Zeroable};
use regalia::{CornerRadii, FacetStyle, ShapeDescriptor};

// ---------------------------------------------------------------------------
// GPU uniform structs (must match WGSL layout byte-for-byte)
// ---------------------------------------------------------------------------

/// GPU uniform buffer for the glass composite shader.
/// Must match the WGSL `GlassUniforms` struct exactly (176 bytes).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GlassUniforms {
    pub size: [f32; 2],
    pub _p0: [f32; 2],
    pub corner_radii: [f32; 4],
    pub corner_smoothing: f32,
    pub shape_type: u32,
    pub refraction_strength: f32,
    pub frost: f32,
    pub dispersion: f32,
    pub depth_scale: f32,
    pub splay_strength: f32,
    pub edge_width: f32,
    pub light_angle: f32,
    pub light_intensity: f32,
    pub light_banding: f32,
    pub _p1: f32,
    pub tint_color: [f32; 4],
    pub tint_opacity: f32,
    pub glass_variant: u32,
    pub sides: u32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub poly_border_radius: f32,
    pub star_inner_border_radius: f32,
    pub _p2: f32,
    pub mask_config: [f32; 4],
    pub cursor_pos: [f32; 2],
    pub cursor_active: f32,
    pub resonance_enabled: f32,
    pub element_center: [f32; 2],
    pub dome_smoothing: f32,
    pub dome_scale: f32,
}

/// GPU uniform buffer for Kawase blur passes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct KawaseUniforms {
    pub texel_size: [f32; 2],
    pub offset: f32,
    pub _pad: f32,
}

/// GPU uniform buffer for blit shader.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct BlitUniforms {
    pub src_rect: [f32; 4],
    pub dst_rect: [f32; 4],
}

/// GPU uniform buffer for JFA flood passes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct JfaUniforms {
    pub step_size: i32,
    pub _pad: [i32; 3],
}

// ---------------------------------------------------------------------------
// Element creation options
// ---------------------------------------------------------------------------

/// Options for creating a rectangle element.
pub struct RectOptions {
    pub width: f32,
    pub height: f32,
    pub corner_radius: f32,
    pub corner_radii: Option<CornerRadii>,
    pub smoothing: f32,
    pub style: FacetStyle,
}

impl Default for RectOptions {
    fn default() -> Self {
        Self {
            width: 200.0,
            height: 150.0,
            corner_radius: 16.0,
            corner_radii: None,
            smoothing: 0.0,
            style: FacetStyle::regular(),
        }
    }
}

/// Options for creating an ellipse element.
pub struct EllipseOptions {
    pub width: f32,
    pub height: f32,
    pub style: FacetStyle,
}

impl Default for EllipseOptions {
    fn default() -> Self {
        Self {
            width: 180.0,
            height: 180.0,
            style: FacetStyle::regular(),
        }
    }
}

/// Options for creating a polygon element.
pub struct PolygonOptions {
    pub width: f32,
    pub height: f32,
    pub sides: u32,
    pub corner_radius: f32,
    pub style: FacetStyle,
}

impl Default for PolygonOptions {
    fn default() -> Self {
        Self {
            width: 190.0,
            height: 190.0,
            sides: 6,
            corner_radius: 0.0,
            style: FacetStyle::regular(),
        }
    }
}

/// Options for creating a star element.
pub struct StarOptions {
    pub width: f32,
    pub height: f32,
    pub points: u32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub corner_radius: f32,
    pub inner_corner_radius: f32,
    pub style: FacetStyle,
}

impl Default for StarOptions {
    fn default() -> Self {
        Self {
            width: 190.0,
            height: 190.0,
            points: 5,
            inner_radius: 0.4,
            outer_radius: 1.0,
            corner_radius: 0.0,
            inner_corner_radius: 0.0,
            style: FacetStyle::regular(),
        }
    }
}

// ---------------------------------------------------------------------------
// Blur helpers (match CrystalKit exactly)
// ---------------------------------------------------------------------------

/// Frost-to-blur-radius mapping. Matches CrystalKit exactly.
pub fn frost_to_blur_radius(frost: f32) -> f32 {
    if frost <= 0.0 {
        return 0.0;
    }
    frost.powf(2.5) * 260.0
}

/// Kawase pass offset schedule. Returns per-pass offsets for a given blur radius.
pub fn kawase_pass_offsets(radius: f32) -> Vec<f32> {
    if radius < 1.0 {
        return vec![];
    }
    if radius < 4.0 {
        return vec![0.0, 1.0];
    }
    if radius < 8.0 {
        return vec![0.0, 1.0, 2.0];
    }
    if radius < 16.0 {
        return vec![0.0, 1.0, 2.0, 2.0];
    }
    if radius < 32.0 {
        return vec![0.0, 1.0, 2.0, 2.0, 3.0];
    }
    if radius < 48.0 {
        return vec![0.0, 1.0, 2.0, 3.0, 4.0, 4.0];
    }
    if radius < 70.0 {
        return vec![0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 5.0];
    }
    if radius < 90.0 {
        return vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    }
    if radius < 150.0 {
        return vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    }
    if radius < 250.0 {
        return vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    }
    if radius < 350.0 {
        return vec![
            0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0,
        ];
    }
    vec![
        0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0,
    ]
}

// ---------------------------------------------------------------------------
// Uniform packing
// ---------------------------------------------------------------------------

/// Convert a `FacetStyle` + `ShapeDescriptor` into `GlassUniforms` for the shader.
pub fn pack_uniforms(
    style: &FacetStyle,
    shape: &ShapeDescriptor,
    width: f32,
    height: f32,
    cursor_pos: [f32; 2],
    cursor_active: f32,
    element_center: [f32; 2],
    dome_smoothing: f32,
    dome_scale: f32,
    use_sdf: bool,
) -> GlassUniforms {
    let (shape_type, radii, sides, inner_r, outer_r, poly_br, star_ibr, smoothing) = match shape {
        ShapeDescriptor::RoundedRect {
            corner_radii,
            smoothing,
        } => (
            0u32,
            corner_radii.as_f32_array(),
            0u32,
            0.0f32,
            0.0f32,
            0.0f32,
            0.0f32,
            *smoothing as f32,
        ),
        ShapeDescriptor::Capsule => {
            let r = width.min(height) * 0.5;
            (0, [r, r, r, r], 0, 0.0, 0.0, 0.0, 0.0, 0.0)
        }
        ShapeDescriptor::Circle => (1, [0.0; 4], 0, 0.0, 0.0, 0.0, 0.0, 0.0),
        ShapeDescriptor::Ellipse => (1, [0.0; 4], 0, 0.0, 0.0, 0.0, 0.0, 0.0),
        ShapeDescriptor::Polygon {
            sides,
            corner_radius,
        } => (
            2,
            [0.0; 4],
            *sides,
            0.0,
            0.0,
            *corner_radius as f32,
            0.0,
            0.0,
        ),
        ShapeDescriptor::Star {
            points,
            inner_radius,
            outer_radius,
            corner_radius,
            inner_corner_radius,
        } => (
            3,
            [0.0; 4],
            *points,
            *inner_radius as f32,
            *outer_radius as f32,
            *corner_radius as f32,
            *inner_corner_radius as f32,
            0.0,
        ),
    };

    let tint_color = match &style.tint {
        Some(ember) => [
            ember.red as f32,
            ember.green as f32,
            ember.blue as f32,
            ember.alpha as f32,
        ],
        None => [0.0; 4],
    };

    let light_angle = style.light_rotation as f32 * std::f32::consts::TAU;
    let depth_scale = 1.0 + style.depth as f32 * 0.5;
    let variant = if style.variant.0 == "clear" {
        1u32
    } else {
        0u32
    };

    GlassUniforms {
        size: [width, height],
        _p0: [0.0; 2],
        corner_radii: radii,
        corner_smoothing: smoothing,
        shape_type,
        refraction_strength: style.refraction as f32,
        frost: style.frost as f32,
        dispersion: style.dispersion as f32,
        depth_scale,
        splay_strength: style.splay as f32,
        edge_width: style.edge_width as f32,
        light_angle,
        light_intensity: style.light_intensity as f32,
        light_banding: style.light_banding as f32,
        _p1: 0.0,
        tint_color,
        tint_opacity: style.tint_opacity as f32,
        glass_variant: variant,
        sides,
        inner_radius: inner_r,
        outer_radius: outer_r,
        poly_border_radius: poly_br,
        star_inner_border_radius: star_ibr,
        _p2: 0.0,
        mask_config: [0.0, 0.0, if use_sdf { 1.0 } else { 0.0 }, 1.0],
        cursor_pos,
        cursor_active,
        resonance_enabled: if style.resonance { 1.0 } else { 0.0 },
        element_center,
        dome_smoothing,
        dome_scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frost_to_blur_radius_zero() {
        assert_eq!(frost_to_blur_radius(0.0), 0.0);
        assert_eq!(frost_to_blur_radius(-0.5), 0.0);
    }

    #[test]
    fn test_frost_to_blur_radius_one() {
        let r = frost_to_blur_radius(1.0);
        assert!((r - 260.0).abs() < 0.01);
    }

    #[test]
    fn test_frost_to_blur_radius_half() {
        let r = frost_to_blur_radius(0.5);
        // 0.5^2.5 * 260 = 0.17677.. * 260 ≈ 45.96
        assert!(r > 45.0 && r < 47.0);
    }

    #[test]
    fn test_kawase_no_passes_below_one() {
        assert!(kawase_pass_offsets(0.5).is_empty());
    }

    #[test]
    fn test_kawase_two_passes() {
        let offsets = kawase_pass_offsets(2.0);
        assert_eq!(offsets.len(), 2);
        assert_eq!(offsets[0], 0.0);
        assert_eq!(offsets[1], 1.0);
    }

    #[test]
    fn test_kawase_max_passes() {
        let offsets = kawase_pass_offsets(400.0);
        assert_eq!(offsets.len(), 15);
    }

    #[test]
    fn test_pack_uniforms_rounded_rect() {
        let style = FacetStyle::regular();
        let shape = ShapeDescriptor::rounded_rect(16.0, 0.0);
        let u = pack_uniforms(&style, &shape, 200.0, 150.0, [0.0; 2], 0.0, [100.0, 75.0], 5.0, 0.05, false);

        assert_eq!(u.size, [200.0, 150.0]);
        assert_eq!(u.shape_type, 0);
        assert_eq!(u.corner_radii, [16.0, 16.0, 16.0, 16.0]);
        assert!((u.frost - 0.5).abs() < 0.01);
        assert!((u.refraction_strength - 0.35).abs() < 0.01);
        assert_eq!(u.glass_variant, 0);
    }

    #[test]
    fn test_pack_uniforms_clear_variant() {
        let style = FacetStyle::clear();
        let shape = ShapeDescriptor::Ellipse;
        let u = pack_uniforms(&style, &shape, 100.0, 100.0, [0.0; 2], 0.0, [50.0, 50.0], 5.0, 0.05, false);

        assert_eq!(u.shape_type, 1);
        assert_eq!(u.glass_variant, 1);
    }

    #[test]
    fn test_pack_uniforms_star() {
        let style = FacetStyle::regular();
        let shape = ShapeDescriptor::Star {
            points: 5,
            inner_radius: 0.4,
            outer_radius: 1.0,
            corner_radius: 0.05,
            inner_corner_radius: 0.02,
        };
        let u = pack_uniforms(&style, &shape, 190.0, 190.0, [0.0; 2], 0.0, [95.0, 95.0], 5.0, 0.05, false);

        assert_eq!(u.shape_type, 3);
        assert_eq!(u.sides, 5);
        assert!((u.inner_radius - 0.4).abs() < 0.001);
        assert!((u.outer_radius - 1.0).abs() < 0.001);
        assert!((u.poly_border_radius - 0.05).abs() < 0.001);
        assert!((u.star_inner_border_radius - 0.02).abs() < 0.001);
    }

    #[test]
    fn test_pack_uniforms_resonance() {
        let mut style = FacetStyle::regular();
        style.resonance = true;
        let shape = ShapeDescriptor::Circle;
        let u = pack_uniforms(&style, &shape, 100.0, 100.0, [0.0; 2], 0.0, [50.0, 50.0], 5.0, 0.05, false);

        assert!((u.resonance_enabled - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_glass_uniforms_size() {
        // Verify the struct is exactly 176 bytes to match the WGSL layout.
        assert_eq!(std::mem::size_of::<GlassUniforms>(), 176);
    }

    #[test]
    fn test_kawase_uniforms_size() {
        assert_eq!(std::mem::size_of::<KawaseUniforms>(), 16);
    }

    #[test]
    fn test_blit_uniforms_size() {
        assert_eq!(std::mem::size_of::<BlitUniforms>(), 32);
    }

    #[test]
    fn test_jfa_uniforms_size() {
        assert_eq!(std::mem::size_of::<JfaUniforms>(), 16);
    }
}
