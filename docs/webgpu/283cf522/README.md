# Last paired map comparison before WebGL 2 removal

These results come from [283cf522](https://github.com/RNGesus/roadfolk/commit/283cf52229b83c6da67e7d77a7ace1aee78446c1).
Both renderers used the same release Wasm, Chromium 159 on Linux, AMD
Radeon Renoir, 1280 × 720, scale 1, loopback HTTP and the runner's
hardware flags. Round zero warmed the browser and driver. Four measured
rounds alternated renderer order. Each cold launch cleared only the
disposable origin's sprite cache. Each warm launch reused that cache.

| Median per page | WebGL 2 | WebGPU |
| --- | ---: | ---: |
| First map frame through GPU completion | 806.25 ms | 493.50 ms |
| Offline catalogue through GPU completion | 5.101 s | 3.094 s |
| Cold map ready | 16.762 s | 13.139 s |
| Warm map ready | 4.445 s | 2.377 s |
| Cold loading gap p95 | 48.45 ms | 51.15 ms |
| Cold loading gap maximum | 193.20 ms | 115.55 ms |
| Warm loading gap p95 | 130.65 ms | 104.10 ms |

All 4,800 measured steady frame intervals were at most 25 ms. Both paths
ran near the display limit of 60 Hz. The comparison covers the catalogue
and one map workload. It gives no new evidence about walking, browser
defaults, other machines or performance after removal.

[First-frame pages](first.jsonl) and [catalogue and live pages](all.jsonl)
include the warm-ups, device identities, build digests and raw page statistics.
The [CSV](timings.csv) combines both files.

## Reproduce the paired run

In a checkout of the exact commit above, follow its
[hardware setup](https://github.com/RNGesus/roadfolk/blob/283cf52229b83c6da67e7d77a7ace1aee78446c1/docs/webgpu/README.md#reproduce).
The two identity filters below match the recorded machine.

```sh
tools/web-dev --once
node tools/webgpu/run.mjs first --runs 4 --expect-gl 'radeonsi renoir' --expect-webgpu gcn-5 >target/first.jsonl
node tools/webgpu/run.mjs all --runs 4 --scenes map --expect-gl 'radeonsi renoir' --expect-webgpu gcn-5 >target/all.jsonl
tools/webgpu/report target/first.jsonl target/all.jsonl --csv target/timings.csv
```
