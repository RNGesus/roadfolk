// Take a snapshot of every draw's uniforms. A writeBuffer to the same offset
// between encoded draws would otherwise give all draws the *last* values.
// One upload per chunk at submission. Old chunks and replaced resources
// stay alive until their last encoder has been submitted.
export function commandStream(device) {
  const B = GPUBufferUsage;
  const { queue } = device;
  const alignment = device.limits.minUniformBufferOffsetAlignment;
  const retired = [], blocks = [], before = [], after = [];
  let encoder, render, block = 0;
  function commands() {
    return encoder ??= device.createCommandEncoder();
  }
  function end() {
    render?.end();
    render = null;
  }
  function retire(object) {
    if (!object) return;
    if (encoder) retired.push(object);
    else object.destroy();
  }
  function flush() {
    end();
    if (!encoder) return;
    for (const upload of before) upload();
    for (const b of blocks) {
      if (b.used) queue.writeBuffer(b.buffer, 0, b.bytes, 0, b.used);
      b.used = 0;
    }
    block = 0;
    queue.submit([encoder.finish()]);
    encoder = null;
    for (const start of after) start();
    after.length = 0;
    for (const object of retired) object.destroy();
    retired.length = 0;
  }
  function uniforms(data) {
    for (;;) {
      if (!blocks[block]) {
        const size = 1 << 20;
        blocks.push({ buffer: device.createBuffer({ label: "Draw uniforms", size, usage: B.UNIFORM | B.COPY_DST }),
          bytes: new Uint8Array(size), used: 0 });
      }
      const b = blocks[block];
      const offset = Math.ceil(b.used / alignment) * alignment;
      if (offset + data.byteLength <= b.bytes.length) {
        b.bytes.set(new Uint8Array(data.buffer, data.byteOffset, data.byteLength), offset);
        b.used = offset + data.byteLength;
        return { buffer: b.buffer, offset, size: data.byteLength };
      }
      block++;
    }
  }
  function begin(descriptor) {
    end();
    return render = commands().beginRenderPass(descriptor);
  }
  function dispatch(pipeline, resources, x, y = 1) {
    end();
    const entries = Object.entries(resources).map(([binding, resource]) => ({ binding: +binding, resource }));
    const group = device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries });
    const pass = commands().beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, group);
    pass.dispatchWorkgroups(x, y);
    pass.end();
  }
  return { commands, begin, end, uniforms, flush, retire, dispatch,
    beforeSubmit(fn) { before.push(fn); }, submitted(fn) { after.push(fn); },
    get pass() { return render; } };
}

// Static meshes stay resident. Immediate draws share disjoint slices of a
// stream until submission. Never retain a typed view into the Wasm heap.
export function geometry(device, stream, mem) {
  const B = GPUBufferUsage;
  const vertices = new Map(), indices = new Map();
  let next = 1;
  function buffer(size, usage) {
    return device.createBuffer({ size: Math.max(4, Math.ceil(size / 4) * 4), usage: usage | B.COPY_DST });
  }
  function write(object, offset, bytes) {
    if (!bytes.length) return;
    if (bytes.length % 4) {
      // The final uint16 in an odd-length draw has no accessible neighbour.
      const padded = new Uint8Array(Math.ceil(bytes.length / 4) * 4);
      padded.set(bytes);
      bytes = padded;
    }
    device.queue.writeBuffer(object, offset, bytes);
  }
  function create(table, bytes, usage, spec) {
    const object = buffer(bytes.length, usage);
    write(object, 0, bytes);
    table.set(next, { object, ...spec });
    return next++;
  }
  function destroy(table, id) {
    stream.retire(table.get(id)?.object);
    table.delete(id);
  }
  // The walk can issue a hundred small immediate draws. Stage their data
  // together and upload once per stream, preserving the original order.
  function arena(size, usage) {
    let object = buffer(size, usage), staging = new Uint8Array(size), offset = 0;
    function upload() {
      if (offset) device.queue.writeBuffer(object, 0, staging, 0, offset);
      offset = 0;
    }
    stream.beforeSubmit(upload);
    function put(bytes) {
      if (offset + bytes.length > object.size) {
        upload();
        stream.retire(object);
        object = buffer(Math.max(object.size * 2, bytes.length), usage);
        staging = new Uint8Array(object.size);
      }
      const start = offset;
      staging.set(bytes, start);
      offset += Math.ceil(bytes.length / 4) * 4;
      return { object, offset: start };
    }
    return { put };
  }
  const vStream = arena(4 << 20, B.VERTEX), iStream = arena(1 << 20, B.INDEX);
  const env = {
    rf_vertices_create(layout, stride, p, n, _usage) {
      return create(vertices, mem.bytes(p, n * stride), B.VERTEX, { layout });
    },
    rf_vertices_update(id, stride, first, p, n) {
      const v = vertices.get(id);
      const bytes = mem.bytes(p, n * stride), start = Number(first) * stride;
      if (!v || start < 0 || (start && start + bytes.length > v.object.size)) throw Error("Invalid vertex update");
      stream.flush();
      if (bytes.length > v.object.size) {
        v.object.destroy();
        v.object = buffer(bytes.length, B.VERTEX);
      }
      write(v.object, start, bytes);
      return 1;
    },
    rf_vertices_destroy(id) { destroy(vertices, id); },
    rf_indices_create(p, n, wide, _usage) {
      return create(indices, mem.bytes(p, n * (wide ? 4 : 2)), B.INDEX, { n, wide });
    },
    rf_indices_update(id, p, n, wide) {
      const i = indices.get(id);
      if (!i || i.wide !== wide) throw Error("Invalid index update");
      const bytes = mem.bytes(p, n * (wide ? 4 : 2));
      stream.retire(i.object);
      i.object = buffer(bytes.length, B.INDEX);
      write(i.object, 0, bytes);
      i.n = n;
      return 1;
    },
    rf_indices_destroy(id) { destroy(indices, id); },
  };
  return { env, vertices, indices, vStream, iStream };
}
