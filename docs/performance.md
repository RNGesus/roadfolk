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

Native captures and benchmarks reuse settler, animal and ware bakes. For a cold
run, set `XDG_CACHE_HOME` to a fresh directory only when launching the built
game. Blood uses that variable for its own dependencies too. Run the same
executable again with the same directory for a warm measurement. Different builds,
including GPU tests, replace each other's entries. Give each build its own
directory when alternating binaries. Keep Mesa's shader cache fixed with
`MESA_SHADER_CACHE_DIR`.
Set `ROADFOLK_FIGURE_CACHE=0` to skip both reads and writes for a full bake.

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
