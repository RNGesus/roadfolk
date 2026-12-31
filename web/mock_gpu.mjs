// Node exercises the shipped platform and Wasm together. Only the device
// is a test double. No rasterization or shader execution in the CI suite.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { prepare } from "./gpu/platform.js";

export async function mockPlatform(canvas, mem, failed, record = () => {}) {
  Object.assign(globalThis, {
    GPUTextureUsage: { COPY_SRC: 1, COPY_DST: 2, TEXTURE_BINDING: 4, STORAGE_BINDING: 8, RENDER_ATTACHMENT: 16 },
    GPUBufferUsage: { MAP_READ: 1, COPY_SRC: 4, COPY_DST: 8, INDEX: 16, VERTEX: 32, UNIFORM: 64, STORAGE: 128 },
    GPUShaderStage: { VERTEX: 1, FRAGMENT: 2 }, GPUMapMode: { READ: 1 },
  });
  const device = {
    limits: { minStorageBufferOffsetAlignment: 256, minUniformBufferOffsetAlignment: 256,
      maxTextureDimension2D: 8192, maxUniformBufferBindingSize: 65536 },
    lost: new Promise(() => {}),
    queue: {
      writeBuffer() {}, submit() {},
      writeTexture(dest, bytes, layout, size) { record("upload", size); },
    },
    createBuffer({ size }) {
      return { size, async mapAsync() {}, getMappedRange() { return this.data ?? new ArrayBuffer(size); },
        unmap() {}, destroy() {} };
    },
    createTexture({ size }) { return { createView: () => ({ size }), destroy() {} }; },
    createSampler() { return {}; },
    createShaderModule({ code, label }) {
      assert.match(code, /@(?:vertex|compute)/, label);
      return { async getCompilationInfo() { return { messages: [] }; } };
    },
    async createComputePipelineAsync({ label }) { return { label, getBindGroupLayout() {} }; },
    createRenderPipeline(desc) { record("pipeline", desc); return desc; },
    createBindGroupLayout() {}, createPipelineLayout() {},
    createBindGroup({ entries }) { return entries; },
    createCommandEncoder() {
      return {
        beginRenderPass({ colorAttachments: [attachment] }) {
          if (attachment.clearValue) record("clear", attachment.clearValue);
          return {
            setPipeline() {}, setVertexBuffer() {}, setBindGroup() {}, drawIndexed() {},
            setIndexBuffer(buffer, format) { record("index", format); },
            setViewport() {}, setScissorRect() {}, end() {},
          };
        },
        beginComputePass() {
          let kernel;
          return {
            setPipeline(pipeline) { kernel = pipeline.label; },
            setBindGroup(index, entries) {
              // Give the still mill a nonempty crop. Picking masks are blank.
              if (kernel !== "crop") return;
              const [w, h] = entries.find(e => e.binding === 1).resource.size;
              entries.find(e => e.binding === 6).resource.buffer.data = new Uint32Array([w, h, w, h]).buffer;
            },
            dispatchWorkgroups() {}, end() {},
          };
        },
        copyTextureToTexture() {}, copyTextureToBuffer() {},
        copyBufferToBuffer(from, offset, to) { to.data = from.data; },
        finish() {},
      };
    },
    pushErrorScope() {}, async popErrorScope() {}, destroy() { record("destroy"); },
  };
  canvas.getContext = name => {
    assert.equal(name, "webgpu");
    return { configure() {}, unconfigure() {}, getCurrentTexture: () => device.createTexture({}) };
  };
  const gpu = {
    getPreferredCanvasFormat: () => "bgra8unorm",
    requestAdapter: async () => ({ info: { vendor: "test", architecture: "mock", isFallbackAdapter: false },
      requestDevice: async () => device }),
  };
  const previous = Object.getOwnPropertyDescriptor(navigator, "gpu"), fetch = globalThis.fetch;
  try {
    Object.defineProperty(navigator, "gpu", { value: gpu, configurable: true });
    globalThis.fetch = (url, opts) => url.pathname?.endsWith(".wgsl")
      ? new Response(readFileSync(url)) : fetch(url, opts);
    return await prepare(canvas, mem, failed, "data:text/javascript,export default 1");
  } finally {
    globalThis.fetch = fetch;
    if (previous) Object.defineProperty(navigator, "gpu", previous);
    else delete navigator.gpu;
  }
}
