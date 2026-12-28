// WebGPU implementation of the platform calls reached by nativeweb.
// One canvas, one device and one ordered queue for the lifetime of the game.
import { inputQueue } from "../platform.js";
import { commandStream, geometry } from "./commands.js";
import { images } from "./images.js";
import { pictures } from "./pictures.js";
import { programs } from "./programs.js";
import { rendererVersion } from "./version.js";

async function sources() {
  const names = ["materials", "lighting", "map", "passes", "post", "mips", "walk"];
  return Object.fromEntries(await Promise.all(names.map(async name => {
    const response = await fetch(new URL(name + ".wgsl", import.meta.url));
    if (!response.ok) throw Error("Loading " + name + ".wgsl failed: " + response.status);
    return [name, await response.text()];
  })));
}

async function compile(device, source) {
  const modules = {};
  await Promise.all(Object.entries(source).map(async ([name, text]) => {
    if (name === "materials") return;
    const code = name === "lighting" || name === "walk" ? text + "\n" + source.materials : text;
    const module = device.createShaderModule({ label: name, code });
    const errors = (await module.getCompilationInfo()).messages.filter(m => m.type === "error");
    if (errors.length) throw Error(errors.map(m => name + ".wgsl:" + m.lineNum + " " + m.message).join("\n"));
    modules[name] = module;
  }));
  const kernels = ["reduce", "file", "crop", "photograph", "mask", "mip"];
  const pipelines = {};
  await Promise.all(kernels.map(async entryPoint => {
    const module = entryPoint === "mip" ? modules.mips : modules.post;
    pipelines[entryPoint] = await device.createComputePipelineAsync({
      label: entryPoint, layout: "auto", compute: { module, entryPoint },
    });
  }));
  return { modules, pipelines };
}

