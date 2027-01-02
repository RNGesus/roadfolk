# Native figure cache experiment

Base `e0e3fe56`, Linux, Ryzen 5 PRO 5650G (6 cores, 12 threads), integrated AMD Radeon Graphics (radeonsi, renoir, ACO), Mesa 25.0.7, OpenGL ES 3.2, Blood 0.0.30. The timed CPU and GPU paths use the **same release executable**. This branch leaves the normal game on CPU. Only the native `--figure-experiment` switch selects a trial.

## Results

**Keep the CPU default. Pursue the GPU path for large batches of misses during staged loading.** Sprite generation took 1.080 s on CPU and 0.422 s on the iGPU, about 526 versus 1,346 jobs/s, a 2.56× speedup. Staged cold loading finished sooner in all four pairs, saving 0.68–1.40 s. Synchronous cold startup was slower in three of four pairs. CPU time fell in both cases. The trial gave no consistent wall-time benefit on warm hits.

All cells show **CPU → GPU** medians. Time is in seconds, peak resident memory in MiB. The first column of times ends at the completed sprite bank or first fully prepared frame. Wall and process CPU include teardown. Process CPU is user plus system time summed across threads. RSS excludes some driver and device memory. [Individual measurements](igpu-figures.csv) include trial order, one-minute load average, timings and dispatch counts.

| Workload | Bake or ready | Wall | Process CPU | Peak RSS |
| --- | ---: | ---: | ---: | ---: |
| Sprites alone | 1.080 → 0.422 | 1.075 → 0.430 | 12.22 → 0.16 | 23 → 104 |
| Synchronous, both cold | 4.150 → 4.511 | 4.215 → 4.585 | 11.71 → 3.61 | 294 → 293 |
| Staged, both cold | 7.104 → 6.117 | 7.150 → 6.160 | 18.40 → 3.92 | 298 → 277 |
| Synchronous, figures cold | 2.992 → 2.274 | 3.060 → 2.345 | 10.11 → 1.57 | 250 → 249 |
| Staged, figures cold | 4.250 → 3.369 | 4.290 → 3.410 | 15.86 → 1.81 | 239 → 242 |
| Synchronous, both warm | 1.873 → 1.862 | 1.940 → 1.925 | 1.48 → 1.42 | 248 → 248 |
| Staged, both warm | 2.575 → 2.633 | 2.615 → 2.675 | 1.62 → 1.56 | 237 → 234 |
| Synchronous, both cold and empty Mesa cache | 4.936 → 4.957 | 5.010 → 5.035 | 13.64 → 4.27 | 327 → 337 |

Six alternating sprite pairs and four alternating pairs per startup condition used a primed Mesa shader cache. Two extra pairs started with fresh Mesa directories as well as empty Roadfolk caches. Those two split on wall time. Every process created its own context where needed. Cold refers to empty cache directories. The OS page cache was left alone. All 52 startup runs agreed on the world checksum and tick. All GPU startup runs dispatched 568 jobs on misses and zero on warm caches. The host was shared, with observed one-minute load from 1.22 to 4.88 on 12 logical CPUs. These small samples establish direction on this machine only.

**Control for build variation.** The measured executable SHA-256 was `269a210a3c13060b7a286af64d36bf58e19eaa267836b249f2c17c753a05c356`. An intermediate build took about 20 CPU-seconds on sprites. That series was discarded after the unmodified release exposed the discrepancy. Sharing job geometry and moving trial handling out of main brought the cost back down. The precise compiler or code-layout cause is unknown. In a separate base / trial CPU / trial CPU / base control with empty game caches, unmodified startup took 4.838 and 4.892 s versus 4.131 and 4.238 s for the trial CPU. Process CPU was 11.83 and 11.97 s versus 11.60 and 12.14 s. Comparing the GPU to the untouched binary alone would give a misleading impression of synchronous gains. The table isolates backend selection in one binary.

