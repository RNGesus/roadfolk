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

const CONTEXT = 2, SOFTWARE = 3, SHADER = 4, ARGUMENT = 5, GL = 6;
const attributeNames = ["position", "texcoord", "color0", "normal", "extra"];

export function createPlatform(canvas, mem) {
  let gl, info, bound, white = 0, current, depthWrite, scissor, headless;
  let draws = 0, triangles = 0, primitives, vertexRing, indexRing, pendingError;
  let next = 1, errorKind = 0, errorText = "";
  const shaders = new Map(), uniforms = new Map(), textures = new Map();
  const vertices = new Map(), indices = new Map(), targets = new Map();
  const layouts = [], events = [];

  function add(table, value) {
    table.set(next, value);
    return next++;
  }
  function fail(kind, message, result = 0) {
    errorKind = kind;
    errorText = message;
    return result;
  }
  const bad = message => fail(ARGUMENT, message);
  function drain() {
    let first = 0;
    for (let i = 0; i < 16; ++i) {
      const code = gl.getError();
      if (!code) break;
      first ||= code;
    }
    return first;
  }
  // Errors from earlier draws still belong to rf_check.
  function begin() {
    const error = drain();
    pendingError ||= error;
  }
  function ok(operation) {
    const error = drain();
    return error ? fail(GL, operation + " failed with WebGL error 0x" + error.toString(16)) : 1;
  }
  function toggle(cap, on) {
    if (on) gl.enable(cap);
    else gl.disable(cap);
  }
  function init(w, h, samples, allowSoftware, offscreen) {
    if (gl) return bad("a context is already open");
    if (w < 1 || h < 1 || w > 16384 || h > 16384 || samples < 0 || samples > 64)
      return bad("invalid window dimensions or sample count");
    canvas.width = w;
    canvas.height = h;
    headless = offscreen;
    gl = canvas.getContext("webgl2", {
      alpha: false, depth: true, stencil: true, antialias: samples > 1,
    });
    if (!gl) return fail(CONTEXT, "WebGL 2 is unavailable");
    const debug = gl.getExtension("WEBGL_debug_renderer_info");
    const vendor = gl.getParameter(debug?.UNMASKED_VENDOR_WEBGL ?? gl.VENDOR);
    const renderer = gl.getParameter(debug?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
    const software = /llvmpipe|softpipe|swrast|SwiftShader/i.test(renderer);
    if (!allowSoftware && software) {
      gl = null;
      return fail(SOFTWARE, "software renderer refused: " + renderer);
    }
    info = {
      identified: !!(debug && vendor && renderer),
      text: [vendor, renderer, gl.getParameter(gl.VERSION)],
      software: Number(software),
      samples: gl.getParameter(gl.MAX_SAMPLES),
      texture: gl.getParameter(gl.MAX_TEXTURE_SIZE),
      uniforms: gl.getParameter(gl.MAX_FRAGMENT_UNIFORM_VECTORS),
    };
    next = 1;
    pendingError = current = draws = triangles = 0;
    scissor = depthWrite = false;
    primitives = [gl.TRIANGLES, gl.TRIANGLE_STRIP, gl.LINES, gl.LINE_STRIP, gl.POINTS];
    for (const cap of [gl.DITHER, gl.DEPTH_TEST, gl.CULL_FACE, gl.BLEND, gl.SCISSOR_TEST]) gl.disable(cap);
    gl.colorMask(true, true, true, true);
    gl.depthMask(false);
    gl.depthFunc(gl.LEQUAL);
    gl.vertexAttrib4f(2, 255, 255, 255, 255);
    gl.vertexAttrib4f(3, 0, 0, 0, 0);
    gl.vertexAttrib4f(4, 0, 0, 0, 0);
    const base = [[0, 3, 0, 0], [1, 2, 0, 12]];
    const color = [2, 4, 1, 20];
    layout(24, [...base, color]);
    layout(40, [...base, color, [3, 4, 0, 24]]);
    layout(36, [...base, [2, 4, 0, 20]]);
    vertexRing = ring(gl.ARRAY_BUFFER, 4 << 20);
    indexRing = ring(gl.ELEMENT_ARRAY_BUFFER, 1 << 20);
    white = texture(1, 1, Uint8Array.of(255, 255, 255, 255), 0, false, true);
    // Headless SCREEN needs its own persistent RGBA framebuffer, including alpha.
    const screen = offscreen ? makeTarget(w, h, true, 1, true) :
      { w, h, draw: null, sample: null, samples: gl.getParameter(gl.SAMPLES) || 1 };
    if (screen) targets.set(0, screen);
    if (!screen || !white || !env.rf_check()) {
      close();
      return 0;
    }
    return bind(0);
  }
  function close() {
    if (!gl) return;
    gl.bindVertexArray(null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.useProgram(null);
    for (const t of targets.values()) freeTarget(t);
    for (const t of textures.values()) gl.deleteTexture(t.object);
    for (const v of vertices.values()) {
      gl.deleteVertexArray(v.vao);
      gl.deleteBuffer(v.object);
    }
    for (const i of indices.values()) gl.deleteBuffer(i.object);
    for (const s of shaders.values()) gl.deleteProgram(s.program);
    for (const l of layouts) gl.deleteVertexArray(l.vao);
    gl.deleteBuffer(vertexRing.object);
    gl.deleteBuffer(indexRing.object);
    for (const table of [shaders, uniforms, vertices, indices, textures, targets]) table.clear();
    layouts.length = events.length = 0;
    gl = bound = info = null;
    white = draws = triangles = 0;
  }
  function resize(w, h, queue = true) {
    const screen = targets.get(0);
    if (!screen || headless || (screen.w === w && screen.h === h)) return;
    canvas.width = screen.w = w;
    canvas.height = screen.h = h;
    if (bound === screen) gl.viewport(0, 0, w, h);
    if (queue) event(8, 0, w, h);
  }
  function event(kind, code = 0, x = 0, y = 0) {
    events.push([kind, code, x, y]);
  }
  function poll(p, cap) {
    const view = mem.view;
    const batch = events.splice(0, cap);
    p >>>= 0;
    for (const [kind, code, x, y] of batch) {
      view.setUint32(p, kind, true);
      view.setUint32(p + 4, code, true);
      view.setFloat32(p + 8, x, true);
      view.setFloat32(p + 12, y, true);
      p += 16;
    }
    return BigInt(batch.length);
  }

  function compile(kind, source) {
    const shader = gl.createShader(kind);
    if (!shader) return fail(GL, "cannot allocate shader");
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader;
    const log = gl.getShaderInfoLog(shader);
    gl.deleteShader(shader);
    return fail(SHADER, (kind === gl.VERTEX_SHADER ? "vertex shader: " : "fragment shader: ") + log);
  }
  function shaderCreate(vp, vn, fp, fn) {
    if (!gl) return bad("no context");
    const v = compile(gl.VERTEX_SHADER, mem.text(vp, vn));
    if (!v) return 0;
    const f = compile(gl.FRAGMENT_SHADER, mem.text(fp, fn));
    const program = f && gl.createProgram();
    if (program) {
      gl.attachShader(program, v);
      gl.attachShader(program, f);
      attributeNames.forEach((name, i) => gl.bindAttribLocation(program, i, name));
      gl.linkProgram(program);
    }
    gl.deleteShader(v);
    if (!f) return 0;
    gl.deleteShader(f);
    if (!program) return fail(GL, "cannot allocate program");
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const log = gl.getProgramInfoLog(program);
      gl.deleteProgram(program);
      return fail(SHADER, "link: " + log);
    }
    return add(shaders, { program, locations: new Map() });
  }
  function use(id) {
    current = shaders.has(id) ? id : 0;
    gl?.useProgram(shaders.get(id)?.program ?? null);
  }
  function location(id, p, n) {
    const shader = shaders.get(id);
    if (!shader || n >= 256) return -1;
    const name = mem.text(p, n);
    if (!shader.locations.has(name)) {
      const u = gl.getUniformLocation(shader.program, name);
      shader.locations.set(name, u == null ? -1 : add(uniforms, u));
    }
    return shader.locations.get(name);
  }
  function uniformFloats(at, size, p, n) {
    const u = uniforms.get(at);
    n -= n % size;
    if (u == null || !n) return;
    const start = p >>> 2;
    const data = mem.floats;
    switch (size) {
      case 1: gl.uniform1fv(u, data, start, n); break;
      case 2: gl.uniform2fv(u, data, start, n); break;
      case 3: gl.uniform3fv(u, data, start, n); break;
      case 4: gl.uniform4fv(u, data, start, n); break;
      case 16: gl.uniformMatrix4fv(u, false, data, start, n); break;
    }
  }

  function vaoFor(attrs) {
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    for (const [loc] of attrs) gl.enableVertexAttribArray(loc);
    gl.bindVertexArray(null);
    return vao;
  }
  function layout(stride, attrs) {
    return layouts.push({ stride, attrs, vao: vaoFor(attrs) }) - 1;
  }
  function customLayout(stride, p, n) {
    // WebGL limits vertexAttribPointer stride to 255 bytes.
    if (!gl || layouts.length >= 32 || n < 1 || n > 8 || stride < 1 || stride > 255)
      return fail(ARGUMENT, "invalid vertex layout count or WebGL stride", -1);
    const attrs = [], view = mem.view;
    p >>>= 0;
    for (let i = 0; i < n; ++i, p += 16) {
      const loc = view.getUint32(p, true), size = view.getUint32(p + 4, true);
      const format = view.getUint32(p + 8, true), offset = view.getUint32(p + 12, true);
      if (loc >= 16 || size < 1 || size > 4 || format > 2 || (!format && offset % 4) ||
          offset + size * (format ? 1 : 4) > stride)
        return fail(ARGUMENT, "vertex attribute does not fit its layout", -1);
      attrs.push([loc, size, format, offset]);
    }
    return layout(stride, attrs);
  }
  function point(l, base) {
    for (const [loc, size, format, offset] of l.attrs) {
      gl.vertexAttribPointer(loc, size, format ? gl.UNSIGNED_BYTE : gl.FLOAT,
        format === 2, l.stride, base + offset);
    }
  }
  function buffer(kind, data, dynamic) {
    const object = gl.createBuffer();
    const usage = dynamic ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW;
    gl.bindBuffer(kind, object);
    gl.bufferData(kind, data, usage);
    return { object, usage, bytes: data.length };
  }
  function createVertices(id, stride, p, n, dynamic) {
    const l = layouts[id];
    if (!l) return bad("unknown vertex layout");
    begin();
    const b = buffer(gl.ARRAY_BUFFER, mem.bytes(p, n * stride), dynamic);
    b.vao = vaoFor(l.attrs);
    gl.bindVertexArray(b.vao);
    point(l, 0);
    gl.bindVertexArray(null);
    if (ok("vertex buffer")) return add(vertices, b);
    gl.deleteVertexArray(b.vao);
    gl.deleteBuffer(b.object);
    return 0;
  }
  function updateVertices(id, stride, first, p, n) {
    const b = vertices.get(id);
    const offset = Number(first) * stride, size = n * stride;
    if (!b || offset < 0 || (offset && offset + size > b.bytes)) return bad("invalid vertex update");
    const data = mem.bytes(p, size);
    gl.bindBuffer(gl.ARRAY_BUFFER, b.object);
    if (!offset && size >= b.bytes) {
      begin();
      gl.bufferData(gl.ARRAY_BUFFER, data, b.usage);
      if (!ok("vertex update")) return 0;
      b.bytes = size;
    } else if (size) gl.bufferSubData(gl.ARRAY_BUFFER, offset, data);
    return 1;
  }
  function createIndices(p, n, wide, dynamic) {
    if (!gl) return bad("no context");
    begin();
    const b = buffer(gl.ELEMENT_ARRAY_BUFFER, mem.bytes(p, n * (wide ? 4 : 2)), dynamic);
    if (ok("index buffer")) return add(indices, { ...b, n, wide });
    gl.deleteBuffer(b.object);
    return 0;
  }
  function updateIndices(id, p, n, wide) {
    const b = indices.get(id);
    if (!b || b.wide !== wide) return bad("invalid index buffer or index width");
    begin();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b.object);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mem.bytes(p, n * (wide ? 4 : 2)), b.usage);
    if (!ok("index update")) return 0;
    b.n = n;
    return 1;
  }
  function ring(kind, size) {
    return { kind, size, object: gl.createBuffer(), at: size };
  }
  function upload(r, p, bytes) {
    gl.bindBuffer(r.kind, r.object);
    let at = Math.ceil(r.at / 4) * 4;
    if (at + bytes > r.size) {
      while (r.size < bytes) r.size *= 2;
      gl.bufferData(r.kind, r.size, gl.STREAM_DRAW);
      at = 0;
    }
    gl.bufferSubData(r.kind, at, mem.bytes(p, bytes));
    r.at = at + bytes;
    return at;
  }
  function draw(mode, n, type, offset) {
    gl.drawElements(primitives[mode], n, type, offset);
    gl.bindVertexArray(null);
    draws++;
    if (mode === 0) triangles += Math.floor(n / 3);
    if (mode === 1) triangles += Math.max(n - 2, 0);
    return 1;
  }
  function indexed(v, i, first, n, mode) {
    const vb = vertices.get(v), ib = indices.get(i);
    if (!vb || !ib || mode < 0 || mode > 4) return bad("invalid draw state");
    if (!current) return bad("no shader is in use");
    if (first < 0 || n < 0 || first + n > ib.n) return bad("index range exceeds buffer");
    if (!n) return 1;
    gl.bindVertexArray(vb.vao);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib.object);
    return draw(mode, n, ib.wide ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT, first * (ib.wide ? 4 : 2));
  }
  function immediate(id, stride, vp, vn, ip, n, mode) {
    const l = layouts[id];
    if (!l || mode < 0 || mode > 4) return bad("invalid immediate draw state");
    if (!current) return bad("no shader is in use");
    if (!vn || !n) return 1;
    gl.bindVertexArray(l.vao);
    const base = upload(vertexRing, vp, vn * stride);
    const offset = upload(indexRing, ip, n * 2);
    point(l, base);
    return draw(mode, n, gl.UNSIGNED_SHORT, offset);
  }

  // Unit 8 is reserved for uploads. Units 0..7 always retain the game's bindings.
  function uploadTo(object) {
    gl.activeTexture(gl.TEXTURE0 + 8);
    gl.bindTexture(gl.TEXTURE_2D, object);
  }
  function texture(w, h, data, filter, mipmaps, clamp) {
    const object = gl.createTexture();
    if (!object) return fail(GL, "cannot allocate texture");
    uploadTo(object);
    const kind = gl.TEXTURE_2D;
    const levels = mipmaps ? 1 + Math.floor(Math.log2(Math.max(w, h))) : 1;
    gl.texStorage2D(kind, levels, gl.RGBA8, w, h);
    if (data) gl.texSubImage2D(kind, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, data);
    const min = filter ? (mipmaps ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR) :
      (mipmaps ? gl.NEAREST_MIPMAP_NEAREST : gl.NEAREST);
    gl.texParameteri(kind, gl.TEXTURE_MIN_FILTER, min);
    gl.texParameteri(kind, gl.TEXTURE_MAG_FILTER, filter === 1 ? gl.LINEAR : gl.NEAREST);
    gl.texParameteri(kind, gl.TEXTURE_WRAP_S, clamp ? gl.CLAMP_TO_EDGE : gl.REPEAT);
    gl.texParameteri(kind, gl.TEXTURE_WRAP_T, clamp ? gl.CLAMP_TO_EDGE : gl.REPEAT);
    if (mipmaps) gl.generateMipmap(kind);
    return add(textures, { object, w, h });
  }
  function deleteTexture(id) {
    const t = textures.get(id);
    if (!t || id === white) return;
    gl.deleteTexture(t.object);
    textures.delete(id);
  }
  function validSize(w, h) {
    return gl && w > 0 && h > 0 && w <= info.texture && h <= info.texture;
  }
  function createTexture(w, h, p, n, filter, mipmaps, clamp) {
    if (!validSize(w, h) || n !== w * h * 4) return bad("invalid RGBA8 texture dimensions or data");
    begin();
    const id = texture(w, h, mem.bytes(p, n), filter, mipmaps, clamp);
    if (ok("texture")) return id;
    deleteTexture(id);
    return 0;
  }
  function updateTexture(id, x, y, w, h, p, n, mipmaps) {
    const t = textures.get(id);
    if (!t || w < 0 || h < 0 || n !== w * h * 4)
      return bad("invalid texture update");
    if (!n) return 1;
    if (x < 0 || y < 0 || x + w > t.w || y + h > t.h)
      return fail(GL, "texture update outside texture bounds");
    begin();
    uploadTo(t.object);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, mem.bytes(p, n));
    if (mipmaps) gl.generateMipmap(gl.TEXTURE_2D);
    return ok("texture update");
  }

  function freeTarget(t) {
    if (t.draw) gl.deleteFramebuffer(t.draw);
    if (t.sample !== t.draw) gl.deleteFramebuffer(t.sample);
    if (t.color) gl.deleteRenderbuffer(t.color);
    if (t.depth) gl.deleteRenderbuffer(t.depth);
    deleteTexture(t.texture);
  }
  function makeTarget(w, h, depth, requested, linear) {
    let samples = 1;
    if (requested > 1) {
      // Only request counts supported by both attachments.
      const supported = format => gl.getInternalformatParameter(gl.RENDERBUFFER, format, gl.SAMPLES);
      const depthCounts = depth && supported(gl.DEPTH24_STENCIL8);
      for (const n of supported(gl.RGBA8)) {
        if (n <= requested && n > samples && (!depth || depthCounts.includes(n))) samples = n;
      }
    }
    function attach(format, attachment) {
      const rb = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, rb);
      if (samples > 1) gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, w, h);
      else gl.renderbufferStorage(gl.RENDERBUFFER, format, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, attachment, gl.RENDERBUFFER, rb);
      return rb;
    }
    begin();
    const id = texture(w, h, null, linear ? 1 : 0, false, true);
    if (!id) return null;
    const sample = gl.createFramebuffer();
    const t = { w, h, samples, texture: id, sample, draw: sample };
    gl.bindFramebuffer(gl.FRAMEBUFFER, sample);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, textures.get(id).object, 0);
    const complete = () => gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    const ready = complete();
    if (samples > 1) {
      t.draw = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.draw);
      t.color = attach(gl.RGBA8, gl.COLOR_ATTACHMENT0);
    }
    if (depth) t.depth = attach(gl.DEPTH24_STENCIL8, gl.DEPTH_STENCIL_ATTACHMENT);
    const valid = ready && complete();
    if (ok("render target") && valid) return t;
    if (!valid) fail(GL, "incomplete render target");
    freeTarget(t);
    return null;
  }
  function restore() {
    gl.bindFramebuffer(gl.FRAMEBUFFER, bound.draw);
  }
  function createTarget(w, h, depth, samples, linear) {
    if (!validSize(w, h) || samples < 0 || samples > 64) return bad("invalid render target");
    const t = makeTarget(w, h, depth, samples, linear);
    restore();
    return t ? add(targets, t) : 0;
  }
  function bind(id) {
    const t = targets.get(id);
    if (!t) return bad("unknown render target");
    bound = t;
    restore();
    gl.viewport(0, 0, t.w, t.h);
    return 1;
  }
  function blit(from, to, w, h) {
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, from);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, to);
    gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
  }
  // Resolve the whole framebuffer even for a subrectangle read. The scissor
  // clips blits, so temporarily lift it without changing its rectangle.
  function resolveColor(a, b, w, h) {
    if (scissor) gl.disable(gl.SCISSOR_TEST);
    if (a.draw !== a.sample) blit(a.draw, a.sample, a.w, a.h);
    if (a !== b) blit(a.sample, b.sample, w, h);
    if (scissor) gl.enable(gl.SCISSOR_TEST);
  }
  function resolve(from, to, w, h) {
    const a = targets.get(from), b = targets.get(to);
    if (!a || !b || w < 0 || h < 0 || w > a.w || w > b.w || h > a.h || h > b.h)
      return bad("invalid resolve bounds or target");
    begin();
    resolveColor(a, b, w, h);
    restore();
    return ok("resolve");
  }
  function covers(id, x, y, w, h) {
    const t = targets.get(id);
    if (!t) return bad("unknown render target");
    return x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= t.w && y + h <= t.h
      ? 1 : bad("read outside render target");
  }
  function read(t, x, y, w, h, data) {
    begin();
    if (t.draw !== t.sample) resolveColor(t, t, t.w, t.h);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, t.sample);
    gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, data);
    restore();
    return ok("read pixels");
  }
  function raw(id, x, y, w, h, p, n) {
    if (!covers(id, x, y, w, h)) return 0;
    if (n !== w * h * 4) return bad("invalid raw readback length");
    return read(targets.get(id), x, y, w, h, mem.bytes(p, n));
  }
  function screenshot(p, n) {
    if (!bound || n !== bound.w * bound.h * 4) return bad("invalid screenshot length");
    const data = mem.bytes(p, n);
    if (!read(bound, 0, 0, bound.w, bound.h, data)) return 0;
    const row = bound.w * 4, scratch = new Uint8Array(row);
    for (let i = 0, j = n - row; i < j; i += row, j -= row) {
      scratch.set(data.subarray(i, i + row));
      data.copyWithin(i, j, j + row);
      data.set(scratch, j);
    }
    for (let i = 3; i < n; i += 4) data[i] = 255;
    return 1;
  }
  function clear(mask) {
    const lift = (mask & gl.DEPTH_BUFFER_BIT) && !depthWrite;
    if (lift) gl.depthMask(true);
    gl.clear(mask);
    if (lift) gl.depthMask(false);
  }

  const env = {
    rf_error_kind: () => errorKind,
    rf_error_text: (p, n) => mem.write(p, n, errorText),
    rf_check() {
      if (!gl) return bad("no context");
      const error = drain();
      const first = pendingError || error;
      pendingError = 0;
      return first ? fail(GL, "WebGL error 0x" + first.toString(16)) : 1;
    },
    rf_init_headless: (w, h, allow) => init(w, h, 1, allow, true),
    rf_init_window(p, n, w, h, samples, allow) {
      if (!init(w, h, samples, allow, false)) return 0;
      if (canvas.ownerDocument) canvas.ownerDocument.title = mem.text(p, n);
      return 1;
    },
    rf_close: close,
    rf_info_text: (which, p, n) => mem.write(p, n, info?.text[which] ?? ""),
    rf_is_software: () => info?.software ?? 0,
    rf_max_samples: () => info?.samples ?? 0,
    rf_max_texture_size: () => info?.texture ?? 0,
    rf_max_fragment_uniform_vectors: () => info?.uniforms ?? 0,
    rf_width: () => targets.get(0)?.w ?? 0,
    rf_height: () => targets.get(0)?.h ?? 0,
    rf_dpi_scale: () => !gl ? 0 : headless ? 1 : globalThis.devicePixelRatio || 1,
    rf_now_ns: () => BigInt(Math.floor(performance.now() * 1e6)),
    rf_swap_buffers() {
      if (!gl || gl.isContextLost()) return fail(CONTEXT, "no active WebGL context");
      gl.flush();
      return 1;
    },
    rf_set_vsync(_on) { /* requestAnimationFrame owns presentation timing. */ },
    rf_finish() { gl?.finish(); },
    rf_poll_events: poll,
    // bridge.js copies and pastes. A page can't read the clipboard while a frame waits for it.
    rf_clipboard_set(_text, _len) {},
    rf_clipboard_get: (_out, _cap) => -1,

    rf_shader_create: shaderCreate,
    rf_shader_use: use,
    rf_shader_destroy(id) {
      const shader = shaders.get(id);
      if (!shader) return;
      if (current === id) use(0);
      for (const u of shader.locations.values()) uniforms.delete(u);
      gl.deleteProgram(shader.program);
      shaders.delete(id);
    },
    rf_uniform_location: location,
    rf_uniform_i32(at, value) {
      if (uniforms.has(at)) gl.uniform1i(uniforms.get(at), value);
    },
    rf_uniform_floats: uniformFloats,
    rf_layout_create: customLayout,
    rf_layout_stride: id => layouts[id]?.stride ?? 0,
    rf_vertices_create: createVertices,
    rf_vertices_update: updateVertices,
    rf_vertices_destroy(id) {
      const v = vertices.get(id);
      if (!v) return;
      gl.deleteVertexArray(v.vao);
      gl.deleteBuffer(v.object);
      vertices.delete(id);
    },
    rf_indices_create: createIndices,
    rf_indices_update: updateIndices,
    rf_indices_destroy(id) {
      const i = indices.get(id);
      if (!i) return;
      gl.deleteBuffer(i.object);
      indices.delete(id);
    },
    rf_draw_indexed: indexed,
    rf_draw_immediate: immediate,

    rf_texture_create: createTexture,
    rf_texture_update: updateTexture,
    rf_texture_bind(unit, id) {
      if (!gl || unit < 0 || unit >= 8) return;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, textures.get(id)?.object ?? null);
    },
    rf_texture_destroy: deleteTexture,
    rf_texture_white: () => white,
    rf_target_create: createTarget,
    rf_target_texture: id => id ? targets.get(id)?.texture ?? 0 : 0,
    rf_target_samples: id => targets.get(id)?.samples ?? 0,
    rf_target_bind: bind,
    rf_target_destroy(id) {
      const t = targets.get(id);
      if (!id || !t) return;
      if (bound === t) bind(0);
      freeTarget(t);
      targets.delete(id);
    },
    rf_target_resolve: resolve,
    rf_set_viewport(x, y, w, h) { gl?.viewport(x, y, w, h); },
    rf_set_scissor(x, y, w, h) {
      if (!gl) return;
      scissor = w >= 0;
      toggle(gl.SCISSOR_TEST, scissor);
      if (scissor) gl.scissor(x, y, w, h);
    },
    rf_clear(r, g, b, a, depth) {
      if (!gl) return;
      gl.clearColor(r, g, b, a);
      clear(gl.COLOR_BUFFER_BIT | (depth ? gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT : 0));
    },
    rf_clear_depth(value) {
      if (!gl) return;
      gl.clearDepth(value);
      clear(gl.DEPTH_BUFFER_BIT);
      gl.clearDepth(1);
    },
    rf_bound_width: () => bound?.w ?? 0,
    rf_bound_height: () => bound?.h ?? 0,
    rf_read_pixels: screenshot,
    rf_target_covers: covers,
    rf_target_read_raw: raw,

    rf_set_blend(mode) {
      if (!gl) return;
      toggle(gl.BLEND, mode);
      if (!mode) return;
      gl.blendEquation(gl.FUNC_ADD);
      if (mode === 4) gl.blendFuncSeparate(gl.ZERO, gl.ONE_MINUS_SRC_COLOR, gl.ZERO, gl.ONE);
      else gl.blendFunc(mode === 2 ? gl.ONE : gl.SRC_ALPHA, mode === 3 ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA);
    },
    rf_set_depth(test, write) {
      if (!gl) return;
      toggle(gl.DEPTH_TEST, test || write);
      gl.depthFunc(test ? gl.LEQUAL : gl.ALWAYS);
      depthWrite = !!write;
      gl.depthMask(depthWrite);
    },
    rf_set_color_mask(r, g, b, a) { gl?.colorMask(!!r, !!g, !!b, !!a); },
    rf_set_cull(mode) {
      if (!gl) return;
      toggle(gl.CULL_FACE, mode);
      if (mode) gl.cullFace(mode === 1 ? gl.BACK : gl.FRONT);
    },
    rf_stats_reset() { draws = triangles = 0; },
    rf_stats_draw_calls: () => BigInt(draws),
    rf_stats_triangles: () => BigInt(triangles),
  };
  return { env, event, resize, get error() { return errorText; },
    get bakeDriver() { return info?.identified ? info : null; },
  };
}
