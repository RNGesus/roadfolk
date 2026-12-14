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

4. **First-person action loop** (worked commands in `docs/live-steering.md`): pause with Space while thinking; confirm `paused`. After the first `open` with GPU flags, use `agent-browser --session NAME set viewport 1280 720` for these default-scale palette clicks.
   - Check `player.tile`. Walk with `node tools/walk-to.mjs --session NAME 37,34 --run --within 0` (seed 7 example; default within one step). Use `--face COL,ROW` instead to just turn. Both aim slightly down for building. If blocked, try a clear intermediate waypoint. W moves forward, ArrowUp raises pitch.
   - Press `b`, wait for `panel === "palette"`, then `mouse move X Y`, `mouse down left`, `mouse up left`. Food icons: Well `221 229`, Farm `304 229`, Mill `386 229`, Bakery `56 309`. Confirm `tool` and read `sites`.
   - Pick `[col,row]` from `sites`. Run `node tools/game-state.mjs --session NAME --screen COL,ROW`. Move to the returned CSS `x y`. Wait for matching `hover` **and** `hoverLegal:true` before clicking. A projection can be occluded or beyond reach. For null, wrong tile or illegal placement, check `hoverReason`, turn, move closer or try another site. Reproject after any camera change (pan/zoom on the map).
   - Check `buildings`. If `connected:false`, the road tool starts at the new flag (`roads.start`). Turn with `--face` if needed and repeat the screen → move → check → click loop toward a connected flag (HQ flag `[32,33]` on seed 7; any building's flag is `[col + row % 2, row + 1]`). An intermediate flag continues drawing. Verify `connected:false` disappears.
   - Resume with Space. Check progress at later ticks via `buildings` and `produced` (nonzero cumulative counts, not stock). For bread check Farm → Mill → Bakery plus Well → Bakery; read `inputs` (including zeros) and `output` (omitted at zero) on completed buildings; stock targets can pause production.
5. Assert exact facts on state. Only use `tools/jev-ask.mjs` for vague judgments with permission to send sanitized data; advisory only. See `docs/live-steering.md` for schema, GPU check and examples. Take screenshots only at visual checkpoints, **10 maximum per session**; crop to the relevant area (`magick in.png -crop WxH+X+Y out.png`).
6. Always close `agent-browser --session "$name" close` and `kill "$server"` if you started it. Report URL/seed, input steps and durations, state at each checkpoint (relevant fields and tick), expected vs observed, uncertainties, and up to **3 cropped screenshot paths**. Hand the shortest repro back for a deterministic check.
