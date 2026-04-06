// Glass Composite Shader — Liquid Glass Effect
// Ported from CrystalKit/Holodeck/GlassShader.swift
// Supports analytic shapes (rect, ellipse, polygon, star) and JFA SDF textures (text, SVG, paths).

struct GlassUniforms {
  size: vec2f,
  _p0: vec2f,
  corner_radii: vec4f,
  corner_smoothing: f32,
  shape_type: u32,
  refraction_strength: f32,
  frost: f32,
  dispersion: f32,
  depth_scale: f32,
  splay_strength: f32,
  edge_width: f32,
  light_angle: f32,
  light_intensity: f32,
  light_banding: f32,
  _p1: f32,
  tint_color: vec4f,
  tint_opacity: f32,
  glass_variant: u32,
  sides: u32,
  inner_radius: f32,
  outer_radius: f32,
  poly_border_radius: f32,
  star_inner_border_radius: f32,
  _p2: f32,
  mask_config: vec4f, // xy=sdf_padding, z=use_sdf (>0.5), w=texel_to_point
  cursor_pos: vec2f,           // cursor position in screen pixels
  cursor_active: f32,          // 1.0 = cursor tracking, 0.0 = fixed angle
  resonance_enabled: f32,      // >0.5 = adaptive bg-luminance tinting
  element_center: vec2f,       // element center in screen pixels
  dome_smoothing: f32,         // dome gradient sample width in pixels (1-20, default 5)
  dome_scale: f32,             // dome curvature scale (0.1-2.0, default 0.5)
}

@group(0) @binding(0) var blurred_bg: texture_2d<f32>;
@group(0) @binding(1) var bg_sampler: sampler;
@group(0) @binding(2) var<uniform> glass: GlassUniforms;
@group(0) @binding(3) var mask_tex: texture_2d<f32>;

struct VertexOutput {
  @builtin(position) position: vec4f,
  @location(0) uv: vec2f,
}

@vertex
fn vs_glass(@builtin(vertex_index) vid: u32) -> VertexOutput {
  var out: VertexOutput;
  let u = f32((vid << 1u) & 2u);
  let v = f32(vid & 2u);
  out.uv = vec2f(u, v);
  out.position = vec4f(u * 2.0 - 1.0, 1.0 - v * 2.0, 0.0, 1.0);
  return out;
}

// ── SDF Functions ───────────────────────────────────────────────────────

fn sd_rect(p: vec2f, b: vec2f, r: vec4f) -> f32 {
  var rr: f32;
  if (p.x > 0.0) { rr = select(r.y, r.z, p.y > 0.0); }
  else { rr = select(r.x, r.w, p.y > 0.0); }
  let q = abs(p) - b + vec2f(rr);
  return min(max(q.x, q.y), 0.0) + length(max(q, vec2f(0.0))) - rr;
}

fn sd_ellipse(p: vec2f, ab: vec2f) -> f32 {
  let pa = abs(p);
  var r = ab;
  if (abs(r.x - r.y) < 0.001) { return length(pa) - r.x; }
  var q = pa;
  if (r.x < r.y) { q = q.yx; r = r.yx; }
  let a2 = r.x * r.x;
  let b2 = r.y * r.y;
  var t: f32 = 0.7854;
  for (var i = 0; i < 3; i++) {
    let ct = cos(t); let st = sin(t);
    let e = vec2f((a2 - b2) * ct * ct * ct / r.x, (a2 - b2) * st * st * st / r.y);
    let w = q - e;
    let g = vec2f(r.x * ct, r.y * st) - e;
    let gl = length(g);
    if (gl > 1e-4) { t += atan2(w.x * g.y - w.y * g.x, dot(w, g)) / gl; }
  }
  let cl = vec2f(r.x * cos(t), r.y * sin(t));
  return select(length(pa - cl), -length(pa - cl), (pa.x * pa.x) / a2 + (pa.y * pa.y) / b2 < 1.0);
}

fn sd_polygon(p: vec2f, sf: f32, radius: f32, br: f32) -> f32 {
  let an = 3.14159265 / sf;
  let sec = 2.0 * an;
  let w = atan2(p.x, p.y) + an - sec * floor((atan2(p.x, p.y) + an) / sec);
  var d = length(p) * cos(w - an) - radius * cos(an);
  if (br > 0.0) { d -= br; }
  return d;
}

fn sd_star(p: vec2f, nf: f32, ir: f32, outr: f32, br: f32, ibr: f32) -> f32 {
  let an = 3.14159265 / nf;
  let ang = atan2(p.x, p.y);
  let sm = abs(ang - 2.0 * an * floor((ang + an) / (2.0 * an)));
  let r = length(p);
  let lp = vec2f(sin(sm), cos(sm)) * r;
  let ov = vec2f(0.0, outr);
  let iv = vec2f(sin(an) * ir, cos(an) * ir);
  var d: f32;
  if (sm < an) {
    let e = iv - ov; let tp = lp - ov;
    let t = clamp(dot(tp, e) / dot(e, e), 0.0, 1.0);
    d = length(lp - ov - e * t);
    let cv = e.x * tp.y - e.y * tp.x;
    d = select(d, -d, cv <= 0.0);
  } else {
    let ov2 = vec2f(sin(2.0 * an) * outr, cos(2.0 * an) * outr);
    let e = ov2 - iv; let tp = lp - iv;
    let t = clamp(dot(tp, e) / dot(e, e), 0.0, 1.0);
    d = length(lp - iv - e * t);
    let cv = e.x * tp.y - e.y * tp.x;
    d = select(d, -d, cv <= 0.0);
  }
  if (br > 0.0 || ibr > 0.0) {
    let tn = sm / an; let tb = abs(tn - 1.0);
    let b = mix(ibr, br, tb);
    if (b > 0.0) { d = max(d + b, 0.0) - b; }
  }
  return d;
}

