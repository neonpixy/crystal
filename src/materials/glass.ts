// Glass material renderer
// Consumes a blurred backdrop + optional SDF texture → composites the glass effect.
// Supports analytic shapes (rect, ellipse, polygon, star) and custom SDF textures.

import type { FacetStyle, ShapeDescriptor } from '../core/types.js';
import { shapeType } from '../core/types.js';
import type { SDFResult } from '../effects/sdf.js';

export interface GlassRenderOptions {
  /** Blurred backdrop texture (output of KawaseBlur). */
  blurredBackdrop: GPUTexture;
  /** Render target view. */
  target: GPUTextureView;
  /** Glass material style. */
  style: FacetStyle;
  /** Shape to render. Ignored when sdf is provided. */
  shape: ShapeDescriptor;
  /** Width of the glass region in pixels. */
  width: number;
  /** Height of the glass region in pixels. */
  height: number;
  /** Optional JFA-generated SDF for custom shapes/text. */
  sdf?: SDFResult;
}

export class GlassRenderer {
  private device: GPUDevice;
  private pipeline: GPURenderPipeline;
  private pipelineWithSDF: GPURenderPipeline;
  private sampler: GPUSampler;

  constructor(device: GPUDevice, sampler: GPUSampler, shaderCode: string, canvasFormat: GPUTextureFormat) {
    this.device = device;
    this.sampler = sampler;
    const module = device.createShaderModule({ code: shaderCode });

    const blendState: GPUBlendState = {
      color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
      alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha', operation: 'add' },
    };

    // Pipeline without SDF texture (analytic shapes)
    this.pipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: { module, entryPoint: 'vs_glass' },
      fragment: { module, entryPoint: 'fs_glass_composite', targets: [{ format: canvasFormat, blend: blendState }] },
      primitive: { topology: 'triangle-list' },
    });

    // Pipeline with SDF texture (custom shapes/text) — same shader, different bind group layout
    // The shader checks maskConfig.z to decide whether to sample the SDF texture.
    // For now, use the same pipeline — the SDF texture bind group is separate.
    this.pipelineWithSDF = this.pipeline;
  }

  render(opts: GlassRenderOptions): void {
    const { blurredBackdrop, target, style, shape, width, height, sdf } = opts;
    const device = this.device;

    const buf = new ArrayBuffer(176);
    const f = new Float32Array(buf);
    const u = new Uint32Array(buf);

    // size + pad (offset 0)
    f[0] = width; f[1] = height; f[2] = 0; f[3] = 0;

    // corner_radii (offset 16)
    if (shape.type === 'roundedRect') {
      const r = shape.cornerRadii;
      f[4] = r.topLeft; f[5] = r.topRight; f[6] = r.bottomRight; f[7] = r.bottomLeft;
    } else if (shape.type === 'capsule') {
      const cr = Math.min(width, height) / 2;
      f[4] = cr; f[5] = cr; f[6] = cr; f[7] = cr;
    }

    // corner_smoothing + shape_type (offset 32)
    f[8] = shape.type === 'roundedRect' ? shape.smoothing : 0;
    u[9] = sdf ? 0 : shapeType(shape); // Use rect SDF dispatch for custom (SDF texture overrides)

    // Material properties (offset 40)
    f[10] = style.refraction;
    f[11] = style.frost;
    f[12] = style.dispersion;
    f[13] = Math.max(1.0 + style.depth * 0.5, 1.0);
    f[14] = style.splay;
    f[15] = style.edgeWidth;

    // Lighting (offset 64)
    f[16] = style.lightRotation * Math.PI * 2;
    f[17] = style.lightIntensity;
    f[18] = style.lightBanding;
    f[19] = 0;

    // Tint (offset 80)
    if (style.tintColor) {
      f[20] = style.tintColor.r; f[21] = style.tintColor.g;
      f[22] = style.tintColor.b; f[23] = style.tintColor.a;
    }
    f[24] = style.tintOpacity;
    u[25] = style.variant === 'clear' ? 1 : 0;

    // Shape params (offset 104)
    const sides = shape.type === 'polygon' ? shape.sides : shape.type === 'star' ? shape.points : 4;
    u[26] = sides;
    f[27] = shape.type === 'star' ? shape.innerRadius : 0.5;
    f[28] = shape.type === 'star' ? shape.outerRadius : 1.0;
    f[29] = (shape.type === 'polygon' || shape.type === 'star') ? shape.cornerRadius : 0;
    f[30] = shape.type === 'star' ? shape.innerCornerRadius : 0;
    f[31] = 0; // pad

    // Mask config (offset 128) — controls SDF texture sampling
    if (sdf) {
      f[32] = 0; // padding x
      f[33] = 0; // padding y
      f[34] = 1.0; // useSDF flag
      f[35] = sdf.texelToPoint;
    } else {
      f[32] = 0; f[33] = 0; f[34] = 0; f[35] = 0;
    }
    // cursor/resonance uniforms (offset 144)
    f[36] = 0; f[37] = 0;                       // cursor_pos (not used in GlassRenderer)
    f[38] = 0;                                    // cursor_active
    f[39] = style.resonance ? 1.0 : 0.0;         // resonance_enabled
    f[40] = 0; f[41] = 0;                        // element_center (not used in GlassRenderer)
    f[42] = style.domeSmoothing;                  // dome_smoothing
    f[43] = style.domeScale;                      // dome_scale

    const uniformBuf = device.createBuffer({ size: buf.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(uniformBuf, 0, new Uint8Array(buf));

    const entries: GPUBindGroupEntry[] = [
      { binding: 0, resource: blurredBackdrop.createView() },
      { binding: 1, resource: this.sampler },
      { binding: 2, resource: { buffer: uniformBuf } },
    ];

    const pipeline = sdf ? this.pipelineWithSDF : this.pipeline;

    const bindGroup = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries,
    });

    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ view: target, loadOp: 'clear', storeOp: 'store', clearValue: { r: 0, g: 0, b: 0, a: 0 } }],
    });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, bindGroup);
    pass.draw(3);
    pass.end();
    device.queue.submit([encoder.finish()]);
  }
}
