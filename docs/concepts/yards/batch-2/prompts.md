# Five more trade yards

The original [walk sheet](trades-walk.png) and the [yard paintover](trades-walk-paintover-yard.png) use five views from the seed 7 demo. All nine remaining trades in that village have one active building each after 9,600 ticks. These five come first in the demo build order.

Run the native game from the repository root with the arguments for one row at a time.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
target/release/roadfolk --walk --demo --seed 7 --warmup 9600 --size 1280x800 \
    --look-at 30,29 --circle 10,2.2 --look-up -5 --screenshot target/forester.png
```

| Trade | --look-at | --circle | --look-up | Second view --circle | Second view --look-up |
| --- | --- | --- | --- | --- | --- |
| Forester | 30,29 | 10,2.2 | -5 | -50,1.65 | -9 |
| Sawmill | 29,32 | 160,2.2 | -6 | -18,2.3 | -5 |
| Hunter | 35,32 | 58,1.9 | -8 | 88,1.6 | -10 |
| Well | 30,34 | -60,1.8 | -9 | -15,2.0 | -6 |
| Farm | 27,30 | 18,2.6 | -4 | -22,2.4 | -6 |

Each row uses a 1120 × 400 crop at (80, 155), reduced to 896 × 320 with a six-pixel divider above. The paintover changes the spacing, the number of visible logs and some background details. The final capture uses the same cameras after the worker routing update on main. Passers-by and vegetation can differ. The Hunter close-up uses the second view cropped to 860 × 428 at (210, 153).

## Paintover prompt

Paint over this locked contact sheet of five horizontal game screenshots. Keep exactly FIVE equal-height strips, separated as in source. Preserve all cameras, building silhouettes, roads, flags, characters, sky, light and the existing chunky low-poly game rendering. Only add the following small outdoor work areas to bare grass, with worn earth below and sparse tufts. Props about half the height of a door. No labels. 1 TOP: forester cottage, to left of front door add a low rectangular plank nursery bed with three young evergreen pines and three smaller leafy seedlings, a water barrel and pail on its left. 2 SECOND: back of sawmill, on left stack six long bark logs on skids with cut ends; at middle a spare upright circular sawblade on a post; at right three courses of sawn planks with spacers on oak bearers. 3 THIRD: hunter with pelt, on grass right of pine put a braced oak drying rail with three red haunches hanging by short cords, in front to its left one low dressing bench with meat cuts and basket. Keep path clear. 4 FOURTH: well, left of well a pair of full water barrels and a low bench with two handled wooden buckets and coiled rope, right of well a low long rectangular oak watering trough full of blue water on two stone feet with dark iron straps. 5 BOTTOM: farm, left of field stand four golden tied wheat sheaves with distinct ears, two grain sacks and full wicker grain basket; on right grass a stack of three rectangular straw bales bound with dark rope. No other changes.
