# Crystal SDK Reference

Complete API reference for `@omnidea/crystal`.

## Crystal (main class)

### `Crystal.init(): Promise<Crystal | null>`
Initialize Crystal with WebGPU. Returns `null` if WebGPU is unavailable. Automatically enables cursor tracking.

### `crystal.setBackdrop(source: HTMLCanvasElement | HTMLImageElement | ImageBitmap): void`
Set the backdrop for glass transparency. The glass effect shows blurred/refracted content from this source. Must be called before rendering.

### `crystal.renderAll(): void`
Render all elements with glass-on-glass compositing. Elements are sorted by z-index and composited back-to-front. Uses a single command encoder and single GPU submit per frame. Call after any position, style, or backdrop change.

### `crystal.requestRender(): void`
Schedule a batched render on the next animation frame. Multiple calls per frame collapse into a single `renderAll()`.

### `crystal.invalidateBackdrop(): void`
Mark the backdrop as changed. Call after modifying a backdrop canvas's contents to force re-upload on next render.

### `crystal.destroy(): void`
Release all GPU resources and remove canvases from DOM.

---

## Shape Factories

All return `CrystalElement`. Analytic shapes use mathematical SDFs (instant). Text/SVG/path generate SDF textures via Jump Flood Algorithm.

### `crystal.rect(opts: RectOptions): CrystalElement`
```typescript
interface RectOptions {
  width: number;
  height: number;
  cornerRadius?: number;  // default 0
  smoothing?: number;     // iOS-style corner smoothing, default 0
  style?: Partial<FacetStyle>;
}
```

### `crystal.ellipse(opts: EllipseOptions): CrystalElement`
```typescript
interface EllipseOptions {
  width: number;
  height: number;
  style?: Partial<FacetStyle>;
}
```

### `crystal.polygon(opts: PolygonOptions): CrystalElement`
```typescript
interface PolygonOptions {
  width: number;
  height: number;
  sides: number;          // 3+ (3=triangle, 6=hexagon, etc.)
  cornerRadius?: number;  // default 0
  style?: Partial<FacetStyle>;
}
```

### `crystal.star(opts: StarOptions): CrystalElement`
```typescript
interface StarOptions {
  width: number;
  height: number;
  points: number;         // number of star points
  innerRadius?: number;   // inner radius ratio (0-1)
  cornerRadius?: number;  // outer corner radius, default 0
  style?: Partial<FacetStyle>;
}
```

### `crystal.text(text: string, opts: TextOptions): CrystalElement`
Renders text as a glass shape via SDF texture. Size determined by text metrics.
```typescript
interface TextOptions {
  font: string;          // CSS font string
  style?: Partial<FacetStyle>;
  sdfScale?: number;     // supersampling scale (default 4, higher = smoother)
}
```

### `await crystal.svg(svg: string, opts: SVGOptions): Promise<CrystalElement>`
Renders SVG as a glass shape. Async because SVG rasterization is async.
```typescript
interface SVGOptions {
  width: number;
  height: number;
  padding?: number;      // default 10
  style?: Partial<FacetStyle>;
  sdfScale?: number;
}
```

### `crystal.path(draw: (ctx: CanvasRenderingContext2D, width: number, height: number) => void, opts: PathOptions): CrystalElement`
Custom shapes via canvas drawing commands.
```typescript
interface PathOptions {
  width: number;
  height: number;
  style?: Partial<FacetStyle>;
  sdfScale?: number;
}
```

---

## CrystalElement

### Properties

| Property | Type | Description |
|----------|------|-------------|
| `element` | `HTMLCanvasElement` | DOM canvas. Append to document, position with CSS. |
| `width` | `number` | Element width in CSS px (readonly) |
| `height` | `number` | Element height in CSS px (readonly) |
| `x` | `number` | Current left position (readonly getter) |
| `y` | `number` | Current top position (readonly getter) |
| `style` | `FacetStyle` | Current style (readonly getter) |

### Methods

#### `setPosition(x: number, y: number): void`
Set the element's CSS position (left/top).

#### `setViewportPosition(x: number, y: number): void`
Set viewport position for backdrop sampling, decoupled from CSS positioning.

#### `setStyle(style: Partial<FacetStyle>): void`
Update glass material properties. Call `crystal.renderAll()` after.

#### `promote(): void`
Move to the top of the z-order. The next `renderAll()` will render this element on top, with all lower glass elements visible in its backdrop.

#### `render(): void`
Render this element individually (outside of `renderAll()`).

#### `destroy(): void`
Remove from DOM and release GPU resources.

---

## FacetStyle

All numeric values 0-1 unless noted.

```typescript
interface FacetStyle {
  frost: number;              // backdrop blur (0=clear, 1=heavy frost)
  refraction: number;         // background bending
  dispersion: number;         // chromatic aberration at edges
  depth: number;              // magnification zoom
  splay: number;              // barrel distortion
  edgeWidth: number;          // refraction falloff from edges

  lightRotation: number;      // light angle (0-1 = 0-360 deg)
  lightIntensity: number;     // rim light / specular strength
  lightBanding: number;       // gradient falloff (0=sharp, 1=soft)
  domeSmoothing: number;      // dome gradient width, 1-20px (default 5)
  domeScale: number;          // dome curvature, 0.0-0.10 (default 0.05)

  resonance: boolean;         // adaptive per-pixel tinting from backdrop luminance

  variant: 'regular' | 'clear';
  tintColor: CrystalColor | null;
  tintOpacity: number;

  lightSource: LightSource;
  brillianceSources: [number, number][];
}
```

### LightSource

```typescript
type LightSource =
  | { type: 'fixed' }
  | { type: 'cursor'; falloffRadius: number | null; baseIntensity: number };
```

### FacetPresets

```typescript
FacetPresets.regular  // standard glass
FacetPresets.clear    // transparent, reduced blur
FacetPresets.subtle   // barely-there frosting
FacetPresets.frosted  // heavy frost, bathroom glass
```

---

## Low-Level Exports

For custom pipelines or advanced use:

```typescript
import { KawaseBlur, SDFGenerator } from '@omnidea/crystal';
import type { SDFResult } from '@omnidea/crystal';
import { facetStyle, frostToBlurRadius, kawasePassOffsets, shapeType, uniformRadii } from '@omnidea/crystal';
```

### `KawaseBlur`
Multi-pass Kawase blur. Pre-allocated uniform buffers, ping-pong textures.

### `SDFGenerator`
Jump Flood Algorithm SDF generation from any alpha mask. Three compute passes: seed, flood (iterative Voronoi), distance extraction.

### `kawasePassOffsets(radius: number): number[]`
Returns the Kawase pass offsets for a given blur radius. Matches CrystalKit's FrostHolodeck.

### `frostToBlurRadius(frost: number): number`
Converts frost level (0-1) to blur radius in px. Exponential curve: 0=0px, 0.5=36px, 1.0=260px.

### WebGPU Backend

```typescript
import { initCrystalGPU, renderFrostedGlass, renderCustomGlass } from '@omnidea/crystal/backends/webgpu';
```

Lower-level API for direct WebGPU rendering without the `Crystal` class. Useful for integrating glass into existing WebGPU pipelines.
