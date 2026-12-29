// Untimed readback of *final* sheets only. Persist a reference between
// navigations so even comparison pages never need both graphics contexts.
const gutter = 8;
function check(condition, message) { if (!condition) throw Error(message); }

export function placements(e, id) {
  const capacity = 128 * 1024;
  const p = e.blood_alloc(capacity, 16) >>> 0;
  const n = e.roadfolk_placements(id, p, capacity);
  check(p && n && n <= capacity, "Missing atlas manifest");
  const text = new TextDecoder().decode(new Uint8Array(e.memory.buffer, p, n));
  e.blood_free(p, capacity);
  const [dimensions, ...lines] = text.trim().split("\n");
  const [width, height] = dimensions.split(" ").map(Number);
  const slots = new Map();
  for (const line of lines) {
    const [x, y, w, h, weather, index, ...key] = line.split(" ");
    const name = key.join(" ") + "/" + index;
    check(!slots.has(name), "Repeated slot " + name);
    slots.set(name, { x: +x, y: +y, w: +w, h: +h, surface: weather === "true" });
  }
  return { width, height, slots };
}

// Copy all levels in one submission when checking a staged load. Include
// unused texels and the last 1x1 level. Hash the resulting bytes only on
// the untimed verification path.
async function gpuPixels(device, texture, width, height, result, checkMips) {
  const copies = [];
  let size = 0;
  const levels = checkMips ? texture.mipLevelCount : 1;
  for (let mipLevel = 0; mipLevel < levels; mipLevel++) {
    const w = Math.max(1, width >> mipLevel), h = Math.max(1, height >> mipLevel);
    const bytesPerRow = Math.ceil(w / 64) * 256;
    copies.push({ mipLevel, size: [w, h], offset: size, bytesPerRow });
    size += bytesPerRow * h;
  }
  const staging = device.createBuffer({ size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
  const encoder = device.createCommandEncoder();
  for (const { mipLevel, size, offset, bytesPerRow } of copies)
    encoder.copyTextureToBuffer({ texture, mipLevel }, { buffer: staging, offset, bytesPerRow }, size);
  device.queue.submit([encoder.finish()]);
  await staging.mapAsync(GPUMapMode.READ);
  result.captureBytes += size;
  const data = staging.getMappedRange();
  if (checkMips) {
    result.levels = levels;
    result.hashes.push(await hash(data));
  }
  const pixels = new Uint32Array(data.slice(0, width * height * 4));
  staging.destroy();
  return pixels;
}

function glPixels(gl, texture, width, height, level = 0) {
  const fbo = gl.createFramebuffer();
  const data = new Uint8Array(width * height * 4);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER, fbo);
  gl.framebufferTexture2D(gl.READ_FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, level);
  gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, data);
  gl.deleteFramebuffer(fbo);
  check(gl.getError() === 0, "Invalid GL atlas read");
  return new Uint32Array(data.buffer);
}

async function hash(data) {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", data));
  return Array.from(digest, b => b.toString(16).padStart(2, "0")).join("");
}

function unpack(src, width, height, { x, y, w, h }) {
  check(x >= gutter && y >= gutter && x + w + gutter <= width && y + h + gutter <= height, "Invalid atlas rectangle");
  const out = new Uint32Array(w * h);
  for (let j = -gutter; j < h + gutter; j++) {
    const row = (y + j) * width + x;
    const edge = (y + Math.min(Math.max(j, 0), h - 1)) * width + x;
    if (j >= 0 && j < h) out.set(src.subarray(row, row + w), j * w);
    for (let i = -gutter; i < w + gutter; i++) {
      if (j >= 0 && j < h && i >= 0 && i < w) continue;
      check(src[row + i] === src[edge + Math.min(Math.max(i, 0), w - 1)], "Wrong gutter at " + [x + i, y + j]);
    }
  }
  return new Uint8Array(out.buffer);
}

