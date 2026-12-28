// One real launch per navigation. Use the same release module, host and
// assets as /web/. Never combine hardware timings with pixel diagnostics.
import { counts, identity, summarize } from "./measure.js";

const query = new URLSearchParams(location.search);
const backend = query.get("backend") ?? "webgpu";
const mode = query.get("mode") ?? "play";
const scene = query.get("scene") ?? "map";
const cache = query.get("cache") ?? "off";
const batch = mode === "catalogue";
const capture = mode === "capture";
const smoke = mode === "input";
const interrupt = mode === "interrupt" || mode === "loss-picking";
const autosave = "roadfolk/autosave.sav";
let priorSave, held = false;
const fault = ["loss", "unsupported", "fallback"].includes(mode);
const verify = query.get("verify");
const diagnostic = query.has("diagnose") || !!verify;
const canvas = document.querySelector("canvas");
const status = document.querySelector("#status");
const output = document.querySelector("#result");
const report = { backend, mode, scene, cache, diagnostic, browser: navigator.userAgent, devices: 0,
  contexts: [], hits: { models: 0, figures: 0 }, writes: { models: 0, figures: 0 } };
const now = () => performance.now();
let gl, platform, counters, failed;
const next = () => new Promise(resolve => requestAnimationFrame(resolve));
function require(condition, message) { if (!condition) throw Error(message); }
function finish(state, data) {
  output.textContent = JSON.stringify(data);
  output.dataset.status = state;
}
function fail(error) {
  if (failed) return;
  failed = true;
  finish("failed", { error: String(error), stack: error?.stack, report });
  console.error(error);
}
window.addEventListener("unhandledrejection", e => fail(e.reason));
window.addEventListener("error", e => fail(e.error ?? e.message));
window.addEventListener("pagehide", () => { if (!output.dataset.status && !interrupt) fail(Error("Page closed")); });
document.addEventListener("visibilitychange", () => { if (document.hidden && !output.dataset.status) fail(Error("Hidden page")); });

// Guard the whole page, including detached probes and OffscreenCanvas.
for (const prototype of [HTMLCanvasElement.prototype, globalThis.OffscreenCanvas?.prototype]) {
  if (!prototype) continue;
  const get = prototype.getContext;
  prototype.getContext = function(name, ...args) {
    report.contexts.push(name);
    if (this !== canvas || name !== (mode === "fallback" ? "webgl2" : backend)) {
      const error = Error("Forbidden context: " + name);
      fail(error);
      throw error;
    }
    const context = get.call(this, name, ...args);
    if (name === "webgl2") gl = context;
    return context;
  };
}
if (globalThis.GPUAdapter) {
  const request = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = function(...args) {
    report.devices++;
    return request.apply(this, args);
  };
}

async function drain() {
  if (platform.device) await platform.device.queue.onSubmittedWorkDone();
  else {
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    require(gl.getError() === 0 && !gl.isContextLost(), "GL fence failed");
  }
}

function trackStorage(bakes) {
  if (!bakes) return;
  if (cache === "off") {
    bakes.start = () => {};
    return;
  }
  for (const [name, field] of [["read", "hits"], ["write", "writes"]]) {
    const original = bakes[name];
    bakes[name] = (path, ...args) => {
      const value = original(path, ...args);
      if (value || name === "write") report[field][path.split("/")[1]]++;
      return value;
    };
  }
}

const play = { map: "", far: "&zoom=0.5", walk: "&walk", forest: "&walk&look-at=forest",
  palette: "&palette", stock: "&stock", menu: "&menu=main", ruin: "&look-at=56,44&dig-stage=3,4&zoom=3",
  tower: "&walk&look-at=56,44&dig-stage=3,4&look-up=17", side: "&walk&circle=60,4&look-up=12",
  night: "&warmup=14400", noon: "&warmup=9600", close: "&zoom=3.5",
  lineup: "&lineup&kinds=Headquarters,Well,Mill&zoom=2", mill: "&lineup&kinds=Mill&zoom=3",
  parts: "&lineup&kinds=Headquarters&debug-parts&zoom=4", animals: "&lineup&animals" };
