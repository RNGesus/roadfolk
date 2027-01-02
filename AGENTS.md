# Roadfolk agent routing

Route each subtask and record one reason. The lead decides behavior and reviews results.

| Route | Send it here when… |
| --- | --- |
| `inline` | One lookup or trivial non-behavioral edit; delegation adds overhead. |
| `flash_scout` | Evidence only: repro, code trace, seed sweep, test output, or screenshot diff. |
| `flash_patch` | One outcome in one subsystem, at most two named editable files, agreed behavior, and a runnable local check. |
| `art_review` | Independent visual review of 3D modelling and shading changes before recommending them for use. |
| `lead` | Ambiguous or cross-subsystem changes, or any change to save compatibility, dispatch rules, determinism, or GPU behavior, regardless of size. Split off evidence or tests for agreed behavior. |

**Dispatch.** Pin both Flash roles to Pi’s `opencode-go/deepseek-v4.1-flash` with `thinking: max`. If unavailable, tell the user and keep it with the lead. Brief with inputs, deliverable, and check; for patches include the file allowlist and expected behavior. Reproduce bugs before fixing when feasible. No secrets.

**Art review.** Use Claude Opus 5.6 (`claude-opus-5-6`) at high effort for `art_review`. Give the reviewer matched before-and-after captures at gameplay scale and close up, including several angles where applicable. Ask for specific examples of any changes to the painted style, silhouette, highlights and shadows. Keep the review read-only. If Opus is unavailable, tell the user and leave the review pending.

**Patch preflight.** After applying the routing rules, call `roadfolk_check_patch` on each proposed `flash_patch` brief before dispatch. If the harness doesn't expose the tool, run `node tools/check-patch-brief.mjs` from the repo root and pass the brief as one JSON object on stdin. The fields are `task`, `expectedBehavior`, `editableFiles`, and `acceptanceCommand`. Send only the sanitized brief (no secrets, source text, logs, or transcript).

