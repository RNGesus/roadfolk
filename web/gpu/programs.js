// Named pairs of WGSL entry points. Uniform offsets are in f32s, except
// that AoDir is expanded from packed vec3s to WGSL's 16-byte array stride.
const projection = { Projection: 0 };
const lit = { ...projection, Model: 16, Sun: 32, DebugParts: 35, Lamp: 36, SunMatrix: 40,
  AoColumns: 56, AoDir: 440, Hub: 536, Mode: 539, Turn: 540, Day: 544, Condition: 548, Walls: 552 };
const map = { ...projection, Day: 16, Light: 20, Time: 24, Zoom: 25 };
const full = { ...projection, Texel: 16, Dir: 16, Aspect: 16, Tint: 20, Day: 20 };

function program(module, vertex, fragment, length, fields, samplers = [], y) {
  return { module, vertex, fragment, length, fields, samplers, y };
}
const cover = name => program("passes", "cover", name, 24, full, name === "composite" ? ["Texture", "Bloom"] : ["Texture"], 18);
const view = { Projection: 0, Model: 16, Day: 32, Eye: 36, Cut: 39, Sun: 40, Occluded: 43,
  Lamp: 44, Ghost: 48, Condition: 52, Ruin: 56, Aloft: 60, Haze: 61, Horizon: 62, Strength: 63 };
const trail = (name, textures = []) => program("walk", name + "Vertex", name, 64, view, textures);
const definitions = {
  walk: trail("walk", ["Texture", "RuinDepth"]),
  sky: trail("sky"), shade: trail("shade", ["Texture"]), contact: trail("contact"),
  dots: trail("dots", ["Texture"]), ruin: trail("ruin"), prepass: trail("prepass"),
  depth: program("lighting", "depthVertex", "depthColour", 16, projection),
  parts: program("lighting", "parts", "pack", 16, projection),
  paint: program("lighting", "lighting", "paint", 556, lit, ["ShadowMap", "AoMap"]),
  mill: program("lighting", "lighting", "mill", 556, lit, ["ShadowMap", "AoMap", "Paint"]),
  terrain: program("map", "terrainVertex", "terrain", 28, map, [], 26),
  sheets: program("map", "sheetVertex", "sheets", 28, map,
    ["Models", "Surfaces", "Figures", "Font", "Live", "Mills", "Shades"], 26),
  shadow: cover("shadow"), extract: cover("extract"), blur: cover("blur"),
  composite: cover("composite"), plain: cover("plain"),
  // The GL rig draws its sky tiles. WebGPU uses copyTextureToTexture instead.
  tile: cover("plain"),
};

const base = [
  { shaderLocation: 0, offset: 0, format: "float32x3" },
  { shaderLocation: 1, offset: 12, format: "float32x2" },
  { shaderLocation: 2, offset: 20, format: "uint8x4" },
];
const layouts = [
  { arrayStride: 24, attributes: base },
  { arrayStride: 40, attributes: [...base, { shaderLocation: 3, offset: 24, format: "float32x4" }] },
];

function blend(mode) {
  if (!mode) return undefined;
  if (mode === 4) return { color: { srcFactor: "zero", dstFactor: "one-minus-src" },
    alpha: { srcFactor: "zero", dstFactor: "one" } };
  const component = { srcFactor: mode === 2 ? "one" : "src-alpha",
    dstFactor: mode === 3 ? "one" : "one-minus-src-alpha" };
  return { color: component, alpha: component };
}

