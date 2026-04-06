<p align="center">
  <img src="assets/hero.jpg" alt="Crystal" width="100%" />
</p>

> **[Omnidea](https://github.com/neonpixy/omnidea)** / **[Library](https://github.com/neonpixy/library)** / **Crystal** · For AI-assisted development, see [CLAUDE.md](CLAUDE.md).

# @omnidea/crystal


GPU-accelerated glass effects for the web. Frosted glass, 3D dome lighting, chromatic dispersion — rendered via WebGPU with signed distance fields.

## Quick Start

```bash
npm install @omnidea/crystal
```

```typescript
import { Crystal } from '@omnidea/crystal';

const crystal = await Crystal.init();
if (!crystal) throw new Error('WebGPU not available');

// Set what's behind the glass
const bg = document.getElementById('bg') as HTMLCanvasElement;
crystal.setBackdrop(bg);

// Make a glass rectangle
const card = crystal.rect({ width: 300, height: 200, cornerRadius: 16 });
card.setPosition(100, 100);
document.body.appendChild(card.element);

// Render
crystal.renderAll();
```

## Shapes

Seven shape factories, each returns a `CrystalElement`:

```typescript
// Analytic SDF shapes (instant, no texture generation)
crystal.rect({ width, height, cornerRadius?, smoothing?, style? })
crystal.ellipse({ width, height, style? })
crystal.polygon({ width, height, sides, cornerRadius?, style? })
crystal.star({ width, height, points, innerRadius?, cornerRadius?, style? })

// Texture SDF shapes (generated via Jump Flood Algorithm)
crystal.text(text, { font?, style?, sdfScale? })
await crystal.svg(svgString, { width, height, padding?, style?, sdfScale? })
crystal.path(drawFn, { width, height, style?, sdfScale? })
```

## Style

Every element takes a `Partial<FacetStyle>`. All values 0-1 unless noted:

| Property | Default | What it does |
|----------|---------|-------------|
| `frost` | 0.5 | Backdrop blur (Kawase multi-pass) |
| `refraction` | 0.35 | Background bending through glass |
| `dispersion` | 0.15 | Chromatic aberration at edges (7-band spectral) |
| `depth` | 0 | Magnification/lens zoom |
| `splay` | 0 | Barrel distortion |
| `lightRotation` | 0.6 | Light angle (0-1 = 0-360 degrees) |
| `lightIntensity` | 0.6 | Rim light / specular strength |
| `lightBanding` | 0.5 | Gradient falloff (0=sharp, 1=soft) |
| `edgeWidth` | 0.05 | How far refraction extends from edges |
| `resonance` | false | Adaptive per-pixel tinting based on backdrop luminance |
| `domeSmoothing` | 5 | Dome gradient width in px (1-20) |
| `domeScale` | 0.05 | Dome curvature scale (0.0-0.10) |
| `tintColor` | null | Static tint `{ r, g, b, a }` (0-1 each) |
| `tintOpacity` | 0 | Tint strength |
| `variant` | 'regular' | `'regular'` or `'clear'` |

Four presets: `FacetPresets.regular`, `.clear`, `.subtle`, `.frosted`.

```typescript
import { FacetPresets } from '@omnidea/crystal';

const card = crystal.rect({
  width: 280, height: 160, cornerRadius: 20,
  style: { ...FacetPresets.frosted, resonance: true },
});

// Update later
card.setStyle({ frost: 0.8, dispersion: 0.3 });
crystal.renderAll();
```

## Cursor Lighting

Enabled automatically. The dome lighting follows the cursor position, creating natural specular highlights as you move over glass elements. Eases in/out smoothly.

## Glass-on-Glass Compositing

Multiple glass elements render with correct layering. Elements are sorted by z-index and composited back-to-front — each element's backdrop includes the rendered glass of all elements behind it. All compositing happens on the GPU in a single command encoder submission per frame.

```typescript
const bg = crystal.rect({ width: 400, height: 300, cornerRadius: 20 });
const fg = crystal.rect({ width: 200, height: 150, cornerRadius: 12 });
fg.promote(); // render on top
crystal.renderAll();
```

## Architecture

```
Crystal.init()
  └─ WebGPU device + WGSL pipelines

crystal.rect/ellipse/polygon/star/text/svg/path()
  └─ CrystalElement (DOM canvas + GPU textures)
     └─ Analytic SDF (rect/ellipse/polygon/star)
     └─ or JFA SDF texture (text/svg/path)

crystal.renderAll()
  ├─ Backdrop upload (CPU→GPU, only when dirty)
  ├─ GPU→GPU accumulation texture reset
  ├─ Per-element (back-to-front by z-index):
  │   ├─ Crop region from accumulation texture
  │   ├─ Kawase multi-pass blur (4-14 passes)
  │   ├─ Glass composite shader:
  │   │   ├─ SDF evaluation (analytic or JFA texture)
  │   │   ├─ Refraction from SDF gradient
  │   │   ├─ 7-band spectral dispersion
  │   │   ├─ Fresnel reflections
  │   │   ├─ 3D dome lighting + cursor tracking
  │   │   └─ Resonance tinting
  │   ├─ Blit result to accumulation texture
  │   └─ Present to element canvas
  └─ Single GPU submit for entire frame
```

## Requirements

- A browser with WebGPU support (Chrome 113+, Edge 113+, Safari 17+)
- A backdrop source (canvas or image) for the glass to look through

## Demo

```bash
npm run demo
```

Opens the interactive demo at `localhost:5173` with all shapes and controls.

## License

Licensed under the Omninet Covenant License.
