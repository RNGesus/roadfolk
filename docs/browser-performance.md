# Browser performance on Linux

## Run the benchmark

This benchmark times the published WebGPU game with the live server's
gzip delivery. For cold and warm runs with explicit workload checks, use
the [WebGPU runner](webgpu/README.md#reproduce). The last
[paired comparison](webgpu/283cf522/README.md) records the WebGL 2 control.

Use the [browser build](../README.md#playing-in-the-browser-live-build) and `agent-browser` with
Chromium installed. Run these commands from the repository root.

```sh
tools/web-dev --once
node tools/bench.mjs --runs 3 > target/browser-timings.jsonl
```

The runner serves that build on a free loopback port and starts a fresh, named browser session
with `--args "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native"`. It closes both when done. These are local Linux test flags.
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
  See the [WebGPU startup checks](webgpu/README.md#reproduce).
- For cache changes, compare cold and warm runs. Also check a hit followed by a
  miss and a run without storage. Verify which jobs actually baked or hit the
  cache; a fresh navigation alone doesn't establish a cold start.

## Check hardware acceleration

On the Radeon host, look for `amd gcn-5` in Chromium's `renderer`. The probe
observes the game's device request and rejects extra contexts, fallback
adapters, missing vendor or architecture and known software renderers.
The live benchmark and [WebGPU runner](webgpu/README.md#reproduce)
both take an exclusive lock on `/tmp/roadfolk-browser-perf.lock`. Even in a different
worktree, the next runner waits until the previous browser session closes.
Only tools that take this lock wait. Avoid native captures, other GPU workloads and
heavy background builds while collecting timings.

## Earlier WebKit check

The [historical WebGL 2 procedure](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/browser-performance.md#check-webkit-separately)
recorded the same renderer name under software and hardware acceleration.
Those results do not establish WebGPU support. The broader compatibility
questions are tracked in [#197](https://github.com/RNGesus/roadfolk/issues/197).
