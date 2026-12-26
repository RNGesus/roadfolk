# Roadfolk Rust → Blood Migration Experiment

Comparison of the original Rust implementation against three full-parity Blood `v0.0.23` ports (**Macroquad-in-Blood**, **Bevy-in-Blood**, and **Native Blood**) — all rendering real GPU-baked 3D models on the isometric map (zero paintings in gameplay), live 3D windmill, voxel-raymarched figures, smoke/herds/digs/portals/menu, full first-person 3D walk mode, and freestanding WebAssembly + WebGL2 browser builds.

- **Hardware:** Debian 13 (trixie) `x86_64`, 12 cores, 28 GB RAM, AMD Radeon Graphics (`radeonsi`, Renoir, OpenGL ES 3.2, Mesa 25.0.7).
- **Toolchains:** Rust `1.100.1` vs Blood `0.0.23` with LLVM `clang-19` (`19.1.7`) and `clang-22` (`22.1.8`).
- **Outcome:** Selected **Native Blood** as the sole codebase (`quad`, `ecs`, `miniquad`, `macroquad`, `bevy`, and Rust retired after the benchmark pass).

## Journey Summary

- **Planned:** Test migrating Roadfolk from Rust to Blood by building three full-parity versions (Macroquad-style, Bevy/ECS-style, Native Blood) on Linux and WebAssembly.
- **Tried:** Ported the deterministic sim, 3D baked models, first-person walk, and WebGL2 host; rejected painting stand-ins for real model parity; benchmarked LTO and clang-19 vs clang-22.
- **Decided:** Go all-in on **Native Blood** + LLVM 22 and retire Rust and the two framework ports. Sim is 17–28% faster than Rust, draw calls dropped to 19/frame, browser runs at 3 ms, and code shrank 20–56%.
- **Landed:** Native Blood is now the root codebase; finishing art tools, fast debug tests, property tests, and smoother web walk loading.

## Headline Metrics

| Metric | Result | Notes |
| --- | --- | --- |
| **Pure sim throughput (LTO)** | **1.36M ticks/s** (64×64) | Blood `--lto full` beats Rust fat-LTO by **+17% to +28%** across all 3 map sizes |
| **95-model GPU bake startup** | **5.17–5.75 s** | vs ~10.4 s implied Rust (live3d + weston relaunch) |
| **Native isometric draw calls** | **19 / frame** at every zoom | **109× fewer** than Macroquad-in-Blood at zoom 0.5 (2,109 draws) |
| **Chromium WebGL2 steady-state** | **3.0 ms** (`native.wasm`) | 2.7× faster than `quad.wasm` (`8.0 ms`) at 1280×800 on AMD iGPU |
| **Determinism & parity** | **100% exact** | All 7 scenarios, 4 save fixtures, 61 `vox` models, 260 `live3d` meshes, 406/406 tests |

## Charts

![Pure simulation throughput](experiments/blood/sim-throughput.svg)

![Full-parity GPU frame times](experiments/blood/gpu-frames.svg)

## Simulation Throughput (72,000 ticks, seed 7, median of 5 runs)

Every run reproduced the exact Rust checksums: 64×64 `d9fccb9fa6af7c22`, 96×96 `b455a79e6150ba64`, 128×128 `06f085ac1348cb87`.

| Build | Pure 64×64 | Pure 96×96 | Pure 128×128 | With Metrics 64×64 | With Metrics 96×96 | With Metrics 128×128 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust default `--release` | 0.074s (973k/s) | 0.146s (492k/s) | 0.081s (885k/s) | 0.091s (787k/s) | 0.193s (374k/s) | 0.097s (740k/s) |
| Rust fat-LTO (`cgu=1`) | 0.068s (1,061k/s) | 0.139s (517k/s) | 0.074s (977k/s) | 0.086s (834k/s) | 0.185s (389k/s) | 0.091s (788k/s) |
| Blood `clang-19` default | 0.074s (976k/s) | 0.163s (442k/s) | 0.081s (893k/s) | 0.098s (737k/s) | 0.210s (342k/s) | 0.108s (667k/s) |
| Blood `clang-22` default | 0.075s (956k/s) | 0.162s (444k/s) | 0.081s (891k/s) | 0.100s (719k/s) | 0.215s (334k/s) | 0.109s (662k/s) |
| Blood `clang-19 --lto full` | **0.053s (1,359k/s)** | 0.120s (602k/s) | **0.058s (1,234k/s)** | 0.071s (1,019k/s) | 0.155s (464k/s) | **0.076s (945k/s)** |
| Blood `clang-22 --lto full` | 0.054s (1,338k/s) | **0.119s (605k/s)** | 0.059s (1,222k/s) | **0.070s (1,032k/s)** | **0.155s (464k/s)** | 0.077s (937k/s) |

## Build Times, Binary Sizes, Wasm32 & `clang-19` vs `clang-22`