The synchronous GPU trial gives up CPU/model overlap and waits for every readback. A follow-up should test pipelining, reuse the program across staged slices, and verify exact pixels on more drivers. Measure windowed loading with vsync before changing any shipping behavior. GPU floating point, especially square roots, division and comparisons at material boundaries, may vary by driver. The independent GLSL distance and resolve code also needs parity checks whenever CPU rendering changes.

## What runs

- `cpu` and `gpu` generate the whole map sprite bank in memory, without game cache I/O, atlas upload or world setup. The CPU uses the existing parallel dynamic map with grain 1 and 12 workers. The GPU timer includes opening and closing a 32×32 hardware context, shader creation, packing, uploads, dispatch, synchronization, readback and CPU painting.
- `ready-*` measures synchronous map preparation as in the one-frame native benchmark. The ordinary CPU path bakes the 20 wares sequentially, then overlaps up to four chunks of remaining jobs with model baking. The GPU trial batches the wares, then computes the other 548 figures and finishes models in sequence on the same context. This charges the trial for the lost overlap.
- `staged-*` runs the incremental `Studio.follow` and `Studio.work` loop with the normal 20 ms budget, batches of up to 12 figures and draws of the loading screen. It holds the simulation still during loading. This is a headless approximation. It excludes window creation, input processing, swaps and vsync. The number of slices depends on elapsed time.
- Both startup modes use a 1280×720 map with seed 7, no warmup, a read-only save folder, one final offline step of 1/60 s and a GPU finish. Ready time runs from native main entry through that finish. World tick and checksum should be 0 and `afa49a579ec0b6a1`. Sprite jobs have no clock or seed input.
- The trial uses a separate directory for each backend under `$XDG_CACHE_HOME/roadfolk/figure-experiment/`, including models. GPU figure keys include the executable and renderer identity. The CPU reads, verifies and atomically writes cache records on both paths. In GPU modes `computed` counts jobs actually dispatched after validation. A warm hit skips shader creation. Shader, context and readback failures terminate the trial. A normal invocation still uses the original CPU baker.

## Implementation and accuracy

The compute shader runs a 64-lane group per four texels and a lane per ray. It uses the original projection and ordered voxel cell lists, evaluates the six distance functions, marches view and shadow rays, estimates normals and selects the winning paint in sample order. Batches of up to 32 jobs return six floats per texel, including the winning point for the CPU part lookup. The existing Blood code handles face details, palettes, braids, outlines, masks, cache serialization and sheet placement.

The explicit `compare` mode bypasses the cache and exits unsuccessfully on any mismatch. All **568/568** jobs matched, covering 320 walkers, 12 counters, 96 workers, 120 animals and 20 wares. There were zero changed RGBA pixels out of 3,204,168 in 1,424 body/animal/ware images and 942,200 in 428 shirt masks. Alpha differences, maximum channel error, layer count differences, dimension differences and bitwise anchor/density differences were all zero. There were no unsupported map jobs. Walk-view gestures and separately authored assets are outside this workload.

An independent release build from a Git archive of the base produced identical serialized figure payloads in all 568 slots, excluding the first eight checksum bytes which depend on the build and GPU. This held for the first pair of each startup mode and both cache fills. Interrupting a staged run after 248 slots left 320 jobs to compute. Truncating slot 331 in the recovered bank caused exactly one more job to run, then a warm rerun dispatched zero. All recovered payloads matched the base. Forcing ES 3.0 with `MESA_GLES_VERSION_OVERRIDE=3.0` made the GPU command fail explicitly.

## Regression checks

These tests need a Linux hardware EGL context. The first uses 37 requests spread across the bank. Four existing entries surround 32 missing entries and one corrupt entry. It checks slot order, CPU equality, preservation of hits and a second pass with zero computation or writes.

```sh
tools/blood test native -k "figure compute: scattered"
ROADFOLK_FULL_FIGURE_CACHE=1 tools/blood test native --release -k "figure compute: every job"
MESA_GLES_VERSION_OVERRIDE=3.0 tools/blood test native --release -k "figure compute: older GLES"
```

The full comparison uses every job returned by `pixfolk.jobs()`, bypassing the cache. Local release tests run it automatically on ES 3.2. It carries both `gpu` and `slow` tags. Setting `ROADFOLK_FULL_FIGURE_CACHE=1` explicitly requires compute support and also enables the sweep outside the local release profile.

