import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync,
  readdirSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const tools = fileURLToPath(new URL('../', import.meta.url));
function fixture(t) {
  const base = mkdtempSync(join(tmpdir(), 'roadfolk capture '));
  t.after(() => rmSync(base, {recursive: true, force: true}));
  const root = join(base, 'repo');
  const put = (path, text) => {
    mkdirSync(dirname(path), {recursive: true});
    writeFileSync(path, text);
    return path;
  };
  const game = put(join(root, 'bin/game'), `#!/usr/bin/env node
const fs = require('node:fs');
const args = process.argv.slice(2);
const {XDG_CACHE_HOME: xdg, MESA_SHADER_CACHE_DIR: mesa, LOG} = process.env;
const tune = args.includes('--tune') && fs.readFileSync(args[args.indexOf('--tune')+1], 'utf8');
fs.appendFileSync(LOG, JSON.stringify({cwd:process.cwd(), args, xdg, mesa, tune})+'\\n');
if (args.includes('--screenshot')) fs.writeFileSync(args[args.indexOf('--screenshot')+1], 'png');
`);
  chmodSync(game, 0o755);
  const env = {...process.env, CI: '', ROADFOLK_BIN: 'bin/game', XDG_CACHE_HOME: join(base, 'cache'), LOG: join(base, 'records')};
  delete env.MESA_SHADER_CACHE_DIR;
  const run = (tool, args, dir = root) => {
    put(env.LOG, '');
    const result = spawnSync('blood', ['run', '--release', '--', dir, 'blood', tool, base, ...args],
      {cwd: join(tools, 'builder'), env, encoding: 'utf8'});
    assert.equal(result.status, 0, result.stderr);
    return readFileSync(env.LOG, 'utf8').trim().split('\n').map(line => JSON.parse(line));
  };
  return {base, root, env, run, game, put};
}

test('capture preserves argv, resolves aliases and shares only matching game bytes', t => {
  const {base, root, env, run, game, put} = fixture(t);
  const args = ['--seed', '7', '--screenshot', 'shot name.png'];
  const [first] = run('--capture', args);
  assert.deepEqual(first.args, args);
  assert.equal(first.cwd, root);
  assert.equal(first.mesa, env.XDG_CACHE_HOME);
  assert.ok(first.xdg.startsWith(join(root, 'target/capture-cache/')));
  env.ROADFOLK_BIN = join(base, 'alias');
  symlinkSync(game, env.ROADFOLK_BIN);
  env.MESA_SHADER_CACHE_DIR = '/explicit';
  const [linked] = run('--capture', []);
  assert.equal(linked.xdg, first.xdg);
  assert.equal(linked.mesa, '/explicit');
  execFileSync('git', ['init', '-q', root]);
  const [original] = run('--capture', []);
  const shared = dirname(original.xdg);
  assert.ok(shared.startsWith(join(env.XDG_CACHE_HOME, 'roadfolk/bakes/')));
  const other = join(base, 'other');
  put(join(other, '.git'), `gitdir: ${root}/.git\n`);
  assert.equal(run('--capture', [], other)[0].xdg, original.xdg);
  put(game, readFileSync(game, 'utf8') + '// different\n');
  assert.notEqual(run('--capture', [])[0].xdg, original.xdg);
  for (let i = 0; i < 10; i++) {
    const dir = join(shared, String(i).padStart(64, '0'));
    put(join(dir, 'slot'), '');
    utimesSync(dir, i + 1, i + 1);
  }
  mkdirSync(join(shared, 'notes'));
  run('--capture', []);
  assert.equal(readdirSync(shared).length, 9); // eight bakes and the unrelated directory
  assert.ok(existsSync(join(shared, 'notes')));
  env.CI = 'true';
  assert.equal(run('--capture', [])[0].xdg, first.xdg);
});

test('walk scenarios preserve the plain environment and use the cache only for --full', t => {
  const {root, env, put} = fixture(t);
  const script = join(root, 'tools/test-walk.sh');
  mkdirSync(dirname(script));
  copyFileSync(join(tools, 'test-walk.sh'), script);
  const shim = put(join(root, 'tools/capture'), `#!/bin/sh
root=$(pwd -P)
cd "${tools}builder"
exec blood run --release -- "$root" blood --capture "$root" "$@"
`);
  chmodSync(shim, 0o755);
  for (const [options, expected] of [[[], 3], [['--scenario', 'portal'], 1], [['--full', 'shots'], 3]]) {
    put(env.LOG, '');
    execFileSync(script, options, {env});
    const rows = readFileSync(env.LOG, 'utf8').trim().split('\n').map(line => JSON.parse(line));
    assert.equal(rows.length, expected);
    for (const [i, row] of rows.entries()) {
      const stage = expected === 1 ? 'portal' : ['settlement', 'dig', 'portal'][i];
      assert.deepEqual(row.args, [`--${stage === 'settlement' ? 'walk' : stage}-test`, '--seed', '7',
        ...(options[0] === '--full' ? ['--screenshot', `shots/${stage}.png`] : [])]);
      if (options[0] === '--full') assert.equal(row.mesa, env.XDG_CACHE_HOME);
      else assert.equal(row.xdg, env.XDG_CACHE_HOME);
    }
  }
  assert.equal(spawnSync(script, ['--scenario', 'typo'], {env}).status, 2);
});

test('selected groups are unique; variants reuse normalized knobs but preserve labels and duplicate stems', t => {
  const {base, root, env, run, put} = fixture(t);
  const selected = run('--shots', ['capture', 'selected', '--only', 'nature', 'demo', 'demo']);
  assert.equal(selected.length, 2);
  assert.deepEqual(readdirSync(join(base, 'selected')).sort(), ['demo.png', 'nature.png']);
  put(join(root, 'assets/tune.txt'), 'x = 1\n');
  const files = [put(join(base, 'one/same.txt'), '# first\n'), put(join(base, 'alias.txt'), '# second\nx=1.0'),
    put(join(base, 'two/same.txt'), '# third\nx=2')];
  env.FFMPEG = put(join(base, 'ffmpeg'), `#!/usr/bin/env node
require('node:fs').writeFileSync(process.argv.at(-1), JSON.stringify(process.argv.slice(2)));
`);
  chmodSync(env.FFMPEG, 0o755);
  const shots = run('--variants', [...files, '--view', '?seed=7&tune=ignore', '--out', 'result', '--jobs', '1']);
  assert.deepEqual(shots.map(row => row.tune), ['x = 1.0\n', 'x = 2.0\n']);
  assert.deepEqual(shots[0].args.slice(0, 3), ['--seed', '7', '--size']);
  const argv = JSON.parse(readFileSync(join(base, 'result')));
  assert.equal(argv.filter(v => v === '-i').length, 3);
  for (const label of ['first', 'second', 'third']) assert.ok(argv[argv.indexOf('-filter_complex') + 1].includes(label));
  for (const name of ['same', 'same-2', 'alias']) assert.ok(existsSync(join(root, 'target/variant-shots/shots', name + '.png')));
});
