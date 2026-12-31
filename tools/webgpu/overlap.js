// Orthographic bake coordinates before the final two-by-two reduction.
// The tolerances here classify evidence. They never affect rendering.
function plane([a, b, c]) {
  const x = b.x - a.x, y = b.y - a.y, z = b.z - a.z;
  const u = c.x - a.x, v = c.y - a.y, w = c.z - a.z;
  const l = y * w - z * v, m = z * u - x * w, n = x * v - y * u;
  const limit = 1e-5 * Math.hypot(l, m, n);
  return p => Math.abs((p.x - a.x) * l + (p.y - a.y) * m + (p.z - a.z) * n) <= limit;
}

function candidates(p) {
  const near = p.hits.filter(hit => hit.depth <= p.front + 1e-6);
  for (const a of near) if (a.id === p.before) {
    for (const b of near) if (b.id === p.after) {
      if (a.tri.every(plane(b.tri)) && b.tri.every(plane(a.tri))) return [a, b];
    }
  }
}

function project({ vertices, matrix: m, w, h }) {
  // LitVertex is 40 bytes. The part ID is the alpha byte of the colour.
  const f = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.length / 4);
  const projected = [];
  for (let i = 0; i < f.length; i += 10) {
    const x = f[i], y = f[i + 1], z = f[i + 2];
    const axis = j => 0.5 * (m[j] * x + m[j + 4] * y + m[j + 8] * z + m[j + 12] + 1);
    projected.push({ x, y, z, u: axis(0) * w, v: axis(1) * h, depth: axis(2), id: vertices[i * 4 + 23] });
  }
  return projected;
}

function edge(a, b, p) { return (b.u - a.u) * (p.v - a.v) - (b.v - a.v) * (p.u - a.u); }
function length(a, b) { return Math.hypot(a.u - b.u, a.v - b.v); }

function intersect(mesh, rows) {
  const vertices = project(mesh), ids = mesh.indices;
  for (let i = 0; i < ids.length; i += 3) {
    const a = vertices[ids[i]], b = vertices[ids[i + 1]], c = vertices[ids[i + 2]];
    const area = edge(a, b, c);
    if (!area) continue;
    const left = Math.min(a.u, b.u, c.u), right = Math.max(a.u, b.u, c.u);
    const top = Math.max(a.v, b.v, c.v);
    for (let y = Math.ceil(Math.min(a.v, b.v, c.v) - 0.5); y + 0.5 <= top; y++) {
      const row = rows.get(y);
      if (!row) continue;
      for (const p of row) {
        if (p.u < left || p.u > right) continue;
        const u = edge(b, c, p) / area, v = edge(c, a, p) / area, t = edge(a, b, p) / area;
        if (Math.min(u, v, t) < 0) continue;
        // Every covering triangle can hide a pair, even a third part.
        const depth = u * a.depth + v * b.depth + t * c.depth;
        p.front = Math.min(p.front, depth);
        if (a.id !== p.before && a.id !== p.after) continue;
        const inside = Math.abs(area) * Math.min(u / length(b, c), v / length(c, a), t / length(a, b));
        if (inside >= 0.01) p.hits.push({ tri: [a, b, c], index: i / 3, id: a.id, depth });
      }
    }
  }
}

export function inspect(mesh, before, after, stride) {
  const { w, h } = mesh;
  if (before.length !== 4 * w * h || stride < 4 * w || after.length !== stride * h) throw Error("Inconsistent part target size");
  const points = [], rows = new Map();
  let changed = 0;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = 4 * (y * w + x), j = y * stride + 4 * x;
    if (before[i] === after[j]) continue;
    changed++;
    if (!before[i + 3] || !after[j + 3]) continue;
    if (!rows.has(y)) rows.set(y, []);
    const p = { u: x + 0.5, v: y + 0.5, before: before[i], after: after[j], front: Infinity, hits: [] };
    rows.get(y).push(p);
    points.push(p);
  }
  if (points.length) intersect(mesh, rows);
  const pairs = new Map();
  let coplanar = 0;
  for (const p of points) {
    const pair = candidates(p);
    if (!pair) continue;
    coplanar++;
    const [a, b] = pair.sort((a, b) => a.id - b.id);
    const key = a.id + "/" + b.id;
    // The part target starts at the bottom. Sprite crops start at the top.
    const x = Math.floor(p.u / 2), y = Math.floor((h - p.v) / 2);
    if (!pairs.has(key)) pairs.set(key, {
      ids: [a.id, b.id], triangles: [a.index, b.index], samples: 0, bounds: [x, y, x, y],
      corners: pair.map(face => face.tri.map(p => [p.x, p.y, p.z].map(n => +n.toFixed(5)))),
    });
    const group = pairs.get(key);
    group.samples++;
    const [l, t, r, d] = group.bounds;
    group.bounds = [Math.min(l, x), Math.min(t, y), Math.max(r, x), Math.max(d, y)];
  }
  return { changed, covered: points.length, coplanar, pairs: [...pairs.values()].sort((a, b) => b.samples - a.samples) };
}

// A raw disagreement can disappear in the final picture. Measure RGB
// and alpha separately across its inclusive top-down sprite bounds.
export function colourIn([left, top, right, bottom], width, before, after) {
  if (before.length !== after.length || left < 0 || top < 0 || right >= width || (bottom + 1) * width * 4 > before.length)
    throw Error("Invalid seam crop");
  let peak = 0, over8 = 0, alpha = 0;
  for (let y = top; y <= bottom; y++) for (let x = left; x <= right; x++) {
    const i = 4 * (y * width + x);
    const d = Math.max(Math.abs(before[i] - after[i]), Math.abs(before[i + 1] - after[i + 1]), Math.abs(before[i + 2] - after[i + 2]));
    peak = Math.max(peak, d);
    if (d > 8) over8++;
    if (before[i + 3] !== after[i + 3]) alpha++;
  }
  return { peak, over8, alpha };
}
