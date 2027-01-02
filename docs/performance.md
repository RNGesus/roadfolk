# Performance checks

Use the same compiler, build profile, CPU and GPU for both revisions. Keep other builds
idle while timing. Don't compare the timing line as part of the simulation output.

## Native handoff

For routine development use `tools/blood quick` at the checkout root. It runs check,
lint and `tools/blood test --all-reaching --skip-tag slow` in debug. It keeps Blood's
per-test cache and never reads or writes a full handoff receipt.

For a release or an explicit full check, use `tools/blood handoff`. It runs `tools/blood check`,
`tools/blood lint`, `tools/blood test --all-reaching` and
`tools/blood test --all-reaching --release` in order. It then repeats the
[figure compatibility test](experiments/igpu-figures.md#regression-checks)
in a separate process with Mesa limited to OpenGL ES 3.0. The default timeout is
300 seconds per test. With no display it uses `xvfb-run -a` when available.
An ordinary test command never consults a handoff result.

A successful local run leaves a timestamp bound to a checksum in the repository's
private `roadfolk/handoffs` cache. The key covers manifests, lockfile, app and package
trees including tests, assets, fixtures, the ruin paintings in `docs/concepts/ruins`
that a native test reads, the launcher, toolchain, build and graphics settings, host
boot, system package state and the surfaceless EGL driver. Only identical keys wait
for one another. The launcher checks again after waiting or running. It prints the
timestamp and key prefix on reuse. CI and machines without a verifiable host
(including missing `eglinfo` or Debian package state) run the checks directly. Use
`tools/blood handoff --fresh` to invalidate a previous pass and repeat the
sequence. Blood's own per-test verdict cache stays enabled.

## Development workflow measurements

On this 12-CPU Linux host a native handoff covering 589 tests in each profile
used 741.28 CPU-seconds and 145.50 seconds elapsed. The debug run reused
472 verdicts. The verified repeat took 0.29 CPU-seconds and 0.31 seconds elapsed.
Removing the unrelated turntable member in a scratch copy left both release
files untouched. Rechecking the graph cost 0.15 CPU-seconds for the game
and 0.17 for Wasm, then 0.04 and 0.05 on subsequent calls.

| Local workload | Earlier CPU | Updated CPU |
|---|---:|---:|
| One idle watcher scan, median of 50 | 5.56 ms | 1.73 ms |
| Walk review, 50 PNGs | 9.18 s | 5.24 s |
| Browser sampling case alone | 9.15 s | 7.23 s |
| Browser suite, warm modules | 43.47 s | 39.64 s |

The watcher and review comparisons used `e0e1511a` as the baseline. Reviews
covered seed 7 at 640×480 with buildings, animals, nature, a watchtower and
part colours. All images and the 29 full gameplay PNGs matched byte for byte.
The full gameplay script saw little change with warm bakes. Select one scenario
or reference group to avoid preparing the others.

The browser measurements use the earlier local audit as a baseline. Each timing
is one run and the sampling case overlaps the suite. Elapsed time for the full
suite went from 17.14 to 19.53 seconds. Sharing a figure bank means the sampling
worker waits for a capture to finish. Use `node web/test_abi.mjs -k sampling`
to check that case independently.

## Test timings

Use `tools/blood test pkg/walk --skip-tag slow` for a focused run. Aim for under
10 seconds for a focused change, 30 seconds for a warm quick pass and two minutes
for PR feedback. These are targets. Record cache state, CPU and wall time when
comparing runs. Use `--slowest 5` to check for new bottlenecks.

| When | Native Blood selection | Other coverage |
|---|---|---|
| Local quick | Debug, skip `slow` | Check and lint, hardware EGL for quick GPU cases |
| Game PR | Debug and release, skip `gpu,slow` | Web ABI, scripted play and a smoke frame |
| Local nightly task | Full native handoff on the latest `main` | Hardware EGL, full figure comparison and Mesa ES 3.0 compatibility |
| Manual GitHub CI | Debug and release, skip only `gpu` on hosted runners | Extra simulation seeds and full gameplay captures |
| Manual GitHub CI on trusted hardware | Debug and release, select `gpu` on `main` | Full figure comparison in release and a separate Mesa ES 3.0 check |

The local T3 task runs at 03:00 Berlin time in an isolated checkout. It runs
`tools/blood handoff --fresh` and reports failures in GitHub issues.

The manual [GPU job](../.github/workflows/ci.yml) needs the [self-hosted runner label](experiments/igpu-figures.md#regression-checks)
in `ROADFOLK_GPU_RUNNER`. Without it, GitHub skips GPU tests. Hosted captures use
software rendering and cannot establish hardware pixel parity. Before release,
run the full native handoff on a GPU host.

Tag tests opening a hardware context with `gpu`. Independently, consider `slow` for
a test taking at least three seconds in either profile. Confirm the timing and
document the regression, why a quick check misses it and what changes put it at risk.
Keep a fast example when expanding a sweep.

| Changes | What the longer check catches that a small example can miss |
|---|---|
| Tick order or randomness | Replay across seeds and mid-job reloads can expose a divergent decision many ticks later. |
| Saves or dispatch | Continuing old saves can expose lost reservations, deliveries or moved portals before checksums diverge. |
| Shaders or figure baking | Hardware readback across the full bank catches pixel and mask differences outside a sample. |
| Construction, routes or portals | Playing through a complete journey catches failures between individually valid steps. |
| GPU resource ownership | Rebuilding caches and interrupting preparation expose stale handles and picking errors across frames. |

Two uncached debug runs on 2 January 2027 at `7a8e84ff` found five more cases
above the cutoff. The first run excluded GPU tests and the second included them.
The local nightly task and manual CI runs include these cases.

| Change at risk | Regression the extended fixture checks | Debug range |
|---|---|---:|
| Supply inspector and restoration | Switching from a bakery through a walk and a new dig site leaves a stale inspection trail. | 16.9–17.9 s |
| Demo construction on foot | A new crew is missing on the first tick when a walking scene already exists. | 16.4–17.4 s |
| Neighbour lighting | Moving the camera, growing and removing a tree leaves stale light on its neighbour. | 5.1–5.3 s |
| Supply panel layout | At one of five viewport and building combinations the panel blocks the pin or the top bar hides a label. | 4.8–4.9 s |
| Flag goods | A visible sprite corner clips through a particular combination of slope, path and traffic. | 4.1–4.2 s |

On the same Ryzen 5 PRO 5650G with Blood 0.0.30 and hardware EGL, the debug
test command with `--skip-tag slow` and verdict caching disabled took 40.96 s
before and 27.54 s after tagging those cases (231.43 and 203.70 CPU-seconds).
These are single observations. Two warm `tools/blood quick` passes including check
and lint reused 544 verdicts each and took 23.00 s and 13.20 s. Host load varied.

On 29 December 2026, we timed all 583 tests at `ed6cf3dc` with Blood 0.0.26,
12 logical CPUs and hardware EGL. We tagged the 74 tests that took at least
3 seconds in either full run, including five already tagged. These accounted
for 84% of summed debug test time and 87% in release. Tests run concurrently,
so those sums differ from elapsed time.

| Selection | Debug wall | Debug CPU | Release wall | Release CPU |
|---|---:|---:|---:|---:|
| All 583 tests | 137.82 s | 996.01 s | 38.43 s | 273.67 s |
| 509 tests with `--skip-tag slow` | 27.37 s | 181.12 s | 19.40 s | 138.93 s |

The three longest debug cases were the ring walk (34.06 s), shrine walk
(33.86 s) and high-shaft picking (32.58 s). In release the longest was the
diagnostic map and lineup cache test (14.39 s). All four need the GPU.

Each cell comes from one run, full suites first, then filtered suites after tagging.
CPU time includes user and system time across processes, including compilation.
The cutoff describes the full-run sample. Load, cache state and the mix of tests
can move individual cases across it. Recheck borderline cases before changing tags.

To refresh the timings, run these separately on a GPU host. Set `--slowest` at
least as high as the count from `blood test --all-reaching --list`. Use the cache
override only for fresh measurements. The timeout gives slow GPU tests room to finish.

```sh
BLOOD_NO_VERDICT_CACHE=1 BLOOD_TEST_TIMEOUT_MS=300000 /usr/bin/time xvfb-run -a blood test --all-reaching --slowest 1000
BLOOD_NO_VERDICT_CACHE=1 BLOOD_TEST_TIMEOUT_MS=300000 /usr/bin/time xvfb-run -a blood test --all-reaching --release --slowest 1000
```

## Worktree reuse and remaining CPU costs

Two linked checkouts of a disposable repository used the same compiler object
cache and started with empty `target/` directories. The first populated the
[shared cache](../README.md#release-builds). The second restored independent,
byte-identical outputs. The web command includes publishing assets and gzip.
These are single observations on Blood 0.0.26, including child processes.

| Step | First CPU | Second CPU | First elapsed | Second elapsed |
|---|---:|---:|---:|---:|
| Web build with `--once` | 95.39 s | 0.23 s | 18.45 s | 0.24 s |
| Native game | 25.18 s | 0.16 s | 5.92 s | 0.17 s |
| ABI probe | 4.70 s | 0.03 s | 1.30 s | 0.04 s |
| PNG comparator | 4.55 s | 0.05 s | 1.87 s | 0.05 s |

A debug handoff in the 583-test profile reused 393 verdicts and consumed
651.6 CPU-seconds. Blood 0.0.26 could not verify native link inputs for
`apps/native`, `pkg/bake` or `pkg/platform`. On this Linux host `libm.so` is a
GNU linker script. The platform C code doesn't use libm. Removing the explicit
`m` dependency let Blood verify the link and reuse eligible debug verdicts.

To check reuse, run each command twice and look for `cached=1` on the second run.

```sh
tools/blood test platform -k "raw events"
tools/blood test bake -k "sky and camera fitting"
tools/blood test native -k "web cache: play catalogue"
```

These three cases reported `Pure` and `cached: true` with `--json`. The
headless GPU test was `HostEffectful`. Release tests also run again.

Blood classified the stateful mock clock and in-memory save store as
`HostEffectful` even for read-only scenarios. The transport overview's
`sort_u64` also made callers `RunDependent`. Read-only fixtures now use
a fixed clock and an empty store that fails on writes. The overview uses
the stable radix sort, which can allocate scratch space. On a synthetic
8,192-value window with duplicates, cloning and sorting cost about 25 µs
in release, up from 17 µs. The sorted values were identical.

A repeat of the same 27 native tests using `game_of` at `e5c690c9` used
30.70 CPU-seconds and 10.99 seconds elapsed, with no cached verdicts.
After the changes the repeat reused 26 verdicts and used 1.37 CPU-seconds
and 0.78 seconds elapsed. The test that advances the clock still ran.
The first run with changed inputs took 54.49 CPU-seconds including compilation.
This sample measures local debug iteration, not the full suite.

The launcher keeps ordinary native test bakes under
`$XDG_CACHE_HOME/roadfolk/tests/{dev,release}/`, with four directories
per profile selected by executable hash. Each hit still requires the
complete build and slot checksum, plus GPU identity for models. A collision
replaces a slot and can cost a later bake. Different test binaries cannot
reuse each other's results. Tests of cold starts and cache repair keep
their own temporary stores. The game and screenshot tools have separate slots.

On the same machine the release `walk` test selected by
`-k "economy 64 walk scene"` took 4.57 seconds before and 4.17 seconds
after reusing outline corner indices and voxel coordinates across rays.
These are single observations. Seed 7 walk captures at the watchtower,
ring and shrine matched byte for byte at 640×480.

With both Wasm modules cached, a run of `node web/test_abi.mjs` used 65.57
CPU-seconds in 15.18 seconds elapsed. In a separate run, timing each game
case with Node's `process.threadCpuUsage()` measured 60.90 CPU-seconds across
17 workers. The walk capture (14.25 s), one-frame benchmark (12.46 s) and
map screenshot (12.42 s) accounted for 64% of that worker total. Staged
sampling added 9.18 s. Worker timings exclude startup and work outside
the measured threads.

[Select a case](../web/README.md#verification) before starting workers.
With warm modules, `node web/test_abi.mjs -k lineup:missing` used 0.65 CPU-seconds
and 0.51 seconds elapsed. The full command used 65.54 CPU-seconds and 15.35
seconds elapsed in the same checkout. These are single runs of different amounts
of work. The full command still runs every case.

With the [shared in-memory figure bank](../web/README.md#verification) and
the walk changes, all 25 checks used 43.47 CPU-seconds in 17.14 seconds
elapsed. The first capture produces the bank before the other two start.
Budget for that wait even though the suite does less work overall.

## Historical Python tooling costs

These measurements predate the removal of Python tooling; they are not timings for the current launchers.
A native port can save only the CPU consumed by the tool itself. For example,
the Python side of a one-image `shots.py compare` used 12 ms while the child
processes used 1.97 CPU-seconds including build work. A warm release input
check took 12 ms of Python CPU, a WebGPU input fingerprint 16 ms, and a web
watcher snapshot 8 ms. A gzip miss for a 5.1 MB module took 160 ms. The
watcher reuses the result on a hit.

The turntable packer now uses Blood. For one 60-frame, 38 MB capture
the previous Python tool at `b907c183` and both commands below produced
byte-identical HTML. The medians of three runs include startup and file I/O
with the release binary already built. Peak memory is Linux resident set size.

| Packer | CPU | Elapsed | Peak memory |
|---|---:|---:|---:|
| Previous Python viewer generator | 0.44 s | 0.46 s | 325 MiB |
| Previous `tools/turntable.py` launcher | 0.08 s | 0.11 s | 17 MiB |
| `target/release/turntable` | 0.06 s | 0.07 s | 3.8 MiB |

The launcher includes the build freshness check. The native packer streams
each encoded frame to an atomic output file. A streaming Python prototype
also reduced peak memory to 20 MiB, so part of the improvement comes from
avoiding intermediate copies of the entire viewer.

On this project, `python3 -I tools/token-report.py --json --top 0` took 1.59 s
before caching and 0.12 s on repeat with unchanged transcripts. With
`--images`, the first scan with an empty Claude cache took 13.13 s and
a repeat took 0.20 s. These are elapsed times. The Pi rows and Claude image
summary matched the previous implementation. Changed files are rescanned
individually. Pass `--no-cache` for fresh measurements.

The old shrine film export used NumPy and SciPy. Its packing stage was not timed.
The [Blood exporter](../tools/films/shrine/README.md) now emits both files directly.

## PNG comparison

The release build of `pngdiff.main` and the Python tool from `c68e8ac7` produced
the same reports, exit codes and decoded overlay pixels. The native encoder can
omit the redundant alpha channel on an opaque overlay. Compare the decoded pixels
when checking parity.

| Workload | Python wall | Blood wall | Python CPU | Blood CPU |
|---|---:|---:|---:|---:|
| Identical demo files | 55 ms | 16 ms | 54 ms | 15 ms |
| Adjacent demo frames | 1,909 ms | 29 ms | 1,906 ms | 28 ms |
| Demo vs. building lineup | 1,782 ms | 30 ms | 1,779 ms | 29 ms |
| Adjacent frames with overlay | 1,930 ms | 68 ms | 1,921 ms | 68 ms |
| 13-file directory, one changed, with overlay | 2,062 ms | 277 ms | 2,061 ms | 278 ms |
| Same directories with `PNGDIFF_BIN` set | 2,062 ms | 234 ms | 2,061 ms | 235 ms |

These are medians of three timed runs after one warm-up, including process startup
and file I/O. CPU includes user and system time across child processes. Single pairs
used the prebuilt binary. The first release build took 3.07 seconds with an existing
Blood object cache. At the time, the default directory command included one warm
build check. It now uses the [native release cache](../README.md#release-builds).

To reproduce, use the [reference captures](../README.md#beforeafter-screenshots)
and replace only `demo.png` in the second directory with frame 11 instead of frame 10.
Both frames used seed 7, 12,000 warmup ticks, 1600×1000, UI scale 1 and zoom 2.8.
They differed at 25,506 pixels. The lineup comparison changed every pixel.

## WebGPU capture comparison

This is a historical two-renderer comparison. Use the
[paired tools at 283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce)
for the commands below. The [current comparator](webgpu/README.md#reproduce)
uses `--reference DIR` to compare two WebGPU runs.

The [Blood comparator](../apps/pngdiff/pixels.blood) and the Python tool at
`03b0b885` produced identical parsed JSON for 66 reports and identical decoded
pixels in all three still differences. Unlike the two-file PNG comparison,
this command ignores alpha and reports per-channel RGB differences.

| Workload | Python wall | Blood wall | Python CPU | Blood CPU | Python peak RSS | Blood peak RSS |
|---|---:|---:|---:|---:|---:|---:|
| Three still pairs with difference PNGs | 248 ms | 58 ms | 247 ms | 57 ms | 40.3 MiB | 11.1 MiB |
| 60 traverse frame pairs | 2,134 ms | 396 ms | 2,132 ms | 395 ms | 37.2 MiB | 11.8 MiB |
| Three ground scenes, 18 PNGs | 1,297 ms | 51 ms | 1,296 ms | 50 ms | 43.9 MiB | 27.4 MiB |

These are medians of five runs after one warm-up per tool, alternating order
on the same 1280×720 WebGL 2 and WebGPU captures. Each run includes process
startup and file I/O. CPU time includes user and system time. Capture and
compilation are separate. The first release build took 4.72 seconds with
an existing Blood object cache, so reuse the binary across comparisons.

To reproduce, follow the [ground and motion instructions](webgpu/ground-and-picking.md#reproduce).
For stills, copy just the ordinary animals, walk and forest pairs to a separate
directory. Run `target/release/pixels DIR` on each directory, adding `--ground`
only for the probes. For the baseline, use `git show 03b0b885:tools/webgpu/pixels.py >target/pixels-old.py`
and run `python3 -I target/pixels-old.py` with the same arguments. We used Blood
0.0.26 and Python 3.13.5. Only the historical baseline requires Pillow (11.1.0 in this run).

## Unchanged Wasm builds

On this checkout, `tools/web-dev --once` took 2,007 ms elapsed
and 2,542 ms of CPU time at `9595ee08`. With [release reuse](../README.md#release-builds)
it took 104 ms elapsed and 100 ms of CPU time. These are medians of three
unchanged runs after one warm-up per version with Blood 0.0.26. The timing
includes Python startup, child processes and site publishing. Both the raw
module and gzip file were byte-identical across versions.

To recheck, time the command with `/usr/bin/time` and add user and system time
for CPU cost. Leave the source, compiler and outputs unchanged between runs.
The build ID updates on each publish. The two module files keep their timestamps
on a cache hit.

The [ABI test](../web/README.md#verification) also reuses its separate debug
probe. Preparing and reading the probe took 1,290 ms elapsed and 4,720 ms of
CPU time at `5e20fb91`, compared with 80 ms elapsed and 90 ms of CPU time on
a cache hit. Both measurements include Node startup and use the median of
three runs after one warm-up. The resulting Wasm bytes matched. These times
exclude the assertions and game tests, which still run every time.

## Simulation

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
for size in 64 96 128; do
  target/release/roadfolk --headless --seed 7 --map-size "$size" --minutes 60
done
```

Compare the final checksum **and** the per-minute reports on each size. The scenarios
aren't identical across sizes. Warm up once, then alternate binaries for five pairs and
compare median simulation times (72,000 ticks, excluding startup).

The figures below come from the Rust version. See the
[migration report](blood-migration-experiment.md) for Blood's. On the development host with
Rust 1.100.1, the baseline (`f5fa270`) spent about 64% of
timed simulation phases growing plants on the default map. The new object grid rebuilds
a list of young plants on the first tick after a load or mutable access; otherwise it only
advances that list. The derived list isn't in saves or checksums.

| Map | Baseline | Indexed growth | Checksum, both builds |
| --- | ---: | ---: | --- |
| 64×64 | 273 ms | 100 ms | `d9fccb9fa6af7c22` |
| 96×96 | 640 ms | 208 ms | `b455a79e6150ba64` |
| 128×128 | 953 ms | 124 ms | `06f085ac1348cb87` |

To compare two builds, give each its own output file with `-o`. `blood profile native.main` shows
where the time goes.

## Map renderer

Native captures and benchmarks reuse figures and building sprites. For a cold
run, set `XDG_CACHE_HOME` to a fresh directory only when launching the built
game. Blood uses that variable for its own dependencies too. Run the same
executable again with the same directory for a warm measurement. Different builds,
including GPU tests, replace each other's entries. Give each build its own
directory when alternating binaries. Keep Mesa's shader cache fixed with
`MESA_SHADER_CACHE_DIR`.

For routine comparisons, build A and B at different paths and run each with
`ROADFOLK_BIN=target/release/A tools/capture ...` or its B equivalent. The launcher
sets `XDG_CACHE_HOME` only for the game. It preserves an explicit Mesa directory
or uses the original cache root for Mesa. Linked worktrees share bakes under
`$XDG_CACHE_HOME/roadfolk/bakes/` (normally `~/.cache/roadfolk/bakes/`), grouped
by repository and executable SHA-256. The launcher keeps the eight most recently
used builds per repository plus any used in the past hour. CI, non-Git copies
and unavailable shared storage fall back to `target/capture-cache/` per binary path.

The game checks each slot's size, checksum and structure against the running
executable. Building checks include vendor, renderer, driver version, maximum
samples and software rendering status. Switching GPUs can replace building
slots. Figures are CPU-generated. Writers rename complete files into place.

Two linked checkouts captured the same 1600×1000 demo at seed 7, warmup 12000
and zoom 2.8 with identical game binaries and the same GPU. The first run used
12.57 CPU-seconds and 4.56 seconds elapsed. The second used 1.56 CPU-seconds
and 2.15 seconds elapsed, reusing all 594 files (57 MiB) without a rewrite.
After truncating one building entry, a third run replaced only that entry.
All three PNGs were byte-identical.

For controlled cold runs like the one below, launch the executable directly.
Set `ROADFOLK_FIGURE_CACHE=0` and `ROADFOLK_MODEL_CACHE=0` to bypass both caches.

To isolate the building cost, start with a private cache directory. Warm the
figures and Mesa shaders once. Then time the same capture with the building
cache bypassed, empty and warm. Compare PNG bytes as well as elapsed time
and user plus system CPU time.

```sh
cache=$(mktemp -d)
capture() {
  XDG_CACHE_HOME="$cache" MESA_SHADER_CACHE_DIR="$cache/mesa" target/release/roadfolk \
    --seed 2 --size 1200x960 --look-at 10,7 --dig-stage 1,4 --zoom 3.0 \
    --screenshot-frame 10 --screenshot "$cache/$1.png"
}
ROADFOLK_MODEL_CACHE=0 capture prime
time ROADFOLK_MODEL_CACHE=0 capture bypass
time capture cold
time capture warm
cmp "$cache/bypass.png" "$cache/cold.png"
cmp "$cache/cold.png" "$cache/warm.png"
```

The map and building lineups can reuse each other's bakes. Normal and
`--debug-parts` colours have separate entries, as do the large headquarters
and the castle. Live mill sails, landmarks, nature and the walk's meshes
are outside this cache. Benchmark startup includes the work of loading the
sprites. Steady-state frame timings exclude it.

```sh
target/release/roadfolk --demo --seed 7 --map-size 128 --warmup 12000 --zoom 2.8 \
  --size 1600x1000 --screenshot-frame 100 --screenshot target/map.png
```

Use `tools/blood run pngdiff.main --release -- BASE NEW` on the two captures, and `tools/test-walk.sh` for camera changes,
construction and travel. For CPU profiling, time terrain projection, road preparation (not
drawing), and sprite-list assembly through sorting separately with `Clock.now_ns()`.
Discard the first 20 frames. On the same host, the median times over 80 stationary frames
went from 322 to 1 µs, 124 to 10 µs and 247 to 49 µs respectively, with no changed pixels.
These are CPU preparation times, not GPU timings or frame rates. Panning and zooming
invalidate projected geometry.

### What the native figure cache saves

On the Linux release build at [68899c0](https://github.com/RNGesus/roadfolk/commit/68899c09a3508207bfc727363dd4f18f9a2bd53d)
(Blood 0.0.24, LLVM 23.1.5, Ryzen 7 7800X3D with Radeon integrated graphics), the
same map capture took 3.85 s with `ROADFOLK_FIGURE_CACHE=0`, 3.83 s with an empty
cache and 3.78 s warm. CPU time across threads was 9.16, 9.10 and 2.74 s.
These are medians of three runs per mode with a fixed Mesa shader cache.
To repeat this figure-only comparison on builds with a building cache,
set `ROADFOLK_MODEL_CACHE=0` for every run.

```sh
target/release/roadfolk --seed 2 --size 1200x960 --look-at 10,7 --dig-stage 1,4 \
  --zoom 3.0 --screenshot-frame 10 --screenshot target/shrine.png
```

Each row below gives the median saving within pairs of warm and disabled runs.
Other builds were sometimes active. The 29-image suite had no consistent
elapsed-time improvement. Each workflow produced identical PNGs across modes.

| Workflow | Pairs | Elapsed time saved | CPU time saved |
| --- | ---: | ---: | ---: |
| Same map with `--debug-parts` | 5 | 1.47 s | 6.74 s |
| Building lineup at 1600×1000, zoom 1.5 | 6 | 0.36 s | 0.36 s |
| `tools/shots.sh capture` (13 images) | 5 | 0.85 s | 13.87 s |
| `tools/test-walk.sh --full` (29 images) | 5 | mixed | 19.35 s |
| `tools/variants`, three overhead variants in parallel | 5 | 0.27 s | 29.38 s |
| Same variants in the default first-person view | 3 | 0.04 s | 0.06 s |

The map normally bakes figures alongside models. With `--debug-parts` most
models are ready before the figure jobs start, so removing that work saves
more elapsed time. The variant runs used the stone ring on seed 7, with
`--view 'demo&seed=7&look-at=18,5&zoom=2'` for the map.

Count launches when estimating a batch. A sequence with `--screenshot-count`
prepares one scene. Changes to the camera, seed and `--tune` file reuse the
same figures. A different executable needs fresh bakes. Ordinary first-person
captures and turntables only use the cache for the initial wares. The fast
gameplay script, simulation reports and browser never use it.

## Restoration cost

To reproduce the [gallery measurements](concepts/restoration/README.md) on a hardware GPU,
run the following from the repository root. Add the landmark name to the filter to check just
one model, for example `-k 'restoration: cost shrine'`.

```sh
BLOOD_NO_VERDICT_CACHE=1 blood test --all-reaching --release -k 'restoration: cost' --show-output
```

Each landmark has seven rows per view. State 0 is the original ruin, 1, 3 and 5 are work
in progress, and 2, 4 and 6 show completed repairs. The probes use the first landmark of
each kind on seed 7. Both views use the same site, including the harbour at `26,11`.

- The [map test](../pkg/bake/bake_tests.blood) counts colour, surface and shadow bytes.
  It checks the edges of every sprite, including the floating pieces, for clipping.
- The [walk test](../apps/native/native_tests.blood) counts visible stone, ink and moving
  meshes at 40 bytes per vertex and four per index. It checks that retired meshes release
  their GPU slices and the terrain buffer stays in place.

Both figures exclude temporary buffers and allocator overhead. Compare counts and bytes
at the same pose. Wall times vary with machine load and have no pass threshold.

With the first temporary models on seed 7, keeping all seven appearances consumed 26,982,088
bytes of map data and 47,503,848 bytes of walk geometry for one tower. Releasing old versions
left 3,854,584 and 6,786,588 bytes after stage three on the same machine. The tests check
current sprite counts, release of obsolete mesh data and GPU slices, retention of the terrain
buffer and a return to the original map. The model sizes will change with art passes.

In a live walk, a repair keeps its old, fully lit model until the new stone, ink and moving
parts can be exchanged together. The game checks a 5 ms budget between batches. It splits
the outline and lighting passes and defers the map version while on foot. On the same seed,
a release build took about 190–220 ms of total work per tower change. The longest single
step was about 15–23 ms across repeated runs. Generating the source geometry is still one step, up to 67 ms for
the larger stone ring in this run. These are CPU measurements on one machine, with no
frame-time guarantee. First sightings, review sheets and offline captures still build
the requested version in full.

Selection reuses both bakes. The map keeps a one-bit mask for each visible ruin
sprite and for the poses of buildings that can overlap it from in front. Two
sites showing the same sprite share its mask. The map releases the mask when the
last copy leaves the view. For the live mill it uses the palette picture, so the
tips of moving sails can differ slightly from the clickable outline.

The walk keeps the lighting grids for the current stone and floating pieces.
They change with the mesh. On seed 7, the finished watchtower at 56,44 used
58,768 bytes of map masks and 464,648 bytes of walk grids in addition to the
model costs above. Moving the pointer requires no GPU readback in either view.
