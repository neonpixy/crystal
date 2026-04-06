//! Text and SVG rasterization to alpha masks for JFA SDF generation.
//!
//! Converts text strings and SVG markup into alpha-channel bitmaps that
//! the SDF generator can process into glass-ready distance fields.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};

/// Rasterize a text string to an RGBA alpha mask.
///
/// Returns `(width, height, rgba_data)` where the alpha channel contains
/// the text shape and RGB is white. Feed this to `Crystal::set_element_sdf`.
pub fn rasterize_text(text: &str, font_data: &[u8], font_size: f32) -> (u32, u32, Vec<u8>) {
    let font = FontVec::try_from_vec(font_data.to_vec()).expect("invalid font data");
    let scale = PxScale::from(font_size);
    let scaled = font.as_scaled(scale);

    // Measure text bounds
    let mut width = 0.0f32;
    let mut prev_glyph: Option<ab_glyph::GlyphId> = None;

    for ch in text.chars() {
        let glyph_id = font.glyph_id(ch);
        if let Some(prev) = prev_glyph {
            width += scaled.kern(prev, glyph_id);
        }
        width += scaled.h_advance(glyph_id);
        prev_glyph = Some(glyph_id);
    }

    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let height = ascent - descent;

    // Add padding for SDF quality
    let pad = (font_size * 0.15).ceil().max(4.0);
    let tex_w = (width + pad * 2.0).ceil() as u32;
    let tex_h = (height + pad * 2.0).ceil() as u32;

    let mut alpha = vec![0u8; (tex_w * tex_h) as usize];

    // Rasterize glyphs
    let mut cursor_x = pad;
    let baseline_y = pad + ascent;
    prev_glyph = None;

    for ch in text.chars() {
        let glyph_id = font.glyph_id(ch);
        if let Some(prev) = prev_glyph {
            cursor_x += scaled.kern(prev, glyph_id);
        }

        let glyph = glyph_id.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));

        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|x, y, coverage| {
                let px = (bounds.min.x as i32 + x as i32) as u32;
                let py = (bounds.min.y as i32 + y as i32) as u32;
                if px < tex_w && py < tex_h {
                    let idx = (py * tex_w + px) as usize;
                    let val = (coverage * 255.0) as u8;
                    alpha[idx] = alpha[idx].max(val);
                }
            });
        }

        cursor_x += scaled.h_advance(glyph_id);
        prev_glyph = Some(glyph_id);
    }

    // Convert to RGBA (white text, alpha from rasterization)
    let mut rgba = vec![0u8; (tex_w * tex_h * 4) as usize];
    for i in 0..alpha.len() {
        let a = alpha[i];
        rgba[i * 4] = 255;
        rgba[i * 4 + 1] = 255;
        rgba[i * 4 + 2] = 255;
        rgba[i * 4 + 3] = a;
    }

    (tex_w, tex_h, rgba)
}

/// Rasterize an SVG string to an RGBA alpha mask.
///
/// The SVG is rendered at the specified width/height. The alpha channel
/// is extracted from the rendered result.
pub fn rasterize_svg(svg_data: &str, width: u32, height: u32) -> (u32, u32, Vec<u8>) {
    let tree = resvg::usvg::Tree::from_str(svg_data, &resvg::usvg::Options::default())
        .expect("invalid SVG");

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).expect("pixmap creation failed");

    // Scale SVG to fit the requested dimensions
    let svg_size = tree.size();
    let sx = width as f32 / svg_size.width();
    let sy = height as f32 / svg_size.height();
    let scale = sx.min(sy);
    let tx = (width as f32 - svg_size.width() * scale) / 2.0;
    let ty = (height as f32 - svg_size.height() * scale) / 2.0;

    let transform = resvg::tiny_skia::Transform::from_translate(tx, ty)
        .post_scale(scale, scale);

    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert to RGBA with alpha from rendered output
    let pixels = pixmap.data();
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for i in 0..(width * height) as usize {
        // resvg outputs premultiplied RGBA — extract alpha directly
        let a = pixels[i * 4 + 3];
        rgba[i * 4] = 255;
        rgba[i * 4 + 1] = 255;
        rgba[i * 4 + 2] = 255;
        rgba[i * 4 + 3] = a;
    }

    (width, height, rgba)
}
