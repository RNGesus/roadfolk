# Roadfolk agent routing

Route each subtask and record one reason. The lead decides behavior and reviews results.

| Route | Send it here when… |
| --- | --- |
| `inline` | One lookup or trivial non-behavioral edit; delegation adds overhead. |
| `flash_scout` | Evidence only: repro, code trace, seed sweep, test output, or screenshot diff. |
| `flash_patch` | One outcome in one subsystem, at most two named editable files, agreed behavior, and a runnable local check. |
| `lead` | Ambiguous or cross-subsystem changes, or any change to save compatibility, dispatch rules, determinism, or GPU behavior, regardless of size. Split off evidence or tests for agreed behavior. |

**Dispatch.** Pin both Flash roles to Pi’s `opencode-go/deepseek-v4.1-flash` with `thinking: max`. If unavailable, tell the user and keep it with the lead. Brief with inputs, deliverable, and check; for patches include the file allowlist and expected behavior. Reproduce bugs before fixing when feasible. No secrets.

**Patch preflight (advisory pilot).** After applying the routing rules, call `roadfolk_check_patch` on each proposed `flash_patch` brief before dispatch. If the harness doesn't expose the tool, run `node tools/check-patch-brief.mjs` from the repo root and pass the brief as one JSON object on stdin. The fields are `task`, `expectedBehavior`, `editableFiles`, and `acceptanceCommand`. Send only the sanitized brief (no secrets, source text, logs, or transcript). Correct invalid briefs; record the score or `unavailable` alongside the routing reason. The score never overrides a lead-only rule or grants permission to dispatch.

**Limits.** Scouts are read/test-only and write scratch artifacts only; leave tracked files untouched. Patch workers get separate worktrees. No pushing, merging, or redelegating. Start with two concurrent workers max and one retry per task. Hand back if scope grows, a design choice is needed, or the same check fails twice.

**Accept.** Require commands, results, and uncertainties. The lead checks the full diff (including new files) against scope and reruns the acceptance check. For Rust use `cargo test -q --locked --workspace`; see [README](README.md#testing) for walk and screenshot checks.

This is guidance, not T3 enforcement. See the [dry-run pilot](docs/agent-routing-pilot.md).
