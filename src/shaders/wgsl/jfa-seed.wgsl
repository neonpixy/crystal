// JFA Seed Pass — Identify boundary pixels from an alpha mask.
// Ported from CrystalKit/Lapidary/SDFTextureGenerator.swift
//
// For each pixel, checks 3x3 neighborhood for alpha transitions.
// Boundary pixels store their own (x, y). Non-boundary store (-1, -1).
// Alpha value stored in .b for inside/outside determination.

@group(0) @binding(0) var alpha_mask: texture_2d<f32>;
@group(0) @binding(1) var seed_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn cs_jfa_seed(@builtin(global_invocation_id) gid: vec3u) {
  let dims = textureDimensions(alpha_mask);
  if (gid.x >= dims.x || gid.y >= dims.y) { return; }

  let center_alpha = textureLoad(alpha_mask, vec2i(gid.xy), 0).a;
  let threshold: f32 = 0.5;
  let center_inside = center_alpha >= threshold;

  // Check 3x3 neighborhood for alpha transition (boundary detection)
  var is_boundary = false;
  for (var dy: i32 = -1; dy <= 1; dy++) {
    for (var dx: i32 = -1; dx <= 1; dx++) {
      if (dx == 0 && dy == 0) { continue; }
      let nx = i32(gid.x) + dx;
      let ny = i32(gid.y) + dy;
      if (nx < 0 || ny < 0 || nx >= i32(dims.x) || ny >= i32(dims.y)) {
        // Edge of texture counts as outside
        if (center_inside) { is_boundary = true; }
        continue;
      }
      let neighbor_alpha = textureLoad(alpha_mask, vec2i(nx, ny), 0).a;
      let neighbor_inside = neighbor_alpha >= threshold;
      if (center_inside != neighbor_inside) {
        is_boundary = true;
      }
    }
  }

  var result: vec4f;
  if (is_boundary) {
    // Store own position as nearest boundary
    result = vec4f(f32(gid.x), f32(gid.y), center_alpha, 1.0);
  } else {
    // No boundary — mark as unset
    result = vec4f(-1.0, -1.0, center_alpha, 0.0);
  }

  textureStore(seed_out, vec2i(gid.xy), result);
}
