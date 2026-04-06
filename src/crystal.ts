// Crystal — High-level API for @omnidea/crystal
// The only thing program authors need to touch.
// Wraps all GPU complexity into: crystal.text(), crystal.svg(), crystal.rect(), etc.

import type { FacetStyle, ShapeDescriptor } from './core/types.js';
import { facetStyle, frostToBlurRadius, kawasePassOffsets, shapeType } from './core/types.js';
import { KawaseBlur } from './effects/blur.js';
import { SDFGenerator } from './effects/sdf.js';
import type { SDFResult } from './effects/sdf.js';

// ── Shader sources (inlined at build time via esbuild wgsl-raw plugin) ──
import KAWASE_WGSL from './shaders/wgsl/kawase-blur.wgsl';
import GLASS_WGSL from './shaders/wgsl/glass-composite.wgsl';
import JFA_SEED_WGSL from './shaders/wgsl/jfa-seed.wgsl';
import JFA_FLOOD_WGSL from './shaders/wgsl/jfa-flood.wgsl';
import JFA_DISTANCE_WGSL from './shaders/wgsl/jfa-distance.wgsl';
import BLIT_WGSL from './shaders/wgsl/blit.wgsl';

// ── Types ───────────────────────────────────────────────────────────────

export interface RectOptions {
  width: number;
  height: number;
  cornerRadius?: number;
  smoothing?: number;
  style?: Partial<FacetStyle>;
}

export interface EllipseOptions {
  width: number;
  height: number;
  style?: Partial<FacetStyle>;
}

export interface PolygonOptions {
  width: number;
  height: number;
  sides: number;
  cornerRadius?: number;
  style?: Partial<FacetStyle>;
}

export interface StarOptions {
  width: number;
  height: number;
  points: number;
  innerRadius?: number;
  cornerRadius?: number;
  style?: Partial<FacetStyle>;
}

export interface TextOptions {
  font: string;
  style?: Partial<FacetStyle>;
  /** SDF supersampling scale (default 2). Higher = smoother edges. */
  sdfScale?: number;
}

export interface SVGOptions {
  width: number;
  height: number;
  padding?: number;
  style?: Partial<FacetStyle>;
  sdfScale?: number;
}

export interface PathOptions {
  width: number;
  height: number;
  style?: Partial<FacetStyle>;
  sdfScale?: number;
}

// ── CrystalElement ──────────────────────────────────────────────────────

export class CrystalElement {
  /** The DOM canvas element. Position it however you want (CSS, flexbox, absolute). */
  readonly element: HTMLCanvasElement;
  readonly width: number;
  readonly height: number;

  /** @internal */ _crystal: Crystal;
  /** @internal */ _style: FacetStyle;
  /** @internal */ _shape: ShapeDescriptor;
  /** @internal */ _gpuCtx: GPUCanvasContext;
  /** @internal */ _regionCanvas: HTMLCanvasElement;
  /** @internal */ _regionCtx: CanvasRenderingContext2D;
  /** @internal */ _regionTex: GPUTexture;
  /** @internal */ _ping: GPUTexture;
  /** @internal */ _pong: GPUTexture;
  /** @internal */ _sdfTex: GPUTexture | null = null;
  /** @internal */ _sdfScale: number = 1;
  /** @internal */ _useSDF: boolean = false;
  /** @internal */ _zIndex: number = 0;
  /** @internal */ _offscreenTex: GPUTexture;
  /** @internal */ _viewportX: number = 0;
  /** @internal */ _viewportY: number = 0;
  /** @internal */ _uniformBuf: GPUBuffer;
  /** @internal */ _cropBuf: GPUBuffer;
  /** @internal */ _accBlitBuf: GPUBuffer;
  /** @internal */ _presentBuf: GPUBuffer;
  /** @internal */ _lastRenderX: number = -9999;
  /** @internal */ _lastRenderY: number = -9999;
  /** @internal */ _lastBlurResult: GPUTexture | null = null;
  /** @internal */ _dpr: number = 1;
  /** Whether this element is visible in the viewport. Invisible elements are skipped by renderAll(). */
  _visible: boolean = true;
  /** Whether this element has been rendered at least once. Used to force first render during scroll. */
  _rendered: boolean = false;
  /** @internal — Pre-allocated typed arrays to avoid per-frame allocation in hot path. */
  _cropSrc: Float32Array = new Float32Array(4);
  _cropDst: Float32Array = new Float32Array([0, 0, 1, 1]);
  _accRect: Float32Array = new Float32Array(8);
  _presentRect: Float32Array = new Float32Array([0, 0, 1, 1, 0, 0, 1, 1]);

