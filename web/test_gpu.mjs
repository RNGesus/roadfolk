// Device-independent checks. The browser comparison separately uses a real
// WebGPU device and rejects any attempt to acquire a GL context.
import assert from "node:assert/strict";
import { prepare } from "./gpu/platform.js";
import { memoryAccess } from "./platform.js";
import { options, renderer } from "./host.js";
import { snapshots } from "./gpu/persistence.js";
import { pictures } from "./gpu/pictures.js";
import { nextLevel } from "./gpu/images.js";

for (const backend of ["auto", "webgpu", "webgl2"]) {
  for (const search of ["?demo&walk=1", "?continue", "?menu=load&agent"]) {
    assert.deepEqual(options(search + "&backend=" + backend), options(search));
  }
}
assert.throws(() => options("?backend=hybrid"), /Unknown renderer/);
const canvas = { getContext() { assert.fail("Unsupported setup tried to claim a canvas"); } };
await assert.rejects(renderer(canvas), /WebGPU is unavailable/);
const { fetch } = globalThis;
try {
  globalThis.isSecureContext = false;
  await assert.rejects(renderer(canvas), /HTTPS or localhost.*saves/);
  globalThis.isSecureContext = true;
  globalThis.fetch = () => new Response("shader");
  let destroyed = 0;
  const device = {
    lost: new Promise(() => {}), destroy() { destroyed++; },
    pushErrorScope() {}, createShaderModule() { throw Error("Invalid shader"); },
  };
  const version = "data:text/javascript,export default 1";
  for (const [adapter, message] of [
    [null, /hardware adapter/],
    [{ info: { isFallbackAdapter: true } }, /hardware adapter/],
    [{ info: {}, requestDevice() { throw Error("Device denied"); } }, /Device denied/],
    [{ info: {}, requestDevice: async () => device }, /Invalid shader/],
  ]) {
    Object.defineProperty(navigator, "gpu", { configurable: true, value: { requestAdapter: async () => adapter } });
    await assert.rejects(prepare(canvas, null, assert.fail, version), message);
  }
  assert.equal(destroyed, 1);
} finally {
  globalThis.fetch = fetch;
  delete globalThis.isSecureContext;
  delete navigator.gpu;
}

// A source texel must affect every destination box it overlaps, and
// clearing a dirty region must also update the final one-pixel mip.
for (let w = 1; w <= 81; w++) {
  for (let x = 0; x < w; x++) {
    const [l, t, r, b] = nextLevel([x, 0, x + 1, 1], w, 1);
    const n = Math.max(1, w >> 1);
    for (let i = 0; i < n; i++)
      assert.equal(i >= l && i < r, (i + 1) * w > x * n && i * w < (x + 1) * n);
    assert.deepEqual([t, b], [0, 1]);
  }
}

const memory = new WebAssembly.Memory({ initial: 1 });
const mem = memoryAccess(() => memory);
const poses = new Map(), queue = [], buffers = [];
for (let i = 1; i <= 5; i++) poses.set(i, { w: 3, h: 2, colour: { texture: i }, surface: { texture: 10 + i } });
mem.ints.set([1, 2, 3, 4, 5]);
const device = {
  createBuffer({ size }) {
    const data = new Uint8Array(size);
    const buffer = {
      data, size,
      mapAsync() {
        assert(!this.mapping && !this.destroyed);
        this.mapping = Promise.withResolvers();
        return this.mapping.promise;
      },
      getMappedRange() { return data.buffer; },
      unmap() { this.mapping = null; },
      destroy() { this.destroyed = true; },
    };
    buffers.push(buffer);
    return buffer;
  },
};
const stream = {
  end() {},
  submitted(fn) { queue.push(fn); },
  commands() { return this; },
  copyTextureToBuffer({ texture, origin }, { buffer, offset, bytesPerRow }, [w, h]) {
    assert.equal(bytesPerRow % 256, 0);
    assert.deepEqual(origin, [8, 8]);
    assert(!buffer.mapping);
    for (let y = 0; y < h; y++) {
      const start = offset + y * bytesPerRow;
      buffer.data.fill(texture, start, start + w * 4);
    }
  },
};
globalThis.GPUBufferUsage = { MAP_READ: 1, COPY_DST: 8 };
globalThis.GPUMapMode = { READ: 1 };
const { rf_wgpu_snapshot: stage, rf_wgpu_snapshot_size: status, rf_wgpu_snapshot_take: take } =
  snapshots(device, stream, mem, poses);
