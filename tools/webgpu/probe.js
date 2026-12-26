// Diagnostic only. Serve from the checkout root after web-dev.py --once.
import { assets, open, options, paintings } from '../../web/host.js';
import { browserBridge } from '../../web/bridge.js';
import { createPlatform, memoryAccess } from '../../web/rf_webgl2.js';

const batches = 9, repeats = 30;
const software = /swiftshader|llvmpipe|softpipe|swrast|software rasterizer/i;

// Snapshot the *actual* first parts pass in the Well lineup, not a reconstruction
// from model data. Repeat in place while the game still owns all the bindings.
function capture(gl, draw) {
  const [x, y, width, height] = gl.getParameter(gl.VIEWPORT);
  if (x || y || gl.getParameter(gl.SAMPLES) > 1 || gl.getVertexAttrib(0, gl.VERTEX_ATTRIB_ARRAY_STRIDE) !== 40)
    throw new Error('Unexpected parts target or LitVertex layout');
  const program = gl.getParameter(gl.CURRENT_PROGRAM);
  const matrix = name => gl.getUniform(program, gl.getUniformLocation(program, name));
  const matrices = new Float32Array([...matrix('Projection'), ...matrix('Model')]);
  const vertices = gl.getVertexAttrib(0, gl.VERTEX_ATTRIB_ARRAY_BUFFER_BINDING);
  const previous = gl.getParameter(gl.ARRAY_BUFFER_BINDING);
  gl.bindBuffer(gl.ARRAY_BUFFER, vertices);
  const read = target => {
    const data = new Uint8Array(gl.getBufferParameter(target, gl.BUFFER_SIZE));
    gl.getBufferSubData(target, 0, data);
    return data;
  };
  const vertex = read(gl.ARRAY_BUFFER), index = read(gl.ELEMENT_ARRAY_BUFFER);
  gl.bindBuffer(gl.ARRAY_BUFFER, previous);
  const reference = new Uint8Array(width * height * 4);
  const times = [];
  for (let b = -1; b < batches; b++) {
    const start = performance.now();
    for (let i = 0; i < repeats; i++) {
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      draw();
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, reference);
    }
    if (b >= 0) times.push((performance.now() - start) / repeats);
  }
  if (gl.getError() || gl.isContextLost()) throw new Error('WebGL2 replay failed');
  return { width, height, matrices, vertex, index, reference, times };
}

async function well() {
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl2', { alpha: false, stencil: true, antialias: false });
  const debug = gl?.getExtension('WEBGL_debug_renderer_info');
  const renderer = debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL);
  if (!renderer || software.test(renderer)) throw new Error(`Need hardware WebGL2: ${renderer}`);
  const draw = gl.drawElements.bind(gl);
  let mesh;
  gl.drawElements = (mode, count, type, offset) => {
    const run = () => draw(mode, count, type, offset);
    if (mesh) return run();
    const shaders = gl.getAttachedShaders(gl.getParameter(gl.CURRENT_PROGRAM));
    if (!shaders.some(s => gl.getShaderSource(s).includes('surfaceCode'))) return run();
    if (mode !== gl.TRIANGLES || type !== gl.UNSIGNED_INT || offset) throw new Error('Unexpected index layout');
    mesh = { ...capture(gl, run), count, renderer };
  };

  const query = '?lineup&kinds=Well';
  const files = await Promise.all([...assets, ...paintings(query)].map(async path => {
    const res = await fetch('../../' + path);
    if (!res.ok) throw new Error(`Missing ${path}`);
    return [path, new Uint8Array(await res.arrayBuffer())];
  }));
  let exports;
  const controller = new AbortController();
  const mem = memoryAccess(() => exports.memory);
  const platform = createPlatform(canvas, mem);
  const env = { ...platform.env, ...browserBridge(canvas, mem, false, controller.signal) };
  const wasm = await fetch('../../target/web/native.wasm');
  if (!wasm.ok) throw new Error('Run python3 -I tools/web-dev.py --once first');
  exports = (await WebAssembly.instantiate(await wasm.arrayBuffer(), { env })).instance.exports;
  const id = open(exports, files, options(query).argv, 1280, 720, 1, platform);
  exports.roadfolk_close(id);
  controller.abort();
  if (!mesh) throw new Error('No Well parts draw');
  return mesh;
}

