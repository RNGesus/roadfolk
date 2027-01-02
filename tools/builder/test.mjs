// Exercise the real builder against throwaway workspaces, not a mock of its cache.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
  rmSync, statSync, symlinkSync, truncateSync, utimesSync, writeFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { Builds } from "../web-dev.mjs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cwd = dirname(fileURLToPath(import.meta.url));
const read = file => readFileSync(file, "utf8");
const put = (file, value) => {
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, value);
};
const manifest = 'Workspace {\n  toolchain: "0.0.26"\n  members: ["apps/demo" "pkg/platform"]\n}';

test("builder and workspace pin the same Blood release", () => {
  const pin = file => read(join(cwd, file)).match(/toolchain:\s*"([^"]+)"/)[1];
  assert.equal(pin("package.blood"), pin("../../workspace.blood"));
});

// The fake compiler counts invocations, mutates inputs on request, and checks
// that the probe receives a faithful copy of the platform declarations.
function fakeCompiler() {
  const args = process.argv.slice(2);
  const { ROOT, LOG, VERSION, EXTRA } = process.env;
  if (args[0] === "test" || args[0] === "check") {
    const {BLOOD_JOBS, ROADFOLK_TEST_PROFILE, BLOOD_NO_VERDICT_CACHE, BLOOD_TEST_TIMEOUT_MS} = process.env;
    console.log(JSON.stringify({args, BLOOD_JOBS, ROADFOLK_TEST_PROFILE, BLOOD_NO_VERDICT_CACHE, BLOOD_TEST_TIMEOUT_MS}));
    process.exit(Number(process.env.FAKE_EXIT || 0));
  }
  if (args[0] === "--version") {
    // Change the checkout at the recheck after a shared hit, without a timing race.
    if (process.env.EDIT_ON_RECHECK) {
      const first = join(ROOT, "fingerprinted");
      if (existsSync(first)) writeFileSync(join(ROOT, "apps/demo/main.blood"), "raced");
      else writeFileSync(first, "");
    }
    return console.log(VERSION || "v1");
  }
  if (args[0] === "pkg") {
    const name = args[2];
    const source = name === "image" ? {kind: "git", hash: "locked"} :
      {kind: "workspace", path: ["demo", "nativeweb"].includes(name) ? "apps/demo" : `pkg/${name}`};
    const deps = name === "demo" ? ["image", "platform", ...(EXTRA ? ["extra"] : [])] : [];
    return console.log(JSON.stringify({source, deps}));
  }
  assert.equal(args[0], "build");
  const probe = args[1] === "probe";
  const wasm = args.includes("--target");
  assert.deepEqual(args.slice(2, -2), [
    ...(wasm ? ["--target", "wasm32-unknown-unknown", "--emit", "cdylib"] : []),
    ...(probe ? [] : ["--release"]),
  ]);
  assert.equal(args.at(-2), "-o");
  const count = existsSync(LOG) ? Number(read(LOG)) + 1 : 1;
  writeFileSync(LOG, String(count));
  if (probe) {
    assert.match(read("workspace.blood"), /toolchain: "0.0.26"/);
    assert.equal(read("platform/gpu.blood"), read(join(ROOT, "pkg/platform/gpu.blood")));
    assert.equal(read("probe/probe.blood"), read(join(ROOT, "web/probe.blood")));
  }
  const source = probe ? "probe/probe.blood" : "apps/demo/main.blood";
  if (read(source) === "editing") writeFileSync(source, "edited");
  if (read(source) === "broken") { console.error("fixture error"); process.exit(1); }
  const header = wasm ? "\0asm\x01\0\0\0" : "";
  writeFileSync(args.at(-1), header + count, { mode: wasm ? 0o600 : 0o700 });
}

