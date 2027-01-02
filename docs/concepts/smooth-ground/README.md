# Rounded grades in the walk

The left column shows `e0e3fe56` and the right shows `067a99bf` at the same camera settings and simulation tick. [Issue #321](https://github.com/RNGesus/roadfolk/issues/321) began with the sharp fold under a carrier at the foot of the mine road.

## Roads and feet

The original tiles rise seven height levels in one step here. The walk eases the inland heights toward their neighbours and samples a cubic along each edge at one third and two thirds. The road follows those same small triangles. The lower part of each walking sprite follows the cross slope while its load stays upright.

![Mine road bend, loaded carrier, pack donkey and bakery verge](road-contact.png)

[Watch the delivery and return over the bend](slope-walk.mp4) at 60 fps. The clip covers 96 consecutive frames of the running game.

## Worn ground and foundations

The fishing net and catch have overlapping patches of worn earth. A grass-coloured edge used to cover the darker centre of the next patch. Each patch now splits at terrain edges and tapers in height with wear. The same depth ordering keeps the bakery garden from covering the road shoulder.

Packed earth fills shallow dips under the walls. Behind the bakery and iron smelter, one continuous shadow follows that fill back down to the grass. Raised stone foundations still cast onto separate surfaces above and below the retaining wall.

![Fisher yard, shore, farm, mine and the shadows behind the bakery and iron smelter](yards.png)

## From a distance

Water and the adjacent banks retain the original planes. The map, tile ownership, route choices and saved heights are unchanged.

![Hillside flag, plateau, highland ridge, meadow and Harbour Light quay](walk.png)

## Reproduce the views

Run the following command at each revision with an empty output path. Use the camera settings in the table. The warmup is 9600 ticks unless stated otherwise.

```sh
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk \
  --look-at 35,37 --circle -47,0.65 --look-up -21 --screenshot target/join.png
```

| View | Look at | Circle | Pitch |
|---|---|---|---:|
| Bend | 35,37 | -47,0.65 | -21 |
| Approach, 9779 ticks | 35,37 | -48,1.3 | -7 |
| Climb, 9784 ticks | 35,37 | -48,1.3 | -7 |
| Bakery | 32,28 | -23,1.58 | -6 |
| Fisher yard | 39,25 | -48,1.98 | -35 |
| Shore approach | 39,25 | -48,1.98 | -11 |
| Fisher side | 39,26 | 54,1.04 | -19 |
| Farm rear | 27,30 | 154,1.65 | 8 |
| Mine | 41,39 | -48,1.23 | -12 |
| Bakery rear | 32,28 | 160,1.4 | -8 |
| Iron smelter rear, seed 11 | 33,28 | 160,1.4 | -8 |
| Hillside flag | 35,37 | 18,1.42 | -12 |
| Plateau | 36,38 | 38,1.6 | -16 |
| Ridge | 32,55 | -45,1.93 | -3 |
| Meadow | 25,34 | 28,1.42 | -9 |
| Quay | 26,11 | -5,2.6 | 6 |

The donkey views use the same isolated scratch save. In a seed 7 demo at tick 150, the fixture puts 50 donkeys in headquarters stock and sets the load of the road through (35,37) to twice `sim.DONKEY_LOAD`. Normal dispatch assigns a pack donkey. Save at tick 376 as it carries goods uphill. Use `--continue --walk --size 1280x800 --screenshot-frame 2 --look-at 35,37 --circle -35,0.82 --look-up -10` with that save.

For the motion clip, use the approach camera with 9600 warmup ticks, `--screenshot-frame 514 --screenshot-count 96` and a 1280 × 528 crop starting at (0,48). The overhead control uses `--demo --seed 7 --warmup 9600 --size 1280x800 --look-at 35,37 --zoom 2.8`. The two overhead PNGs match byte for byte.
