import test from "node:test";
import assert from "node:assert/strict";
import { identity, summarize } from "./webgpu/measure.js";

test("GPU comparisons reject software, missing identity and fallback", () => {
  const hardware = ["amd", "gcn-5", "", "", false];
  const gpu = bakeDriver => ({ backend: "webgpu", bakeDriver });
  const gl = (name, software = 0) => ({ backend: "webgl2",
    bakeDriver: { text: ["AMD", name], identified: true, software } });
  assert.equal(identity(gpu(hardware), "webgpu"), hardware);
  assert.equal(identity(gl("radeonsi renoir"), "webgl2").software, 0);
  assert.throws(() => identity(gl("radeonsi renoir"), "webgpu"), /fallback/i);
  assert.throws(() => identity(gpu(hardware.with(4, true)), "webgpu"), /fallback/i);
  assert.throws(() => identity(gpu(hardware.with(1, "")), "webgpu"));
  assert.throws(() => identity(gpu(hardware.with(3, "SwiftShader")), "webgpu"), /software/i);
  assert.throws(() => identity(gl("llvmpipe"), "webgl2"), /software/i);
  assert.throws(() => identity(gl("unknown", 1), "webgl2"));
});

test("frame pacing keeps stalls and uses elapsed time for throughput", () => {
  assert.equal(summarize([]), null);
  const gaps = [...Array(18).fill(10), 30, 190];
  assert.deepEqual(summarize(gaps), {
    n: 20, p50: 10, p95: 30, p99: 190, max: 190, over25: 2, over33: 1, fps: 50,
  });
});