const first = stage(0, 2), second = stage(8, 1), third = stage(12, 1);
assert.ok(first && second && third);
assert.equal(stage(16, 1), 0);
assert.equal(status(first), 0);
assert.ok(buffers.every(b => !b.mapping));
for (const start of queue.splice(0)) start();
buffers[1].mapping.resolve();
buffers[2].mapping.reject(new Error("lost"));
await Promise.resolve();
assert.equal(status(second), 48);
assert.equal(status(first), 0);
assert.equal(status(third), -1);
assert.ok(buffers[2].destroyed);
assert.throws(() => take(second, 64, 24), /Invalid/);
memory.grow(1);
take(second, 65536, 48);
assert.deepEqual(mem.bytes(65536, 48), new Uint8Array(48).fill(3, 0, 24).fill(13, 24));
assert.equal(status(second), -1);
const reused = stage(16, 1);
assert.equal(buffers.length, 3);
queue.shift()();
buffers[0].mapping.resolve();
buffers[1].mapping.resolve();
await Promise.resolve();
assert.equal(status(first), 96);
take(first, 200, 96);
for (const [i, value] of [1, 11, 2, 12].entries()) assert(mem.bytes(200 + i * 24, 24).every(b => b === value));
take(reused, 1000, 48);
assert.equal(mem.bytes(1000, 48)[47], 15);
// A batch of duplicate roof instances and distinct animation poses uses
// one metadata transfer. Neither the ID list nor an output view can be
// borrowed from Wasm after the import returns.
globalThis.GPUTextureUsage = { STORAGE_BINDING: 1, TEXTURE_BINDING: 2, COPY_SRC: 4 };
device.limits = { minStorageBufferOffsetAlignment: 256 };
device.createTexture = () => ({ createView: () => ({}), destroy() {} });
const targets = new Map([[1, { image: { view: {} } }]]);
const jobs = [];
let waiting;
const gpu = pictures(device, {
  uniforms() {}, retire() {}, flush() {},
  dispatch(kernel, bindings) {
    if (kernel !== "mask") return;
    const { buffer, offset, size } = bindings[7];
    jobs.push(offset);
    buffer.data.fill(jobs.length, offset, offset + size);
  },
  commands() { return this; },
  copyBufferToBuffer(from, offset, to) { to.data.set(from.data); },
}, mem, null, targets, { mask: "mask" }, p => { waiting = p; });
const pose = () => gpu.rf_wgpu_pose(1, 1, 9, 8, 1, 0, 0);
const firstRoof = pose(), secondRoof = pose();
mem.ints.set([firstRoof, secondRoof, firstRoof]);
gpu.rf_wgpu_gather(0, 3);
assert.deepEqual(jobs, [0, 256]);
assert.throws(() => gpu.rf_wgpu_mask(firstRoof, 1000, 2), /silhouette/);
memory.grow(1);
mem.ints.fill(0, 0, 3);
const pending = buffers.at(-1);
pending.mapping.resolve();
await waiting;
assert.ok(pending.destroyed);
gpu.rf_wgpu_mask(firstRoof, 131072, 2);
gpu.rf_wgpu_mask(secondRoof, 131088, 2);
assert.deepEqual(mem.bytes(131072, 32), new Uint8Array(32).fill(1, 0, 16).fill(2, 16));
mem.ints.set([firstRoof, secondRoof]);
gpu.rf_wgpu_gather(0, 2);
await waiting;
assert.equal(buffers.at(-1), pending);
gpu.rf_wgpu_release(firstRoof);
assert.throws(() => gpu.rf_wgpu_mask(firstRoof, 0, 2), /silhouette/);
delete globalThis.GPUTextureUsage;
delete globalThis.GPUBufferUsage;
delete globalThis.GPUMapMode;
console.log("PASS legacy URLs, unsupported WebGPU and shader cleanup, dirty mip footprints, deferred picking and optional WebGPU persistence");
