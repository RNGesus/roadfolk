import { createPlatform } from "./rf_webgl2.js";
import { memoryAccess } from "./platform.js";
import { browserBridge } from "./bridge.js";
import { listen } from "./input.js";
import { bakeCache } from "./bakes.js";

const encoder = new TextEncoder();
// Source pages under /web/ share the checkout's assets and the packaged module.
// A published page keeps both resources beside the browser host.
const source = new URL(".", import.meta.url).pathname === "/web/";
export const assetRoot = new URL(source ? "../" : "./", import.meta.url);
const wasmURL = new URL(source ? "../target/web/native.wasm" : "./native.wasm", import.meta.url);
const TUNE = "assets/tune.txt";
const TUNE_PACE = 500; // Milliseconds between two looks at it.
export const assets = ["assets/walk-settlers.png", "assets/walk-animals.png", "assets/wares.png", TUNE];

// Which painting in assets/buildings/sprites/illustrated/ a building has, by its name for ?kinds.
// test_abi.mjs holds this against pkg/assets/sprites.blood.
export const painted = new Map([
  ...(`armory bakery brewery coal_mine donkey_breeder farm fisher forester gold_mine granite_mine
    iron_mine iron_smelter mill mint quarry sawmill storehouse well woodcutter`)
    .split(/\s+/).map(file => [file.replaceAll("_", ""), file]),
  ["headquarters", "castle"], ["toolmaker", "metalworks"], ["worksoffice", "storehouse"],
  ["wildsoybeangatherer", "forester"], ["soybeanfarm", "farm"], ["tofupress", "brewery"],
]);
const NATURE = ["oak", "pine", "stones", "wheat"];

// The paintings that ?lineup puts beside its models, as asset names. No other page needs any.
export function paintings(search) {
  const params = new URLSearchParams(search);
  if (!params.has("lineup") || params.has("walk-lineup") || params.has("animals")) return [];
  let files = NATURE;
  if (!params.has("nature")) {
    // Like the game, which drops a list with a name in it that it doesn't know.
    const kinds = params.getAll("kinds").map(list => list.split(",").map(name => name.trim().toLowerCase()))
      .filter(list => list.every(name => painted.has(name) || name === "digsite" || name === "restoreruin" || name === "harbour")).flat();
    // The restoration tool and the Harbour stand-in have no paintings.
    // The mill turns, so it is only shown when asked for.
    const shown = kinds.length ? kinds : [...painted.keys()].filter(name => name !== "mill");
    files = new Set(shown.filter(name => painted.has(name)).map(name => painted.get(name)));
  }
  return [...files].map(file => "assets/buildings/sprites/illustrated/" + file + ".png");
}

export function options(search) {
  const params = new URLSearchParams(search);
  const variant = params.get("variant") ?? "native";
  if (variant !== "native") throw new Error("Unknown Roadfolk variant " + variant);
  const backend = params.get("backend") ?? "auto";
  if (!["webgl2", "webgpu", "auto"].includes(backend)) throw new Error("Unknown renderer " + backend);
  const argv = [];
  for (const [k, v] of params) {
    if (k === "variant" || k === "agent" || k === "backend") continue;
    if (k.includes("\0") || v.includes("\0")) throw new Error("NUL in game argument");
    if (k === "walk" && (v === "0" || v === "false")) continue;
    argv.push("--" + k);
    // The page fetches the one tuning file there is, whatever the value.
    if (k === "tune") continue;
    if (v && !(k === "walk" && (v === "1" || v === "true"))) argv.push(v);
  }
  return { variant, backend, agent: params.has("agent"), tune: params.has("tune"), argv: encoder.encode(argv.join("\0")) };
}

// Only the explicit platform and page implementations are linkable. In particular,
// --allow-undefined must never silently link libc, WASI or a new native dependency.
export function validateImports(module, env) {
  const imports = WebAssembly.Module.imports(module);
  const invalid = imports.filter(i => i.module !== "env" || i.kind !== "function" ||
    !i.name.startsWith("rf_") || !Object.hasOwn(env, i.name) || typeof env[i.name] !== "function");
  if (invalid.length) throw new Error("Unsupported Blood Wasm imports: " +
    invalid.map(i => i.module + "." + i.name + " (" + i.kind + ")").join(", "));
  return imports;
}

