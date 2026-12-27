# Watchtower restoration

[Art pass #129](https://github.com/RNGesus/roadfolk/issues/129) for
[restoring ruins](../../../ruins.md#restoration) in [#123](https://github.com/RNGesus/roadfolk/issues/123).

1. **Shore up the base.** Two worn treads climb to a continuous landing. Toothed jambs
   carry the lintel above the old dark doorway. The lower scaffold leaves the path clear.
2. **Mend the walls.** Lighter basalt fills the break in the tapered shaft. Two dark
   iron keys with bronze rims bridge the joints. The rear gets its own fitted stones.
3. **Rebuild the crown.** The splinter joins the old wedge on a raised shoulder.
   Four fitted blocks form the underside. The crown turns slowly and bobs as a single piece.
   At its lowest point, the original high parapet still has clear sky above it.

The same timber kit makes a low trestle, two wall platforms and a top lift with a
rope hoist. The posts meet the walk's collision feet. The high decks bear on brackets
set into the stone. The palette uses a single trestle from this kit.

![Watchtower paintovers above the three native models](lineup.png)

[Original model and paintover prompts](prompts.md) · [Map at two zooms](distance.png)

## In play

The map shows deliveries and work in progress. The walk below it shows what stays.

![Three projects on the map, then the same three repairs from the ground](gameplay.png)

The close-ups pair each work platform with the repaired stone after its removal.

![Work platforms above each final detail](closeup.png)

[Three completions on the map](repairs.mp4) cuts between three orders, each already
90% built. Each shot runs for three seconds across the actual last tick of work.
[The finished landmark on foot](motion.mp4) runs for 7 seconds. Both clips use the
native game at 60 Hz, cropped and encoded at 30 frames per second.

## Both accents

The two rows use cyan and spring green. They share one clock, camera and scale.
Read from left to right, starting with the untouched landmark.

![The two accent colours in all seven states](stages.png)

## Review

Claude Opus 5.6 High passed the second blind comparison with **4/5 on all seven
criteria**. The first pass scored 3/5 for readability. Wider, warmer fitted stones make
the diagonal mend clearer at both map zooms. The deeper crown picks up a little warm
light from the deck below.

The main differences from the study are the smaller crown and position of its shoulder,
the narrower doorway, the lighter shape of the shaft repairs, the width of the lookout
and the ragged ground edge. The native tower keeps its original slits, parapet and island.
Distance haze softens the underside. On seed 7 the tower hides its portal on the far
side. The map clip uses the green tower on seed 24 at `53,9` so you can see the portal
open beside the entrance. The platform and the finished stones exchange on the completion tick.

## Model cost

One seed 7 landmark, in bytes. Map totals include sprite colour, surfaces and shadows.
Walk totals count visible geometry, outlines and moving pieces. Old poses are released.
The figures exclude temporary buffers and allocator overhead. See the
[measurement method](../../../performance.md#restoration-cost).

| State | Map sprites | Map bytes | Walk triangles | Walk bytes |
| --- | ---: | ---: | ---: | ---: |
| As found | 3 | 3,854,584 | 60,096 | 6,771,072 |
| First work | 3 | 3,854,584 | 62,257 | 7,007,244 |
| First repair | 3 | 3,854,584 | 61,165 | 6,929,900 |
| Second work | 3 | 3,854,584 | 66,601 | 7,457,692 |
| Second repair | 3 | 3,854,584 | 63,678 | 7,258,176 |
| Third work | 3 | 3,854,584 | 69,488 | 7,825,896 |
| Third repair | 2 | 3,949,648 | 64,494 | 7,396,448 |

## Recreate the views

Run from the repository root with the Blood version pinned in `workspace.blood`.
The second accent in play is at
`53,9` on seed 24. For a different stage, change the tier in `--dig-stage`.
The second number selects partial delivery (2), nearly complete work (3) or completion (4).

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --walk-lineup target/tower-review --ruins watchtower --ruin-stages --size 2800x1280
"$bin" --seed 7 --walk-lineup target/tower-front --ruins watchtower --dig-stage 3,4 --size 1800x1600
"$bin" --seed 7 --look-at 56,44 --dig-stage 2,2 --zoom 2.8 --size 1280x1240 \
    --screenshot-frame 10 --screenshot target/tower-work.png
"$bin" --seed 7 --look-at 56,44 --dig-stage 3,4 --walk --circle 0,5.5 --look-up 22 \
    --size 1280x960 --screenshot-frame 360 --screenshot target/tower-finished.png
```
