// Kawase multi-pass blur effect
// Extracted from the monolithic webgpu.ts — owns its own pipeline.

import { kawasePassOffsets } from '../core/types.js';

export class KawaseBlur {
  private device: GPUDevice;
  private pipeline: GPURenderPipeline;
  private sampler: GPUSampler;
  private passBufs: GPUBuffer[] = [];

  constructor(device: GPUDevice, sampler: GPUSampler, shaderCode: string) {
    this.device = device;
    this.sampler = sampler;

    const module = device.createShaderModule({ code: shaderCode });
    this.pipeline = device.createRenderPipeline({
      layout: 'auto',
      vertex: { module, entryPoint: 'vs_fullscreen' },
      fragment: { module, entryPoint: 'fs_kawase_blur', targets: [{ format: 'rgba8unorm' }] },
      primitive: { topology: 'triangle-list' },
    });
  }

  /**
   * Apply Kawase blur to a source texture. Returns the blurred result.
   * Caller provides pre-allocated ping/pong textures for zero-alloc rendering.
   * If an external encoder is provided, blur passes are appended to it (no submit).
   * Otherwise, creates and submits its own encoder.
   */
  blur(
    source: GPUTexture,
    radius: number,
    ping: GPUTexture,
    pong: GPUTexture,
    externalEncoder?: GPUCommandEncoder,
  ): GPUTexture {
    const offsets = kawasePassOffsets(radius);
    if (offsets.length === 0) return source;

    const w = source.width, h = source.height;
    const texelSize = [1 / w, 1 / h];
    let readTex = source;

    const encoder = externalEncoder || this.device.createCommandEncoder();

    for (let i = 0; i < offsets.length; i++) {
      const writeTex = (i % 2 === 0) ? ping : pong;

      // Reuse or grow persistent blur pass buffers
      if (i >= this.passBufs.length) {
        this.passBufs.push(this.device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST }));
      }
      const ub = this.passBufs[i];
      this.device.queue.writeBuffer(ub, 0, new Float32Array([texelSize[0], texelSize[1], offsets[i], 0]));

      const bg = this.device.createBindGroup({
        layout: this.pipeline.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: readTex.createView() },
          { binding: 1, resource: this.sampler },
          { binding: 2, resource: { buffer: ub } },
        ],
      });

      const pass = encoder.beginRenderPass({
        colorAttachments: [{
          view: writeTex.createView(),
          loadOp: 'clear', storeOp: 'store',
          clearValue: { r: 0, g: 0, b: 0, a: 1 },
        }],
      });
      pass.setPipeline(this.pipeline);
      pass.setBindGroup(0, bg);
      pass.draw(3);
      pass.end();

      readTex = writeTex;
    }

    if (!externalEncoder) {
      this.device.queue.submit([encoder.finish()]);
    }
    return readTex;
  }
}
