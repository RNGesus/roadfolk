# One headquarters

The spired castle is the only headquarters model. The two-tower illustration remains
on the left of the [reference lineup](lineup.png). During normal play the map shows
a [small render of the castle while it loads](loading.png).

The [finished map](gameplay.png) and [street view](walk.png) use seed 7 and 9,600 warmup
ticks. To show the loading images side by side, a local capture build held the map bake
using `game.art.skip_map_baking()`. The final column uses the ordinary bake. The loading
sprite comes from the full-size castle's colour pass after ink and outline. Its 569×832
image has the node at (269.21, 724.91). Padding it to 684×906 with 73 pixels on the left,
then reducing it to 342×453, places it on the same ground point at zoom 2.8.

The [resident](window.png) stands behind the sill of the lower hall window. A full
mullion crossed the face from the street, so this window is open. The [three-second
clip](window.mp4) shows the idle motion. The older, smaller sites keep their narrow
windows and adjacent flags.

## Reproduce the finished views

```sh
cargo build --locked --release -p roadfolk
target/release/roadfolk --lineup --kinds Headquarters --size 2260x1520 --zoom 5 \
    --screenshot target/hq-lineup.png
target/release/roadfolk --demo --seed 7 --warmup 9600 --size 1600x1000 --zoom 2.8 \
    --screenshot target/hq-map.png
target/release/roadfolk --demo --seed 7 --warmup 9600 --size 1600x1000 --walk \
    --look-at 32,32 --circle 20,3.8 --look-up 12 --screenshot-frame 288 \
    --screenshot target/hq-walk.png
```

The window comparison uses the same street camera on frame 10. The crop is enlarged 2×.
