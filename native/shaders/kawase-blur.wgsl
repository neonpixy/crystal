// Kawase Blur — Multi-pass blur approximation
// Ported from CrystalKit/Holodeck/FrostHolodeck.swift
//
// Each pass samples center + 4 diagonal offsets, averaging 5 points.
// Progressive offset increase across passes approximates large Gaussian blurs
// at a fraction of the cost. 4-14 passes for CrystalKit-quality frost.

struct KawaseUniforms {
  texel_size: vec2f,  // 1.0 / texture_size
  offset: f32,        // per-pass offset (increases each pass)
}

@group(0) @binding(0) var input_tex: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;
@group(0) @binding(2) var<uniform> uniforms: KawaseUniforms;

struct VertexOutput {
  @builtin(position) position: vec4f,
  @location(0) uv: vec2f,
}

// Fullscreen triangle: 3 vertices covering the entire screen.
// More efficient than a fullscreen quad (6 vertices).
@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VertexOutput {
  var out: VertexOutput;
  let u = f32((vid << 1u) & 2u);
  let v = f32(vid & 2u);
  out.uv = vec2f(u, v);
  // Map [0,2] x [0,2] to clip space [-1,1] x [-1,1]
  out.position = vec4f(u * 2.0 - 1.0, 1.0 - v * 2.0, 0.0, 1.0);
  return out;
}

// Kawase blur pass: sample center + 4 diagonal offsets.
@fragment
fn fs_kawase_blur(in: VertexOutput) -> @location(0) vec4f {
  let uv = in.uv;
  let off = (uniforms.offset + 0.5) * uniforms.texel_size;

  var sum = textureSample(input_tex, input_sampler, uv);
  sum += textureSample(input_tex, input_sampler, uv + vec2f( off.x,  off.y));
  sum += textureSample(input_tex, input_sampler, uv + vec2f(-off.x,  off.y));
  sum += textureSample(input_tex, input_sampler, uv + vec2f( off.x, -off.y));
  sum += textureSample(input_tex, input_sampler, uv + vec2f(-off.x, -off.y));

  return sum * 0.2; // Average of 5 samples
}
