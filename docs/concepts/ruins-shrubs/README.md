# Stone Ring and Watchtower shrubs

The hedge behind the Stone Ring used to form long rows at eye level. Each clump
now turns and tilts on its own. A few smaller clumps reach down into the grass.
The upper leaves catch a band of yellow light that fades into olive at their feet.

![Rear of the Stone Ring, before (top) and after (bottom)](ring.png)

The dark hearts use matte leaf lighting. In the walk, they now let a quarter of
the direct sunlight through, casting the same soft foliage shadow as the Harbour
Light shrubs. The grass, stones and path keep their original positions.

![Entrance to the Stone Ring, before (top) and after (bottom)](ring-front.png)

![Watchtower doorway, before (top) and after (bottom)](tower.png)

## On the high ledges

One existing leaf on each ledge spreads across the recess between the upper
clumps. These crops show frames 002 and 005 of an eight-view turn, enlarged
four times. The body meshes still use 94,513 vertices for the Watchtower and
362,636 for the Stone Ring.

![Watchtower ledges at two angles, before on the left and after on the right](ledges.png)

## Map at 2.8×

The map and walk pairs show matching crops from the seed 7 demo at 1280 × 800
after 9,600 warmup ticks. The earlier build is `4c0b1f1e` and the new one is
`4f5ca207`.

![Stone Ring at node 18,5, before and after](map-18,5.png)

![Watchtower at node 56,44, before and after](map-56,44.png)

## Paintings and models

![Meadow Stone Ring painting beside the new model](ruin-meadow-stone-ring.png)

![Highland Watchtower painting beside the new model](ruin-highland-watchtower.png)

## Reproduce the views

Run these commands from the checkout root on each revision, using a fresh
output directory for each build.

```sh
out=target/shrubs-$(git rev-parse --short HEAD)
mkdir -p "$out/saves"
ROADFOLK_BIN=$(tools/build native.main roadfolk)
export ROADFOLK_BIN ROADFOLK_SAVE_DIR="$PWD/$out/saves"

demo_capture() {
    tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 "$@"
}
demo_capture --look-at 18,5 --zoom 2.8 --screenshot "$out/map-18,5.png"
demo_capture --look-at 56,44 --zoom 2.8 --screenshot "$out/map-56,44.png"
demo_capture --walk --look-at 18,5 --circle 180,3.8 --look-up 4 --screenshot "$out/ring.png"
demo_capture --walk --look-at 18,5 --circle 0,4.2 --look-up 7 --screenshot "$out/ring-front.png"
demo_capture --walk --look-at 56,44 --circle -24,2.4 --look-up 7 --screenshot "$out/tower.png"
tools/capture --walk-lineup "$out/ruins" --ruins ring,watchtower --size 1800x1280
tools/capture --walk-lineup "$out/ruin-turn" --ruins ring,watchtower --turntable 8 --size 800x800
tools/capture --walk-lineup "$out/stages" --ruins ring,watchtower --ruin-stages --size 3360x1280
```
