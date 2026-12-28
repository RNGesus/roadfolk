// Device-independent checks. The browser comparison separately uses a real
// WebGPU device and rejects any attempt to acquire a GL context.
import assert from "node:assert/strict";
import { memoryAccess } from "./platform.js";
import { options, renderer } from "./host.js";
import { snapshots } from "./gpu/persistence.js";
import { nextLevel } from "./gpu/images.js";
import { rendererVersion } from "./gpu/version.js";
import { cacheVersion } from "../tools/webgpu/cache-version.mjs";

assert.equal(rendererVersion, cacheVersion(), "Renderer changed. Run node tools/webgpu/cache-version.mjs");

assert.equal(options("").backend, "webgl2");
assert.equal(options("?backend=auto").backend, "auto");
assert.equal(new TextDecoder().decode(options("?backend=webgpu&walk=1").argv), "--walk");
assert.throws(() => options("?backend=hybrid"), /Unknown renderer/);
const canvas = { getContext() { assert.fail("Strict WebGPU must never probe GL"); } };
await assert.rejects(renderer("webgpu", canvas, null, null), /WebGPU/);
assert.equal((await renderer("webgl2", canvas, null, null)).backend, "webgl2");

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
delete globalThis.GPUBufferUsage;
delete globalThis.GPUMapMode;
console.log("PASS strict selection, dirty mip footprints and optional WebGPU persistence");