function fixture(t) {
  const base = mkdtempSync(join(tmpdir(), "roadfolk build "));
  t.after(() => rmSync(base, { recursive: true, force: true }));
  const root = join(base, "checkout");
  const compiler = join(base, "compiler.mjs");
  put(compiler, `#!/usr/bin/env node
import assert from 'node:assert/strict';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const read = ${read};
(${fakeCompiler})();\n`);
  chmodSync(compiler, 0o700);
  const env = {...process.env, CI: "", ROADFOLK_BUILD_CACHE: "1", ROOT: root,
    LOG: join(base, "count"), XDG_CACHE_HOME: join(base, "cache"), VERSION: "v1", EXTRA: ""};
  const files = ["package.blood", "package.lock", "tools/build", "tools/builder/main.blood",
    "apps/demo/package.blood", "apps/demo/main.blood", "pkg/platform/gpu.blood",
    "pkg/platform/package.blood", "pkg/sim/world.blood", "pkg/sim/package.blood", "web/probe.blood"];
  for (const name of files) put(join(root, name), name);
  put(join(root, "workspace.blood"), manifest);
  const command = (args, dir = root) => spawnSync("blood", ["run", "--release", "--", dir, compiler, ...args],
    {cwd, env, encoding: "utf8"});
  const run = (args = ["demo.main", "demo"], dir = root) => {
    const result = command(args, dir);
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trimEnd();
  };
  return {root, base, env, run, command, count: () => Number(read(env.LOG))};
}

test("only build inputs invalidate; manifest changes recheck resolution", t => {
  const {root, env, run, count} = fixture(t);
  const exe = run();
  assert.equal(exe, join(root, "target/release/demo"));
  const source = join(root, "apps/demo/main.blood");
  const time = statSync(source).mtime;
  utimesSync(source, new Date(), new Date());
  put(join(root, "apps/demo/unit_tests.blood"), "ignored");
  put(join(root, "web/test_abi.mjs"), "ignored");
  put(join(root, "workspace.blood"), manifest.replace("]", ' "pkg/extra"]'));
  assert.equal(run(), exe);
  assert.equal(count(), 1);
  env.EXTRA = "1";
  put(join(root, "pkg/extra/package.blood"), "extra");
  put(join(root, "workspace.blood"), manifest + "\n");
  assert.equal(read(run()), "2");
  put(source, "x".repeat(read(source).length));
  utimesSync(source, time, time);
  assert.equal(read(run()), "3");
  for (const file of ["pkg/platform/local.h", "pkg/extra/platform.c", "package.lock", "tools/builder/main.blood"]) {
    const before = count();
    put(join(root, file), "change");
    run();
    assert.equal(count(), before + 1, file);
  }
  rmSync(join(root, "pkg/platform/local.h"));
  assert.equal(read(run()), "8");
  env.VERSION = "v2";
  assert.equal(read(run()), "9");
  env.BLOOD_CPU = env.BLOOD_CPU === "generic" ? "native" : "generic";
  assert.equal(read(run()), "10");
  put(join(root, "workspace.blood"), manifest.replace("0.0.26", "0.0.27"));
  assert.equal(read(run()), "11");
  put(join(root, "workspace.blood"), manifest.replace("members:", "custom: true members:"));
  assert.equal(read(run()), "12");
  assert.equal(read(run(["demo.other", "demo"])), "13");
});

test("damage is rejected; failed builds and mid-build edits preserve the last good binary", t => {
  const {root, run, command} = fixture(t);
  const exe = run();
  put(exe, "bad");
  assert.equal(read(run()), "2");
  chmodSync(exe, 0o600);
  assert.equal(read(run()), "3");
  rmSync(exe);
  assert.equal(read(run()), "4");
  put(exe + ".build.json", "{");
  assert.equal(read(run()), "5");
  for (const [edit, why] of [["broken", /fixture error/], ["editing", /inputs changed/]]) {
    put(join(root, "apps/demo/main.blood"), edit);
    const result = command(["demo.main", "demo"]);
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, why);
    assert.equal(read(exe), "5");
  }
  assert.equal(read(run()), "8");
  assert.notEqual(command(["demo.main", "../escape"]).status, 0);
});

test("Wasm target, linker and output checksum; isolated probe only staged on a miss", t => {
  const {root, base, env, run, command, count} = fixture(t);
  run();
  const wasm = ["--wasm", "demo", "demo"];
  const module = run(wasm);
  assert.equal(read(run(wasm)), "\0asm\x01\0\0\0" + "2");
  put(module, read(module) + "damaged");
  run(wasm);
  assert.equal(count(), 3);
  env.BLOOD_WASM_LD = join(base, "wasm-ld");
  put(env.BLOOD_WASM_LD, "linker");
  chmodSync(env.BLOOD_WASM_LD, 0o700);
  run(wasm);
  rmSync(env.BLOOD_WASM_LD);
  run(wasm);
  assert.equal(count(), 5);
  delete env.BLOOD_WASM_LD;
  const probe = ["--probe"];
  const path = run(probe);
  put(join(root, "web/test_abi.mjs"), "new assertion");
  assert.equal(run(probe), path);
  assert.equal(count(), 6);
  for (const file of ["web/probe.blood", "tools/builder/probe.blood", "pkg/platform/gpu.blood", "pkg/sim/world.blood", "package.lock"]) {
    const previous = read(path);
    put(join(root, file), "change");
    assert.notEqual(read(run(probe)), previous, file);
  }
  const saved = read(path);
  put(join(root, "web/probe.blood"), "broken");
  assert.match(command(probe).stderr, /fixture error/);
  assert.equal(read(path), saved);
  assert.deepEqual(readdirSync(dirname(path)).sort(), ["probe.wasm", "probe.wasm.build.json"]);
  put(join(root, "web/probe.blood"), "change");
  assert.equal(read(run(probe)), saved);
  env.CI = "true";
  assert.notEqual(read(run(probe)), saved);
});