export function trapRecord(e, offset = e.__blood_last_trap_ptr()) {
  const p = offset >>> 0;
  const view = new DataView(e.memory.buffer, p, 16);
  const kind = view.getUint32(0, true), expr = view.getUint32(4, true);
  const ptr = view.getUint32(8, true), len = view.getUint32(12, true);
  const fn = len && ptr + len <= e.memory.buffer.byteLength
    ? new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len)) : "#" + ptr;
  return { kind, expr, fn };
}

// @export slices are borrowed only for this call. Reacquire memory after every
// allocation, including when a second slice grows the heap.
function withBytes(e, data, use) {
  if (!data.length) return use(0, 0);
  const p = e.blood_alloc(data.length, 16) >>> 0;
  if (!p) throw new Error("Blood could not allocate " + data.length + " bytes");
  new Uint8Array(e.memory.buffer, p, data.length).set(data);
  // A thrown trap discards the entire instance. Never re-enter it to free scratch.
  const result = use(p, data.length);
  e.blood_free(p, data.length);
  return result;
}

// Copies one file into the game, before it opens or while it runs. False if it wants none by that name.
function send(e, id, name, data) {
  return withBytes(e, encoder.encode(name), (np, nn) =>
    withBytes(e, data, (p, n) => e.roadfolk_asset(id, np, nn, p, n))) !== 0;
}

// Reads a file again and again until the signal aborts, and hands on every version unlike the last.
// While the server is gone or the file is empty the last one stays.
async function watch(read, last, changed, signal, pace = TUNE_PACE) {
  while (!signal.aborted) {
    let data;
    try { data = await read(); } catch { /* No server for now. */ }
    if (signal.aborted) return;
    if (data?.length && (data.length !== last.length || data.some((v, i) => v !== last[i]))) {
      last = data;
      changed(data);
    }
    await new Promise(resolve => {
      const timer = setTimeout(done, pace);
      function done() {
        clearTimeout(timer);
        signal.removeEventListener("abort", done);
        resolve();
      }
      signal.addEventListener("abort", done);
    });
  }
}

export function open(e, files, argv, width, height, dpi, platform) {
  const arities = {
    blood_alloc: 2, blood_free: 2, __blood_last_trap_ptr: 0,
    roadfolk_create: 0, roadfolk_asset: 5, roadfolk_open: 6, roadfolk_frame: 2, roadfolk_close: 1,
  };
  for (const [name, arity] of Object.entries(arities)) {
    if (typeof e[name] !== "function") throw new Error("Missing Wasm export " + name);
    if (e[name].length !== arity) throw new Error(name + " must take " + arity + " Wasm arguments");
  }
  if (!(e.memory instanceof WebAssembly.Memory)) throw new Error("Missing Wasm memory export");
  e.__wasm_call_ctors?.();
  const id = e.roadfolk_create();
  if (typeof id !== "bigint" || !id) throw new Error("roadfolk_create failed to return a u64 handle");
  for (const [name, data] of files) {
    if (!send(e, id, name, data)) {
      e.roadfolk_close(id);
      throw new Error("Blood rejected " + name);
    }
  }
  if (!withBytes(e, argv, (p, n) => e.roadfolk_open(id, width, height, dpi, p, n))) {
    e.roadfolk_close(id);
    throw new Error(platform.error || "roadfolk_open failed");
  }
  return id;
}

async function fetchBytes(path, options) {
  const response = await fetch(path, options);
  if (!response.ok) throw new Error(path + " returned HTTP " + response.status);
  return new Uint8Array(await response.arrayBuffer());
}

// A strict request never acquires a GL context, including on failure. In
// auto mode only, a failed capability check can select GL before any canvas
// has been claimed. Device loss needs a fresh page and a fresh Wasm instance.
export async function renderer(backend, canvas, mem, stop) {
  if (backend !== "webgl2") {
    try {
      const { prepare } = await import("./gpu/platform.js");
      return await prepare(canvas, mem, stop, new URL("gpu-version.js", wasmURL));
    } catch (error) {
      if (backend !== "auto") throw error;
      console.warn("WebGPU unavailable. Using WebGL 2.", error);
      if (canvas.dataset) canvas.dataset.fallback = error.message;
    }
  }
  return createPlatform(canvas, mem);
}

