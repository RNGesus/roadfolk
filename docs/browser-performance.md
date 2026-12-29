# Browser performance on Linux

## Run the benchmark

This benchmark selects `?backend=webgl2` for both scenes. For a comparison
with WebGPU, use the [two-renderer benchmark](webgpu/README.md#reproduce).

Use the [browser build](../README.md#playing-in-the-browser-live-build) and `agent-browser` with
Chromium installed. Run these commands from the repository root.

```sh
python3 -I tools/web-dev.py --once
python3 -I tools/bench-web.py --runs 3 > target/browser-timings.jsonl
```

The runner serves that build on a free loopback port and starts a fresh, named browser session
with `--args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist"`. It closes both when done.
Each run takes about 2½ minutes. Scene order alternates across runs in the same browser. Each
navigation fetches the module again, though browser and driver caches can still be warm.

The scenes use a 1280×720 canvas, the seed 7 demo and 12,000 simulation ticks of warmup.
The map uses zoom 2.8 and the walk starts at the usual spawn. Both include the [`?agent`
observer](live-steering.md#snapshot-contract) so the probe can check the mode, seed and simulation
progress. No inputs are sent. The probe runs only in the benchmark session.

## Read the results

Each JSON line describes one scene. Progress and medians go to standard error. Compare medians
and ranges across runs on the same host.
Other GPU users, background builds, shader caches and the observer can all affect these timings.

| Field | What it measures |
| --- | --- |
| `wasmMs`, `encodedBytes`, `decodedBytes` | Browser resource timing for the module request and its compressed and expanded body sizes. |
| `firstFrameMs` | Navigation start through the first return from the game's animation callback, including initialization and the simulation warmup. |
| `early`, `later` | Ten-second windows starting 5 and 60 seconds after that first frame. The first includes startup work such as baking models. |
| `fps`, `p95Ms` | Completed game callbacks per second and the 95th percentile of gaps between them. GPU work can finish asynchronously, so these describe application pacing. |
| `fromTick`, `toTick` | The game's latest observed tick at each end of the window. |

## Reviewing performance changes

- Match the scene, hardware, cache state and per-frame work budget. If scheduling
  changes, report it so a larger batch isn't mistaken for a faster renderer.
- Measure the path used in play, including any readbacks and uploads. Say whether
  timing ends at callback return, submission or GPU completion. Compare images
  separately so capturing them doesn't change the timings.
- For startup claims, separate the first frame, all art ready, gaps during loading
  and steady play. The fixed windows above don't tell you when loading ends.
  See the [two-renderer startup measurements](webgpu/README.md#live-startup).
- For cache changes, compare cold and warm runs. Also check a hit followed by a
  miss and a run without storage. Verify which jobs actually baked or hit the
  cache; a fresh navigation alone doesn't establish a cold start.

## Check hardware acceleration

On the Radeon host, look for `radeonsi` in Chromium's `renderer`. The runner rejects missing
renderer information and common software renderers such as SwiftShader and llvmpipe.
The default WebGL 2 benchmark and the [WebGPU comparison](webgpu/README.md#reproduce)
both take an exclusive lock on `/tmp/roadfolk-browser-perf.lock`. Even in a different
worktree, the next runner waits until the previous browser session closes.
Only tools that take this lock wait. Avoid native captures, other GPU workloads and
heavy background builds while collecting timings.

## Check WebKit separately

This optional check uses an existing Playwright setup with WebKit and its Linux runtime libraries.
Start `python3 -I tools/web-dev.py --host 127.0.0.1 --port 8081`. Once the build succeeds,
run this ES module from the repository root. Stop the development server when finished.

```js
import { webkit } from "playwright-core";

const browser = await webkit.launch({
  headless: true,
  env: { ...process.env, LIBGL_ALWAYS_SOFTWARE: "0" },
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript({ path: "tools/bench-web.mjs" });
  for (const scene of ["zoom=2.8", "walk"]) {
    await page.goto(`http://127.0.0.1:8081/?backend=webgl2&demo&seed=7&warmup=12000&agent&${scene}`);
    await page.waitForFunction(() => !!window.roadfolkBenchmark, undefined, { polling: 100, timeout: 120000 });
    const result = await page.evaluate(() => window.roadfolkBenchmark);
    if (result.error) throw new Error(result.error);
    console.log(result);
  }
} finally {
  await browser.close();
}
```

Playwright WebKit build 2413 selects WPE for headless Linux. On this host, WPE otherwise
passed `LIBGL_ALWAYS_SOFTWARE=true` to its web process. Setting it to `0` for that launch let
Mesa use the Radeon without a display server. Headed WebKitGTK also worked with
`GDK_BACKEND=wayland` on a private Weston display using `--backend=headless --renderer=gl`.

WebKit reported `Apple GPU` in **both** the software and hardware cases. Check the browser's
own rendering process during play (`WPEWebProcess`, `WebKitWebProcess`, or Chromium's GPU
process). Set `pid` to that process's ID. On this AMD host, look for an open render node and
increasing `drm-engine-gfx` values for the same client across two readings. Weston's GPU usage
alone cannot confirm this.

```sh
ls -l /proc/"$pid"/fd | grep /dev/dri/render
grep -hE '^drm-(driver|client-id|engine-gfx):' /proc/"$pid"/fdinfo/*
```
