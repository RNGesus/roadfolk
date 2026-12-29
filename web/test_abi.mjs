// Run from any directory with Node 22.7+ and Blood 0.0.26.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { createPlatform, memoryAccess } from "./rf_webgl2.js";
import { assets, open, options, painted, paintings, trapRecord, validateImports } from "./host.js";
import { browserBridge } from "./bridge.js";
import { listen } from "./input.js";
import { mockGL } from "./mock_gl.mjs";
import { testRecovery } from "./test_recovery.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = join(here, "..");
function build() {
  const cwd = mkdtempSync(join(tmpdir(), "roadfolk-web-"));
  try {
    for (const name of ["platform", "sim"]) {
      cpSync(join(root, "pkg", name), join(cwd, name), { recursive: true });
    }
    cpSync(join(root, "package.lock"), join(cwd, "package.lock"));
    writeFileSync(join(cwd, "workspace.blood"), `Workspace {
      toolchain: "0.0.26"
      members: ["platform", "sim", "probe"]
    }`);
    // layout_stride is private and currently has no public caller.
    appendFileSync(join(cwd, "platform/gpu.blood"),
      "\npub fn probe_stride(l: VertexLayout) -> u32 needs { Gpu } { Gpu.layout_stride(l.raw) }\n");
    cpSync(join(here, "probe.blood"), join(cwd, "probe/probe.blood"));
    writeFileSync(join(cwd, "probe/package.blood"), `Package {
      name: "probe"
      src: "."
      deps: [Dep { name: "platform", allow_ffi: true }, Dep { name: "sim" }]
      ffi: Ffi {
        symbols: ["roadfolk_*", "probe_*"]
        common: Link { ld_flags: ["--allow-undefined", "--export-memory"] }
      }
    }`);
    execFileSync("blood", ["build", "probe", "--target", "wasm32-unknown-unknown",
      "--emit", "cdylib", "-o", "probe.wasm"], { cwd, stdio: "inherit" });
    return readFileSync(join(cwd, "probe.wasm"));
  } finally {
    rmSync(cwd, { force: true, recursive: true });
  }
}

const binary = build();
const module = new WebAssembly.Module(binary);
const gl = mockGL(), win = new EventTarget(), canvas = new EventTarget();
Object.assign(win, { innerWidth: 100, innerHeight: 100 });
Object.assign(canvas, {
  ownerDocument: { defaultView: win }, focus() {},
  getContext: type => type === "webgl2" ? gl : null,
  getBoundingClientRect: () => ({ left: 0, top: 0, width: 4, height: 4, right: 4, bottom: 4 }),
});
let e;
const mem = memoryAccess(() => e.memory);
const platform = createPlatform(canvas, mem);
const api = platform.env;
const imports = validateImports(module, api);
assert.throws(() => validateImports(module, {}), /Unsupported.*env.rf_/);
const source = name => readFileSync(join(root, "pkg/platform", name), "utf8");
const allSymbols = new Set(source("gpu.blood").match(/rf_\w+/g));
const symbols = new Set([...allSymbols].filter(n => !n.startsWith("rf_wgpu_")));
assert.deepEqual(symbols, new Set(source("platform.c").match(/\brf_\w+(?=\()/g)));
assert.deepEqual(new Set(imports.map(i => i.name)), new Set([...symbols, "rf_wgpu_active"]));
assert.deepEqual(new Set(Object.keys(api)), allSymbols);

// Check actual Wasm -> JS argument and return types, including void and size_t.
const returnTypes = new Map();
for (const [, type, name] of source("gpu.blood").matchAll(/\)\s*(?:-> (\w+) )?= "(rf_\w+)"/g)) {
  returnTypes.set(name, !type ? "undefined" : type === "u64" ? "bigint" : "number");
}
const seen = new Set(), env = {};
for (const { name } of imports) {
  env[name] = (...args) => {
    seen.add(name);
    assert.equal(args.length, api[name].length, name + " arity");
    args.forEach((value, i) => assert.equal(typeof value,
      name === "rf_vertices_update" && i === 2 ? "bigint" : "number", name + " arg " + i));
    const result = api[name](...args);
    assert.equal(typeof result, returnTypes.get(name), name + " result");
    return result;
  };
}
e = new WebAssembly.Instance(module, { env }).exports;
const { argv, variant, agent } = options("?agent&variant=native&demo=economy&walk=1&seed=a+b&zoom=2&map-size=64");
assert.equal(options("").variant, "native");
assert.equal(variant, "native");
assert.equal(agent, true);
assert.deepEqual(new TextDecoder().decode(argv).split("\0"),
  ["--demo", "economy", "--walk", "--seed", "a b", "--zoom", "2", "--map-size", "64"]);
