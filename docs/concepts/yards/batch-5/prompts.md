# Workshop, storage and civic yards · #64

Rows are in table order. The [lineup](yard-lineup.png) pairs the [paintover](trades-walk-paintover-yard.png) on the left with the [native game](yard-gameplay.png) on the right. Compare with the [base capture](trades-walk.png). The [close-ups](yard-close.png) and [second angles](yard-side.png) pair base and branch, left to right. The props are static. The [gate clip](gate.mp4) shows the existing flag moving beside the bell.

## Reproduce the village

Use the same isolated save on the batch 4 base (`7f0e96d9`) and this branch. Start with an empty `target/y5/save` directory. Put this temporary fixture in `apps/native/y5_tests.blood`, run `tools/blood test apps/native/y5_tests.blood`, then remove the fixture. The simulation starts with Headquarters and finishes the other four buildings.

```blood
namespace native

test "capture civic yards" {
    provide { std.sys.Host, Clock.Live, SaveStore.Disk("target/y5/save", true) } {
        let app = App.new(contracts.parse_args(["--seed", "7"]).args, 1.0, false)
        for k in [sim.BuildingKind.Armory, .Mint, .WorksOffice, .Storehouse] {
            assert sim.scenario.auto_place(mut app.game.world, k).is_some()
        }
        for _ in 0..9600 { app.game.step() }
        assert app.autosave()
    }
}
```

## Match the cameras

The stills use tick 9603, world checksum `7022610cd6504d3a`. Each view gives `--circle degrees,steps` followed by `--look-up degrees`.

```sh
ROADFOLK_SAVE_DIR="$PWD/target/y5/save" tools/capture --continue --walk --size 1280x800 \
    --look-at 30,29 --circle 20,1.76 --look-up -4 --screenshot target/y5/armory.png
```

| Trade | --look-at | Gameplay | Close | Second angle | Close crop x | Second crop x |
| --- | --- | --- | --- | --- | --- | --- |
| Armory | 30,29 | 20,1.76 -4 | -8,1.33 -9 | -26,1.36 -9 | 260 | 475 |
| Mint | 32,29 | -95,1.66 -4 | -76,1.30 -11 | -85,1.37 -9 | 340 | 450 |
| Works Office | 34,30 | 28,1.75 -5 | 54,1.30 -11 | 69,1.34 -10 | 360 | 190 |
| Storehouse | 34,33 | 28,1.86 -4 | 54,1.42 -10 | 69,1.43 -10 | 360 | 195 |
| Headquarters | 32,32 | 4,2.52 -4 | 14,2.10 -10 | 24,2.12 -9 | 345 | 120 |

Gameplay crops are 1180 × 490 at (50,112), reduced to 800 × 332 per row. The lineup fits the whole paintover to the gameplay sheet. The painter shifted some props and changed their apparent size. The two detail sheets use 660 × 510 crops at y = 136, with x as above. For the clip use the Headquarters gameplay camera with `--screenshot-frame 1 --screenshot-count 120`. Encode the 60 fps frames with `crop=730:530:328:132,fps=30`, silent H.264.

## Paintover prompt

Paint directly over this locked contact sheet of FIVE equal horizontal strips, real screenshots of an original low-poly village game. Preserve all five strips, equal heights, the camera, crops, lighting, villagers, paths, flags and buildings. No text. Add one small distinct work station on a worn patch of earth with a contact shadow in the FOREGROUND of EACH row, about one-sixth of the picture width each. Match the game's chunky bevelled forms, hard flat facets, warm wood, dark outlines and bright highlights. From top down:
1. At 31% width, LEFT of the workshop: short oak rack with two big round red and blue shields with steel rims and brass bosses, three upright broad silver-tipped spears behind them.
2. At 65% width, RIGHT of the mint: an oak counting table with a large brass balance scale, two suspended golden pans, a few stacks of chunky gold coins on the table.
3. At 66% width, RIGHT of the flag: a tilted wooden drafting board on legs with an unrolled ivory parchment showing a diagram of a little house in blue ink, one red and white striped survey pole at its side.
4. At 68% width, RIGHT of the warehouse: a small two-wheeled wooden handcart with spoked wheels, one braced shipping crate and a tied tan sack aboard, shafts resting on the ground.
5. At 68% width, RIGHT of the castle flag: one large flared bronze bell hanging in a timber frame with a blue and gold heraldic crest on the crossbeam and a pull rope. No roof.

## Independent review

Two independent Claude Opus 5.6 reviewers at high effort compared randomized A/B sheets with the separate paintover using the [art rubric](../../../art-review.md#5-the-independent-check). The first comparison with bare ground was easy to identify. None of the first models passed: the spear ends looked unsupported, the brasswork and shields lacked detail, the drawing looked like slate, the cart wheels sank into the ground, and the Mint and Headquarters had pale grey patches.

The second reviewer compared the revised models (A) with the first models (B, `0c7cc69d`). All five revisions passed. The gameplay and two detail views in the final sheets match the reviewed A crops pixel for pixel. The committed detail sheets show the original bare ground on the left, not the first models.

| Trade | Silhouette | Placement | Form | Material | Ground and effects | Readability | Readiness |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Armory | 4 | 4 | 4 | 3 | 4 | 4 | 4 |
| Mint | 4 | 4 | 4 | 3 | 4 | 4 | 4 |
| Works Office | 4 | 4 | 4 | 4 | 3 | 4 | 4 |
| Storehouse | 4 | 4 | 4 | 4 | 3 | 4 | 4 |
| Headquarters | 4 | 4 | 4 | 3 | 4 | 5 | 4 |

The reviewer suggested lighter shield seams, warmer brass, a softer sack crown, a little more ground detail and broader spearheads as optional polish. The review covers three views per trade in one village and sampled frames of the two-second gate clip, not other slopes, lighting or rear views.