  /** @internal */
  constructor(crystal: Crystal, width: number, height: number, shape: ShapeDescriptor, style: FacetStyle) {
    this._crystal = crystal;
    this.width = width;
    this.height = height;
    this._shape = shape;
    this._style = style;

    // DPR-aware rendering — textures at device pixel resolution for Retina sharpness
    const dpr = window.devicePixelRatio || 1;
    this._dpr = dpr;
    const pw = Math.round(width * dpr);
    const ph = Math.round(height * dpr);

    // Create DOM canvas at device pixel resolution
    this.element = document.createElement('canvas');
    this.element.width = pw;
    this.element.height = ph;
    this.element.style.cssText = 'touch-action:none; transform:translateZ(0);';

    // WebGPU context
    this._gpuCtx = this.element.getContext('webgpu')!;
    this._gpuCtx.configure({
      device: crystal._device,
      format: crystal._format,
      alphaMode: 'premultiplied',
    });

    // Region capture canvas at device pixel resolution
    this._regionCanvas = document.createElement('canvas');
    this._regionCanvas.width = pw;
    this._regionCanvas.height = ph;
    this._regionCtx = this._regionCanvas.getContext('2d')!;

    // GPU textures at device pixel resolution
    const device = crystal._device;
    const texUsage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT;
    this._regionTex = device.createTexture({ size: { width: pw, height: ph }, format: 'rgba8unorm', usage: texUsage });
    this._ping = device.createTexture({ size: { width: pw, height: ph }, format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT });
    this._pong = device.createTexture({ size: { width: pw, height: ph }, format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT });
    this._offscreenTex = device.createTexture({ size: { width: pw, height: ph }, format: crystal._format, usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT });

    // Persistent GPU buffers (reused every render — no per-frame allocation)
    const bufUsage = GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST;
    this._uniformBuf = device.createBuffer({ size: 176, usage: bufUsage });
    this._cropBuf = device.createBuffer({ size: 32, usage: bufUsage });
    this._accBlitBuf = device.createBuffer({ size: 32, usage: bufUsage });
    this._presentBuf = device.createBuffer({ size: 32, usage: bufUsage });
  }

  /** Update the glass style. Call render() after to see changes. */
  setStyle(style: Partial<FacetStyle>): void {
    this._style = facetStyle({ ...this._style, ...style });
  }

  /** Get the current style. */
  get style(): FacetStyle { return this._style; }

  /** Set position (for backdrop capture). Also sets CSS position and DOM z-index. */
  setPosition(x: number, y: number): void {
    this.element.style.left = x + 'px';
    this.element.style.top = y + 'px';
  }

  /** Set viewport position for backdrop sampling (decoupled from CSS positioning). */
  setViewportPosition(x: number, y: number): void {
    this._viewportX = x;
    this._viewportY = y;
  }

  /** Get current position. */
  get x(): number { return parseInt(this.element.style.left) || 0; }
  get y(): number { return parseInt(this.element.style.top) || 0; }

  /** Promote to top z-order. The next renderAll() will render this element
   *  on top, with all lower glass elements visible in its backdrop. */
  promote(): void {
    const maxZ = Math.max(0, ...this._crystal._elements.map(e => e._zIndex));
    this._zIndex = maxZ + 1;
    this.element.style.zIndex = String(this._zIndex);
    this._crystal._sortedCache = null;
  }

  /** Render the glass effect. Captures backdrop at current position. */
  render(): void {
    this._crystal._renderElement(this);
  }

  /** Remove from DOM and release GPU resources. */
  destroy(): void {
    this.element.remove();
    this._regionTex.destroy();
    this._ping.destroy();
    this._pong.destroy();
    if (this._sdfTex) this._sdfTex.destroy();
    this._offscreenTex.destroy();
    this._uniformBuf.destroy();
    this._cropBuf.destroy();
    this._accBlitBuf.destroy();
    this._presentBuf.destroy();
    const idx = this._crystal._elements.indexOf(this);
    if (idx >= 0) {
      this._crystal._elements.splice(idx, 1);
      this._crystal._sortedCache = null;
    }
  }
}

// ── Crystal (main API) ──────────────────────────────────────────────────

