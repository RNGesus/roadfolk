# Female settlers · #254

![Male and female carriers at the castle junction](settlement.png)

The junction shows the current assignment in the economy demo on seed 7
at tick 120. The map is centred on (33, 34) at zoom 3.

## Matched comparisons

A shows the blond stand-in. B shows the same settlers with the new
braid and gold tie. Both captures predate the separate cosmetic counter,
so a new game can show different people on the same road. The pose
sheet shows the earlier brow wipe. The shipped atlas includes the
[four-frame wipe](../gestures/README.md) from #256.

The [original trade sheet](../../settlers-trades.png) is the style reference.

- [Gameplay](gameplay.png) pairs a map junction at zoom 2.8 with the same
  road at noon and dusk in the walk. The crops keep the original pixel scale.
- [Close-ups](close.png) show a delivery and the return trip, two idle
  carriers, the castle counter and the map. The rows use 1×, 2× and 3×
  nearest-neighbour crops respectively.
- [Lineup](lineup.png) shows all four directions on the map and in the walk.
  Rows follow the outfit order from the reference sheet. These are the raw
  bakes at 3×, before shirt tinting. The bare head also appears at counters.
- [Poses](poses.png) shows all eight field actions at the middle frame,
  then the cap tip, stretch, glance and brow wipe at full extension. The
  last row shows the resident counter. Each facing is enlarged 2×.
- [Road clip](road.mp4) pairs the same two seconds of play, A on the left
  and B on the right. The flag passes in front of the carrier as she delivers
  a load and turns back.

## Capture

Build each revision with its own walk atlas. Use the economy demo with seed
7, UI scale 1 and a 1280 × 800 viewport. The map uses `--look-at 33,34
--zoom 2.8 --warmup 120`. The two walk stills use `--walk --look-at 33,33
--circle 0,1.35 --look-up -6` and 9600 or 12000 warmup ticks.

```sh
tools/blood.py build native.main --release -o target/release/roadfolk
mkdir -p target/road
tools/capture.py --demo --seed 7 --ui-scale 1 --size 1280x800 \
    --walk --look-at 33,33 --circle 0,1.35 --look-up -6 --warmup 9600 \
    --screenshot-frame 1 --screenshot-count 120 --screenshot target/road/road.png
```

The film crops each replay to 784 × 478 at (64, 146) and keeps every other
frame at 30 fps. The first pair of close-ups uses frames 29 and 43.
