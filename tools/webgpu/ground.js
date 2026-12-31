// Fixed-frame diagnostics on the disposable comparison page only. Keep
// the game's camera, depth test, geometry and material functions. Encode
// the actual fragment intermediates in the normal colour attachment.
export function probeGround(mode) {
  let replaced = false;
  const coarse = "vec3f(v.world.xy * 0.24, 0.0)";
  const cell = "floor(" + coarse + ")";
  const channels = mode === "lattice" ? "(" + cell + ".xy + vec2f(128.0)) / 255.0, hash(" + cell + ")"
    : "hash(" + cell + "), noise(" + coarse + "), noise(vec3f(v.world.xy * 4.0, 0.0))";
  const proto = GPUDevice.prototype, create = proto.createShaderModule;
  proto.createShaderModule = function(desc) {
    if (desc.label === "walk") {
      const output = "return vec4f(" + channels + ", 1.0);";
      const code = desc.code.replace("c = ground(v, c);", output);
      replaced = code !== desc.code;
      desc = { ...desc, code };
    }
    return create.call(this, desc);
  };
  return () => {
    if (!replaced) throw Error("Did not find the ground shader");
  };
}
