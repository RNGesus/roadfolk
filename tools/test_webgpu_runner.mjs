import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { main, pixelTool, retryWait, trials, fingerprint } from './webgpu/run.mjs';

function directory(t) {
  const dir = mkdtempSync(join(tmpdir(), 'roadfolk-plan-'));
  t.after(() => rmSync(dir, {recursive:true, force:true}));
  return dir;
}

test('plan validates options and counts trials without starting a browser, build or lock', async t => {
  const out = join(directory(t), 'nested');
  const plan = async (suite, ...opts) => {
    let output = '', error = '';
    const status = await main([suite, '--plan', '--output', out, ...opts], {
      stdout:{write:s => output += s}, stderr:{write:s => error += s},
      acquireLock:assert.fail, startServer:assert.fail, bench:assert.fail, pixelTool:assert.fail,
    });
    assert.ok(!existsSync(out));
    if (status) {
      assert.equal(status, 2);
      assert.equal(output, '');
      assert.match(error, /--quick|unrecognized arguments: --expect-gl/);
      return null;
    }
    assert.equal(error, '');
    return Object.fromEntries(output.trim().split('\n').map(l => l.split(': ')).map(([k,v]) => [k, Number(v)]));
  };
  for (const [suite, normal, quick] of [
    ['all', {catalogue:5, clear:15, play:30}, {catalogue:3, clear:3, play:6}],
    ['play', {clear:15, play:30}, {clear:3, play:6}],
    ['catalogue', {catalogue:5}, {catalogue:3}], ['first', {first:5}, {first:3}],
  ]) {
    assert.deepEqual(await plan(suite), normal);
    assert.deepEqual(await plan(suite, '--quick'), quick);
  }
  assert.deepEqual(await plan('captures'), {capture:17});
  assert.deepEqual(await plan('verify', '--seams'), {catalogue:2, clear:1, play:2});
  assert.equal(await plan('first', '--expect-gl', 'old'), null);
  assert.deepEqual(await plan('all', '--quick', '--scenes', 'map', 'walk'), {catalogue:3, clear:6, play:12});
  assert.equal(await plan('play', '--quick', '--runs', '2'), null);
  for (const suite of ['diagnostics','captures','staged','motion','smoke','colours','verify','interrupt','sampling']) {
    assert.equal(await plan(suite, '--quick'), null);
  }
});

test('pixel builds are lazy; wait retries require the original tab', () => {
  for (const suite of ['all','diagnostics','first','play','catalogue','verify','smoke','colours','interrupt']) {
    assert.equal(pixelTool(suite, {build:assert.fail}), null);
  }
  for (const suite of ['captures','staged','sampling','motion']) {
    assert.equal(pixelTool(suite, {env:{PIXELS_BIN:'override'},build:assert.fail}), 'override');
    assert.equal(pixelTool(suite, {env:{},build:(...args) => args.join(' ')}), 'pngdiff.pixels.main pixels');
  }
  assert.ok(retryWait('timed out: Runtime.evaluate'));
  assert.ok(retryWait('{"code":"page_wedged","data":{"replaced":false}}'));
  for (const message of ['{"code":"page_wedged","data":{"replaced":true},"error":"timed out: Runtime.evaluate"}',
    '{"code":"page_wedged"}', 'The renderer crashed']) assert.ok(!retryWait(message));
});

test('WebGPU trials isolate cold and warm cache histories without a second renderer', () => {
  const scenes = ['map','walk'];
  const pages = trials('staged', 1, scenes).map(([,p]) => p);
  for (const scene of scenes) {
    assert.deepEqual(pages.splice(0,3), [{mode:'clear'}, ...['cold','warm'].map(cache => ({mode:'staged',scene,cache}))]);
  }
  const plan = trials('all', 4, scenes);
  assert.equal(pages.length, 0);
  for (let i=0; i<=4; i++) {
    const rows = plan.filter(([run]) => run === i).map(([,page]) => page);
    assert.equal(rows.length, 7);
    assert.ok(rows.every(row => !('diagnose' in row)));
    assert.deepEqual(rows[0], {mode:'catalogue'});
    for (let j=1; j<7; j+=3) {
      const [clear,cold,warm] = rows.slice(j,j+3);
      assert.deepEqual(clear, {mode:'clear'});
      assert.equal(cold.cache,'cold');
      assert.deepEqual(warm, {...cold,cache:'warm'});
    }
  }
  for (const suite of ["all", "captures", "staged", "interrupt", "verify", "sampling", "smoke", "motion"]) {
    assert.ok(trials(suite, 1, null).every(([, page]) => !Object.hasOwn(page, "backend")));
  }
});

test('fingerprint detects a replaced release and refuses a failed build', t => {
  const dir = directory(t);
  const put = (name, value) => writeFileSync(join(dir, name), value);
  put('build.json', '{"ok":true,"id":"one"}');
  put('native.wasm','original');
  const original = fingerprint(dir);
  put('native.wasm','changed');
  assert.notEqual(fingerprint(dir).wasm, original.wasm);
  put('build.json', '{"ok":false}');
  assert.throws(() => fingerprint(dir));
});
