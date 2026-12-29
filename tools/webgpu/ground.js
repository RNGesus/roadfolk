// Fixed-frame diagnostics on the disposable comparison page only. Keep
// the game's camera, depth test, geometry and material functions. Encode
// the actual fragment intermediates in the normal colour attachment.
export function probeGround(backend, mode) {
  let replaced = false;
  function channels(pos, v2, v3) {
    const coarse = v3 + "(" + pos + " * 0.24, 0.0)";
    const cell = "floor(" + coarse + ")";
    if (mode === "lattice") return "(" + cell + ".xy + " + v2 + "(128.0)) / 255.0, hash(" + cell + ")";
    return "hash(" + cell + "), noise(" + coarse + "), noise(" + v3 + "(" + pos + " * 4.0, 0.0))";
  }
  if (backend === "webgl2") {
    const proto = WebGL2RenderingContext.prototype, source = proto.shaderSource;
    proto.shaderSource = function(shader, code) {
      const match = "c *= 0.88 + 0.16 * noise(vec3(world.xy * 0.24";
      if (code.includes(match)) {
        const output = "gl_FragColor = vec4(" + channels("world.xy", "vec2", "vec3") + ", 1.0); return; ";
        code = code.replace(match, output + match);
        replaced = true;
      }
      return source.call(this, shader, code);
    };
  } else {
    const proto = GPUDevice.prototype, create = proto.createShaderModule;
    proto.createShaderModule = function(desc) {
      if (desc.label === "walk") {
        const output = "return vec4f(" + channels("v.world.xy", "vec2f", "vec3f") + ", 1.0);";
        const code = desc.code.replace("c = ground(v, c);", output);
        replaced = code !== desc.code;
        desc = { ...desc, code };
      }
      return create.call(this, desc);
    };
  }
  return () => {
    if (!replaced) throw Error("Did not find the ground shader");
  };
}
