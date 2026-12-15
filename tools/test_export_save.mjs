import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { browserError, decodeSave, exportArgs, exportSave } from "./export-save.mjs";
import { gameState } from "./game-state.mjs";

const session = "scout";
// Values from the page's realm have its own prototypes; compare them as JSON, as agent-browser sees them.
const plain = value => JSON.parse(JSON.stringify(value));
const world = Buffer.concat([Buffer.from("RFWORLD"), Buffer.from([1, 0, 0, 0, 9, 9, 9])]);
const reply = { tick: 4321, seed: "18446744073709551615", buildings: 4, roads: 3, flags: 4, size: world.length, base64: world.toString("base64") };

test("export-save takes a session and an output path, and nothing else", () => {
  assert.deepEqual(exportArgs(["--session", session, "--out", "target/steer/final.rfworld"]),
    { session, out: "target/steer/final.rfworld", timeout: 15000 });
  assert.equal(exportArgs(["--out", "x", "--session", session, "--timeout", "500"]).timeout, 500);
  for (const args of [[], ["--session", session], ["--out", "x"], ["--session", session, "--out", "x", "extra"],
    ["--session", session, "--out", "x", "--timeout", "0"], ["--session", session, "--out", "x", "--timeout", "soon"]]) {
    assert.throws(() => exportArgs(args), /Usage: node tools\/export-save.mjs/);
  }
  assert.throws(() => exportArgs(["--session", session, "--out", "x", "--format", "json"]), /Unknown option/);
});

test("export-save asks the page once, writes the decoded bytes and reports path, tick, seed and size", () => {
  const writes = [];
  const result = exportSave({ session, out: "target/steer/final.rfworld", timeout: 900 }, (name, timeout, expression) => {
    assert.equal(name, session);
    assert.equal(timeout, 900);
    assert.match(expression, /window\.roadfolk\.save\(\)/);
    return reply;
  }, (path, bytes) => writes.push([path, Buffer.from(bytes)]));
  assert.deepEqual(writes, [["target/steer/final.rfworld", world]]);
  assert.deepEqual(result, { path: "target/steer/final.rfworld", tick: 4321, seed: "18446744073709551615", size: world.length,
    buildings: 4, roads: 3, flags: 4 });
});

test("export-save refuses missing ?agent, odd replies and anything but a whole world save", () => {
  const fail = (value, pattern) => assert.throws(() => exportSave({ session, out: "x" }, () => value, () => assert.fail("wrote")), pattern);
  fail(null, /Open Roadfolk with \?agent/);
  fail(undefined, /Open Roadfolk with \?agent/);
  fail({ ...reply, base64: 5 }, /Unexpected reply/);
  fail({ ...reply, seed: 7 }, /Unexpected reply/);
  fail({ ...reply, seed: "7;x" }, /Unexpected reply/);
  fail({ ...reply, tick: 1.5 }, /Unexpected reply/);
  fail({ ...reply, size: world.length + 1 }, /expected/);
  fail({ ...reply, base64: Buffer.from("RFSAVE1\n").toString("base64"), size: 8 }, /RFWORLD/);
  assert.deepEqual(decodeSave(reply), world);
  assert.equal(browserError({ stdout: JSON.stringify({ success: false, error: "Evaluation error: no game frame" }) }), "Evaluation error: no game frame");
  assert.equal(browserError({ stdout: "not json" }), "");
  assert.equal(browserError(new Error("x")), "");
});

test("state --full asks for fullState on each poll and is refused with --screen", async () => {
  const expressions = [];
  const roads = await gameState({ session, path: "roads", full: true, wait: "state.tick > 1" }, (name, timeout, expression) => {
    expressions.push(expression);
    return { tick: expressions.length, roads: { segments: 1, paths: [{ ends: [[1, 2], [3, 4]], path: [[1, 2], [2, 3], [3, 4]] }] } };
  });
  assert.equal(expressions.length, 2);
  assert.ok(expressions.every(e => /fullState\(\)/.test(e)));
  assert.deepEqual(roads.paths[0].ends, [[1, 2], [3, 4]]);
  await assert.rejects(gameState({ session, screen: "1,1", full: true }, () => ({})), /without a path, --full/);
});