test("shared cache verifies content, isolates outputs and bypasses reuse for CI and forced builds", t => {
  const {root, base, env, run, count} = fixture(t);
  const other = join(base, "other");
  cpSync(root, other, {recursive: true});
  execFileSync("git", ["init", "-q", root]);
  put(join(other, ".git"), `gitdir: ${root}/.git\n`);
  const a = run();
  put(join(other, "workspace.blood"), manifest.replace("]", ' "pkg/other"]'));
  const b = run(undefined, other);
  assert.equal(count(), 1);
  assert.notEqual(statSync(a).ino, statSync(b).ino);
  assert.ok(statSync(b).mode & 0o100);
  put(b, "edited");
  assert.equal(read(a), "1");
  assert.equal(read(run(undefined, other)), "1");
  const shared = join(env.XDG_CACHE_HOME, "roadfolk/builds");
  const slot = join(shared, readdirSync(shared)[0], JSON.parse(read(a + ".build.json")).inputs);
  put(slot, "corrupt");
  rmSync(a);
  assert.equal(read(run()), "2");
  rmSync(slot);
  symlinkSync(a, slot);
  assert.equal(read(run(["demo.main", "different"])), "3");
  assert.equal(read(a), "2");
  env.ROADFOLK_BUILD_CACHE = "0";
  assert.equal(read(run()), "4");
  env.ROADFOLK_BUILD_CACHE = "1";
  env.CI = "true";
  assert.equal(read(run()), "5");
  assert.equal(read(run()), "6");
});

test("shared hits recheck inputs before publication; writes trim only old build slots", t => {
  const {root, env, run, command, count} = fixture(t);
  execFileSync("git", ["init", "-q", root]);
  const first = run();
  const output = join(root, "target/release/second");
  env.EDIT_ON_RECHECK = "yes";
  const result = command(["demo.main", "second"]);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /inputs changed/);
  assert.equal(count(), 1);
  assert.ok(!existsSync(output));
  delete env.EDIT_ON_RECHECK;
  const shared = join(env.XDG_CACHE_HOME, "roadfolk/builds");
  const dir = join(shared, readdirSync(shared)[0]);
  const old = join(dir, "a".repeat(64));
  put(old, "");
  truncateSync(old, 512 * 1024 * 1024); // Sparse, not a half-gigabyte write.
  utimesSync(old, 1, 1);
  put(join(dir, "keep"), "not a slot");
  assert.equal(read(run()), "2");
  assert.ok(!existsSync(old));
  assert.equal(read(join(dir, "keep")), "not a slot");
  assert.ok(existsSync(first));
});

test("launcher forwards flags, status and explicit limits; only local tests set a profile", t => {
  const {root, env, command} = fixture(t);
  env.BLOOD_JOBS = "5";
  env.BLOOD_NO_VERDICT_CACHE = "1";
  env.BLOOD_TEST_TIMEOUT_MS = "90000";
  delete env.ROADFOLK_TEST_PROFILE;
  const launch = (...args) => command(["--cli", root, ...args]);
  const args = ["test", "example", "-k", "two words"];
  const result = launch(...args);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stderr, /verdict caching enabled/);
  const expected = {args, BLOOD_JOBS: "5", BLOOD_TEST_TIMEOUT_MS: "90000"};
  assert.deepEqual(JSON.parse(result.stdout), {...expected, ROADFOLK_TEST_PROFILE: "dev"});
  assert.equal(JSON.parse(launch(...args, "--release").stdout).ROADFOLK_TEST_PROFILE, "release");
  assert.equal(JSON.parse(launch("check").stdout).ROADFOLK_TEST_PROFILE, undefined);
  env.CI = "true";
  assert.deepEqual(JSON.parse(launch(...args).stdout), {...expected, BLOOD_NO_VERDICT_CACHE: "1"});
  env.FAKE_EXIT = "17";
  assert.equal(launch(...args).status, 17);
});

