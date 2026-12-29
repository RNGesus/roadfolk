// Blood 0.0.25 wasm32. Slice lengths are size_t (i32), explicit u64s are BigInt.
// Keep views private. A Blood allocation can detach every view between two imports.
const decoder = new TextDecoder();
const encoder = new TextEncoder();
export function memoryAccess(getMemory) {
  let buffer, bytes, ints, floats, view;
  function refresh() {
    const next = getMemory().buffer;
    if (buffer === next) return;
    buffer = next;
    bytes = new Uint8Array(buffer);
    ints = new Int32Array(buffer);
    floats = new Float32Array(buffer);
    view = new DataView(buffer);
  }
  function slice(p, n) {
    refresh();
    p >>>= 0;
    if (n < 0 || p + n > bytes.length) throw new RangeError("Blood slice outside linear memory");
    return bytes.subarray(p, p + n);
  }
  return {
    bytes: slice,
    text: (p, n) => decoder.decode(slice(p, n)),
    write(p, n, s) {
      const data = encoder.encode(s).subarray(0, n);
      slice(p, data.length).set(data);
      return BigInt(data.length);
    },
    get ints() { refresh(); return ints; },
    get floats() { refresh(); return floats; },
    get view() { refresh(); return view; },
  };
}

// Both browser renderers deliver the same 16-byte platform.RawEvent records.
export function inputQueue(mem) {
  const events = [];
  function event(kind, code = 0, x = 0, y = 0) {
    events.push([kind, code, x, y]);
  }
  function poll(p, cap) {
    if (events.length === 0 || cap <= 0) return 0n;
    const view = mem.view;
    const count = Math.min(events.length, cap);
    p >>>= 0;
    for (let i = 0; i < count; i++) {
      const [kind, code, x, y] = events[i];
      view.setUint32(p, kind, true);
      view.setUint32(p + 4, code, true);
      view.setFloat32(p + 8, x, true);
      view.setFloat32(p + 12, y, true);
      p += 16;
    }
    if (count < events.length) events.copyWithin(0, count);
    events.length -= count;
    return BigInt(count);
  }

  return { event, poll, clear() { events.length = 0; } };
}