Correct invalid briefs before dispatch. The local [command lint](docs/agent-routing-pilot.md#routine-command-lint) rejects broad Blood tests and explicit verdict-cache bypasses in patch acceptance commands. Jev's design score remains advisory. Record the score or `unavailable` alongside the routing reason. The score never overrides a lead-only rule or grants permission to dispatch.

**Limits.** Scouts are read/test-only and write scratch artifacts only; leave tracked files untouched. Patch workers get separate worktrees. No pushing, merging, or redelegating. Start with two concurrent workers max and one retry per task. Hand back if scope grows, a design choice is needed, or the same check fails twice.

**Lead coordination.** Keep branch changes in the assigned worktree. If the root checkout is shared, use a dedicated worktree for branch work. Read-only checks can inspect a Git ref directly.
Update only active worktrees in scope. Leave unrelated or inactive checkouts and local edits alone unless the user explicitly includes them. If scope is unclear, confirm it before moving a branch.
Before asking the user, check the relevant child’s latest replies and pending questions. Carry an existing answer into the brief and ask again only if a new decision is needed.

**Accept.** Require commands, results, and uncertainties. The lead checks the full diff (including new files) against scope and reruns the focused acceptance check. For full Blood suites, follow the handoff policy below.

## Code Review Rules

For read-only reviews and before marking a change ready, use
[evidence-review](.agents/skills/evidence-review/SKILL.md) for separate
correctness and simplicity passes. Use focused quick cases for the relevant risks below.
Leave slow coverage to the local nightly task and flag any missing hardware coverage in the handoff.

- **Simulation, dispatch and placement:** check determinism by replaying the same seed and commands with and without a mid-job save/reload. Compare save bytes and checksums, but also check derived sites, reservations and promised deliveries: a portal can move before the checksum changes. For changes to world generation or save interpretation, verify compatibility by continuing an older save.
- **Launch modes and saving:** use isolated saves. Check that failed resumes and previews cannot overwrite a good slot through manual save, autosave, quit or browser page exit. Then start or load a real game and verify it saves normally.
- **Input:** try cancellation and confirmation in the same frame, and a press that spans focus loss or a switch between map and walk. Check the next click as well as the cancelled action.
- **Staged rendering:** interrupt a bake or load an earlier state. Before the replacement finishes, check that picking and collision agree with what is visible. Fully prepared captures skip this interval.
- **Browser performance:** follow the [comparison checks](docs/browser-performance.md#reviewing-performance-changes) for the path players use.

Keep stand-in visuals separate from finished art. Code review does not replace the independent `art_review` route above.

## Native Blood workflow

- Keep repository tooling Python- and Perl-free. Write native tools in Blood, keep shell launchers thin, and use JavaScript for browser integration and Node tests. Run `tools/blood run tools/check-tooling.blood` for the same check as CI.

Work at the checkout root. Install Blood 0.0.30, Clang and LLD (LLVM 22), Mesa EGL/GLES3
and X11 headers on Linux. Use the default compiler and linker. Run `blood --version` and
`tools/sync-blood-skill.sh --strict` to check the pinned version and link its local skill.
See the [migration report](docs/blood-migration-experiment.md).

- Use `tools/blood` in place of `blood` for local tests, checks and builds, including delegated work. It keeps verdict caching on for tests and limits workers on a busy machine. Use the installed `blood` directly for deliberate uncached profiling or cache investigations.
- **During development** run the affected quick case or package (`tools/blood test <package> -k <case> --skip-tag slow` or `tools/blood test <package> --skip-tag slow`). Use check and lint as relevant. Add `--slowest 5` to an already planned run to locate expensive tests.
- **Slow tests** run [nightly](docs/performance.md#test-timings). They are optional during development and PR review. To investigate a failure, run the specific case without `--skip-tag slow`.
- For native fixtures that read an empty store and never advance the clock, use `Clock.Fixed` and `SaveStore.Empty`. The latter fails on writes. Use the stateful mocks for tests of clock changes, saving and deletion. Check cache eligibility by repeating the affected debug case with `--json`.
- **On a busy machine** stagger heavy jobs within your team. The launcher sets `BLOOD_JOBS` to at most 3 when one-minute load reaches half the available CPU count. An explicit `BLOOD_JOBS` takes precedence.
- **Before handoff** for native game or test changes the lead runs `tools/blood quick` (check, lint and debug tests excluding slow cases). Use the relevant tool or docs checks for tooling-only or docs-only changes. Reserve `tools/blood handoff` for full verification on a GPU host before release or on request. Use `handoff --fresh` to investigate a suspect result.
- Start with `tools/blood run native.main`. For [reusable native binaries](README.md#release-builds), including new tools, use `tools/build ENTRY NAME`. Resolve the binary once per batch. The launcher checks the inputs and reuses an unchanged build.
- Linked worktrees automatically reuse finished binaries, Wasm, gzip and the ABI probe. Keep using this checkout's own paths. Use `ROADFOLK_BUILD_CACHE=0` for fresh build measurements or cache investigations. Blood reuses eligible debug verdicts locally. Individual test commands still run GPU and other host-dependent cases.
- Use `tools/test-walk.sh` for scripted play. Select one case with `--scenario settlement`, `dig` or `portal`. Append `--full DIR` only for PNGs. For references use `tools/shots.sh capture DIR --only demo walk-lineup` in an empty directory. Omit `--only` for the full set. These scripts and `tools/variants` reuse the game automatically. Set `ROADFOLK_BIN` only to select a specific build and bypass validation.
- Use `tools/capture` for individual captures. See the [art review examples](README.md#game-views-and-art) for `--debug-parts` and `tools/turntable`. Linked worktrees share validated bakes for byte-identical games. Different builds have separate caches. Group views by build, use `--screenshot-count` for consecutive frames and pass variants together to `tools/variants` so identical settings render once. Use `--jobs 1` under load.
- Keep one `tools/web-dev` watcher per checkout during browser edits (WebGPU on HTTPS or loopback). The watcher and `--once` reuse verified Wasm and gzip across runs. Use `--once` to publish `target/web/`. For a module alone use `tools/build --wasm nativeweb nativeweb.wasm`. The browser game tests use that cache automatically.
- During browser test iteration, use `node web/test_abi.mjs --list` and `node web/test_abi.mjs -k <case>` (for example `-k lineup:missing` or `-k gpu`). Run without arguments for the full suite. See [case selection](web/README.md#verification).
- Check GPU trial counts with `node tools/webgpu/run.mjs all --plan`. Use `play --quick` or `captures --scenes map` for iteration. Use matched before/after runs for [performance claims](docs/webgpu/README.md#reproduce).

## Context cost

Most tokens go to resending long threads, not to screenshots. Check with `tools/token-report`.

- **One art round per thread.** The lead dispatches each modelling or review round to a fresh thread. The thread returns a summary and a path to its final images. The lead opens only crops of them, never the full reference set. Keep reference sheets in the thread that does the work.
- **Shrink before reading.** Crop or downscale images to the part under review before reading them (`magick in.png -crop WxH+X+Y out.png`).

## Live steering

Drive the running game only when a script can't reach the state you need: an unreproduced bug, a sequence of inputs, or browser- or GPU-specific behavior. Judging feel is the user's job. Setup and commands are in [docs/live-steering.md](docs/live-steering.md).

- **Steer from state, not pixels.** Read the game's JSON state after each step. Take a screenshot only at checkpoints, cropped to the area that matters, and at most 10 per session.
- **Use a scout.** Steering is `flash_scout` work in its own Pi thread (`opencode-go/deepseek-v4.1-flash`, thinking max). Report the steps, the state at each checkpoint, and up to 3 screenshot paths. Use plain assertions on the state for exact checks. Use Jev only for vague yes/no questions.
- **Script it once it's reproduced.** Turn the steps into a launch flag or a `tools/test-walk.sh` case so later checks don't need live play.

## Features and art

For modelling, check the [Bloodshot kit](pkg/live3d/API.md#sculpted-forms) before writing custom vertices and normals. It ships in the workspace. Try rings for shells, open rows for cloth and per-vertex tints for painted folds or ridges. Keep simple kit primitives where they already fit. Run `tools/blood test live3d -k Bloodshot` for the adapter, then check the affected model in both views.

For mesh comparisons, use [`tools/mesh-report`](docs/art-review.md#compare-mesh-data-before-and-after-an-edit) before and after an edit. Add `--geometry-only` to ignore RGB during a paint pass.

Always split gameplay features from art so neither blocks the other, and track the split with GitHub sub-issues.

- **Parent issue with sub-issues.** Keep the feature itself as the parent GitHub issue, and file separate sub-issues for its independent tracks: gameplay/sim work (`enhancement`), each art pass (`art`), and follow-up polish or rewards that can land on their own. Link them with `gh issue create --parent <N>` or `gh issue edit <P> --add-sub-issue <N>` (and `--add-blocked-by` only when there is a real ordering dependency). Close each sub-issue when its PR merges; close the parent once all sub-issues are done.
- **Ship features with stand-in visuals.** Feature PRs (`feat/...`) define the contract (sim state, save format, footprints or kept tiles, placement, tests) using simple stand-in geometry or markers, and merge to `main` without waiting on art review.
- **Art lands in its own thread and PR.** Each `art` sub-issue runs in its own thread and branch (`art/...`) and replaces the stand-in inside the feature's contract. Art PRs only touch art (models, sprites, shaders, effects, `assets/tune.txt`, concept shots) — never gameplay rules, sim state, or save format.
- **Screenshots in art PRs.** Commit painting-vs-model lineup, gameplay and close-up shots under `docs/concepts/` and embed them in the PR body.
- **Motion as MP4.** For anything that moves, [record a short cropped MP4 in the running game](docs/art-review.md#record-motion-in-the-running-game). Make a GIF only on request.

## Tool-call habits

These come from a 2026-12-12 review of failed tool calls across roadfolk sessions.

- **Read generated files after they exist.** Read a screenshot or other output only once the command that writes it has finished, never in the same parallel batch.
- **Don't wait with `sleep`.** `sleep N; tail …` gets blocked. Run long commands in the background and wait for the notification, or poll with Monitor and an until-loop.
- **Don't write to finished processes.** Before sending input to a background process (Codex `write_stdin`, for example), check that it's still running.
- **Render on the GPU.** Never set `LIBGL_ALWAYS_SOFTWARE=1`; native captures already use the iGPU.
- **Use the installed tools.** Use Blood's `image` package for PNGs in project tooling. ImageMagick and mise's ffmpeg work in any shell. Don't hand-roll PNG readers or prepend PATH entries.
- **Browser.** For game screenshots and timings, use agent-browser on the iGPU (`--args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native"`) with its own `--session NAME`. Use the hardware runner to verify the adapter. Keep T3 preview for non-GPU pages.

**T3 Code tools.** These rules depend on how T3 Code behaves today and may only be needed for now. T3 ships nightly builds, so drop a rule once T3 handles the case itself.

- **Thread IDs:** pass the ID exactly as a T3 tool returned it, such as `childThreadId` or the `threadId` in a link. Don't build or shorten one. If the error message suggests an ID, use that one.
- **`t3_background_wait`:** it takes `taskIds` (an array, not `taskId`), and only for tasks that are still running.

This is guidance, not T3 enforcement. See the [dry-run pilot](docs/agent-routing-pilot.md).