test("handoff shares matching inputs and invalidates receipts before a failed refresh", t => {
  const {root, base, env, command} = fixture(t);
  execFileSync("git", ["init", "-q", root]);
  for (const file of ["assets/a", "fixtures/b", "docs/concepts/ruins/tower-front.png"]) put(join(root, file), "one");
  const script = join(root, "tools/blood");
  put(script, `#!/bin/sh
echo "$*:$BLOOD_TEST_TIMEOUT_MS:$MESA_GLES_VERSION_OVERRIDE" >> "$LOG"
if [ "$FAIL_STEP" = "$1" ]; then exit 13; fi
if [ "$EDIT" = "$1" ]; then echo edit >> assets/a; fi
`);
  chmodSync(script, 0o700);
  const other = join(base, "copy");
  cpSync(root, other, {recursive: true});
  rmSync(join(other, ".git"), {recursive: true});
  put(join(other, ".git"), `gitdir: ${root}/.git\n`);
  env.DISPLAY = ":fixture";
  delete env.BLOOD_TEST_TIMEOUT_MS;
  delete env.MESA_GLES_VERSION_OVERRIDE;
  const run = (dir, ...flags) => command(["--cli", dir, "handoff", ...flags], dir);
  const first = run(root);
  assert.equal(first.status, 0, first.stderr);
  const steps = "check:300000:\nlint:300000:\ntest --all-reaching:300000:\n" +
    "test --all-reaching --release:300000:\n" +
    "test native --release -k figure compute: older GLES:300000:3.0\n";
  assert.equal(read(env.LOG), steps);
  env.CI = "true";
  assert.equal(run(root).status, 0);
  assert.equal(read(env.LOG), steps.repeat(2));
  env.CI = "";
  if (first.stderr.includes("without handoff reuse")) {
    t.diagnostic("Host identity unavailable; verified uncached sequence only");
    return;
  }
  assert.match(run(other).stdout, /Reused native/);
  assert.equal(read(env.LOG), steps.repeat(2));
  env.FAIL_STEP = "lint";
  assert.equal(run(root, "--fresh").status, 13);
  delete env.FAIL_STEP;
  assert.match(run(other).stdout, /Native handoff passed/);
  for (const file of ["assets/a", "fixtures/b", "docs/concepts/ruins/tower-front.png", "pkg/sim/new_tests.blood"]) {
    put(join(other, file), "two");
    assert.match(run(other).stdout, /Native handoff passed/);
  }
  env.EDIT = "check";
  assert.match(run(other, "--fresh").stderr, /inputs changed/);
});

test("quick runs check, lint and fast debug tests without handoff receipts", t => {
  const {root, env, command} = fixture(t);
  execFileSync("git", ["init", "-q", root]);
  const script = join(root, "tools/blood");
  put(script, `#!/bin/sh
echo "$*" >> "$LOG"
if [ "$FAIL_STEP" = "$1" ]; then exit 13; fi
`);
  chmodSync(script, 0o700);
  const quick = (...args) => command(["--cli", root, "quick", ...args], root);
  const steps = "check\nlint\ntest --all-reaching --skip-tag slow\n";
  env.DISPLAY = ":fixture";
  const first = quick();
  assert.equal(first.status, 0, first.stderr);
  assert.equal(read(env.LOG), steps);
  assert.ok(!existsSync(join(env.XDG_CACHE_HOME, "roadfolk/handoffs")));
  for (const [step, seen] of [["check", "check\n"], ["lint", "check\nlint\n"], ["test", steps]]) {
    rmSync(env.LOG, { force: true });
    env.FAIL_STEP = step;
    const failed = quick();
    assert.equal(failed.status, 13, step);
    assert.equal(read(env.LOG), seen, step);
  }
  delete env.FAIL_STEP;
  rmSync(env.LOG, { force: true });
  for (const extra of ["extra", "--fresh"]) {
    const rejected = quick(extra);
    assert.equal(rejected.status, 2, extra);
    assert.match(rejected.stderr, /quick/);
    assert.ok(!existsSync(env.LOG), extra);
  }
  const help = quick("--help");
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout + help.stderr, /Usage:.*quick/);
  assert.ok(!existsSync(env.LOG));
});

