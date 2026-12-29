# Restoring the four ruins

Read across a row to see what the settlers leave behind. All four frames use
the same camera and clock for that site. Each row has its own crop.

![Watchtower, harbour light, shrine and stone ring before work and after each of three repairs](on-the-map.png)

The **model** links show paintings, both accent colours, the working platforms
and the cost of each pose. The map clips show the last tick of each job. The
walk clips show how the finished landmark moves.

| Model | Map | Walk | At a glance |
| --- | --- | --- | --- |
| [Watchtower](tower/README.md) | [Repairs](tower/repairs.mp4) | [Hovering crown](tower/motion.mp4) | [Doorway, wall and crown](tower/closeup.png) |
| [Harbour light](harbour/README.md) | [Repairs](harbour/repairs.mp4) | [Beacon](harbour/motion.mp4) | [Both lights ignite](harbour/beacons.mp4) |
| [Woodland shrine](shrine/README.md) | [Repairs](shrine/repairs.mp4) | [Door seal](shrine/motion.mp4) | [Courtyard and rear face](shrine/court.png) |
| [Stone ring](ring/README.md) | [Repairs](ring/repairs.mp4) | [Suspended lintels](ring/motion.mp4) | [Alignment from above](ring/bearings.png) |

Watch the [harbour crown from all sides](harbour/twist.mp4). The paired
orbit shows the earlier reversal and the continuous half-turn through the
new stones. The [side views](harbour/twist.png) show the same difference
without motion.

## Lights after dark

Each column pairs the two accent colours on a finished landmark. On the
watchtower, follow the seam beside the corner. At the other three sites,
look for the hovering crystal, the full door seal and the vapour above the
two lintels.

![The two versions of each finished landmark on foot at midnight](after-dark.png)

These are in-game views at tick 4800. Use the walk command in each model's
notes with `--warmup 4680 --screenshot-frame 360`. The table gives the
seed, location, orbit and pitch for each image.

| Landmark | First accent | Second accent |
| --- | --- | --- |
| Watchtower | 7 · 56,44 · 0,5.5 · 22° | 24 · 53,9 · 0,6 · 20° |
| Harbour light | 474 · 48,9 · 0,3.8 · 17° | 6 · 59,5 · 36,4.8 · 17° |
| Shrine | 7 · 36,55 · 0,4.4 · 13° | 2 · 10,7 · 0,4.4 · 13° |
| Stone ring | 7 · 18,5 · 0,5.25 · 10° | 1 · 30,14 · 0,5.25 · 10° |

## Reproduce the map views

Build the [native game](../../../README.md#testing). Each gallery lists the
seed, location and zoom under **Recreate the views**. Use its map command
without `--dig-stage` for the first column and with `1,4`, `2,4` or `3,4` for
the completed stages. Set a different screenshot path each time.

### Comparing repairs

Pink marks pixels that differ between the untouched shrine and the final
repair. On the left, the trees and rocks changed too. The new comparison
on the right isolates the shrine, its flag and the portal.

![Changes between two shrine captures with the old and new texture layouts](packing.png)

The preview stages all four kinds of ruin. Finishing the watchtower removes
one floating piece from the texture sheet, even when the camera is at the
shrine. Moving a tree by one pixel on that sheet changes which colours
the GPU averages at map zoom. For a full upload, the game now packs the
scenery and buildings before the landmarks.

Capture both pictures with the same build. The individual art reviews
above retain the pictures taken on their respective branches. The overview
uses the new layout. During live loading, models arrive in smaller batches
and their positions on the sheet can differ from a prepared capture.

```sh
bin=target/release/roadfolk
out=$(mktemp -d)
"$bin" --seed 7 --size 1280x1240 --look-at 36,55 --zoom 3.45 \
    --screenshot-frame 10 --screenshot "$out/found.png"
"$bin" --seed 7 --size 1280x1240 --look-at 36,55 --zoom 3.45 \
    --screenshot-frame 10 --dig-stage 3,4 --screenshot "$out/restored.png"
tools/blood.py run pngdiff.main --release -- "$out/found.png" "$out/restored.png" \
    --out "$out/changes.png" --threshold 100
```

The two pictures should differ, so the command allows any percentage
and reports the bounds of the changed area. Inspect `changes.png` for
changes away from the work site.

[Playing a restoration](../../ruins.md#restoration) · [Review cameras](../../ruins.md#reviewing-restoration) · [Support checks](../../painting-to-model.md) · [Measure all four models](../../performance.md#restoration-cost)
