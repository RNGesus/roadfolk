# Oak and fir bark

The [6× lineup](lineup.png) pairs each painting with the three mature trees.
Follow the pale ribs from the roots into the fork. The [walk lineup](walk.png)
and [forest walk](grove.png) show the oak on the left and the fir on the
right. The [2.8× lineup and map](play-zoom.png) show how the roots read at
play zoom, with both saplings left plain.

Each pair shows `0d02bdcd` above `49dd424d`. These are native GPU crops at
capture resolution. The small gold squares in the lineups mark the anchors.

## Reproduce

Run from the checkout root at each revision with a separate output directory.

```sh
out="target/tree-bark/$(git rev-parse --short HEAD)"
mkdir -p "$out/saves"
ROADFOLK_BIN=$(tools/build native.main roadfolk)
export ROADFOLK_BIN ROADFOLK_SAVE_DIR="$PWD/$out/saves"
tools/capture --lineup --nature --zoom 6 --size 2220x1430 --screenshot "$out/trees-big.png"
tools/capture --lineup --nature --zoom 2.8 --size 1080x690 --screenshot "$out/nature.png"
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --look-at forest --zoom 2.8 --screenshot "$out/map-forest.png"
tools/capture --walk-lineup "$out/trees" --nature --size 1920x1200
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at forest --circle 108,1.05 --look-up -8 --screenshot "$out/grove.png"
```