fn sd_shape(lp: vec2f, hs: vec2f, r: vec4f) -> f32 {
  let mh = min(hs.x, hs.y);
  if (glass.shape_type == 1u) { return sd_ellipse(lp, hs); }
  if (glass.shape_type == 2u) {
    let sc = hs / max(mh, 1e-4);
    return sd_polygon(lp / sc, f32(max(glass.sides, 3u)), mh, glass.poly_border_radius);
  }
  if (glass.shape_type == 3u) {
    let sc = hs / max(mh, 1e-4);
    let or_ = mh * glass.outer_radius;
    let ir_ = or_ * glass.inner_radius;
    return sd_star(lp / sc, f32(max(glass.sides, 3u)), ir_, or_, glass.poly_border_radius, glass.star_inner_border_radius);
  }
  return sd_rect(lp, hs, r);
}

fn safe_norm(v: vec2f) -> vec2f {
  let l = length(v);
  if (l < 1e-5) { return vec2f(0.0, -1.0); }
  return v / l;
}

fn ref_fo(d: f32, ee: f32) -> f32 {
  let c = clamp(d, 0.0, 1.0);
  let s = mix(0.5, 0.18, clamp((ee - 2.0) / 4.0, 0.0, 1.0));
  return exp(-(c * c) / (s * s));
}

const SW = array<vec3f, 7>(
  vec3f(1.000000, 0.135335, 0.000335),
  vec3f(0.795845, 0.245960, 0.001140),
  vec3f(0.401154, 0.527292, 0.004575),
  vec3f(0.135335, 1.000000, 0.018316),
  vec3f(0.029590, 0.527292, 0.082085),
  vec3f(0.004087, 0.245960, 0.401154),
  vec3f(0.000335, 0.135335, 1.000000),
);

// ── Fragment Shader ─────────────────────────────────────────────────────

