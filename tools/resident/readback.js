// A sliding window of three catalogue models (including all their poses).
// Refuse overflow rather than grow without bound. Resize only idle slots.
const limit = 18;
export function readback(allocate, fail) {
  const free = [], pending = [];
  const stats = {peak: 0, allocations: 0, capacity: 0};
  let stopped;
  function check() { if (stopped) throw stopped; }
  function cancel(error = Error('Readback cancelled')) {
    if (stopped) return;
    stopped = error;
    for (const {buffer} of [...pending, ...free]) buffer.destroy();
    pending.length = free.length = 0;
  }
  function reserve(bytes) {
    check();
    if (pending.length >= limit) throw Error('Readback queue full');
    const slot = free.pop() ?? {};
    if (!slot.buffer || slot.buffer.size < bytes) {
      stats.capacity += bytes - (slot.buffer?.size ?? 0);
      stats.allocations++;
      slot.buffer?.destroy();
      slot.buffer = allocate(bytes);
    }
    pending.push(slot);
    stats.peak = Math.max(stats.peak, pending.length);
    return slot.buffer;
  }
  function start(pose, size, mode, inspect) {
    check();
    const slot = pending.at(-1);
    if (!slot || slot.wait) throw Error('Missing readback reservation');
    slot.pose = pose;
    slot.inspect = inspect;
    slot.mapped = false;
    // Attach a rejection handler immediately, even for a non-head slot.
    slot.wait = slot.buffer.mapAsync(mode, 0, size).then(() => { slot.mapped = true; }, error => {
      if (!stopped) { cancel(error); fail(error); }
    });
  }
  function head() {
    check();
    if (!pending.length) throw Error('Readback queue empty');
    return pending[0];
  }
  function collect(rgba, map) {
    const slot = head();
    const {w, h, size, pitch} = slot.pose;
    if (!slot.mapped || rgba.length !== w*h*4 || rgba.length + map.length !== size) throw Error('Unexpected pose');
    const bytes = new Uint8Array(slot.buffer.getMappedRange(0, size + pitch*2*h));
    rgba.set(bytes.subarray(0, rgba.length));
    map.set(bytes.subarray(rgba.length, size));
    if (pitch) {
      const raw = new Uint8Array(w*h*16);
      for (let y = 0; y < 2*h; y++) {
        const offset = size + y*pitch;
        raw.set(bytes.subarray(offset, offset+w*8), y*w*8);
      }
      slot.inspect(w, h, raw, rgba, map);
    }
    slot.buffer.unmap();
    pending.shift();
    free.push({buffer: slot.buffer});
  }
  return {reserve, start, ready: () => head().mapped, wait: () => head().wait, collect, cancel, stats,
    get length() { return pending.length; }};
}

// Matched delayed-read GL control. Intercept only Baker's raw pixel reads,
// keeping the host's normal resolve, framebuffer restoration and error checks.
export function packBuffers(gl, raw, submitted) {
  const original = gl.readPixels;
  const free = [], pending = [];
  const target = gl.PIXEL_PACK_BUFFER;
  let current;
  function pack(x, y, w, h, format, type, data) {
    if (!current) {
      if (pending.length >= limit) throw Error('PBO queue full');
      current = free.pop() ?? {buffer: gl.createBuffer(), capacity: 0};
      current.bytes = data.length;
      current.offset = 0;
    }
    const slot = current;
    if (slot.bytes !== data.length) throw Error('Unmatched GL planes');
    gl.bindBuffer(target, slot.buffer);
    if (slot.capacity < 2*slot.bytes) {
      slot.capacity = 2*slot.bytes;
      gl.bufferData(target, slot.capacity, gl.STREAM_READ);
    }
    original.call(gl, x, y, w, h, format, type, slot.offset);
    gl.bindBuffer(target, null);
    if (slot.offset) {
      slot.fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      pending.push(slot);
      current = null;
      submitted();
    } else slot.offset = slot.bytes;
  }
  return {
    read(...args) {
      gl.readPixels = pack;
      try { return raw(...args); } finally { gl.readPixels = original; }
    },
    ready() {
      const state = gl.clientWaitSync(pending[0].fence, 0, 0);
      if (state === gl.WAIT_FAILED) throw Error('PBO fence failed');
      return state !== gl.TIMEOUT_EXPIRED;
    },
    collect(image, ids) {
      const slot = pending[0];
      if (!slot || slot.bytes !== image.length || slot.bytes !== ids.length) throw Error('Unexpected GL pose');
      pending.shift();
      gl.deleteSync(slot.fence);
      gl.bindBuffer(target, slot.buffer);
      gl.getBufferSubData(target, 0, image);
      gl.getBufferSubData(target, slot.bytes, ids);
      gl.bindBuffer(target, null);
      free.push(slot);
    },
    get length() { return pending.length + Number(!!current); },
    cancel() {
      for (const slot of pending) gl.deleteSync(slot.fence);
      for (const slot of [...pending, ...free, current]) if (slot) gl.deleteBuffer(slot.buffer);
    },
  };
}
