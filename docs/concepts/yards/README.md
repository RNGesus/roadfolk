# Trade yards in the walk

The pilot for [issue 22](https://github.com/RNGesus/roadfolk/issues/22) covers the Woodcutter, Fisher, Bakery, Toolmaker and Quarry. Each finished building tries to place three groups of props on nearby ground. The first group identifies the trade. A second Woodcutter can share a nearby sawhorse.

The walk leaves out groups that have no room. It checks roads, the path to the building flag, other buildings and construction sites, nearby plants and rocks, ruin grounds, water, slope and other yards. Road, flag and construction commands can change the layout while the game is paused. The props have no collision or inventory. They don't appear on the overhead map or change the simulation or save format.

## Compare the pilot

The [lineup](yard-lineup.png) pairs each paintover on the left with a cropped native capture on the right. The [capture notes](prompts.md) list each camera and the additions requested for the paintover. The original screenshots and paintovers have different aspect ratios. The comparison fits each paintover to the screenshot dimensions before taking the same crop from both.

![Five trade paintovers and the in-game models](yard-lineup.png)

## Reproduce the views

Run from the repository root. Replace the three camera arguments with those from the capture notes to see the other yards.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
target/release/roadfolk --walk --demo --seed 7 --warmup 9600 --size 1280x800 \
    --look-at 39,26 --circle 15,2.2 --look-up -4 --screenshot target/fisher.png
```

The [Fisher gameplay shot](fisher-gameplay.png) uses the command above. For the [Toolmaker close-up](toolmaker-close.png), use `--look-at 32,36 --circle -44,1.5 --look-up -9`.

## Review scope

The blind review compares the yard props and the worn ground beneath them. The original [Woodcutter capture](woodcutter-walk.png) already shows horizontal streaks across the left cottage. The final review excludes that existing rendering issue.

## Second batch

[Issue 61](https://github.com/RNGesus/roadfolk/issues/61) adds another five yards. The [lineup](batch-2/yard-lineup.png) pairs the paintover on the left with the game on the right. The [capture notes](batch-2/prompts.md) give both camera angles per trade.

| Trade | Work areas |
| --- | --- |
| Forester | Nursery bed, potting bench and water barrel |
| Sawmill | Seasoning planks, logs on skids and a spare saw blade |
| Hunter | Game rack, dressing table and packing supplies |
| Well | Water trough, pail bench and barrels |
| Farm | Bound sheaves, straw bales and grain set out for collection |

The [Hunter gameplay view](batch-2/hunter-gameplay.png) shows the flag approach. The [close-up](batch-2/hunter-close.png) shows the cuts on the rack and workbench. All new props are static. Dig sites stay unchanged.

The [detail sheet](batch-2/yard-details.png) puts the paintover beside matching views before and after the changes to the saw, cuts, wheat and barrels. Both game columns use the same lighting and cameras. The middle column shows the models from `b9880df`. The Well and Forester now share a tapered pail with a curved iron handle. The [Brewery comparison](batch-2/brewery-casks.png) shows how the shared barrel finish looks on horizontal casks, with the previous model on the left.

## Third batch

[Issue 62](https://github.com/RNGesus/roadfolk/issues/62) adds one work area apiece to three trades. The Mill has two spare stones, one upright on chocks so its dressing is visible. An open cask drains over the Brewery’s copper wash basin. The Donkey Breeder hangs a padded collar, reins and blanket outside the paddock. Each group can be left out when the ground is crowded.

The [lineup](batch-3/yard-lineup.png) pairs the paintover on the left with the native model on the right. The [approaches](batch-3/yard-gameplay.png), [close-ups](batch-3/yard-close.png) and [paddock clip](batch-3/paddock.mp4) use the same [seed 7 village](batch-3/prompts.md). The props are static. The clip shows the existing herd and flag beside the rack.

[Issue 177](https://github.com/RNGesus/roadfolk/issues/177) covers the soybean farm and tofu press in place of the Pig Farm and Slaughterhouse, along with the wild soybean gatherer that replaced the Hunter.

## Fourth batch

[Issue 63](https://github.com/RNGesus/roadfolk/issues/63) adds one optional work area per trade: a coal tub and spade, an iron ore windlass, a gold sluice and pan, a granite slab with splitting wedges, and a casting ladle with stacked iron bars.

The [lineup](batch-4/yard-lineup.png) compares the paintover and the game. The [capture notes](batch-4/prompts.md) give the seed, save setup and cameras for the [gameplay views](batch-4/yard-gameplay.png), [close-ups](batch-4/yard-close.png), [second angles](batch-4/approaches.png) and [smelter clip](batch-4/furnace.mp4).

## Fifth batch

[Issue 64](https://github.com/RNGesus/roadfolk/issues/64) gives the Armory a shield rack, the Mint a balance, the Works Office a drafting board, the Storehouse a loaded handcart and Headquarters a gate bell. Each group is optional, including the bell at the start of a settlement.

The [lineup](batch-5/yard-lineup.png) compares the paintover and the game. The [capture notes](batch-5/prompts.md) match the [gameplay views](batch-5/yard-gameplay.png), [close-ups](batch-5/yard-close.png), [second angles](batch-5/yard-side.png) and [gate clip](batch-5/gate.mp4).

## Placement adjustments

The current captures show the Fisher oars leaning against the mooring post, the Toolmaker bench and timber turned apart, and the Quarry work areas spread out along the approach. The Woodcutter and Bakery layouts are unchanged.

## Fifth blind review before repositioning

The scores below describe the earlier lineup in commit `8b5c47d`.

Claude Opus 5.5 reviewed the images in randomized order. The table maps the scores back to the [art review rubric](../../art-review.md#5-the-independent-check). Scores cover silhouette, placement, form, material, ground integration, readability and readiness, in that order. Every score must reach 3 and readiness must reach 4.

| Trade | Game side | In game | Paintover | Game verdict |
| --- | --- | --- | --- | --- |
| Woodcutter | B | 4/4/4/4/4/4/4 | 4/3/3/3/3/4/3 | Pass |
| Fisher | A | 3/3/3/4/3/4/3 | 4/4/4/4/4/4/4 | Fail |
| Bakery | A | 4/4/4/4/3/4/4 | 4/4/4/4/4/3/4 | Pass |
| Toolmaker | B | 3/3/3/4/3/3/3 | 4/4/4/4/3/4/4 | Fail |
| Quarry | A | 3/3/3/3/3/3/3 | 4/4/4/4/4/4/4 | Fail |

The reviewer ranked these issues highest.

1. The Toolmaker wheel looks embedded in the planks to the right of the forge.
2. The coal bin and ingot bench look like one dark mass beside the Toolmaker flag.
3. The Fisher oars look oversized and their support is hard to see on the shoreline.
4. The Quarry props recede into the grey stone at gameplay distance. The paintover brings the work area much closer to the camera.
5. The Bakery paintover leaves the bench empty. The in-game bench already holds loaves.

These judgments cover one gameplay angle per trade. The reviewer could not confirm small contact gaps under benches from these views.