@fragment
fn fs_glass_composite(in: VertexOutput) -> @location(0) vec4f {
  let hs = glass.size * 0.5;
  let lp = (in.uv - 0.5) * glass.size;
  let radii = min(glass.corner_radii, vec4f(min(hs.x, hs.y)));
  let use_sdf = glass.mask_config.z > 0.5;
  let ttp = glass.mask_config.w;

  var shape_mask: f32;
  var interior_distance: f32;
  var surface_normal: vec2f;

  if (use_sdf) {
    // ── SDF Texture path (text, SVG, custom paths) ────────────────────
    let sdf_sample = textureSample(mask_tex, bg_sampler, in.uv);
    let sdf_val = sdf_sample.r;

    // Derivative-based AA for smooth edges
    let sdf_dims = vec2f(textureDimensions(mask_tex));
    let sdf_uv_dx = dpdx(in.uv);
    let sdf_uv_dy = dpdy(in.uv);
    let texel_footprint = length(vec2f(length(sdf_uv_dx), length(sdf_uv_dy)))
                        * max(sdf_dims.x, sdf_dims.y) * 0.7071;
    let sdf_aa = max(texel_footprint, 0.75);
    shape_mask = 1.0 - smoothstep(-sdf_aa, sdf_aa, sdf_val);
    interior_distance = max(-sdf_val * max(ttp, 1.0), 0.0);

    // Surface normal: SDF gradient near edges, blended to centroid at the
    // medial axis where the JFA Voronoi boundary creates discontinuities.
    // Gradient magnitude naturally drops at the medial axis — use it to
    // smoothly transition so the seam never appears in lighting.
    let tex_dims = vec2f(textureDimensions(mask_tex));
    let txl = 3.0 / max(tex_dims, vec2f(1.0));
    let dL = textureSample(mask_tex, bg_sampler, in.uv + vec2f(-txl.x, 0.0)).r;
    let dR = textureSample(mask_tex, bg_sampler, in.uv + vec2f(txl.x, 0.0)).r;
    let dT = textureSample(mask_tex, bg_sampler, in.uv + vec2f(0.0, -txl.y)).r;
    let dB = textureSample(mask_tex, bg_sampler, in.uv + vec2f(0.0, txl.y)).r;
    let sdf_grad = vec2f(dR - dL, dB - dT) * 0.5;
    let gmag = length(sdf_grad);
    let edge_normal = select(vec2f(0.0, -1.0), sdf_grad / gmag, gmag > 1e-5);
    // Blend: edge gradient where strong, centroid where weak (medial axis)
    let grad_confidence = smoothstep(0.01, 0.15, gmag);
    surface_normal = normalize(mix(-safe_norm(lp), edge_normal, grad_confidence));
  } else {
    // ── Analytic SDF path ─────────────────────────────────────────────
    let d = sd_shape(lp, hs, radii);
    let aa: f32 = 0.75;
    shape_mask = 1.0 - smoothstep(-aa, aa, d);
    if (glass.shape_type == 1u) {
      let e = max(hs, vec2f(1e-4)); let pe = lp / e;
      interior_distance = max(-(dot(pe, pe) - 1.0), 0.0) * min(hs.x, hs.y) * 0.5;
    } else {
      interior_distance = max(-d, 0.0);
    }
    // Wider delta for complex shapes to smooth over vertex discontinuities
    let delta: f32 = select(1.5, 3.5, glass.shape_type >= 2u);
    let dr = sd_shape(lp + vec2f(delta, 0), hs, radii);
    let dl = sd_shape(lp + vec2f(-delta, 0), hs, radii);
    let du = sd_shape(lp + vec2f(0, -delta), hs, radii);
    let dd = sd_shape(lp + vec2f(0, delta), hs, radii);
    let sg = vec2f(dr - dl, dd - du);
    let sgm = length(sg);
    let edge_normal_a = select(vec2f(0.0, -1.0), sg / sgm, sgm > 1e-5);
    // For complex shapes: blend edge gradient toward centroid at the medial axis
    // (where gradient magnitude drops and two edges meet — causes seams)
    if (glass.shape_type >= 2u) {
      let grad_confidence = smoothstep(0.01, 0.20, sgm);
      surface_normal = normalize(mix(-safe_norm(lp), edge_normal_a, grad_confidence));
    } else {
      surface_normal = edge_normal_a;
    }
  }

  // No early return — textureSample requires uniform control flow.
  let mh = min(hs.x, hs.y);
  let mid = mh * mix(0.5, 0.75, glass.edge_width);
  let rmd = min(mid, mh * mix(0.25, 0.5, glass.edge_width));
  let ff = mix(0.01, 0.60, glass.edge_width);
  let fpx = max(6.0, mh * ff);
  let ep = 1.0 - smoothstep(0.0, fpx, interior_distance);
  let ee = mix(6.0, 2.0, glass.edge_width);

  // ── Refraction direction ──────────────────────────────────────────────
  // Matches CrystalKit: SDF gradient for edge direction, blended toward
  // centroid in the interior. Gradient weight suppresses refraction on the
  // medial axis (where two edges meet and the gradient is ambiguous).
  var rv: vec2f;
  if (use_sdf) {
    // SDF texture path: use centroid direction for refraction to avoid
    // Voronoi seam artifacts from the JFA distance field. The medial
    // axis of text/SVG has discontinuous nearest-boundary assignments
    // that create visible lines in gradient-based refraction. Centroid
    // direction (-normalize(localPos)) is perfectly smooth.
    let centroid_d = -safe_norm(lp);
    let nd = clamp(interior_distance / max(mid, 1.0), 0.0, 1.0);
    let ew = ref_fo(nd, ee);
    rv = centroid_d * ew * rmd * glass.refraction_strength;
  } else {
    let delta2: f32 = 1.5;
    let dr2 = sd_shape(lp + vec2f(delta2, 0), hs, radii);
    let dl2 = sd_shape(lp + vec2f(-delta2, 0), hs, radii);
    let du2 = sd_shape(lp + vec2f(0, -delta2), hs, radii);
    let dd2 = sd_shape(lp + vec2f(0, delta2), hs, radii);
    let sg2 = vec2f(dr2 - dl2, dd2 - du2);
    let sgm2 = length(sg2);
    let ed = select(vec2f(0.0), -sg2 / sgm2, sgm2 > 1e-5);
    let gfe = mix(0.25, 0.45, glass.edge_width);
    let rgw = smoothstep(0.01, gfe, sgm2 / max(1.5, 1e-4));
    let cd = -safe_norm(lp);
    let nd2 = clamp(interior_distance / max(mid, 1.0), 0.0, 1.0);
    let be = mix(0.25, 0.10, glass.edge_width);
    let btc2 = smoothstep(0.05, be, nd2);
    let idir2 = normalize(mix(ed, cd, btc2));
    let ew2 = ref_fo(nd2, ee);
    rv = idir2 * ew2 * rgw * rmd * glass.refraction_strength;
  }

  let lb = ep * ep;
  rv *= mix(1.0, lb, max(glass.edge_width, 0.0));
  let vrs = select(1.0, 0.65, glass.glass_variant == 1u);
  let ruv = rv * vrs / glass.size;

  // ── Splay (barrel distortion) ───────────────────────────────────────
  var buv = in.uv;
  if (abs(glass.splay_strength) > 0.001) {
    let splay_off = buv - 0.5;
    let splay_r = length(splay_off * 2.0);
    buv = vec2f(0.5) + splay_off * (1.0 + abs(glass.splay_strength) * splay_r * splay_r);
  }

  // ── Chromatic aberration ──────────────────────────────────────────────
  let rd = safe_norm(buv - 0.5);
  let rdist = length((buv - 0.5) * 2.0);
  let rs = clamp(rdist, 0.0, 1.0);
  let ra = rd * rs * glass.dispersion * 0.04;
  // Normal aberration: fixed scale (not /glass.size which made it invisible)
  let na = surface_normal * glass.dispersion * 0.02;
  let ni = smoothstep(0.0, fpx * 0.5, interior_distance);
  let ad = mix(na, ra, ni);

  var bg_col: vec3f;
  if (glass.dispersion < 0.001) {
    let z = vec2f(0.5) + (buv + ruv - 0.5) / glass.depth_scale;
    bg_col = textureSample(blurred_bg, bg_sampler, clamp(z, vec2f(0.001), vec2f(0.999))).rgb;
  } else {
    var ss = vec3f(0.0);
    var ws = vec3f(0.0);
    for (var band = 0; band < 7; band++) {
      let t = f32(band) / 6.0;
      let offset = t * 2.0 - 1.0;
      let bv = buv + ruv + ad * offset;
      let z = vec2f(0.5) + (bv - 0.5) / glass.depth_scale;
      let s = textureSample(blurred_bg, bg_sampler, clamp(z, vec2f(0.001), vec2f(0.999))).rgb;
      let w = SW[band];
      ss += s * w; ws += w;
    }
    bg_col = ss / max(ws, vec3f(1e-4));
  }

  // ── Fresnel reflection ────────────────────────────────────────────────
  let fw = clamp(mh * 0.08, 4.0, 20.0);
  let fz = 1.0 - smoothstep(0.0, fw, interior_distance);
  let ti = clamp(fz, 0.0, 0.999);
  let ct = sqrt(1.0 - ti * ti);
  let omc = 1.0 - ct;
  let omc2 = omc * omc;
  var fv = 0.04 + 0.96 * (omc2 * omc2 * omc);
  fv *= clamp(glass.refraction_strength * 8.0, 0.0, 0.5);
  // Sample unconditionally (textureSample needs uniform control flow)
  let refl_uv = clamp(vec2f(0.5) + (buv - ruv * 1.5 - 0.5) / glass.depth_scale, vec2f(0.001), vec2f(0.999));
  let refl_color = textureSample(blurred_bg, bg_sampler, refl_uv).rgb;
  var bc = mix(bg_col, refl_color, fv);

  // ── Frost shimmer ─────────────────────────────────────────────────────
  if (glass.frost > 0.01) {
    let sr = max(mh * 0.1, 4.0);
    let se = exp(-interior_distance * interior_distance / (sr * sr));
    bc += vec3f(se * se * glass.frost * glass.light_intensity * 0.12);
  }

  // ── Tint / Resonance (ported from CrystalKit) ────────────────────────
  // Resonance probes the backdrop luminance and adaptively tints:
  //   dark backdrop → lighter tint (glass brightens)
  //   light backdrop → darker tint (glass darkens)
  // This ensures readability regardless of what's behind the glass.
  if (glass.resonance_enabled > 0.5) {
    let lum_w = vec3f(0.2126, 0.7152, 0.0722);

    // Probe extremes from the backdrop (5 points for darkest/lightest range)
    let p0 = textureSample(blurred_bg, bg_sampler, vec2f(0.5, 0.5)).rgb;
    let p1 = textureSample(blurred_bg, bg_sampler, vec2f(0.15, 0.15)).rgb;
    let p2 = textureSample(blurred_bg, bg_sampler, vec2f(0.85, 0.15)).rgb;
    let p3 = textureSample(blurred_bg, bg_sampler, vec2f(0.15, 0.85)).rgb;
    let p4 = textureSample(blurred_bg, bg_sampler, vec2f(0.85, 0.85)).rgb;
    let darkest = min(min(min(p0, p1), min(p2, p3)), p4);
    let lightest = max(max(max(p0, p1), max(p2, p3)), p4);

    // Per-pixel: use THIS pixel's backdrop luminance to drive tint direction
    let pixel_lum = dot(bg_col, lum_w);
    // dark pixel → tint toward lightest, light pixel → tint toward darkest
    let pixel_tint = mix(lightest, darkest, pixel_lum);

    // Enhance contrast for visibility
    let mid_col = (lightest + darkest) * 0.5;
    let enhanced = mid_col + (pixel_tint - mid_col) * 2.0;

    bc = mix(bc, enhanced, 0.25);

    if (glass.tint_opacity > 0.001) {
      bc = mix(bc, mix(enhanced, glass.tint_color.rgb, 0.5), glass.tint_opacity);
    }
  } else if (glass.tint_opacity > 0.001) {
    // Static tint only (no resonance)
    bc = mix(bc, glass.tint_color.rgb, glass.tint_opacity);
  }

  // ── Rim lighting (cursor-aware or fixed) ────────────────────────────
  // Ported from CrystalKit/Holodeck/GlassShader.swift
  let pixel_world = glass.element_center + (in.uv - 0.5) * glass.size;
  let pixel_angle = atan2(lp.x, -lp.y);
  let li = glass.light_intensity;
  let lband = glass.light_banding;
  let vls = select(1.0, 0.70, glass.glass_variant == 1u);

  // Light direction — cursor-driven or fixed
  var light_dir: vec2f;
  if (glass.cursor_active > 0.5) {
    let toward_cursor = glass.cursor_pos - glass.element_center;
    let tc_len = length(toward_cursor);
    light_dir = select(vec2f(0.0, -1.0), toward_cursor / tc_len, tc_len > 0.001);
  } else {
    light_dir = vec2f(sin(glass.light_angle), -cos(glass.light_angle));
  }

  let lit_edge_dir = vec2f(-light_dir.y, light_dir.x);
  var lit_edge_len: f32;
  if (glass.shape_type == 1u) { lit_edge_len = max(length(hs * abs(lit_edge_dir)), 1.0); }
  else { lit_edge_len = max(dot(hs, abs(lit_edge_dir)), 1.0); }

  // Thinner rim widths than CrystalKit (0.06/0.25 vs 0.10/0.40)
  let rim_width = max(lit_edge_len * 0.06, 3.0);
  let gleam_width = max(lit_edge_len * 0.25, 8.0);

  // Fresnel-modulated widths (non-cursor path)
  let ndl = dot(surface_normal / max(glass.size, vec2f(1.0)), light_dir);
  let fresnel_graze = 1.0 - abs(ndl);
  let fg2 = fresnel_graze * fresnel_graze;
  let f_rim_w = rim_width * mix(0.3, 1.5, fg2);
  let f_gleam_w = gleam_width * mix(0.4, 1.3, fg2);

  let edge_fade = smoothstep(0.0, 1.0, interior_distance);
  let edge_prox_norm = clamp(interior_distance / max(mh * 0.5, 1.0), 0.0, 1.0);
  let fresnel_edge_mask = 1.0 - smoothstep(0.0, 0.35, edge_prox_norm);
  let fresnel_boost = mix(0.5, 1.2, fg2 * fresnel_edge_mask);

  let bs_val = mix(0.25, 1.0, lband);
  let ambient_base = 0.3;
  let li_bright = li;

  var light_contrib = vec3f(0.0);

  // Always compute both paths, blend by cursor_active * activation.
  // cursor_active smoothly eases 0→1 on enter, 1→0 on leave.
  // activation is a spatial Gaussian (cursor distance to element center).

  // ── Fixed angular lighting (always computed) ──────────────────────
  var fixed_light = vec3f(0.0);
  {
    let s_rim_w_f = max(mix(0.35, rim_width * bs_val, 1.0), 1.5);
    let s_gleam_w_f = max(mix(0.75, gleam_width * bs_val, 1.0), 3.0);
    let s_rim_fo_f = exp(-interior_distance * interior_distance / (s_rim_w_f * s_rim_w_f));
    let s_gleam_fo_f = exp(-interior_distance * interior_distance / (s_gleam_w_f * s_gleam_w_f));

    // For SDF shapes: hotspot based on surface normal alignment with light.
    // For analytic shapes (all types): center-relative angle hotspot.
    var hotspot_f: f32;
    var gleam_spot_f: f32;
    if (use_sdf) {
      let ndl_hot = max(dot(surface_normal, light_dir), 0.0);
      hotspot_f = pow(ndl_hot, mix(4.0, 1.5, li));
      gleam_spot_f = pow(ndl_hot, mix(3.0, 1.0, li));
    } else {
      let angle_delta = pixel_angle - glass.light_angle;
      let wrapped_a = angle_delta - 6.2831853 * floor((angle_delta + 3.1415927) / 6.2831853);
      let ang_cos = cos(wrapped_a);
      hotspot_f = pow(max(ang_cos, 0.0), mix(8.0, 2.0, li));
      gleam_spot_f = pow(max(ang_cos, 0.0), mix(5.0, 1.0, li));
    }

    let baseline_f = ambient_base * s_rim_fo_f * edge_fade * vls * 0.6;
    let directional_f = hotspot_f * s_rim_fo_f * edge_fade * vls * 0.85 * li_bright;
    let gleam_f = gleam_spot_f * s_gleam_fo_f * edge_fade * vls * 0.25 * li_bright;

    fixed_light = (baseline_f + directional_f + gleam_f) * vec3f(1.0, 1.0, 1.05);
  }

  // ── Cursor-aware lighting (always computed, blended by activation) ──
  var cursor_light = vec3f(0.0);
  var cursor_blend: f32 = 0.0;
  {
    let dist_to_cursor = length(pixel_world - glass.cursor_pos);

    // Proximity Gaussian: how close is cursor to this pixel
    let base_falloff = max(length(hs) * 0.45, 120.0);
    let falloff_scale = base_falloff * mix(0.3, 1.0, li);
    let proximity = exp(-dist_to_cursor * dist_to_cursor / (falloff_scale * falloff_scale));

    // Activation gate: element-level fade when cursor is far from center
    let cursor_to_center = length(glass.cursor_pos - glass.element_center);
    let activation_radius = length(hs);
    let activation = exp(-cursor_to_center * cursor_to_center / (activation_radius * activation_radius));

    // Rim band widths for cursor mode
    let s_rim_w = max(mix(0.35, rim_width * bs_val, 1.0), 1.5);
    let s_gleam_w = max(mix(0.75, gleam_width * bs_val, 1.0), 3.0);
    let s_rim_fo = exp(-interior_distance * interior_distance / (s_rim_w * s_rim_w));
    let s_gleam_fo = exp(-interior_distance * interior_distance / (s_gleam_w * s_gleam_w));

    // Baseline: always-visible ambient rim, boosted near cursor
    let baseline_floor = ambient_base * s_rim_fo * edge_fade * vls * 0.6;
    let baseline = max(baseline_floor * 0.7, baseline_floor * activation);

    // Directional: for SDF shapes, edges facing the cursor glow (surface
    // normal alignment). For analytic shapes, proximity Gaussian (classic).
    var directional: f32;
    var gleam_val: f32;
    if (use_sdf) {
      let toward_cursor = glass.cursor_pos - pixel_world;
      let tc_len = length(toward_cursor);
      let cursor_dir = select(vec2f(0.0, -1.0), toward_cursor / tc_len, tc_len > 0.001);
      let ndl_cursor = max(dot(surface_normal, cursor_dir), 0.0);
      let facing = pow(ndl_cursor, 2.0);
      directional = facing * proximity * s_rim_fo * edge_fade * activation * vls * 0.85 * li_bright;
      let gleam_scale = falloff_scale * 1.8;
      let gleam_prox = exp(-dist_to_cursor * dist_to_cursor / (gleam_scale * gleam_scale));
      gleam_val = facing * gleam_prox * s_gleam_fo * edge_fade * activation * vls * 0.25 * li_bright;
    } else {
      directional = proximity * s_rim_fo * edge_fade * activation * vls * 0.85 * li_bright;
      let gleam_scale = falloff_scale * 1.8;
      let gleam_prox = exp(-dist_to_cursor * dist_to_cursor / (gleam_scale * gleam_scale));
      gleam_val = gleam_prox * s_gleam_fo * edge_fade * activation * vls * 0.25 * li_bright;
    }

    cursor_light += (baseline + directional + gleam_val) * vec3f(1.0, 1.0, 1.05);
    cursor_blend = glass.cursor_active * activation;

    // ── Edge-tracing ghost for stars (concave — binary search splinters) ──
    if (!use_sdf && glass.shape_type == 3u) {
      let tc_local_s = glass.cursor_pos - glass.element_center;
      let tc_d_s = length(tc_local_s);
      let tc_ax_s = select(vec2f(0.0, -1.0), tc_local_s / tc_d_s, tc_d_s > 0.001);

      let facing_s = max(dot(surface_normal, tc_ax_s), 0.0);
      let facing_pow_s = pow(facing_s, 1.5);

      let ghost_bs_s = mix(0.25, 1.0, lband);
      let edge_band_w_s = mix(0.08, 0.30, lband) * mh;
      let edge_mask_s = exp(-interior_distance * interior_distance / max(edge_band_w_s * edge_band_w_s, 1.0));

      let core_r_s = max(mh * 0.40 * ghost_bs_s, 24.0);
      let core_fo_s = exp(-interior_distance * interior_distance / (core_r_s * core_r_s));
      let glow_r_s = max(mh * 1.2 * ghost_bs_s, 48.0);
      let glow_fo_s = exp(-interior_distance * interior_distance / (glow_r_s * glow_r_s));

      let base_mul_s = activation * li_bright * vls * 1.3;
      cursor_light += (vec3f(core_fo_s * facing_pow_s * base_mul_s * 2.0)
                     + vec3f(glow_fo_s * facing_pow_s * base_mul_s * 0.6)) * edge_mask_s;
    }

    // ── Edge-pinned ghost streaks (convex analytic shapes: rect, ellipse, polygon) ──
    if (!use_sdf && glass.shape_type != 3u) {
      let cursor_local = glass.cursor_pos - glass.element_center;
      let cursor_dist = length(cursor_local);
      let axis_dir = select(vec2f(0.0, -1.0), cursor_local / cursor_dist, cursor_dist > 0.001);

      let orb_prox = activation;
      let diffuse_thresh = mh * 0.35;
      let diffuse = 1.0 - smoothstep(0.0, diffuse_thresh, cursor_dist);
      let diffuse_tangent = mix(1.0, 4.0, diffuse);

      // Edge band mask: confine ghosts to shape boundary
      let band_base = mix(0.04, 0.20, lband);
      let band_diffused = mix(0.10, 0.35, lband);
      let edge_band_w = mix(band_base, band_diffused, diffuse) * mh;
      let edge_band_mask = exp(-interior_distance * interior_distance / max(edge_band_w * edge_band_w, 1.0));
      let diffuse_squeeze = mix(1.0, 0.4, diffuse);
      let edge_squish = mix(1.0, 3.5, ep);

      // Binary search: find edge intersections along cursor axis
      var edge_near = vec2f(0.0);
      var edge_far = vec2f(0.0);
      var lo: f32; var hi: f32; var mid_val: f32;

      lo = 0.0; hi = length(hs) * 1.2;
      for (var s = 0; s < 8; s++) {
        mid_val = (lo + hi) * 0.5;
        if (sd_shape(axis_dir * mid_val, hs, radii) > 0.0) { hi = mid_val; } else { lo = mid_val; }
      }
      edge_near = axis_dir * ((lo + hi) * 0.5);

      lo = 0.0; hi = length(hs) * 1.2;
      for (var s = 0; s < 8; s++) {
        mid_val = (lo + hi) * 0.5;
        if (sd_shape(-axis_dir * mid_val, hs, radii) > 0.0) { hi = mid_val; } else { lo = mid_val; }
      }
      edge_far = -axis_dir * ((lo + hi) * 0.5);

      // Ghost tangents from SDF gradient at edge points
      let gd: f32 = 3.0;
      let g_near_grad = vec2f(
        sd_shape(edge_near + vec2f(gd, 0), hs, radii) - sd_shape(edge_near + vec2f(-gd, 0), hs, radii),
        sd_shape(edge_near + vec2f(0, gd), hs, radii) - sd_shape(edge_near + vec2f(0, -gd), hs, radii),
      );
      let g_near_n = safe_norm(g_near_grad);
      let g_near_t = vec2f(-g_near_n.y, g_near_n.x);

      let g_far_grad = vec2f(
        sd_shape(edge_far + vec2f(gd, 0), hs, radii) - sd_shape(edge_far + vec2f(-gd, 0), hs, radii),
        sd_shape(edge_far + vec2f(0, gd), hs, radii) - sd_shape(edge_far + vec2f(0, -gd), hs, radii),
      );
      let g_far_n = safe_norm(g_far_grad);
      let g_far_t = vec2f(-g_far_n.y, g_far_n.x);

      // Near ghost (toward cursor) — brighter
      {
        let to_px = lp - edge_near;
        let along = dot(to_px, g_near_t);
        let across = dot(to_px, g_near_n);
        let n_comp = dot(to_px, g_near_n);
        let t_comp = dot(to_px, g_near_t);
        let edge_d2 = (n_comp * edge_squish) * (n_comp * edge_squish) + t_comp * t_comp;

        let ghost_bs = mix(0.25, 1.0, lband);
        let core_r = max(mh * 0.40 * diffuse_tangent * ghost_bs, 24.0);
        let c_sq = 10.0 * diffuse_squeeze;
        let core_d = along * along + (across * c_sq) * (across * c_sq);
        let core = exp(-max(edge_d2, core_d) / (core_r * core_r));

        let glow_r = max(mh * 1.0 * diffuse_tangent * ghost_bs, 48.0);
        let g_sq = max(c_sq * 0.3, 1.5);
        let glow_d = along * along + (across * g_sq) * (across * g_sq);
        let glow = exp(-max(edge_d2, glow_d) / (glow_r * glow_r));

        let base_mul = orb_prox * li_bright * vls * 1.3;
        cursor_light += (vec3f(core * base_mul * 2.0) + vec3f(glow * base_mul * 0.6)) * edge_band_mask;
      }

      // Far ghost (away from cursor) — dimmer
      {
        let to_px = lp - edge_far;
        let along = dot(to_px, g_far_t);
        let across = dot(to_px, g_far_n);
        let n_comp = dot(to_px, g_far_n);
        let t_comp = dot(to_px, g_far_t);
        let edge_d2 = (n_comp * edge_squish) * (n_comp * edge_squish) + t_comp * t_comp;

        let ghost_bs = mix(0.25, 1.0, lband);
        let core_r = max(mh * 0.40 * diffuse_tangent * ghost_bs, 24.0);
        let c_sq = 10.0 * diffuse_squeeze;
        let core_d = along * along + (across * c_sq) * (across * c_sq);
        let core = exp(-max(edge_d2, core_d) / (core_r * core_r));

        let glow_r = max(mh * 1.0 * diffuse_tangent * ghost_bs, 48.0);
        let g_sq = max(c_sq * 0.3, 1.5);
        let glow_d = along * along + (across * g_sq) * (across * g_sq);
        let glow = exp(-max(edge_d2, glow_d) / (glow_r * glow_r));

        let base_mul = orb_prox * li_bright * vls * 0.9;
        cursor_light += (vec3f(core * base_mul * 2.0) + vec3f(glow * base_mul * 0.6)) * edge_band_mask;
      }
    }
  }

  // Blend: smooth crossfade between fixed and cursor lighting.
  // cursor_blend combines temporal ease (cursor_active from JS) and
  // spatial ease (activation Gaussian from cursor-to-element distance).
  light_contrib = mix(fixed_light, cursor_light, clamp(cursor_blend, 0.0, 1.0));

  // Spectral dispersion of lighting — highlights split warm/cool at edges
  // like light refracting through a glass prism. Neutral at dispersion=0.
  {
    let lit_edge_prox = 1.0 - smoothstep(0.0, fpx, interior_distance);
    let disp_strength = glass.dispersion * lit_edge_prox;
    let facing = dot(surface_normal, light_dir);
    let warm_cool = clamp(facing * 0.5 + 0.5, 0.0, 1.0);
    let spectral_tint = mix(
      vec3f(1.0 + disp_strength * 0.6, 1.0, 1.0 - disp_strength * 0.6),
      vec3f(1.0 - disp_strength * 0.6, 1.0, 1.0 + disp_strength * 0.6),
      warm_cool,
    );
    bc += light_contrib * spectral_tint;
  }

  // ── 3D Dome Lighting ────────────────────────────────────────────────
  // Treats the glass as a 3D dome surface. The height field comes from
  // interior_distance. dome_smoothing controls gradient sample width,
  // dome_scale controls how far the curvature extends into the shape.
  {
    // Refraction widens the dome shoulder and amplifies curvature —
    // higher refraction = more pronounced dome = stronger highlights
    let dome_refract = 1.0 + glass.refraction_strength * 1.5;
    let dome_height = smoothstep(0.0, max(mh * glass.dome_scale * dome_refract, 1.0), interior_distance);
    let edge_steepness = (1.0 - dome_height) * mix(1.0, 1.8, glass.refraction_strength);

    // Smooth gradient for dome normal — wider delta than refraction to eliminate
    // visible cusps at polygon vertices. Refraction keeps 1.5px for crispness;
    // dome uses dome_smoothing (default 5px) for smoothness.
    let dome_delta = max(glass.dome_smoothing, 1.0);

    var dome_sg: vec2f;
    if (use_sdf) {
      let tex_dims_d = vec2f(textureDimensions(mask_tex));
      let txl_d = dome_delta / max(tex_dims_d, vec2f(1.0));
      let d_dr = textureSample(mask_tex, bg_sampler, in.uv + vec2f(txl_d.x, 0.0)).r;
      let d_dl = textureSample(mask_tex, bg_sampler, in.uv + vec2f(-txl_d.x, 0.0)).r;
      let d_du = textureSample(mask_tex, bg_sampler, in.uv + vec2f(0.0, -txl_d.y)).r;
      let d_dd = textureSample(mask_tex, bg_sampler, in.uv + vec2f(0.0, txl_d.y)).r;
      dome_sg = vec2f(d_dr - d_dl, d_dd - d_du);
    } else {
      let d_dr = sd_shape(lp + vec2f(dome_delta, 0.0), hs, radii);
      let d_dl = sd_shape(lp + vec2f(-dome_delta, 0.0), hs, radii);
      let d_du = sd_shape(lp + vec2f(0.0, -dome_delta), hs, radii);
      let d_dd = sd_shape(lp + vec2f(0.0, dome_delta), hs, radii);
      dome_sg = vec2f(d_dr - d_dl, d_dd - d_du);
    }
    let dome_sgm = length(dome_sg);
    var smooth_normal: vec2f;
    if (glass.shape_type >= 2u && !use_sdf) {
      // Blend dome gradient toward centroid at medial axis to prevent seams
      let dome_edge_n = select(vec2f(0.0, -1.0), dome_sg / dome_sgm, dome_sgm > 1e-5);
      let dome_grad_conf = smoothstep(0.01, 0.20, dome_sgm);
      smooth_normal = normalize(mix(-safe_norm(lp), dome_edge_n, dome_grad_conf));
    } else {
      smooth_normal = select(vec2f(0.0, -1.0), dome_sg / dome_sgm, dome_sgm > 1e-5);
    }

    // 3D dome normal from smooth gradient + dome curvature
    let dome_z = mix(0.3, 2.0, dome_height);
    let dome_normal = normalize(vec3f(smooth_normal * edge_steepness * 2.5, dome_z));

    // Light direction for dome (reuse light_dir from rim lighting)
    let light_3d = normalize(vec3f(light_dir * 0.7, 0.7)); // 45° above surface
    let view_dir = vec3f(0.0, 0.0, 1.0);
    let half_vec = normalize(light_3d + view_dir);

    let n_dot_l = max(dot(dome_normal, light_3d), 0.0);
    let n_dot_h = max(dot(dome_normal, half_vec), 0.0);
    let shininess = mix(4.0, 12.0, li);
    let dome_specular = pow(n_dot_h, shininess);
    let dome_fresnel = pow(1.0 - dome_normal.z, 2.0);
    let dome_rim = exp(-interior_distance * interior_distance / (max(mh * 0.06, 3.0) * max(mh * 0.06, 3.0)));

    // Cursor proximity boost for dome
    var dome_cursor_mul: f32 = 1.0;
    if (glass.cursor_active > 0.5) {
      let dome_dist = length(pixel_world - glass.cursor_pos);
      let dome_falloff = max(length(hs) * 0.8, 80.0);
      let dome_prox = exp(-dome_dist * dome_dist / (dome_falloff * dome_falloff));
      dome_cursor_mul = 1.0 + dome_prox * glass.cursor_active * 3.0;
    }

    // Base ambient extends into center (dome_height=1 at center) to prevent dimple
    let dome_ambient = (dome_rim * 0.12 + dome_height * 0.04) * vls;
    let dome_diffuse = n_dot_l * edge_steepness * 0.25 * li * vls * dome_cursor_mul;
    let dome_spec_contrib = dome_specular * edge_steepness * 0.4 * li * vls * dome_cursor_mul;
    let dome_fresnel_contrib = dome_fresnel * dome_rim * 0.15 * vls * dome_cursor_mul;

    let dome_light_raw = (dome_ambient + dome_diffuse + dome_spec_contrib + dome_fresnel_contrib)
                       * mix(0.5, 1.5, lband);

    // Dome spectral split — prismatic color at glass edges
    let dome_disp = glass.dispersion * edge_steepness;
    let dome_facing = dot(smooth_normal, light_dir.xy);
    let dome_wc = clamp(dome_facing * 0.5 + 0.5, 0.0, 1.0);
    let dome_spectral = mix(
      vec3f(1.0 + dome_disp * 0.5, 1.0, 1.0 - dome_disp * 0.5),
      vec3f(1.0 - dome_disp * 0.5, 1.0, 1.0 + dome_disp * 0.5),
      dome_wc,
    );
    bc += dome_light_raw * dome_spectral * vec3f(1.0, 1.0, 1.05);

    // Environment gleam — dome curvature catches surrounding brightness
    let env_offset = dome_normal.xy * 0.2 * glass.refraction_strength;
    let env_uv = clamp(buv + env_offset, vec2f(0.001), vec2f(0.999));
    let env_sample = textureSample(blurred_bg, bg_sampler, env_uv).rgb;
    let env_lum = dot(env_sample, vec3f(0.2126, 0.7152, 0.0722));
    let env_gleam = env_lum * env_lum * edge_steepness * dome_fresnel;
    bc += vec3f(1.0, 1.0, 0.98) * env_gleam * 0.5 * li;
  }

  bc = clamp(bc, vec3f(0.0), vec3f(1.0));
  return vec4f(bc * shape_mask, shape_mask);
}
