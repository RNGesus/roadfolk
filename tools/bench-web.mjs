// Injected before host.js by bench-web.py. No instrumentation in the shipped game.
(() => {
  if (location.protocol !== "http:") return;
  const request = window.requestAnimationFrame;
  const intervals = [];
  let first, start, previous, tick, early, gl, renderer;

  function finish(result) {
    window.requestAnimationFrame = request;
    window.roadfolkBenchmark = result;
  }

  function observe(now) {
    if (first === undefined) {
      first = now;
      const canvas = document.getElementById("glcanvas");
      if (canvas.dataset.backend !== "webgl2" || canvas.dataset.fallback)
        throw new Error("The WebGL 2 benchmark requires ?backend=webgl2");
      gl = canvas.getContext("webgl2");
      if (!gl) throw new Error("No WebGL 2 context");
      const info = gl.getExtension("WEBGL_debug_renderer_info");
      renderer = info && gl.getParameter(info.UNMASKED_RENDERER_WEBGL);
      if (!renderer || /swiftshader|llvmpipe|softpipe|software rasterizer/i.test(renderer)) {
        throw new Error(`Check hardware acceleration (renderer: ${renderer})`);
      }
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

    if (gl.isContextLost()) throw new Error("Lost WebGL 2 context");
    const wasm = performance.getEntriesByType("resource").find(r => new URL(r.name).pathname === "/native.wasm");
    if (!wasm) throw new Error("No Roadfolk WASM resource timing");
    finish({
      mode: state.mode, seed: state.seed, width: gl.drawingBufferWidth, height: gl.drawingBufferHeight,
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
