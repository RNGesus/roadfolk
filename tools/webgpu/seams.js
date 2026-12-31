// Untimed catalogue only. Copy the actual part IDs before the baker
// reuses the target. Leave the game and its renderer imports unchanged
// outside the disposable diagnostic pages.
import { CATALOGUE } from "./measure.js";
import { placements } from "./atlas.js";
import { inspect, colourIn } from "./overlap.js";
import { wrap } from "./diagnostics.js";

// One pose per record. The complete set can exceed the size limit
// for a single IndexedDB value. The next navigation has a fresh device.
async function records(data) {
  const db = await new Promise((resolve, reject) => {
    const req = indexedDB.open("roadfolk-parts-test", 1);
    req.onupgradeneeded = () => req.result.createObjectStore("poses");
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction("poses", data ? "readwrite" : "readonly");
      const store = tx.objectStore("poses");
      if (data) for (const pose of data) store.add(pose, pose.name);
      const read = data ? null : store.getAll();
      tx.oncomplete = () => resolve(read?.result);
      tx.onabort = () => reject(tx.error);
    });
  } finally {
    db.close();
  }
}

function gpuParts(env, mem, device, poses) {
  const targets = new Map(), pictures = new Map();
  let last, vertices, indices, matrix, pending;
  wrap(device, "createTexture", texture => {
    if (texture.format === "rgba8unorm" && texture.sampleCount === 1) last = texture;
  });
  wrap(env, "rf_target_create", id => targets.set(id, last));
  // Each pose uploads a fresh indexed mesh. The final projection
  // belongs to the parts pass. Never keep a view into Wasm's heap.
  wrap(env, "rf_vertices_create", (_, layout, stride, p, n) => {
    if (stride === 40) vertices = mem.bytes(p, n * stride).slice();
  });
  wrap(env, "rf_indices_create", (_, p, n, wide) => {
    if (wide) indices = new Uint32Array(mem.bytes(p, n * 4).slice().buffer);
  });
  wrap(env, "rf_uniform_floats", (_, loc, size, p, n) => {
    if (size === 16 && n === 16) matrix = mem.floats.slice(p >>> 2, (p >>> 2) + 16);
  });

  // Encode the copy after the render pass has ended, immediately before
  // the compute pass that reads this same texture. Keep one submission.
  const proto = GPUCommandEncoder.prototype, pass = proto.beginComputePass;
  proto.beginComputePass = function(...args) {
    if (pending) {
      const { texture, buffer, w, h, stride } = pending;
      this.copyTextureToBuffer({ texture }, { buffer, bytesPerRow: stride }, [w, h]);
      pending = null;
    }
    return pass.apply(this, args);
  };
  const bake = env.rf_wgpu_pose;
  env.rf_wgpu_pose = (lit, parts, width, height, ...args) => {
    const w = 2 * width, h = 2 * height, stride = Math.ceil(w / 64) * 256;
    const buffer = device.createBuffer({ size: stride * h, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const pose = { buffer, w, h, stride, vertices, indices, matrix };
    pending = { ...pose, texture: targets.get(parts) };
    const id = bake(lit, parts, width, height, ...args);
    if (pending || !vertices || !indices || !matrix) throw Error("Missing parts pass or geometry");
    pictures.set(id, pose);
    poses.push(pose);
    vertices = indices = matrix = null;
    return id;
  };
  wrap(env, "rf_wgpu_file", (_, id, c, s, x, y) => {
    if (pictures.has(id)) pictures.get(id).at = [x, y].join("/");
  });
}

// On a disposable reference page only, let the first part win an exact
// depth tie instead of the last. Near ties can still vary across devices.
// The lit pass and the ordinary comparison page keep the game's settings.
export function audit({ env, mem, platform }, action) {
  const poses = [], gpu = platform.device;
  gpuParts(env, mem, gpu, poses);
  let changed = 0;
  if (action === "record") {
    const create = gpu.createRenderPipeline;
    gpu.createRenderPipeline = function(desc) {
      if (desc.label?.startsWith("parts/") && desc.depthStencil?.depthCompare === "less-equal") {
        desc = { ...desc, depthStencil: { ...desc.depthStencil, depthCompare: "less" } };
        changed++;
      }
      return create.call(this, desc);
    };
  }
  return async (e, id) => {
    const { slots } = placements(e, id);
    const names = new Map([...slots].map(([key, v]) => [[v.x, v.y].join("/"), key]));
    for (const pose of poses) {
      pose.name = names.get(pose.at);
      const slot = slots.get(pose.name);
      if (!slot || slot.w * 2 !== pose.w || slot.h * 2 !== pose.h) throw Error("Unexpected pose at " + pose.at);
      names.delete(pose.at);
    }
    if (slots.size !== CATALOGUE.poses || names.size) throw Error("Incomplete comparison");
    if (action === "record") {
      if (!changed) throw Error("No parts depth comparison was changed");
      const data = [];
      for (const { name, buffer, w, h, stride } of poses) {
        try {
          await buffer.mapAsync(GPUMapMode.READ);
          const pixels = new Uint8Array(buffer.getMappedRange());
          const bytes = new Uint8Array(w * h * 4);
          for (let y = 0; y < h; y++)
            bytes.set(pixels.subarray(y * stride, y * stride + w * 4), y * w * 4);
          data.push({ name, w, h, bytes });
        } finally { buffer.destroy(); }
      }
      await records(data);
      return { reference: poses.length, depthCompare: "less", pipelines: changed };
    }
    const before = new Map((await records()).map(p => [p.name, p]));
    const rows = [];
    for (const p of poses) {
      const reference = before.get(p.name);
      if (reference?.w !== p.w || reference.h !== p.h) throw Error("Missing reference pose " + p.name);
      try {
        await p.buffer.mapAsync(GPUMapMode.READ);
        const row = inspect(p, reference.bytes, new Uint8Array(p.buffer.getMappedRange()), p.stride);
        rows.push({ name: p.name, w: p.w / 2, h: p.h / 2, ...row });
      } finally {
        p.buffer.destroy();
      }
    }
    return rows;
  };
}

// Only the compare page has both sets of final, unpadded colour bytes.
export function measureSeams(poses, before, after) {
  for (const { name, w, pairs } of poses) {
    const a = before.get(name).colour, b = after.get(name).colour;
    for (const pair of pairs) pair.colour = colourIn(pair.bounds, w, a, b);
  }
}
