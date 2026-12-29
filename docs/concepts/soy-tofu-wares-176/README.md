# Soybeans and pressed tofu · #176

[Front painting](wares-front.png) · [Paintover prompt](prompts.md) · [Comparison](lineup.png) · [Neighbouring wares](close.png) · [Stock panel](stock.png)

Both the farm and the wild gatherer deliver the same basket. The press turns its contents into one square of tofu. These are fixed-view sprites. Even when the carrier turns on the road, the load faces the viewer. Use the same front for props in other passes.

![Painting and both sprite pairs](lineup.png)

## Reference for the buildings

The selected pair is on the right of the lineup. Independent blind review scored both new sprites 4/5 for readability and 4/5 for shipping quality. At a distance the lower pods can merge, and the rim is easier to see than the weave. The final pick keeps the pair as shown.

The four visible pods in the painting take precedence over the five in the prompt. The core shapes carry the identity without a yard, a handle, loose beans or a garnish.

| | Soybeans | Tofu block |
| --- | --- | --- |
| Shape | Flared round basket, three broad wicker ribs, golden rim, two pairs of plump green pods with raised tips | One pressed square with soft corners, on a dark square board with an amber lip |
| Proportions in a six-unit cell | Base Ø3.4, rim Ø5.6 at height 2.25, pods crest around 5 | Board 4.9 across and 0.67 high, curd 3.64 across and 2.15 high with radius 0.44 |
| Sprite colours | Leaf light `#b0e848`, mid green `#689834`, deep green `#304c1c`, straw `#f4cc60` | Cream `#fcf8cc`, warm ivory `#f4d8ac`, shaded biscuit `#c0946c` |
| Visible pixels including ink | 18 × 17 | 20 × 16 |

The model leaves out the painting’s fine wicker stitches and tiny marks on the tofu. The stock panel uses the same bake as the carrier. The packed atlas keeps the original 29 × 32 cells, anchor (13, 22) and bottom ink rows (24 for soybeans and 26 for tofu, counting from zero). The close comparison places grain and coal beside the beans, and flour and stone beside the tofu.

![Wares enlarged four times](close.png)

![Stock columns at native size](stock.png)

## In play

The map shows the two carriers in daylight on the left. On the right, look for the basket near the upper flag and the tofu near the lower one. Each column shows the original build above the new one.

![Map at zoom 2.8](gameplay.png)

On foot, warm sunlight makes the top of the tofu much brighter than the sides. At a flag the road hides part of the bottom edge in both builds. The carrier views show the complete basket and board.

![Carried and resting in daylight](walk-close.png)

[Watch both deliveries in motion](carriers.mp4) with the old sprites above and the new sprites below. The foreground flag briefly crosses the carrier’s body. This view checks the same loads in cooler light.

![On the road in lower light](walk.png)

## Reproduce the views

Use a native release build, the economy demo and seed 7. The baseline is `2f6854ec`. The two sides of each still use identical settings. The stock panel uses `--demo --seed 7 --stock --size 1280x960` with the default frame, cropped to the two ware columns. For the other views, start with `--demo --seed 7 --size 960x720 --zoom 2.8 --screenshot-frame 1` and add the settings below and `--screenshot FILE.png`.

| View | --look-at | --warmup | Extra arguments |
| --- | --- | --- | --- |
| Map, carrying | 35,34 | 1661 | |
| Map, flags | 35,34 | 1679 | |
| Basket on the road | 37,32 | 1661 | `--walk --circle -48,1.35 --look-up 0` |
| Tofu on the road | 33,35 | 1659 | `--walk --circle 40,1.50 --look-up 0` |
| Basket at rest | 35,33 | 1679 | `--walk --circle 0,1.05 --look-up -9` |
| Tofu at rest | 34,36 | 1679 | `--walk --circle 0,1.05 --look-up -9` |
| Passing the flag | 34,30 | 3229 | `--walk --circle 0,2 --look-up 0` |
| Motion | 34,30 | 3217 | `--walk --circle 0,2 --look-up 0 --screenshot-count 96` |

For the clip, crop each 60 Hz sequence to `832:320:64:190`, stack vertically and encode at 30 fps. The 48-frame H.264 file has no audio.
