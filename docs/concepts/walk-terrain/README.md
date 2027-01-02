# Walk terrain and lake

On foot, land and water shared one soft mottling: snow and ledges turned plain grey, and the beach
and the lake carried the same clouds. Each surface now has its own paint. Meadow has warm and cool
washes with short slanting dabs, and rock breaks into the map's ledges. Snow starts at the same
height as on the map. Sand has a ragged edge, wind marks and small groups of pebbles. The lake is a
quiet blue with broad bands of sky.

Before on the left, after on the right, with the same seed, tick and camera.

![Snow on the ridge](crest-before-after.png)
![Snow, rock and turf by the shrine](slope-before-after.png)
![Meadow beside the crops](meadow-before-after.png)
![Beach and lake by the fisher](water-before-after.png)
![The eastern bend](strand-before-after.png)
![The Harbour Light quay, whose ripples are unchanged](quay-before-after.png)
![After only: dusk by the lake, and dusk and night by the shrine](dusk-and-night.png)

```sh
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at 32,55 --circle -84,1.5 --look-up -14 --screenshot slope.png
```

`terrain_cells` (`pkg/walk/ground.blood`) gives each terrain vertex its material in the texcoord, which
roads, yards and footings leave at 0. The drawing is in `TERRAIN_PAINT`
(`pkg/walk/terrain_paint.blood`) and `land` and `lake` (`web/gpu/walk.wgsl`). Change both together.

- Nothing moves with the eye, and each mark fades out before it gets smaller than a pixel.
- Road shoulders and yards still fade into the region's plain grass colour. Keep the meadow's washes
  close to it, or the edges of those strips show.