assert.throws(() => options("?variant=ecs"));
assert.throws(() => options("?variant=../other"));
const text = name => readFileSync(join(root, "pkg", name), "utf8");
const arms = (name, fn, value) => new Map([...text(name).split(fn)[1].split("\n}")[0]
  .matchAll(new RegExp("\\.(\\w+) => " + value, "g"))].map(m => [m[1], m[2]]));
const kindNames = arms("sim/economy.blood", "fn BuildingKind.name", '"(.+)"');
const pictures = arms("assets/sprites.blood", "fn building_picture", "\\.(\\w+)");
const pictureFiles = arms("assets/sprites.blood", "fn Picture.file", '"(.+)"');
assert(kindNames.size > 20);
assert.deepEqual(painted, new Map([...painted.keys()].map(key => {
  const [kind] = [...kindNames].find(([, name]) => name.replaceAll(" ", "").toLowerCase() === key);
  return [key, pictureFiles.get(pictures.get(kind))];
})));
assert.equal(kindNames.get("DigSite"), "Restore ruin");
assert.equal(kindNames.get("Harbour"), "Harbour");
assert.equal(painted.size, kindNames.size - 2);
const sheet = search => paintings(search).map(name => name.match(/^assets\/buildings\/sprites\/illustrated\/(\w+)\.png$/)[1]);
assert.deepEqual(sheet("?lineup&kinds=Bakery,%20well&kinds=Toolmaker&zoom=6"), ["bakery", "well", "metalworks"]);
assert.deepEqual(sheet("?lineup&nature&kinds=Well"), ["oak", "pine", "stones", "wheat"]);
assert.deepEqual(sheet("?lineup&kinds=DigSite,Mill"), ["mill"]);
assert.deepEqual(sheet("?lineup&kinds=Harbour,Fisher"), ["fisher"]);
assert.deepEqual(sheet("?lineup&kinds=WildSoybeanGatherer,SoybeanFarm,TofuPress"), ["wild_soybean_gatherer", "soybean_farm", "tofu_press"]);
assert.deepEqual(sheet("?lineup&kinds=SoybeanFarm,Farm"), ["soybean_farm", "farm"]);
assert.deepEqual(sheet("?lineup&kinds=TofuPress,Brewery"), ["tofu_press", "brewery"]);
// Fetch shared paintings once. The mill has to be asked for.
const defaultPaintings = new Set(painted.values());
defaultPaintings.delete("mill");
for (const search of ["?lineup", "?lineup&kinds=Well,Castle"]) {
  const files = sheet(search);
  assert.equal(files.length, defaultPaintings.size);
  assert.deepEqual(new Set(files), defaultPaintings);
}
for (const search of ["", "?kinds=Well", "?lineup&kinds=DigSite&zoom=5", "?lineup&kinds=RestoreRuin", "?lineup&animals", "?walk-lineup=x&lineup"]) {
  assert.deepEqual(sheet(search), [], search);
}
const files = assets.map(name => [name, readFileSync(join(root, name))]);
const id = open(e, files, argv, 8, 8, 1, platform);
assert.equal(trapRecord(e).kind, 0);
const ticks = [];
for (let frame = 1; frame <= 4; frame++) {
  assert.equal(e.roadfolk_frame(id, BigInt(frame) * 50000000n), 1);
  assert.equal(trapRecord(e).kind, 0);
  ticks.push(e.probe_tick(id));
}
assert.deepEqual(ticks, [1n, 2n, 3n, 4n]);
e.roadfolk_close(id);
assert.deepEqual(trapRecord(e), { kind: 0, expr: 0, fn: "#0" });