const format = 'rgba8unorm';
const depthStencil = { format: 'depth24plus-stencil8', depthWriteEnabled: true, depthCompare: 'less-equal' };
const blend = {
  color: { srcFactor: 'zero', dstFactor: 'one-minus-src', operation: 'add' },
  alpha: { srcFactor: 'zero', dstFactor: 'one', operation: 'add' },
};

// With no mesh, run the same state fixtures as native.py. Never resolve IDs.
async function makePass(device, module, samples, mesh) {
  const shadow = samples === 4;
  const { width, height } = mesh ?? { width: 65, height: 32 };
  const size = [width, height];
  const pitch = Math.ceil(width * 4 / 256) * 256;
  const layout = { arrayStride: 40, attributes: [
    { shaderLocation: 0, offset: 0, format: 'float32x3' },
    { shaderLocation: 2, offset: 20, format: 'uint8x4' },
    { shaderLocation: 3, offset: 24, format: 'float32x4' },
  ] };
  const pipeline = await device.createRenderPipelineAsync({
    layout: 'auto', depthStencil, multisample: { count: samples },
    vertex: { module, entryPoint: mesh ? 'parts' : 'triangle', buffers: mesh ? [layout] : [] },
    fragment: { module, entryPoint: shadow ? 'shadow' : 'pack', targets: [{ format, blend: shadow ? blend : undefined }] },
  });
  const attachment = GPUTextureUsage.RENDER_ATTACHMENT;
  const out = device.createTexture({ format, size, usage: attachment | GPUTextureUsage.COPY_SRC });
  const color = shadow ? device.createTexture({ format, size, sampleCount: 4, usage: attachment }) : out;
  const depth = device.createTexture({ format: depthStencil.format, size, sampleCount: samples, usage: attachment });
  const descriptor = {
    colorAttachments: [{ view: color.createView(), resolveTarget: shadow ? out.createView() : undefined,
      clearValue: mesh ? [0, 0, 0, 0] : [200, 150, 100, 177].map(c => c / 255), loadOp: 'clear', storeOp: 'store' }],
    depthStencilAttachment: { view: depth.createView(), depthClearValue: 1, depthLoadOp: 'clear',
      depthStoreOp: 'discard', stencilReadOnly: true },
  };
  function upload(data, usage) {
    const buffer = device.createBuffer({ size: data.byteLength, usage: usage | GPUBufferUsage.COPY_DST });
    device.queue.writeBuffer(buffer, 0, data);
    return buffer;
  }
  let vertex, index, group;
  if (mesh) {
    vertex = upload(mesh.vertex, GPUBufferUsage.VERTEX);
    index = upload(mesh.index, GPUBufferUsage.INDEX);
    group = device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [
      { binding: 0, resource: { buffer: upload(mesh.matrices, GPUBufferUsage.UNIFORM) } },
    ] });
  }
  const stages = Array.from({ length: 3 }, () => ({
    buffer: device.createBuffer({ size: pitch * height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ }),
    bytes: new Uint8Array(width * height * 4),
  }));
  return async function render(slot, first = 0) {
    const { buffer, bytes } = stages[slot];
    const encoder = device.createCommandEncoder();
    const draw = encoder.beginRenderPass(descriptor);
    draw.setPipeline(pipeline);
    if (mesh) {
      draw.setBindGroup(0, group);
      draw.setVertexBuffer(0, vertex);
      draw.setIndexBuffer(index, 'uint32');
      draw.drawIndexed(mesh.count);
    } else draw.draw(6, 1, first);
    draw.end();
    encoder.copyTextureToBuffer({ texture: out }, { buffer, bytesPerRow: pitch }, size);
    device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    const mapped = new Uint8Array(buffer.getMappedRange());
    for (let y = 0; y < height; y++) bytes.set(mapped.subarray(y * pitch, y * pitch + width * 4), y * width * 4);
    buffer.unmap();
    return bytes;
  };
}

