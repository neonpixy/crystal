// JFA Distance Extraction — Convert Voronoi coordinates to signed distance + height.
// Ported from CrystalKit/Lapidary/SDFTextureGenerator.swift
//
// Output: rgba16float
//   .r = signed distance in texels (negative inside, positive outside)
//   .a = height field (smooth dome, 0 at boundary, peaks at center)

@group(0) @binding(0) var seed_tex: texture_2d<f32>;
@group(0) @binding(1) var sdf_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn cs_jfa_distance(@builtin(global_invocation_id) gid: vec3u) {
  let dims = textureDimensions(seed_tex);
  if (gid.x >= dims.x || gid.y >= dims.y) { return; }

  let pixel_pos = vec2f(f32(gid.x), f32(gid.y));
  let seed = textureLoad(seed_tex, vec2i(gid.xy), 0);

  var dist: f32;
  if (seed.a > 0.5) {
    // Valid nearest boundary
    dist = length(pixel_pos - seed.rg);
  } else {
    // No boundary found (shouldn't happen after enough JFA passes)
    dist = 0.0;
  }

  // Sign: negative inside, positive outside
  // seed.b contains the original alpha at this pixel
  let inside = seed.b >= 0.5;
  let signed_dist = select(dist, -dist, inside);

  // Height field: smooth dome from boundary (0) to interior (peak).
  // Approximation of CrystalKit's Jacobi heat equation solver.
  // Uses a Gaussian-like falloff that peaks at the medial axis.
  let max_dim = f32(max(dims.x, dims.y));
  let normalized_dist = dist / max(max_dim * 0.5, 1.0);
  let height = select(0.0, smoothstep(0.0, 1.0, min(dist / max(max_dim * 0.15, 1.0), 1.0)), inside);

  textureStore(sdf_out, vec2i(gid.xy), vec4f(signed_dist, 0.0, 0.0, height));
}
