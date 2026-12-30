// Installed before the packaged index loads, only in run.mjs's private session.
// Use the real host, event listeners, storage, recovery anchor and page navigation.
(() => {
  if (location.hostname !== "127.0.0.1" || location.pathname !== "/target/web/") return;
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
    for (const end = performance.now() + 30000; !ready();) {
      check(!hidden && !unexpected && performance.now() < end, unexpected || "Hidden or timed out: " + status()?.textContent);
      await new Promise(resolve => requestAnimationFrame(resolve));
    }
  }

  for (const proto of [HTMLCanvasElement.prototype, globalThis.OffscreenCanvas?.prototype]) {
    if (!proto) continue;
    const get = proto.getContext;
    proto.getContext = function(name, ...args) {
      report.contexts.push(name);
      const context = get.call(this, name, ...args);
      if (name === "webgl2" && context) {
        const ext = context.getExtension("WEBGL_debug_renderer_info");
        const renderer = ext && context.getParameter(ext.UNMASKED_RENDERER_WEBGL);
        report.driver = { text: renderer, identified: !!renderer };
      }
      return context;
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
  // Chromium flags can disable an adapter while leaving the API present.
  // Simulate a browser with no WebGPU API before importing the real host.
  if (scenario === "disabled" || scenario.startsWith("fallback"))
    Object.defineProperty(navigator, "gpu", { value: undefined });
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

  window.checkPackaged = async (mode, backend) => {
    const { identity } = await import("/renderer-check/measure.js");
    if (mode === "disabled" || mode.startsWith("fallback")) check(!navigator.gpu, "WebGPU is still enabled");
    const startup = mode === "missing" || mode === "disabled";
    if (startup) {
      await until(link);
      if (mode === "missing") {
        await until(() => closed);
        check(closed === 1 && /wares.png returned HTTP 404/.test(status().textContent), "Late device not closed once");
        report.closed = closed;
      } else check(/unavailable|hardware adapter/i.test(status().textContent), "Unexpected startup failure");
      const requested = new URLSearchParams(location.search);
      requested.set("backend", "webgl2");
      check(link().search === "?" + requested, "Startup retry changed launch");
    } else {
      await until(() => window.roadfolk?.state() || link());
      const state = window.roadfolk?.state();
      const canvas = document.querySelector("canvas");
      check(state && canvas.dataset.backend === backend, "Unexpected renderer or game start: " + status().textContent);
      check(!!canvas.dataset.fallback === mode.startsWith("fallback"), "Unexpected fallback");
      const { mode: view, panel, seed, speed, tick } = state;
      report.state = { view, panel, seed, speed, tick };
      if (mode === "quota-return" || mode === "trap-return") {
        check(view === "menu" && panel === (mode === "trap-return" ? "load" : "main"), "Expected recovery menu");
      } else {
        check(view === "map" && seed === "7" && speed === (mode === "loss-return" ? 2 : 1), "Wrong game or last input");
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
        if (mode === "loss") {
          check(saved && saved !== previous && atob(saved).includes("\nspeed=2\n"), "Missing final input in autosave");
        } else {
          check(previous && saved === previous, "Earlier slot lost");
          check(status().textContent.includes(mode === "quota" ? "Autosave failed" : "test render trap"), "Wrong failure");
        }
        const target = mode === "loss" ? "&continue=" : mode === "trap" ? "&menu=load" : "";
        check(!window.roadfolk && link().search === "?backend=webgl2&agent=" + target, "Unsafe recovery link");
      }
    }
    if (link()) report.link = link().search;
    check(!hidden && !unexpected, unexpected || "Hidden page");
    check(JSON.stringify(report.contexts) === JSON.stringify(startup ? [] : [backend]), "Unexpected canvas context");
    check(report.devices === Number(backend === "webgpu" && mode !== "disabled"), "Unexpected device count");
    if (mode !== "disabled") identity({ backend, bakeDriver: report.driver }, backend);
    return { ...report, mode, backend };
  };
})();
