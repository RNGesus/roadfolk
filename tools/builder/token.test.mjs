// Only synthetic transcripts and a private database. Never consult the user's sessions.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { appendFileSync, chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync,
  readdirSync, renameSync, rmSync, statSync, unlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { test } from 'node:test';

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'roadfolk usage '));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const db = join(root, 'test.sqlite');
  const cache = join(root, 'xdg');
  const sql = source => execFileSync('sqlite3', ['-batch', '-init', '/dev/null', db], {input:source});
  const run = (...args) => JSON.parse(execFileSync(resolve('tools/token-report'), ['--json',
    '--pi-sessions', join(root, 'pi'), '--claude-projects', join(root, 'cl'), '--t3-db', db,
    '--project', 'roadfolk', ...args], {encoding:'utf8', env:{...process.env, XDG_CACHE_HOME:cache}}));
  function put(file, records) {
    const path = join(root, file);
    mkdirSync(dirname(path), {recursive:true});
    writeFileSync(path, records.map(r => JSON.stringify(r)).join('\n') + '\n');
    return path;
  }
  const entries = () => readdirSync(cache, {recursive:true}).map(name => join(cache,name)).filter(p => statSync(p).isFile());
  return {root, db, cache, sql, run, put, entries};
}

const schema = `CREATE TABLE projection_projects(project_id, title);
    CREATE TABLE orchestration_v2_projection_threads(thread_id, project_id, title, payload_json);
    CREATE TABLE orchestration_v2_projection_provider_threads(provider_thread_id, provider);
    CREATE TABLE orchestration_v2_projection_provider_turns(provider_thread_id, thread_id, started_at, payload_json);`;

test('T3 filters project, model and date; reads the live DB even with cached transcripts', t => {
  const {sql, run} = fixture(t);
  sql(`${schema}
    INSERT INTO projection_projects VALUES ('p','roadfolk'), ('q','other');
    INSERT INTO orchestration_v2_projection_threads VALUES
      ('t','p','Art round','{"modelSelection":{"model":"opus"}}'), ('z','q','Elsewhere','{}');
    INSERT INTO orchestration_v2_projection_provider_threads VALUES ('a','claudeAgent'), ('b','pi'), ('c','codex');
    INSERT INTO orchestration_v2_projection_provider_turns VALUES
      ('a','t','2026-12-01T10:00:00Z','{"turnTokenUsage":{"inputTokens":1000,"cachedInputTokens":900,"outputTokens":10}}'),
      ('a','t','2026-12-02T10:00:00Z','{"turnTokenUsage":{"inputTokens":2000,"cachedInputTokens":1800,"outputTokens":20,"models":["opus-5"]}}'),
      ('a','t','2026-12-02T11:00:00Z','{}'), ('b','t','2026-12-01','{"turnTokenUsage":{"inputTokens":5}}'),
      ('c','z','2026-12-01','{"turnTokenUsage":{"inputTokens":999}}');`);
  const before = run('--no-cache');
  assert.deepEqual(run(), before);
  assert.deepEqual(before.groups.map(g => [g.model, g.input]).sort(), [['opus',1000],['opus-5',2000]]);
  const recent = run('--since','2026-12-02');
  assert.deepEqual(recent.totals, [{provider:'claudeAgent', threads:1, turns:1, input:2000, cached:1800, cache_write:0, output:20}]);
  sql("delete from orchestration_v2_projection_provider_turns where started_at like '2026-12-01%'");
  assert.deepEqual(run(), recent);
  assert.deepEqual(run('--no-cache'), recent);
});

const turn = (id, input) => ({type:'message', id, timestamp:'2026-12-03T01:00:00Z',
  message:{role:'assistant',usage:{input,cacheRead:90,cacheWrite:0,output:5}}});