test("browser publication validates both files, shares gzip and recovers after failure", async t => {
  const {root, env, command, count} = fixture(t);
  execFileSync("git", ["init", "-q", root]);
  const path = name => join(root, name);
  for (const name of ["web/index.html", "web/host.js", "web/gpu/layout.js", "web/gpu/nested/map.js",
                      "assets/icon.svg", "assets/gen/tmp", "assets/tune.txt.tmp"]) put(path(name), name);
  put(path("web/gpu-version.js"), "export default null;");
  const modes = [];
  function watcher() {
    const w = new Builds(root, true);
    w.publish = async mode => {
      modes.push(mode);
      const result = command(["--web", mode]);
      if (result.status) throw Error(result.stderr);
    };
    return w;
  }
  const retired = ["rf_webgl2.js", "saves.html", "saves.js"].flatMap(file =>
    ["", ".gz", ".br"].map(suffix => path("target/web/" + file + suffix)));
  for (const name of retired) put(name, "obsolete");
  put(path("target/web/index.html"), "old host");
  put(path("target/web/native.wasm"), "old module");
  let w = watcher();
  assert.ok(await w.prepare());
  assert.deepEqual(modes, ["full"]);
  assert.equal(read(path("target/web/index.html")), "web/index.html");
  assert.notEqual(read(path("target/web/native.wasm")), "old module");
  for (const name of retired) assert.ok(!existsSync(name));
  const raw = path("target/web/native.wasm");
  const gz = raw + ".gz";
  const version = path("target/web/gpu-version.js");
  const original = readFileSync(gz);
  const gpu = read(version);
  assert.match(gpu, /^export default "[0-9a-f]{64}";\n$/);
  const same = () => assert.deepEqual(gunzipSync(readFileSync(gz)), readFileSync(raw));
  same();
  assert.equal(count(), 1);
  assert.ok(!existsSync(path("target/web/assets/gen")));
  assert.ok(!existsSync(path("target/web/assets/tune.txt.tmp")));
  assert.ok(existsSync(path("target/web/icon.svg")));
  const modified = statSync(gz).mtimeMs;
  put(retired[0], "obsolete");
  put(path("web/gpu/layout.js"), "layout");
  rmSync(path("web/host.js"));
  assert.ok(await w.build(["web/host.js", "web/gpu/layout.js"]));
  assert.equal(modes.at(-1), "host");
  assert.ok(!existsSync(retired[0]));
  assert.notEqual(read(version), gpu);
  assert.ok(!existsSync(path("target/web/host.js")));
  w = watcher();
  assert.ok(await w.build(["web/index.html"]));
  assert.equal(modes.at(-1), "full");
  assert.equal(statSync(gz).mtimeMs, modified);
  assert.ok(await w.build(["web/index.html", "assets/icon.svg"]));
  assert.equal(modes.at(-1), "full");
  put(gz, "damaged");
  assert.ok(await w.build(["web/index.html"]));
  assert.equal(modes.at(-1), "full");
  assert.deepEqual(readFileSync(gz), original);
  assert.equal(statSync(gz).mode & 0o777, 0o644);
  put(raw, "damaged");
  assert.ok(await w.build(["web/index.html"]));
  same();
  const slots = join(env.XDG_CACHE_HOME, "roadfolk/builds");
  const shared = join(slots, readdirSync(slots)[0]);
  const gzipSlot = readdirSync(shared).map(name => join(shared, name)).find(file =>
    readFileSync(file).subarray(32).equals(original));
  assert.ok(gzipSlot);
  put(gzipSlot, "torn");
  rmSync(gz);
  assert.ok(await w.build());
  assert.deepEqual(readFileSync(gzipSlot).subarray(32), original);
  const id = w.state.id;
  put(path("apps/demo/main.blood"), "broken");
  assert.equal(await w.build(), false);
  assert.equal(w.state.id, id);
  assert.equal(w.state.ok, false);
  same();
  assert.deepEqual(readFileSync(gz), original);
  put(path("apps/demo/main.blood"), "fixed");
  assert.ok(await w.build(["web/index.html"]));
  assert.equal(modes.at(-1), "full");
  assert.notEqual(w.state.id, id);
  assert.notDeepEqual(readFileSync(gz), original);
  same();
});