require(Object.hasOwn(play, scene), "Unknown scene");
const world = interrupt ? "?seed=7&zoom=2.8" : batch ? "?demo&seed=7&map-size=128" : "?demo&seed=7&warmup=12000&zoom=2.8" + play[scene];
const search = world + "&backend=" + backend + (smoke ? "&agent" : "") + (capture ? "&screenshot=x" : "");
const loading = [], steady = [];
const isWalk = ["walk", "forest", "tower", "side"].includes(scene);
let last, settled, frame = 0, ptr, inspect, atlas, readAtlas;
async function catalogue(e, id) {
  const planned = e.roadfolk_catalogue(id, 1);
  require(planned === 95, "Unexpected catalogue size " + planned);
  await drain();
  inspect?.reset();
  const start = now();
  report.models = e.roadfolk_catalogue(id, 0);
  report.submit = now() - start;
  await drain();
  report.complete = now() - start;
  require(report.models === planned, "Incomplete catalogue");
  await done();
  return false;
}

async function done() {
  if (!batch) await drain();
  if (inspect) report.details = structuredClone(await inspect.finish());
  if (readAtlas) {
    report.atlas = await readAtlas();
    if (batch) require(report.atlas.poses === 151, "Missing poses");
    if (verify === "identical") {
      require(!report.atlas.moved, "Cache changed atlas placement");
      require(!report.atlas.colour.changed && !report.atlas.surface.changed, "Cache changed sprite pixels");
    }
  }
  await next();
  if (failed) return;
  require(report.contexts.length === 1 && report.contexts[0] === backend, "Unexpected contexts");
  require(report.devices === (backend === "webgpu" ? 1 : 0), "Unexpected GPU device count");
  if (cache === "cold") require(!report.hits.models && !report.hits.figures, "Cold cache contained hits");
  if (cache === "warm") require(report.hits.models && report.hits.figures, "Missing warm cache hits");
  if (last) {
    report.loading = summarize(loading);
    report.steady = summarize(steady);
    report.counters = counters;
  }
  require(!document.hidden && !canvas.dataset.fallback, "Hidden or fallback");
  finish("completed", report);
}

function sample(e, id) {
  const t = now();
  frame++;
  if (failed) return false;
  if (frame === 1) {
    report.first = t;
    next().then(() => { report.nextRefresh = now(); });
  }
  if (interrupt) {
    if (frame === 1) {
      for (const type of ["keydown", "keyup"]) window.dispatchEvent(new KeyboardEvent(type, { code: "Digit3", key: "3" }));
    }
    return;
  }
  if (fault) {
    if (mode === "loss") {
      platform.device.destroy();
    } else {
      require(mode === "fallback" && canvas.dataset.fallback && platform.backend === "webgl2", "No explicit fallback");
      finish("completed", report);
    }
    return false;
  }
  if (capture) {
    if (frame !== Number(query.get("frame") ?? 10)) return;
    done().catch(fail);
    return false;
  }
  if (smoke && report.ready) return;
  counters = counts(e, id, ptr);
  if (counters.foot && !report.walk) report.walk = t;
  if (!report.ready) {
    if (last) loading.push(t - last);
    if (counters.wanted && counters.wanted === counters.models && counters.jobs === counters.figures &&
        (!isWalk || counters.foot)) {
      require(counters.models === 93 && !!counters.foot === isWalk, "Unexpected workload " + JSON.stringify(counters));
      report.ready = t;
      report.pendingAtReady = counters.pending;
      report.frames = frame;
      inspect?.ready();
      if (smoke) {
        import("./smoke.js").then(m => m.playChecks(canvas, report, query.has("switch")))
          .then(done).catch(fail);
      }
    }
  } else if (settled) {
    steady.push(t - last);
    if (steady.length === Number(query.get("gaps") ?? 300)) {
      require(!counters.pending, "Undrained persistence");
      done().catch(fail);
      return false;
    }
  } else if (t - report.ready >= 3000) {
    settled = true;
    inspect?.steady();
  }
  if (report.ready && !counters.pending && !report.snapshotsDrained) report.snapshotsDrained = t;
  last = t;
}

