// Injected before host.js by bench.mjs. No instrumentation in the shipped game.
(() => {
  if (location.protocol !== "http:") return;
  const request = window.requestAnimationFrame;
  const intervals = [];
  let first, start, previous, tick, early, canvas, renderer, devices = 0, contexts = 0;

  function finish(result) {
    if (window.roadfolkBenchmark) return;
    window.requestAnimationFrame = request;
    window.roadfolkBenchmark = result;
  }

  // Observe the game's own device instead of probing with another one.
  if (!window.GPUAdapter || document.hidden) return finish({ error: "Missing WebGPU or hidden tab" });
  const create = window.GPUAdapter.prototype.requestDevice;
  window.GPUAdapter.prototype.requestDevice = function(...args) {
    const info = this.info;
    renderer = info && [info.vendor, info.architecture, info.device, info.description].filter(Boolean).join(" ");
    if (++devices !== 1 || !info?.vendor || !info.architecture || info.isFallbackAdapter !== false ||
        /swiftshader|llvmpipe|softpipe|swrast|lavapipe|software|basic render/i.test(renderer)) {
      finish({ error: "Check hardware acceleration (renderer: " + renderer + ")" });
    }
    const result = create.apply(this, args);
    result.then(device => device.lost.then(() => finish({ error: "Lost WebGPU device" })),
      error => finish({ error: error.message }));
    return result;
  };
  for (const prototype of [window.HTMLCanvasElement.prototype, window.OffscreenCanvas?.prototype]) {
    if (!prototype) continue;
    const get = prototype.getContext;
    prototype.getContext = function(name, ...args) {
      if (++contexts !== 1 || name !== "webgpu" || this !== document.getElementById("game")) {
        finish({ error: "Unexpected canvas context " + name });
        return null;
      }
      return get.call(this, name, ...args);
    };
  }

  function observe(now) {
    if (first === undefined) {
      first = now;
      canvas = document.getElementById("game");
      if (canvas.dataset.backend !== "webgpu" || devices !== 1 || contexts !== 1)
        throw new Error("Expected one WebGPU device and canvas");
    }
    // Measure both the startup work (including model baking) and later play.
    if (now - first < (early ? 60000 : 5000)) return;
    if (start === undefined) {
      start = previous = now;
      tick = window.roadfolk.state().tick;
      return;
    }
    intervals.push(now - previous);
    previous = now;
    const elapsed = now - start;
    if (elapsed < 10000) return;

    const state = window.roadfolk.state();
    if (state.paused || state.tick <= tick) throw new Error("Simulation did not advance");
    const frames = intervals.length;
    const sample = {
      frames, elapsedMs: elapsed, fps: frames * 1000 / elapsed,
      p95Ms: intervals.sort((a, b) => a - b)[Math.ceil(frames * 0.95) - 1],
      fromTick: tick, toTick: state.tick,
    };
    if (!early) {
      early = sample;
      intervals.length = 0;
      start = undefined;
      return;
    }

    const wasm = performance.getEntriesByType("resource").find(r => new URL(r.name).pathname === "/native.wasm");
    if (!wasm) throw new Error("No Roadfolk WASM resource timing");
    finish({
      mode: state.mode, seed: state.seed, width: canvas.width, height: canvas.height,
      renderer,
      wasmMs: wasm.duration, encodedBytes: wasm.encodedBodySize, decodedBytes: wasm.decodedBodySize,
      firstFrameMs: first, early, later: sample,
    });
  }

  // host.js schedules frame(), which calls roadfolk_frame. Count returns
  // from that callback only, never unrelated animation callbacks or idle refreshes.
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && !window.roadfolkBenchmark) finish({ error: "Benchmark tab was hidden" });
  });
  window.requestAnimationFrame = function (callback) {
    if (callback.name !== "frame") return request.call(window, callback);
    return request.call(window, time => {
      callback(time);
      if (window.roadfolkBenchmark) return;
      try {
        observe(performance.now());
      } catch (error) {
        finish({ error: error.message });
      }
    });
  };
})();
