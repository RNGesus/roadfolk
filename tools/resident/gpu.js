// One ordered queue, one reusable rig. Nothing here owns the game's WebGL canvas.
import {skyCells} from './cells.js';
import {readback} from './readback.js';
const T = globalThis.GPUTextureUsage, B = globalThis.GPUBufferUsage;
const format = 'rgba8unorm';
const depthFormat = 'depth24plus-stencil8';
const tile = 640, side = 4096;

async function shader(device, name) {
  const response = await fetch(new URL(name + '.wgsl', import.meta.url));
  if (!response.ok) throw Error(response.statusText);
  const module = device.createShaderModule({label: name, code: await response.text()});
  const errors = (await module.getCompilationInfo()).messages.filter(m => m.type === 'error');
  if (errors.length) throw Error(errors.map(m => `${name}:${m.lineNum}: ${m.message}`).join('\n'));
  return module;
}

export async function prepare(adapter, fail, {bridge, compare}) {
  const device = await adapter.requestDevice();
  const reads = readback(size => device.createBuffer({size, usage: B.MAP_READ | B.COPY_DST}), fail);
  let closed = false;
  function stop(error) {
    if (closed) return;
    closed = true;
    reads.cancel(error);
    device.destroy();
    if (error) fail(error);
  }
  device.lost.then(info => stop(Error('Device lost: ' + info.message)));
  device.onuncapturederror = event => stop(Error(event.error.message));
  try {
    device.pushErrorScope('validation');
    const rig = await createRig(device, reads, bridge, compare);
    const error = await device.popErrorScope();
    if (error) throw Error(error.message);
    // Do not swallow asynchronous validation errors during normal shutdown.
    device.pushErrorScope('validation');
    return {...rig, reads, stop};
  } catch (error) {
    stop();
    throw error;
  }
}

