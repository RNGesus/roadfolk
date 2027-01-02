# Walk terrain and lake

On foot, land and water shared one soft mottling: snow and ledges turned plain grey, and the beach
and the lake carried the same clouds. Each surface now has its own paint. Meadow has warm and cool
washes with short slanting dabs, and rock breaks into the map's ledges. Snow starts at the same
height as on the map, in the hollows first. Grass thins out into sand with short wind marks and a few
pebbles. The lake is a quiet blue under soft patches of sky, with mist over the far side.

The left panels show `main` at `2ef8d5ec`, including the [rounded grades](../smooth-ground/README.md).
The right panels add the paint at the same seed, tick and camera.

![Snow on the ridge](crest-before-after.png)
![Snow, rock and turf by the shrine](slope-before-after.png)
![Meadow beside the crops](meadow-before-after.png)
![Beach and lake by the fisher](water-before-after.png)
![The eastern bend](strand-before-after.png)
![The Harbour Light quay, whose ripples are unchanged](quay-before-after.png)
![Roads fade into the painted ground](roads-before-after.png)
![After only: dusk by the lake, and dusk and night by the shrine](dusk-and-night.png)

The two-second clips follow the [ridge](ridge-motion.mp4) and pull back from the [lake](lake-motion.mp4).

## Reproduce the views

```sh
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at 32,55 --circle -84,1.5 --look-up -14 --screenshot slope.png
```

Use the capture command above with these camera settings. The dusk views use 12000 warmup ticks
and the night view uses 14400. The road sheet runs from the crossroads to the hillside flag and
then the raised footing.

| View | Look at | Circle | Pitch |
|---|---|---|---:|
| Crest | 30,55 | 172,1.3 | -9 |
| Slope | 32,55 | -84,1.5 | -14 |
| Meadow | 25,34 | 80,1.1 | -15 |
| Water | 39,25 | 4,0.96 | -15 |
| Strand | 44,25 | -48,1.15 | -14 |
| Quay | 26,11 | -18,2.4 | -9 |
| Crossroads | 33,34 | 34,0.7 | -19 |
| Hillside flag | 35,37 | 18,1.42 | -12 |
| Raised footing | 32,38 | 30,1.6 | -18 |

```sh
tools/film --demo --seed 7 --warmup 9600 --size 1280x800 --fps 30 --seconds 2 --fov 40 --subject 32,55 --angle -60 --camera flyover --distance 30 --height 5 --out ridge-motion.mp4
tools/film --demo --seed 7 --warmup 9600 --size 1280x800 --fps 30 --seconds 2 --fov 40 --subject 41,23 --angle 0 --camera reveal --distance 45 --height 6.25 --out lake-motion.mp4
```

## Painting the ground

`looks` (`pkg/walk/regions.blood`) works out each node's grass colour, cover and smooth normal.
`terrain_vertex` (`pkg/walk/ground.blood`) puts the cover in the texcoord, which bare earth leaves at 0.
The drawing is in `TERRAIN_PAINT` (`pkg/walk/terrain_paint.blood`) and `land` and `lake` (`web/gpu/walk.wgsl`). Change both together.

- Nothing moves with the eye, and each mark fades out before it gets smaller than a pixel
  (`fwidth`), at any resolution.
- Rock ledges have straight borders where their height jumps. Only the rock and the snow's edge may
  depend on that height. Use the smooth snow depth for anything else, or a line shows through the snow.
- Road verges, aprons and yards use `ground_vertex`. Ground alpha carries the paint fade. Both cover
  coordinates are multiplied by that same weight before interpolation. Only lighting uses the normal,
  so a bend in the hillside cannot shift the snowline or the beach.