// A seed or warmup starts a new world. Only retry it if startup failed
// or the game made no save attempt (for example a comparison sheet).
export function recoveryLink(search, outcome) {
  const launch = new URLSearchParams(search);
  const params = outcome === "retry" ? launch : new URLSearchParams();
  params.set("backend", "webgl2");
  if (outcome !== "retry" && launch.has("agent")) params.set("agent", "");
  switch (outcome) {
    case "retry":
      return { href: "?" + params, label: "Restart with WebGL 2" };
    case "saved":
      params.set("continue", "");
      return { href: "?" + params, label: "Continue with WebGL 2" };
    case "failed":
      return { href: "?" + params, label: "Open the WebGL 2 menu", warning: "Autosave failed." };
    case "interrupted":
      params.set("menu", "load");
      return { href: "?" + params, label: "Load a save with WebGL 2", warning: "Changes since the last save may be lost." };
    default:
      throw Error("Unknown recovery outcome " + outcome);
  }
}

function showError(status, error, backend, search, outcome) {
  status.textContent = error.message;
  status.hidden = false;
  if (backend !== "webgl2" && status.ownerDocument) {
    const { href, label, warning } = recoveryLink(search, outcome);
    const link = status.ownerDocument.createElement("a");
    if (warning) status.append(" " + warning);
    link.href = href;
    link.textContent = label;
    status.append(" ", link);
  }
  console.error(error);
}