const p = e.blood_alloc(1024, 16) >>> 0;
assert(p);
mem.bytes(p, 1)[0] = 1;
assert.equal(e.probe_window(8), 1); // Window path.
assert.equal(e.probe_window(20000), 0); // Error text and kind.
assert.equal(api.rf_error_kind(), 5);
assert.deepEqual(seen, new Set([...symbols, "rf_wgpu_active"]));
console.log("PASS " + seen.size + " platform imports exercised with matching arity and JS types");
console.log("PASS std.hot sim.World ticks 1,2,3,4 and __blood_last_trap_ptr().kind = 0");
const calls = name => gl.calls.filter(c => c[0] === name);
assert.deepEqual(calls("bindAttribLocation").slice(0, 5).map(c => c.slice(2)),
  ["position", "texcoord", "color0", "normal", "extra"].map((name, i) => [i, name]));
assert.deepEqual(calls("blendFuncSeparate")[0].slice(1), [gl.ZERO, gl.ONE_MINUS_SRC_COLOR, gl.ZERO, gl.ONE]);
assert.deepEqual(calls("drawElements").slice(0, 2).map(c => c[3]), [gl.UNSIGNED_INT, gl.UNSIGNED_SHORT]);
assert(calls("vertexAttribPointer").some(c => c[1] === 2 && c[3] === gl.UNSIGNED_BYTE && !c[4]));
assert.equal(calls("blitFramebuffer").length, 4);
assert.equal(calls("renderbufferStorageMultisample").length, 4);
assert.equal(calls("generateMipmap").length, 4);
console.log("PASS headless and window, shader, uniforms, buffers, draws, textures, MSAA and Contact");

assert.equal(api.rf_init_window(p, 1, 8, 8, 1, 1), 1);
const tex = api.rf_texture_create(1, 1, p, 4, 0, 0, 0);
assert.equal(api.rf_texture_update(tex, 1, 0, 1, 1, p, 4, 0), 0);
assert.equal(api.rf_error_kind(), 6);
api.rf_texture_destroy(tex);
const target = api.rf_target_create(2, 3, 1, 4, 1);
assert(target);
api.rf_set_viewport(1, 2, 3, 4);
api.rf_set_scissor(2, 3, 4, 5);
const old = mem.view;
e.memory.grow(1);
assert.notEqual(mem.view, old);
assert.equal(api.rf_target_read_raw(target, 0, 0, 2, 3, p, 24), 1);
assert.deepEqual([...mem.bytes(p, 4)], [0, 2, 3, 42]);
assert.equal(mem.bytes(p, 24)[16], 2);
assert.equal(api.rf_bound_width(), 8);
assert.deepEqual(calls("viewport").at(-1).slice(1), [1, 2, 3, 4]);
assert.deepEqual(calls("bindFramebuffer").at(-1).slice(1), [gl.FRAMEBUFFER, null]);
assert.deepEqual(calls("enable").at(-1).slice(1), [gl.SCISSOR_TEST]);
assert.equal(api.rf_target_read_raw(target, 1, 0, 2, 3, p, 24), 0);
api.rf_target_bind(target);
assert.equal(api.rf_read_pixels(p, 24), 1);
assert.deepEqual([...mem.bytes(p, 4)], [2, 2, 3, 255]);
assert.equal(mem.bytes(p, 24)[16], 0);
api.rf_target_destroy(target);
assert.equal(api.rf_target_bind(target), 0);
assert.equal(api.rf_bound_width(), 8);
console.log("PASS memory growth, raw bottom-up alpha, opaque top-down screenshot and GL state restoration");

const controller = new AbortController();
const { signal } = controller;
listen(canvas, platform.event, signal);
const send = (target, type, fields) => target.dispatchEvent(Object.assign(new Event(type), fields));
send(win, "keydown", { code: "KeyA", key: "a" });
send(win, "keydown", { code: "KeyA", key: "a", repeat: true });
send(canvas, "mousedown", { clientX: 2, clientY: 3, button: 2 });
send(canvas, "wheel", { deltaX: 0, deltaY: -100, deltaMode: 0 });
send(win, "blur", {});
platform.resize(16, 16);
assert.equal(api.rf_poll_events(p, 2), 2n);
assert.deepEqual([...mem.ints.subarray(p / 4, p / 4 + 8)], [1, 65, 0, 0, 3, 97, 0, 0]);
assert.equal(api.rf_poll_events(p, 64), 8n);
const events = Array.from({ length: 8 }, (_, i) => {
  const at = p / 4 + i * 4;
  return [mem.ints[at], mem.ints[at + 1], mem.floats[at + 2], mem.floats[at + 3]];
});
assert.deepEqual(events, [[1, 65, 1, 0], [3, 97, 0, 0], [5, 1, 4, 6], [7, 0, 0, 1],
  [2, 65, 0, 0], [9, 0, 0, 0], [6, 1, 4, 6], [8, 0, 16, 16]]);
