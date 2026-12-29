# Soybean farm · #173

[Front](farm-front.png) · [Back](farm-back.png) · [Turnaround](farm-turnaround.png) · [Plan and elevations](farm-plan.png) · [Without effects](farm-noeffects.png) · [Distance](farm-distance.png) · [Prompts](prompts.md)

## In the game

![Painting, stand-in and model](comparison.png)

The three panels show the front painting, the original stand-in and the new farm. [The in-game lineup](lineup.png) also shows settler scale. All three rows and the water trough appear with optional yards absent.

![Grain and soybean farms in the same lineup at zoom 2.8](grain-and-soy.png)

![Map at zoom 2.8, original on the left](gameplay.png)

[Watch the water delivery](delivery.mp4) at the lower blue flag. Both runs reach the same simulation checksums at tick 1661 in the stills and tick 2405 at the end of the clip.

![Close view, original on the left](close.png)

[See the barrel, basket, and pods at higher resolution](bay.png).

![On foot, original above](walk.png)

[Eight angles](angles.png) show the original in the upper two rows and the new model in the lower two.

## Modelling sheet

The selected front pairs a terracotta roof with three green rows and a blue trough. The first concept put the basket across the flag approach. It moved into the open bay for the revised front. The sketch stretches the beds beyond the plot, so the model uses three shorter rows of three crowns and keeps the lower right clear. These are parts of the building. They occupy no fields or pens. One water delivery at the flag supplies one basket as before.

The model faces +X with the trough beside its +Y gable. In local coordinates the flag is 75° from +X. The medium plot extends 7.79 units either side of the origin. Its 54-pixel width and the simulation footprint are unchanged.

| Part | Size in model units |
| --- | --- |
| Shed | 5.66 deep × 9.85 across, 6.35 at the eave. A standard house eave is 8 and a mature oak is around 12 high |
| Open bay | Two braced posts, one barrel and one basket with two pairs of plump pods and a fifth angled across the centre |
| Trough | 5.25 × 1.94, one water surface |
| Beds | Three strips about 5.8 × 2, centres 3.1 apart |

Colour samples from the front include sunlit clay `#e16019`, pale plaster `#e9cfa5`, leaf midtones `#99a313` and dark soil `#522810`. The material palette is shared with the village. The bound wicker rim and raised pod tips follow [the ware study](https://github.com/RNGesus/roadfolk/pull/230). The carrier sprites belong to that separate change.

## Review

The user chose the terracotta front and the shorter three-row blockout. Independent blind review of the final native captures by Claude Opus 5.6 at high effort passed. The new farm was B. Silhouette, placement, materials, gameplay readability and shipping quality each scored 4/5. Form scored 3/5. No effect was added.

The final revision tapered the ends of the pods and crossed one through the middle of the basket. The close view still shows faceted pods and repeated leaf shapes. The eave shades the upper pods, the gable is darker than in the painting and a grass tuft lines up with the right rim in the bay view. The reviewer sampled four video frames. The release captures cover daylight.

## Native capture recipe

Compare the release game at `2a68eb6d` with this branch. Use seed 7 and fresh output directories for each build. The gameplay and walk crops show the economy demo at the same tick.

```sh
game=target/release/roadfolk
"$game" --lineup --kinds Farm,SoybeanFarm --zoom 2.8 --size 1200x720 --screenshot target/grain-release.png
"$game" --seed 7 --lineup --kinds SoybeanFarm --zoom 6 --screenshot target/map.png
"$game" --seed 7 --walk-lineup target/views --kinds SoybeanFarm --size 1600x1200
"$game" --seed 7 --walk-lineup target/detail --kinds SoybeanFarm --size 3200x2400
"$game" --seed 7 --walk-lineup target/spin --kinds SoybeanFarm --turntable 8 --size 720x600
"$game" --seed 7 --walk-lineup target/parts --kinds SoybeanFarm --turntable 8 --size 720x600 --debug-parts
"$game" --demo --seed 7 --size 960x720 --zoom 2.8 --look-at 36,30 --warmup 1661 --screenshot-frame 1 --screenshot target/game.png
"$game" --demo --seed 7 --size 960x720 --zoom 2.8 --look-at 36,30 --warmup 1661 --screenshot-frame 1 --walk --circle 0,1.3 --look-up -8 --screenshot target/walk.png
```

For the [water delivery](delivery.mp4), switch the map capture to `--warmup 2381 --screenshot-count 72`. Crop both sequences to `380:290:290:184`, put the original on the left and the new farm on the right, and encode the 60 Hz input at 30 fps. In the seed 7 economy demo, the carrier comes down the road on the right and delivers water to the lower blue flag at tick 2393. The shed, water surface and plants are static.
