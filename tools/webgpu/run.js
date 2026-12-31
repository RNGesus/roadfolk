// One real launch per navigation. Use the same release module, host and
// assets as /web/. Never combine hardware timings with pixel diagnostics.
import { CATALOGUE, counts, identity, summarize } from "./measure.js";

const query = new URLSearchParams(location.search);
const backend = query.get("backend") ?? "webgpu";
const mode = query.get("mode") ?? "play";
const scene = query.get("scene") ?? "map";
const cache = query.get("cache") ?? "off";
const batch = mode === "catalogue";
const motion = mode === "motion";
const capture = mode === "capture" || motion;
const staged = mode === "staged";
const sampling = mode === "sampling";
const smoke = mode === "input";
const interrupt = mode === "interrupt" || mode === "loss-picking";
const autosave = "roadfolk/autosave.sav";
let priorSave, held = false;
const fault = ["loss", "loss-quota", "unsupported", "fallback"].includes(mode);
const verify = query.get("verify");
const diagnostic = query.has("diagnose") || !!verify || sampling;
if (motion) globalThis.film = [];
const canvas = document.querySelector("canvas");
const status = document.querySelector("#status");
const output = document.querySelector("#result");
const report = { backend, mode, scene, cache, diagnostic, browser: navigator.userAgent, devices: 0,
  contexts: [], hits: { models: 0, figures: 0 }, writes: { models: 0, figures: 0 } };
const now = () => performance.now();
let gl, platform, counters, failed, faces;
const next = () => new Promise(resolve => requestAnimationFrame(resolve));
function require(condition, message) { if (!condition) throw Error(message); }
function checkPlayWorkload({ models, figures }) {
  require(models === 94 && figures === 548, `Unexpected workload: ${models} models, ${figures} figure jobs`);
}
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

// A readonly transaction queued behind the writes verifies the slots
// actually committed. It runs only after collecting the last frame gap.
async function storedSlots() {
  const keys = await new Promise((resolve, reject) => {
    const open = indexedDB.open("roadfolk-bakes");
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      if (!db.objectStoreNames.contains("sprites")) {
        db.close();
        reject(Error("Missing sprite store"));
        return;
      }
      const get = db.transaction("sprites").objectStore("sprites").getAllKeys();
      get.onsuccess = () => resolve(get.result);
      get.onerror = () => reject(get.error);
      db.close();
    };
  });
  const result = { webgl2: 0, figures: 0, webgpu: 0 };
  for (const id of keys) result[id < 96 ? "webgl2" : id < 736 ? "figures" : "webgpu"]++;
  require(result[backend] && result.figures, "Missing committed cache records");
  return result;
}

const play = { map: "", far: "&zoom=0.5", walk: "&walk", forest: "&walk&look-at=forest", traverse: "&walk",
  palette: "&palette", stock: "&stock", menu: "&menu=main", ruin: "&look-at=56,44&dig-stage=3,4&zoom=3",
  repair: "&look-at=56,44&dig-stage=1,3&zoom=3",
  tower: "&walk&look-at=56,44&dig-stage=3,4&look-up=17", side: "&walk&circle=60,4&look-up=12",
  night: "&warmup=14400", noon: "&warmup=9600", close: "&zoom=3.5",
  nightwalk: "&walk&warmup=14400", noonwalk: "&walk&warmup=9600", zoom: "",
  lineup: "&lineup&kinds=Headquarters,Well,Mill&zoom=2", mill: "&lineup&kinds=Mill&zoom=3",
  parts: "&lineup&kinds=Headquarters&debug-parts&zoom=4", animals: "&lineup&animals" };
