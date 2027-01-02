# Worn roads in the walk

Land roads follow the terrain through bends, slopes and flag junctions
([#311](https://github.com/RNGesus/roadfolk/issues/311)). Before is on the left, after on the right.

![Hillside flag, castle crossing and hollow up close](close.png)

The [full views](before-after.png) show the mine road beside its flag, the bend seen from the mine,
the second approach and the castle crossing. The [other checks](donkey-and-cargo.png) show a gravel
road meeting two dirt roads, a loaded donkey, a full flag and the hillside at a low angle.

The before views are from `201668de`. Both use `--demo --seed 7 --warmup 9600 --size 1280x800 --walk` with:

| View | Options |
| --- | --- |
| Hillside flag | `--look-at 35,37 --circle 18,1.42 --look-up -12` |
| Back from the mine | `--look-at 36,38 --circle 38,1.6 --look-up -16` |
| Second approach | `--look-at 35,37 --circle -47,0.65 --look-up -21` |
| Castle crossing | `--look-at 33,34 --circle 34,0.7 --look-up -19` |

The donkey and full-flag views come from scratch saves of the same demo settlement.

The tests in [`roads_tests.blood`](../../../pkg/walk/roads_tests.blood) check that roads hug steep
terrain without gaps, keep one tread width, and stay level with the shadows of boots and hooves.
The overhead map at `--look-at 35,37 --zoom 2.8` renders with 0 pixels changed.
