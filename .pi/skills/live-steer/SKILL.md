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

2. Wait for `http://127.0.0.1:8081/build.json` to show `ok:true` and `building:false`. Use this same `--session NAME` throughout. For a fresh HQ-only map use `?seed=7&agent` (no menu); the demo below starts with a settlement. Add `&walk` for first person.

   ```sh
   agent-browser --session "$name" --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist" open 'http://127.0.0.1:8081/?demo&seed=7&agent'
   node tools/game-state.mjs --session "$name" --wait 'state.mode === "map"' --timeout 30000
   ```

3. Step once, then read the result. Check the game canvas renderer for `radeonsi` before GPU claims. Use F to switch view; in walk mode W moves forward and ArrowUp raises pitch. Snapshots update at most four times a second. Use a bounded predicate for the change you expect, not screenshots or fixed waits for readiness.

   ```sh
   agent-browser --session "$name" press f
   node tools/game-state.mjs --session "$name" player --wait 'state.mode === "walk"' --timeout 10000
   ```

4. **Map action loop** (worked commands in `docs/live-steering.md`): pause with Space while thinking; confirm `paused`. After the first `open` with GPU flags, use `agent-browser --session NAME set viewport 1280 720` for these default-scale palette clicks.
   - Press `b`, wait for `panel === "palette"`, then `mouse move X Y`, `mouse down left`, `mouse up left`. Food icons: Well `221 229`, Farm `304 229`, Mill `386 229`, Bakery `56 309`. Confirm `tool` and read `sites`.
   - Pick `[col,row]` from `sites`. Run `node tools/game-state.mjs --session NAME --screen COL,ROW`. If null, pan and retry. Move to the returned CSS `x y`. Wait for matching `hover` **and** `hoverLegal:true` before clicking; on failure read `hoverReason` and pick another. Reproject after zoom/pan.
   - Check `buildings`. If `connected:false`, the road tool starts at the new flag (`roads.start`). Repeat the screen → move → check → click loop toward a connected flag (HQ flag `[32,33]` on seed 7; any building's flag is `[col + row % 2, row + 1]`). An intermediate flag continues drawing. Verify `connected:false` disappears.
   - Resume with Space. Check progress at later ticks via `buildings` and `produced` (nonzero cumulative counts, not stock). For bread check Farm → Mill → Bakery plus Well → Bakery; stock targets can pause production.
5. Assert exact facts on state. Only use `tools/jev-ask.mjs` for vague judgments with permission to send sanitized data; advisory only. See `docs/live-steering.md` for schema, GPU check and examples. Take screenshots only at visual checkpoints, **10 maximum per session**; crop to the relevant area (`magick in.png -crop WxH+X+Y out.png`).
6. Always close `agent-browser --session "$name" close` and `kill "$server"` if you started it. Report URL/seed, input steps and durations, state at each checkpoint (relevant fields and tick), expected vs observed, uncertainties, and up to **3 cropped screenshot paths**. Hand the shortest repro back for a deterministic check.
