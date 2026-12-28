// Match the *running* GL shader, not an ideal modulo or a vendor name. On some
// drivers mod(6., uniformSix) is 6 and floor(6. / uniformSix) is 0. That samples
// the clamped right edge, not the next row. Probe the same highp loop at setup.
export function skyCells() {
  const gl = new OffscreenCanvas(24, 1).getContext('webgl2', {antialias: false});
  if (!gl) throw Error('Cannot probe GL sky atlas');
  const program = gl.createProgram();
  function attach(type, source) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, '#version 300 es\n' + source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  try {
    attach(gl.VERTEX_SHADER, `void main() {
      gl_Position = vec4(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1., 0., 1.);
    }`);
    attach(gl.FRAGMENT_SHADER, `precision highp float;
      uniform vec2 AoGrid;
      out vec4 colour;
      void main() {
        for (int i = 0; i < 24; ++i) {
          if (i != int(gl_FragCoord.x)) continue;
          float fi = float(i);
          vec2 cell = vec2(mod(fi, AoGrid.x), floor(fi / AoGrid.x));
          colour = vec4(cell / 255., 0., 1.);
        }
      }`);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
    gl.useProgram(program);
    gl.uniform2f(gl.getUniformLocation(program, 'AoGrid'), 6, 4);
    gl.disable(gl.DITHER);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const bytes = new Uint8Array(24*4);
    gl.readPixels(0, 0, 24, 1, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    return Array.from({length: 24}, (_, i) => {
      const x = bytes[4*i], y = bytes[4*i+1];
      if (bytes[4*i+3] !== 255 || x > 6 || y > 3 || y*6+x !== i) throw Error('Unexpected sky cell ' + i);
      return y*8 + x;
    });
  } finally {
    gl.deleteProgram(program);
    gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