async function run() {
  // Only run on run.py's private loopback origin. A checkout server may
  // have a real player's saves and cache on it.
  require(location.hostname === "127.0.0.1" && location.pathname === "/renderer-check/", "Use tools/webgpu/run.py");
  require(!document.hidden && devicePixelRatio === 1 && innerWidth >= 1280 && innerHeight >= 720, "Hidden or wrong viewport");
  if (mode === "clear") {
    const drop = indexedDB.deleteDatabase("roadfolk-bakes");
    drop.onsuccess = () => finish("completed", { cleared: true });
    drop.onerror = drop.onblocked = () => fail(Error("Could not clear the disposable origin's bake cache"));
    return;
  }
  if (mode === "unsupported" || mode === "fallback") {
    Object.defineProperty(navigator, "gpu", { value: { requestAdapter: async () => null } });
  }
  if (verify) atlas = (await import("./atlas.js")).inspectAtlas;
  if (diagnostic) inspect = (await import("./diagnostics.js")).diagnostics(report);
  const { launch } = await import("../../web/host.js");
  await launch(canvas, status, search, {
    setup(options) {
      platform = options.platform;
      trackStorage(options.bakes);
      inspect?.setup(options);
      if (interrupt) {
        priorSave = localStorage.getItem(autosave);
        // Hold the first picking map promise open, leaving the mill and
        // all earlier GPU work alone. Use a disposable origin only.
        const gather = options.env.rf_wgpu_gather;
        options.env.rf_wgpu_gather = (...args) => {
          const map = GPUBuffer.prototype.mapAsync;
          GPUBuffer.prototype.mapAsync = function(...params) {
            if (held) return map.apply(this, params);
            held = true;
            setTimeout(() => {
              if (mode === "interrupt") window.dispatchEvent(new PageTransitionEvent("pagehide"));
              else platform.device.destroy();
            }, 0);
            return new Promise(() => {});
          };
          try { return gather(...args); }
          finally { GPUBuffer.prototype.mapAsync = map; }
        };
      }
      if (atlas) atlas = atlas(options, () => gl);
    },
    open(e, id) {
      report.driver = identity(platform, mode === "fallback" ? "webgl2" : backend);
      report.open = now();
      if (atlas) readAtlas = () => atlas(e, id, verify);
      require(canvas.width === 1280 && canvas.height === 720, "Different framebuffer");
      if (batch) return catalogue(e, id);
      ptr = e.blood_alloc(24, 16) >>> 0;
      require(ptr, "Missing counter space");
    },
    frame: sample,
    stop(error) {
      if (mode === "interrupt" && !error) {
        const save = localStorage.getItem(autosave);
        if (!held || !save || save === priorSave) return fail(Error("Page closed without an autosave during a mask read"));
        report.saved = atob(save).length;
        finish("completed", report);
      } else if (["unsupported", "loss", "loss-picking"].includes(mode) && error &&
          (mode !== "unsupported" ? /device lost/.test(error.message) : /hardware adapter|unavailable/.test(error.message))) {
        require(status.querySelector('a[href*="backend=webgl2"]'), "Missing fallback link");
        require(!window.roadfolk && !report.contexts.includes("webgl2"), "Unsafe recovery");
        report.failure = error.message;
        finish("completed", report);
      } else if (error || !output.dataset.status) fail(error ?? Error("Closed early"));
    },
  });
}
run().catch(fail);
