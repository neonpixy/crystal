// Jump Flood Algorithm SDF Generator
// Converts any alpha mask (text, SVG path, canvas drawing) into a
// signed distance field texture for the glass shader.
//
// Ported from CrystalKit/Lapidary/SDFTextureGenerator.swift
// Three compute passes: seed → flood (iterative) → distance extraction.

export interface SDFResult {
  /** SDF texture: .r = signed distance (texels), .a = height field. */
  texture: GPUTexture;
  /** Texels-to-points conversion factor. */
  texelToPoint: number;
  width: number;
  height: number;
}

export class SDFGenerator {
  private device: GPUDevice;
  private seedPipeline: GPUComputePipeline;
  private floodPipeline: GPUComputePipeline;
  private distancePipeline: GPUComputePipeline;

  constructor(
    device: GPUDevice,
    seedShader: string,
    floodShader: string,
    distanceShader: string,
  ) {
    this.device = device;

    this.seedPipeline = device.createComputePipeline({
      layout: 'auto',
      compute: { module: device.createShaderModule({ code: seedShader }), entryPoint: 'cs_jfa_seed' },
    });

    this.floodPipeline = device.createComputePipeline({
      layout: 'auto',
      compute: { module: device.createShaderModule({ code: floodShader }), entryPoint: 'cs_jfa_flood' },
    });

    this.distancePipeline = device.createComputePipeline({
      layout: 'auto',
      compute: { module: device.createShaderModule({ code: distanceShader }), entryPoint: 'cs_jfa_distance' },
    });
  }

  /**
   * Generate an SDF texture from an alpha mask.
   * The source can be any texture with an alpha channel (text rendered to canvas, etc.).
   */
  generate(alphaMask: GPUTexture): SDFResult {
    const w = alphaMask.width;
    const h = alphaMask.height;
    const device = this.device;

    // Ping-pong seed textures (need both TEXTURE_BINDING for reads and STORAGE_BINDING for writes)
    const seedUsage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING;
    const seedA = device.createTexture({ size: { width: w, height: h }, format: 'rgba16float', usage: seedUsage });
    const seedB = device.createTexture({ size: { width: w, height: h }, format: 'rgba16float', usage: seedUsage });

    // Output SDF texture
    const sdfTex = device.createTexture({
      size: { width: w, height: h },
      format: 'rgba16float',
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING,
    });

    const wgX = Math.ceil(w / 8);
    const wgY = Math.ceil(h / 8);

    const encoder = device.createCommandEncoder();

    // ── Pass 1: Seed ────────────────────────────────────────────────────
    {
      const bg = device.createBindGroup({
        layout: this.seedPipeline.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: alphaMask.createView() },
          { binding: 1, resource: seedA.createView() },
        ],
      });
      const pass = encoder.beginComputePass();
      pass.setPipeline(this.seedPipeline);
      pass.setBindGroup(0, bg);
      pass.dispatchWorkgroups(wgX, wgY);
      pass.end();
    }

    // ── Pass 2: Flood (iterative, ceil(log2(max(w,h))) passes) ──────────
    const maxDim = Math.max(w, h);
    const numPasses = Math.ceil(Math.log2(maxDim));
    let readTex = seedA;
    let writeTex = seedB;

    for (let i = 0; i < numPasses; i++) {
      const stepSize = Math.max(1, Math.floor(maxDim / Math.pow(2, i + 1)));

      const ub = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
      // Pad to 16 bytes (WebGPU minimum uniform buffer binding size)
      device.queue.writeBuffer(ub, 0, new Int32Array([stepSize, 0, 0, 0]));

      const bg = device.createBindGroup({
        layout: this.floodPipeline.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: readTex.createView() },
          { binding: 1, resource: writeTex.createView() },
          { binding: 2, resource: { buffer: ub } },
        ],
      });

      const pass = encoder.beginComputePass();
      pass.setPipeline(this.floodPipeline);
      pass.setBindGroup(0, bg);
      pass.dispatchWorkgroups(wgX, wgY);
      pass.end();

      // Swap ping-pong
      [readTex, writeTex] = [writeTex, readTex];
    }

    // readTex now contains the final Voronoi result

    // ── Pass 3: Distance extraction ─────────────────────────────────────
    {
      const bg = device.createBindGroup({
        layout: this.distancePipeline.getBindGroupLayout(0),
        entries: [
          { binding: 0, resource: readTex.createView() },
          { binding: 1, resource: sdfTex.createView() },
        ],
      });
      const pass = encoder.beginComputePass();
      pass.setPipeline(this.distancePipeline);
      pass.setBindGroup(0, bg);
      pass.dispatchWorkgroups(wgX, wgY);
      pass.end();
    }

    device.queue.submit([encoder.finish()]);

    return {
      texture: sdfTex,
      texelToPoint: 1.0, // 1:1 for now; adjust if the mask has padding
      width: w,
      height: h,
    };
  }
}
