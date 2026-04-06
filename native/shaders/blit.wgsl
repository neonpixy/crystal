// Blit shader — copies a texture region to an output region.
// Used for glass-on-glass compositing: crop from accumulation texture,
// blit glass results back onto it, and present to canvas.

struct BlitUniforms {
  src_rect: vec4f,  // UV rect to sample from: (u0, v0, uW, vH)
  dst_rect: vec4f,  // clip-space rect to render to: (u0, v0, uW, vH) in [0,1]
}

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<uniform> blit: BlitUniforms;

struct VertexOutput {
  @builtin(position) position: vec4f,
  @location(0) uv: vec2f,
}

@vertex
fn vs_blit(@builtin(vertex_index) vid: u32) -> VertexOutput {
  var out: VertexOutput;
  let u = f32((vid << 1u) & 2u);
  let v = f32(vid & 2u);
  // UV maps to source rect
  out.uv = blit.src_rect.xy + vec2f(u, v) * blit.src_rect.zw;
  // Position maps to destination rect
  let dx = blit.dst_rect.x + u * blit.dst_rect.z;
  let dy = blit.dst_rect.y + v * blit.dst_rect.w;
  out.position = vec4f(dx * 2.0 - 1.0, 1.0 - dy * 2.0, 0.0, 1.0);
  return out;
}

@fragment
fn fs_blit(in: VertexOutput) -> @location(0) vec4f {
  return textureSample(src_tex, src_sampler, in.uv);
}
