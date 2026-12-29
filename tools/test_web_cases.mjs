import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { gameIds, selectCases } from "../web/test_cases.mjs";

test("game selection prefers exact names and keeps repeated scenarios addressable", () => {
  assert.deepEqual(selectCases(gameIds, []), gameIds);
  assert.deepEqual(selectCases(gameIds, ["-k", "tofu"]), ["tofu"]);
  assert.deepEqual(selectCases(gameIds, ["-k", "lineup:tofu"]), ["lineup:tofu"]);
  assert.deepEqual(selectCases(gameIds, ["-k", "capture:"]),
    ["capture:dig", "capture:screenshot", "capture:benchmark"]);
  for (const args of [["-k"], ["-k", ""], ["-k", "missing-case"], ["--list", "play"], ["--typo"]]) {
    assert.throws(() => selectCases(gameIds, args));
  }
});

test("listing and JS-only cases need neither a probe nor a game build", () => {
  const run = (script, ...args) => execFileSync(process.execPath,
    [fileURLToPath(new URL("../web/" + script, import.meta.url)), ...args],
    { encoding: "utf8", env: { PATH: "", ROADFOLK_WASM: "/missing.wasm" } }).trim().split("\n");
  assert.deepEqual(run("test_game.mjs", "--list"), gameIds);
  assert.deepEqual(run("test_abi.mjs", "--list"), ["abi", "bakes", "gpu", "recovery", ...gameIds]);
  const output = run("test_abi.mjs", "-k", "bakes");
  assert.equal(output.length, 1);
  assert.match(output[0], /^PASS browser bake cache/);
});
