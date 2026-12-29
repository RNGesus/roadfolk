// Dirty rectangles are half-open in the source level. Project both ends,
// rounding outwards at every step (including odd and 1-texel dimensions).
export function nextLevel([x, y, r, b], width, height) {
  const w = Math.max(1, width >> 1), h = Math.max(1, height >> 1);
  return [Math.floor(x * w / width), Math.floor(y * h / height),
    Math.ceil(r * w / width), Math.ceil(b * h / height)];
}

export function images(device, stream, mem, mip, invalidate) {
  const T = GPUTextureUsage;
  const textures = new Map(), samplers = new Map();
  const units = [];
  let next = 1;
  function sampler(filter, mipmaps, clamp) {
    const key = filter + 4 * Number(mipmaps) + 8 * Number(clamp);
    if (!samplers.has(key)) {
      const mode = clamp ? "clamp-to-edge" : "repeat";
      samplers.set(key, device.createSampler({
        addressModeU: mode, addressModeV: mode,
        minFilter: filter ? "linear" : "nearest",
        magFilter: filter === 1 ? "linear" : "nearest",
        mipmapFilter: mipmaps && filter ? "linear" : "nearest",
      }));
    }
    return samplers.get(key);
  }
  function mark(t, x, y, w, h) {
    if (t.levels === 1) return;
    if (!t.dirty) t.dirty = [x, y, x + w, y + h];
    else {
      const [l, top, r, b] = t.dirty;
      t.dirty = [Math.min(l, x), Math.min(top, y), Math.max(r, x + w), Math.max(b, y + h)];
    }
  }
  function refresh(t) {
    if (!t.dirty) return;
    let rect = t.dirty;
    let w = t.w, h = t.h;
    for (let i = 1; i < t.levels; ++i) {
      rect = nextLevel(rect, w, h);
      const [x, y, r, b] = rect;
      stream.dispatch(mip, [t.views[i - 1], t.views[i], stream.uniforms(new Uint32Array(rect))],
        Math.ceil((r - x) / 8), Math.ceil((b - y) / 8));
      w = Math.max(1, w >> 1);
      h = Math.max(1, h >> 1);
    }
    t.dirty = null;
  }
  function create(w, h, filter, mipmaps, clamp, target = false) {
    if (w < 1 || h < 1 || Math.max(w, h) > device.limits.maxTextureDimension2D) throw Error("Invalid texture dimensions");
    const levels = mipmaps ? 1 + Math.floor(Math.log2(Math.max(w, h))) : 1;
    const usage = T.TEXTURE_BINDING | T.COPY_SRC | T.COPY_DST |
      (mipmaps ? T.STORAGE_BINDING : 0) | (target ? T.RENDER_ATTACHMENT : 0);
    const object = device.createTexture({ size: [w, h], usage, format: "rgba8unorm", mipLevelCount: levels });
    const view = object.createView();
    const views = levels === 1 ? [view] : Array.from({ length: levels },
      (_, baseMipLevel) => object.createView({ baseMipLevel, mipLevelCount: 1 }));
    const texture = { id: next++, w, h, object, view, views, levels, sampler: sampler(filter, mipmaps, clamp) };
    textures.set(texture.id, texture);
    return texture;
  }
  function upload(t, x, y, w, h, bytes) {
    if (!t || bytes.length !== w * h * 4 || x < 0 || y < 0 || x + w > t.w || y + h > t.h)
      throw Error("Invalid RGBA8 upload");
    if (!w || !h) return;
    device.queue.writeTexture({ texture: t.object, origin: [x, y] }, bytes, { bytesPerRow: w * 4 }, [w, h]);
    mark(t, x, y, w, h);
  }
  function remove(id) {
    const t = textures.get(id);
    if (!t || id === white.id) return;
    invalidate();
    textures.delete(id);
    stream.retire(t.object);
  }
  const white = create(1, 1, 0, false, true);
  upload(white, 0, 0, 1, 1, Uint8Array.of(255, 255, 255, 255));
  const env = {
    rf_wgpu_empty: (w, h, filter, mipmaps, clamp) => create(w, h, filter, mipmaps, clamp).id,
    rf_wgpu_refresh: id => refresh(textures.get(id)),
    rf_texture_create(w, h, p, n, filter, mipmaps, clamp) {
      const t = create(w, h, filter, mipmaps, clamp);
      upload(t, 0, 0, w, h, mem.bytes(p, n));
      refresh(t);
      return t.id;
    },
    rf_texture_update(id, x, y, w, h, p, n, mipmaps) {
      const t = textures.get(id);
      upload(t, x, y, w, h, mem.bytes(p, n));
      if (mipmaps) refresh(t);
      return 1;
    },
    rf_texture_bind(unit, id) { units[unit] = textures.get(id); },
    rf_texture_destroy: remove,
    rf_texture_white: () => white.id,
  };
  return { env, units, textures, create, remove, mark, white };
}
