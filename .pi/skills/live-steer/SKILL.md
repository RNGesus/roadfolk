---
name: live-steer
description: Play a live Roadfolk trial or reproduce an unresolved input sequence or browser/GPU-only bug using agent-browser and JSON. Not for routine code edits, fixed scenarios or screenshot comparisons.
---

# Live steering

Use the repo root. Stay evidence-only as a scout: no edits, installs, dispatch or changes to Pi defaults. Prefer an existing test or launch flag when it reproduces the issue. Pi lists `opencode-go/deepseek-v4.1-flash` as accepting images (confirmed with a PNG), but steer by text.

1. Start a private background build. Keep the PID and unique session name between shell calls (or substitute their values). Don't share the server log: it contains a private tuning URL.

   ```sh
   mkdir -p target/steer
   tools/web-dev --host 127.0.0.1 --port 8081 >/dev/null 2>&1 </dev/null & server=$!
   name=roadfolk-$$
   echo "$server $name"
   ```

2. Wait for `http://127.0.0.1:8081/build.json` to show `ok:true` and `building:false`. Use this same `--session NAME` throughout. **Prefer first person for new trials.** Start with `&walk` on a fresh HQ-only world (below); add `&demo` for a settlement. The overhead map remains available with `F` or by omitting `walk`.

   ```sh
   agent-browser --session "$name" --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native" open 'http://127.0.0.1:8081/?seed=7&walk&agent'
   state() { node tools/game-state.mjs --session "$name" "$@"; }
   state player --wait 'state.mode === "walk"' --timeout 30000
   ```

3. Step once, then read the result. Check for a WebGPU canvas as shown in [Live steering](../../../docs/live-steering.md#start-a-scout). Snapshots update at most four times a second. Use bounded predicates, not screenshots or fixed waits for readiness. A dotted path with `--wait` prints **only that field** after the full-state predicate holds: `state paused --wait '!state.paused'` prints `false`. Leave short waits between speed keys and confirm `speed` after each press; four quick `=` presses gave ×8 instead of ×16.

4. **First-person actions** (worked commands and every flag in `docs/live-steering.md`). Use the helpers; don't write your own:
   - **Walk:** `node tools/walk-to.mjs --session NAME COL,ROW --run --within 0` routes round obstacles; `--face COL,ROW` turns without moving. `--ruin N` walks to ruin N's viewpoint and looks at it; `--region N` walks into region N (indices into `state ruins` and `state regions`).
   - **Build:** `node tools/place.mjs --session NAME KIND --connect` (Farms first, before the HQ ring fills). It pauses a running game for the call and prints one JSON result; on nonzero exit read `reason`, `buildings` and `roads`, and don't place twice. `node tools/place-flag.mjs --session NAME --busiest` splits a congested road.
   - **Manual picking:** walk to a `sites` entry's `stand`, `--face` its `tile`, `state --screen COL,ROW`, move there, wait for the exact `hover` and `hoverLegal:true`, then `mouse down left`, `mouse up left`.
   - **Sampler:** `node tools/sample.mjs --session NAME --out target/steer/X.csv &` (buildings, Bakery ×2 by default) or `--track player` (one row a second of the walker), `kill` it at the end, and report `node tools/sample.mjs --report target/steer/X.csv`.
   - **Map shots:** `node tools/map-shot.mjs --session NAME --out target/steer/map-MM.png [--around COL,ROW --radius N]` every 5 real minutes and at the end. **The only allowed F press in a first-person trial.** Never place anything in map mode.
   - **Goal trials:** follow the brief and the matching worked example under "Goal trials" in `docs/live-steering.md` exactly; the pass rule is the sampler report, not your judgment. "Bread chain (economy)": the game plans the pods (`state podPlan`); place with `--pod`, stop at the first failure. "Explorer (first person)": tracker on, then `--ruin` per ruin and `--region` per region not yet entered.
5. Assert exact facts on state. Only use `tools/jev-ask.mjs` for vague judgments with permission to send sanitized data; advisory only. See `docs/live-steering.md` for schema, GPU check and examples. Take screenshots only at visual checkpoints, **10 maximum per session**; crop to the relevant area (`magick in.png -crop WxH+X+Y out.png`).
6. **Before closing the browser at the end of any trial**, also after a failure, keep the world and state: `node tools/export-save.mjs --session "$name" --out target/steer/final.rfworld` (prints path, tick, seed, size and counts) and `state --full > target/steer/final-state.json` (`--full` adds `roads.paths`, each segment's flag tiles and path). Report both paths. The lead replays the world off screen from a scratch save folder with `target/release/roadfolk --continue --warmup TICKS --screenshot PNG` (prints the final tick and checksum); see `docs/live-steering.md`.
7. Always close `agent-browser --session "$name" close` and `kill "$server"` if you started it. Report URL/seed, input steps and durations, state at each checkpoint (relevant fields and tick), expected vs observed, uncertainties, and up to **3 cropped screenshot paths**. Hand the shortest repro back for a deterministic check.
