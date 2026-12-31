import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { runInNewContext } from 'node:vm';
import { Builds, changedPaths, snapshot } from './web-dev.mjs';

test('watch inputs track changes to the host, manifests, sources and assets, not tests or live edits', t => {
  const root = mkdtempSync(join(tmpdir(), 'roadfolk-watch-'));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const put = file => {
    const path = join(root, file);
    mkdirSync(dirname(path), {recursive:true});
    writeFileSync(path, 'file');
  };
  const watched = ['package.lock','workspace.blood','package.blood','web/index.html','web/gpu/a.js',
    'pkg/test/a.c','apps/demo/main.blood','assets/icon.svg','assets/sub/tune.txt','web/test.js'];
  const ignored = ['assets/tune.txt','assets/tune.txt.tmp','apps/demo/tests.blood','apps/a_spec.blood',
    'pkg/a_tests.blood','web/probe.blood','web/test.mjs','web/.git/x','apps/target/x','tools/shots.sh'];
  for (const file of [...watched,...ignored]) put(file);
  symlinkSync('icon.svg', join(root,'assets/alias'));
  symlinkSync('missing', join(root,'assets/dangling'));
  symlinkSync('..', join(root,'assets/sub/loop'));
  const before = snapshot(root);
  assert.deepEqual([...before.keys()].sort(), [...watched, 'assets/alias'].sort());
  assert.deepEqual(changedPaths(before, snapshot(root)), []);
  utimesSync(join(root, 'assets/icon.svg'), 1, 1);
  rmSync(join(root, 'web'), {recursive:true});
  put('pkg/test/new.h');
  assert.deepEqual(changedPaths(before, snapshot(root)).sort(),
    ['assets/alias', 'assets/icon.svg', 'pkg/test/new.h', 'web/gpu/a.js', 'web/index.html', 'web/test.js']);
});

test('a failed upgrade waits for a source fix before serving', async t => {
  const root = mkdtempSync(join(tmpdir(), 'roadfolk-upgrade-'));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const builds = new Builds(root, true), modes = [];
  writeFileSync(join(builds.out, 'rf_webgl2.js'), 'retired');
  builds.publish = async mode => {
    modes.push(mode);
    if (modes.length === 1) {
      writeFileSync(join(root, 'package.blood'), 'fixed');
      throw Error('failed while the source was being fixed');
    }
  };
  assert.ok(await builds.prepare());
  assert.deepEqual(modes, ['full', 'full']);
  assert.equal(builds.state.ok, true);
});

test('a checkout and a static package can both live under /web/', async t => {
  const checkout = new URL('../web/', import.meta.url);
  const { assetRoot, source } = await import('../web/host.js');
  assert.equal(source, true);
  assert.equal(assetRoot.href, new URL('../', checkout).href);
  const root = mkdtempSync(join(tmpdir(), 'roadfolk-site-'));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const site = join(root, 'web');
  cpSync(checkout, site, {recursive:true, filter: path => !path.endsWith('.mjs')});
  writeFileSync(join(site, 'gpu-version.js'), 'export default "published";');
  const pkg = await import(pathToFileURL(join(site, 'host.js')));
  assert.equal(pkg.source, false);
  assert.equal(pkg.assetRoot.href, pathToFileURL(site + '/').href);
});

test('a successful dev build replaces a failed startup, never a live recovery screen', async () => {
  const html = readFileSync(new URL('../web/index.html', import.meta.url), 'utf8');
  const script = html.match(/<script type="module">([\s\S]*?)<\/script>/)[1]
    .replace('import("./host.js")', 'host');
  for (const live of [false, true]) {
    let id = null, reloads = 0, tick, observer;
    const status = {}, location = {search:'?seed=7&warmup=300', reload() { reloads++; }};
    const host = {assetRoot:'http://localhost/', source:false, launch(canvas, status, search, events) {
      observer = events;
      if (!live) {
        status.textContent = 'native.wasm returned HTTP 404';
        events.stop?.(Error(status.textContent), 'retry');
      }
    }};
    await runInNewContext('(async () => {' + script + '})()', {
      host, location, URL, history:{replaceState(_, __, href) { location.search = href; }},
      document:{getElementById: () => status, querySelector: () => ({})},
      fetch:async () => ({json:async () => ({watch:true, id})}),
      setTimeout:callback => { tick = callback; },
      console:{error:assert.fail},
    });
    await new Promise(resolve => setImmediate(resolve));
    if (live) {
      status.textContent = 'WebGPU device lost';
      observer.interrupted('?menu=load');
      assert.equal(location.search, '?menu=load');
    }
    id = 'first successful build';
    await tick?.();
    assert.equal(reloads, live ? 0 : 1);
  }
});
