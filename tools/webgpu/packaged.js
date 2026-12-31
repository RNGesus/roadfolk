// Installed before the packaged index loads, only in run.mjs's private session.
// Use the real host, event listeners, storage, recovery anchor and navigation.
(() => {
  if (location.hostname !== "127.0.0.1" ||
      !["/target/web/", "/target/web/saves.html"].includes(location.pathname)) return;
  const scenario = location.hash.slice(1);
  const slot = "roadfolk/autosave.sav";
  const previous = localStorage.getItem(slot);
  const report = { contexts: [], devices: 0 };
  let device, closed = 0, hidden = document.hidden, unexpected;
  const status = () => document.querySelector("#status");
  const link = () => status()?.querySelector("a");
  document.addEventListener("visibilitychange", () => { hidden ||= document.hidden; });
  addEventListener("error", event => { unexpected = event.message; });
  addEventListener("unhandledrejection", event => { unexpected = String(event.reason); });
  function check(ok, reason) { if (!ok) throw Error(reason); }
  async function until(ready) {
    for (const end = performance.now() + 30000; !await ready();) {
      check(!hidden && !unexpected && performance.now() < end, unexpected || "Hidden or timed out: " + status()?.textContent);
      await new Promise(resolve => requestAnimationFrame(resolve));
    }
  }

  // Open the previous schema before the game's first frame. Use its
  // original key ranges, including the two ends of each retained range.
  function cacheKeys(seed = false) {
    return new Promise((resolve, reject) => {
      const request = indexedDB.open("roadfolk-bakes", 1);
      request.onupgradeneeded = () => {
        const store = request.result.createObjectStore("sprites", { keyPath: "id" });
        store.createIndex("build", ["version", "id"]);
      };
      request.onerror = () => reject(request.error);
      request.onsuccess = () => {
        const db = request.result;
        const tx = db.transaction("sprites", seed ? "readwrite" : "readonly");
        const store = tx.objectStore("sprites");
        if (seed) {
          for (const id of [0, 95, 96, 735, 736, 831])
            store.put({ id, version: "previous", data: new Uint8Array(8) });
        }
        const keys = store.getAllKeys();
        tx.oncomplete = () => resolve(keys.result);
        tx.onabort = () => reject(tx.error);
        db.close();
      };
    });
  }
  const manual = localStorage.getItem("roadfolk/slot1.sav");
  if (scenario === "upgrade") localStorage.setItem("roadfolk/options.txt", btoa("scale=1"));
  const seeded = scenario === "upgrade" && cacheKeys(true);

  for (const proto of [HTMLCanvasElement.prototype, globalThis.OffscreenCanvas?.prototype]) {
    if (!proto) continue;
    const get = proto.getContext;
    proto.getContext = function(name, ...args) {
      report.contexts.push(name);
      check(name === "webgpu" && this === document.querySelector("#game"), "Forbidden canvas context " + name);
      return get.call(this, name, ...args);
    };
  }
  if (globalThis.GPUAdapter) {
    const request = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function(...args) {
      report.devices++;
      const info = this.info;
      report.driver = [info.vendor, info.architecture, info.device, info.description, info.isFallbackAdapter];
      device = await request.apply(this, args);
      if (scenario === "missing") {
        const destroy = device.destroy.bind(device);
        device.destroy = () => { closed++; destroy(); };
        // Guarantee that the asset error wins the race.
        await until(link);
      }
      return device;
    };
  }
  const exportPage = location.pathname.endsWith("/saves.html");
  if (exportPage || scenario.startsWith("disabled"))
    Object.defineProperty(navigator, "gpu", { value: undefined });
  if (scenario === "insecure") Object.defineProperty(window, "isSecureContext", { value: false });
  if (scenario === "missing") {
    const fetch = window.fetch;
    window.fetch = (url, opts) => new URL(url, location).pathname.endsWith("/assets/wares.png")
      ? Promise.resolve(new Response("", { status: 404 })) : fetch(url, opts);
  }
  if (scenario === "quota") {
    const write = Storage.prototype.setItem;
    Storage.prototype.setItem = function(key, value) {
      if (this === localStorage && key === slot) throw new DOMException("Test full storage", "QuotaExceededError");
      return write.call(this, key, value);
    };
  }

  window.checkPackaged = async mode => {
    const { identity } = await import("/renderer-check/measure.js");
    const unavailable = mode.startsWith("disabled") || mode === "insecure";
    const startup = mode === "missing" || unavailable;
    if (exportPage) {
      check(mode === "export" && !navigator.gpu, "Unexpected export page");
      await until(() => document.querySelector('a[download="slot1.sav"]'));
      check(!performance.getEntriesByType("resource").some(r => /native\.wasm|\/gpu\/|\/host\.js/.test(r.name)),
        "Save downloads depend on the game");
    } else if (startup) {
      await until(link);
      if (mode === "missing") {
        await until(() => closed);
        check(closed === 1 && /wares.png returned HTTP 404/.test(status().textContent), "Late device not closed once");
        report.closed = closed;
      } else {
        check(mode === "insecure" ? /HTTPS or localhost/.test(status().textContent) :
          !navigator.gpu && /WebGPU is unavailable/.test(status().textContent), "Unexpected startup failure");
      }
      const requested = new URLSearchParams(location.search);
      requested.delete("backend");
      check(link().search === "?" + requested, "Startup retry changed launch");
      check(localStorage.getItem(slot) === previous && !window.roadfolk, "Failed startup changed a game");
    } else {
      await until(() => window.roadfolk?.state() || link());
      const state = window.roadfolk?.state();
      check(state && document.querySelector("canvas").dataset.backend === "webgpu",
        "Unexpected renderer or game start: " + status().textContent);
      const { mode: view, panel, seed, speed, tick } = state;
      report.state = { view, panel, seed, speed, tick };
      if (mode === "quota-return" || mode === "trap-return" || mode === "menu" || mode === "upgrade") {
        check(view === "menu" && panel === (mode === "trap-return" ? "load" : "main"), "Expected recovery menu");
      } else if (mode === "old-save") {
        check(view === "map" && seed === "5" && tick >= 7100, "Old slot did not resume");
      } else {
        check(view === "map" && seed === "7" && speed === (mode === "loss-return" ? 2 : 1), "Wrong game or last input");
      }
      if (mode === "upgrade") {
        check((await seeded).includes(95), "Failed to seed old sprite cache");
        await until(async () => !(await cacheKeys()).includes(95));
        const keys = await cacheKeys();
        check(!keys.includes(0) && [96, 735, 736, 831].every(id => keys.includes(id)), "Unexpected cache cleanup");
        check(manual && localStorage.getItem("roadfolk/slot1.sav") === manual &&
          localStorage.getItem(slot) === previous && localStorage.getItem("roadfolk/options.txt") === btoa("scale=1"),
        "Upgrade changed player data");
      }
      if (["loss", "quota", "trap"].includes(mode)) {
        if (mode === "trap") {
          device.queue.submit = () => { throw new WebAssembly.RuntimeError("test render trap"); };
        } else {
          for (const type of ["keydown", "keyup"]) dispatchEvent(new KeyboardEvent(type, { code: "Equal", key: "=" }));
          device.destroy();
        }
        await until(link);
        const saved = localStorage.getItem(slot);
        check(location.search === "?agent=&menu=" + (mode === "quota" ? "main" : "load"),
          "Refresh would replay the launch");
        if (mode === "loss") {
          check(saved && saved !== previous && atob(saved).includes("\nspeed=2\n"), "Missing final input in autosave");
          check(/^\?agent=&continue=&recover=[a-f0-9]{64}$/.test(link().search), "Unsafe Continue");
        } else {
          check(previous && saved === previous, "Earlier slot lost");
          check(status().textContent.includes(mode === "quota" ? "Autosave failed" : "test render trap"), "Wrong failure");
          check(link().search === "?agent=&menu=" + (mode === "trap" ? "load" : "main"), "Unsafe menu");
        }
        check(!window.roadfolk, "Closed game still listening");
      }
    }
    if (link()) {
      check(document.querySelector("#saves")?.getClientRects().length, "No save download link");
      report.link = link().search;
    }
    check(!hidden && !unexpected, unexpected || "Hidden page");
    check(JSON.stringify(report.contexts) === JSON.stringify(startup || exportPage ? [] : ["webgpu"]), "Unexpected canvas context");
    check(report.devices === Number(!unavailable && !exportPage), "Unexpected device count");
    if (report.devices) identity({ backend: "webgpu", bakeDriver: report.driver });
    return { ...report, mode };
  };
})();
