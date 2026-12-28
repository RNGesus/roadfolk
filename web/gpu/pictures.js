// Final pictures stay on the device even across atlas repacks. The bank
// owns one padded colour texture per pose, plus a surface where applicable.
import { snapshots } from "./persistence.js";

const gutter = 8;
export function pictures(device, stream, mem, images, targets, pipelines, defer) {
  const B = GPUBufferUsage, T = GPUTextureUsage;
  const poses = new Map();
  let next = 1, reduced;
  function plane(w, h) {
    const texture = device.createTexture({ size: [w, h], format: "rgba8unorm",
      usage: T.STORAGE_BINDING | T.TEXTURE_BINDING | T.COPY_SRC });
    return { texture, view: texture.createView() };
  }
  const unused = plane(1, 1);
  function picture(w, h, weather) {
    const width = w + 2 * gutter, height = h + 2 * gutter;
    const pose = { id: next++, w, h, width, height, colour: plane(width, height),
      surface: weather ? plane(width, height) : null };
    poses.set(pose.id, pose);
    return pose;
  }
  function job(w, h, x, y, extent = 0, fine = 0, weather = 0) {
    const data = new Uint32Array([w, h, x, y, 0, fine, weather, 0]);
    new Float32Array(data.buffer)[4] = extent;
    return stream.uniforms(data);
  }
  function dispatch(kernel, bindings, w, h) {
    stream.dispatch(kernel, bindings, Math.ceil(w / 8), Math.ceil(h / 8));
  }
  function bake(lit, parts, w, h, extent, fine, weather) {
    const pose = picture(w, h, weather);
    const params = job(w, h, gutter, gutter, extent, fine, weather);
    const ids = targets.get(parts).image.view;
    if (!reduced || reduced.size < w * h * 4) {
      stream.retire(reduced);
      reduced = device.createBuffer({ size: w * h * 4, usage: B.STORAGE });
    }
    const scratch = { buffer: reduced };
    dispatch(pipelines.reduce, [params, targets.get(lit).image.view, ids, scratch], w, h);
    dispatch(pipelines.file, { 0: params, 2: ids, 3: scratch, 4: pose.colour.view,
      5: (pose.surface ?? unused).view }, pose.width, pose.height);
    // Bound transient mesh and MSAA lifetimes in non-staged captures too.
    stream.flush();
    return pose.id;
  }

  // Read only the four crop coordinates or a tightly packed 1-bit hit mask.
  // Never borrow a Wasm slice across a promise, or use these bytes to draw.
  async function metadata(size, encode) {
    const output = device.createBuffer({ size, usage: B.STORAGE | B.COPY_SRC });
    const staging = device.createBuffer({ size, usage: B.MAP_READ | B.COPY_DST });
    try {
      encode(output);
      stream.commands().copyBufferToBuffer(output, 0, staging, 0, size);
      stream.flush();
      try {
        await staging.mapAsync(GPUMapMode.READ);
      } catch (error) {
        // On loss, the buffer can be invalidated before device.lost runs.
        throw Error("WebGPU metadata transfer failed. Reload to restart.", { cause: error });
      }
      return staging.getMappedRange().slice(0);
    } finally {
      staging.destroy();
      output.destroy();
    }
  }
  let bounds;
  async function crop(src) {
    const { image } = targets.get(src);
    const bytes = await metadata(16, buffer => {
      dispatch(pipelines.crop, { 1: image.view, 6: { buffer } }, image.w, image.h);
    });
    const [left, top, right, bottom] = new Uint32Array(bytes);
    const x = image.w - left, y = image.h - top, w = right - x, h = bottom - y;
    if (w <= 0 || h <= 0) throw Error("Empty still mill");
    bounds = { src, x, y, w, h };
  }
  function photo(src, p, n) {
    if (n !== 4 || src !== bounds?.src) throw Error("Missing mill bounds");
    const { x, y, w, h } = bounds;
    bounds = null;
    const { image } = targets.get(src);
    const pose = picture(w, h, false);
    dispatch(pipelines.photograph, { 0: job(w, h, x, y), 1: image.view, 4: pose.colour.view }, pose.width, pose.height);
    mem.ints.set([x, y, w, h], p >>> 2);
    return pose.id;
  }
  async function gather(p, n) {
    const jobs = [];
    let total = 0;
    const alignment = device.limits.minStorageBufferOffsetAlignment;
    for (const id of new Set(mem.ints.subarray(p >>> 2, (p >>> 2) + n))) {
      const pose = poses.get(id);
      if (pose.mask) continue;
      const size = Math.ceil(pose.w * pose.h / 64) * 8;
      const offset = Math.ceil(total / alignment) * alignment;
      jobs.push({ pose, offset, size });
      total = offset + size;
    }
    if (!total) return;
    const bytes = await metadata(total, buffer => {
      for (const { pose, offset, size } of jobs) {
        stream.dispatch(pipelines.mask, { 1: pose.colour.view, 7: { buffer, offset, size } }, Math.ceil(size / 256));
      }
    });
    for (const { pose, offset, size } of jobs) pose.mask = new Uint8Array(bytes, offset, size);
  }
  function mask(id, p, words) {
    const bits = poses.get(id)?.mask;
    if (bits?.length !== words * 8) throw Error("Missing or invalid WebGPU silhouette");
    mem.bytes(p, bits.length).set(bits);
  }
  function file(id, colour, surface, x, y, pad) {
    const pose = poses.get(id);
    if (pad !== gutter || !pose) throw Error("Invalid resident picture or atlas gutter");
    x -= pad;
    y -= pad;
    const { width, height } = pose;
    stream.end();
    function copy(from, to) {
      const t = images.textures.get(to);
      stream.commands().copyTextureToTexture({ texture: from.texture }, { texture: t.object, origin: [x, y] }, [width, height]);
      images.mark(t, x, y, width, height);
    }
    copy(pose.colour, colour);
    if (pose.surface) copy(pose.surface, surface);
  }
  function release(id) {
    const pose = poses.get(id);
    if (!pose) return;
    poses.delete(id);
    stream.retire(pose.colour.texture);
    stream.retire(pose.surface?.texture);
  }
  return {
    ...snapshots(device, stream, mem, poses),
    rf_wgpu_pose: bake,
    rf_wgpu_crop: src => defer(crop(src)),
    rf_wgpu_photo: photo,
    rf_wgpu_file: file,
    rf_wgpu_gather: (p, n) => defer(gather(p, n)),
    rf_wgpu_mask: mask,
    rf_wgpu_release: release,
  };
}
