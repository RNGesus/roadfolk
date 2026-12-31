# Where the first walking frame spends its time

> Historical two-renderer comparison. Run the paired commands below at
> [283cf522](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
> For current WebGPU checks, see [the runner guide](README.md#reproduce).

[Issue #196](https://github.com/RNGesus/roadfolk/issues/196) compares the walk
near headquarters, a forest start and a moving walk that begins at HQ. The
first view waits mostly for CPU work shared by both renderers. In a separate
WebGPU measurement the first two render passes at HQ took about 12 ms.
The first on-foot callback in the CPU profile took 879 ms.

## CPU profile

These are cold captures on Chromium 159, Linux, Radeon Renoir, 1280 × 720.
I used the release browser runner's seed 7 economy at tick 12,000. I recorded
the CPU and GPU profiles in separate sessions and excluded both from the
release timing series. Each profile is one launch per renderer and scene.

I recorded Chromium's V8 CPU samples, user timings and timeline events on
the original release. The Wasm module had SHA-256 prefix `702f3f974f10`.
I matched the function indices to a second build with `--symbols` after
checking that its first 4,882,880 bytes matched the entire shipped module.
I separated three intervals using the runner's first frame, first
`roadfolk_loading` result with the foot flag, and start of steady play.
The entry interval is the single animation callback that set the flag.
The percentages below include callees and count only samples on the
game's frame stack. A sample can belong to several rows. The forest and
moving GL profiles came from a later session with the same control Wasm.

| Phase and stack | HQ GL | HQ WebGPU | Forest GL | Forest WebGPU | Moving GL | Moving WebGPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Scene construction in `SceneBuild.step` | 89.9% | 96.2% | 93.9% | 97.3% | 90.2% | 96.0% |
| Building models in `step_building` | 73.6% | 78.4% | 76.7% | 79.2% | 73.5% | 78.3% |
| Traversing the occlusion grid in `trace_cells` | 57.7% | 61.5% | 60.8% | 62.6% | 58.0% | 61.5% |
| Filling the grid | 10.2% | 10.9% | 10.7% | 11.2% | 10.3% | 10.9% |
| First on-foot callback | 1,153 ms | 879 ms | 377 ms | 132 ms | 890 ms | 893 ms |
| Entry spent building visible yards | 47.3% | 61.2% | <1% | <1% | 59.2% | 61.3% |
| Entry spent opening the renderer in `Trail.open` | 31.3% | 12.4% | 91.3% | 82.2% | 13.5% | 12.2% |
| Entry spent preparing meshes in `Trail.ready` | 15.4% | 19.8% | 1.7% | 6.4% | 19.9% | 19.9% |
| Steady frame composition | 25.8% | 30.5% | 20.9% | 24.5% | 25.7% | 31.1% |
| Steady drawing in `Trail.draw` | 19.5% | 34.5% | 18.4% | 42.1% | 17.8% | 34.1% |

The forest still prepares the town's buildings before entry. It has less
work on the entry frame itself because `draw_yards` only asks for yards in
view. Mesh packing alone took 6.0% of the HQ WebGPU entry samples. Steady
composition includes visibility tests, animation, scene traversal and
assembling the draw list. Inlining prevents a separate estimate for the
visibility predicate. During movement `Models.yard` accounted for 3.9% of
steady CPU samples and `trace_cells` for 1.4%.

## WebGPU work

I enabled `timestamp-query` on the same hardware adapter for a separate
diagnostic run of the original Wasm (`702f3f974f10`). For each frame I summed the end minus start timestamps of
the render passes. These times exclude CPU preparation, queue waits before
the passes, transfers outside the passes, and presentation. Resolving the
queries added 32 bytes of diagnostic readback per steady frame. The normal
game doesn't request the feature.

| View | GPU entry | GPU steady median | GPU steady p95 | Indexed draws | Immediate draws | Adjacent repeats | Vertex + index bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HQ | 11.96 ms | 11.78 ms | 12.46 ms | 91.9 | 92.5 | 2.0 | 517,751 |
| Forest | 8.58 ms | 8.46 ms | 8.64 ms | 160.0 | 13.0 | 8.0 | 176,069 |
| Moving | 11.87 ms | 11.67 ms | 12.49 ms | 97.0 | 81.3 | 2.8 | 474,137 |

Draws and upload bytes are per-frame averages over 300 frames. Indexed
draws include retained meshes. The forest had more indexed draws but
about 193,000 triangles per frame against 809,000 at HQ. The moving walk
averaged 686,000. As in the [original profile](verification.md#walking-profile),
few adjacent solid draws shared a mesh, range and textures. These results
support keeping the existing visibility rules, contacts, mesh order and
draw passes.

## Upload calls and GL timers

I timed the browser calls that take vertex and index data on separate
cold launches of the original Wasm (`702f3f974f10`), one per view and
renderer. For GL these were `bufferData`
with a payload and `bufferSubData`. For WebGPU they were `writeBuffer`
on vertex and index buffers. This is wall time inside the API calls,
including any synchronous stalls. It excludes mesh construction, staging
before the call, allocation by size alone and the time until a queued
copy finishes. I checked the call totals against the runner's counters.

| View | API | Calls on entry | Time on entry | Calls per steady frame | Time per steady frame |
| --- | --- | ---: | ---: | ---: | ---: |
| HQ | GL | 166 | 50.6 ms | 180.5 | 0.11 ms |
| HQ | WebGPU | 6 | 47.4 ms | 2.0 | 0.15 ms |
| Forest | GL | 28 | 0.4 ms | 26.0 | 0.04 ms |
| Forest | WebGPU | 6 | 4.2 ms | 2.0 | 0.06 ms |
| Moving | GL | 166 | 54.2 ms | 158.9 | 0.11 ms |
| Moving | WebGPU | 6 | 44.5 ms | 2.3 | 0.14 ms |

Steady values are means over 300 frames. Individual calls are often
shorter than the browser clock resolution. The averages indicate scale
only. WebGPU used many fewer calls, but the measured differences are
small relative to a frame. The first upload at HQ is substantial, yet
it cannot account for most of the wait to enter first person.

On the same GL pages I used `EXT_disjoint_timer_query_webgl2` from the
first `gl.drawElements` call through the end of the frame. The GPU clock did not
report a disjoint event. I used the 299 available steady results for each
scene. The final query on each page was still pending at collection.

| View | GL entry | GL steady median | GL steady p95 |
| --- | ---: | ---: | ---: |
| HQ | 10.39 ms | 10.03 ms | 10.72 ms |
| Forest | 7.05 ms | 6.31 ms | 6.53 ms |
| Moving | 10.35 ms | 10.01 ms | 10.71 ms |

This interval can include idle gaps between draws. The WebGPU timestamps
above sum individual render passes. Their different scopes preclude
ranking the two APIs by subtracting one table from the other.

## What changed

The grid traversal now advances the flattened cell index by a signed
stride and checks the axis it just crossed. The original boundary ties
still advance Z, then Y, then X. For diffuse sky light, each corner now
traces the union of directions with a positive weight for any face sharing
that corner. Using only one face or the averaged normal could drop rays
that contribute to another face. Direct sunlight and the separate granite
facet calculation still use every direction.

To separate the two costs I ran each release Wasm variant three times
in Node with the existing mock GL, a frozen frame clock and no cache.
All nine launches took 173 steps to reach the first on-foot callback.
The median CPU time before that callback fell from 6,879 ms to 6,228 ms
with signed strides, then to 5,678 ms with the sky mask as well. The
callback itself took 796, 770 and 741 ms respectively. The browser also
has to schedule frames and submit actual draws.

## Release comparisons

The [72 release launches](walk-timings.csv) include round zero, which was
discarded from the medians. Each build then ran two measured rounds with
opposite renderer order. Each cold page followed cache clearing and was
paired with a fresh warm navigation. Every steady sample covered 300
frame gaps. The original Wasm starts with `702f3f974f10` and the updated
one with `754e5e585209`. The control predates the default renderer switch.
Both series selected the backend explicitly. I ran the builds in separate
blocks about an hour apart. The alternation balances renderer order within
a build, while the before/after comparison can include machine drift.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs play --runs 2 --scenes walk forest traverse >target/walk.jsonl
tools/webgpu/report target/walk.jsonl --csv target/walk.csv
node tools/webgpu/run.mjs captures --scenes walk forest tower side noonwalk nightwalk --output target/stills
node tools/webgpu/run.mjs motion --scenes traverse --output target/motion
```

Each cell gives the median before and after the change. Entry means time
from navigation to return of the first frame on foot. Loading gaps also
include work after that point until all art is ready. Times are in
milliseconds except entry, which is in seconds. The final column counts
steady gaps above 25 ms per 300. Fractional counts are the midpoint of
two observed counts.

| View | Cache | API | Entry (s) | Load p95 | Load max | Steady p95 | Steady p99 | Over 25 ms |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| HQ | cold | GL | 10.47 → 8.84 | 43.0 → 43.5 | 869.8 → 861.6 | 17.5 → 17.6 | 18.1 → 20.8 | 0 → 0.5 |
| HQ | cold | WebGPU | 10.35 → 8.67 | 41.3 → 42.0 | 853.5 → 842.0 | 17.2 → 17.1 | 22.6 → 17.6 | 0 → 0 |
| HQ | warm | GL | 10.46 → 8.87 | 35.5 → 37.4 | 869.5 → 861.2 | 17.6 → 17.7 | 23.5 → 18.8 | 1 → 1 |
| HQ | warm | WebGPU | 10.28 → 8.71 | 36.7 → 45.4 | 856.5 → 840.8 | 17.2 → 17.2 | 20.6 → 17.8 | 2.5 → 1 |
| Forest | cold | GL | 9.63 → 8.08 | 40.9 → 42.0 | 199.0 → 197.4 | 17.4 → 17.4 | 18.3 → 22.6 | 0 → 0 |
| Forest | cold | WebGPU | 9.49 → 7.97 | 37.1 → 39.3 | 291.2 → 289.5 | 17.2 → 17.2 | 17.6 → 17.6 | 0 → 0 |
| Forest | warm | GL | 9.64 → 8.06 | 32.3 → 34.9 | 189.1 → 190.1 | 17.4 → 17.4 | 17.9 → 17.9 | 0 → 0 |
| Forest | warm | WebGPU | 9.53 → 7.96 | 32.8 → 37.8 | 171.4 → 153.9 | 17.2 → 17.1 | 18.7 → 17.6 | 0 → 0 |
| Moving | cold | GL | 10.39 → 8.82 | 43.0 → 43.5 | 870.8 → 859.2 | 17.4 → 17.9 | 18.5 → 23.0 | 1 → 1 |
| Moving | cold | WebGPU | 10.33 → 8.65 | 40.7 → 41.9 | 874.8 → 832.6 | 17.4 → 17.3 | 22.9 → 18.5 | 1 → 1 |
| Moving | warm | GL | 10.39 → 8.81 | 34.3 → 37.0 | 866.8 → 860.4 | 17.9 → 17.8 | 23.8 → 21.5 | 2 → 2 |
| Moving | warm | WebGPU | 10.28 → 8.73 | 37.2 → 41.7 | 858.0 → 840.8 | 17.3 → 17.4 | 23.3 → 18.2 | 3 → 2 |

The first walking view appeared 1.5–1.7 seconds sooner in every condition.
At HQ the long callback remains. The change removes repeated work in the
ray tracer but still generates yards, prepares meshes and opens the walk
renderer together.

**Loading p95 rose in all 12 conditions** by 0.55–8.7 ms. The
largest increase was warm WebGPU at HQ, from 36.7 to 45.4 ms. Median
loading sequences contained 88.5–105.5 fewer gaps. The number above 25 ms
changed by −11 to +5.5 per launch, and the longest gap fell in 11 of
the 12 conditions. Removing short gaps can raise the percentile even
if the long ones do not get worse. The samples cannot isolate that
effect from changes in the cost of individual frames.

Steady p95 moved by at most half a millisecond. **Cold GL steady p99
rose in every view**, from 18.1 to 20.8 ms at HQ, 18.3 to 22.6 ms in the
forest and 18.5 to 23.0 ms in motion. The forest and moving increases
occurred in both measured rounds. Cold WebGPU p99 fell at HQ and in
motion and stayed at 17.55 ms in the forest. With two measured rounds,
the data support a faster first view but no general claim about better
steady frame pacing.

## Image and movement checks

I compared the original and updated release builds **within each
renderer** at 1280 × 720. All 12 stills matched pixel for pixel in RGB,
including the forest, tower, side, noon and night views. In the scripted
moving walk, all 60 frames on GL and all 60 frames on WebGPU also matched.
This checks the visible lighting, depth and motion in those scenes. It
does not measure agreement between the two renderers.

In another frozen-clock HQ run, I hashed every vertex and index payload
from the mock GL bridge in call order through the first on-foot frame.
The eight retained vertex buffers and eight index buffers totalled
80,071,988 bytes. Both builds had the same payload hashes and the same
indexed draw arguments and immediate vertex and index data over 173
callbacks.

The native tests cover signed steps across bitset words, grid exits,
ties at cell boundaries, the reach limit, shared corners whose normals
face different sky directions and the fallback for a zero normal. Both
debug and release suites passed, including the movement and save tests.

The release runner commands above reproduce the timing and capture
workloads. The CPU samples, upload timers, GPU queries and frozen-clock
probes used for attribution were one-off diagnostics. None is enabled
by the normal build or required in CI.
