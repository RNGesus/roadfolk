// Optional and untimed. Payloads and encoded copies, not bus traffic.
// Instrument the browser APIs separately from the game's host calls.
export function wrap(object, name, fn) {
  const original = object[name];
  object[name] = function(...args) {
    const result = original.apply(this, args);
    fn.call(this, result, ...args);
    return result;
  };
}

export function diagnostics() {
  const details = {};
  let phase = details.setup = {}, current, state, previous;
  let frames = 0;
  const names = new Map(), bindings = [];
  function add(name, bytes = 0) {
    const item = phase[name] ??= { calls: 0, bytes: 0 };
    item.calls++;
    item.bytes += bytes;
  }
  function pixels(size) {
    return 4 * (size[0] ?? size.width) * (size[1] ?? size.height);
  }
  const q = GPUQueue.prototype, cmd = GPUCommandEncoder.prototype, b = GPUBufferUsage;
  wrap(q, "writeBuffer", (_, buffer, offset, data, start = 0, size) => {
    const unit = data.BYTES_PER_ELEMENT ?? 1;
    const n = (size ?? (data.byteLength / unit - start)) * unit;
    add(buffer.usage & b.VERTEX ? "vertices" : buffer.usage & b.INDEX ? "indices" : "uniforms", n);
  });
  wrap(q, "writeTexture", (_, dest, data, layout, size) => add("texture", pixels(size)));
  wrap(q, "submit", () => add("submits"));
  wrap(cmd, "copyTextureToTexture", (_, src, dest, size) => add("gpuTextureCopies", pixels(size)));
  wrap(cmd, "copyTextureToBuffer", (_, src, dest, size) => add("persistenceCopies", pixels(size)));
  wrap(cmd, "copyBufferToBuffer", (_, src, start, dst, offset, size) => add("metadataCopies", size));
  wrap(GPUBuffer.prototype, "mapAsync", function(_, mode, offset, size) { add("maps", size ?? this.size); });
  wrap(GPUBuffer.prototype, "getMappedRange", data => add("mappedBytes", data.byteLength));
  wrap(GPUComputePassEncoder.prototype, "dispatchWorkgroups", () => add("dispatches"));
  wrap(GPUDevice.prototype, "createRenderPipeline", () => add("newRenderPipelines"));

  function setup({ env, mem }) {
    function record(name, fn) { wrap(env, name, fn); }
    record("rf_web_bake_take", (ok, p, n) => { if (ok) add("storageToWasm", n); });
    record("rf_web_bake_write", (_, path, len, p, n) => add("wasmToStorageQueue", n));
    record("rf_uniform_floats", (_, at, size, p, n) => { if (at >= 0) add("uniformArguments", 4 * n); });
    record("rf_uniform_i32", (_, at) => { if (at >= 0) add("uniformArguments", 4); });
    record("rf_texture_bind", (_, i, id) => { bindings[i] = id; });
    record("rf_wgpu_program", (id, p, n) => names.set(id, mem.text(p, n)));
    record("rf_shader_use", (_, id) => { current = names.get(id); });
    record("rf_set_depth", (_, test, write) => { state = [test, write]; });
    record("rf_draw_indexed", (_, v, i, start, n) => {
      add("indexed");
      add("draw/" + current);
      if (current === "walk" && state?.[1] && phase === details.steady) {
        const key = [v, i, start, n, bindings[0], bindings[1]].join("/");
        if (key === previous) add("adjacentSameMeshAndTextures");
        previous = key;
      } else previous = null;
      phase.triangles = (phase.triangles ?? 0) + Math.floor(n / 3);
    });
    record("rf_draw_immediate", (_, layout, stride, p, count, ip, n) => {
      add("immediate");
      previous = null;
      add("draw/" + current);
      phase.triangles = (phase.triangles ?? 0) + Math.floor(n / 3);
    });
    record("rf_swap_buffers", () => {
      if (phase === details.steady) frames++;
      previous = null;
    });
    record("rf_wgpu_pose", () => add("poses"));
    record("rf_wgpu_file", () => add("filed"));
    record("rf_wgpu_photo", () => add("millBounds", 16));
    record("rf_wgpu_mask", (_, id, p, words) => add("maskToWasm", words * 8));
    record("rf_wgpu_snapshot_take", (_, ticket, p, n) => add("persistenceToWasm", n));
  }
  return {
    setup,
    reset() { phase = details.catalogue = {}; },
    ready() { phase = details.settling = {}; },
    steady() { phase = details.steady = {}; },
    finish() { return { ...details, frames }; },
  };
}