export async function launch(canvas, status, search, observe, prepare = renderer) {
  const { agent, argv, tune, backend } = options(search);
  const load = async name => [name, await fetchBytes(new URL(name, assetRoot))];
  // The sheet says so itself if it has to do without a painting.
  const tryLoad = name => load(name).catch(error => { console.warn(error.message); return [name, []]; });
  let e, trapPtr, id, raf, platform, quitOnLoss, autosaved, stopped = false;
  const controller = new AbortController();
  const { signal } = controller;
  const mem = memoryAccess(() => e.memory);

  // Don't mix hot-edited tuning, review sheets or debug colours with play.
  const params = new URLSearchParams(search);
  const capture = ["lineup", "screenshot", "bench-frames"].some(k => params.has(k));
  const staged = !tune && !capture && !params.has("debug-parts");
  const bakes = staged ? bakeCache(signal) : null;

  function stop(error, outcome = quitOnLoss && !capture ? "interrupted" : "retry") {
    if (stopped) return;
    stopped = true;
    cancelAnimationFrame(raf);
    controller.abort();
    try {
      // A trap makes further entry into this Wasm instance unsafe.
      if (id && !error) e.roadfolk_close(id);
    } catch (cause) {
      error = cause;
    } finally {
      platform?.env.rf_close();
    }
    if (error && trapPtr !== undefined && e.memory instanceof WebAssembly.Memory) {
      const { kind, expr, fn } = trapRecord(e, trapPtr);
      if (kind) error = new Error("Blood trap " + kind + " in " + fn + " at expression " + expr, { cause: error });
    }
    if (error) showError(status, error, platform?.backend ?? backend, search, outcome);
    else {
      status.textContent = "Roadfolk closed";
      status.hidden = false;
    }
    observe?.stop?.(error);
  }
  // Device failure is delivered between Wasm calls. A live WebGPU
  // session can run the normal quit handler without drawing or reading
  // pixels. Never use this path for a synchronous exception or a trap.
  function deviceFailed(error) {
    if (stopped) return;
    autosaved = undefined; // Only the synchronous quit below counts.
    try { quitOnLoss?.(); }
    catch (cause) {
      autosaved = false;
      console.error("Could not save before closing WebGPU", cause);
    }
    stop(error, autosaved === undefined ? "retry" : autosaved ? "saved" : "failed");
  }
  function size() {
    const dpi = window.devicePixelRatio || 1;
    return [Math.max(1, Math.round(canvas.clientWidth * dpi)),
      Math.max(1, Math.round(canvas.clientHeight * dpi)), dpi];
  }
  // Loading WGSL and preparing the device do not depend on the Wasm
  // module. If an asset fails first, also close a late device.
  async function prepareRenderer() {
    platform = await prepare(backend, canvas, mem, deviceFailed);
    if (stopped) platform.env.rf_close();
  }
  try {
    let wasm;
    const [module, needed, extra] = await Promise.all([
      fetchBytes(wasmURL).then(bytes => { wasm = bytes; return WebAssembly.compile(bytes); }),
      Promise.all(assets.map(load)),
      Promise.all(paintings(search).map(tryLoad)),
      prepareRenderer(),
    ]);
    const files = [...needed, ...extra.filter(([, data]) => data.length)];
    if (stopped) return;
    if (canvas.dataset) canvas.dataset.backend = platform.backend;
    const bridge = browserBridge(canvas, mem, agent, signal, bakes, ok => { autosaved = ok; });
    const env = { ...platform.env, ...bridge };
    const imports = validateImports(module, env);
    observe?.setup?.({ platform, env, bakes, wasm, files, mem });
    e = (await WebAssembly.instantiate(module, { env })).exports;
    // Blood keeps the trap record at a fixed offset. Read the offset while
    // calls are safe, then use the current memory buffer even after a trap.
    trapPtr = e.__blood_last_trap_ptr?.();
    // Polling frontends already receive the same input via platform.Context.
    const poll = imports.some(i => i.name === "rf_poll_events");
    if (!poll && e.roadfolk_event?.length !== 5) throw new Error("Expected roadfolk_event(id, kind, code, x, y) or rf_poll_events");
    if (!poll && e.roadfolk_resize?.length !== 4) throw new Error("Expected roadfolk_resize(id, width, height, dpi)");
    let [width, height, dpi] = size();
    id = open(e, files, argv, width, height, dpi, platform);
    const photo = platform.takePending?.();
    if (photo) {
      await photo;
      if (stopped) return;
      if (!e.roadfolk_ready(id)) throw Error(platform.error || "Could not finish WebGPU setup");
    }
    if (observe?.open && await observe.open(e, id) === false) return;
    function input(kind, code = 0, x = 0, y = 0) {
      if (poll) platform.event(kind, code, x, y);
      else {
        try { e.roadfolk_event(id, kind, code, x, y); }
        catch (error) { stop(error); }
      }
    }
    function schedule() {
      if (!stopped) raf = requestAnimationFrame(frame);
    }
    function frame() {
      if (stopped) return;
      try {
        const [w, h, scale] = size();
        if (w !== width || h !== height || scale !== dpi) {
          width = w;
          height = h;
          dpi = scale;
          platform.resize(w, h, poll);
          if (!poll) e.roadfolk_resize(id, w, h, scale);
        }
        const result = e.roadfolk_frame(id, env.rf_now_ns());
        if (result < 0) throw new Error(platform.error || "roadfolk_frame failed");
        if (!result) return stop();
        if (wasm) {
          const bytes = wasm;
          wasm = null;
          if (bakes) setTimeout(() => bakes.start(bytes, files, platform.bakeDriver,
            [globalThis.navigator?.userAgent, platform.backend, platform.version ?? createPlatform.toString()], platform.backend), 0);
        }
        // The entire game is back in its handle. A pagehide while the
        // mask is in flight can still synchronously deliver Quit and save.
        const masks = platform.takePending?.();
        if (observe?.frame?.(e, id) === false) return;
        if (masks) masks.then(schedule, stop);
        else schedule();
      } catch (error) { stop(error); }
    }
    if (poll && platform.backend === "webgpu") {
      quitOnLoss = () => {
        input(10);
        e.roadfolk_frame(id, env.rf_now_ns());
      };
    }
    listen(canvas, input, signal);
    window.addEventListener("pagehide", event => {
      if (event.persisted) return;
      input(10);
      if (poll) {
        cancelAnimationFrame(raf);
        frame();
      }
      stop();
    }, { signal });
    if (platform.backend === "webgl2") canvas.addEventListener("webglcontextlost", () => stop(new Error("WebGL context lost. Reload to restart.")), { signal });
    status.hidden = true;
    canvas.focus();
    raf = requestAnimationFrame(frame);
    if (tune) {
      // web/tune.html rewrites the file as its sliders move. The game looks at its copy twice a second.
      const url = new URL(TUNE, assetRoot);
      watch(() => fetchBytes(url, { cache: "no-store" }), files.find(([name]) => name === TUNE)[1], data => {
        try { send(e, id, TUNE, data); } catch (error) { stop(error); }
      }, signal);
    }
  } catch (error) { stop(error); }
}
