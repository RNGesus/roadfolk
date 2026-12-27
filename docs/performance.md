# Performance checks

Use the same compiler, build profile, CPU and GPU for both revisions. Keep other builds
idle while timing. Don't compare the timing line as part of the simulation output.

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

```sh
target/release/roadfolk --demo --seed 7 --map-size 128 --warmup 12000 --zoom 2.8 \
  --size 1600x1000 --screenshot-frame 100 --screenshot target/map.png
```

Use `tools/pngdiff.py` on the two captures, and `tools/test-walk.sh` for camera changes,
construction and travel. For CPU profiling, time terrain projection, road preparation (not
drawing), and sprite-list assembly through sorting separately with `Clock.now_ns()`.
Discard the first 20 frames. On the same host, the median times over 80 stationary frames
went from 322 to 1 µs, 124 to 10 µs and 247 to 49 µs respectively, with no changed pixels.
These are CPU preparation times, not GPU timings or frame rates. Panning and zooming
invalidate projected geometry.

## Restoration cost

Run `blood test --all-reaching --release -k 'restoration:' --show-output` on a hardware GPU.
To repeat timings without cached verdicts, set `BLOOD_NO_VERDICT_CACHE=1`. The two tower
probes print seven rows apiece. State 0 is the untouched tower. States 1, 3 and 5 are work
in progress, and 2, 4 and 6 are completed stages. The map probe counts RGBA, surface and
shadow bytes. The walk probe counts the displayed stone, ink and moving meshes at 40 bytes per
vertex and four per index. Both exclude temporary bake buffers and allocator overhead.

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
