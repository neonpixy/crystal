// Core types for @omnidea/crystal
// Ported from CrystalKit/Facet/CrystalGlassStyle.swift and ShapeDescriptor.swift

// ── Color ───────────────────────────────────────────────────────────────

/** RGBA color with values in [0, 1]. */
export interface CrystalColor {
  r: number;
  g: number;
  b: number;
  a: number;
}

// ── Shape Descriptors ───────────────────────────────────────────────────

/** Per-corner radii for rounded rectangles. */
export interface CornerRadii {
  topLeft: number;
  topRight: number;
  bottomRight: number;
  bottomLeft: number;
}

export function uniformRadii(radius: number): CornerRadii {
  return { topLeft: radius, topRight: radius, bottomRight: radius, bottomLeft: radius };
}

export type ShapeDescriptor =
  | { type: 'roundedRect'; cornerRadii: CornerRadii; smoothing: number }
  | { type: 'capsule' }
  | { type: 'circle' }
  | { type: 'ellipse' }
  | { type: 'polygon'; sides: number; cornerRadius: number }
  | { type: 'star'; points: number; innerRadius: number; outerRadius: number; cornerRadius: number; innerCornerRadius: number };

/** Metal shader shapeType mapping. 0=rect, 1=ellipse, 2=polygon, 3=star. */
export function shapeType(shape: ShapeDescriptor): number {
  switch (shape.type) {
    case 'roundedRect': return 0;
    case 'capsule':
    case 'circle':
    case 'ellipse': return 1;
    case 'polygon': return 2;
    case 'star': return 3;
  }
}

// ── Light Source ─────────────────────────────────────────────────────────

export type LightSource =
  | { type: 'fixed' }
  | { type: 'cursor'; falloffRadius: number | null; baseIntensity: number };

// ── Facet Style ─────────────────────────────────────────────────────────

/**
 * Glass material properties. All numeric values in [0, 1] unless noted.
 * Direct port from CrystalKit's FacetStyle.
 */
export interface FacetStyle {
  /** How the light direction is determined. */
  lightSource: LightSource;

  /** Glass material variant: 'regular' or 'clear'. */
  variant: 'regular' | 'clear';

  /** Optional tint color for the glass surface. */
  tintColor: CrystalColor | null;

  /** Tint blending amount (0-1). Only applies when tintColor is set. */
  tintOpacity: number;

  /** How much background content bends through the glass (0-1). */
  refraction: number;

  /** How much the background is blurred/obscured (0-1). 0=clear, 1=frosted. */
  frost: number;

  /** Chromatic color separation at glass edges (0-1). */
  dispersion: number;

  /** Magnification depth of the glass lens (0-1). */
  depth: number;

  /** Radial barrel distortion of the background (0-1). */
  splay: number;

  /** Rotation angle of the light source (0-1 maps to 0-360 degrees). */
  lightRotation: number;

  /** Intensity of rim light and inner shadow (0-1). */
  lightIntensity: number;

  /** Gradient falloff of the rim light band (0-1). 0=sharp, 1=soft. */
  lightBanding: number;

  /** How far refraction extends inward from shape edges (0-1). */
  edgeWidth: number;

  /** Adaptive per-pixel tinting based on backdrop luminance. Dark backdrop brightens, light backdrop darkens. Ensures readability. */
  resonance: boolean;

  /** Dome lighting smoothness (1-20px). Low = crisp crystal facets, high = soft glass. Default 5. */
  domeSmoothing: number;

  /** Dome curvature scale (0.0-0.10). Low = tight highlights near edges, high = broad highlights across surface. Default 0.05. */
  domeScale: number;

  /** World-space positions of light sources for brilliance (max 4). */
  brillianceSources: [number, number][];
}

// ── Presets (matching CrystalKit exactly) ───────────────────────────────

const BASE: FacetStyle = {
  lightSource: { type: 'fixed' },
  variant: 'regular',
  tintColor: null,
  tintOpacity: 0.0,
  refraction: 0.35,
  frost: 0.5,
  dispersion: 0.15,
  depth: 0.0,
  splay: 0.0,
  lightRotation: 0.6,
  lightIntensity: 0.6,
  lightBanding: 0.5,
  edgeWidth: 0.05,
  resonance: false,
  domeSmoothing: 5,
  domeScale: 0.05,
  brillianceSources: [],
};

export function facetStyle(overrides?: Partial<FacetStyle>): FacetStyle {
  return { ...BASE, ...overrides };
}

export const FacetPresets = {
  /** Standard glass with default parameters. */
  regular: facetStyle(),

  /** Clear/transparent glass with reduced blur and refraction. */
  clear: facetStyle({ variant: 'clear', refraction: 0.2, frost: 0.3 }),

  /** Subtle glass — barely-there frosting and gentle refraction. */
  subtle: facetStyle({ refraction: 0.15, frost: 0.3, dispersion: 0.08, lightIntensity: 0.4 }),

  /** Heavy frost — strong blur, visible refraction. Bathroom glass. */
  frosted: facetStyle({ refraction: 0.4, frost: 0.85, dispersion: 0.2, lightIntensity: 0.7 }),
} as const;

// ── Blur Configuration ──────────────────────────────────────────────────

/**
 * Kawase blur pass offsets for a given blur radius.
 * Matches CrystalKit's FrostHolodeck.passOffsets exactly.
 */
export function kawasePassOffsets(radius: number): number[] {
  if (radius < 1) return [];
  if (radius < 4) return [0, 1];
  if (radius < 8) return [0, 1, 2];
  if (radius < 16) return [0, 1, 2, 2];
  if (radius < 32) return [0, 1, 2, 2, 3];
  if (radius < 48) return [0, 1, 2, 3, 4, 4];
  if (radius < 70) return [0, 1, 2, 3, 4, 4, 5];
  if (radius < 90) return [0, 1, 2, 3, 4, 5, 6, 7];
  if (radius < 150) return [0, 1, 2, 3, 4, 5, 6, 7, 8];
  if (radius < 250) return [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
  if (radius < 350) return [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
  return [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
}

/**
 * Convert frost level (0-1) to blur radius in pixels.
 * Matches CrystalKit's exponential curve: 0→0px, 0.5→36px, 1.0→260px.
 */
export function frostToBlurRadius(frost: number): number {
  if (frost <= 0) return 0;
  // Exponential curve matching CrystalKit
  return Math.pow(frost, 2.5) * 260;
}
