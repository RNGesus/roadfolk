import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { lintAgentCommands } from "./lint-agent-commands.mjs";

test("routine shell tools keep Blood tests focused and verdict caching enabled", () => {
  const tools = new URL("./", import.meta.url);
  for (const file of readdirSync(tools, { recursive: true })) {
    if (!file.endsWith(".sh")) continue;
    const error = lintAgentCommands(readFileSync(new URL(file, tools), "utf8"));
    assert.equal(error, undefined, `tools/${file}: ${error}`);
  }
});

test("output files, option values and earlier targets do not narrow a suite", () => {
  for (const command of [
    "blood test .", "blood test ./", "blood test -k ''", "blood test pkg", "blood test ./apps/",
    "time blood test --slowest 5 --timeout 120 --skip-tag gpu",
    "blood test --release >>target/out 2>&1 || exit 1",
    "blood test live3d && BLOOD_JOBS=3 blood test --release",
    "xvfb-run -a /opt/bin/blood test --all-reaching | tail",
    "cd repo\nblood test \\\n --all-reaching # -k example",
    "blood test --db /tmp/store --engine native --all-reaching",
    "blood test --all-reaching; blood test -k smoke",
  ]) assert.match(lintAgentCommands(command), /package/, command);
});

test("cache overrides affect the relevant test invocation", () => {
  for (const command of [
    "BLOOD_NO_VERDICT_CACHE='1' blood test sim",
    'export BLOOD_NO_VERDICT_CACHE=1; blood test -k "a case"',
    "env BLOOD_NO_VERDICT_CACHE=1 blood test --tag gpu",
  ]) assert.match(lintAgentCommands(command), /caching/, command);
  for (const command of [
    "BLOOD_NO_VERDICT_CACHE=1 node check.mjs && blood test sim",
    "export BLOOD_NO_VERDICT_CACHE=1; unset BLOOD_NO_VERDICT_CACHE; blood test sim",
    "BLOOD_NO_VERDICT_CACHE=0 blood test pkg/sim",
  ]) assert.equal(lintAgentCommands(command), undefined, command);
});

test("tools/blood.py test launcher follows full-suite and verdict-cache rules", () => {
  for (const command of [
    "tools/blood.py test", "tools/blood.py test .", "./tools/blood.py test --all-reaching",
    "/opt/roadfolk/tools/blood.py test --release", "python3 -I tools/blood.py test --all-reaching",
    "python3 -I ./tools/blood.py test pkg",
    "time python3 -I tools/blood.py test --timeout 120 --skip-tag gpu",
  ]) assert.match(lintAgentCommands(command), /package/, command);
  for (const command of [
    "BLOOD_NO_VERDICT_CACHE=1 tools/blood.py test -k smoke",
    "export BLOOD_NO_VERDICT_CACHE=1; python3 -I tools/blood.py test sim",
    "BLOOD_NO_VERDICT_CACHE='1' ./tools/blood.py test --tag gpu",
  ]) assert.match(lintAgentCommands(command), /caching/, command);
  for (const command of [
    "tools/blood.py test -k smoke", "./tools/blood.py test pkg/sim",
    "python3 -I tools/blood.py test --tag gpu",
    "python3 -I /opt/roadfolk/tools/blood.py test --all-reaching --list",
    "tools/blood.py test --help", "tools/blood.py build native.main --release",
    "echo 'tools/blood.py test --all-reaching'",
    "BLOOD_NO_VERDICT_CACHE=0 python3 -I tools/blood.py test -k smoke",
    "tools/myblood.py test .", "tools/blood.pyc test .",
  ]) assert.equal(lintAgentCommands(command), undefined, command);
});

test("inspection, quoted text and filtered runs remain available", () => {
  for (const command of [
    "blood test --all-reaching --list", "blood test --help", "blood test --failed",
    "blood test --all-reaching --release pkg/walk", "blood test -k 'case; with | shell syntax'",
    "blood test --all-reaching --tag gpu", "blood test --release --timeout 300 -k smoke",
    "echo 'blood test --all-reaching' && node --test tools/test_patch_brief.mjs",
    "rg 'blood test' docs # blood test --release",
    "blood build native.main --release -o target/release/roadfolk",
  ]) assert.equal(lintAgentCommands(command), undefined, command);
});