Controlled true-cold Blood builds (empty `XDG_CACHE_HOME` + fresh `--db`, `native.main --release`): **`23.63s` (`clang-19`, `908 MiB` RSS)** vs **`23.02s` (`clang-22`, `892 MiB` RSS)** — `clang-22` is 2.6% faster cold and uses 34% less total CPU (`72.6s` user) than Rust (`110.2s` user / `17.67s` wall). With Blood's warm cross-worktree cache (`~/.cache/blood`), a fresh worktree DB builds in **5.0–7.2 s**.

| Variant | Warm-cache DB | No-op | Full LTO (`c19` / `c22`) | Stripped Bin (`c19` / `c22`) | Wasm32 (`c19` / `c22`) | Lib + App LOC |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Rust** (`roadfolk` full) | 17.67 s (clean) | 0.05 s | 47.71 s | 8.73 / 8.16 MiB\* | — | 76,969 total |
| **Blood `headless`** | 1.43 s | 0.18 s | 4.25 / 5.52 s | 0.48 / 0.48 MiB | — | 7,166 (`sim` + app) |
| **Macroquad-in-Blood** (`quad`) | 6.62 s | 1.00 s | 51.97 / 55.31 s | 4.66 / 4.64 MiB | 4.28 / 4.22 MiB | 6,889 (2,169 + 4,720) |
| **Bevy-in-Blood** (`ecs`) | 7.18 s | 1.09 s | 55.00 / 56.90 s | 4.95 / 4.91 MiB | 4.46 / 4.43 MiB | 8,528 (2,947 + 5,581) |
| **Native Blood** (`native`) | **5.08 s** | **0.97 s** | **51.75 / 52.91 s** | 4.73 / 4.70 MiB | **4.27 / 4.21 MiB** | **5,699 (0 + 5,699)** |

\*Rust's binary embeds ~3.4 MiB of illustrated PNGs (`include_bytes!`); Blood loads only the 3 small runtime atlases + mill linen at runtime and uses zero paintings in gameplay.

## Code Volume Comparison (Production LOC)

| Subsystem | Rust LOC | Blood LOC | Delta |
| --- | ---: | ---: | ---: |
| `sim` | 8,650 | 7,023 | **-19%** |
| `vox` | 1,727 | 1,367 | **-21%** |
| `live3d` (all 260 meshes) | 36,284 | 24,508 | **-32%** |
| `walk` (first-person 3D) | 12,806 | 5,683 | **-56%** |
| Platform C shim + Blood ABI | (Macroquad/Miniquad crates) | 1,218 C + 867 Blood | Self-owned |
| Web GL2 JS host | 1,589 | 1,155 | **-27%** |

## Visual Parity (Seed 7, 128×128 Economy, Tick 12,033, Checksum `0096a7961617d991`)

### Baked 3D Isometric Map (Zero Paintings)

| Rust Baseline (`19.98s` wall) | Macroquad-in-Blood (`6.44s`, 33.1 dB) |
| :---: | :---: |
| ![Rust Baked Isometric](experiments/blood/iso-rust.png) | ![Quad Baked Isometric](experiments/blood/iso-quad.png) |
| **Bevy-in-Blood** (`8.00s`, 29.1 dB) | **Native Blood** (`6.67s`, 19 draws, 26.6 dB) |
| ![ECS Baked Isometric](experiments/blood/iso-ecs.png) | ![Native Baked Isometric](experiments/blood/iso-native.png) |

### First-Person 3D Walk Mode (716k triangles/frame)

| Rust Baseline (`21.24s` wall) | Macroquad-in-Blood (`9.76s`, 33.6 dB) |
| :---: | :---: |
| ![Rust Walk](experiments/blood/walk-rust.png) | ![Quad Walk](experiments/blood/walk-quad.png) |
| **Bevy-in-Blood** (`10.64s`, 29.8 dB) | **Native Blood** (`10.14s`, 13.0 ms p50) |
| ![ECS Walk](experiments/blood/walk-ecs.png) | ![Native Walk](experiments/blood/walk-native.png) |

## Architectural Verdict

1. **Macroquad-in-Blood** was easiest to port 1:1 visually, but immediate-mode texture flushing scaled poorly (2,109 draws/frame at zoom 0.5; 8.0 ms median frame in Chromium WebGL2).
2. **Bevy-in-Blood** fought Blood's language rules (stored `fn(..)` pointers cannot capture state or declare `needs { ... }` services), had the highest code size (8,528 lib+app LOC), and slowest baking startup.
3. **Native Blood** won across every dimension that matters for Blood: smallest code size (zero framework wrapper), **19 draw calls at every zoom** via shelf-packed baked atlases and a multi-sheet shader, fastest browser WebGL2 frame time (`3.0 ms`), clean `service`/`provide` testability with in-memory layers, and `@budget(max_heap_allocs: 0)` verification on warmed frames.
