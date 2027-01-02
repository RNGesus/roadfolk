# Walk terrain and lake

On foot, land and water shared one soft mottling: snow and ledges turned plain grey, and the beach
and the lake carried the same clouds. Each surface now has its own paint. Meadow has warm and cool
washes with short slanting dabs, and rock breaks into the map's ledges. Snow starts at the same
height as on the map, in the hollows first. Grass thins out into sand with short wind marks and a few
pebbles. The lake is a quiet blue under soft patches of sky, with mist over the far side.

Before on the left, after on the right, with the same seed, tick and camera.

![Snow on the ridge](crest-before-after.png)
![Snow, rock and turf by the shrine](slope-before-after.png)
![Meadow beside the crops](meadow-before-after.png)
![Beach and lake by the fisher](water-before-after.png)
![The eastern bend](strand-before-after.png)
![The Harbour Light quay, whose ripples are unchanged](quay-before-after.png)
![Roads fade into the painted ground](roads-before-after.png)
![After only: dusk by the lake, and dusk and night by the shrine](dusk-and-night.png)

Two seconds of walking-height camera each: [snow, rock and turf](ridge-motion.mp4) and the
[lake](lake-motion.mp4).

```sh
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at 32,55 --circle -84,1.5 --look-up -14 --screenshot slope.png
```

`looks` (`pkg/walk/regions.blood`) works out each node's grass colour, cover and smooth normal.
`terrain_vertex` (`pkg/walk/ground.blood`) puts the cover in the texcoord, which bare earth leaves at 0.
The drawing is in `TERRAIN_PAINT` (`pkg/walk/terrain_paint.blood`) and `land` and `lake` (`web/gpu/walk.wgsl`). Change both together.

- Nothing moves with the eye, and each mark fades out before it gets smaller than a pixel
  (`fwidth`), at any resolution.
- Rock ledges have straight borders where their height jumps. Only the rock and the snow's edge may
  depend on that height. Use the smooth snow depth for anything else, or a line shows through the snow.
- Road verges, aprons and yards use `ground_vertex`. It scales the terrain's normal and cover by the
  fade, and the shader blends by the normal's length. Bare tread gets no paint, and the outer edge is
  painted exactly as the ground beside it.
