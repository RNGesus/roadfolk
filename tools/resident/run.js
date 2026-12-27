import {series} from './series.js';
import {assets, assetRoot, open, options, validateImports} from '../../web/host.js';
import {createPlatform, memoryAccess} from '../../web/rf_webgl2.js';
import {browserBridge} from '../../web/bridge.js';

const query = new URLSearchParams(location.search);
const scene = query.get('scene') ?? 'well';
const batch = {full: 1, well: 2, map: 0, far: 0, walk: 0}[scene];
const requested = query.get('path') ?? 'gl';
const diff = requested === 'diff';
const diagnostic = diff || query.has('diagnose');
const report = document.querySelector('#result');
const now = () => performance.now();
const nextFrame = () => new Promise(resolve => requestAnimationFrame(resolve));
const end = Symbol('batch complete');
const reference = [];
let failed;
function fail(error) {
  failed = error;
  report.textContent = String(error) + '\n' + (error.stack ?? '');
  report.dataset.status = 'failed';
}
function count(stats, name, bytes) {
  const item = stats[name] ??= {calls: 0, bytes: 0};
  item.calls++;
  item.bytes += bytes;
}

async function run(path, module, files, gpu, compare) {
  const result = {path, scene, diagnostic};
  const transfers = {};
  const canvas = document.createElement('canvas');
  if (!batch) document.body.prepend(canvas);
  const controller = new AbortController();
  let e, start, done, expected, label, shrink, padStart;
  const timing = diagnostic && !diff && batch ? {pad: 0, update: 0, read: 0, fence: 0, map: 0, copy: 0} : null;
  function fenceGL() {
    const old = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, old);
  }
  const mem = memoryAccess(() => e.memory);
  const platform = createPlatform(canvas, mem);
  const env = {...platform.env, ...browserBridge(canvas, mem, true, controller.signal),
    rf_web_storage_read: () => -1, rf_web_storage_write: () => 0, rf_web_storage_remove: () => 0,
    rf_experiment: () => ({gl: 0, hybrid: 1, resident: 2})[path], rf_batch: () => batch,
    rf_label(p, n, resize) {
      if (diff) label = mem.text(p, n);
      shrink = !!resize;
    },
    rf_shade(p, n) {
      if (diagnostic) count(transfers, 'shade', n);
      gpu.shade(mem.bytes(p, n));
    },
    rf_mark(stage, models) {
      if (stage >= 3) {
        if (timing && start) {
          if (stage === 3) padStart = now();
          else timing.pad += now() - padStart;
        }
        return;
      }
      if (stage === 0) {
        fenceGL(); // Drain the common Studio.follow mip generation before the batch.
        if (diagnostic) {
          result.beforeBatch = structuredClone(transfers);
          for (const key of Object.keys(transfers)) delete transfers[key];
        }
        expected = models;
        start = now();
        return;
      }
      result.models = models;
      if (stage === 1) {
        if (models !== expected || !models) throw Error(`Incomplete batch ${models}/${expected}`);
        if (!diagnostic) result.submittedMs = now() - start;
        throw end; // No more calls into this disposable Wasm instance.
      }
      done ??= now();
    },
    rf_reference(w, h, ids, n, rgba, size, surface, length) {
      if (diff) reference.push([label, w, h, mem.bytes(ids, n).slice(), mem.bytes(rgba, size).slice(), mem.bytes(surface, length).slice()]);
    },
    rf_pose(v, nv, i, ni, p, np, rgba, size, surface, length) {
      if (!gpu) throw Error('Unexpected WebGPU call');
      const mesh = {vertices: mem.bytes(v, nv * 40), indices: mem.bytes(i, ni * 4)};
      const params = mem.floats.subarray(p >>> 2, (p >>> 2) + np);
      if (diagnostic) {
        count(transfers, 'vertices', nv * 40);
        count(transfers, 'indices', ni * 4);
        count(transfers, 'job', 32);
        if (np) count(transfers, 'lighting', np * 4);
      }
      const pose = gpu.submit(mesh, params, shrink);
      if (path === 'resident') return;
      // JSPI suspends the only caller. Neither frame events nor allocations can re-enter Wasm.
      if (diagnostic) count(transfers, 'mapped', pose.size);
      const inspect = diff ? (...args) => compare(label, pose, ...args) : null;
      return gpu.collect(pose, mem.bytes(rgba, size), mem.bytes(surface, length), inspect, timing);
    },
  };
  if (diagnostic) {
    result.transfers = transfers;
    for (const [name, bytes] of Object.entries({
      rf_target_read_raw: a => a[3] * a[4] * 4, rf_texture_update: a => a[6],
      rf_vertices_create: a => a[1] * a[3], rf_indices_create: a => a[1] * (a[2] ? 4 : 2),
    })) {
      env[name] = (...args) => {
        count(transfers, name, bytes(args));
        const t = timing && start && now();
        const ok = platform.env[name](...args);
        if (t && name === 'rf_texture_update') timing.update += now() - t;
        if (t && name === 'rf_target_read_raw') timing.read += now() - t;
        return ok;
      };
    }
  }
  validateImports(module, env);
  if (path === 'hybrid') env.rf_pose = new WebAssembly.Suspending(env.rf_pose);
  e = (await WebAssembly.instantiate(module, {env})).exports;
  const {argv} = options(batch ? '?demo&seed=7&map-size=128' :
    `?demo&seed=7&warmup=12000&zoom=${scene === 'far' ? 0.5 : 2.8}${scene === 'walk' ? '&walk' : ''}`);
  const id = open(e, files, argv, 1280, 720, 1, platform);
  const gl = canvas.getContext('webgl2');
  const debug = gl.getExtension('WEBGL_debug_renderer_info');
  result.renderer = debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL);
  if (!result.renderer || /software|swiftshader|llvmpipe|softpipe|swrast/i.test(result.renderer)) throw Error('Unverified GL: ' + result.renderer);
  const frame = path === 'hybrid' ? WebAssembly.promising(e.roadfolk_frame) : e.roadfolk_frame;
  const gaps = [], loading = [];
  let last, previous;
  try {
    while (true) {
      await nextFrame();
      if (failed) throw failed;
      if (now() > 90000) throw Error('Timed out waiting for bake');
      const ok = await frame(id, env.rf_now_ns());
      if (ok !== 1) throw Error(platform.error || 'frame failed');
      const t = now();
      result.firstMs ??= t;
      if (previous && (!done || previous < done)) loading.push(t - previous);
      previous = t;
      if (!done || batch || t < done + 3000) continue;
      if (last) gaps.push(t - last);
      last = t;
      if (gaps.length === 300) break;
    }
    const state = window.roadfolk.state();
    const walking = state.mode === 'walk';
    if (state.mode !== (scene === 'walk' ? 'walk' : 'map')) throw Error('Wrong camera mode');
    result.zoom = state.camera?.zoom;
    loading.sort((a, b) => a - b);
    result.loadFrames = loading.length + 1;
    result.loadP95 = loading[Math.ceil(loading.length * 0.95) - 1];
    result.loadMax = loading.at(-1);
    gaps.sort((a, b) => a - b);
    Object.assign(result, {doneMs: done, walking, p50: gaps[149], p95: gaps[284], p99: gaps[296],
      over25: gaps.filter(n => n > 25).length, fps: 300000 / gaps.reduce((a, b) => a + b)});
  } catch (error) {
    if (error !== end) throw error;
    if (gpu) await gpu.device.queue.onSubmittedWorkDone();
    if (diagnostic && path === 'hybrid' && transfers.mapped.calls !== transfers.vertices.calls) throw Error('Missing pose');
    if (path !== 'resident') {
      // Force GL completion, not just command submission. This extra fence pixel isn't a sprite.
      const t = timing && now();
      fenceGL();
      if (timing) timing.endGL = now() - t;
    }
    if (!diagnostic) result.batchMs = now() - start;
    if (timing) result.diagnosticMs = timing;
  }
  if (failed) throw failed;
  if (gl.isContextLost() || gl.getError()) throw Error('GL error');
  controller.abort();
  platform.env.rf_close();
  return result;
}

