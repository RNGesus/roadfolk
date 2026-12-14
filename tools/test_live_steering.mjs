import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { fileURLToPath } from "node:url";
import { gameState, select } from "./game-state.mjs";
import { walkTo } from "./walk-to.mjs";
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
    new Float32Array(buffer, 256).set(mode === "walk"
      ? [NaN, NaN, 32, 0, 16.4, 17.8, 645, 14]
      : [0, 0, 32, 0, 16, 17, 48, 14]);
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
  assert.deepEqual(await point("0,1"), { x: 26, y: 38 });
  assert.equal(await point("0,0"), null); // clipped by the walk camera
  assert.equal(await point("1,1"), null); // outside the CSS viewport
  publish("menu", 0, 0, 1);
  assert.equal(await point("0,1"), null);
  await assert.rejects(point("1,2);alert(1)"), /COL,ROW/);
  await assert.rejects(gameState({ session, path: "tool", screen: "1,2" }, run), /without a path/);
});

// A fresh observation is mandatory between presses. Advance a fake clock so stalls
// and timeouts are deterministic; replay imperfect turns instead of assuming exact FPS.
function fakeWalk(...poses) {
  const presses = [];
  let ms = 0, sampled = false;
  return {
    presses,
    now: () => ms,
    read() {
      sampled = true;
      const pose = poses.length > 1 ? poses.shift() : poses[0];
      return { mode: "walk", paused: true, player: { x: 0, y: 0, pitch: -0.15, heading: 0, tile: [0, 0], ...pose } };
    },
    press(keys, duration, remaining) {
      assert.ok(sampled);
      sampled = false;
      assert.ok(duration > 0 && duration <= 600 && duration < remaining);
      presses.push(keys.join("+"));
      ms += duration + 330;
    },
  };
}

test("walk levels pitch, turns, runs and corrects drift until within one step", async () => {
  const runner = fakeWalk({ pitch: 0.23, heading: 0.4 }, { heading: 0.4 }, {}, { x: 16, y: 3 },
    { x: 16, y: 3, heading: -0.15 }, { x: 33, tile: [2, 0] });
  const player = await walkTo({ session, target: "2,0", run: true }, runner);
  assert.deepEqual(player.tile, [2, 0]);
  assert.deepEqual(runner.presses, ["ArrowDown", "ArrowRight", "Shift+w", "ArrowRight", "Shift+w"]);
  const near = fakeWalk({ x: 20 }, { x: 34, tile: [2, 0] });
  await walkTo({ session, target: "2,0", within: 0 }, near);
  assert.deepEqual(near.presses, ["w"]);
});

test("face follows the shortest arc to a staggered odd row without moving", async () => {
  // From (36,0) to (9,-9√3) the bearing is 7π/6, just past the π wrap.
  const runner = fakeWalk({ x: 36, heading: Math.PI, pitch: -0.8 }, { x: 36, heading: Math.PI },
    { x: 36, heading: 7 * Math.PI / 6 });
  const player = await walkTo({ session, target: "0,1", face: true }, runner);
  assert.equal(player.x, 36);
  assert.deepEqual(runner.presses, ["ArrowUp", "ArrowLeft"]);
});

test("walk stops when blocked, on timeout and outside walk mode", async () => {
  const options = { session, target: "8,0" };
  const stuck = fakeWalk({});
  await assert.rejects(walkTo(options, stuck), error => /Blocked/.test(error.message) && error.player.x === 0);
  assert.ok(stuck.now() >= 4000 && stuck.now() < 5000);
  const slow = fakeWalk({}, { x: 4 });
  await assert.rejects(walkTo({ ...options, timeout: 1200 }, slow), /Timed out/);
  assert.deepEqual(slow.presses, ["w"]);
  await assert.rejects(walkTo(options, { ...fakeWalk(), read: () => ({ mode: "map" }) }), /first person/);
  await assert.rejects(walkTo({ session, target: "1,2;" }, fakeWalk()), /Usage/);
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
