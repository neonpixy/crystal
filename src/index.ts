// @omnidea/crystal — Visual effects toolkit for Omninet programs

// ── High-level API (what program authors use) ───────────────────────────
export { Crystal, CrystalElement } from './crystal.js';
export type { RectOptions, EllipseOptions, PolygonOptions, StarOptions, TextOptions, SVGOptions, PathOptions } from './crystal.js';

// ── Core types ──────────────────────────────────────────────────────────
export type { CrystalColor, CornerRadii, ShapeDescriptor, LightSource, FacetStyle } from './core/types.js';
export { uniformRadii, shapeType, facetStyle, FacetPresets, kawasePassOffsets, frostToBlurRadius } from './core/types.js';

// ── Low-level (for advanced use / custom materials) ─────────────────────
export { KawaseBlur } from './effects/blur.js';
export { SDFGenerator } from './effects/sdf.js';
export type { SDFResult } from './effects/sdf.js';
export { GlassRenderer } from './materials/glass.js';
export type { GlassRenderOptions } from './materials/glass.js';
