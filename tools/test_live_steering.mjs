import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { gameState, select } from "./game-state.mjs";
import { askJev } from "./jev.mjs";

const state = { tick: 0, player: { x: 1 }, buildings: [{ progress: 0 }], hover: null };
const session = "scout";

test("select handles objects, array indices, null and zero but not missing or inherited properties", () => {
  assert.equal(select(state), state);
  assert.equal(select(state, "player.x"), 1);
  assert.equal(select(state, "buildings.0.progress"), 0);
  assert.equal(select(state, "hover"), null);
  for (const path of ["buildings.1", "player.constructor", "hover.x"]) {
    assert.throws(() => select(state, path), /Unknown state path/);
  }
});

test("wait tolerates startup, polls full snapshots and filters only the match", async () => {
  const replies = [null, state, { ...state, tick: 20 }];
  const tick = await gameState({ session, path: "tick", wait: "state.tick >= 20" }, (name) => {
    assert.equal(name, session);
    return replies.shift();
  });
  assert.equal(tick, 20);
  assert.equal(replies.length, 0);
});

test("wait times out and bad predicates do not silently succeed", async () => {
  const run = () => state;
  await assert.rejects(gameState({ session, wait: "state.tick > 20", timeout: 15 }, run), /Timed out/);
  assert.equal(await gameState({ session, wait: "s => s.tick === 0" }, run), state);
  await assert.rejects(gameState({ session, wait: "state.player" }, run), /boolean expression/);
  await assert.rejects(gameState({ session }, () => null), /No state/);
});

test("--screen uses the sampled terrain positions, view scale and CSS viewport, not backing pixels", async () => {
  const env = {};
  const buffer = new ArrayBuffer(512);
  const canvas = {
    addEventListener() {},
    getBoundingClientRect: () => ({ left: 10, top: 20, right: 650, bottom: 500 }),
  };
  const window = { devicePixelRatio: 2, addEventListener() {} };
  const page = {
    window, innerWidth: 640, innerHeight: 480, location: { search: "?agent" },
    document: { getElementById: () => canvas }, wasm_memory: { buffer },
    miniquad_add_plugin: plugin => plugin.register_plugin({ env }),
    URLSearchParams, TextEncoder, TextDecoder, load() {},
  };
  runInNewContext(readFileSync(new URL("../web/roadfolk.js", import.meta.url), "utf8"), page);
  const run = (name, timeout, expression = "window.roadfolk.state()") => {
    assert.equal(name, session);
    return JSON.parse(JSON.stringify(runInNewContext(expression, page)));
  };
  const point = screen => gameState({ session, screen }, run);
  const publish = (mode, ox, oy, scale, extra = {}) => {
    const bytes = new TextEncoder().encode(JSON.stringify({ mode, ...extra }));
    new Uint8Array(buffer).set(bytes);
    new Float32Array(buffer, 256).set([0, 0, 32, 0, 16, 17, 48, 14]);
    env.roadfolk_snapshot(0, bytes.length, 256, 2, 2, ox, oy, scale);
    new Uint8Array(buffer).fill(0);
  };
  await assert.rejects(point("1,1"), /No state/);
  publish("map", -20, 50, 1.5);
  assert.deepEqual(await point("1,1"), { x: 62, y: 91 });
  assert.equal(await point("0,0"), null);
  assert.equal(await point("2,0"), null);
  publish("map", 500, 300, 3);
  assert.deepEqual(await point("0,1"), { x: 558, y: 371 });
  assert.equal(await point("1,1"), null);
  publish("walk", 0, 0, 1, {
    keepAll: ["Bread"], keepAllTargets: { Bread: { x: 25.8, y: 30 }, Fish: { x: 635, y: 15 } },
  });
  assert.deepEqual(await gameState({ session, path: "keepAllTargets" }, run), { Bread: { x: 36, y: 50 } });
  assert.deepEqual(await gameState({ session, path: "keepAllTargets.Bread" }, run), { x: 36, y: 50 });
  assert.deepEqual(await gameState({ session, path: "keepAll" }, run), ["Bread"]);
  assert.equal(await point("0,1"), null);
  await assert.rejects(point("1,2);alert(1)"), /COL,ROW/);
  await assert.rejects(gameState({ session, path: "tool", screen: "1,2" }, run), /without a path/);
});

test("Jev CLI is unavailable without credentials and never echoes input", () => {
  const entry = fileURLToPath(new URL("jev-ask.mjs", import.meta.url));
  const child = spawnSync(process.execPath, [entry, "Busy?", "Many sites", "Few sites"], {
    input: JSON.stringify(state), encoding: "utf8", timeout: 5000,
    env: { ...process.env, PATH: "", OPENCODE_API_KEY: "", ROADFOLK_PI_SDK: "" },
  });
  assert.equal(child.status, 0);
  assert.equal(child.stderr, "");
  assert.deepEqual(JSON.parse(child.stdout), { status: "unavailable" });
});

test("shared classifier forwards a typed question and suppresses provider errors", async () => {
  const question = { instructions: "Busy?", criteria: { true: "Many sites", false: "Few sites" } };
  const piRegistry = {
    findOfType: () => ({}),
    classify: async (_, payload) => {
      assert.deepEqual(payload, { state, questions: { check: { ...question, type: "bool" } } });
      return { stopReason: "stop", answers: { check: { type: "bool", probability: 0 } } };
    },
  };
  assert.deepEqual(await askJev(state, "check", question, { piRegistry }), { status: "advisory", p: 0 });
  piRegistry.classify = async () => { throw new Error("do not echo"); };
  assert.deepEqual(await askJev(state, "check", question, { piRegistry }), { status: "unavailable" });
});