test('Pi cache refreshes on fork changes, partial writes and same-mtime replacement, and ignores unsafe summaries', t => {
  const {put, run, entries} = fixture(t);
  const intro = [{type:'model_change',provider:'opencode-go',modelId:'flash'},
    {type:'message',id:'u0',message:{role:'user',content:[{type:'text',text:'Fix  the\nwell'}]}}];
  const rows = [...intro, turn('m',10), turn('m',10)];
  const path = put('pi/--x-roadfolk--/b.jsonl',rows);
  put('pi/--other--/c.jsonl',[turn('x',99)]);
  const check = () => run('--by','thread');
  const first = check();
  assert.deepEqual(check(), first);
  assert.equal(first.groups.length, 1);
  assert.equal(first.groups[0].title, 'Fix the well');
  assert.equal(first.groups[0].input, 100);
  assert.equal(first.groups[0].cached, 90);
  assert.equal(run().groups[0].model, 'opencode-go/flash');
  const fork = put('pi/--x-roadfolk--/a.jsonl', [...rows,turn('n',2)]);
  assert.equal(check().groups[0].thread, 'a.jsonl');
  assert.equal(check().groups[0].input, 192);
  unlinkSync(fork);
  assert.deepEqual(check(),first);
  const old = statSync(path);
  const replacement = put('replacement',[...intro,turn('m',90),turn('m',90)]);
  utimesSync(replacement, old.atime, old.mtime);
  renameSync(replacement,path);
  assert.equal(check().groups[0].input,180);
  const partial = JSON.stringify(turn('partial', 1));
  appendFileSync(path, partial.slice(0,10));
  assert.equal(check().groups[0].input,180);
  appendFileSync(path,partial.slice(10)+'\n');
  const good = check();
  assert.equal(good.groups[0].input,271);
  const files = entries().filter(file => file.includes('token-report'));
  assert.ok(files.length);
  for (const file of files) {
    assert.equal(statSync(file).mode & 0o077,0);
    writeFileSync(file, 'damaged');
  }
  assert.deepEqual(check(), good);
  const active = files.find(file => readFileSync(file,'utf8') !== 'damaged');
  assert.ok(active);
  chmodSync(dirname(active),0o755);
  writeFileSync(active,'damaged');
  assert.deepEqual(check(), good);
  assert.equal(readFileSync(active,'utf8'),'damaged');
});

function image(w=750,h=100) {
  const header = Buffer.alloc(60);
  Buffer.from('89504e470d0a1a0a0000000d49484452','hex').copy(header);
  header.writeUInt32BE(w,16);
  header.writeUInt32BE(h,20);
  return {type:'image', source:{data:header.toString('base64')}};
}

test('Claude image summaries deduplicate calls across forks, stop at compaction, and exclude private image data', t => {
  const {put,run,entries} = fixture(t);
  put('pi/roadfolk/a.jsonl',[turn('a',1)]);
  const call = id => ({type:'assistant',timestamp:'2026-12-02',message:{id,usage:{cache_read_input_tokens:1000}}});
  const events = [
    {type:'assistant',timestamp:'2026-12-01',message:{id:'m1',usage:{input_tokens:500},content:[
      {type:'tool_use',id:'b1',name:'Bash',input:{command:'agent-browser press w; agent-browser screenshot /s/live.png'}},
      {type:'tool_use',id:'r1',name:'Read',input:{file_path:'/s/live.png'}},
      {type:'tool_use',id:'r2',name:'Read',input:{file_path:'/s/private.png'}}]}},
    {type:'user',timestamp:'2026-12-01',uuid:'u1',message:{content:[
      {type:'tool_result',tool_use_id:'r1',content:[image()]},
      {type:'tool_result',tool_use_id:'r2',content:[image(3000,2000)]}]}},
    call('m2'), call('m2'), call('m3'), {type:'system',subtype:'compact_boundary'},call('m4'),
  ];
  put('cl/-x-roadfolk/s.jsonl', events);
  const data = run('--images').images;
  assert.equal(data.context,3500);
  assert.deepEqual(data.kinds['live browser screenshot'],{images:1,first_read:100,resent:200});
  assert.ok(Math.abs(data.kinds['other image read'].first_read - 1533) <= 2);
  assert.equal(data.steering_sessions,1);
  assert.equal(data.steering_commands,1);
  assert.deepEqual(run('--images').images,data);
  put('cl/-x-roadfolk/fork.jsonl', events.slice(0,3));
  assert.equal(run('--images').images.context,3500);
  const later = run('--images','--since','2026-12-02').images;
  assert.deepEqual(later.kinds,{});
  assert.equal(later.context,3000);
  for (const file of entries().filter(p => p.includes('token-report'))) {
    const content = readFileSync(file, 'utf8');
    assert.ok(!content.includes('private.png') && !content.includes(image().source.data));
  }
});

