import { memoryAccess } from "./platform.js";
import { AUTOSAVE, browserBridge } from "./bridge.js";
import { listen } from "./input.js";
import { bakeCache, digest } from "./bakes.js";
import gpuVersion from "./gpu-version.js";

const encoder = new TextEncoder();
// A static host can mount the package anywhere, including at /web/.
export const source = gpuVersion === null;
export const assetRoot = new URL(source ? "../" : "./", import.meta.url);
const wasmURL = new URL(source ? "../target/web/native.wasm" : "./native.wasm", import.meta.url);
const TUNE = "assets/tune.txt";
const TUNE_PACE = 500; // Milliseconds between two looks at it.
export const assets = ["assets/walk-settlers.png", "assets/walk-animals.png", "assets/wares.png", TUNE];

// Which painting in assets/buildings/sprites/illustrated/ a building has, by its name for ?kinds.
// test_abi.mjs holds this against pkg/assets/sprites.blood.
export const painted = new Map([
  ...(`armory bakery brewery coal_mine donkey_breeder farm fisher forester gold_mine granite_mine
    iron_mine iron_smelter mill mint quarry sawmill soybean_farm storehouse tofu_press well wild_soybean_gatherer woodcutter`)
    .split(/\s+/).map(file => [file.replaceAll("_", ""), file]),
  ["headquarters", "castle"], ["toolmaker", "metalworks"], ["worksoffice", "storehouse"],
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
  // Old bookmarks and recovery links retain their launch, with WebGPU.
  for (const value of params.getAll("backend")) {
    if (!["webgl2", "webgpu", "auto"].includes(value)) throw new Error("Unknown renderer " + value);
  }
  const agent = params.has("agent");
  if (params.has("recover")) {
    return { variant, agent, tune: false, recover: params.get("recover"), argv: encoder.encode("--menu\0load") };
  }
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
  return { variant, agent, tune: params.has("tune"), argv: encoder.encode(argv.join("\0")) };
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

export function open(e, files, argv, width, height, dpi, platform, recover = 0) {
  const arities = {
    blood_alloc: 2, blood_free: 2, __blood_last_trap_ptr: 0,
    roadfolk_create: 0, roadfolk_asset: 5, roadfolk_open: 7, roadfolk_frame: 2, roadfolk_close: 1,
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
  const mode = withBytes(e, argv, (p, n) => e.roadfolk_open(id, width, height, dpi, p, n, recover));
  if (!mode) {
    e.roadfolk_close(id);
    throw new Error(platform.error || "roadfolk_open failed");
  }
  return { id, readOnly: mode === 2 };
}

async function fetchBytes(path, options) {
  const response = await fetch(path, options);
  if (!response.ok) throw new Error(path + " returned HTTP " + response.status);
  return new Uint8Array(await response.arrayBuffer());
}

// The standalone save page loads Wasm only on an explicit import. Run
// the game's decoder in a fresh instance with all host calls forbidden.
export async function validSave(bytes) {
  const module = await WebAssembly.compile(await fetchBytes(wasmURL));
  const denied = () => { throw Error("Unexpected host call during save validation"); };
  const env = Object.fromEntries(WebAssembly.Module.imports(module).map(i => [i.name, denied]));
  validateImports(module, env);
  const e = (await WebAssembly.instantiate(module, { env })).exports;
  e.__wasm_call_ctors?.();
  return withBytes(e, bytes, e.roadfolk_valid_save) === 1;
}

export async function renderer(canvas, mem, stop) {
  try {
    const { prepare } = await import("./gpu/platform.js");
    return await prepare(canvas, mem, stop, new URL("gpu-version.js", wasmURL));
  } catch (error) {
    if (error.message?.startsWith("WebGPU")) throw error;
    throw Error("Could not start WebGPU. Check browser support and graphics drivers.\n" + error.message, { cause: error });
  }
}

// Only startup failures and read-only scenes may replay launch arguments.
// A live game must never get a link that can replace it with a seeded world.
export function recoveryLink(search, outcome, fingerprint) {
  const launch = new URLSearchParams(search);
  launch.delete("backend");
  if (outcome === "retry") return { href: "?" + launch, label: "Try WebGPU again" };
  const params = new URLSearchParams();
  if (launch.has("agent")) params.set("agent", "");
  if (outcome === "saved" && fingerprint) {
    params.set("continue", "");
    params.set("recover", fingerprint);
    return { href: "?" + params, label: "Continue from autosave" };
  }
  if (outcome === "failed") {
    params.set("menu", "main");
    return { href: "?" + params, label: "Open the main menu", warning: "Autosave failed. Your previous saves are still available." };
  }
  params.set("menu", "load");
  return { href: "?" + params, label: "Load a save", warning: "Changes since the last save may be lost." };
}

// A different tab can replace the slot between the loss and the click.
// Carry only a digest across the navigation. Missing or changed data
// leaves the player at Load, with no active game to autosave on exit.
async function recoverySave(win, fingerprint) {
  try {
    const value = win.localStorage.getItem(AUTOSAVE);
    if (value && await digest(encoder.encode(value)) === fingerprint) return value;
  } catch { /* Leave Load open. */ }
}

async function showError(status, error, search, outcome, saved) {
  status.textContent = error.message || String(error);
  status.hidden = false;
  console.error(error);
  if (!status.ownerDocument) return;
  let fingerprint;
  if (outcome === "saved") {
    try { fingerprint = await digest(encoder.encode(saved)); } catch { /* Offer Load. */ }
  }
  const { href, label, warning } = recoveryLink(search, outcome, fingerprint);
  const link = status.ownerDocument.createElement("a");
  if (warning) status.append(" " + warning);
  link.href = href;
  link.textContent = label;
  status.append(" ", link);
}

export async function launch(canvas, status, search, observe, prepare = renderer) {
  const { agent, argv, tune, recover } = options(search);
  const load = async name => [name, await fetchBytes(new URL(name, assetRoot))];
  // The sheet says so itself if it has to do without a painting.
  const tryLoad = name => load(name).catch(error => { console.warn(error.message); return [name, []]; });
  let e, trapPtr, id, raf, platform, quitOnLoss, stopped = false;
  const recovery = {};
  const controller = new AbortController();
  const { signal } = controller;
  const mem = memoryAccess(() => e.memory);

  // Don't mix hot-edited tuning, review sheets or debug colours with play.
  const params = new URLSearchParams(search);
  const capture = ["lineup", "screenshot", "bench-frames"].some(k => params.has(k));
  const staged = !tune && !capture && !params.has("debug-parts");
  const bakes = staged ? bakeCache(signal) : null;

  async function stop(error, outcome = quitOnLoss ? "interrupted" : "retry", saved) {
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
    if (error) {
      // Protect the live game from both dev reloads and manual refresh
      // before waiting for a digest. Continue is always an explicit click.
      if (outcome !== "retry") observe?.interrupted?.(recoveryLink(search, outcome).href);
      await showError(status, error, search, outcome, saved);
    } else {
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
    if (!quitOnLoss) return stop(error);
    // Install the observer only for this quit. A periodic autosave cannot
    // authorize Continue, and normal play needn't retain a second copy.
    let autosaved;
    recovery.onAutosave = (ok, value) => { autosaved = ok ? value : null; };
    try {
      if (quitOnLoss() !== 0) throw Error("Quit did not complete");
      if (autosaved && window.localStorage.getItem(AUTOSAVE) !== autosaved) autosaved = null;
    } catch (cause) {
      autosaved = null;
      console.error("Could not save before closing WebGPU", cause);
    }
    const outcome = autosaved === undefined ? "interrupted" : autosaved ? "saved" : "failed";
    return stop(error, outcome, autosaved);
  }
  function size() {
    const dpi = window.devicePixelRatio || 1;
    return [Math.max(1, Math.round(canvas.clientWidth * dpi)),
      Math.max(1, Math.round(canvas.clientHeight * dpi)), dpi];
  }
  // Loading WGSL and preparing the device do not depend on the Wasm
  // module. If an asset fails first, also close a late device.
  async function prepareRenderer() {
    platform = await prepare(canvas, mem, deviceFailed);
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
    const bridge = browserBridge(canvas, mem, agent, signal, bakes, recovery);
    const env = { ...platform.env, ...bridge };
    const imports = validateImports(module, env);
    observe?.setup?.({ platform, env, bakes, wasm, files, mem });
    e = (await WebAssembly.instantiate(module, { env })).exports;
    if (recover) recovery.expected = await recoverySave(window, recover);
    if (stopped) return;
    // Blood keeps the trap record at a fixed offset. Read the offset while
    // calls are safe, then use the current memory buffer even after a trap.
    trapPtr = e.__blood_last_trap_ptr?.();
    if (!imports.some(i => i.name === "rf_poll_events")) throw Error("Missing browser input queue");
    let [width, height, dpi] = size();
    // No recovery, verified autosave, or a stale link that needs an explanation on Load.
    const action = recover === undefined ? 0 : recovery.expected ? 1 : 2;
    const opened = open(e, files, argv, width, height, dpi, platform, action);
    recovery.expected = undefined;
    id = opened.id;
    const photo = platform.takePending?.();
    if (photo) {
      await photo;
      if (stopped) return;
      if (!e.roadfolk_ready(id)) throw Error(platform.error || "Could not finish WebGPU setup");
    }
    function quit() {
      platform.event(10);
      return e.roadfolk_frame(id, env.rf_now_ns());
    }
    if (!opened.readOnly) quitOnLoss = quit;
    if (observe?.open && await observe.open(e, id) === false) return;
    if (stopped) return;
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
          platform.resize(w, h);
        }
        const result = e.roadfolk_frame(id, env.rf_now_ns());
        if (result < 0) throw new Error(platform.error || "roadfolk_frame failed");
        if (!result) return stop();
        if (wasm) {
          const bytes = wasm;
          wasm = null;
          if (bakes) setTimeout(() => bakes.start(bytes, files, platform.bakeDriver,
            [globalThis.navigator?.userAgent, platform.backend, platform.version]), 0);
        }
        // The entire game is back in its handle. A pagehide while the
        // mask is in flight can still synchronously deliver Quit and save.
        const masks = platform.takePending?.();
        if (observe?.frame?.(e, id) === false) return;
        if (masks) masks.then(schedule, stop);
        else schedule();
      } catch (error) { stop(error); }
    }
    listen(canvas, platform.event, signal);
    window.addEventListener("pagehide", event => {
      if (event.persisted || stopped) return;
      try { quit(); } catch (error) { return stop(error); }
      stop();
    }, { signal });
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
  } catch (error) { await stop(error); }
}
