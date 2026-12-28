import {packBuffers} from './readback.js';
import {series} from './series.js';
import {assets, assetRoot, open, options, validateImports} from '../../web/host.js';
import {createPlatform, memoryAccess} from '../../web/rf_webgl2.js';
import {browserBridge} from '../../web/bridge.js';

const query = new URLSearchParams(location.search);
const scene = query.get('scene') ?? 'well';
const batch = {full: 1, well: 2, castle: 3, map: 0, far: 0, walk: 0}[scene];
const requested = query.get('path') ?? 'gl';
const diff = requested === 'diff';
const visible = requested === 'visible';
const verify = query.has('verify');
const diagnostic = visible || diff || verify || query.has('diagnose');
const report = document.querySelector('#result');
const now = () => performance.now();
const nextFrame = () => new Promise(resolve => requestAnimationFrame(resolve));
const end = Symbol('batch complete');
const reference = [];
let failed, active;
function cancel() { fail(Error('Page closed')); }
function fail(error) {
  if (failed) return;
  failed = error;
  active?.stop();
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
  const piped = path === 'gpupipe';
  const suspending = path === 'hybrid' || (piped && batch);
  let reads = gpu?.reads, baseRead = false;
  const writes = [];
  let drawing = false, submitted = false;
  function accept(pose, inspect) {
    submitted = !batch && (!pose || pose.base);
    drawing = !pose;
    if (!pose) return;
    if (diagnostic) count(transfers, 'mapped', pose.size);
    gpu.map(pose, inspect);
  }
  const transfers = {};
  const canvas = document.createElement('canvas');
  if (!batch) document.body.prepend(canvas);
  const controller = new AbortController();
  let e, start, done, expected, label, shrink, padStart;
  const timing = diagnostic && !diff && batch ? {wait: 0, pad: 0, update: 0, read: 0, fence: 0, map: 0, copy: 0} : null;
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
    rf_yield_bake: () => Number(submitted),
    rf_frozen: () => Number(visible),
    rf_experiment: () => ({gl: 0, hybrid: 1, resident: 2, glpipe: 3, gpupipe: 4})[path], rf_batch: () => batch,
    rf_ready: () => Number(reads.ready()),
    async rf_wait_pose() {
      if (!piped) return; // batch PBO getBufferSubData itself blocks
      const t = timing && now();
      await reads.wait();
      if (timing) timing.wait += now() - t;
    },
    rf_collect(a, n, b, m) {
      const t = timing && now();
      reads.collect(mem.bytes(a, n), mem.bytes(b, m));
      if (timing) timing.copy += now() - t;
    },
    rf_label(p, n, resize) {
      if (path === 'glpipe') {
        // Start after setup (the mill also reads pixels). As on WebGPU, yield
        // after the base pair, not in the middle of a pose.
        baseRead = true;
        reads ??= packBuffers(gl, raw, () => {
          if (baseRead) submitted = !batch;
          baseRead = false;
        });
      }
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
      // Spread heavy bases over three frames. Splitting every tiny mesh
      // adds hundreds of otherwise unnecessary Studio refreshes.
      const pose = gpu.submit(mesh, params, shrink, piped && !batch && ni > 90000);
      if (path === 'resident') return;
      const key = label;
      const inspect = diff ? (...args) => compare(key, pose, ...args) : null;
      if (piped) {
        accept(pose, inspect);
        return;
      }
      // Only the serial control suspends on each transfer.
      if (diagnostic) count(transfers, 'mapped', pose.size);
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
        if (verify && start && name === 'rf_texture_update') {
          // Include destination, dimensions, length and mip flag, not the Wasm address.
          const [id, x, y, w, h, p, n, mip] = args;
          writes.push(new Uint32Array([id, x, y, w, h, n, mip]), mem.bytes(p, n).slice());
        }
        const t = timing && start && now();
        const ok = platform.env[name](...args);
        if (t && name === 'rf_texture_update') timing.update += now() - t;
        if (t && name === 'rf_target_read_raw') timing.read += now() - t;
        return ok;
      };
    }
  }
  const raw = env.rf_target_read_raw;
  if (path === 'glpipe') {
    env.rf_target_read_raw = (...args) => reads ? reads.read(...args) : raw(...args);
  }
  validateImports(module, env);
  if (piped && batch) env.rf_wait_pose = new WebAssembly.Suspending(env.rf_wait_pose);
  if (path === 'hybrid') env.rf_pose = new WebAssembly.Suspending(env.rf_pose);
  e = (await WebAssembly.instantiate(module, {env})).exports;
  const {argv} = options(batch ? '?demo&seed=7&map-size=128' :
    `?demo&seed=7&warmup=12000&zoom=${scene === 'far' ? 0.5 : 2.8}${scene === 'walk' ? '&walk' : ''}`);
  const id = open(e, files, argv, 1280, 720, 1, platform);
  const gl = canvas.getContext('webgl2');
  const debug = gl.getExtension('WEBGL_debug_renderer_info');
  result.renderer = debug && gl.getParameter(debug.UNMASKED_RENDERER_WEBGL);
  if (!result.renderer || /software|swiftshader|llvmpipe|softpipe|swrast/i.test(result.renderer)) throw Error('Unverified GL: ' + result.renderer);
  const frame = suspending ? WebAssembly.promising(e.roadfolk_frame) : e.roadfolk_frame;
  const gaps = [], loading = [];
  let last, previous;
  async function measure() {
    try {
      while (true) {
        await nextFrame();
        if (failed) throw failed;
        submitted = false;
        if (drawing) accept(gpu.advance());
        if (now() > (visible ? 180000 : 90000)) throw Error('Timed out waiting for bake');
        const ok = await frame(id, env.rf_now_ns());
        if (ok !== 1) throw Error(platform.error || 'frame failed');
        const t = now();
        result.firstMs ??= t;
        if (previous && (!done || previous < done)) loading.push(t - previous);
        previous = t;
        if (visible && done) {
          const pixels = new Uint8Array(1280*720*4);
          gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
          gl.readPixels(0, 0, 1280, 720, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
          const capture = new Uint8Array(pixels.length);
          const stride = 1280*4;
          for (let y = 0; y < 720; y++) capture.set(pixels.subarray(y*stride, (y+1)*stride), (719-y)*stride);
          result.pixels = capture;
          break;
        }
        if (!done || batch || t < done + 3000) continue;
        if (last) gaps.push(t - last);
        last = t;
        if (gaps.length === 300) break;
      }
      const state = window.roadfolk.state();
      const walking = state.mode === 'walk';
      if (state.mode !== (scene === 'walk' ? 'walk' : 'map')) throw Error('Wrong camera mode');
      result.zoom = state.camera?.zoom;
      if (visible) return;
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
      if (diagnostic && (piped || path === 'hybrid') && transfers.mapped.calls !== transfers.vertices.calls) throw Error('Missing pose');
      if (path !== 'resident') {
        // Force GL completion, not just command submission. This extra fence pixel isn't a sprite.
        const t = timing && now();
        fenceGL();
        if (timing) timing.endGL = now() - t;
      }
      if (!diagnostic) result.batchMs = now() - start;
      if (timing) result.diagnosticMs = timing;
    }
  }
  try {
    await measure();
    if (failed) throw failed;
    if (gl.isContextLost() || gl.getError()) throw Error('GL error');
    if (reads?.length || drawing) throw Error('Uncollected poses');
    if (verify) {
      const digest = await crypto.subtle.digest('SHA-256', await new Blob(writes).arrayBuffer());
      result.uploadHash = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('');
    }
    if (gpu && diagnostic) result.staging = {...reads.stats};
    return result;
  } finally {
    controller.abort();
    if (path === 'glpipe') reads?.cancel();
    platform.env.rf_close();
    canvas.remove();
  }
}

