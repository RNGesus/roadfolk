// Diagnostic only. Serve from the checkout root after web-dev.py --once.
import { assets, open, options, paintings } from '../../web/host.js';
import { browserBridge } from '../../web/bridge.js';
import { createPlatform, memoryAccess } from '../../web/rf_webgl2.js';

export const batches = 9, repeats = 30;
export const software = /swiftshader|llvmpipe|softpipe|swrast|software rasterizer/i;

// Snapshot the *actual* first parts pass in the Well lineup, not a reconstruction
// from model data. Repeat in place while the game still owns all the bindings.
function capture(gl, draw) {
  const [x, y, width, height] = gl.getParameter(gl.VIEWPORT);
  if (x || y || gl.getParameter(gl.SAMPLES) > 1 || gl.isEnabled(gl.BLEND) || gl.isEnabled(gl.CULL_FACE) ||
      !gl.isEnabled(gl.DEPTH_TEST) || !gl.getParameter(gl.DEPTH_WRITEMASK) || gl.getParameter(gl.DEPTH_FUNC) !== gl.LEQUAL)
    throw new Error('Unexpected parts target or render state');
  for (const [loc, size, type, offset] of [[0, 3, gl.FLOAT, 0], [2, 4, gl.UNSIGNED_BYTE, 20], [3, 4, gl.FLOAT, 24]]) {
    const attr = key => gl.getVertexAttrib(loc, key);
    if (!attr(gl.VERTEX_ATTRIB_ARRAY_ENABLED) || attr(gl.VERTEX_ATTRIB_ARRAY_STRIDE) !== 40 ||
        attr(gl.VERTEX_ATTRIB_ARRAY_SIZE) !== size || attr(gl.VERTEX_ATTRIB_ARRAY_TYPE) !== type ||
        attr(gl.VERTEX_ATTRIB_ARRAY_NORMALIZED) || gl.getVertexAttribOffset(loc, gl.VERTEX_ATTRIB_ARRAY_POINTER) !== offset)
      throw new Error(`Unexpected LitVertex layout at ${loc}`);
  }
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

export async function load() {
  const query = '?lineup&kinds=Well';
  async function bytes(path) {
    const res = await fetch('../../' + path, { cache: 'no-store' });
    if (!res.ok) throw new Error(`Missing ${path}; build with python3 -I tools/web-dev.py --once`);
    return new Uint8Array(await res.arrayBuffer());
  }
  const files = await Promise.all([...assets, ...paintings(query)].map(async path => [path, await bytes(path)]));
  const wasm = await bytes('target/web/native.wasm');
  return { files, query, wasm };
}

// In a second, untimed run substitute just the parts bytes. This lets the real
// Blood post-processing code evaluate the effect on both atlas uploads.
export async function well({ files, query, wasm }, replacement) {
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl2', { alpha: false, stencil: true, antialias: false });
  const debug = gl?.getExtension('WEBGL_debug_renderer_info');
  const renderer = debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL);
  if (!renderer || software.test(renderer)) throw new Error(`Need hardware WebGL2: ${renderer}`);
  const draw = gl.drawElements.bind(gl);
  let mesh, lit, parts;
  const uploads = [];
  gl.drawElements = (mode, count, type, offset) => {
    const run = () => draw(mode, count, type, offset);
    if (mesh) return run();
    const shaders = gl.getAttachedShaders(gl.getParameter(gl.CURRENT_PROGRAM));
    if (!shaders.some(s => gl.getShaderSource(s).includes('surfaceCode'))) return run();
    if (mode !== gl.TRIANGLES || type !== gl.UNSIGNED_INT || offset) throw new Error('Unexpected index layout');
    if (replacement) {
      run();
      mesh = replacement;
    } else mesh = { ...capture(gl, run), count, renderer };
  };

  let exports;
  const controller = new AbortController();
  const mem = memoryAccess(() => exports.memory);
  const platform = createPlatform(canvas, mem);
  const env = { ...platform.env, ...browserBridge(canvas, mem, false, controller.signal) };
  env.rf_target_read_raw = (target, x, y, w, h, p, n) => {
    const ok = platform.env.rf_target_read_raw(target, x, y, w, h, p, n);
    if (!mesh || !ok || parts) return ok;
    if (w !== mesh.width || h !== mesh.height) throw new Error('Unexpected raw target dimensions');
    const data = mem.bytes(p, n);
    if (!lit) {
      lit = data.slice();
    } else {
      if (data.some((v, i) => v !== mesh.reference[i])) throw new Error('Parts differ from WebGL2 reference');
      parts = true;
      if (replacement) data.set(replacement.gpu);
    }
    return ok;
  };
  env.rf_texture_update = (id, x, y, w, h, p, n, mipmaps) => {
    // ModelSheet.file_model uploads base colour + surface before the poses.
    // 2x supersampling, 8 px gutter on each side.
    if (parts && uploads.length < 2 && w === mesh.width / 2 + 16 && h === mesh.height / 2 + 16)
      uploads.push(mem.bytes(p, n).slice());
    return platform.env.rf_texture_update(id, x, y, w, h, p, n, mipmaps);
  };
  exports = (await WebAssembly.instantiate(wasm, { env })).instance.exports;
  try {
    const id = open(exports, files, options(query).argv, 1280, 720, 1, platform);
    exports.roadfolk_close(id);
  } finally { controller.abort(); }
  if (!parts || uploads.length !== 2) throw new Error(`Expected Well colour + surface, got ${uploads.length} atlas uploads`);
  if (replacement && lit.some((v, i) => v !== replacement.lit[i])) throw new Error('Lit image changed between bakes');
  return { ...mesh, uploads, lit };
}
