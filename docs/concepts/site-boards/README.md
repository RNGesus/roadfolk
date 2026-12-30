# Supply notices

The [excavation painting](../digs/dig-front.png) supplies the red caps, double
bindings and eight-ray sun. On the [walk model](lineup.png) the sun stamps
the wax on a folded sheet. The sheet faces out on both sides so the seal
always appears on the reader's right. Only the live panel reports supplies.

## Matched native views

Each row shows the stand-in from `00b427d0` on the left and the painted
notice on the right. These are unscaled crops. The tower yard is at stage
three of restoration.

[Live bills](gameplay.png) · [Close up](close.png) · [Oblique](oblique.png) ·
[Reverse](reverse.png) · [Reverse detail and grazing angle](detail.png)

To repeat the live views from the repository root, run

```sh
python3 -I tools/capture.py --seed 7 --walk --size 1440x900 --demo economy --warmup 120 --look-at 29,32 --circle 71,1.3 --look-up -2 --screenshot target/sawmill.png
python3 -I tools/capture.py --seed 7 --walk --size 1440x900 --dig-stage 3,2 --look-at 54,45 --circle 45,1.3 --look-up 3 --screenshot target/tower.png
```

For the other views, replace the two camera arguments in the same commands.

| View | Sawmill | Tower yard |
| --- | --- | --- |
| Close up | `--circle 71,0.88 --look-up 7` | `--circle 36,0.59 --look-up 14` |
| Oblique | `--circle 80,0.88 --look-up 3` | `--circle 73,0.65 --look-up 1` |
| Reverse | `--circle 251,0.62 --look-up 0` | `--circle 200,0.5 --look-up 3` |
| Reverse detail | | Reverse at `--size 2880x1800` |
| Grazing angle | | `--circle 105,0.78 --look-up -4` |

The [Chromium WebGL 2 views](web.png) use the live cameras at 1440 × 900.
The browser clock continued during loading, so the sawmill has already
received both planks. The [original sawmill](sawmill.png), [delay](delay.png),
[restoration](restoration-web.png) and [work](work.png) captures document
the stand-in.