export class Crystal {
  /** @internal */ _device: GPUDevice;
  /** @internal */ _format: GPUTextureFormat;
  /** @internal */ _sampler: GPUSampler;
  /** @internal */ _blur: KawaseBlur;
  /** @internal */ _sdf: SDFGenerator;
  /** @internal */ _glassPipeline: GPURenderPipeline;
  /** @internal */ _blurPipeline: GPURenderPipeline;
  /** @internal */ _elements: CrystalElement[] = [];
  /** @internal */ _backdrop: HTMLCanvasElement | HTMLImageElement | ImageBitmap | null = null;
  /** @internal */ _dummySDF: GPUTexture;
  /** @internal */ _cursorX: number = -9999;
  /** @internal */ _cursorY: number = -9999;
  /** @internal */ _cursorBlend: number = 0;      // 0 = fixed, 1 = cursor-aware (smooth)
  /** @internal */ _cursorTarget: number = 0;     // target blend value
  /** @internal */ _cursorTracking: boolean = false;
  /** @internal */ _cursorAnimating: boolean = false;
  /** @internal */ _accTex: GPUTexture | null = null;
  /** @internal */ _accW: number = 0;
  /** @internal */ _accH: number = 0;
  /** @internal */ _renderPending: boolean = false;
  /** @internal */ _blitToAccPipeline: GPURenderPipeline;
  /** @internal */ _blitToCanvasPipeline: GPURenderPipeline;
  /** @internal — Cached sorted element list. Invalidated on insert/remove/promote. */
  _sortedCache: CrystalElement[] | null = null;
  /** @internal — Tracks whether backdrop source has changed since last render. */
  _backdropDirty: boolean = true;
  /** @internal — Clean GPU-side copy of backdrop. Uploaded once, then GPU→GPU copied to accTex each frame. */
  _cleanBackdropTex: GPUTexture | null = null;

