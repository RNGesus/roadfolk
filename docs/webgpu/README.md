# WebGPU in the Roadfolk browser game

The browser requires **WebGPU**. Serve the whole [web build](../../web/README.md)
over HTTPS or loopback. A browser must expose a hardware adapter, create
a device and compile the WGSL programs. The game uses one WebGPU canvas
for the map, first-person view, menus, tuning, captures and lineups.
Native Linux still uses EGL and GLES. The Blood simulation, assets and
save format are shared.

## Try it

Run `tools/web-dev --host 127.0.0.1` and open the printed URL.
Try `/?demo&seed=7&warmup=12000&zoom=2.8` and press **F** to walk.
Older links including `?backend=webgl2` use WebGPU automatically.
A failed launch offers a manual retry. A live interruption offers
[recovery on a fresh page](../../web/README.md#startup-and-recovery).

Players who cannot start the game can [transfer their saves](../save-migrations.md#transfer-a-browser-save)
through `saves.html` at the original address. Export works without a
graphics device or the Wasm file. Do this before switching from HTTP to
HTTPS or changing browser profiles.

## Support and limits

- The project is experimental. [#206](https://github.com/RNGesus/roadfolk/issues/206)
  retires browser WebGL 2 on the available evidence. The broader questions
  about devices and memory in [#197](https://github.com/RNGesus/roadfolk/issues/197)
  remain open. No multi-device qualification or default-browser benchmark
  is implied.
- The hardware checks here use Linux, Chromium 159, one AMD Radeon Renoir
  (`amd / gcn-5`), loopback HTTP, 1280 × 720, scale 1 and the local test flags
  below. Four fixed-frame WebGPU PNGs (map, walk, menu and lineup) matched
  the pre-removal build byte for byte. The [last paired map results](283cf522/README.md)
  cover that earlier build. No new speedup is claimed for deleting the adapter.
- Device limits, browser policy, drivers and low graphics memory can prevent
  setup or interrupt play. Two staged model sheets alone reached about
  [149 MiB including mips](verification.md#the-gpu-path-and-the-cache)
  in an earlier run. That excludes the rest of the scene and transient
  allocations. Peak memory and other devices remain unmeasured here.
- The renderer keeps the [sky sampling rule](design.md#why-the-pictures-match-as-closely-as-they-do)
  for three boundary cells. Ground noise, alpha cutoffs, coplanar faces
  and depth rounding can give different results across drivers. See the
  [ground and picking study](ground-and-picking.md) and [overlap audit](overlap.md).
  Loading the walking scene can still cause long frames.

## Reproduce

From the checkout root use the [native prerequisites](../../README.md#testing),
Node 22.7+, agent-browser with Chromium, util-linux `flock` and hardware WebGPU.

```sh
tools/web-dev --once
ROADFOLK_WASM="$PWD/target/web/native.wasm" node web/test_abi.mjs
node tools/webgpu/run.mjs all --plan
node tools/webgpu/run.mjs interrupt
node tools/webgpu/run.mjs smoke
node tools/webgpu/run.mjs verify
node tools/webgpu/run.mjs sampling --scenes map
node tools/webgpu/run.mjs captures --scenes map walk menu lineup --output target/current
node tools/webgpu/run.mjs captures --save fixtures/saves/dig-economy-0c73355.sav --scenes map walk
node tools/webgpu/run.mjs staged --scenes map --output target/staged
node tools/webgpu/run.mjs motion --scenes repair --output target/film
node tools/webgpu/run.mjs diagnostics --scenes map
node tools/webgpu/run.mjs first --quick >target/first.jsonl
node tools/webgpu/run.mjs all --quick >target/all.jsonl
tools/webgpu/report target/first.jsonl target/all.jsonl --csv target/timings.csv
```

The [runner](../../tools/webgpu/run.mjs) uses a private session, disposable
loopback origins and the same hardware lock as [live timing](../browser-performance.md).
It rejects hidden pages, extra contexts and unidentified or software adapters.
On this Linux host it uses `--use-angle=gl-egl --use-gl=angle --ignore-gpu-blocklist
--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=native`.
These Chromium test flags are separate from normal browser settings.
Use `--expect-webgpu gcn-5` to check the recorded adapter substring, or
supply your own. A matching vendor alone cannot identify a physical device.

- `interrupt` exercises the published index, including legacy links, a late
  device, disabled WebGPU, a simulated insecure context, cache upgrade,
  a real download and restore on another origin, and recovery clicks.
  It also interrupts crop, baking and picking on a controlled page.
- `smoke` checks input, picking, walking, resizing, placement and saves.
  `verify` checks the offline catalogue and compares cold and warm atlas
  positions, pixels and mips. `sampling` forces three grain filing schedules.
  The optional [depth-tie diagnostic](overlap.md#webgpu-depth-ties) runs
  the offline catalogue twice with different depth comparisons.
- Captures are validated as nonblank 1280 × 720 frames. To compare two
  WebGPU builds, run the same scenes into separate directories, then use
  `target/release/pixels --reference target/previous target/current`.
  It writes amplified still differences in the second directory. The same
  command compares motion directories. For ground probes add `--ground`
  with the [same scene list](ground-and-picking.md#reproduce) in both runs.
- The first-frame test waits for GPU completion in isolation. Catalogue
  timings separate preparation, submission and completion. Live play
  uses the normal staged bake budget and pairs a cold and warm page per
  scene. The report retains warm-up round zero in CSV and omits it from
  medians. Quick runs measure two rounds and default to the map. For a
  performance claim follow the [comparison checks](../browser-performance.md#reviewing-performance-changes)
  with matching builds, hardware, scenes and cache conditions.

## Historical WebGL 2 comparisons

The records below describe earlier code and workloads. For a paired run,
use the [last dual-renderer revision](https://github.com/RNGesus/roadfolk/tree/283cf52229b83c6da67e7d77a7ace1aee78446c1)
and its [original instructions](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
The [#194 verification commit](https://github.com/RNGesus/roadfolk/tree/3f49ebe8d2754078e92b2ac04eb72d32752687ae)
preserves the original catalogue, evidence and toolchain. See also the
[final paired map run and raw data](283cf522/README.md).

The measurements below are from [#194](https://github.com/RNGesus/roadfolk/pull/194),
before the default changed. WebGPU passed the full bake target and sped up
map loading on this machine. First-frame completion and walking startup fell
short of the migration target. Worst-case loading gaps also need work.

| Migration gate | Result on one Radeon Renoir |
| --- | --- |
| At least 30% shorter full bake | **Passed.** GPU completion fell from 4.99 s to 3.11 s (37.7%). |
| At least 20% faster startup | **Mixed, insufficient for migration.** The first map frame completed 7.9% sooner. All map art at 2.8× was ready 23.6% sooner cold and 33.2% sooner warm. Walking art improved by 10.8–14.7%. |
| No meaningful steady or visible regression | **Promising on this setup.** Typical pacing stayed near 60 Hz. Cold walking p99 and the largest cold map loading gaps were worse. Independent review found no ordinary-play visual blocker, with small local differences. |
| Separate WebGL 2 fallback | **Passed.** Tested disabled WebGPU, forced loss, recovery into a saved game, and a failed autosave. Strict mode never acquired GL. |

The [verification record](verification.md) includes the [visual comparison](verification.md#visual-checks),
[transfer counts](verification.md#the-gpu-path-and-the-cache), [walking profile](verification.md#walking-profile)
and [frame pacing by scene](verification.md#loading-and-pacing-by-scene).
The [page measurements](timings.csv) keep every original round, including
the warm-up and a period of background CPU load. [Targeted results](targeted.csv)
are separate.

## Catalogue and first frame

The first-frame and live startup tables below predate the
[map loading changes](map-loading.md). The follow-up measured 396 ms
to WebGPU completion and 610 ms on the GL control on the same hardware.

These are medians of four runs per backend, after a discarded warm-up.
Both use the same release Wasm, Chromium 159, Radeon Renoir, 1280×720 and
device scale 1. Negative changes mean the measured time was shorter on
WebGPU. This is a local HTTP test. Only the IndexedDB sprite store is
cold on a cold page.

| Full catalogue | WebGL 2 | WebGPU | Change |
| --- | ---: | ---: | ---: |
| Preparation after opening | 232.2 ms | 229.6 ms | −1.1% |
| Bake to final submission | 4.98 s | 3.00 s | −39.7% |
| Bake to GPU completion | 4.99 s | 3.11 s | −37.7% |
| Navigation to GPU completion | 5.60 s | 3.61 s | −35.6% |

| First map frame, separate launch | WebGL 2 | WebGPU | Change |
| --- | ---: | ---: | ---: |
| Game open | 396.5 ms | 291.9 ms | −26.4% |
| Frame returned | 583.5 ms | 485.1 ms | −16.9% |
| Next browser refresh callback | 600.5 ms | 491.6 ms | −18.1% |
| GPU completion | 595.2 ms | 547.9 ms | −7.9% |

The catalogue measures the complete 95-model offline workload after
planning and allocation. It has no IndexedDB traffic. First-frame
completion is a separate launch which waits for the GPU before a
second frame can queue more work. The next refresh callback can run
before the completion notification. Neither is a physical display
timestamp.

## Live startup

For the later map results, see [cold and warm launches](map-loading.md#while-the-game-continues).
The First columns measure navigation to the first frame return while
play continues. Ready measures submission of all
required art. A walking launch draws a loading frame before its first
walk. The first actual HQ view took 10.40 s on GL and 10.21 s on WebGPU
cold, and 10.34 s and 10.32 s warm. Switching graphics APIs did little
for the wait to enter first person.

| View | Cache | First GL, ms | First GPU, ms | Change | Ready GL, s | Ready GPU, s | Change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Map 2.8× | cold | 613.8 | 473.1 | −22.9% | 17.91 | 13.68 | −23.6% |
| Map 0.5× | cold | 608.2 | 469.2 | −22.9% | 17.32 | 13.94 | −19.5% |
| Walk at HQ | cold | 574.8 | 451.9 | −21.4% | 28.20 | 24.05 | −14.7% |
| Forest | cold | 571.0 | 446.9 | −21.7% | 26.39 | 22.86 | −13.4% |
| Moving walk | cold | 594.0 | 451.1 | −24.1% | 28.15 | 24.03 | −14.6% |
| Map 2.8× | warm | 591.5 | 483.4 | −18.3% | 3.98 | 2.66 | −33.2% |
| Map 0.5× | warm | 580.9 | 485.0 | −16.5% | 3.86 | 2.86 | −25.9% |
| Walk at HQ | warm | 552.6 | 461.7 | −16.5% | 13.65 | 12.17 | −10.8% |
| Forest | warm | 555.8 | 458.7 | −17.5% | 12.59 | 11.20 | −11.1% |
| Moving walk | warm | 553.0 | 464.8 | −16.0% | 13.77 | 12.14 | −11.9% |

No cold page hit a sprite record. Warm WebGL pages hit 54–56 models and
530–536 figures. Warm WebGPU pages hit 52–56 models and 519–534 figures.
All 63 cacheable model slots were present after each measured play run.
No model snapshot was pending at ready in these samples. Database
transactions can finish later.

## Frame pacing and loading gaps

The steady samples cover 24,000 frame gaps. Median gaps were about
16.7 ms on both paths. WebGPU p95 ranged from 17.1 to 17.4 ms across
the ten view and cache combinations, against 17.4 to 17.9 ms for GL.
The cold moving walk's p99 rose from 19.2 to 22.9 ms, with one gap
over 25 ms per 300 on both paths. Cold HQ p99 also rose, from 18.2 to
20.4 ms. Results are refresh-limited. They do not establish spare GPU
capacity or rule out stutter.

Loading is less even. The median of each cold 2.8× map page's worst gap
rose from 194 ms to 292 ms, and the 0.5× map showed a similar increase.
Warm 0.5× map p95 rose from 93 ms to 123 ms. Entering the HQ walk
still produced an approximately 0.85 s gap on both paths. The
[page-level results](timings.csv) include slower individual runs,
including a 78.5 ms steady GL gap and a 71.7 ms steady WebGPU gap in
the moving walk. The frame-return intervals do not identify which CPU
or GPU operation caused a stall.

## CPU contention and matched recheck

During round four, other CPU-heavy work overlapped the catalogue and
the start of the 2.8× map test. GL catalogue completion rose from
4.93–5.04 s in the first three rounds to 10.03 s. WebGPU rose from
3.04–3.14 s to 5.19 s. The cold GL map took 27.67 s. The shared lock
serialized Roadfolk's browser benchmarks. It could not reserve the CPU.
All affected pages remain in the four-run results above.

The [matched recheck](targeted.csv) repeated the catalogue and the 2.8×
map only. It used the same release, hardware, cache resets and workload,
with one warm-up and both backend orders. Medians of the two measurements
are shown separately. No slow sample was replaced.

| Targeted check | WebGL 2 | WebGPU | Change |
| --- | ---: | ---: | ---: |
| Full catalogue to GPU completion | 5.01 s | 3.17 s | −36.7% |
| Map ready, cold | 17.71 s | 13.84 s | −21.9% |
| Map ready, warm | 4.08 s | 2.53 s | −38.1% |
| Worst map loading gap, cold | 194.85 ms | 280.70 ms | +44.1% |
| Worst map loading gap, warm | 219.95 ms | 174.80 ms | −20.5% |

The highest Linux CPU pressure averaged over a measured page interval
in this check was 0.35%. This host-wide observation includes navigation
and teardown. It does not measure renderer cost. The [first-frame
retest](first-rerun.csv) had also completed before the broader repeat
was stopped. It recorded 593.4 ms versus 538.7 ms to GPU completion,
a 9.2% reduction. Two completed catalogue warm-ups from that stopped
series are preserved with the raw evidence and excluded from the medians.

## Follow-up studies

- [#195](https://github.com/RNGesus/roadfolk/issues/195) covered first-frame
  GPU completion and the cold map loading stalls. See the [map loading
  profiles and updated timings](map-loading.md).
- [#196](https://github.com/RNGesus/roadfolk/issues/196) covered the time
  to enter first person and long walking frames. The profile supports
  batching stream uploads. It gives little evidence for reordering
  solid meshes or replacing Blood's visibility logic.
- [#197](https://github.com/RNGesus/roadfolk/issues/197) covers additional
  browsers, hardware, device scales, memory pressure and the compatibility
  choice for the three sky cells.
- [#198](https://github.com/RNGesus/roadfolk/issues/198) covered ground
  shading, silhouette thresholds and the remaining local differences.
  See the [ground probes and pointer checks](ground-and-picking.md) for
  the recorded poses, screen positions and matched motion crops.
  [Castle sills](https://github.com/RNGesus/roadfolk/pull/190),
  [WebGL scheduling](https://github.com/RNGesus/roadfolk/issues/191)
  and [overlapping faces](https://github.com/RNGesus/roadfolk/issues/192)
  remain separate.
- [#206](https://github.com/RNGesus/roadfolk/issues/206) records removal of the WebGL 2 browser renderer.

## Scope and evidence

- The recorded offline catalogue contained 95 models and 151 poses. The
  separate staged map workload baked 93 models with 149 poses and
  prepared 536 figure jobs. Just 101 model poses went on that map's sheets.
  The pen animals use Blood figures during play.
- Matched static views cover the map at different zooms, noon and night
  lighting, the palette, stock panel, menu, mills, animals, debug parts,
  the castle and Watchtower, and several first-person views. Motion
  checks use fixed-step frames. A separate scripted repair replaces a
  landmark while the game is running.
- The input check uses the page's actual keyboard and pointer listeners.
  It pauses, checks roof picking above the HQ's ground tile, resizes
  the canvas, walks, returns and checks the paused save byte for byte.
  It then places a Well and verifies the change in the next save.
- Failure checks cover no adapter, loss after setup, loss during baking,
  interruption of the initial crop, and loss or page close during a
  mask read. A pending speed change must appear in the autosave. A
  failed initial crop or full storage must leave an earlier save untouched.

## Reproduce the historical comparison

Run the following commands in [283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
The current runner is WebGPU-only.

For iteration, `node tools/webgpu/run.mjs all --quick --plan` counts the
navigations without building, acquiring the browser lock or opening a page.
Drop `--plan` to run. The quick timing suites keep round zero and two measured
rounds, alternating backend order. Play defaults to the map. Add `--scenes walk`
for a different scene. Use `captures --scenes map` for a single pair of stills.
Keep the full runs below for comparisons you intend to publish.

Use the [pinned native prerequisites](../../README.md#testing), Blood 0.0.26,
Node 22.7+, util-linux `flock`, agent-browser with Chromium, and a hardware
WebGPU adapter. The example pins the two driver strings for the machine
used here. Supply the identifiers of the same physical GPU on your own
system. A matching vendor alone cannot distinguish adapters on every
multi-GPU machine.

```bash
blood --version
tools/sync-blood-skill.sh --strict
blood pkg fetch
tools/web-dev --once
ROADFOLK_WASM="$PWD/target/web/native.wasm" node web/test_abi.mjs

mkdir -p target/comparison
run_roadfolk_comparison() {
  node tools/webgpu/run.mjs "$@" --expect-gl 'radeonsi renoir' --expect-webgpu gcn-5
}
run_roadfolk_comparison smoke >target/comparison/smoke.jsonl
run_roadfolk_comparison interrupt >target/comparison/interrupt.jsonl
run_roadfolk_comparison verify >target/comparison/verify.jsonl
run_roadfolk_comparison captures --output target/comparison/images >target/comparison/images.jsonl
target/release/pixels target/comparison/images
run_roadfolk_comparison staged --output target/comparison/staged >target/comparison/staged.jsonl
target/release/pixels target/comparison/staged
run_roadfolk_comparison captures --scenes nightwalk noonwalk --output target/comparison/lighting >target/comparison/lighting.jsonl
target/release/pixels target/comparison/lighting
run_roadfolk_comparison motion --scenes map traverse repair zoom --output target/comparison/film >target/comparison/film.jsonl
target/release/pixels target/comparison/film
run_roadfolk_comparison captures --save fixtures/saves/dig-economy-0c73355.sav \
  --scenes map --output target/comparison/save >target/comparison/save.jsonl

scenes=(map walk far forest traverse)
run_roadfolk_comparison diagnostics --scenes "${scenes[@]}" >target/comparison/diagnostics.jsonl
run_roadfolk_comparison first --runs 4 >target/comparison/first.jsonl
run_roadfolk_comparison all --runs 4 --scenes "${scenes[@]}" >target/comparison/all.jsonl
tools/webgpu/report target/comparison/{first,all}.jsonl --csv target/comparison/timings.csv

# Isolate the workloads that coincided with background CPU activity.
run_roadfolk_comparison all --runs 2 --scenes map >target/comparison/targeted.jsonl
tools/webgpu/report target/comparison/targeted.jsonl --csv target/comparison/targeted.csv
```

The `captures`, `staged`, `sampling` and `motion` suites build `target/release/pixels`
on first use. Later runs use the [shared native release cache](../../README.md#release-builds)
and check `pixels.build.json` beside the executable.
Game, browser and test edits alone don't trigger a rebuild. A missing stamp
triggers a build, including for a manually compiled binary. Set `PIXELS_BIN`
only to use a specific executable and bypass these checks.

The validator checks 1280×720 dimensions and rejects blank stills. Sampling
hashes the decoded RGB bytes with SHA-256. Motion checks that the first and
last frames differ in RGB.

The [Blood comparator](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/apps/pngdiff/pixels.blood) reads the captured
PNGs without a browser or GPU. It writes one JSON record per pair, sorted
by filename with stills before motion. It ignores alpha, counts pixels by
their largest absolute RGB channel difference and writes an 8× amplified
`*-diff.png` for every still. Motion uses the original frame numbers
(1, 4, …, 178). For lattice and noise probes, see [ground sampling](ground-and-picking.md).
The [timings](../performance.md#webgpu-capture-comparison) exclude capture time.

[The paired runner](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/tools/webgpu/run.mjs) holds
`/tmp/roadfolk-browser-perf.lock` across each series. It opens a private
Chromium session on a disposable loopback origin, serves the packaged game
and calls the normal host. It checks the input digest on every page. Leave
the build alone during a comparison. The Linux browser arguments add
`--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=native`
to the project's ANGLE GL/EGL hardware setup. These are local test flags.
Normal players use their browser's own support.

- Every navigation creates a new game. No renderer shares a graphics
  context with the other. The guard checks the main canvas, detached
  canvases and OffscreenCanvas before the host loads. A hidden tab,
  unidentified/software adapter, changed device, unexpected context,
  extra GPU device, silent fallback or wrong work count invalidates the run.
- The `interrupt` suite first opens the published index under `target/web/`.
  It uses an agent-browser init script to record canvas requests, hold a
  device until an essential image fails, simulate a full store and throw a
  synchronous render error. It clicks the actual recovery links and checks
  the new page’s game state. It hides the WebGPU API before launch to
  test strict startup and automatic fallback. These rows have
  `"suite": "packaged"` in the output. The browser checks need hardware.
  The CI command `node web/test_abi.mjs` uses a polling
  Wasm probe and a mock device for the host’s failure paths.
- Round zero warms the browser, compiler and driver caches. It stays in
  the page data and is excluded from all medians. The four main rounds
  alternate the leading backend for each scene. The targeted check uses
  both orders once each. The runner deletes only
  the test origin's sprite database before each cold/warm pair. Both
  paths use the same release inputs. The server serves raw Wasm over
  local HTTP. These numbers cannot predict network download time.
- The current offline catalogue has 96 models and 152 poses, including the
  Harbour added since the historical runs above. It queues both HQs, all
  ruin kinds, animals and the normal models. It allocates the sheets and
  drains setup before timing geometry through pose generation,
  post-processing, shadow transfer, atlas filing
  and mips. The final fence is a one-pixel GL read or WebGPU queue
  completion. The page data includes separate setup, submission and
  navigation-through-completion times.
- Play uses seed 7, a 64² economy after 12,000 ticks, and a 1280×720 canvas
  at device scale 1. First and ready are navigation to the first returned
  game frame and to the frame that submitted all models and figure jobs.
  The current runner checks for 94 models and 548 figure jobs. Walk also
  requires the first-person scene. The loading gaps start
  after the first frame and include the last loading frame. Allow three
  seconds to settle, then keep 300 consecutive frame-return gaps. Each
  percentile uses nearest rank within its page. Report the median of page
  statistics, including the per-page maximum. These gaps include CPU,
  queue, browser and refresh effects. They do not measure uncapped GPU
  throughput or physical display time.
- The first-frame-only suite stops before a second frame can delay the
  fence. Diagnostics separately instrument browser APIs, introduce fences
  and count payloads. Storage counts are checked with a readonly transaction
  after the last sample. The reporting script rejects diagnostics, mixed
  builds and incomplete pairs.
- The staged capture pauses before the first live frame. It checks the
  simulation tick, mode and completion before taking a screenshot with
  the usual bake budget, cache and wall clock. It excludes the first
  three seconds after art is ready. Only the final paused frame reads a
  fixed time of 60.125 seconds since open. Earlier loading, the 20 ms
  bake budget and the storage races run on the real clock. This matches
  flags, lighting and timed messages across pages. No clock override
  is used in the timing runs.
- Fixed-step captures use browser screenshots to check presentation.
  The motion check takes one PNG every third simulation frame
  before the browser recycles the canvas. Compare the lossless sources
  before cropping and encoding the MP4s. The movement keys are held for
  fixed frame counts. Elapsed-time play can end at slightly different
  camera positions. Pixel comparisons use the fixed-step frames and the
  separately aligned staged captures.