function reference(value) {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("roadfolk-atlas-test", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("poses");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      const tx = db.transaction("poses", value ? "readwrite" : "readonly");
      const store = tx.objectStore("poses");
      const op = value ? store.put(value, "reference") : store.get("reference");
      tx.oncomplete = () => { db.close(); resolve(op.result); };
      tx.onabort = () => { db.close(); reject(tx.error); };
    };
  });
}
function totals() { return { pixels: 0, changed: 0, over8: 0, alpha: 0, mask: 0, max: 0, absolute: 0 }; }
function diff(stats, a, b, crossings) {
  check(a.length === b.length, "Mismatched plane size");
  stats.pixels += a.length / 4;
  let large = 0;
  for (let i = 0; i < a.length; i += 4) {
    let peak = 0;
    for (let c = 0; c < 4; c++) {
      const delta = Math.abs(a[i + c] - b[i + c]);
      peak = Math.max(peak, delta);
      stats.absolute += delta;
    }
    if (peak) stats.changed++;
    if (peak > 8) large++;
    if (a[i + 3] !== b[i + 3]) stats.alpha++;
    if ((a[i + 3] >= 128) !== (b[i + 3] >= 128)) {
      stats.mask++;
      if (crossings) crossings.push([i / 4, a[i + 3], b[i + 3]]);
    }
    stats.max = Math.max(stats.max, peak);
  }
  stats.over8 += large;
  return large;
}

export function inspectAtlas({ platform, env }, getGL, onCompare) {
  const gpu = platform.device;
  const method = gpu ? "rf_wgpu_empty" : "rf_texture_create";
  const original = env[method];
  const sheets = [];
  let last, created = 0;
  if (gpu) {
    const create = gpu.createTexture;
    gpu.createTexture = function(desc) { return last = create.call(this, desc); };
  }
  env[method] = (...args) => {
    const id = original(...args);
    const [filter, mips] = args.slice(-3);
    if (args[0] === 4096 && filter === 1 && mips) {
      const gl = getGL();
      created++;
      sheets.push(gpu ? last : gl.getParameter(gl.TEXTURE_BINDING_2D));
      if (sheets.length > 2) sheets.shift();
    }
    return id;
  };
  return async (e, id, action) => {
    const { width, height, slots } = placements(e, id);
    check(sheets.length === 2, "Expected two model sheets");
    const result = { width, height, poses: slots.size, captureBytes: gpu ? 0 : width * height * 8, checked: 0 };
    if (gpu && action !== "compare") result.hashes = [];
    for (const [layer, name] of ["colour", "surface"].entries()) {
      const data = gpu ? await gpuPixels(gpu, sheets[layer], width, height, result, !!result.hashes) : glPixels(getGL(), sheets[layer], width, height);
      for (const slot of slots.values()) {
        if (layer && !slot.surface) continue;
        slot[name] = unpack(data, width, height, slot);
        result.checked += (slot.w + 2 * gutter) * (slot.h + 2 * gutter);
      }
    }
    if (action === "sampling") {
      check(!gpu && created > 2, "Expected a staged GL repack");
      result.repacks = created / 2 - 1;
      result.slots = Object.fromEntries(slots);
      for (const slot of slots.values()) {
        slot.colour = await hash(slot.colour);
        if (slot.surface) slot.surface = await hash(slot.surface);
      }
      result.mips = [];
      for (const sheet of sheets) {
        const hashes = [];
        for (let level = 1; level <= Math.floor(Math.log2(Math.max(width, height))); level++) {
          const pixels = glPixels(getGL(), sheet, Math.max(1, width >> level), Math.max(1, height >> level), level);
          result.captureBytes += pixels.byteLength;
          hashes.push(await hash(pixels));
        }
        result.mips.push(hashes);
      }
      return result;
    }
    if (action === "record") {
      await reference({ slots, hashes: result.hashes });
      return result;
    }
    const { slots: before, hashes } = await reference();
    if (action === "identical") check(hashes.every((h, i) => h === result.hashes[i]), "Cache changed mip contents");
    check(before?.size === slots.size, "Different pose count");
    result.colour = totals();
    result.surface = totals();
    result.moved = 0;
    result.maskEdges = [];
    const differences = [];
    for (const [name, b] of slots) {
      const a = before.get(name);
      check(a && a.w === b.w && a.h === b.h && !!a.surface === !!b.surface, "Mismatched pose " + name);
      if (a.x !== b.x || a.y !== b.y) result.moved++;
      const crossings = [];
      const over8 = diff(result.colour, a.colour, b.colour, crossings);
      if (crossings.length) result.maskEdges.push({ name, w: b.w, h: b.h,
        texels: crossings.map(([i, gl, gpu]) => [i % b.w, Math.floor(i / b.w), gl, gpu]) });
      if (over8) differences.push({ name, over8 });
      if (a.surface) diff(result.surface, a.surface, b.surface);
    }
    onCompare?.(before, slots);
    result.largest = differences.sort((a, b) => b.over8 - a.over8).slice(0, 10);
    return result;
  };
}
