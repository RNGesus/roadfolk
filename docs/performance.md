# Performance checks

Use the same compiler, build profile, CPU and GPU for both revisions. Keep other builds
idle while timing. Don't compare the timing line as part of the simulation output.

## Simulation

```sh
cargo build --release --locked -p roadfolk
for size in 64 96 128; do
  target/release/roadfolk --headless --seed 7 --map-size "$size" --minutes 60
done
```

Compare the final checksum **and** the per-minute reports on each size. The scenarios
aren't identical across sizes. Warm up once, then alternate binaries for five pairs and
compare median simulation times (72,000 ticks, excluding startup).

On the development host with Rust 1.100.1, the baseline (`f5fa270`) spent about 64% of
timed simulation phases growing plants on the default map. The new object grid rebuilds
a list of young plants on the first tick after a load or mutable access; otherwise it only
advances that list. The derived list isn't in saves or checksums.

| Map | Baseline | Indexed growth | Checksum, both builds |
| --- | ---: | ---: | --- |
| 64×64 | 273 ms | 100 ms | `d9fccb9fa6af7c22` |
| 96×96 | 640 ms | 208 ms | `b455a79e6150ba64` |
| 128×128 | 953 ms | 124 ms | `06f085ac1348cb87` |

For profile experiments, build a second copy with
`CARGO_TARGET_DIR=target/thin CARGO_PROFILE_RELEASE_LTO=thin cargo build --release --locked -p roadfolk`.
Thin LTO reduced the baseline native binary by less than 1% and didn't reliably improve
runtime over repeated 360-minute runs, so the default release profile stays in place.

## Map renderer

```sh
target/release/roadfolk --demo --seed 7 --map-size 128 --warmup 12000 --zoom 2.8 \
  --size 1600x1000 --screenshot-frame 100 --screenshot target/map.png
```

Use `tools/pngdiff.py` on the two captures, and `tools/test-walk.sh` for camera changes,
construction and travel. For CPU profiling, time terrain projection, road preparation (not
drawing), and sprite-list assembly through sorting separately with `std::time::Instant`.
Discard the first 20 frames. On the same host, the median times over 80 stationary frames
went from 322 to 1 µs, 124 to 10 µs and 247 to 49 µs respectively, with no changed pixels.
These are CPU preparation times, not GPU timings or frame rates. Panning and zooming
invalidate projected geometry.