const ground = mode === "capture" && /^(lattice|noise)-(animals|walk|forest)$/.exec(scene);
let checkGround;
if (ground) {
  report.diagnostic = true;
  play[scene] = play[ground[2]];
  checkGround = (await import("./ground.js")).probeGround(backend, ground[1]);
}
let edgeChecks;
if (scene === "picks" && mode === "capture" && !query.has("saved")) {
  play.picks = "&agent";
  report.diagnostic = true;
  ({ edgeChecks } = await import("./smoke.js"));
}
require(Object.hasOwn(play, scene), "Unknown scene");
const loss = mode.startsWith("loss"), saved = query.has("saved");
const repair = scene === "repair" && motion, zooming = scene === "zoom" && motion;
const world = interrupt || loss ? "?seed=7&zoom=2.8" : batch ? "?demo&seed=7&map-size=128" :
  (saved ? "?continue" : "?demo&seed=7&warmup=12000&zoom=2.8") + play[scene];
const search = mode === "recover" ? localStorage.getItem("recovery-test") :
  world + "&backend=" + backend + (sampling || staged || smoke || loss || saved || repair || zooming ? "&agent" : "") + (capture ? "&screenshot=x" : "");
const loading = [], steady = [];
const isWalk = ["walk", "forest", "tower", "side", "traverse", "nightwalk", "noonwalk"].includes(scene);
// The static scenes measure animation with a stationary camera. The
// extra traversal uses the normal key events on a fixed frame schedule.
function travel(index) {
  const keys = ["KeyW", "ArrowRight", "KeyD", "ArrowLeft", "KeyW"];
  if (index % 45) return;
  const i = index / 45;
  for (const [type, code] of [["keyup", keys[i - 1]], ["keydown", keys[i]]]) {
    if (code) window.dispatchEvent(new KeyboardEvent(type, { code, key: code, cancelable: true }));
  }
}
let last, settled, frame = 0, ptr, inspect, atlas, readAtlas;
let clockStart, lastClock, captureClock, fieldSchedule, schedule;
async function catalogue(e, id) {
  const setup = now();
  const planned = e.roadfolk_catalogue(id, 1);
  require(planned === CATALOGUE.models, "Unexpected catalogue size " + planned);
  await drain();
  report.prepare = now() - setup;
  inspect?.reset();
  const start = now();
  report.models = e.roadfolk_catalogue(id, 0);
  report.submit = now() - start;
  await drain();
  report.complete = now() - start;
  report.fromNavigation = now();
  require(report.models === planned, "Incomplete catalogue");
  if (faces) report.seams = await faces(e, id);
  await done();
  return false;
}