async function main() {
  if (query.has('series') && !query.has('step')) return series(query);
  // Even a brief background pause invalidates a navigation's startup and frame gaps.
  const hidden = () => { if (document.hidden) fail(Error('Benchmark tab was hidden')); };
  if (document.hidden) throw Error('Benchmark tab started hidden');
  document.addEventListener('visibilitychange', hidden);
  if (!Number.isInteger(batch) || !['gl','hybrid','resident','diff'].includes(requested) ||
      (!batch && (diff || requested === 'resident'))) throw Error('Invalid scene/path');
  const load = async url => {
    const response = await fetch(url);
    if (!response.ok) throw Error(`Missing ${url}`);
    return new Uint8Array(await response.arrayBuffer());
  };
  const inputs = Promise.all([
    load('../../target/resident/experiment.wasm').then(bytes => WebAssembly.compile(bytes)),
    Promise.all(assets.map(async name => [name, await load(new URL(name, assetRoot))])),
  ]);
  let path = requested, gpu, fallback, adapter;
  if (path !== 'gl') {
    try {
      const a = await navigator.gpu?.requestAdapter();
      if (a) adapter = [a.info.vendor, a.info.architecture, a.info.isFallbackAdapter];
      if (!a || !a.info.vendor || a.info.isFallbackAdapter !== false) throw Error('No verified hardware adapter');
      const bridge = path !== 'resident';
      if (bridge && (!WebAssembly.Suspending || !WebAssembly.promising)) throw Error('No JSPI');
      gpu = await (await import('./gpu.js')).prepare(a, fail, {bridge, compare: diff});
    } catch (error) {
      if (diff || query.has('series')) throw error;
      fallback = String(error);
      path = 'gl';
    }
  }
  const [module, files] = await inputs;
  let result;
  if (diff) {
    const {comparison} = await import('./diff.js');
    const gl = await run('gl', module, files);
    const {compare, summary} = comparison(reference);
    const hybrid = await run('hybrid', module, files, gpu, compare);
    const {checkTags} = await import('./tags.js');
    result = {gl, hybrid, ...await summary(gpu), tagSamples: await checkTags(gpu)};
  } else result = await run(path, module, files, gpu);
  if (failed) throw failed;
  if (gpu) {
    const error = await gpu.device.popErrorScope();
    gpu.device.destroy();
    if (error) throw Error(error.message);
  }
  // A blocking GL batch may have queued a visibility event. Yield outside the timer.
  if (batch) await nextFrame();
  document.removeEventListener('visibilitychange', hidden);
  if (failed) throw failed;
  result = {...result, adapter, fallback, browser: navigator.userAgent};
  if (query.has('series')) {
    result = series(query, result);
    if (!result) return;
  }
  report.textContent = JSON.stringify(result, null, 2);
  report.dataset.status = fallback ? 'fallback' : 'completed';
}
main().catch(fail);