The compatibility test opens a normal studio on ES 3.0 or 3.1, verifies a CPU-baked ware and checks that an explicit cold GPU request fails without publishing a file. It skips on newer contexts. Handoff runs it again in a separate process with Mesa limited to ES 3.0.

Hosted CI skips GPU tests. To include them in scheduled and manual CI on `main`, set the repository variable `ROADFOLK_GPU_RUNNER` to the label of a trusted self-hosted Linux runner with hardware Mesa ES 3.2, the pinned Blood toolchain and native build dependencies. The job stays disabled while the variable is unset.

## Reproduce

From the checkout root, resolve the binary once. Use a fresh directory on the same filesystem for each series. The commands below prime Mesa separately from Roadfolk, alternate order, and leave all samples available for inspection.

```sh
set -eu
game=$(tools/build native.main roadfolk)
root=$(mktemp -d "$PWD/target/figures.XXXXXX")
export BLOOD_THREADS=12 MESA_SHADER_CACHE_DIR="$root/mesa"
unset ROADFOLK_TEST_PROFILE ROADFOLK_MODEL_CACHE ROADFOLK_FIGURE_CACHE
mkdir -p "$MESA_SHADER_CACHE_DIR"
export XDG_CACHE_HOME="$root/prime"
"$game" --figure-experiment compare
"$game" --figure-experiment staged-gpu
"$game" --figure-experiment staged-cpu

measure_trial() {
    echo "$pair $state $1 $(cut -d' ' -f1 /proc/loadavg)"
    /usr/bin/time -f 'wall=%e user=%U sys=%S maxrss_kib=%M' \
        "$game" --figure-experiment "$1"
}

for pair in 1 2 3 4 5 6; do
    order="cpu gpu"
    if [ $((pair % 2)) -eq 0 ]; then order="gpu cpu"; fi
    export XDG_CACHE_HOME="$root/sprites-$pair"
    state=sprites
    for side in $order; do measure_trial "$side"; done
done
for pair in 1 2 3 4; do
    order="cpu gpu"
    if [ $((pair % 2)) -eq 0 ]; then order="gpu cpu"; fi
    for path in ready staged; do
        export XDG_CACHE_HOME="$root/$path-$pair"
        for state in cold warm figures; do
            for side in $order; do
                bank="$XDG_CACHE_HOME/roadfolk/figure-experiment/$side/figures"
                if [ "$state" = figures ]; then mv "$bank" "$bank.first"; fi
                measure_trial "$path-$side"
                test "$(ls "$bank" | wc -l)" = 568
            done
        done
    done
done
```

For a separate check with empty Mesa shader caches, append this to the same shell session.

```sh
state=driver
for pair in 1 2; do
    order="cpu gpu"
    if [ "$pair" = 2 ]; then order="gpu cpu"; fi
    for side in $order; do
        export XDG_CACHE_HOME="$root/driver-$pair-$side"
        export MESA_SHADER_CACHE_DIR="$XDG_CACHE_HOME/mesa"
        mkdir -p "$MESA_SHADER_CACHE_DIR"
        measure_trial "ready-$side"
    done
done
```

For the independent CPU reference, build an unedited archive in scratch space and compare the serialized data. The game finds assets relative to the checkout root.

```sh
mkdir "$root/base"
git archive e0e3fe56 apps pkg package.blood package.lock workspace.blood tools/build tools/builder |
    tar -xf - -C "$root/base"
base=$(cd "$root/base" && tools/build native.main roadfolk)
export XDG_CACHE_HOME="$root/reference" ROADFOLK_SAVE_DIR="$root/no-save"
export MESA_SHADER_CACHE_DIR="$root/mesa"
"$base" --bench-frames 1 --seed 7 --size 1280x720
for file in "$root"/ready-1/roadfolk/figure-experiment/gpu/figures/*.bin; do
    cmp -i 8 "$file" "$XDG_CACHE_HOME/roadfolk/figures/${file##*/}"
done
```