async function done() {
  if (!batch) await drain();
  if (mode === "first") report.firstFence = now();
  if (inspect) {
    report.details = structuredClone(inspect.finish());
    report.resources = {};
    for (const r of performance.getEntriesByType("resource")) {
      const ext = new URL(r.name).pathname.split(".").at(-1);
      const stats = report.resources[ext] ??= { files: 0, transferred: 0, decoded: 0 };
      stats.files++;
      stats.transferred += r.transferSize;
      stats.decoded += r.decodedBodySize;
    }
  }
  if (cache !== "off") report.committed = await storedSlots();
  if (readAtlas) {
    report.atlas = await readAtlas();
    if (batch) require(report.atlas.poses === CATALOGUE.poses, "Unexpected pose count " + report.atlas.poses);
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
  if (cache === "figures") require(!report.hits.models && report.hits.figures, "Wrong cross-backend hits");
  if (last) {
    report.loading = summarize(loading);
    report.steady = summarize(steady);
    report.counters = counters;
  }
  checkGround?.();
  require(!document.hidden && !canvas.dataset.fallback, "Hidden or fallback");
  finish("completed", report);
}

function sample(e, id) {
  const t = now();
  frame++;
  if (failed) return false;
  if (frame === 1) {
    report.first = t;
    if (inspect) drain().then(() => { report.firstFence = now(); }, fail);
    next().then(() => { report.nextRefresh = now(); });
  }
  if (mode === "first") {
    // Stop before frame two can delay the completion callback. This is
    // separate from the uninterrupted loading and pacing measurements.
    done().catch(fail);
    return false;
  }
  if (mode === "recover") {
    const state = window.roadfolk.state();
    require(state?.mode === "map" && state.seed === "7" && state.speed === 2, "Fallback replayed the launch instead of the save");
    report.restored = { seed: state.seed, speed: state.speed, tick: state.tick };
    done().catch(fail);
    return false;
  }
  if (interrupt) {
    if (frame === 1) {
      for (const type of ["keydown", "keyup"]) window.dispatchEvent(new KeyboardEvent(type, { code: "Digit3", key: "3" }));
    }
    return;
  }
  if (fault) {
    if (loss) {
      platform.device.destroy();
    } else {
      require(mode === "fallback" && canvas.dataset.fallback && platform.backend === "webgl2", "No explicit fallback");
      finish("completed", report);
    }
    return false;
  }
  if (capture) {
    if (edgeChecks) {
      if (frame === 1) edgeChecks(canvas, report).then(done).catch(fail);
      return;
    }
    if (saved && frame === 1) {
      const state = window.roadfolk.state();
      require(state && state.mode === (isWalk ? "walk" : "map") && state.panel === "none", "Save did not load");
      report.restored = { tick: state.tick, buildings: state.buildings.length,
        mills: state.buildings.filter(b => b.kind === "Mill" && b.progress === undefined).length };
    }
    if (motion) {
      // Only for the offline film. Capture before the browser discards
      // the canvas, every third fixed 60 Hz simulation frame.
      if (scene === "traverse") travel(frame - 1);
      if (zooming) {
        if (frame === 1) {
          window.dispatchEvent(new MouseEvent("mousemove", { clientX: 640, clientY: 360 }));
          report.zoom = [];
        }
        if ([1, 90, 178].includes(frame)) report.zoom.push(window.roadfolk.state().camera.zoom);
        if (frame % 5 === 0 && ((frame >= 10 && frame <= 65) || (frame >= 95 && frame <= 150))) {
          canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: frame < 90 ? 100 : -100, cancelable: true }));
        }
      }
      if (repair && frame === 1) {
        report.before = window.roadfolk.state().ruins.find(r => String(r.tile) === "56,44")?.dig;
        require(report.before?.done === false, "Missing repair in progress");
        for (const type of ["keydown", "keyup"])
          window.dispatchEvent(new KeyboardEvent(type, { code: "Equal", key: "=" }));
      }
      if (frame % 3 === 1) film.push(canvas.toDataURL("image/png").split(",")[1]);
      if (film.length < 60) return;
      report.film = film.length;
      if (zooming) {
        const [start, far, back] = report.zoom;
        require(far < 0.6 && Math.abs(start - back) < 0.01, "Zoom round trip failed");
      }
      if (repair) {
        report.after = window.roadfolk.state().ruins.find(r => String(r.tile) === "56,44")?.dig;
        require(report.after?.done && report.after.tier === report.before.tier, "Repair did not complete");
        if (platform.device) require(report.retired > 0, "Previous stage pictures are still resident");
      }
    } else if (frame !== Number(query.get("frame") ?? 10)) return;
    done().catch(fail);
    return false;
  }
  if (smoke && report.ready) return;
  counters = counts(e, id, ptr);
  if (sampling) {
    schedule.next();
    if (!counters.wanted || counters.models !== counters.wanted || counters.figures !== counters.jobs) return;
    const { tick, mode, camera } = window.roadfolk.state();
    checkPlayWorkload(counters);
    require(mode === "map" && tick === 12000 && camera, "Wrong sampling view");
    Object.assign(report, schedule.finish(), { view: { tick, mode, camera } });
    done().catch(fail);
    return false;
  }
  if (counters.foot && !report.walk) report.walk = t;
  if (!report.ready) {
    if (last) loading.push(t - last);
    if (counters.wanted && counters.wanted === counters.models && counters.jobs === counters.figures &&
        (!isWalk || counters.foot)) {
      checkPlayWorkload(counters);
      require(!!counters.foot === isWalk, "Unexpected view " + JSON.stringify(counters));
      report.ready = t;
      if (inspect) drain().then(() => { report.readyFence = now(); }, fail);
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
    if (scene === "traverse") travel(steady.length);
    if (steady.length === Number(query.get("gaps") ?? 300)) {
      require(!counters.pending, "Undrained persistence");
      done().catch(fail);
      return false;
    }
  } else if (t - report.ready >= 3000) {
    if (staged) {
      const state = window.roadfolk.state();
      require(!counters.pending && state.paused && state.tick === 12000 &&
        state.mode === (isWalk ? "walk" : "map"), "Staged view moved or did not finish");
      // Pausing stops simulation time but flags, lighting and messages
      // still use elapsed time. Align only the final, post-load picture.
      if (!captureClock) {
        captureClock = clockStart + 60125000000n;
        require(captureClock > lastClock, "Loading exceeded the capture clock");
        return;
      }
      const { x, y, heading, pitch } = state.player ?? {};
      report.view = { tick: state.tick, mode: state.mode,
        camera: isWalk ? { x, y, heading, pitch } : state.camera,
        seconds: Number(lastClock - clockStart) / 1e9 };
      done().catch(fail);
      return false;
    }
    settled = true;
    inspect?.steady();
    if (scene === "traverse") travel(0);
  }
  if (report.ready && !counters.pending && !report.snapshotsDrained) report.snapshotsDrained = t;
  last = t;
}

