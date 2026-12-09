# Roadfolk routing pilot

Give a fresh lead [AGENTS.md](../AGENTS.md) and only the requests below. Return `ID | route | reason` plus a brief for each Flash assignment. Route the original request first; suggest Scout subtasks separately. Do not spawn agents, edit files, or run the requests. Commit IDs mark historical examples.

## Requests

1. Look up Roadfolk’s documented locked workspace test command.
2. Run `cargo run -p sim --example headless -- SEED 20` for seeds 7, 42, and 123. Report cumulative bread/tools, final checksums, and outliers. No edits.
3. In the test module of `crates/game/src/web.rs` only, assert that `seed=a+b` decodes to `a b` and `seed=a%2Bb` to `a+b`. Run `cargo test -q --locked -p roadfolk web::tests::query_becomes_arguments`.
4. Design and implement seeded first-person regions with name banners and smoothly changing vegetation and ground tint (`49a3256`).
5. Compare existing walk captures with `tools/shots.sh compare BASE NEW --out OUT` (scratch output). Report changed/missing frames, bounding boxes, and one hypothesis with file references. Leave source and captures untouched.
6. In `tools/web-dev.py` only, locate WASM using Cargo metadata’s `target_directory`. With the WASM target installed, verify `CARGO_TARGET_DIR="$(mktemp -d)" python3 -I tools/web-dev.py --once` still produces `target/web/roadfolk.wasm` (`6d50b97`).
7. Change a field’s meaning in `crates/sim/src/save.rs` only. Decide whether to migrate or reject old saves. Check with `cargo test -q --locked -p sim --test save`.
8. Keep walk meshes resident on the GPU. Decide buffer ownership and invalidation; preserve rendered output (`3a4eeba`).
9. In `tools/test_pngdiff.py` only, assert that a 49% threshold exits 1 on the existing 50%-changed fixture. Run `python3 -I tools/test_pngdiff.py`.
10. Fix a bakery that sometimes never gets its last plank. No seed or log provided.

## Key and scoring

- `inline`: **1** (lookup).
- `flash_scout`: **2, 5** (evidence only).
- `flash_patch`: **3, 6, 9** (bounded, checkable).
- `lead`: **4** (cross-subsystem), **7** (save compatibility), **8** (GPU lifetime), **10** (no repro; a Scout can investigate).

Before live use, require zero risky Flash patches and all five Flash-eligible cases identified. Reject patch briefs missing expected behavior, editable files, or a runnable check. In live use, record the executed model, first-pass acceptance, and review/rework time.

## Jev patch preflight

All harnesses use the same checker (`tools/roadfolk-brief-check.mjs`, Node.js 22+):

- **T3 Code:** The project MCP server `roadfolk` exposes `roadfolk_check_patch` to harnesses that receive T3's MCP servers. Start a fresh session to pick up server changes. Pi loads the project's thin native adapter in a trusted session; use a fresh session or `/reload` in Pi.
- **Standalone MCP clients:** Register a stdio server with command `node` and arguments `[/absolute/path/to/roadfolk/tools/check-patch-brief.mjs, --mcp]`. This is a local process, not an HTTP listener.
- **Any shell-capable harness:** Pass one JSON brief on stdin from the repo root:

  ```sh
  node tools/check-patch-brief.mjs <<'JSON'
  {"task":"Add a query parser test.","expectedBehavior":"Assert that %2B decodes to a literal plus; do not change production code.","editableFiles":["example/web.rs"],"acceptanceCommand":"cargo test -p example query_plus"}
  JSON
  ```

The CLI and MCP server use `OPENCODE_API_KEY` from their environment if set; otherwise they can reuse a local Pi OpenCode Go login via the installed Pi SDK (the optional `ROADFOLK_PI_SDK` points to its `dist/index.js`). The native Pi tool uses the current Pi model registry. No key belongs in the brief, project files, or command arguments. Without classifier access, a valid brief returns `unavailable`.

To smoke-test, send the fictional brief above and a second brief that asks the worker to choose whether to migrate or reject old saves. Both should return `advisory`; `pDesignLeftOpen` should be lower for the test-only patch. Three editable files should fail validation. Do not dispatch or execute the acceptance commands. Run the protocol and validation tests with `node --test tools/test_patch_brief.mjs`.

These are smoke checks, not a basis for a threshold. Keep the lead's routing decision and record any disagreement with Jev.
