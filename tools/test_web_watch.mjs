import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { test } from 'node:test';
import { changedPaths, snapshot } from './web-dev.mjs';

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