async function main() {
  if (query.has('series') && !query.has('step')) return series(query);
  addEventListener('pagehide', cancel, {once: true});
  if (verify && (!batch || !['gl','glpipe','gpupipe','hybrid'].includes(requested))) throw Error('Verify a sheet batch');
  // Even a brief background pause invalidates a navigation's startup and frame gaps.
  const hidden = () => { if (document.hidden) fail(Error('Benchmark tab was hidden')); };
  if (document.hidden) throw Error('Benchmark tab started hidden');
  document.addEventListener('visibilitychange', hidden);
  if (!Number.isInteger(batch) || !['gl','hybrid','resident','diff','gpupipe','glpipe','visible'].includes(requested) || (visible && batch) ||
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
  if (path !== 'gl' && path !== 'glpipe') {
    try {
      const a = await navigator.gpu?.requestAdapter();
      if (a) adapter = [a.info.vendor, a.info.architecture, a.info.isFallbackAdapter];
      if (!a || !a.info.vendor || a.info.isFallbackAdapter !== false) throw Error('No verified hardware adapter');
      const bridge = path !== 'resident';
      if ((path === 'hybrid' || (batch && bridge)) && (!WebAssembly.Suspending || !WebAssembly.promising)) throw Error('No JSPI');
      active = gpu = await (await import('./gpu.js')).prepare(a, fail, {bridge, compare: diff});
    } catch (error) {
      if (visible || diff || query.has('series')) throw error;
      fallback = String(error);
      path = 'gl';
    }
  }
  const [module, files] = await inputs;
  if (failed) {
    gpu?.stop();
    throw failed;
  }
  let result;
  if (diff) {
    const {comparison} = await import('./diff.js');
    const gl = await run('gl', module, files);
    const {compare, summary} = comparison(reference);
    const gpupipe = await run('gpupipe', module, files, gpu, compare);
    const {checkTags} = await import('./tags.js');
    result = {gl, gpupipe, ...await summary(gpu), tagSamples: await checkTags(gpu)};
  } else if (visible) {
    const {sceneDiff} = await import('./diff.js');
    const {pixels: a, ...gl} = await run('gl', module, files);
    const {pixels: control, ...glpipe} = await run('glpipe', module, files);
    const {pixels: b, ...gpupipe} = await run('gpupipe', module, files, gpu);
    result = {gl, glpipe, gpupipe, visible: sceneDiff(scene, a, b), control: sceneDiff(scene + ' PBO', a, control)};
  } else result = await run(path, module, files, gpu);
  if (failed) throw failed;
  if (gpu) {
    const error = await gpu.device.popErrorScope();
    if (error) throw Error(error.message);
    if (diagnostic) result.cells = gpu.cells;
    gpu.stop();
  }
  // A blocking GL batch may have queued a visibility event. Yield outside the timer.
  if (batch) await nextFrame();
  removeEventListener('pagehide', cancel);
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
