import { test } from "node:test";
import assert from "node:assert/strict";
import { inspect, colourIn } from "./webgpu/overlap.js";

// A disputed sample at (1.5, 1.5) on an 8x8, bottom-up target. WebGPU's
// row pitch is deliberately different from GL's. Each part is one face.
function compare(options = {}) {
  const { dz = 0, tilt = 0, edge = 0, hidden = false, covered = true } = options;
  const vertices = new Uint8Array(9 * 40);
  const coords = new Float32Array(vertices.buffer);
  for (let k = 0; k < 3; k++) {
    for (const [j, [x, y]] of [[edge, 0], [8, 0], [edge, 8]].entries()) {
      const i = 3 * k + j;
      const z = k === 2 ? -0.5 : k === 1 ? dz + tilt * (y - 1.5) : 0;
      coords.set([x / 4 - 1, y / 4 - 1, z], i * 10);
      vertices[40 * i + 23] = 100 + k;
    }
  }
  const mesh = { vertices, indices: Array.from({ length: hidden ? 9 : 6 }, (_, i) => i), w: 8, h: 8,
    matrix: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] };
  const a = new Uint8Array(8 * 32), b = new Uint8Array(8 * 256);
  a.set([100, 0, 0, 220], 32 + 4);
  b.set([101, 0, 0, covered ? 220 : 0], 256 + 4);
  return inspect(mesh, a, b, 256);
}

test("locates disputed coplanar faces in top-down sprite coordinates", () => {
  const r = compare();
  assert.equal(r.changed, 1);
  assert.equal(r.covered, 1);
  assert.equal(r.coplanar, 1);
  assert.deepEqual(r.pairs[0].ids, [100, 101]);
  assert.deepEqual(r.pairs[0].bounds, [0, 3, 0, 3]);
  assert.equal(compare({ edge: 1.48 }).coplanar, 1);
  assert.equal(compare({ dz: 1e-6 }).coplanar, 1);
});

test("rejects silhouettes, shared edges, hidden surfaces and intersecting planes", () => {
  const half = compare({ covered: false });
  assert.equal(half.changed, 1);
  assert.equal(half.covered, 0);
  assert.equal(half.coplanar, 0);
  assert.equal(compare({ edge: 1.495 }).coplanar, 0);
  assert.equal(compare({ hidden: true }).coplanar, 0);
  assert.equal(compare({ dz: 3e-6 }).coplanar, 0);
  assert.equal(compare({ tilt: 0.1 }).coplanar, 0);
});

test("the final colour check includes both bounds and keeps alpha independent", () => {
  const before = new Uint8Array(3 * 2 * 4);
  const after = before.slice();
  after.set([255, 0, 0, 255], 0);
  after.set([8, 0, 8, 190], 4);
  after.set([1, 21, 17, 0], 16);
  assert.deepEqual(colourIn([1, 0, 1, 1], 3, before, after), { peak: 21, over8: 1, alpha: 1 });
  assert.deepEqual(colourIn([2, 0, 2, 1], 3, before, after), { peak: 0, over8: 0, alpha: 0 });
  assert.throws(() => colourIn([1, 0, 3, 1], 3, before, after), /crop/);
});
