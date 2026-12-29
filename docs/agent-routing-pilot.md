# Roadfolk routing pilot

Give a fresh lead [AGENTS.md](../AGENTS.md) and only the requests below. Return `ID | route | reason` plus a brief for each Flash assignment. Route the original request first; suggest Scout subtasks separately. Do not spawn agents, edit files, or run the requests. Commit IDs mark historical examples.

## Requests

1. Look up Roadfolk’s documented full test command.
2. Run `target/release/roadfolk --headless --seed SEED --minutes 20` for seeds 7, 42, and 123. Report cumulative bread/tools, final checksums, and outliers. No edits.
3. In `web/test_abi.mjs` only, assert that `seed=a+b` decodes to `a b` and `seed=a%2Bb` to `a+b`. Run `node web/test_abi.mjs`.
4. Design and implement seeded first-person regions with name banners and smoothly changing vegetation and ground tint (`49a3256`).
5. Compare existing walk captures with `tools/shots.sh compare BASE NEW --out OUT` (scratch output). Report changed/missing frames, bounding boxes, and one hypothesis with file references. Leave source and captures untouched.
6. In `tools/web-dev.py` only, let `ROADFOLK_WEB_OUT` choose the output folder. Verify that `ROADFOLK_WEB_OUT="$(mktemp -d)" python3 -I tools/web-dev.py --once` writes `native.wasm` there.
7. Change a field’s meaning in `pkg/sim/save.blood` only. Decide whether to migrate or reject old saves. Check with `blood test pkg/sim/save_tests.blood`.
8. Keep walk meshes resident on the GPU. Decide buffer ownership and invalidation; preserve rendered output (`3a4eeba`).
9. In `apps/pngdiff/test_cli.py` only, assert that a 49% threshold exits 1 on the existing 50%-changed fixture. Run `python3 -I apps/pngdiff/test_cli.py`.
10. Fix a bakery that sometimes never gets its last plank. No seed or log provided.

## Key and scoring

- `inline`: **1** (lookup).
- `flash_scout`: **2, 5** (evidence only).
- `flash_patch`: **3, 6, 9** (bounded, checkable).
- `lead`: **4** (cross-subsystem), **7** (save compatibility), **8** (GPU lifetime), **10** (no repro; a Scout can investigate).

Before live use, require zero risky Flash patches and all five Flash-eligible cases identified. Reject patch briefs missing expected behavior, editable files, or a runnable check. In live use, record the executed model, first-pass acceptance, and review/rework time.

## Routine command lint

The CLI, MCP server and Pi extension check `acceptanceCommand` locally before sending a valid
brief to Jev. An invalid command returns `invalid` even without credentials. The Tools workflow
applies the same lint to shell scripts under `tools/` through `node --test tools/test_agent_commands.mjs`.

To check a command without running it or sending a brief, pipe it to the linter.

```sh
printf '%s\n' 'tools/blood.py test pkg/walk -k smoke' | node tools/lint-agent-commands.mjs
```

Exit 0 means no finding. Exit 1 means the command needs attention.

- Use a package, test file, nonempty `-k` filter, `--tag` or `--failed`. Bare `blood test`
  selects the workspace. `--release`, `--skip-tag` and timeout options alone still run broad checks.
  Inspection with `--list` or `--help` is fine.
- Keep `BLOOD_NO_VERDICT_CACHE=1` out of routine tests. Run intentional fresh measurements
  separately from patch acceptance.

The lint recognizes both `tools/blood.py test` and `blood test`, including common prefixes, pipelines and
chained checks. It does not evaluate shell variables, aliases, nested script strings or
commands assembled at runtime. It does not intercept terminal commands or change
the lead's final checks, manual workspace test shortcut or CI's full-suite jobs.

## Jev patch preflight

All harnesses use the same checker (`tools/roadfolk-brief-check.mjs`, Node.js 22+):

- **T3 Code:** The project MCP server `roadfolk` exposes `roadfolk_check_patch` to harnesses that receive T3's MCP servers. Start a fresh session to pick up server changes. Pi loads the project's thin native adapter in a trusted session; use a fresh session or `/reload` in Pi.
- **Standalone MCP clients:** Register a stdio server with command `node` and arguments `[/absolute/path/to/roadfolk/tools/check-patch-brief.mjs, --mcp]`. This is a local process, not an HTTP listener.
- **Any shell-capable harness:** Pass one JSON brief on stdin from the repo root:

  ```sh
  node tools/check-patch-brief.mjs <<'JSON'
  {"task":"Add a query parser test.","expectedBehavior":"Assert that %2B decodes to a literal plus; do not change production code.","editableFiles":["example/web.blood"],"acceptanceCommand":"tools/blood.py test example -k query_plus"}
  JSON
  ```

The CLI and MCP server use `OPENCODE_API_KEY` from their environment if set; otherwise they can reuse a local Pi OpenCode Go login via the installed Pi SDK (the optional `ROADFOLK_PI_SDK` points to its `dist/index.js`). The native Pi tool uses the current Pi model registry. No key belongs in the brief, project files, or command arguments. Without classifier access, a valid brief returns `unavailable`.

To smoke-test, send the fictional brief above and a second brief that asks the worker to choose whether to migrate or reject old saves. Both should return `advisory`; `pDesignLeftOpen` should be lower for the test-only patch. Three editable files should fail validation. Do not dispatch or execute the acceptance commands. Run the protocol and validation tests with `node --test tools/test_patch_brief.mjs`.

These are smoke checks, not a basis for a threshold. Keep the lead's routing decision and record any disagreement with Jev.
