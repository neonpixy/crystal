// JFA Flood Pass — Propagate nearest boundary coordinates.
// Run ceil(log2(max(w,h))) times with decreasing step size.
//
// Each pixel checks 9 neighbors at offsets (-k, 0, +k) x (-k, 0, +k).
// If a neighbor has a valid seed closer than the current, adopt it.

struct JFAUniforms {
  step_size: i32,
}

@group(0) @binding(0) var seed_in: texture_2d<f32>;
@group(0) @binding(1) var seed_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var<uniform> uniforms: JFAUniforms;

@compute @workgroup_size(8, 8)
fn cs_jfa_flood(@builtin(global_invocation_id) gid: vec3u) {
  let dims = textureDimensions(seed_in);
  if (gid.x >= dims.x || gid.y >= dims.y) { return; }

  let pixel_pos = vec2f(f32(gid.x), f32(gid.y));
  let k = uniforms.step_size;

  // Load current best
  let current = textureLoad(seed_in, vec2i(gid.xy), 0);
  var best_pos = current.rg;
  var best_dist: f32;
  if (current.a > 0.5) {
    // Valid seed
    best_dist = length(pixel_pos - best_pos);
  } else {
    best_dist = 1e10;
  }
  var best_alpha = current.b;

  // Check 9 neighbors
  for (var dy: i32 = -1; dy <= 1; dy++) {
    for (var dx: i32 = -1; dx <= 1; dx++) {
      let nx = i32(gid.x) + dx * k;
      let ny = i32(gid.y) + dy * k;
      if (nx < 0 || ny < 0 || nx >= i32(dims.x) || ny >= i32(dims.y)) { continue; }

      let neighbor = textureLoad(seed_in, vec2i(nx, ny), 0);
      if (neighbor.a < 0.5) { continue; } // No valid seed at neighbor

      let neighbor_pos = neighbor.rg;
      let dist = length(pixel_pos - neighbor_pos);
      if (dist < best_dist) {
        best_dist = dist;
        best_pos = neighbor_pos;
        // Keep our own alpha, not the neighbor's
      }
    }
  }

  var result: vec4f;
  if (best_dist < 1e9) {
    result = vec4f(best_pos.x, best_pos.y, best_alpha, 1.0);
  } else {
    result = vec4f(-1.0, -1.0, best_alpha, 0.0);
  }

  textureStore(seed_out, vec2i(gid.xy), result);
}
