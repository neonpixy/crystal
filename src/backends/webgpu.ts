// WebGPU backend for @omnidea/crystal
// Thin orchestrator — composes effects (blur, SDF) and materials (glass).

import type { FacetStyle, ShapeDescriptor } from '../core/types.js';
import { frostToBlurRadius } from '../core/types.js';
import { KawaseBlur } from '../effects/blur.js';
import { SDFGenerator } from '../effects/sdf.js';
import type { SDFResult } from '../effects/sdf.js';
import { GlassRenderer } from '../materials/glass.js';
import type { GlassRenderOptions } from '../materials/glass.js';

import KAWASE_WGSL from '../shaders/wgsl/kawase-blur.wgsl';
import GLASS_WGSL from '../shaders/wgsl/glass-composite.wgsl';
import JFA_SEED_WGSL from '../shaders/wgsl/jfa-seed.wgsl';
import JFA_FLOOD_WGSL from '../shaders/wgsl/jfa-flood.wgsl';
import JFA_DISTANCE_WGSL from '../shaders/wgsl/jfa-distance.wgsl';

export interface CrystalGPU {
  device: GPUDevice;
  format: GPUTextureFormat;
  blur: KawaseBlur;
  sdf: SDFGenerator;
  glass: GlassRenderer;
  sampler: GPUSampler;
}

/** Initialize the Crystal rendering pipeline. Returns null if WebGPU unavailable. */
export async function initCrystalGPU(): Promise<CrystalGPU | null> {
  if (!navigator.gpu) return null;
  const adapter = await navigator.gpu.requestAdapter();
  if (!adapter) return null;
  const device = await adapter.requestDevice();
  const format = navigator.gpu.getPreferredCanvasFormat();

  const sampler = device.createSampler({
    magFilter: 'linear', minFilter: 'linear',
    addressModeU: 'clamp-to-edge', addressModeV: 'clamp-to-edge',
  });

  const blur = new KawaseBlur(device, sampler, KAWASE_WGSL);
  const sdf = new SDFGenerator(device, JFA_SEED_WGSL, JFA_FLOOD_WGSL, JFA_DISTANCE_WGSL);
  const glass = new GlassRenderer(device, sampler, GLASS_WGSL, format);

  return { device, format, blur, sdf, glass, sampler };
}

// ── Texture helpers ─────────────────────────────────────────────────────

export function createTexture(device: GPUDevice, w: number, h: number, format: GPUTextureFormat = 'rgba8unorm'): GPUTexture {
  return device.createTexture({
    size: { width: w, height: h }, format,
    usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_DST,
  });
}

export function uploadImage(device: GPUDevice, source: ImageBitmap | HTMLCanvasElement | OffscreenCanvas): GPUTexture {
  const { width, height } = source;
  const tex = createTexture(device, width, height);
  device.queue.copyExternalImageToTexture({ source }, { texture: tex }, { width, height });
  return tex;
}

// ── High-level API ──────────────────────────────────────────────────────

/** Blur + composite glass in one call. For analytic shapes. */
export function renderFrostedGlass(
  gpu: CrystalGPU,
  backdrop: GPUTexture,
  target: GPUTextureView,
  style: FacetStyle,
  shape: ShapeDescriptor,
  width: number,
  height: number,
  ping: GPUTexture,
  pong: GPUTexture,
): void {
  const blurRadius = frostToBlurRadius(style.frost);
  const blurred = gpu.blur.blur(backdrop, blurRadius, ping, pong);
  gpu.glass.render({ blurredBackdrop: blurred, target, style, shape, width, height });
}

/** Generate SDF from alpha mask, then blur + composite glass. For text/paths. */
export function renderCustomGlass(
  gpu: CrystalGPU,
  backdrop: GPUTexture,
  alphaMask: GPUTexture,
  target: GPUTextureView,
  style: FacetStyle,
  width: number,
  height: number,
  ping: GPUTexture,
  pong: GPUTexture,
): SDFResult {
  const sdfResult = gpu.sdf.generate(alphaMask);
  const blurRadius = frostToBlurRadius(style.frost);
  const blurred = gpu.blur.blur(backdrop, blurRadius, ping, pong);
  gpu.glass.render({
    blurredBackdrop: blurred, target, style, width, height, sdf: sdfResult,
    shape: { type: 'roundedRect', cornerRadii: { topLeft: 0, topRight: 0, bottomRight: 0, bottomLeft: 0 }, smoothing: 0 },
  });
  return sdfResult;
}

export { KawaseBlur } from '../effects/blur.js';
export { SDFGenerator } from '../effects/sdf.js';
export type { SDFResult } from '../effects/sdf.js';
export { GlassRenderer } from '../materials/glass.js';
export type { GlassRenderOptions } from '../materials/glass.js';