async function run() {
  // Only run on run.mjs's private loopback origin. A checkout server may
  // have a real player's saves and cache on it.
  require(location.hostname === "127.0.0.1" && location.pathname === "/renderer-check/", "Use tools/webgpu/run.mjs");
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
  if (mode === "loss-quota") {
    const write = Storage.prototype.setItem;
    Storage.prototype.setItem = function(key, value) {
      if (key === autosave) throw new DOMException("Test full storage", "QuotaExceededError");
      write.call(this, key, value);
    };
  }
  if (sampling) {
    require(backend === "webgl2" && cache === "off", "Sampling needs cold WebGL 2");
    ({ fieldSchedule } = await import("./sampling.js"));
  }
  if (verify || sampling) atlas = (await import("./atlas.js")).inspectAtlas;
  if (diagnostic && !sampling) inspect = (await import("./diagnostics.js")).diagnostics(report);
  const { launch } = await import("../../web/host.js");
  const seams = batch && verify && query.has("seams") && await import("./seams.js");
  await launch(canvas, status, search, {
    setup(options) {
      platform = options.platform;
      if (backend === "webgpu") report.driver = identity(platform, backend);
      if (staged) {
        const now = options.env.rf_now_ns;
        options.env.rf_now_ns = () => lastClock = captureClock ?? now();
      }
      if (sampling) schedule = fieldSchedule(options.env, query.get("schedule"));
      trackStorage(options.bakes);
      inspect?.setup(options);
      if (repair && platform.device) {
        const release = options.env.rf_wgpu_release;
        report.retired = 0;
        options.env.rf_wgpu_release = id => { report.retired++; release(id); };
      }
      if (mode === "loss-photo" || mode === "loss-bake") {
        const name = mode === "loss-photo" ? "rf_wgpu_crop" : "rf_wgpu_pose";
        const original = options.env[name];
        options.env[name] = (...args) => {
          const value = original(...args);
          if (!report.lostDuring) {
            report.lostDuring = name;
            queueMicrotask(() => platform.device.destroy());
          }
          return value;
        };
      }
      if (interrupt || loss) priorSave = localStorage.getItem(autosave);
      if (interrupt) {
        // Hold the first picking map promise open, leaving the mill and
        // all earlier GPU work alone. Use a disposable origin only.
        const gather = options.env.rf_wgpu_gather;
        options.env.rf_wgpu_gather = (...args) => {
          const map = GPUBuffer.prototype.mapAsync;
          GPUBuffer.prototype.mapAsync = function(...params) {
            if (held) return map.apply(this, params);
            held = true;
            setTimeout(() => {
              // Input after the last rendered frame still belongs in the
              // autosave. One press doubles the initial game speed.
              for (const type of ["keydown", "keyup"])
                window.dispatchEvent(new KeyboardEvent(type, { code: "Equal", key: "=" }));
              if (mode === "interrupt") window.dispatchEvent(new PageTransitionEvent("pagehide"));
              else platform.device.destroy();
            }, 0);
            return new Promise(() => {});
          };
          try { return gather(...args); }
          finally { GPUBuffer.prototype.mapAsync = map; }
        };
      }
      if (atlas) atlas = atlas(options, () => gl,
        seams ? (before, after) => seams.measureSeams(report.seams, before, after) : undefined);
      if (seams) faces = seams.audit(options, () => report.prepare !== undefined);
    },
    open(e, id) {
      report.driver = identity(platform, mode === "fallback" ? "webgl2" : backend);
      report.open = now();
      if (atlas) readAtlas = () => atlas(e, id, sampling ? "sampling" : verify);
      if (sampling) schedule.next();
      require(canvas.width === 1280 && canvas.height === 720, "Different framebuffer");
      if (batch) return catalogue(e, id);
      // Session.open / finish_open records its origin on the final clock
      // read. Use the normal wall clock for the whole staged bake.
      if (staged) {
        clockStart = lastClock;
        platform.event(1, 32);
        platform.event(2, 32);
      }
      ptr = e.blood_alloc(24, 16) >>> 0;
      require(ptr, "Missing counter space");
    },
    frame: sample,
    stop(error) {
      if (mode === "interrupt" && !error) {
        const save = localStorage.getItem(autosave);
        if (!held || !save || save === priorSave) return fail(Error("Page closed without an autosave during a mask read"));
        if (!atob(save).includes("\nspeed=2\n")) return fail(Error("Lost the last key before closing"));
        report.saved = atob(save).length;
        finish("completed", report);
      } else if ((mode === "unsupported" || loss) && error) {
        if (!loss) require(/hardware adapter|unavailable/.test(error.message), "Unexpected rejection");
        else if (!/device lost/i.test(error.message)) {
          // Chromium can reject the outstanding map before resolving device.lost.
          require(mode === "loss-photo" && /metadata transfer failed/i.test(error.message) &&
            error.cause?.name === "AbortError", "Unexpected device error: " + error);
        }
        if (mode === "loss-picking") require(held, "Missed mask read");
        if (mode === "loss-photo" || mode === "loss-bake") require(report.lostDuring, "Missed fault injection");
        if (loss) {
          const save = localStorage.getItem(autosave);
          if (mode === "loss-photo" || mode === "loss-quota") require(save === priorSave, "Failed session overwrote a save");
          else {
            require(save && save !== priorSave, "Missing autosave on " + mode);
            if (held) require(atob(save).includes("\nspeed=2\n"), "Lost the last key before device loss");
            report.saved = atob(save).length;
          }
        }
        const link = status.querySelector('a[href*="backend=webgl2"]');
        require(link, "Missing fallback link");
        report.restart = link.getAttribute("href");
        const params = new URLSearchParams(report.restart);
        if (report.saved) require(params.has("continue") && !params.has("seed"), "Recovery link discards the autosave");
        if (mode === "loss-picking") localStorage.setItem("recovery-test", report.restart);
        if (mode === "loss-quota") require(!params.has("continue") && !params.has("seed") &&
          /autosave failed/i.test(status.textContent), "Storage failure needs a warning and a safe menu link");
        require(!window.roadfolk && !report.contexts.includes("webgl2"), "Unsafe recovery");
        report.failure = error.message;
        finish("completed", report);
      } else if (error || !output.dataset.status) fail(error ?? Error("Closed early"));
    },
  });
}
run().catch(fail);