  private constructor(device: GPUDevice, format: GPUTextureFormat) {
    this._device = device;
    this._format = format;

    this._sampler = device.createSampler({
      magFilter: 'linear', minFilter: 'linear',
      addressModeU: 'clamp-to-edge', addressModeV: 'clamp-to-edge',
    });

    this._blur = new KawaseBlur(device, this._sampler, KAWASE_WGSL);
    this._sdf = new SDFGenerator(device, JFA_SEED_WGSL, JFA_FLOOD_WGSL, JFA_DISTANCE_WGSL);

    // Glass render pipeline
    const glassMod = device.createShaderModule({ code: GLASS_WGSL });
    this._glassPipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: { module: glassMod, entryPoint: 'vs_glass' },
      fragment: {
        module: glassMod,
        entryPoint: 'fs_glass_composite',
        targets: [{
          format,
          blend: {
            color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
            alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
          },
        }],
      },
      primitive: { topology: 'triangle-list' },
    });

    // Blur pipeline
    const blurMod = device.createShaderModule({ code: KAWASE_WGSL });
    this._blurPipeline = blurMod as any; // Stored on KawaseBlur

    // Blit pipelines for glass-on-glass compositing
    const blitMod = device.createShaderModule({ code: BLIT_WGSL });
    const blitBlend: GPUBlendState = {
      color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
      alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
    };
    // Blit to accumulation texture (rgba8unorm) — also used for crop
    this._blitToAccPipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: { module: blitMod, entryPoint: 'vs_blit' },
      fragment: { module: blitMod, entryPoint: 'fs_blit', targets: [{ format: 'rgba8unorm', blend: blitBlend }] },
      primitive: { topology: 'triangle-list' },
    });
    // Blit to canvas context (canvas format) — for final presentation
    this._blitToCanvasPipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: { module: blitMod, entryPoint: 'vs_blit' },
      fragment: { module: blitMod, entryPoint: 'fs_blit', targets: [{ format, blend: blitBlend }] },
      primitive: { topology: 'triangle-list' },
    });

    // Dummy 1x1 SDF for non-SDF elements
    this._dummySDF = device.createTexture({
      size: { width: 1, height: 1 }, format: 'rgba16float',
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
    });
  }

  /** Initialize Crystal. Returns null if WebGPU is unavailable. */
  static async init(): Promise<Crystal | null> {
    if (!navigator.gpu) return null;
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) return null;
    const device = await adapter.requestDevice();
    const format = navigator.gpu.getPreferredCanvasFormat();
    const crystal = new Crystal(device, format);
    crystal.enableCursorTracking();
    return crystal;
  }

  /** Set the backdrop source for glass transparency effects. */
  setBackdrop(source: HTMLCanvasElement | HTMLImageElement | ImageBitmap): void {
    this._backdrop = source;
    this._backdropDirty = true;
  }

  /** Enable cursor-aware lighting. Called automatically by init(). */
  enableCursorTracking(): void {
    if (this._cursorTracking) return;
    this._cursorTracking = true;

    const onMove = (e: PointerEvent) => {
      this._cursorX = e.clientX;
      this._cursorY = e.clientY;
      this._cursorTarget = 1.0;
      this._startCursorEase();
    };
    const onLeave = () => {
      this._cursorTarget = 0.0;
      this._startCursorEase();
    };

    window.addEventListener('pointermove', onMove);
    document.addEventListener('pointerleave', onLeave);
  }

  /** @internal — Animate cursor blend toward target. */
  private _startCursorEase(): void {
    if (this._cursorAnimating) return;
    this._cursorAnimating = true;

    const tick = () => {
      const diff = this._cursorTarget - this._cursorBlend;

      if (Math.abs(diff) < 0.005) {
        // Close enough — snap and stop
        this._cursorBlend = this._cursorTarget;
        this._cursorAnimating = false;
        this.renderAll();
        return;
      }

      // Exponential ease: fast start, gentle finish
      // Ease-in is faster (0.18) than ease-out (0.08) for responsiveness
      const rate = diff > 0 ? 0.18 : 0.08;
      this._cursorBlend += diff * rate;
      this.renderAll();
      requestAnimationFrame(tick);
    };

    requestAnimationFrame(tick);
  }

  // ── Factory methods ─────────────────────────────────────────────────

  /** Create a glass rounded rectangle. */
  rect(opts: RectOptions): CrystalElement {
    const cr = opts.cornerRadius ?? 0;
    const shape: ShapeDescriptor = {
      type: 'roundedRect',
      cornerRadii: { topLeft: cr, topRight: cr, bottomRight: cr, bottomLeft: cr },
      smoothing: opts.smoothing ?? 0,
    };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create a glass ellipse/circle. */
  ellipse(opts: EllipseOptions): CrystalElement {
    const shape: ShapeDescriptor = { type: 'ellipse' };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create a glass regular polygon. */
  polygon(opts: PolygonOptions): CrystalElement {
    const shape: ShapeDescriptor = { type: 'polygon', sides: opts.sides, cornerRadius: opts.cornerRadius ?? 0 };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create a glass star. */
  star(opts: StarOptions): CrystalElement {
    const shape: ShapeDescriptor = {
      type: 'star', points: opts.points,
      innerRadius: opts.innerRadius ?? 0.45, outerRadius: 1,
      cornerRadius: opts.cornerRadius ?? 0, innerCornerRadius: 0,
    };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create glass text. Automatically measures and sizes the canvas. */
  text(text: string, opts: TextOptions): CrystalElement {
    const scale = opts.sdfScale ?? 4;

    // Measure text
    const measureCanvas = document.createElement('canvas');
    const mCtx = measureCanvas.getContext('2d')!;
    mCtx.font = opts.font;
    const metrics = mCtx.measureText(text);
    const w = Math.ceil(metrics.width) + 20; // padding
    const h = Math.ceil((metrics.actualBoundingBoxAscent + metrics.actualBoundingBoxDescent) * 1.4) + 20;

    // Render alpha mask at scale
    const maskW = w * scale, maskH = h * scale;
    const maskCanvas = document.createElement('canvas');
    maskCanvas.width = maskW; maskCanvas.height = maskH;
    const ctx = maskCanvas.getContext('2d')!;
    ctx.scale(scale, scale);
    ctx.font = opts.font;
    ctx.fillStyle = 'white';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, w / 2, h / 2);

    // Create element with dummy shape (SDF overrides)
    const shape: ShapeDescriptor = { type: 'roundedRect', cornerRadii: { topLeft: 0, topRight: 0, bottomRight: 0, bottomLeft: 0 }, smoothing: 0 };
    const el = new CrystalElement(this, w, h, shape, facetStyle(opts.style));
    el._useSDF = true;
    el._sdfScale = scale;

    // Generate SDF
    this._generateSDF(el, maskCanvas, maskW, maskH, scale);

    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create glass from an SVG string. */
  async svg(svgString: string, opts: SVGOptions): Promise<CrystalElement> {
    const scale = opts.sdfScale ?? 4;
    const padding = opts.padding ?? 10;

    // Load SVG
    const blob = new Blob([svgString], { type: 'image/svg+xml' });
    const url = URL.createObjectURL(blob);
    const img = new Image();
    img.src = url;
    await img.decode();
    URL.revokeObjectURL(url);

    // Render alpha mask at scale
    const maskW = opts.width * scale, maskH = opts.height * scale;
    const maskCanvas = document.createElement('canvas');
    maskCanvas.width = maskW; maskCanvas.height = maskH;
    const ctx = maskCanvas.getContext('2d')!;
    ctx.drawImage(img, padding * scale, padding * scale, (opts.width - padding * 2) * scale, (opts.height - padding * 2) * scale);

    const shape: ShapeDescriptor = { type: 'roundedRect', cornerRadii: { topLeft: 0, topRight: 0, bottomRight: 0, bottomLeft: 0 }, smoothing: 0 };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    el._useSDF = true;
    el._sdfScale = scale;

    this._generateSDF(el, maskCanvas, maskW, maskH, scale);

    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Create glass from a custom drawing function. */
  path(drawFn: (ctx: CanvasRenderingContext2D, width: number, height: number) => void, opts: PathOptions): CrystalElement {
    const scale = opts.sdfScale ?? 4;
    const maskW = opts.width * scale, maskH = opts.height * scale;
    const maskCanvas = document.createElement('canvas');
    maskCanvas.width = maskW; maskCanvas.height = maskH;
    const ctx = maskCanvas.getContext('2d')!;
    ctx.scale(scale, scale);
    drawFn(ctx, opts.width, opts.height);

    const shape: ShapeDescriptor = { type: 'roundedRect', cornerRadii: { topLeft: 0, topRight: 0, bottomRight: 0, bottomLeft: 0 }, smoothing: 0 };
    const el = new CrystalElement(this, opts.width, opts.height, shape, facetStyle(opts.style));
    el._useSDF = true;
    el._sdfScale = scale;

    this._generateSDF(el, maskCanvas, maskW, maskH, scale);

    this._elements.push(el);
    this._sortedCache = null;
    return el;
  }

  /** Schedule a batched render on the next animation frame.
   *  Multiple calls per frame collapse into a single renderAll(). */
  requestRender(): void {
    if (this._renderPending) return;
    this._renderPending = true;
    requestAnimationFrame(() => {
      this._renderPending = false;
      this.renderAll();
    });
  }

  /** Mark the backdrop as changed. Call after modifying a backdrop canvas's contents. */
  invalidateBackdrop(): void {
    this._backdropDirty = true;
  }

  /** Render all elements with glass-on-glass compositing.
   *  Elements render back-to-front by z-index. Each element's backdrop
   *  includes the rendered glass of all elements behind it — all on GPU.
   *  Uses a single command encoder and single GPU submit for the entire frame. */
  renderAll(): void {
    if (!this._backdrop) return;

    // Ensure accumulation texture matches backdrop
    const bw = this._backdrop instanceof HTMLCanvasElement ? this._backdrop.width
      : this._backdrop instanceof ImageBitmap ? this._backdrop.width
      : this._backdrop.naturalWidth;
    const bh = this._backdrop instanceof HTMLCanvasElement ? this._backdrop.height
      : this._backdrop instanceof ImageBitmap ? this._backdrop.height
      : this._backdrop.naturalHeight;
    const texUsage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT
         | GPUTextureUsage.COPY_DST | GPUTextureUsage.COPY_SRC;
    if (!this._accTex || this._accW !== bw || this._accH !== bh) {
      if (this._accTex) this._accTex.destroy();
      if (this._cleanBackdropTex) this._cleanBackdropTex.destroy();
      this._accTex = this._device.createTexture({
        size: { width: bw, height: bh }, format: 'rgba8unorm', usage: texUsage,
      });
      this._cleanBackdropTex = this._device.createTexture({
        size: { width: bw, height: bh }, format: 'rgba8unorm', usage: texUsage,
      });
      this._accW = bw;
      this._accH = bh;
      this._backdropDirty = true;
    }

    // CPU→GPU upload only when backdrop source actually changed
    if (this._backdropDirty) {
      this._device.queue.copyExternalImageToTexture(
        { source: this._backdrop },
        { texture: this._cleanBackdropTex! },
        { width: bw, height: bh },
      );
      this._backdropDirty = false;
    }

    // Use cached sorted list — only re-sort on insert/remove/promote
    if (!this._sortedCache) {
      this._sortedCache = [...this._elements].sort((a, b) => a._zIndex - b._zIndex);
    }

    // Single command encoder for ALL elements — one GPU submit per frame
    const enc = this._device.createCommandEncoder();

    // GPU→GPU copy: reset accumulation texture from clean backdrop each frame.
    // Elements composite into accTex during rendering, so it must start clean.
    // This is a fast GPU-side copy, not a CPU→GPU upload.
    enc.copyTextureToTexture(
      { texture: this._cleanBackdropTex! },
      { texture: this._accTex! },
      { width: bw, height: bh },
    );

    let hasWork = false;

    for (const el of this._sortedCache) {
      if (!el._visible) continue;
      this._renderGlassOnGlass(el, enc);
      hasWork = true;
    }

    if (hasWork) {
      this._device.queue.submit([enc.finish()]);
    }
  }

  /** Release all GPU resources. */
  destroy(): void {
    for (const el of [...this._elements]) el.destroy();
    this._dummySDF.destroy();
    if (this._accTex) this._accTex.destroy();
    if (this._cleanBackdropTex) this._cleanBackdropTex.destroy();
  }

  // ── Internal ────────────────────────────────────────────────────────

  /** @internal */
  async _generateSDF(el: CrystalElement, maskCanvas: HTMLCanvasElement, maskW: number, maskH: number, scale: number): Promise<void> {
    const bitmap = await createImageBitmap(maskCanvas);
    const maskTex = this._device.createTexture({
      size: { width: maskW, height: maskH }, format: 'rgba8unorm',
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
    });
    this._device.queue.copyExternalImageToTexture({ source: bitmap }, { texture: maskTex }, { width: maskW, height: maskH });
    el._sdfTex = this._sdf.generate(maskTex).texture;
    el._sdfScale = scale;
  }

  /** @internal — Render using the raw backdrop (for single-element render).
   *  Creates its own encoder+submit since this bypasses renderAll(). */
  _renderElement(el: CrystalElement): void {
    if (!this._backdrop) return;
    this._renderElementFrom(el, this._backdrop);
  }

  /** @internal — Render using a specific source canvas (for glass-on-glass compositing). */
  _renderElementFrom(el: CrystalElement, source: HTMLCanvasElement | HTMLImageElement | ImageBitmap): void {
    const dpr = el._dpr;
    const x = el._viewportX;
    const y = el._viewportY;
    const pw = el.element.width;   // device pixels
    const ph = el.element.height;

    // Capture backdrop region from the given source
    el._regionCtx.clearRect(0, 0, pw, ph);
    el._regionCtx.drawImage(source, x * dpr, y * dpr, pw, ph, 0, 0, pw, ph);

    // Upload region capture to GPU
    this._device.queue.copyExternalImageToTexture(
      { source: el._regionCanvas },
      { texture: el._regionTex },
      { width: pw, height: ph },
    );

    // Blur
    const blurRadius = frostToBlurRadius(el._style.frost);
    const blurred = this._blur.blur(el._regionTex, blurRadius, el._ping, el._pong);

    // Pack uniforms (all sizes in device pixels for shader consistency)
    this._packUniforms(el, x, y, blurred);

    const sdfView = (el._sdfTex || this._dummySDF).createView();
    const bindGroup = this._device.createBindGroup({
      layout: this._glassPipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: blurred.createView() },
        { binding: 1, resource: this._sampler },
        { binding: 2, resource: { buffer: el._uniformBuf } },
        { binding: 3, resource: sdfView },
      ],
    });

    const encoder = this._device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{
        view: el._gpuCtx.getCurrentTexture().createView(),
        loadOp: 'clear', storeOp: 'store',
        clearValue: { r: 0, g: 0, b: 0, a: 0 },
      }],
    });
    pass.setPipeline(this._glassPipeline);
    pass.setBindGroup(0, bindGroup);
    pass.draw(3);
    pass.end();
    this._device.queue.submit([encoder.finish()]);
  }

  /** @internal — Pre-allocated uniform packing buffer (reused every frame). */
  private _uniformBacking = new ArrayBuffer(176);
  private _uniformF32 = new Float32Array(this._uniformBacking);
  private _uniformU32 = new Uint32Array(this._uniformBacking);
  private _uniformU8 = new Uint8Array(this._uniformBacking);

  /** @internal — Pack uniform buffer for glass shader (DPR-aware). */
  private _packUniforms(el: CrystalElement, x: number, y: number, _blurred?: GPUTexture): void {
    const dpr = el._dpr;
    const pw = el.element.width;
    const ph = el.element.height;
    const f = this._uniformF32;
    const u = this._uniformU32;
    // Zero out — shared buffer, must clear previous element's data
    f.fill(0);
    const s = el._style;
    const sh = el._shape;

    // Size in device pixels
    f[0] = pw; f[1] = ph; f[2] = 0; f[3] = 0;

    // Corner radii scaled by DPR
    if (sh.type === 'roundedRect') {
      f[4] = sh.cornerRadii.topLeft * dpr; f[5] = sh.cornerRadii.topRight * dpr;
      f[6] = sh.cornerRadii.bottomRight * dpr; f[7] = sh.cornerRadii.bottomLeft * dpr;
    } else if (sh.type === 'capsule') {
      const cr = Math.min(pw, ph) / 2;
      f[4] = cr; f[5] = cr; f[6] = cr; f[7] = cr;
    }
    f[8] = sh.type === 'roundedRect' ? sh.smoothing : 0;
    u[9] = el._useSDF ? 0 : shapeType(sh);
    f[10] = s.refraction; f[11] = s.frost; f[12] = s.dispersion;
    f[13] = Math.max(1.0 + s.depth * 0.5, 1.0);
    f[14] = s.splay; f[15] = s.edgeWidth;
    f[16] = s.lightRotation * Math.PI * 2;
    f[17] = s.lightIntensity; f[18] = s.lightBanding; f[19] = 0;
    if (s.tintColor) { f[20] = s.tintColor.r; f[21] = s.tintColor.g; f[22] = s.tintColor.b; f[23] = s.tintColor.a; }
    f[24] = s.tintOpacity; u[25] = s.variant === 'clear' ? 1 : 0;
    const sides = sh.type === 'polygon' ? sh.sides : sh.type === 'star' ? sh.points : 4;
    u[26] = sides;
    f[27] = sh.type === 'star' ? sh.innerRadius : 0.5;
    f[28] = sh.type === 'star' ? sh.outerRadius : 1.0;
    f[29] = (sh.type === 'polygon' || sh.type === 'star') ? sh.cornerRadius * dpr : 0;
    f[30] = sh.type === 'star' ? sh.innerCornerRadius * dpr : 0; f[31] = 0;
    f[32] = 0; f[33] = 0;
    f[34] = el._useSDF ? 1.0 : 0.0;
    f[35] = 1.0 / el._sdfScale;

    // Cursor lighting in device pixels
    f[36] = this._cursorX * dpr;
    f[37] = this._cursorY * dpr;
    f[38] = this._cursorBlend;
    f[39] = s.resonance ? 1.0 : 0.0;
    f[40] = (x + el.width * 0.5) * dpr;
    f[41] = (y + el.height * 0.5) * dpr;
    f[42] = s.domeSmoothing * dpr;
    f[43] = s.domeScale;

    this._device.queue.writeBuffer(el._uniformBuf, 0, this._uniformU8);
  }

  // ── Glass-on-glass compositing (all GPU) ──────────────────────────

  /** @internal — Render one element using the GPU accumulation texture as backdrop.
   *  All render passes are appended to the shared encoder (one submit per frame).
   *  Optimizations: blur result caching, DPR-aware, zero per-frame allocation. */
  private _renderGlassOnGlass(el: CrystalElement, enc: GPUCommandEncoder): void {
    const dpr = el._dpr;
    const x = el._viewportX;
    const y = el._viewportY;
    const pw = el.element.width;   // device pixels
    const ph = el.element.height;

    // Skip elements entirely outside the backdrop bounds
    if (x * dpr + pw <= 0 || y * dpr + ph <= 0 ||
        x * dpr >= this._accW || y * dpr >= this._accH ||
        pw <= 0 || ph <= 0) return;

    // ── Check if backdrop region changed enough to re-blur ──
    // Threshold: skip re-blur when position delta < 3 device pixels.
    // Blur is inherently low-frequency — a few pixels of shift is invisible.
    const dx = Math.abs(x - el._lastRenderX) * dpr;
    const dy = Math.abs(y - el._lastRenderY) * dpr;
    const needsReblur = !el._lastBlurResult || dx >= 3 || dy >= 3;
    if (needsReblur) {
      el._lastRenderX = x;
      el._lastRenderY = y;
    }

    let blurred: GPUTexture;

    if (needsReblur) {
      // ── Crop backdrop region from accumulation texture ──
      // Reuse pre-allocated typed arrays (zero allocation in hot path)
      el._cropSrc[0] = (x * dpr) / this._accW;
      el._cropSrc[1] = (y * dpr) / this._accH;
      el._cropSrc[2] = pw / this._accW;
      el._cropSrc[3] = ph / this._accH;
      this._device.queue.writeBuffer(el._cropBuf, 0, el._cropSrc as unknown as BufferSource);
      this._device.queue.writeBuffer(el._cropBuf, 16, el._cropDst as unknown as BufferSource);

      const cropBG = this._device.createBindGroup({
        layout: this._blitToAccPipeline.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: this._accTex!.createView() },
          { binding: 1, resource: this._sampler },
          { binding: 2, resource: { buffer: el._cropBuf } },
        ],
      });
      const cropPass = enc.beginRenderPass({
        colorAttachments: [{
          view: el._regionTex.createView(),
          loadOp: 'clear', storeOp: 'store',
          clearValue: { r: 0, g: 0, b: 0, a: 0 },
        }],
      });
      cropPass.setPipeline(this._blitToAccPipeline);
      cropPass.setBindGroup(0, cropBG);
      cropPass.draw(3);
      cropPass.end();

      // ── Blur (appended to same encoder) ──
      const blurRadius = frostToBlurRadius(el._style.frost);
      blurred = this._blur.blur(el._regionTex, blurRadius, el._ping, el._pong, enc);
      el._lastBlurResult = blurred;
    } else {
      // Position unchanged — reuse cached blur result (skip crop + blur entirely)
      blurred = el._lastBlurResult!;
    }

    // ── Pack uniforms (always — cursor may have changed) ──
    this._packUniforms(el, x, y);

    const sdfView = (el._sdfTex || this._dummySDF).createView();
    const glassBG = this._device.createBindGroup({
      layout: this._glassPipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: blurred.createView() },
        { binding: 1, resource: this._sampler },
        { binding: 2, resource: { buffer: el._uniformBuf } },
        { binding: 3, resource: sdfView },
      ],
    });

    // Pass A: Glass → offscreen texture
    const glassPass = enc.beginRenderPass({
      colorAttachments: [{
        view: el._offscreenTex.createView(),
        loadOp: 'clear', storeOp: 'store',
        clearValue: { r: 0, g: 0, b: 0, a: 0 },
      }],
    });
    glassPass.setPipeline(this._glassPipeline);
    glassPass.setBindGroup(0, glassBG);
    glassPass.draw(3);
    glassPass.end();

    // Pass B: Blit offscreen → accumulation texture at element position
    el._accRect[0] = 0; el._accRect[1] = 0; el._accRect[2] = 1; el._accRect[3] = 1;
    el._accRect[4] = (x * dpr) / this._accW;
    el._accRect[5] = (y * dpr) / this._accH;
    el._accRect[6] = pw / this._accW;
    el._accRect[7] = ph / this._accH;
    this._device.queue.writeBuffer(el._accBlitBuf, 0, el._accRect as unknown as BufferSource);

    const accBlitBG = this._device.createBindGroup({
      layout: this._blitToAccPipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: el._offscreenTex.createView() },
        { binding: 1, resource: this._sampler },
        { binding: 2, resource: { buffer: el._accBlitBuf } },
      ],
    });
    const accPass = enc.beginRenderPass({
      colorAttachments: [{
        view: this._accTex!.createView(),
        loadOp: 'load', storeOp: 'store',
      }],
    });
    const sx = Math.max(0, Math.round(x * dpr));
    const sy = Math.max(0, Math.round(y * dpr));
    const sw = Math.min(pw, this._accW - sx);
    const sh2 = Math.min(ph, this._accH - sy);
    if (sw > 0 && sh2 > 0) {
      accPass.setScissorRect(sx, sy, sw, sh2);
    }
    accPass.setPipeline(this._blitToAccPipeline);
    accPass.setBindGroup(0, accBlitBG);
    accPass.draw(3);
    accPass.end();

    // Pass C: Blit offscreen → element canvas for presentation
    this._device.queue.writeBuffer(el._presentBuf, 0, el._presentRect as unknown as BufferSource);

    const presentBG = this._device.createBindGroup({
      layout: this._blitToCanvasPipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: el._offscreenTex.createView() },
        { binding: 1, resource: this._sampler },
        { binding: 2, resource: { buffer: el._presentBuf } },
      ],
    });
    const presentPass = enc.beginRenderPass({
      colorAttachments: [{
        view: el._gpuCtx.getCurrentTexture().createView(),
        loadOp: 'clear', storeOp: 'store',
        clearValue: { r: 0, g: 0, b: 0, a: 0 },
      }],
    });
    presentPass.setPipeline(this._blitToCanvasPipeline);
    presentPass.setBindGroup(0, presentBG);
    presentPass.draw(3);
    presentPass.end();

    el._rendered = true;
  }
}
