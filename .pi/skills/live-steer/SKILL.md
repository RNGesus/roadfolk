---
name: live-steer
description: Play a live Roadfolk trial or reproduce an unresolved input sequence or browser/GPU-only bug using agent-browser and JSON. Not for routine code edits, fixed scenarios or screenshot comparisons.
---

# Live steering

Use the repo root. Stay evidence-only as a scout: no edits, installs, dispatch or changes to Pi defaults. Prefer an existing test or launch flag when it reproduces the issue. Pi lists `opencode-go/deepseek-v4.1-flash` as accepting images (confirmed with a PNG), but steer by text.

1. Start a private background build. Keep the PID and unique session name between shell calls (or substitute their values). Don't share the server log: it contains a private tuning URL.

   ```sh
   mkdir -p target/steer
   python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081 >/dev/null 2>&1 </dev/null & server=$!
   name=roadfolk-$$
   echo "$server $name"
   ```

2. Wait for `http://127.0.0.1:8081/build.json` to show `ok:true` and `building:false`. Use this same `--session NAME` throughout. **Prefer first person for new trials.** Start with `&walk` on a fresh HQ-only world (below); add `&demo` for a settlement. The overhead map remains available with `F` or by omitting `walk`.

   ```sh
   agent-browser --session "$name" --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist" open 'http://127.0.0.1:8081/?seed=7&walk&agent'
   state() { node tools/game-state.mjs --session "$name" "$@"; }
   state player --wait 'state.mode === "walk"' --timeout 30000
   ```

3. Step once, then read the result. Check the game canvas renderer for `radeonsi` before GPU claims. Snapshots update at most four times a second. Use bounded predicates, not screenshots or fixed waits for readiness. A dotted path with `--wait` prints **only that field** after the full-state predicate holds: `state paused --wait '!state.paused'` prints `false`. Leave short waits between speed keys and confirm `speed` after each press; four quick `=` presses gave ×8 instead of ×16.

