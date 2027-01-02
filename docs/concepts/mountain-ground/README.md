# Mountain ground

The map drew bare mountain as two blended greys, so it looked out of focus beside the brushed meadow
and the modelled mines. It is now broken rock: small angular cells each stand at one of a few
heights, and neighbours at the same height join into one ledge. Ledge edges catch the light on the
side that faces the sun and darken on the other, loose chips lie on top, and turf grows along the
cracks where the rock meets the meadow. The ledges also give the meadow and the snow a broken edge.

Before on the left, after on the right, with the same seed, tick and camera.

![Around the mines at zoom 2.8](mine-before-after.png)
![The snow line at zoom 2.8](snow-before-after.png)
![Close up at zoom 5](near-before-after.png)
![The settlement at zoom 1](far-before-after.png)

Two earlier tries looked like paving: outlining every cell gives even tiles, whatever their shape.
Edges are only strong where the height changes; between equal heights just a faint crack is left.

```sh
tools/capture --demo --seed 7 --warmup 19200 --look-at 41,40 --zoom 2.8 --size 1000x700 --screenshot mine.png
```

The same drawing is in `TERRAIN_FRAG` (`pkg/scene/shaders.blood`) and `terrain` (`web/gpu/map.wgsl`).
Change both together. The walk draws its own ledges and snow ([walk terrain](../walk-terrain/README.md)).
