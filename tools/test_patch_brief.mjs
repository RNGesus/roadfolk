import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { checkPatchBrief } from "./roadfolk-brief-check.mjs";

const entry = fileURLToPath(new URL("check-patch-brief.mjs", import.meta.url));
const brief = {
  task: "Add a query parser test.",
  expectedBehavior: "A percent-encoded plus decodes to a literal plus; no production change.",
  editableFiles: ["example/web.blood"],
  acceptanceCommand: "blood test example -k query_plus",
};

function run(args, input) {
  const child = spawnSync(process.execPath, [entry, ...args], {
    input, encoding: "utf8", timeout: 5000,
    env: { ...process.env, PATH: "", OPENCODE_API_KEY: "", ROADFOLK_PI_SDK: "" },
  });
  assert.ifError(child.error);
  assert.equal(child.stderr, "");
  return { code: child.status, messages: child.stdout.trim().split("\n").map(JSON.parse) };
}

test("CLI accepts a JSON brief without credentials and rejects invalid scope", () => {
  assert.deepEqual(run([], JSON.stringify(brief)), { code: 0, messages: [{ status: "unavailable" }] });
  for (const invalid of [
    { ...brief, editableFiles: ["a.blood", "b.blood", "c.blood"] },
    { ...brief, expectedBehavior: " \t" },
    { ...brief, transcript: "this field must not be sent or echoed" },
    { ...brief, acceptanceCommand: "blood test && echo cli-secret" },
    { ...brief, acceptanceCommand: "BLOOD_NO_VERDICT_CACHE=1 blood test -k cli-secret" },
  ]) {
    const result = run([], JSON.stringify(invalid));
    assert.equal(result.code, 2);
    assert.equal(result.messages[0].status, "invalid");
    assert.doesNotMatch(JSON.stringify(result), /must not be sent|cli-secret/);
  }
  assert.equal(run([], "not JSON").code, 2);
});

test("MCP negotiates stdio, lists the same checker and validates calls", () => {
  const message = (fields) => JSON.stringify({ jsonrpc: "2.0", ...fields });
  const input = [
    message({ id: 1, method: "initialize", params: { protocolVersion: "2025-03-26" } }),
    message({ method: "notifications/initialized" }),
    message({ id: 2, method: "tools/list" }),
    message({ id: 3, method: "tools/call", params: { name: "roadfolk_check_patch", arguments: brief } }),
    message({ id: 4, method: "tools/call", params: { name: "roadfolk_check_patch", arguments: {} } }),
    message({ id: 5, method: "tools/call", params: { name: "roadfolk_check_patch", arguments: { ...brief, acceptanceCommand: "blood test > mcp-secret.log" } } }),
    message({ id: 6, method: "tools/call", params: { name: "unknown" } }),
  ].join("\n") + "\n";
  const { code, messages } = run(["--mcp"], input);
  assert.equal(code, 0);
  assert.deepEqual(messages.map(({ id }) => id), [1, 2, 3, 4, 5, 6]);
  assert.equal(messages[0].result.protocolVersion, "2025-03-26");
  assert.equal(messages[1].result.tools[0].name, "roadfolk_check_patch");
  assert.deepEqual(messages[2].result.structuredContent, { status: "unavailable" });
  assert.deepEqual(JSON.parse(messages[2].result.content[0].text), messages[2].result.structuredContent);
  assert.equal(messages[3].result.isError, true);
  assert.equal(messages[3].result.structuredContent.status, "invalid");
  assert.equal(messages[4].result.isError, true);
  assert.equal(messages[4].result.structuredContent.status, "invalid");
  assert.doesNotMatch(JSON.stringify(messages[4]), /mcp-secret/);
  assert.equal(messages[5].error.code, -32602);
});

test("direct API receives only the validated brief and normalizes its answer", async (t) => {
  const original = process.env.OPENCODE_API_KEY;
  process.env.OPENCODE_API_KEY = "fake-test-key";
  t.after(() => {
    if (original === undefined) delete process.env.OPENCODE_API_KEY;
    else process.env.OPENCODE_API_KEY = original;
  });
  let response = { answers: { design_left_open: { type: "noul", noul: 0.1 } } };
  const fetch = t.mock.method(globalThis, "fetch", async () => Response.json(response));
  assert.equal((await checkPatchBrief({ ...brief, unexpected: "extra" })).status, "invalid");
  assert.equal(fetch.mock.callCount(), 0);
  for (const acceptanceCommand of [
    "blood test",
    "blood test --all-reaching",
    "blood test --all-reaching --release",
    "blood test --release",
    "blood test --skip-tag gpu",
    "BLOOD_JOBS=3 blood test",
    "BLOOD_NO_VERDICT_CACHE=1 blood test -k secret-cache-filter",
    "blood test && echo secret-chain-token",
    "blood test > secret-redirect.log",
    "blood test 2>&1",
  ]) {
    const result = await checkPatchBrief({ ...brief, acceptanceCommand });
    assert.equal(result.status, "invalid", acceptanceCommand);
    const output = JSON.stringify(result);
    assert.ok(!output.includes(acceptanceCommand), `echoed command: ${output}`);
    assert.doesNotMatch(output, /secret-cache-filter|secret-chain-token|secret-redirect\.log/);
  }
  assert.equal(fetch.mock.callCount(), 0);
  assert.deepEqual(await checkPatchBrief(brief), { status: "advisory", pDesignLeftOpen: 0.1 });
  const [url, options] = fetch.mock.calls[0].arguments;
  assert.equal(url, "https://opencode.ai/inference/go/systemone/v1/systemone");
  assert.equal(options.redirect, "error");
  const payload = JSON.parse(options.body);
  assert.deepEqual(payload.state, brief);
  assert.equal(payload.model, "jev-1.14");
  assert.equal(payload.questions.design_left_open.type, "noul");
  for (const acceptanceCommand of [
    "blood test example",
    "blood test pkg/sim/save_tests.blood",
    "blood test -k 'personal boat'",
    "blood test -k 'a && b > c'",
    "blood test --tag gpu",
    "blood test --list",
    "blood test --failed",
    "blood check",
    "blood lint",
    "node --test tools/test_patch_brief.mjs",
  ]) {
    assert.deepEqual(await checkPatchBrief({ ...brief, acceptanceCommand }), { status: "advisory", pDesignLeftOpen: 0.1 });
  }
  response = { answers: { design_left_open: { type: "noul", noul: 2 } } };
  assert.deepEqual(await checkPatchBrief(brief), { status: "unavailable" });
});
