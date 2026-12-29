// A model, including all its poses, is one optional IndexedDB write. Copies
// are ordered after the WGSL work and don't own the rig or any Wasm views.
// Staging can be busy, fail or complete in any order without delaying a draw.
const limit = 24 * 1024 * 1024;
export function snapshots(device, stream, mem, poses) {
  const transfers = new Map(), pool = [];
  let next = 1, bytes = 0;
  function borrow(size) {
    const index = pool.findIndex(b => b.size >= size);
    if (index >= 0) return pool.splice(index, 1)[0];
    while (pool.length && bytes + size > limit) {
      const old = pool.pop();
      bytes -= old.size;
      old.destroy();
    }
    if (bytes + size > limit) return null;
    const buffer = device.createBuffer({ label: "IndexedDB snapshot", size,
      usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
    bytes += size;
    return buffer;
  }
  function forget(ticket, t) {
    transfers.delete(ticket);
    bytes -= t.buffer.size;
    t.buffer.destroy();
  }
  function request(p, n) {
    if (transfers.size >= 3 || !n) return 0;
    const ids = mem.ints.subarray(p >>> 2, (p >>> 2) + n);
    const first = poses.get(ids[0]);
    const { w, h } = first;
    const row = w * 4, pitch = Math.ceil(row / 256) * 256;
    const planes = [];
    for (const id of ids) {
      const pose = poses.get(id);
      if (pose.w !== w || pose.h !== h || !!pose.surface !== !!first.surface)
        throw Error("Inconsistent WebGPU snapshot poses");
      planes.push(pose.colour.texture);
      if (pose.surface) planes.push(pose.surface.texture);
    }
    const rows = h * planes.length;
    if (row * rows > 8 * 1024 * 1024) return -1;
    const size = pitch * rows;
    if (size > limit) return -1;
    const buffer = borrow(size);
    if (!buffer) return 0;
    stream.end();
    let offset = 0;
    for (const texture of planes) {
      stream.commands().copyTextureToBuffer({ texture, origin: [8, 8] },
        { buffer, offset, bytesPerRow: pitch }, [w, h]);
      offset += pitch * h;
    }
    const t = { buffer, row, pitch, rows, size, state: 0 };
    const ticket = next++;
    transfers.set(ticket, t);
    stream.submitted(() => {
      buffer.mapAsync(GPUMapMode.READ, 0, size).then(() => { t.state = row * rows; },
        () => { t.state = -1; });
    });
    return ticket;
  }
  function status(ticket) {
    const t = transfers.get(ticket);
    if (!t) return -1;
    if (t.state < 0) forget(ticket, t);
    return t.state;
  }
  function take(ticket, p, n) {
    const t = transfers.get(ticket);
    if (!t || n <= 0 || t.state !== n) throw Error("Invalid WebGPU snapshot request");
    const { buffer, row, pitch, rows, size } = t;
    const dest = mem.bytes(p, n);
    const data = new Uint8Array(buffer.getMappedRange(0, size));
    if (row === pitch) dest.set(data);
    else for (let i = 0; i < rows; i++) dest.set(data.subarray(i * pitch, i * pitch + row), i * row);
    buffer.unmap();
    transfers.delete(ticket);
    if (pool.length < 3) pool.push(buffer);
    else forget(ticket, t);
  }
  return { rf_wgpu_snapshot: request, rf_wgpu_snapshot_size: status, rf_wgpu_snapshot_take: take };
}
