// The browser host keeps serving the last good release while Blood compiles.
import { execFile, execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { networkInterfaces } from 'node:os';
import { join, relative } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs, promisify, stripVTControlCharacters } from 'node:util';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const exec = promisify(execFile);

export function snapshot(root) {
  const files = new Map();
  function visit(path, entry) {
    const full = join(root, path);
    const stat = statSync(full, { bigint: true, throwIfNoEntry: false });
    if (!stat) return;
    if (!stat.isDirectory()) {
      files.set(path, stat.mtimeNs);
      return;
    }
    if (entry?.isSymbolicLink()) return;
    for (const child of readdirSync(full, { withFileTypes: true })) {
      const name = child.name;
      if (child.isDirectory() && ['target', '.git'].includes(name)) continue;
      if (path === 'web' && (name === 'probe.blood' || name.endsWith('.mjs'))) continue;
      if (path === 'assets' && ['tune.txt', 'tune.txt.tmp'].includes(name)) continue;
      if (/^(pkg|apps)(\/|$)/.test(path) && /^(tests|.*_(tests|spec))\.blood$/.test(name)) continue;
      visit(join(path, name), child);
    }
  }
  for (const path of ['pkg', 'apps', 'web', 'assets', 'workspace.blood', 'package.blood', 'package.lock']) visit(path);
  return files;
}

export function changedPaths(before, after) {
  const paths = new Set([...before.keys(), ...after.keys()]);
  return [...paths].filter(name => before.get(name) !== after.get(name));
}

const hostPath = path => /^web\/(?:[^/]+\.(?:html|js)|gpu\/)/.test(path);
function moduleTimes(out) {
  const times = ['native.wasm', 'native.wasm.gz'].map(name =>
    statSync(join(out, name), { bigint: true, throwIfNoEntry: false })?.ctimeNs);
  return times.includes(undefined) ? null : times.join(':');
}

export class Builds {
  constructor(root = ROOT, watch = false) {
    this.root = root;
    this.out = join(root, 'target/web');
    mkdirSync(this.out, { recursive: true });
    this.state = {watch, id: null, ok: false, building: false, error: null};
  }
  update(change) {
    Object.assign(this.state, change);
    const dest = join(this.out, 'build.json');
    writeFileSync(dest + '.tmp', JSON.stringify(this.state));
    renameSync(dest + '.tmp', dest);
  }
  async publish(mode) {
    const { stdout } = await exec(join(this.root, 'tools/build'), ['--web', mode], {cwd: this.root, maxBuffer: 8 << 20});
    if (stdout.trim()) console.log(stdout.trim());
  }
  async prepare() {
    if (!this.state.watch) return this.build();
    this.seen = snapshot(this.root);
    if (['rf_webgl2.js', 'saves.html'].some(file => existsSync(join(this.out, file)))) {
      // Keep watching after a failed upgrade, but don't listen until the
      // new host and its matching Wasm have both been published.
      if (!await this.build()) await this.rebuildOnChange();
    } else {
      if (!existsSync(join(this.out, 'index.html'))) await this.publish('initial');
      this.update({building: true});
    }
    return true;
  }
  async rebuildOnChange() {
    const pending = new Set();
    for (;;) {
      await delay(1000);
      if (!changedPaths(this.seen, snapshot(this.root)).length) continue;
      await delay(300);
      const next = snapshot(this.root);
      for (const path of changedPaths(this.seen, next)) pending.add(path);
      this.seen = next;
      if (pending.size && await this.build([...pending])) return;
    }
  }
  async build(changed = []) {
    const host = this.state.watch && this.state.ok && changed.length && changed.every(hostPath)
      && this.times && this.times === moduleTimes(this.out);
    this.update({building: true});
    try {
      await this.publish(host ? 'host' : 'full');
      for (const path of changed) {
        if (hostPath(path) && path !== 'web/gpu-version.js' && !existsSync(join(this.root, path))) {
          rmSync(join(this.out, relative('web', path)), {force: true});
        }
      }
      if (!host) this.times = moduleTimes(this.out);
      const id = String(Math.max(Date.now(), Number(this.state.id) + 1));
      this.update({id, ok: true, building: false, error: null});
      return true;
    } catch (err) {
      const error = stripVTControlCharacters(err.stderr || err.message).trim().slice(-8000);
      console.error(`Build failed: ${error}`);
      this.update({building: false, ok: false, error});
      return false;
    }
  }
}

function addresses(host, port) {
  if (!['', '::', '0.0.0.0'].includes(host)) return [`http://${host.includes(':') ? `[${host}]` : host}:${port}/`];
  const ips = Object.values(networkInterfaces()).flat().filter(i => i.family === 'IPv4' && !i.internal).map(i => i.address);
  try {
    const status = execFileSync('tailscale', ['status', '--json'], {timeout: 5000, stdio: ['ignore', 'pipe', 'ignore']});
    const name = JSON.parse(status).Self?.DNSName?.replace(/\.$/, '');
    if (name) ips.push(name);
  } catch { /* Optional network alias. */ }
  return ['localhost', ...ips].map(ip => `http://${ip}:${port}/`);
}

async function main() {
  const {values: args} = parseArgs({options: {
    once: {type: 'boolean'}, host: {type: 'string', default: process.env.ROADFOLK_WEB_HOST ?? '0.0.0.0'},
    port: {type: 'string', default: process.env.ROADFOLK_WEB_PORT ?? '8080'}, 'tune-origin': {type: 'string'},
    help: {type: 'boolean', short: 'h'},
  }});
  if (args.help) return console.log('Usage: tools/web-dev [--once] [--host HOST] [--port PORT] [--tune-origin ORIGIN]');
  const tuneOrigin = args['tune-origin'];
  if (tuneOrigin !== undefined && !/^https?:\/\/[^/\s?#@]+$/.test(tuneOrigin)) throw Error('Expected HTTP(S) origin with no path or trailing slash');
  if (!/^\d+$/.test(args.port) || Number(args.port) > 65535) throw Error('Invalid port');
  const builds = new Builds(ROOT, !args.once);
  if (!await builds.prepare()) { process.exitCode = 1; return; }
  if (args.once) return;
  const {createDevServer} = await import('./web-server.mjs');
  const server = createDevServer({root: ROOT, tuneOrigin});
  await new Promise((ok, fail) => server.once('error', fail).listen(Number(args.port), args.host, ok));
  try {
    const urls = addresses(args.host, server.address().port);
    urls.forEach((url, i) => console.log(`${i ? 'Network' : 'Local'}: ${url}`));
    console.log("WebGPU play needs HTTPS or localhost.");
    console.log(`Options: ${urls[0]}?demo&seed=7&zoom=2.8`);
    console.log(`Private tuning link: ${tuneOrigin ? tuneOrigin + '/' : urls[0]}tune.html#key=${server.tuneKey}`);
    if (!builds.state.ok) await builds.build();
    for (;;) await builds.rebuildOnChange();
  } finally { server.close(); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
}
