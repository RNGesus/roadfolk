import assert from "node:assert/strict";

// A WebGL 2 context that draws nothing and gives every pixel it is asked for the same few values.
// `calls` has every command, or what `record` makes of them.
// Use a closed set of operations so misspelled or desktop-only GL calls fail.
export function mockGL(record = calls => call => calls.push(call)) {
  const calls = [];
  const note = record(calls);
  const gl = { calls };
  const enums = `ARRAY_BUFFER ELEMENT_ARRAY_BUFFER DYNAMIC_DRAW STATIC_DRAW STREAM_DRAW
    FLOAT UNSIGNED_BYTE UNSIGNED_INT UNSIGNED_SHORT TRIANGLES TRIANGLE_STRIP LINES LINE_STRIP POINTS
    VENDOR RENDERER VERSION MAX_SAMPLES MAX_TEXTURE_SIZE MAX_FRAGMENT_UNIFORM_VECTORS SAMPLES
    VERTEX_SHADER FRAGMENT_SHADER COMPILE_STATUS LINK_STATUS TEXTURE0 TEXTURE_2D RGBA RGBA8
    TEXTURE_MIN_FILTER TEXTURE_MAG_FILTER TEXTURE_WRAP_S TEXTURE_WRAP_T CLAMP_TO_EDGE REPEAT
    LINEAR NEAREST LINEAR_MIPMAP_LINEAR NEAREST_MIPMAP_NEAREST FRAMEBUFFER FRAMEBUFFER_COMPLETE
    COLOR_ATTACHMENT0 DEPTH_STENCIL_ATTACHMENT RENDERBUFFER DEPTH24_STENCIL8 READ_FRAMEBUFFER
    DRAW_FRAMEBUFFER DITHER SCISSOR_TEST BLEND CULL_FACE DEPTH_TEST ONE ZERO FUNC_ADD
    ONE_MINUS_SRC_COLOR ONE_MINUS_SRC_ALPHA SRC_ALPHA LEQUAL ALWAYS FRONT BACK`;
  enums.split(/\s+/).forEach((name, i) => gl[name] = 100 + i);
  Object.assign(gl, {
    COLOR_BUFFER_BIT: 1, DEPTH_BUFFER_BIT: 2, STENCIL_BUFFER_BIT: 4,
    getParameter: id => new Map([[gl.VENDOR, "vendor"], [gl.RENDERER, "renderer"],
      [gl.VERSION, "WebGL 2"], [gl.MAX_SAMPLES, 4], [gl.SAMPLES, 0],
      [gl.MAX_TEXTURE_SIZE, 8192], [gl.MAX_FRAGMENT_UNIFORM_VECTORS, 1024]]).get(id),
    getExtension: () => null,
    getInternalformatParameter: () => Int32Array.of(4, 2),
    getShaderParameter: () => true,
    getProgramParameter: () => true,
    getUniformLocation: (_, name) => name === "missing" ? null : { name },
    checkFramebufferStatus: () => gl.FRAMEBUFFER_COMPLETE,
    isContextLost: () => false,
    getError: () => 0,
    readPixels(x, y, w, h, format, type, dst) {
      note(["readPixels", x, y, w, h]);
      assert.equal(dst.length, w * h * 4);
      for (let y = 0; y < h; y++) {
        const row = dst.subarray(y * w * 4, (y + 1) * w * 4);
        row.set([y, 2, 3, 42]);
        for (let n = 4; n < row.length; n *= 2) row.copyWithin(n, 0, n);
      }
    },
  });
  const commands = `activeTexture attachShader bindAttribLocation bindBuffer bindFramebuffer
    bindRenderbuffer bindTexture bindVertexArray blendEquation blendFunc blendFuncSeparate
    blitFramebuffer bufferData bufferSubData clear clearColor clearDepth colorMask compileShader
    cullFace depthFunc depthMask disable drawElements enable enableVertexAttribArray finish flush
    framebufferRenderbuffer framebufferTexture2D generateMipmap linkProgram renderbufferStorage
    renderbufferStorageMultisample scissor shaderSource texParameteri texStorage2D texSubImage2D
    uniform1i uniform1fv uniform2fv uniform3fv uniform4fv uniformMatrix4fv useProgram
    vertexAttrib4f vertexAttribPointer viewport`;
  for (const name of commands.split(/\s+/)) {
    gl[name] = (...args) => {
      assert(!args.includes(undefined), name + " received undefined");
      note([name, ...args]);
    };
  }
  for (const type of ["VertexArray", "Buffer", "Program", "Shader", "Framebuffer", "Renderbuffer", "Texture"]) {
    gl["create" + type] = () => ({ type });
    gl["delete" + type] = obj => assert.equal(obj.type, type);
  }
  return gl;
}