export function programs(device, stream, mem, modules, images) {
  const shaders = new Map(), locations = new Map(), pipelines = new Map(), formats = new Map();
  const offsets = new Uint32Array(1);
  let current, next = 1, blending = 0, mask = 15, culling = 0, test = false, write = false;
  function format(spec) {
    if (formats.has(spec)) return formats.get(spec);
    const visibility = GPUShaderStage.FRAGMENT;
    const entries = [{ binding: 0, visibility: visibility | GPUShaderStage.VERTEX,
      buffer: { hasDynamicOffset: true, minBindingSize: spec.length * 4 } }];
    for (let i = 0; i < spec.samplers.length; i++) {
      entries.push({ binding: i * 2 + 1, visibility, texture: {} },
        { binding: i * 2 + 2, visibility, sampler: {} });
    }
    const group = device.createBindGroupLayout({ entries });
    const layout = device.createPipelineLayout({ bindGroupLayouts: [group] });
    formats.set(spec, { group, layout });
    return formats.get(spec);
  }
  function pipeline(shader, target, layout) {
    const { spec, name } = shader;
    const depth = !!target.depth;
    const key = [name, layout, target.format, target.samples, depth, target.screen, blending, mask, test, write, culling].join("/");
    let pipe = pipelines.get(key);
    if (!pipe) {
      const module = modules[spec.module];
      pipe = device.createRenderPipeline({
        label: key, layout: shader.format.layout,
        vertex: { module, entryPoint: spec.vertex, buffers: [layouts[layout]] },
        fragment: { module, entryPoint: spec.fragment, targets: [{ format: target.format, writeMask: mask, blend: blend(blending) }] },
        primitive: { frontFace: target.screen ? "ccw" : "cw", cullMode: ["none", "back", "front"][culling] },
        depthStencil: depth ? { format: "depth24plus-stencil8", depthWriteEnabled: write,
          depthCompare: test ? "less-equal" : "always" } : undefined,
        multisample: { count: target.samples },
      });
      pipelines.set(key, pipe);
    }
    return pipe;
  }
  function bindings(shader, buffer) {
    const { groups, samplers, data } = shader;
    // Buffer offsets are dynamic. A repeated material binds no new objects.
    if (shader.buffer !== buffer) {
      groups.clear();
      shader.buffer = buffer;
    }
    let key = "";
    for (const unit of samplers) key += "/" + (images.units[unit]?.id ?? 0);
    let group = groups.get(key);
    if (!group) {
      const entries = [{ binding: 0, resource: { buffer, size: data.byteLength } }];
      for (let i = 0; i < samplers.length; i++) {
        const image = images.units[samplers[i]];
        if (!image) throw Error("Missing texture for " + shader.name + "." + shader.spec.samplers[i]);
        entries.push({ binding: i * 2 + 1, resource: image.view }, { binding: i * 2 + 2, resource: image.sampler });
      }
      group = device.createBindGroup({ layout: shader.format.group, entries });
      if (groups.size >= 256) groups.clear();
      groups.set(key, group);
    }
    return group;
  }
  function bind(pass, target, layout) {
    const { spec, data } = current;
    if (spec.y !== undefined) data[spec.y] = target.screen ? 1 : -1;
    const u = stream.uniforms(data);
    offsets[0] = u.offset;
    pass.setPipeline(pipeline(current, target, layout));
    pass.setBindGroup(0, bindings(current, u.buffer), offsets);
  }
  const env = {
    rf_shader_create(p, n, _fragment, length) {
      const name = mem.text(p, n);
      if (length || !Object.hasOwn(definitions, name)) throw Error("Unknown WebGPU program " + name);
      const spec = definitions[name];
      shaders.set(next, { name, spec, format: format(spec), data: new Float32Array(spec.length),
        samplers: new Uint8Array(spec.samplers.length), locations: new Map(), groups: new Map() });
      return next++;
    },
    rf_shader_destroy(id) {
      const shader = shaders.get(id);
      if (!shader) return;
      if (current === shader) current = null;
      for (const at of shader.locations.values()) locations.delete(at);
      shaders.delete(id);
    },
    rf_shader_use(id) { current = shaders.get(id); },
    rf_uniform_location(id, p, n) {
      const shader = shaders.get(id), name = mem.text(p, n);
      if (!shader) return -1;
      if (shader.locations.has(name)) return shader.locations.get(name);
      const offset = shader.spec.fields[name], sampler = shader.spec.samplers.indexOf(name);
      if (offset === undefined && sampler < 0) return -1;
      locations.set(next, { shader, offset, sampler, name });
      shader.locations.set(name, next);
      return next++;
    },
    rf_uniform_i32(at, value) {
      const u = locations.get(at);
      if (u) u.shader.samplers[u.sampler] = value;
    },
    rf_uniform_floats(at, size, p, n) {
      const u = locations.get(at);
      if (!u) return;
      const data = u.shader.data;
      const src = mem.floats.subarray(p >>> 2, (p >>> 2) + n);
      if (u.name === "AoDir") {
        if (n !== 72 || size !== 3) throw Error("Expected 24 sky directions");
        for (let i = 0; i < 24; i++) data.set(src.subarray(i * 3, i * 3 + 3), u.offset + i * 4);
      } else data.set(src, u.offset);
    },
    rf_set_blend(mode) { blending = mode; },
    rf_set_depth(tests, writes) { test = !!tests; write = !!writes; },
    rf_set_color_mask(r, g, b, a) { mask = r | (g << 1) | (b << 2) | (a << 3); },
    rf_set_cull(mode) { culling = mode; },
  };
  return { env, bind, invalidate() { for (const s of shaders.values()) s.groups.clear(); } };
}