// Load web/roadfolk.js as the browser would, with fake timers and Wasm memory.
function page(search) {
  const env = {};
  const buffer = new ArrayBuffer(4096);
  const timers = new Map();
  let nextTimer = 1;
  const canvas = { addEventListener() {}, getBoundingClientRect: () => ({ left: 0, top: 0, right: 640, bottom: 480 }) };
  const context = {
    window: { addEventListener() {} }, innerWidth: 640, innerHeight: 480, location: { search },
    document: { getElementById: () => canvas }, wasm_memory: { buffer },
    miniquad_add_plugin: plugin => plugin.register_plugin({ env }),
    URLSearchParams, TextEncoder, TextDecoder, btoa, load() {}, fetch: () => new Promise(() => {}),
    setTimeout: (fn) => { timers.set(nextTimer, fn); return nextTimer++; },
    clearTimeout: (id) => timers.delete(id),
  };
  runInNewContext(readFileSync(new URL("../web/roadfolk.js", import.meta.url), "utf8"), context);
  const put = (at, bytes) => { new Uint8Array(buffer).set(bytes, at); return bytes.length; };
  const publish = (sample) => {
    const len = put(0, new TextEncoder().encode(JSON.stringify(sample)));
    env.roadfolk_snapshot(0, len, 3072, 1, 1, 0, 0, 1);
  };
  const saved = (meta, data) => {
    const metaLen = put(0, new TextEncoder().encode(JSON.stringify(meta)));
    env.roadfolk_saved(0, metaLen, 2048, put(2048, data));
    new Uint8Array(buffer).fill(0); // Wasm memory may be reused right after the call
  };
  // The page's own start-up polls (build.json) also use timers; fire only the request timeouts.
  const expire = () => { for (const [id, fn] of [...timers]) { timers.delete(id); fn(); } };
  return { env, roadfolk: context.window.roadfolk, publish, saved, timers, expire, pending: () => timers.size };
}

test("save() is a request the next frame answers with the world bytes, base64", async () => {
  const { env, roadfolk, saved } = page("?seed=7&walk&agent");
  assert.equal(env.roadfolk_agent_requests(), 0, "nothing asked, nothing to do");
  const first = roadfolk.save();
  const second = roadfolk.save();
  assert.equal(env.roadfolk_agent_requests(), 1, "one save bit for both callers");
  assert.equal(env.roadfolk_agent_requests(), 0, "reading clears the requests");
  saved({ tick: 300, seed: "7", buildings: 2, roads: 1, flags: 2 }, world);
  for (const result of await Promise.all([first, second])) {
    assert.deepEqual(plain(result), { tick: 300, seed: "7", buildings: 2, roads: 1, flags: 2, size: world.length, base64: world.toString("base64") });
  }
  saved({ tick: 301, seed: "7" }, world); // an answer nobody waits for is dropped
});

test("fullState() resolves with roads.paths while state() stays small", async () => {
  const { env, roadfolk, publish } = page("?agent");
  const sample = { mode: "walk", tick: 5, roads: { segments: 1, flags: 2, disconnected: 0, start: null } };
  publish(sample);
  const full = roadfolk.fullState();
  assert.equal(env.roadfolk_agent_requests(), 2);
  const paths = [{ ends: [[32, 33], [33, 37]], path: [[32, 33], [32, 34], [33, 35], [33, 36], [33, 37]] }];
  publish({ ...sample, tick: 6, roads: { ...sample.roads, paths }, walkGrid: [[1]] });
  const got = plain(await full);
  assert.equal(got.tick, 6);
  assert.deepEqual(got.roads.paths, paths);
  assert.equal(Object.hasOwn(got, "walkGrid"), false);
  assert.equal(Object.hasOwn(roadfolk.state().roads, "paths"), false);
  assert.equal(roadfolk.state().tick, 6);
});

test("an unanswered request fails after its timeout instead of hanging", async () => {
  const { env, roadfolk, saved, expire } = page("?agent");
  const request = roadfolk.save();
  expire();
  await assert.rejects(request, /no game frame answered save\(\)/);
  assert.equal(env.roadfolk_agent_requests(), 1, "the bit is still read and cleared once");
  saved({ tick: 1, seed: "7" }, world); // a late answer after the timeout is harmless
});

test("without ?agent there is no window.roadfolk and the game never sees a request", () => {
  const { env, roadfolk } = page("?seed=7&walk");
  assert.equal(roadfolk, undefined);
  assert.equal(env.roadfolk_agent_requests(), 0);
  env.roadfolk_saved(0, 0, 0, 0);
  env.roadfolk_snapshot(0, 0, 0, 0, 0, 0, 0, 1);
});