test('installed token-report discovers the same project from either worktree', t => {
  const {root, db, cache, sql, put} = fixture(t);
  const bin = join(root, 'bin');
  const source = join(root, 'source');
  cpSync(resolve('tools/usage'), source, {recursive:true, filter:path => basename(path) !== 'target'});
  const install = () => execFileSync(join(source, 'install'), [bin], {cwd:root});
  const installed = join(bin, 'token-report');
  install();
  writeFileSync(installed, 'stale');
  install();
  assert.deepEqual(readdirSync(bin), ['token-report']);
  rmSync(source, {recursive:true});

  const env = {...process.env, HOME:root, XDG_CACHE_HOME:cache,
    GIT_CONFIG_GLOBAL:'/dev/null', GIT_CONFIG_NOSYSTEM:'1'};
  for (const key of ['TOKEN_REPORT_CWD','TOKEN_REPORT_CACHE_HOME','GIT_DIR','GIT_WORK_TREE','GIT_INDEX_FILE'])
    delete env[key];
  const main = join(root, 'atlas');
  const linked = join(root, 'feature-x');
  const git = (...args) => execFileSync('git', ['-c', 'user.name=Test',
    '-c', 'user.email=test@example.invalid', ...args], {cwd:main, env});
  mkdirSync(main);
  git('init', '-q');
  git('commit', '--allow-empty', '-q', '-m', 'fixture');
  git('worktree', 'add', '-q', '--detach', linked);

  // The two providers encode spaces differently. A substring match would
  // include the decoy project and miss the linked checkout.
  for (const [dir, input] of [[main, 111], [linked, 222], [main+'-extra', 9999]]) {
    const name = basename(dir);
    put(`pi/--${dir.slice(1).replaceAll('/', '-')}--/${name}.jsonl`, [turn(name, input)]);
    put(`cl/${dir.replace(/[^A-Za-z0-9]/g, '-')}/${name}.jsonl`, [
      {type:'assistant', timestamp:'2026-12-01', message:{id:name, usage:{input_tokens:input}}},
    ]);
  }
  sql(`${schema}
    INSERT INTO projection_projects VALUES ('p','atlas'), ('q','Renamed Project');
    INSERT INTO orchestration_v2_projection_threads VALUES
      ('t','p','Main','{}'), ('z','q','Renamed','{}');
    INSERT INTO orchestration_v2_projection_provider_threads VALUES ('a','codex');
    INSERT INTO orchestration_v2_projection_provider_turns VALUES
      ('a','t','2026-12-01','{"turnTokenUsage":{"inputTokens":1000}}'),
      ('a','z','2026-12-01','{"turnTokenUsage":{"inputTokens":3000}}');`);
  const before = readFileSync(db);
  const call = (dir, ...args) => {
    const cwd = join(dir, 'nested');
    mkdirSync(cwd, {recursive:true});
    const rel = path => relative(cwd, join(root, path));
    return spawnSync(installed, ['--json', '--images', '--pi-sessions', rel('pi'),
      '--claude-projects', rel('cl'), '--t3-db', relative(cwd, db), ...args], {cwd, env, encoding:'utf8'});
  };
  const report = (...args) => {
    const result = call(...args);
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  };
  const inputs = result => Object.fromEntries(result.totals.map(g => [g.provider, g.input]));
  const first = report(main);
  assert.deepEqual(report(linked), first);
  assert.deepEqual(inputs(first), {codex:1000, pi:513});
  assert.equal(first.images.context, 333);
  const byId = report(linked, '--project-id', 'q');
  assert.deepEqual(inputs(byId), {codex:3000, pi:513});
  assert.deepEqual(byId.images, first.images);
  assert.deepEqual(readFileSync(db), before);
  assert.equal(statSync(join(cache, 'token-report')).mode & 0o077, 0);

  assert.equal(call(root).status, 2);
  assert.equal(call(root, '--project-id', 'p').status, 2);
  assert.equal(inputs(report(root, '--project', 'atlas')).codex, 1000);
  sql("UPDATE projection_projects SET title='atlas' WHERE project_id='q'");
  function checkAmbiguous() {
    const result = call(main);
    assert.equal(result.status, 1);
    assert.match(result.stderr, /--project-id/);
    assert.equal(result.stdout, '');
    assert.deepEqual(report(main, '--project-id', 'q'), byId);
  }
  checkAmbiguous();
  sql("DELETE FROM orchestration_v2_projection_provider_turns WHERE thread_id='t'");
  checkAmbiguous();
  assert.deepEqual(inputs(report(main, '--project-id', 'p')), {pi:513});
});