4. **First-person action loop** (worked commands in `docs/live-steering.md`):
   - **Place large buildings such as Farms before the HQ ring fills up.** Use `node tools/place.mjs --session NAME Farm --connect`. `?seed=7&walk&agent` starts **unpaused at ×1**. Check `paused` and `speed` before changing either. Repeat for Bakery, Mill and Well. Optional `--near COL,ROW` lists and prefers sites round that tile; `--connect-to COL,ROW` links to that flag, `--spread N` keeps same-kind buildings apart, `--split` splits the new road into 2–3 step segments.
   - `place.mjs` pauses a running game for the call and resumes it afterwards, also on failure or interrupt. A paused game stays paused. Walking works while paused. Don't pause by hand for placement; `--no-pause` opts out.
   - Read the single JSON result (`site`, `stand`, `elapsedMs`, `connected`). Allow about 30 s total. A stale site or missed hover triggers a fresh choice (three sites maximum); a failed connection gets one different reachable linked flag if available. Optional `retries` lists skipped tiles and reasons. On nonzero exit read `reason`, `buildings` and `roads`; a placed building stays even if linking fails. Don't place it twice. The helper cancels road selection on failure. Without `--connect`, finish the link manually.
   - For manual placement press `b`, wait for `panel === "palette"`, click the CSS point in `buildTargets.KIND`, then confirm `tool`. Walk-mode `sites` are nearest-first `{tile,stand}` pairs in **all directions** within 12 steps. Each can join the HQ network directly or via a road around the new footprint to a targetable linked flag at observation time. Farmers can claim tiles while you walk. Move if empty; turning alone won't help. Map-mode sites are still plain tiles.
   - Walk to **stand** with `node tools/walk-to.mjs --session NAME COL,ROW --run --within 0`. This routes around obstacles (default within one step). Then use `--face COL,ROW` on **tile** to turn without moving. Run `node tools/game-state.mjs --session NAME --screen COL,ROW` for that tile. Move to the CSS point, wait for the exact `hover` and `hoverLegal:true`, then `mouse down left`, `mouse up left`. Reproject after camera changes.
   - If `connected:false`, the road tool starts at the new flag (`roads.start`). If cancelled, press `2` and click its flag at `[col + row % 2, row + 1]`. Use `roadTarget` like a site to click a linked flag; `roadFallback` is the second choice if present. Verify `roads.start === null` and `connected:false` disappears.
   - **Congestion:** `congestion` lists flags with 6 or more goods (`tile`, `goods`, `waiting` carriers). Split a long road there with `node tools/place-flag.mjs --session NAME --busiest`, or give `COL,ROW` to prefer a tile. It pauses like `place.mjs`, verifies the split (`roads.flags` and `roads.segments` each +1) and prints one JSON result. With the flag tool (`1`) in walk mode, `sites` lists the split tiles as `{tile,stand,road}`. Don't write your own flag helper.
   - **Bread chain (hub pods):** for two Bakeries running without pause on `?seed=N&walk&agent`, follow "Bread-chain recipe (hub pods)" in `docs/live-steering.md` exactly. The game plans the tiles itself (`state podPlan`); don't improvise sites or roads, and don't use `--near` for these buildings. In short:
     1. Pause in the first seconds of play, then `state podPlan --wait 'state.podPlan?.ready' --timeout 60000`. If `fits` is false, place nothing: report the seed and `reason` (the start Stone allows no more Farms, and there is no Quarry variant). Otherwise turn on Keep all for Bread only.
     2. `node tools/place-flag.mjs --session NAME --new --pod 1 --split`, then `node tools/place.mjs --session NAME KIND --pod 1 --split` for Bakery, Mill and Well.
     3. The same with `--pod 2`.
     4. `node tools/place.mjs --session NAME Farm --pod 1 --split` once per tile in `podPlan.pods.0.farms`, then `--pod 2` once per tile in `pods.1.farms`. `farms` is always 7, split 4+3, 3+4 or 2+5 (`search` 0, 1 or 2). A further call fails with `planned Farms are all placed` and places nothing.
     5. Every result must say `planned:true` without `reason`. Check 2 Bakery, 2 Mill, 2 Well, 7 Farm and `roads.disconnected` 0; a split that stopped part-way is finished with `place-flag.mjs --split-road FLAG --to CONNECTEDTO`.
     6. Unpause, go to ×16 step by step and sample `buildings` until both Bakeries have gone 6,000 ticks without `paused`.
     Materials allow exactly this mix (33 Plank, 29 Stone, 9 Tools) and buildings can't be moved: stop at the first failure and report it. After a failed `--pod` call check `state buildings`: no building at its `site` means nothing was placed and it may be run once more; the building there with `connected:false` means draw its road from `flag` to `connectedTo` by hand instead; `the map differs from podPlan` means stop.
   - **Sampler:** never write your own. Start `node tools/sample.mjs --session NAME --out target/steer/bread.csv &` (Bakery ×2, Bread by default) and `kill` it at the end; `node tools/sample.mjs --report target/steer/bread.csv` gives the `strict` and `unpaused` stretches for the report.
   - **Map shots:** every 5 real minutes and at the end, run `node tools/map-shot.mjs --session NAME --out target/steer/map-MM.png`. It presses F, frames the settlement, crops to at most 1000 px, presses F again and walks back to the recorded pose (`pose.matched`). **This is the only allowed F press in a first-person trial.** Never place anything in map mode. Report the paths; read at most a crop of one.
   - Check later ticks via `buildings` and `produced` (nonzero cumulative counts, not stock). For bread check Farm → Mill → Bakery plus Well → Bakery; read `inputs` and `output` on completed buildings; stock targets can pause production.
5. Assert exact facts on state. Only use `tools/jev-ask.mjs` for vague judgments with permission to send sanitized data; advisory only. See `docs/live-steering.md` for schema, GPU check and examples. Take screenshots only at visual checkpoints, **10 maximum per session**; crop to the relevant area (`magick in.png -crop WxH+X+Y out.png`).
6. **Before closing the browser at the end of any trial**, also after a failure, keep the world and state: `node tools/export-save.mjs --session "$name" --out target/steer/final.rfworld` (prints path, tick, seed, size and counts) and `state --full > target/steer/final-state.json` (`--full` adds `roads.paths`, each segment's flag tiles and path). Report both paths. The lead replays the world headlessly with `ROADFOLK_SAVE=target/steer/final.rfworld cargo test -p sim --test replay -- --ignored --nocapture` (prints every flag and consumer input buffer before and after `ROADFOLK_TICKS`, default 1200); see `docs/live-steering.md`.
7. Always close `agent-browser --session "$name" close` and `kill "$server"` if you started it. Report URL/seed, input steps and durations, state at each checkpoint (relevant fields and tick), expected vs observed, uncertainties, and up to **3 cropped screenshot paths**. Hand the shortest repro back for a deterministic check.
