# Crystal

GPU-accelerated glass effects library for Omnidea. WebGPU, TypeScript.

## Key Docs
- `README.md` — overview, quick start, all features with examples
- `SDK.md` — complete API reference (every type, method, property)
- `demo/` — interactive demo with all shapes and controls

## Architecture

### Core files
- `src/crystal.ts` — main API: `Crystal` class + `CrystalElement` + shape factories
- `src/core/types.ts` — `FacetStyle`, `ShapeDescriptor`, presets, blur config
- `src/backends/webgpu.ts` — WebGPU backend: composes effects (blur, SDF) and materials (glass)
- `src/materials/glass.ts` — glass material renderer (blurred backdrop + SDF → glass composite)
- `src/effects/blur.ts` — Kawase multi-pass blur effect
- `src/effects/sdf.ts` — JFA signed distance field generator

### Shaders (WGSL)
- `src/shaders/wgsl/glass-composite.wgsl` — main glass shader (ported from CrystalKit/Holodeck/GlassShader.swift)
- `src/shaders/wgsl/kawase-blur.wgsl` — Kawase blur
- `src/shaders/wgsl/blit.wgsl` — texture blit for glass-on-glass compositing (crop, accumulate, present)
- `src/shaders/wgsl/jfa-seed.wgsl` — JFA seed pass (boundary pixel identification)
- `src/shaders/wgsl/jfa-flood.wgsl` — JFA flood pass (nearest boundary propagation)
- `src/shaders/wgsl/jfa-distance.wgsl` — JFA distance extraction (Voronoi → signed distance + height)

## Key Concepts
- **Glass rendering**: blurred backdrop + SDF shape → refraction, dispersion, frost, dome lighting
- **Analytic shapes**: rect, ellipse, polygon, star — evaluated mathematically in the shader (no SDF texture needed)
- **Custom shapes**: text, SVG paths — rendered to alpha mask → JFA SDF texture
- **Cursor-aware lighting**: smooth crossfade lighting that follows the cursor

## Gotchas
- Blur passes share a single command encoder — each pass needs its own uniform buffer. Writing to a shared buffer breaks blur quality.
- `textureSample` in WGSL requires uniform control flow. The shader can't conditionally skip spectral sampling per-pixel.
- SDF textures are generated once at element creation (JFA). Analytic shapes have no SDF texture — they evaluate mathematically in the shader.