async function createRig(device, reads, bridge, compare) {
  const [lighting, post] = await Promise.all(['lighting', 'post'].map(name => shader(device, name)));
  const buffers = [{arrayStride: 40, attributes: [
    {shaderLocation: 0, offset: 0, format: 'float32x3'},
    {shaderLocation: 1, offset: 12, format: 'float32x2'},
    {shaderLocation: 2, offset: 20, format: 'uint8x4'},
    {shaderLocation: 3, offset: 24, format: 'float32x4'},
  ]}];
  const render = (vertex, fragment, count) => device.createRenderPipelineAsync({
    layout: 'auto', vertex: {module: lighting, entryPoint: vertex, buffers},
    fragment: {module: lighting, entryPoint: fragment, targets: [{format}]},
    multisample: {count}, depthStencil: {format: depthFormat, depthWriteEnabled: true, depthCompare: 'less-equal'},
  });
  const compute = entryPoint => device.createComputePipelineAsync({layout: 'auto', compute: {module: post, entryPoint}});
  const [depth, lit, parts, reduce, file, consume] = await Promise.all([
    render('depthVertex', 'depthColour', 4), render('lighting', 'paint', 4), render('parts', 'pack', 1),
    compute('reduce'), compute('file'), compute('consume'),
  ]);
  const {queue} = device;
  const cells = skyCells();
  function texture(width, height, usage, sampleCount = 1, type = format) {
    return device.createTexture({size: [width, height], usage, format: type, sampleCount});
  }
  function target(w, h, count, usage) {
    const colour = texture(w, h, T.RENDER_ATTACHMENT | usage);
    const ms = count === 4 ? texture(w, h, T.RENDER_ATTACHMENT, count) : null;
    const z = texture(w, h, T.RENDER_ATTACHMENT, count, depthFormat);
    return {colour, view: colour.createView(), ms: ms?.createView(), z: z.createView(),
      destroy() { colour.destroy(); ms?.destroy(); z.destroy(); }};
  }
  const sun = target(1536, 1536, 4, T.TEXTURE_BINDING);
  const scratch = target(tile, tile, 4, T.COPY_SRC);
  const sky = texture(tile * 6, tile * 4, T.COPY_DST | T.TEXTURE_BINDING);
  const sheet = () => texture(side, side, T.TEXTURE_BINDING | T.STORAGE_BINDING | (compare ? T.COPY_SRC : 0));
  const sheets = [sheet(), sheet()];
  const [models, surfaces] = sheets.map(t => t.createView());
  // CPU sunlight.Shade.bake is common to both paths. File it on the consuming device.
  const shades = bridge ? null : texture(720*5, 144*13, T.TEXTURE_BINDING | T.COPY_DST);
  let shadeCount = 0;
  function shade(bytes) {
    if (bytes.length !== 720*144*4 || shadeCount >= 65) throw Error('Ground shadow sheet mismatch');
    const origin = [shadeCount % 5 * 720, Math.floor(shadeCount / 5) * 144];
    queue.writeTexture({texture: shades, origin}, bytes, {bytesPerRow: 720*4}, [720, 144]);
    shadeCount++;
  }
  const buffer = (size, usage) => device.createBuffer({size, usage});
  const params = buffer(524 * 4, B.UNIFORM | B.COPY_DST);
  const job = buffer(32, B.UNIFORM | B.COPY_DST);
  function group(pipeline, entries) {
    return device.createBindGroup({layout: pipeline.getBindGroupLayout(0), entries: Object.entries(entries)
      .map(([binding, value]) => ({binding: +binding, resource: value instanceof GPUBuffer ? {buffer: value} : value}))});
  }
  const depthGroup = group(depth, [params]), partsGroup = group(parts, [params]);
  const litGroup = group(lit, [params, sun.view, sky.createView(), device.createSampler()]);
  let image, ids, reduced, pixels, vertices, indices, reduceGroup, fileGroup, consumeGroup;
  let data, top = 0;
  const shelves = [];
  // Same best-fit rule as native.Shelves, in submission order, on a dedicated sheet.
  function place(w, h) {
    w += 16;
    h += 16;
    let best;
    for (const row of shelves) {
      if (row.h >= h && row.x + w <= side && (!best || row.h < best.h)) best = row;
    }
    if (w <= side && top + h <= side && (!best || best.h * 3 > h * 4)) {
      best = {x: 0, y: top, h};
      top += h;
      shelves.push(best);
    }
    if (!best) throw Error('WebGPU atlas overflow');
    best.x += w;
    return [best.x - w + 8, best.y + 8];
  }
  function reserve(w, h, shrink) {
    if (!shrink) {
      if (image && image.colour.width >= 2*w && image.colour.height >= 2*h) return;
      w = Math.max(w, (image?.colour.width || 0) / 2);
      h = Math.max(h, (image?.colour.height || 0) / 2);
    }
    for (const old of [image, ids, reduced, pixels]) old?.destroy();
    image = target(2*w, 2*h, 4, T.TEXTURE_BINDING);
    ids = target(2*w, 2*h, 1, T.TEXTURE_BINDING | T.COPY_SRC);
    reduced = buffer(w*h*4, B.STORAGE);
    pixels = buffer(w*h*8, B.STORAGE | B.COPY_SRC);
    reduceGroup = group(reduce, [job, image.view, ids.view, reduced]);
    fileGroup = group(file, {0: job, 2: ids.view, 3: reduced, 4: models, 5: surfaces});
    consumeGroup = group(consume, {0: job, 6: models, 7: surfaces, 8: pixels});
  }
  function upload(old, bytes, usage) {
    if (!old || old.size < bytes.byteLength) {
      old?.destroy();
      old = buffer(bytes.byteLength, usage | B.COPY_DST);
    }
    queue.writeBuffer(old, 0, bytes);
    return old;
  }
  function submit(mesh, projection, shrink = false, staged = false) {
    if (remaining) throw Error('Rig already in use');
    const base = projection.length !== 0;
    if (base) {
      if (projection.length !== 524) throw Error('Unexpected camera / AO layout');
      data = projection.slice();
      for (let i = 0; i < cells.length; i++) data[428 + i*4 + 3] = cells[i];
      queue.writeBuffer(params, 0, data);
    }
    const [w, h, extent, fine, , , , weather] = data;
    const [x, y] = place(w, h);
    reserve(w, h, base && shrink);
    const spec = new Uint32Array([w, h, x, y, 0, fine, weather, 0]);
    new Float32Array(spec.buffer)[4] = extent;
    queue.writeBuffer(job, 0, spec);
    vertices = upload(vertices, mesh.vertices, B.VERTEX);
    indices = upload(indices, mesh.indices, B.INDEX);
    // Do not retain Wasm views while the game advances between chunks.
    remaining = passes(mesh.indices.byteLength / 4, base, staged, {w, h, x, y, weather});
    return advance();
  }
  function* passes(count, base, staged, {w, h, x, y, weather}) {
    let encoder = device.createCommandEncoder();
    function draw(rt, pipeline, bindings, width, height, instance = 0) {
      const clearValue = pipeline === depth ? [1,1,1,1] : [0,0,0,0];
      const pass = encoder.beginRenderPass({colorAttachments: [{view: rt.ms ?? rt.view,
        resolveTarget: rt.ms ? rt.view : undefined, clearValue, loadOp: 'clear', storeOp: rt.ms ? 'discard' : 'store'}],
        depthStencilAttachment: {view: rt.z, depthClearValue: 1, depthLoadOp: 'clear', depthStoreOp: 'discard', stencilReadOnly: true}});
      pass.setViewport(0, 0, width, height, 0, 1);
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, bindings);
      pass.setVertexBuffer(0, vertices);
      pass.setIndexBuffer(indices, 'uint32');
      pass.drawIndexed(count, 1, 0, 0, instance);
      pass.end();
    }
    if (base) {
      draw(sun, depth, depthGroup, 1536, 1536, 24);
      for (let i = 0; i < 24; i++) {
        if (staged && i && i % 8 === 0) {
          queue.submit([encoder.finish()]);
          yield;
          encoder = device.createCommandEncoder();
        }
        draw(scratch, depth, depthGroup, tile, tile, i);
        encoder.copyTextureToTexture({texture: scratch.colour},
          {texture: sky, origin: [i % 6 * tile, Math.floor(i / 6) * tile]}, [tile, tile]);
      }
    }
    draw(image, lit, litGroup, 2*w, 2*h);
    draw(ids, parts, partsGroup, 2*w, 2*h);
    function dispatch(pipeline, bindings, pad = 0) {
      const pass = encoder.beginComputePass();
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, bindings);
      pass.dispatchWorkgroups(Math.ceil((w + pad) / 8), Math.ceil((h + pad) / 8));
      pass.end();
    }
    dispatch(reduce, reduceGroup);
    dispatch(file, fileGroup, 16);
    dispatch(consume, consumeGroup);
    const size = w*h*4*(1 + weather);
    // Diagnostic rows travel with this pose, never with the resizable rig.
    const pitch = compare ? Math.ceil(w * 8 / 256) * 256 : 0;
    const pose = {w, h, size, x, y, pitch, base};
    if (bridge) {
      const staging = reads.reserve(size + pitch*2*h);
      encoder.copyBufferToBuffer(pixels, 0, staging, 0, size);
      if (compare) encoder.copyTextureToBuffer({texture: ids.colour},
        {buffer: staging, offset: size, bytesPerRow: pitch}, [2*w, 2*h]);
    }
    queue.submit([encoder.finish()]);
    return pose;
  }
  let remaining;
  function advance() {
    const {value, done} = remaining.next();
    if (done) remaining = null;
    return value;
  }
  function map(pose, inspect) {
    reads.start(pose, pose.size + pose.pitch*2*pose.h, GPUMapMode.READ, inspect);
  }
  async function collect(pose, rgba, surface, inspect, timing) {
    let t;
    if (timing) {
      t = performance.now();
      await queue.onSubmittedWorkDone();
      timing.fence += performance.now() - t;
      t = performance.now();
    }
    map(pose, inspect);
    await reads.wait();
    if (timing) {
      timing.map += performance.now() - t;
      t = performance.now();
    }
    reads.collect(rgba, surface);
    if (timing) timing.copy += performance.now() - t;
  }
  return {device, submit, map, advance, collect, shade, sheets, cells};
}
