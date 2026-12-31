import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const source = readFileSync(new URL("./bench-web.mjs", import.meta.url), "utf8");

function page(architecture = "gcn-5", backend = "webgpu", fallback = false) {
  let now, visibilityChange;
  const state = { mode: "walk", seed: "7", tick: 0, paused: false };
  const request = callback => callback(now);
  const window = {
    requestAnimationFrame: request, animation: function frame() { state.tick++; },
    roadfolk: { state: () => state },
  };
  class GPUAdapter {
    info = { vendor: "amd", architecture, isFallbackAdapter: fallback };
    async requestDevice() { return { lost: new Promise(() => {}) }; }
  }
  const contexts = [];
  class HTMLCanvasElement {
    dataset = { backend }; width = 1280; height = 720;
    getContext(name) { contexts.push(name); return {}; }
  }
  Object.assign(window, { GPUAdapter, HTMLCanvasElement });
  const canvas = new HTMLCanvasElement();
  const document = {
    getElementById: () => canvas,
    addEventListener(type, fn) { if (type === "visibilitychange") visibilityChange = fn; },
  };
  const performance = {
    now: () => now,
    getEntriesByType: () => [
      { name: "http://localhost/other/native.wasm" },
      { name: "http://localhost/native.wasm?v=7", duration: 42, encodedBodySize: 345, decodedBodySize: 890 },
    ],
  };
  runInNewContext(source, { window, location: { protocol: "http:" }, document, performance, URL });
  new GPUAdapter().requestDevice();
  canvas.getContext("webgpu");
  return {
    window, request, contexts, canvas,
    frame(time, callback = window.animation) { now = time; window.requestAnimationFrame(callback); },
    hide() { document.hidden = true; visibilityChange(); },
  };
}

test("only game frame completions contribute to early and later timings", () => {
  const p = page();
  // One unrelated animation callback between each pair of game frames.
  function sample(time, gaps) {
    p.frame(time);
    for (const gap of gaps) {
      p.frame(time + gap / 2, () => {});
      time += gap;
      p.frame(time);
    }
  }
  p.frame(50, () => {});
  p.frame(100);
  p.frame(5099);
  sample(5100, [600, ...Array(19).fill(500)]);
  assert.equal(p.window.roadfolkBenchmark, undefined);
  p.frame(60099);
  sample(60100, [520, ...Array(18).fill(480), 1100]);
  assert.equal(p.window.requestAnimationFrame, p.request);
  assert.deepEqual(JSON.parse(JSON.stringify(p.window.roadfolkBenchmark)), {
    mode: "walk", seed: "7", width: 1280, height: 720, renderer: "amd gcn-5",
    wasmMs: 42, encodedBytes: 345, decodedBytes: 890, firstFrameMs: 100,
    early: { frames: 20, elapsedMs: 10100, fps: 20000 / 10100, p95Ms: 500, fromTick: 3, toTick: 23 },
    later: { frames: 20, elapsedMs: 10260, fps: 20000 / 10260, p95Ms: 520, fromTick: 25, toTick: 45 },
  });
});

test("reject the wrong renderer and extra contexts without probing for one", () => {
  const wrong = page(undefined, "invalid");
  wrong.frame(100);
  assert.match(wrong.window.roadfolkBenchmark.error, /WebGPU/);
  const extra = page();
  extra.frame(100);
  assert.equal(extra.canvas.getContext("webgl2"), null);
  assert.match(extra.window.roadfolkBenchmark.error, /Unexpected canvas/);
  assert.deepEqual(extra.contexts, ["webgpu"]);
  assert.match(page(undefined, "webgpu", true).window.roadfolkBenchmark.error, /hardware acceleration/);
});

test("reject software rendering and restore the page's animation loop", () => {
  for (const renderer of ["ANGLE (Google, SwiftShader Device)", "llvmpipe", "softpipe", "Software Rasterizer", null]) {
    const p = page(renderer);
    p.frame(100);
    assert.match(p.window.roadfolkBenchmark.error, /hardware acceleration/);
    assert.equal(p.window.requestAnimationFrame, p.request);
  }
});

test("reject a stalled simulation or a hidden tab", () => {
  const stalled = page();
  stalled.frame(100);
  stalled.frame(5100);
  stalled.window.animation = function frame() {};
  stalled.frame(15100);
  assert.match(stalled.window.roadfolkBenchmark.error, /did not advance/);

  const hidden = page();
  hidden.frame(100);
  hidden.hide();
  assert.match(hidden.window.roadfolkBenchmark.error, /hidden/);
});
