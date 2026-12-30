import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { test } from 'node:test';
import { trials } from '../webgpu/run.mjs';

test('measured medians omit warm-up, CSV retains it, and mixed runs are refused', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'roadfolk report '));
  t.after(() => rmSync(cwd, {recursive:true, force:true}));
  const pages = trials('first', 2, null).map(([run, page]) => ({...page, run, scene:'a,"map"',
    cache:'off', diagnostic:false, driver:page.backend, browser:'chrome', contexts:[page.backend],
    devices:Number(page.backend === 'webgpu'), inputs:'game', wasm:'module', hits:{models:0,figures:0},
    first:run ? run * (page.backend === 'webgpu' ? 3 : 2) : 999, firstFence:run + 5}));
  const report = rows => {
    writeFileSync(join(cwd, 'times.jsonl'), rows.map(row => JSON.stringify(row)).join('\n'));
    return spawnSync(resolve('tools/webgpu/report'), ['times.jsonl', '--csv', 'out.csv'], {cwd, encoding:'utf8'});
  };
  const result = report(pages);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /first first +3.00 +4.50 +\+50.0%/);
  const csv = readFileSync(join(cwd, 'out.csv'), 'utf8').trim().split('\n');
  assert.equal(csv.length, 7);
  assert.match(csv[1], /^0,first,"a,""map""",/);
  assert.notEqual(report(pages.slice(0,-1)).status, 0);
  for (const edit of [{inputs:'new'}, {wasm:'new'}, {diagnostic:true}, {driver:'new'}, {devices:2}, {contexts:['webgpu','webgl2']}]) {
    assert.notEqual(report([...pages.slice(0,-1), {...pages.at(-1), ...edit}]).status, 0);
  }
});