async function checkState(device, module, samples) {
  const render = await makePass(device, module, samples);
  const shadow = samples === 4;
  for (const [i, tag] of (shadow ? [null] : [128, 214, 249]).entries()) {
    const bytes = await render(0, i * 6);
    const expected = shadow ? [160, 90, 40, 177] : [177, 63, 191, tag];
    for (const [x, y, rgba] of [[32, 16, expected], [5, 1, expected], [5, 30, [200, 150, 100, 177]]]) {
      const at = (y * 65 + x) * 4;
      if (rgba.some((v, c) => bytes[at + c] !== v))
        throw new Error(`${samples}x (${x},${y}): ${bytes.slice(at, at + 4)} != ${rgba}`);
    }
    if (shadow && !bytes.some((v, j) => j % 4 === 0 && v > 160 && v < 200)) throw new Error('No MSAA edge');
  }
}

async function replay(device, module, mesh) {
  const render = await makePass(device, module, 1, mesh);
  const serial = [], triple = [];
  for (let b = -1; b < batches; b++) {
    for (const n of (b % 2 ? [1, 3] : [3, 1])) {
      const start = performance.now();
      for (let i = 0; i < repeats; i += n) {
        if (n === 1) await render(0);
        else await Promise.all([render(0), render(1), render(2)]);
      }
      if (b >= 0) (n === 1 ? serial : triple).push((performance.now() - start) / repeats);
    }
  }
  const [gpu, second, third] = await Promise.all([render(0), render(1), render(2)]);
  if (gpu.some((v, i) => v !== second[i] || v !== third[i])) throw new Error('Inconsistent WebGPU staging buffers');
  const gl = mesh.reference;
  const diff = [0, 0, 0, 0];
  let covered = 0, coverageChanges = 0, depthOverOne = 0, changed = 0;
  // post.blood reconstructs depth as (G * 255 + B) / (255 * 255).
  const depth = (bytes, i) => bytes[i + 1] * 255 + bytes[i + 2];
  for (let i = 0; i < gl.length; i += 4) {
    if (gl[i + 3]) covered++;
    if (!!gl[i + 3] !== !!gpu[i + 3]) coverageChanges++;
    if (Math.abs(depth(gl, i) - depth(gpu, i)) > 1) depthOverOne++;
    let different = false;
    for (let c = 0; c < 4; c++) {
      if (gl[i + c] !== gpu[i + c]) { diff[c]++; different = true; }
    }
    if (different) changed++;
  }
  if (!covered || coverageChanges >= covered) throw new Error('Empty or disjoint Well render');
  return { covered, changed, diff, coverageChanges, depthOverOne, serial, triple };
}

export async function compare() {
  const adapter = await navigator.gpu?.requestAdapter();
  if (!adapter) throw new Error('No WebGPU adapter (check secure context and Vulkan support)');
  const { vendor, architecture, description, isFallbackAdapter } = adapter.info;
  if (isFallbackAdapter || software.test(`${vendor} ${architecture} ${description}`) || !vendor || vendor === 'google')
    throw new Error(`Need hardware WebGPU: ${vendor} ${architecture} ${description}`);
  const mesh = await well();
  const device = await adapter.requestDevice();
  try {
    device.pushErrorScope('validation');
    const module = device.createShaderModule({ code: await (await fetch('parts.wgsl')).text() });
    await checkState(device, module, 1);
    await checkState(device, module, 4);
    const result = await replay(device, module, mesh);
    const error = await device.popErrorScope();
    if (error) throw new Error(error.message);
    return { browser: navigator.userAgent, webgpu: { vendor, architecture, description, isFallbackAdapter },
      webgl: mesh.renderer, width: mesh.width, height: mesh.height, indices: mesh.count,
      repeats, gl: mesh.times, ...result };
  } finally { device.destroy(); }
}