assert.equal(api.rf_poll_events(p, 1), 0n);

const slots = new Map();
win.localStorage = {
  getItem: key => slots.get(key) ?? null,
  setItem: (key, value) => slots.set(key, value),
  removeItem: key => slots.delete(key),
};
const autosaves = [];
const web = browserBridge(canvas, mem, true, signal, null, success => autosaves.push(success));
const bridgeSource = readFileSync(join(root, "pkg/page/page.blood"), "utf8");
assert.deepEqual(new Set(Object.keys(web)), new Set(bridgeSource.match(/rf_web_\w+/g)));
const beforeEpoch = BigInt(Date.now());
const epoch = web.rf_web_epoch_ms();
assert.equal(typeof epoch, "bigint");
assert.ok(beforeEpoch <= epoch && epoch <= BigInt(Date.now()));
const write = s => Number(mem.write(p, 800, s));
const key = write("test");
mem.bytes(p + 800, 3).set([0, 255, 42]);
assert.equal(web.rf_web_storage_write(p, key, p + 800, 3), 1);
assert.equal(slots.get("roadfolk/test"), "AP8q");
assert.equal(web.rf_web_storage_read(p, key), 3);
assert.equal(web.rf_web_storage_take(p + 900, 2), 0);
assert.equal(web.rf_web_storage_take(p + 900, 3), 1);
assert.deepEqual([...mem.bytes(p + 900, 3)], [0, 255, 42]);
web.rf_web_storage_remove(p, key);
assert.equal(web.rf_web_storage_read(p, key), -1);
assert.deepEqual(autosaves, []);
const auto = write("autosave.sav");
assert.equal(web.rf_web_storage_write(p, auto, p + 800, 3), 1);
const setItem = win.localStorage.setItem;
win.localStorage.setItem = () => { throw new Error("Quota exceeded"); };
assert.equal(web.rf_web_storage_write(p, auto, p + 800, 1), 0);
win.localStorage.setItem = setItem;
assert.deepEqual(autosaves, [true, false]);
assert.equal(slots.get("roadfolk/autosave.sav"), "AP8q");
web.rf_web_storage_remove(p, auto);
send(win, "paste", { clipboardData: { getData: () => "é" } });
assert.equal(web.rf_web_paste_len(), 2);
assert.equal(web.rf_web_paste_take(p, 2), 1);
assert.equal(mem.text(p, 2), "é");
const apiPage = win.roadfolk;
apiPage.focus({ near: [1, 2], to: [[3, 4]] });
assert.equal(web.rf_web_agent_focus(p, 64), 4);
assert.deepEqual([...mem.ints.subarray(p / 4, p / 4 + 4)], [1, 2, 3, 4]);
const save = apiPage.save(), full = apiPage.fullState();
assert.equal(web.rf_web_agent_requests(), 3);
assert.equal(web.rf_web_agent_requests(), 0);
web.rf_web_saved(p, write('{"tick":4}'), p + 800, 3);
assert.deepEqual(await save, { tick: 4, size: 3, base64: "AP8q" });
mem.floats.set([4, 8], (p + 800) / 4);
web.rf_web_snapshot(p, write('{"roads":{"paths":[1]},"walkGrid":[[1]]}'), p + 800, 1, 1, 0, 0, 1);
mem.floats.fill(0, (p + 800) / 4, (p + 808) / 4);
assert.deepEqual(apiPage.screen(0, 0), { x: 1, y: 2 });
assert.deepEqual(apiPage.walkGrid(), [[1]]);
assert.deepEqual(apiPage.state(), { roads: {} });
assert.deepEqual(await full, { roads: { paths: [1] } });
controller.abort();
assert.equal(win.roadfolk, undefined);
api.rf_close();
e.blood_free(p, 1024);
console.log("PASS argv, input queue, epoch milliseconds, save slots, paste and agent requests, focus and projection");
await import("./test_bakes.mjs");
await import("./test_gpu.mjs");
await testRecovery(binary);
await import("./test_game.mjs");
