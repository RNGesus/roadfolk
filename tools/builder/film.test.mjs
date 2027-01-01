import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const builder = fileURLToPath(new URL('.', import.meta.url));

// A stand-in game that writes three frames, and a stand-in encoder that keeps its arguments.
function fixture(t) {
  const base = mkdtempSync(join(tmpdir(), 'roadfolk film '));
  t.after(() => rmSync(base, {recursive: true, force: true}));
  const root = join(base, 'repo');
  const bin = join(base, 'bin');
  mkdirSync(root);
  mkdirSync(bin);
  const script = (name, body) => {
    writeFileSync(join(bin, name), `#!${process.execPath}\nconst fs = require('node:fs');\n${body}`);
    chmodSync(join(bin, name), 0o755);
    return join(bin, name);
  };
  // CI: 'true' keeps shared bakes off. Blood's own cache stays where it is, outside the folders under test.
  const env = {...process.env, CI: 'true', LOG: join(base, 'log'),
    ROADFOLK_BIN: script('game', `
const args = process.argv.slice(2);
fs.appendFileSync(process.env.LOG, JSON.stringify(args) + '\\n');
if (process.env.GAME_FAILS) { console.error('bad option'); process.exit(2); }
const dir = args[args.indexOf('--film') + 1];
fs.mkdirSync(dir, {recursive: true});
for (let i = 1; i <= 3; i++) fs.writeFileSync(dir + '/frame-00000' + i + '.png', 'png');
fs.writeFileSync(dir + '/film.json', JSON.stringify({fps: 20, width: 640, height: 400, fov: 40, checksum: 'x',
  frames: [1, 2, 3].map(frame => ({frame, step: 3 * (frame - 1), tick: 9, eye: [1, 2, 3], aim: [0, 0, 0]}))}));
`),
    FFMPEG: script('encoder', `
if (process.argv[2] === '-version') process.exit(0);
fs.writeFileSync(process.argv.at(-1), JSON.stringify(process.argv.slice(2)));
if (process.env.ENCODER_FAILS) process.exit(1);
`)};
  const run = (args, more = {}) => {
    writeFileSync(env.LOG, '');
    const result = spawnSync('blood', ['run', '--release', '--', root, 'blood', '--film', base, ...args],
      {cwd: builder, env: {...env, ...more}, encoding: 'utf8'});
    const games = readFileSync(env.LOG, 'utf8').trim().split('\n').filter(Boolean).map(line => JSON.parse(line));
    return {...result, games};
  };
  const scratch = () => existsSync(join(root, 'target/film')) ? readdirSync(join(root, 'target/film')) : [];
  return {base, run, scratch};
}

test('one game run becomes a film of exactly its frames, and the PNGs go', t => {
  const {base, run, scratch} = fixture(t);
  const result = run(['--out', 'clips/a b.mp4', '--shot', 'my.shot', '--seed', '9', '--angle', '-20', '--tune', 'look.txt']);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.games.length, 1);
  assert.deepEqual(result.games[0].slice(2), ['--shot', join(base, 'my.shot'), '--seed', '9', '--angle', '-20', '--tune', join(base, 'look.txt')]);
  assert.deepEqual(readdirSync(join(base, 'clips')), ['a b.mp4']);
  const argv = JSON.parse(readFileSync(join(base, 'clips/a b.mp4'), 'utf8'));
  assert.equal(argv[argv.indexOf('-framerate') + 1], '20');
  assert.equal(argv[argv.indexOf('-frames:v') + 1], '3');
  assert.deepEqual(scratch(), []);
});

test('without FFmpeg a film stops before the game runs, and frames alone still work', t => {
  const {base, run} = fixture(t);
  const missing = {FFMPEG: join(base, 'nowhere/ffmpeg')};
  const refused = run(['--out', 'a.mp4'], missing);
  assert.equal(refused.status, 2);
  assert.match(refused.stderr, /FFmpeg is not available.*FFMPEG.*--frames DIR without --out/);
  assert.deepEqual(refused.games, []);
  const frames = run(['--frames', 'png'], missing);
  assert.equal(frames.status, 0, frames.stderr);
  assert.deepEqual(readdirSync(join(base, 'png')).length, 4);
});

test('failures leave an older film alone, and recorded frames within reach', t => {
  const {base, run, scratch} = fixture(t);
  const out = join(base, 'a.mp4');
  writeFileSync(out, 'older');
  const game = run(['--out', 'a.mp4'], {GAME_FAILS: '1'});
  assert.equal(game.status, 2);
  assert.match(game.stderr, /bad option/);
  assert.deepEqual(scratch(), []);
  const encoder = run(['--out', 'a.mp4'], {ENCODER_FAILS: '1'});
  assert.equal(encoder.status, 2);
  assert.match(encoder.stderr, /recorded frames are still in .*target\/film\//);
  assert.equal(scratch().length, 1);
  assert.deepEqual(readdirSync(base).filter(name => name.includes('film-')), []);
  assert.equal(readFileSync(out, 'utf8'), 'older');
  const both = run(['--out', 'a.mp4', '--frames', 'kept']);
  assert.equal(both.status, 0, both.stderr);
  assert.equal(readdirSync(join(base, 'kept')).length, 4);
  assert.notEqual(readFileSync(out, 'utf8'), 'older');
});

test('encoding touches nothing but the film, whatever is there already', t => {
  const {base, run} = fixture(t);
  const save = join(base, 'slot3.sav');
  writeFileSync(save, 'a game');
  for (const name of ['a.mp4', 'a.mp4.part', 'film.mp4']) symlinkSync(save, join(base, name));
  const before = readdirSync(base).sort();
  const result = run(['--out', 'a.mp4']);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(save, 'utf8'), 'a game');
  assert.match(readFileSync(join(base, 'a.mp4'), 'utf8'), /frame-%06d/);
  assert.deepEqual(readdirSync(base).sort(), [...new Set([...before, 'log'])].sort());
  mkdirSync(join(base, 'b.mp4'));
  const blocked = run(['--out', 'b.mp4', '--frames', 'kept']);
  assert.equal(blocked.status, 2);
  assert.deepEqual(readdirSync(base).sort(), [...new Set([...before, 'log', 'b.mp4', 'kept'])].sort());
});

test('options that make no sense are refused before anything runs', t => {
  const {run} = fixture(t);
  for (const args of [[], ['--seed', '7'], ['--out'], ['--out', 'a.gif'], ['--film', 'x', '--out', 'a.mp4'], ['--shot', '--out', 'a.mp4']]) {
    const result = run(args);
    assert.equal(result.status, 2, args.join(' '));
    assert.deepEqual(result.games, []);
  }
  const help = run(['--help']);
  assert.equal(help.status, 0);
  assert.match(help.stdout, /--frames DIR/);
});
