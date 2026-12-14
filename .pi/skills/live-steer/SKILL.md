---
name: live-steer
description: Reproduce an unresolved Roadfolk input sequence or browser/GPU-only bug by steering a live game with agent-browser and reading JSON. Not for routine code edits, fixed scenarios or screenshot comparisons.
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

2. Wait for `http://127.0.0.1:8081/build.json` to show `ok:true` and `building:false`. Use this same `--session NAME` throughout. Add `&walk` for first person.

   ```sh
   agent-browser --session "$name" --args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist" open 'http://127.0.0.1:8081/?demo&seed=7&agent'
   node tools/game-state.mjs --session "$name" --wait 'state.mode === "map"' --timeout 30000
   ```

3. Step once, then read the result. Check the game canvas renderer for `radeonsi` before GPU claims. Use F to switch view; in walk mode W moves forward and ArrowUp raises pitch. Snapshots update at most four times a second. Use a bounded predicate for the change you expect, not screenshots or fixed waits for readiness.

   ```sh
   agent-browser --session "$name" press f
   node tools/game-state.mjs --session "$name" player --wait 'state.mode === "walk"' --timeout 10000
   ```

4. Assert exact facts on state. Only use `tools/jev-ask.mjs` for vague judgments with permission to send sanitized data; advisory only. See `docs/live-steering.md` for schema, GPU check and examples. Take screenshots only at visual checkpoints, **10 maximum per session**; crop to the relevant area (`magick in.png -crop WxH+X+Y out.png`).
5. Always close `agent-browser --session "$name" close` and `kill "$server"` if you started it. Report URL/seed, input steps and durations, state at each checkpoint (relevant fields and tick), expected vs observed, uncertainties, and up to **3 cropped screenshot paths**. Hand the shortest repro back for a deterministic check.
