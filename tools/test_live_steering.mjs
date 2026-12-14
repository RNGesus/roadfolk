import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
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
