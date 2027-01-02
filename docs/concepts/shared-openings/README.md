# Shared windows and plank doors

The kit's openings, used by nearly every building ([kit_openings.blood](../../../pkg/live3d/kit_openings.blood)).
Before is on the left and now on the right.

## Plank doors

A dark panel between the faces of the boards closes the gaps from both sides. The straps have a
bevelled edge and a closed spear tip, and the ring pull a bevelled rim.

![The Bakery's rear door from two sides, and the Mill's front door](doors.png)

## Rooms

A room holds bowls and a flask, folded blankets on a half-empty shelf, or a crock and books.
The choice follows from where the window stands on its wall, so neighbours never match.

![The Storehouse's pair of windows by day and by night, enlarged twice](storehouse.png)

## Shutter hinges

Each rail ends in an iron leaf round a pin. A tang behind the pin runs into the side of the jamb,
below its bevel. Without it a strip of plaster showed between the two from the side.

![The Bakery's rear window by day, at night, then from 115 and 169 degrees, enlarged twice](hinges.png)

## The map

At zoom 2.8 the masses stay as they were. 1,035 of the view's 1,024,000 pixels change.

![The Mill and its neighbours at zoom 2.8, enlarged twice](map.png)

## Against the paintings

Each row shows the painting, the model on the map and the model on foot.

![The Bakery, Storehouse and Mill beside their paintings](painting-vs-model.png)

## Reproduce the views

`f99fb49a` is before.

```sh
tools/capture --walk-lineup day --kinds Storehouse,Brewery --turntable 8 --size 760x620
tools/capture --walk-lineup night --kinds Storehouse --warmup 4600 --turntable 8 --size 760x620
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --look-at 30,36 --zoom 2.8 --screenshot map.png
tools/capture --lineup --kinds Bakery,Storehouse,Mill --zoom 4 --size 900x1500 --screenshot lineup.png
tools/capture --walk-lineup walk --kinds Bakery,Mill,Storehouse --size 1600x1200
tools/capture --demo --seed 7 --warmup WARMUP --size 1280x800 --walk \
  --look-at X,Y --circle DEGREES,STEPS --look-up PITCH --screenshot FILE.png
```

| View | `--warmup` | `--look-at` | `--circle` | `--look-up` | Crop |
|---|---|---|---|---|---|
| Bakery rear door | 9600 | 32,28 | 225,0.89 | -4 | 420x420+480+300 |
| The same from the side | 9600 | 32,28 | 215,0.95 | -3 | 420x420+600+280 |
| Mill front door | 9600 | 31,35 | -56,1.04 | -5 | 420x420+340+110 |
| Bakery rear window, day | 9600 | 32,28 | 143,0.89 | -1 | 330x230+630+270 |
| Bakery rear window, night | 4600 | 32,28 | 143,0.89 | -1 | 330x230+630+270 |
| Hinges at 115 degrees | 9600 | 32,28 | 115,0.89 | -1 | 250x210+750+280 |
| Hinges at 169 degrees | 9600 | 32,28 | 169,0.89 | -1 | 280x250+500+250 |

The Storehouse crops are 330x110+200+355 of frame `storehouse-008-005.png`. The map crop is 300x280+570+180.
