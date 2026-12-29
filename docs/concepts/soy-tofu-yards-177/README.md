# Soybean and tofu yards on foot

[Issue #177](https://github.com/RNGesus/roadfolk/issues/177) covers the three replacement trades from [#66](https://github.com/RNGesus/roadfolk/issues/66). Each trade tries to place one group beside an active building. A crowded plot can show the building on its own. The props are static scenery. They have no collision or inventory.

[Paintover and model](lineup.png) · [Gameplay](gameplay.png) · [Close views](close.png) · [Two more angles](approaches.png) · [Press clip](workshop.mp4)

The [lineup](lineup.png) places the painting on the left and the native render on the right. From top to bottom the rows show the gatherer, farm and press. The gatherer and farm use the buildings on the base branch. The press changed between the painting and the model when [#229](https://github.com/RNGesus/roadfolk/pull/229) landed. The bench uses a smaller copy of the press's permanent soybean basket.

## Visual target

[Original native walk](yards-walk.png) · [Paintover](yards-walk-paintover.png) · [Prompt](prompts.md)

The first paintover covered the path to the farm. The revised view keeps the farm's bush, flag and path clear. Claude Opus 5.6 at high effort scored the revision 4/5 for readiness as a modelling target. Use the native capture for the existing village and the painting for the new equipment. The modelling brief includes these corrections from the review.

- On the sorting bench, root five separate willow ribs inside the unfinished basket. The other basket holds four broad green pods without tendrils.
- Place the watering tools beyond the farm's delivery aisle. Give the can a single thick arch, a raised spout and a broad pierced rose.
- Carry both striped cloths over the rail with opaque backs. Rest the upper mould flat on the lower frame and turn it a little.

## Reproduce the village

Use a fresh save directory under the checkout. The sample below is a temporary native test. Run it with `blood test apps/native/yards_capture.blood` and remove the temporary source after capture. All three trades build normally.

```blood
namespace native

test "capture the three yards" {
    provide { std.sys.Host, Clock.Live, SaveStore.Disk("target/y177b/save", true) } {
        let app = App.new(contracts.parse_args(["--seed", "7"]).args, 1.0, false)
        for k in [sim.BuildingKind.TofuPress, .WildSoybeanGatherer, .SoybeanFarm] {
            assert sim.scenario.auto_place(mut app.game.world, k).is_some()
        }
        for _ in 0..9600 { app.game.step() }
        assert app.autosave()
    }
}
```

The paintover uses `2f6854ec`. The matched before and after captures use `15776610` and this branch. Each still uses tick 9600 with checksum `23a7df17eb7336ef`.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
ROADFOLK_SAVE_DIR="$PWD/target/y177b/save" target/release/roadfolk --continue --walk \
    --size 1280x800 --screenshot-frame 1 --look-at 36,29 --circle 4,1.6 --look-up -5 \
    --screenshot target/gatherer.png
```

The game views use a 1024 × 414 crop at (128, 155), resized to 860 pixels wide with a three-pixel border above and below. The painting fits the same sheet.

Each camera column gives `--circle` followed by `--look-up` in degrees.

| Trade | Target | Gameplay | Close | Angle A | Angle B |
| --- | --- | --- | --- | --- | --- |
| Gatherer | 36,29 | 4,1.6 -5 | -24,1.15 -10 | -65,1.28 -9 | -100,1.30 -8 |
| Farm | 33,29 | 25,1.72 -5 | 63,1.41 -10 | 108,1.5 -8 | 38,1.55 -7 |
| Press | 30,29 | 20,1.8 -5 | -14,1.32 -8 | -79,1.45 -8 | 5,1.38 -6 |

The close views use a 684 × 488 crop at Y = 202 with X = 0, 551 and 84 respectively. For the other angles crop 690 × 412 at Y = 195. The left column uses X = 432, 0 and 590. The right uses 590, 590 and 0.

For the clip, use the press gameplay camera with `--screenshot-count 120`. Crop the running game with `crop=1088:438:116:140,fps=30`. The flag moves beside the road. The two cloths and their rack stay still.

## Placement

The bench and rack try the entrance side first, offset to the left of the flag path. The watering tools try the trough side. Each group has four fallback positions. The walk checks the entire group and leaves it out if no candidate clears the surrounding buildings, construction sites, roads, flags, vegetation, rocks, ruins, water, slopes and other yards. All geometry, including the tufts, fits inside the group's clearance circle.

| Trade | Vertices | Furthest vertex from centre | Clearance radius |
| --- | ---: | ---: | ---: |
| Gatherer | 4,274 | 3.063 | 3.10 |
| Farm | 4,769 | 3.431 | 3.55 |
| Press | 5,048 | 3.439 | 3.65 |

## Independent review

Claude Opus 5.6 at high effort compared randomized A/B pairs at the gameplay, close and oblique cameras. A showed the new yards. B showed the same ground without them. The reviewer also saw the painting, four frames of the clip and a scratch build with the other building models. All three groups passed. The review found no new overlaps with the buildings or flag paths.

| Trade | Silhouette | Placement | Form | Material | Ground and effects | Readability | Readiness |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Gatherer | 4 | 4 | 3 | 4 | 4 | 4 | 4 |
| Farm | 4 | 4 | 4 | 3 | 4 | 4 | 4 |
| Press | 5 | 4 | 4 | 3 | 4 | 5 | 4 |

The strongest shading change occurs where the linen folds widen below the rail. The horizontal transition shows up most clearly in the close view. The backs stay opaque, and the turned mould rests on the lower frame. Grass shows through their open centres.

At eye level the pods can look leafy, and a tuft meets the near bench leg. The camera looks across the rim of the barrel, hiding its water surface. The brass rose looks bright head-on and hides much of the spout from that angle. The side views show the curve of the spout.
