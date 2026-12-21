# Mines and quarry

[Compare the illustrations with the two sets of models](lineup.png) or
[watch the iron mine turn](rotate.mp4). The old model is on the left in the clip.
The camera travels around two static mines in the native walk renderer.

## Decisions

The broad stone steps stay. The trial with tall sloping rocks made the mine hills
too narrow. Each [ledge](stone.png) now has blocks of different widths and small
breaks at the top. Dark coal, iron-red pockets, gold and dressed granite
distinguish the four mines on the [map](gameplay.png).

Each [iron and gold exposure](mineral.png) cuts into the side of a block.
The surround shares its edges with the mineral. The banks take their
colour from the host stone. Keep the rust and the bright glints on the
facets inside the cut. In an earlier pass an orange tint spread across
the surrounding block, especially from behind. The step above the rear
gold pocket hides part of it as you walk around the hill.

In the original iron mine the rock hid the middle of the spare roof supports. Now
all three [timbers](timbers.png) lean against a separate crossbar. The lower row
of the comparison colours individual parts to reveal exactly where the boards stop.
The [cart](cart.png) has an open bed, timber sides and iron bands. The wheels
sit on the rails and the loose rock lies outside the sleepers.

At the [quarry](quarry.png) the winch sits on a shaft through the crane post.
A chain runs down from the pulley to a sling that passes under the cut block.
The bench and barrow in front belong to the separate trade yard.

## Review cameras

Use seed 7. The [road views](walk.png) look towards the iron mine from the front
and the back. The two sides of each comparison use the same camera and light.

```sh
cargo build --locked --release -p roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --lineup --kinds Quarry,CoalMine,IronMine,GoldMine,GraniteMine \
    --zoom 6 --size 1080x2780 --screenshot target/ores.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 \
    --look-at 39,38 --zoom 2.8 --screenshot target/road.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 41,39 --circle 12,1.9 --look-up 3 --screenshot target/mine.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 41,39 --circle 172,1.95 --look-up 2 --screenshot target/mine-back.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 32,38 --circle -8,1.8 --look-up -2 --screenshot target/crane.png
```

The close-ups use the [turntable tool](https://github.com/RNGesus/roadfolk/pull/92)
at 1000×850 with 32 views. Repeat with `--debug-parts` for the lower timber row.
The clip uses 96 views at 1040×900, cropped and played at 24 frames per second.

The tests cover all four loads, the crossbar contact, the gaps between timbers,
the rail and tyre heights, the tunnel, the loose rock and the crane foundation.
They also reject slivers, repeated edges and open seams in the iron and gold hills.
Only a stone sitting on the ground can have an open face underneath.

```sh
cargo test --locked -p roadfolk -- live3d::mine::tests live3d::quarry::the_crag
```
