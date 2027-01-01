# Mining and smelting yards · #63

Each row shows one trade, in table order. The [lineup](yard-lineup.png) pairs the [paintover](trades-walk-paintover-yard.png) with the [native gameplay view](yard-gameplay.png). Compare against the [original ground](trades-walk.png), or use the matched [close-ups](yard-close.png) and [second angle](approaches.png) (before on the left). The new props are static. The [clip](furnace.mp4) shows the existing furnace fire behind the casting ladle.

## Reproduce the village

Use the same isolated seed 1 save on `a36dea04` and the branch. Create an empty `target/y4/save`, put this temporary test in `apps/native/y4_tests.blood`, run `tools/blood test apps/native/y4_tests.blood`, then remove the temporary file. The scenario places sites and connects roads; the simulation finishes the five buildings.

```blood
namespace native

test "capture five yards" {
    provide { std.sys.Host, Clock.Live, SaveStore.Disk("target/y4/save", true) } {
        let app = App.new(contracts.parse_args(["--seed", "1"]).args, 1.0, false)
        for k in [sim.BuildingKind.CoalMine, .IronMine, .GoldMine, .GraniteMine, .IronSmelter] {
            assert sim.scenario.auto_place(mut app.game.world, k).is_some()
        }
        for _ in 0..9600 { app.game.step() }
        assert app.autosave()
    }
}
```

## Match the cameras

All stills use tick 9603, world checksum `fc4d31460ce4ed68`. Each camera cell gives `--circle degrees,steps` then `--look-up degrees`.

```sh
bin=$(tools/build native.main roadfolk)
ROADFOLK_SAVE_DIR="$PWD/target/y4/save" "$bin" --continue --walk --size 1280x800 \
    --look-at 36,20 --circle 5,1.8 --look-up -5 --screenshot target/y4/coal.png
```

| Trade | --look-at | Gameplay | Close | Second angle | Close crop x,y | Second crop x,y |
| --- | --- | --- | --- | --- | --- | --- |
| Coal Mine | 36,20 | 5,1.8 -5 | -42,1.34 -10 | -23,1.4 -11 | 158,191 | 24,152 |
| Iron Mine | 39,17 | -43,1.81 -3 | -40,1.38 -8 | -62,1.57 -7 | 600,200 | 620,140 |
| Gold Mine | 39,22 | 0,1.8 -5 | -33,1.22 -14 | -53,1.23 -12 | 161,210 | 486,147 |
| Granite Mine | 35,22 | -5,1.59 1 | -29,1.18 -5 | -39,1.05 -14 | 268,126 | 498,165 |
| Iron Smelter | 30,29 | 12,1.7 -5 | -28,1.25 -11 | -54,1.34 -10 | 145,231 | 350,175 |

Gameplay strips use 1180 × 490 at (50,112), reduced to 800 pixels wide. The painter varied the strip heights and the apparent scale of the props, especially the coal tub. The lineup fits each painted strip (breaks at y = 282, 541, 809 and 1063) to its gameplay row. Both other cameras use 660 × 460 crops at native resolution. For the clip use the Iron Smelter close camera with `--screenshot-frame 1 --screenshot-count 120` and encode at 60 fps with `crop=796:520:180:160,fps=30`, silent H.264.

## Paintover prompt

Paint over the attached locked contact sheet of FIVE equal horizontal strips from an original low-poly village game. Keep ALL FIVE strips, camera, scale, buildings, flags, paths, villagers, lighting, framing and game art unchanged. No text. Add just ONE small work station on a subtle worn dusty patch per strip with soft contact shadow, matching the game's simplified bevelled forms, dark ink edges, warm highlights and faceted shading. Each group is about one-sixth of the picture WIDTH, in the near foreground. From TOP to BOTTOM:

1. LEFT at 26% width: squat wide round oak coal tub with dark iron bands heaped with angular blue-black coal, a pale wooden handled spade leaning against the side.
2. RIGHT at 70% width in front of the retaining wall: a small two-post braced timber windlass with rope wound on a horizontal spool and crank handle, holding a single iron pail of rust-red ore at ground level. Keep the flag clear.
3. LEFT at 26% width: gold washing sluice on low legs, an inclined oak chute with blue water and cross-slats catching bright gold nuggets, a round shallow copper panning dish at the foot.
4. LEFT at 24% width: a single chunky pale grey granite slab on timber skids with a row of three dark steel splitting wedges driven into its top, a long handled heavy sledgehammer resting against one side.
5. LEFT at 25% width on foreground grass: a large dark iron casting ladle with a bright orange molten interior resting between two stout forked uprights, a low stack of silvery steel ingots beside it. No smoke, flames or particles.

## Review

Claude Opus 5.6 at high effort reviewed randomized A/B pairs against the separate paintover using the [art rubric](../../../art-review.md#5-the-independent-check). Each round used a fresh reviewer. The first two comparisons were easy to identify because one side was bare ground. Later comparisons paired two rendered revisions. The table gives the last review of each model; all five passed. The gameplay and both closer views in the final sheets match the reviewed crops pixel for pixel.

| Trade | Round / side | Silhouette | Placement | Form | Material | Ground and effects | Readability | Readiness |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Coal Mine | 2 / B | 4 | 4 | 3 | 4 | 3 | 4 | 4 |
| Iron Mine | 2 / B | 4 | 4 | 4 | 3 | 3 | 5 | 4 |
| Gold Mine | 3 / B | 4 | 4 | 4 | 4 | 4 | 4 | 4 |
| Granite Mine | 4 / A | 4 | 4 | 3 | 4 | 4 | 4 | 4 |
| Iron Smelter | 2 / B | 4 | 4 | 3 | 3 | 4 | 4 | 4 |

Round one flagged ground clipping, the granite support, the coal tub and shovel, the windlass bucket and the ingot stack. Round two passed the coal, iron and smelter yards but found the sluice water and pan hard to read and the hammer too close in value to the stone. Round three passed the revised sluice and preferred the new forged hammer, but the slab looked too rounded. Round four passed the single squared slab with short capped wedges and that hammer.

Optional polish remains: more worn slab edges, a better aligned spade blade, subtler water streaks and sharper metal highlights on the ingots. The reviewers saw one village and three angles, not every slope or fallback site. They saw eight samples of the smelter clip, not continuous playback.
