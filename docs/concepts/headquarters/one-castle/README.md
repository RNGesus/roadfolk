# The spired headquarters

The spired castle is the only headquarters model. The two-tower illustration remains
in the [reference lineup](lineup.png). The [opening map](loading.png) now shows a
small render of the spired castle while the full map art loads. Older saves keep
the smaller site and the flag beside it.

The [small-site comparison](small-site.png) shows an older settlement from above and
from its road. The `dig-economy-0c73355.sav` regression fixture starts at tick 7100
with the headquarters at (32, 32) and its flag at (32, 33). The two views use a
copy of that save after 2500 warmup ticks. The gateway still opens onto the path.

## Masonry at street level

The [close views](masonry.png) show the same tower windows and lower wall before
and after the rebuild. The camera, light and depth buffer are the same in both columns.
The [reverse views](outer-orbit.png) show how the courses turn the far corners.

- The round towers use wedge-shaped stones that run 0.56 units back from the face.
  Each ring alternates the vertical joints by half a stone. At a slit, the last stones
  meet the jambs on both sides. The previous wall dropped whole blocks there.
- Straight walls now use the same beds for corner blocks and the rest of the course.
  Each opening breaks only the courses it crosses. A stone returns 0.8 units around
  the corner before joint clearance. The next course turns the other way.
- The [resident](window.png) stands behind the sill of the open lower hall window.
  The next window is narrower to fit the adjoining wing. A [three-second clip](window.mp4)
  shows the resident and the road below. The smaller site keeps its narrow lights.

The [joint check](pointing.png) marks the exposed mortar in magenta. In a local
diagnostic build, the previous mortar material and both new bedding surfaces share
this marker. Window interiors have a different colour. In the two marked crops, the
number of pixel centres surrounded by a solid 7 × 7 square of marker fell from 323 and
158 to zero in both. The same check found zero across 32 views around the building.
The narrow joints are still visible. The test measures broad patches in these cameras.

## Map and loading image

Compare the [map views](map.png), [gameplay](gameplay.png) and [walk](walk.png).
The loading comparison holds the map queue for the first two columns. The third uses
the ordinary bake. The loading sprite is the large castle’s colour pass after its ink
and outline. At bake scale 5 the image is 570 × 833 and the map node is at
(270.16, 725.01). Pad to 684 × 906 with 72 pixels on the left. Reduce to 342 × 453
with transparency intact. This places the preview on the same map node as the bake.

## Reproduce the cameras

The street shots use seed 7 and 9,600 warmup ticks. The two detail shots use frame 10.
The wide walk frame comes after the region name fades.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --seed 7 --lineup --kinds Headquarters --size 2260x1520 --zoom 5 \
    --screenshot target/hq-lineup.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --zoom 2.8 \
    --screenshot target/hq-map.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 32,32 --circle -29,4.6 --look-up 6 --screenshot target/towers.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 32,32 --circle 20,3.8 --look-up 12 --screenshot target/hall.png
"$bin" --demo --seed 7 --ui-scale 1 --warmup 9600 --size 1600x1000 --walk \
    --look-at 32,32 --circle 20,3.8 --look-up 12 --screenshot-frame 288 \
    --screenshot target/hq-walk.png
```

The [turntable](https://github.com/RNGesus/roadfolk/pull/92) used 32 frames
at 1056 × 936 for the rear views. The [capture depth change](https://github.com/RNGesus/roadfolk/pull/94)
gave both sides of the comparison a 24-bit buffer on this machine.

## Repeat the older site

Use an isolated save folder to keep your usual autosave out of the comparison.

```sh
saved=$(mktemp -d)
fixture=fixtures/saves/dig-economy-0c73355.sav
cp "$fixture" "$saved/autosave.sav"
old_site_view() {
    ROADFOLK_SAVE_DIR="$saved" target/release/roadfolk --continue --ui-scale 1 \
        --look-at 32,32 --size 1600x1000 --warmup 2500 "$@"
}
old_site_view --zoom 3.5 --screenshot "$saved/settlement.png"
old_site_view --walk --circle 14,2.1 --look-up 12 --screenshot "$saved/walk.png"
cmp "$fixture" "$saved/autosave.sav"
```