export async function prepare(canvas, mem, stop) {
  if (!globalThis.navigator?.gpu) throw Error("WebGPU is unavailable. Use a supported browser and secure origin.");
  const [adapter, source] = await Promise.all([navigator.gpu.requestAdapter(), sources()]);
  if (!adapter || adapter.info.isFallbackAdapter) throw Error("WebGPU needs a hardware adapter.");
  const device = await adapter.requestDevice();
  const info = adapter.info;
  let closed = false, context, failure;
  function close() {
    if (closed) return;
    closed = true;
    context?.unconfigure();
    device.destroy();
  }
  function failed(error) {
    if (closed) return;
    failure = error;
    if (context) stop(error);
    close();
  }
  device.lost.then(e => failed(Error("WebGPU device lost. Reload to restart. " + e.message)));
  device.onuncapturederror = e => failed(Error("WebGPU: " + e.error.message));
  try {
    device.pushErrorScope("validation");
    const { modules, pipelines } = await compile(device, source);
    const error = await device.popErrorScope();
    if (error || failure) throw failure ?? Error(error.message);
    const format = navigator.gpu.getPreferredCanvasFormat();
    // Crop and picking results are needed by the next call, never by
    // the current one. Only JS-owned data crosses these promises.
    let pending;
    function defer(promise) {
      if (pending) throw Error("Overlapping WebGPU metadata reads");
      pending = promise;
      promise.catch(failed);
    }
    function takePending() {
      const result = pending;
      pending = null;
      return result;
    }
    const env = drawing(device, format, mem, modules, pipelines, () => context.getCurrentTexture(), defer);
    const input = inputQueue(mem);
    const screen = env.targets.get(0);
    const details = [info.vendor, info.architecture, info.device, info.description, info.isFallbackAdapter];
    function resize(w, h, queue = true) {
      if (w === screen.w && h === screen.h) return;
      if (w < 1 || h < 1 || Math.max(w, h) > device.limits.maxTextureDimension2D)
        throw Error("Canvas exceeds the WebGPU device limits");
      canvas.width = screen.w = w;
      canvas.height = screen.h = h;
      if (queue) input.event(8, 0, w, h);
    }
    const api = {
      ...env.api,
      rf_wgpu_active: () => 1,
      rf_init_window(p, n, w, h) {
        if (failure) throw failure;
        if (context || closed) throw Error("Invalid WebGPU window state");
        resize(w, h, false);
        context = canvas.getContext("webgpu");
        if (!context) throw Error("WebGPU canvas unavailable");
        context.configure({ device, format, alphaMode: "opaque", usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
        canvas.ownerDocument.title = mem.text(p, n);
        return env.api.rf_target_bind(0);
      },
      rf_info_text: (which, p, n) => mem.write(p, n, [info.vendor, info.architecture, "WebGPU"][which] ?? ""),
      rf_is_software: () => 0,
      rf_max_samples: () => 4,
      rf_max_texture_size: () => device.limits.maxTextureDimension2D,
      rf_max_fragment_uniform_vectors: () => device.limits.maxUniformBufferBindingSize / 16,
      rf_width: () => screen.w,
      rf_height: () => screen.h,
      rf_dpi_scale: () => globalThis.devicePixelRatio || 1,
      rf_now_ns: () => BigInt(Math.floor(performance.now() * 1e6)),
      rf_set_vsync() {},
      rf_poll_events: input.poll,
      rf_clipboard_get: () => -1,
      rf_clipboard_set() {},
      rf_check: () => Number(!closed),
      rf_error_kind: () => 2,
      rf_error_text: (p, n) => mem.write(p, n, failure?.message ?? ""),
      rf_close: close,
    };
    return { env: api, device, backend: "webgpu", event: input.event, resize,
      takePending,
      bakeDriver: info.vendor && info.architecture ? details : null,
      version: [rendererVersion, source],
      get error() { return failure?.message; } };
  } catch (error) {
    close();
    throw error;
  }
}

function drawing(device, format, mem, modules, pipelines, currentTexture, defer) {
  const T = GPUTextureUsage;
  const stream = commandStream(device);
  const geo = geometry(device, stream, mem);
  const textures = images(device, stream, mem, pipelines.mip, () => shaders.invalidate());
  const shaders = programs(device, stream, mem, modules, textures);
  const screen = { screen: true, w: 0, h: 0, format, samples: 1 };
  const targets = new Map([[0, screen]]);
  let next = 1, bound = screen, viewport, scissor, draws = 0, triangles = 0;
  function attachment(w, h, samples, format) {
    const object = device.createTexture({ format, sampleCount: samples, size: [w, h], usage: T.RENDER_ATTACHMENT });
    return { object, view: object.createView() };
  }
  function create(w, h, depth, requested, linear) {
    const image = textures.create(w, h, linear, false, true, true);
    const samples = requested >= 4 ? 4 : 1;
    const target = { image, w, h, samples, format: "rgba8unorm" };
    if (samples > 1) target.ms = attachment(w, h, samples, target.format);
    if (depth) target.depth = attachment(w, h, samples, "depth24plus-stencil8");
    targets.set(next, target);
    return next++;
  }
  function bind(id) {
    const target = targets.get(id);
    if (!target) throw Error("Invalid WebGPU target " + id);
    if (bound !== target) stream.end();
    bound = target;
    viewport = [0, 0, target.w, target.h, 0, 1];
    stream.pass?.setViewport(...viewport);
    return 1;
  }
  function destroy(id) {
    const target = targets.get(id);
    if (!target || !id) return;
    if (target === bound) bind(0);
    targets.delete(id);
    textures.remove(target.image.id);
    stream.retire(target.ms?.object);
    stream.retire(target.depth?.object);
  }
  function pass(clearValue, depth) {
    const image = bound.screen ? currentTexture().createView() : bound.image.view;
    const color = { view: bound.ms?.view ?? image, resolveTarget: bound.ms ? image : undefined,
      clearValue, loadOp: clearValue ? "clear" : "load", storeOp: "store" };
    const z = bound.depth && { view: bound.depth.view, depthClearValue: depth,
      depthLoadOp: depth !== undefined ? "clear" : "load", depthStoreOp: "store", stencilReadOnly: true };
    const render = stream.begin({ colorAttachments: [color], depthStencilAttachment: z });
    render.setViewport(...viewport);
    if (scissor) render.setScissorRect(...scissor);
    return render;
  }
  function copy(src, dest, x, y, w, h) {
    stream.end();
    const from = targets.get(src).image, to = targets.get(dest).image;
    if (src !== dest) stream.commands().copyTextureToTexture({ texture: from.object },
      { texture: to.object, origin: [x, y] }, [w ?? from.w, h ?? from.h]);
    return 1;
  }
  function draw(layout, vb, ib, wide, first, n, mode) {
    if (!n) return 1;
    if (mode !== 0) throw Error("Unexpected Roadfolk primitive " + mode);
    const render = stream.pass ?? pass();
    shaders.bind(render, bound, layout);
    render.setVertexBuffer(0, vb.object, vb.offset ?? 0);
    render.setIndexBuffer(ib.object, wide ? "uint32" : "uint16", ib.offset ?? 0);
    render.drawIndexed(n, 1, first);
    draws++;
    triangles += Math.floor(n / 3);
    return 1;
  }
  const api = {
    ...textures.env, ...geo.env, ...shaders.env,
    ...pictures(device, stream, mem, textures, targets, pipelines, defer),
    rf_target_create: create, rf_target_bind: bind, rf_target_destroy: destroy,
    rf_target_texture: id => targets.get(id)?.image?.id ?? 0,
    rf_target_samples: id => targets.get(id)?.samples ?? 0,
    rf_target_resolve: (src, dest, w, h) => copy(src, dest, 0, 0, w, h),
    rf_wgpu_tile: copy,
    rf_set_viewport(x, y, w, h) {
      viewport = [x, bound.screen ? bound.h - y - h : y, w, h, 0, 1];
      stream.pass?.setViewport(...viewport);
    },
    rf_set_scissor(x, y, w, h) {
      scissor = w < 0 ? null : [x, bound.screen ? bound.h - y - h : y, w, h];
      stream.pass?.setScissorRect(...(scissor ?? [0, 0, bound.w, bound.h]));
    },
    rf_clear(r, g, b, a, depth) { pass([r, g, b, a], depth ? 1 : undefined); },
    rf_clear_depth(value) { pass(undefined, value); },
    // These imports remain in the common Wasm for the GL baker. Reaching
    // them on WebGPU would mean a hidden dependency on raw frame bytes.
    rf_target_covers() { throw Error("Unexpected raw WebGPU readback"); },
    rf_target_read_raw() { throw Error("Unexpected raw WebGPU readback"); },
    rf_draw_indexed(v, i, first, n, mode) {
      const vb = geo.vertices.get(v), ib = geo.indices.get(i);
      if (!vb || !ib || first < 0 || first + n > ib.n) throw Error("Invalid mesh range");
      return draw(vb.layout, vb, ib, ib.wide, first, n, mode);
    },
    rf_draw_immediate(layout, stride, p, vn, ip, n, mode) {
      return draw(layout, geo.vStream.put(mem.bytes(p, vn * stride)), geo.iStream.put(mem.bytes(ip, n * 2)), false, 0, n, mode);
    },
    rf_stats_reset() { draws = triangles = 0; },
    rf_stats_draw_calls: () => BigInt(draws), rf_stats_triangles: () => BigInt(triangles),
    rf_swap_buffers() {
      stream.flush();
      return 1;
    },
  };
  return { api, targets };
}
