import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { main as live, benchmark } from './bench.mjs';
import { main as webgpu, LOCK_PATH, acquireSessionLock } from './webgpu/run.mjs';

test('both browser runners keep the same exclusive session lock through failure and cleanup', async t => {
  const root = mkdtempSync(join(tmpdir(), 'roadfolk-lock-'));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const lockPath = join(root, 'lock');
  const web = join(root, 'target/web');
  mkdirSync(web, {recursive:true});
  writeFileSync(join(web, 'build.json'), '{"ok":true,"id":"fixture"}');
  assert.equal(LOCK_PATH, '/tmp/roadfolk-browser-perf.lock');
  const probe = () => spawnSync('flock', ['-n', lockPath, 'true']).status;
  const release = acquireSessionLock(lockPath);
  assert.equal(probe(), 1);
  release();
  for (const fail of [true, false]) {
    let entered = 0;
    const run = async (origin, _runs, _path, build) => {
      assert.equal(probe(), 1);
      if (build) assert.equal(build.id, 'fixture');
      assert.match(origin, /^http:\/\/127\.0\.0\.1:/);
      entered++;
      if (fail) throw Error('browser failed');
    };
    for (const invoke of [() => live(['--runs','1'], {root, lockPath, run}),
      () => webgpu(['catalogue','--runs','1','--output',root], {lockPath, bench:run})]) {
      if (fail) await assert.rejects(invoke, /browser failed/);
      else await invoke();
      assert.equal(probe(), 0);
    }
    assert.equal(entered, 2);
  }
});

test('Live timing alternates scene order and closes its browser if a rebuild invalidates timing', async t => {
  const dir = mkdtempSync(join(tmpdir(), 'roadfolk-bench-'));
  t.after(() => rmSync(dir, {recursive:true, force:true}));
  const file = join(dir, 'build.json');
  const build = {id:'one'};
  writeFileSync(file, JSON.stringify(build));
  const order = [];
  const sink = {write() {}};
  let closed = 0;
  const run = () => benchmark('http://127.0.0.1:8000', 2, file, build, {
    stdout:sink, stderr:sink, browserFactory:() => async (command, url) => {
      if (command === 'open' && url.startsWith('http:')) order.push(url.includes('walk') ? 'walk' : 'map');
      if (command === 'close') closed++;
      if (command === 'eval') return {result:{mode:order.at(-1), renderer:'test gpu', seed:'7', width:1280, height:720,
        wasmMs:1, firstFrameMs:2, early:{fps:3}, later:{fps:4}}};
    },
  });
  await run();
  assert.deepEqual(order, ['map','walk','walk','map']);
  writeFileSync(file, '{"id":"two"}');
  await assert.rejects(run, /build changed/);
  assert.equal(closed, 2);
});
