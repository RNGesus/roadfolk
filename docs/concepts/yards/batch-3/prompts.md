# Mill, Brewery and Donkey Breeder capture notes

The [native base](trades-walk.png) and [paintover](trades-walk-paintover-yard.png) use one seed 7 village. The economy demo has no Donkey Breeder. To get all three trades on adjoining roads, I used a temporary native test to make an isolated save. The game places the sites and builds them normally.

## Reproduce the village

Run this test in a scratch file under `apps/native/` with `blood test` and the file path. Start with an empty `target/y3/save/`. The save stays there for both versions of the renderer.

```blood
namespace native

test "capture the three yards" {
    provide { std.sys.Host, Clock.Live, SaveStore.Disk("target/y3/save", true) } {
        let app = App.new(contracts.parse_args(["--seed", "7"]).args, 1.0, false)
        for k in [sim.BuildingKind.Mill, .Brewery, .DonkeyBreeder] {
            assert sim.scenario.auto_place(mut app.game.world, k).is_some()
        }
        for _ in 0..9600 { app.game.step() }
        assert app.autosave()
    }
}
```

## Match the cameras

The base is commit `2f6854ec`. Each still lands at tick 9603 with world checksum `10d988c4f85c5710`. Use the same save directory and release build for each view. The camera columns give `--circle` followed by `--look-up` in degrees.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
ROADFOLK_SAVE_DIR="$PWD/target/y3/save" target/release/roadfolk --continue --walk \
    --size 1280x800 --look-at 30,29 --circle 21,1.95 --look-up -5 --screenshot target/mill.png
```

| Trade | --look-at | Gameplay | Close | Approach A | Approach B |
| --- | --- | --- | --- | --- | --- |
| Mill | 30,29 | 21,1.95 -5 | -11,1.38 -13 | 35,1.52 -7 | -28,1.68 -4 |
| Brewery | 32,29 | -69,1.55 -6 | -94,1.34 -12 | -100,1.51 -6 | 0,2.1 -4 |
| Donkey Breeder | 34,30 | 28,1.95 -5 | 64,1.46 -12 | 85,1.72 -5 | 10,1.75 -6 |

Gameplay strips use a 1040 × 426 crop at (80, 145), reduced to 900 pixels wide with a three-pixel border above and below. The lineup fits the painting to the same sheet. The painter moved some background details and left out the neighbouring yards visible in the game.

The close-ups use a 990 × 545 crop at (75, 121). Approach strips use a 1280 × 555 crop at (0, 102), reduced to 800 pixels wide. The [paddock clip](paddock.mp4) uses the Donkey Breeder gameplay camera with `--screenshot-frame 1 --screenshot-count 120`. The encoder crops the native frames with `crop=928:460:320:142,fps=30` and writes two seconds of silent H.264.

## Paintover prompt

Paint over this locked contact sheet of three equal horizontal strips from an original low-poly village game. Preserve exactly the three strips, camera, scale, characters, animals, buildings, paths, flags, light and flat-shaded bevelled game style. No text. Only add the following compact work props sitting firmly on small worn dusty patches with a couple grass tufts and contact shadows. TOP strip: left of mill door, centred at 29% image width on foreground grass, ONE thick upright pale grey dressed millstone on oak chocks with large pierced central eye, eight radial chiseled furrows catching the light. Another smaller matching stone lying flat to its right. Upright stone a little shorter than the door, do not cover steps. MIDDLE strip: On left foreground grass just left of brewery barrel stack at 24% image width, add a cask washing station. A single OPEN honey oak keg with dark metal hoops angled down towards the viewer on a braced oak trestle, its dark open mouth over a shallow broad bright copper basin filled with blue water. A long pale handled straw scrubbing brush leans on stand. About the height of the existing stack. BOTTOM: to the RIGHT of the stable at 80% image width add one freestanding oak tack rack, two braced posts and a cross rail, hanging a sculpted teardrop shaped thick russet leather horse collar with golden buckles and cream lining and a thinner loop of reins beside it, a red saddle blanket folded over far end of beam. The rack is slightly shorter than the donkey. Keep background and paths clear and otherwise unchanged.

## Independent review

Claude Opus 5.6 at high effort compared randomized A/B pairs for all three trades at the gameplay, close and approach cameras. The final round put the new art on side A. The empty ground in B made the versions easy to distinguish. The reviewer also saw four frames from the clip.

| Trade | Silhouette | Placement | Form | Material | Ground and effects | Readability | Readiness |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Mill | 4 | 4 | 4 | 3 | 3 | 5 | 4 |
| Brewery | 4 | 3 | 4 | 3 | 3 | 4 | 4 |
| Donkey Breeder | 4 | 3 | 4 | 3 | 3 | 4 | 4 |

All three passed. The reviewer found the bridle and broom handle harder to pick out at a distance. The stones are cooler, the copper basin less shiny and the blanket redder than in the paintover. In the Mill’s second oblique view, the edge of the upright stone overlaps part of the steps. The close camera at the breeder deliberately puts the rack in front of the paddock.

## Road sightlines

The two oblique views per trade show how the silhouettes change as the player turns. The [road views](road-views.png) check sightlines from the village’s connected road nodes. They use the same camera targets as above and `--look-up -5` throughout. The breeder is at the end of the road, so its second view is from the flag.

| Trade | Left node | --circle | Right node | --circle |
| --- | --- | --- | --- | --- |
| Mill | 30,31 | 30,1.73205 | 32,30 | 90,1.73205 |
| Brewery | 32,30 | -60,1 | 33,31 | 0,2.0 |
| Donkey Breeder | 33,31 | -30,1 | 34,31 | 30,1 |

The Mill steps are clear on the southern road. From the east, the tower itself hides the front entrance. The wash stand leaves the Brewery entrance clear and the tack rack sits outside both views into the pens.
