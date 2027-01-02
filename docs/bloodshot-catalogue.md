# Roadfolk model catalogue

Baseline `d8a99524` · 2 January 2027 · [Art review rubric](art-review.md#5-the-independent-check)

Start with what a player can distinguish at 2.8×. Check the same feature on foot, from the sides and in shadow. Preserve a clear silhouette, readable job and grounded props. Use [Bloodshot](../pkg/live3d/API.md#sculpted-forms) for shaped sections, sheets and painted vertex colour where these improve the result. Keep simpler pieces that already work.

## Current work

| Batch | State | Production quality before → after | Evidence and remaining issues |
| --- | --- | --- | --- |
| Bakery and Brewery | [PR #343](https://github.com/RNGesus/roadfolk/pull/343) open | Bakery 2 → 4, Brewery 2 → 4 | [Walk](https://github.com/RNGesus/roadfolk/blob/e8d61ebf953607e422212658f31188cdf3ad28ab/docs/concepts/bloodshot-hearths/close.png) · Clay is warmer and flue more flared than painted. Copper still mottles slightly in shade. |
| Woodcutter and Fisher | [PR #344](https://github.com/RNGesus/roadfolk/pull/344) open | Woodcutter 2 → 4, Fisher 2 → 4 | [Walk](https://github.com/RNGesus/roadfolk/blob/e18228bf9091ffe353727d5a2d37a126cc07fff9/docs/concepts/bloodshot-timber-and-boat/walk.png) · Bright axe poll and strong splits. Net approaches the window. |
| Iron Smelter | [PR #347](https://github.com/RNGesus/roadfolk/pull/347) open | 2 → 4 overall. Alignment review 3 → 4. | [Three versions](https://github.com/RNGesus/roadfolk/blob/6306305b42cdf123f21743aae0b6c9154c3c866f/docs/concepts/bloodshot-foundry/angle.png) · Furnace and chimney turn together 15° toward the camera. Cooler steps, narrow cap and a crowded barrel side. Each pose loses 1,883 vertices and 661 triangles. |
| Mint | [PR #347](https://github.com/RNGesus/roadfolk/pull/347) open | 2 → 3 → 4 | [Oak press](https://github.com/RNGesus/roadfolk/blob/6306305b42cdf123f21743aae0b6c9154c3c866f/docs/concepts/bloodshot-foundry/mint-pair.mp4), softer relief and sign clearance. All six poses retained, each down 1,788 vertices and 12 triangles. The die still stops 0.23 model units above the blank, as on main. |
| Sawmill and Quarry | [PR #346](https://github.com/RNGesus/roadfolk/pull/346) open | Sawmill 2 → 4, Quarry 3 → 4 | [Close views](https://github.com/RNGesus/roadfolk/blob/325fd9a6802830b96e6bbf6477b585d07edc9253/docs/concepts/bloodshot-saw-quarry/walk.png) · Cooler blade and strong grain. The gantry is freestanding and its bindings read as brackets. Together +1,136 vertices and +1,522 triangles. |
| Well and Forester | [PR #348](https://github.com/RNGesus/roadfolk/pull/348) open | Well 2 → 3 → 4, Forester 3 → 4 | [Walk](https://github.com/RNGesus/roadfolk/blob/16c12cd3ddf228b001adeb49a7aad38859cf5ea7/docs/concepts/bloodshot-well-forester/walk.png) · [Nursery](https://github.com/RNGesus/roadfolk/blob/16c12cd3ddf228b001adeb49a7aad38859cf5ea7/docs/concepts/bloodshot-well-forester/nursery.png) · [Bucket cycle](https://github.com/RNGesus/roadfolk/blob/16c12cd3ddf228b001adeb49a7aad38859cf5ea7/docs/concepts/bloodshot-well-forester/well-pair.mp4) · The rope is thick and yellow on foot. The upper leaf still narrows in profile. |
| Storehouse and mines | [PR #349](https://github.com/RNGesus/roadfolk/pull/349) open | Storehouse, Coal and Gold 3 → 4, Iron 2 → 4 in final comparisons | [Detail](https://github.com/RNGesus/roadfolk/blob/7a4ac32f8c02d2c57b1bba85b463f6d56a4e2278/docs/concepts/bloodshot-cargo/detail.png) · [Settlement](https://github.com/RNGesus/roadfolk/blob/7a4ac32f8c02d2c57b1bba85b463f6d56a4e2278/docs/concepts/bloodshot-cargo/settlement.png) · Moved the posts inside the cliff and seated the rope guide. All three hoists scored 5/5 for map readability. |
| Soybean Farm and Tofu Press | Press passed, farm in round 2 | Tofu Press 2 → 3 → 4, Soybean Farm 2 → 3 | [Baseline](concepts/bloodshot-catalogue/food.png) · Keep the pod silhouettes distinct. Recheck the gaps between planted rows at gameplay zoom. |
| Farm and Mill | Farm modelling, Mill study captured | Pending | [Farm](concepts/farm-thatch/painting-vs-model.png) · Compare the wheat bundles in both yards. Check the [Mill bearing](concepts/shared-windmill/bearing.png) through a turn. |

Scores are item 7 out of 5 from blind, independent Opus reviews of the changed forms. Pass requires at least 4 on that item and at least 3 on every other applicable item. An open PR still needs the owner's decision. A blank score means no campaign verdict. **Keep** records a specific feature worth preserving from the initial comparison. **Inspect** flags a question to test before committing to a change. Priority 1 is the next sequence, 2 follows, 3 is a smaller or previously polished detail.

## Buildings and their yards

[Building dispatch](../pkg/live3d/models.blood) covers 27 kinds, including the live Mill and the DigSite palette icon. The Castle is a second size of Headquarters. The [43 yard clusters](../pkg/live3d/yards.blood) are separate walk props, listed with their owners below. Recheck their [placement](../pkg/walk/yards.blood) independently of the main model. The linked building sheets are unscaled 2.8× crops from the main branch before these PRs. Left and right in each cell show the source illustration and model where both are available.

### [Timber, shore and stone](concepts/bloodshot-catalogue/timber.png)

| Model | Variants and yard | Decision and focus |
| --- | --- | --- |
| [Woodcutter](../pkg/live3d/woodcutter.blood) | Firewood rack, sawhorse, stumps | #344 covers the log bearings, cut faces and axe. Inspect 3 · [Yard stumps](concepts/yards/woodcutter-walk.png) still use the shared kit. |
| [Fisher](../pkg/live3d/fisher.blood) | Net frame, catch, oars and reeds | #344 covers the hauled boat and net. Keep the land rollers and mooring. Inspect 3 · [Drying fish](concepts/yards/fisher-walk.png) at shoreline distance. |
| [Sawmill](../pkg/live3d/sawmill.blood) | Planks, logs, blade stand | #346 · Slotted bench, carved log and polished blade. Preserve the [lumber stacks](concepts/donkeys-and-sawmill/sawmill.png). |
| [Quarry](../pkg/live3d/quarry.blood) | Dressed blocks, mason trestle, stone sled | #346 · Wound drum, continuous rope and twin slings. Keep [fractured faces](concepts/mine-and-quarry/quarry.png) from [#333](https://github.com/RNGesus/roadfolk/pull/333). |
| [Well](../pkg/live3d/well.blood) | Five bucket heights, trough, pails, barrels | Passed · Rope follows the drum and remains seated on the bail at all five heights. It reads thick and yellow on foot. The roof hides the windlass from the map camera. |
| [Forester](../pkg/live3d/forester.blood) | Nursery, potting bench, water butt | Passed · The recessed rim hides the dotted seam. Curved leaves and mounded soil hold up in the garden and on the bench. Bright tips in shade, centre tree still obscures the window. |

### [Metalworking](concepts/bloodshot-catalogue/metal.png)

| Model | Variants and yard | Decision and focus |
| --- | --- | --- |
| [IronSmelter](../pkg/live3d/smelter.blood) | Four fire poses, casting ladle | Passed · [15° opening](https://github.com/RNGesus/roadfolk/blob/6306305b42cdf123f21743aae0b6c9154c3c866f/docs/concepts/bloodshot-foundry/angle.png) and low coals. The hall stays fixed. The [stack](https://github.com/RNGesus/roadfolk/blob/6306305b42cdf123f21743aae0b6c9154c3c866f/docs/concepts/bloodshot-foundry/stack.mp4) rises straight over the hearth. Watch the cool step colour against the ingots. |
| [Mint](../pkg/live3d/mint.blood) | Six press poses, assay balance | Round 2 passed · Coin now hangs clear of the column. The press still overlaps the entrance from some angles. Keep lit lattice and [press travel](concepts/live-mint-press.mp4). |
| [Toolmaker](../pkg/live3d/toolmaker.blood) | Coal and iron, timber and wheel, quench rack | Keep the [open bench, tool board and warm lamp](concepts/workshops/toolmaker.png) from [#323](https://github.com/RNGesus/roadfolk/pull/323). Inspect 3 · grindstone hub and anvil edge. |
| [Armory](../pkg/live3d/armory.blood) | Shield rack, plate harness, helmets, polearms | Keep [modelled armour](concepts/bloodshot/armour.jpg) and separated highlights. Inspect 3 · [shield visibility and spearhead spacing](concepts/workshops/armory.png). |

### [Food and agriculture](concepts/bloodshot-catalogue/food.png)

| Model | Variants and yard | Decision and focus |
| --- | --- | --- |
| [Bakery](../pkg/live3d/bakery.blood) | 0–4 flour sacks, garden bed, oven wood and bench, supply barrels | #343 covers oven shell, arch and loaves. Inspect 3 · [garden](concepts/yards/bakery-walk.png) separately. |
| [Brewery](../pkg/live3d/brewery.blood) | Kettle, wash stand | #343 covers kettle and pipe. Inspect 3 · square plinth versus painted stone drum. |
| [Farm](../pkg/live3d/farm.blood) | Wheat plot, sheaves, bales, grain | Keep the readable bundled [thatch and ridge](concepts/farm-thatch/painting-vs-model.png). This later target supersedes the green tiles in the old sprite. Round 1 · tied sheaves against the planted field. |
| [Mill](../pkg/live3d/mill.blood) | Live tower, [rotor and sailcloth](../pkg/live3d/mill_rotor.blood), millstones | Inspect 2 · [hub and fabric](concepts/shared-windmill/lineup.png) through a [full rotation](concepts/mill-sails/turning.mp4). Retain hood clearance and [linen](../assets/buildings/mill3d/linen.png). |
| [DonkeyBreeder](../pkg/live3d/donkeys.blood) | Adult and foal pen, harness rack | Inspect 2 · [Gate, shelter and rails](concepts/donkeys-and-sawmill/donkeys.png) against moving animals. Keep entry gaps clear. |
| [WildSoybeanGatherer](../pkg/live3d/soybean_gatherer.blood) | Sorting bench, hanging baskets | Keep distinctive roof tiers and green [basket contents](concepts/soybean-gatherer-174/painting-vs-model.png). Inspect 3 · handle thickness and shadows. |
| [SoybeanFarm](../pkg/live3d/soybean_farm.blood) | Watering can, beds and channel | Round 2 · [Leaf overlap, row spacing and water edge](concepts/soybean-farm-173/comparison.png). Keep low channel inside plot. |
| [TofuPress](../pkg/live3d/tofu_press.blood) | Cloth rack, vats and press | Passed · Thirteen curved pods and continuous draped linen. The pile has a dark centre from above and the rear corner catches a strong highlight. |

### [Mines](concepts/bloodshot-catalogue/mines.png)

The [mine builder](../pkg/live3d/mine.blood) serves all four. Keep [#333's rock work](concepts/mine-and-quarry/lineup.png). Compare the headgear, timber arch, rails and loaded cart across all four before extracting another shared helper.

| Model | Yard | Decision and focus |
| --- | --- | --- |
| CoalMine | Coal tub | Passed · Rope and hub separate from the rock. Guide sits close to the front bevel. The drum projects beyond the frame. |
| IronMine | Ore windlass | Passed · Bearings and guide now sit on solid rock. The existing slate roof remains cooler than the painting. |
| GoldMine | Gold sluice | Passed · Rear post no longer breaks through the cliff under the moss. Kept the [large amber masses](concepts/gold-mine-and-fisher/gold-mine.png) and loaded cart. |
| GraniteMine | Granite wedges | Keep · Square stock remains clear against the pale slope. No winding wheel. Mesh, settlement, 6× lineup and both walk turns match main. |

### [Storage, civic buildings and transport](concepts/bloodshot-catalogue/settlement.png)

| Model | Variants and yard | Decision and focus |
| --- | --- | --- |
| [Storehouse](../pkg/live3d/storehouse.blood) | Freight cart, sacks and crates | Passed · Golden crate faces, stacked sacks and smoother feet. The floor sack rests on the raised plank floor but has little contact shadow. Keep [shared cargo](concepts/cargo-props/lineup.png) stable. |
| [WorksOffice](../pkg/live3d/works_office.blood) | Drafting board and bell tower | Inspect 2 · bell silhouette, paper edges, town-facing notice board. The lineup reuses the Storehouse painting. Preserve the office's distinct blue roof. |
| [Headquarters](../pkg/live3d/castle.blood) | Small legacy HQ and Castle, gate bell | Keep the fitted stone, clear turret spacing and gateway. The [2.8× pair](concepts/bloodshot-catalogue/hq.png) uses the castle twice. Check [both sizes](concepts/headquarters/lineup.png) for slit depth and flag clearance, priority 3. |
| [Harbour](../pkg/live3d/harbour.blood) | Crane, suspended cargo and landing | Inspect 2 · [Crane rope, hook and dock contact](concepts/harbour/harbour-lineup.png). Use the [harbour target](concepts/harbour/harbour-front.png), independent of the Fisher sprite fallback. |
| [DigSite](../pkg/live3d/restoration.blood) | Restore icon, platform and supplies | Inspect 3 · [Icon at distance](concepts/digs/dig-lineup.png) and loaded deck. Actual sites use the landmark stages below. |

## Models outside the building list

The following rows are inspection tasks, not review verdicts. Where a painting is unavailable, the linked existing capture or source atlas is the baseline. Compare the model in the renderer that players use before changing it.

### Nature and terrain

| Family and variants | Reference and captures | Decision and focus |
| --- | --- | --- |
| [Oak and pine](../pkg/live3d/nature.blood), three adult crowns and one young form per species, map and walk | [2.8×](concepts/bloodshot-catalogue/nature.png) · [trunks](concepts/tree-bark/walk.png) | Keep the stepped pine and rounded oak silhouettes and [#331](https://github.com/RNGesus/roadfolk/pull/331) bark. Inspect 3 · transitions from young models, exposed roots and repeated crowns. |
| Rock heaps, six shapes × four remaining sizes, map and walk | [Shape grid](concepts/bloodshot-catalogue/nature.png) · [outcrops](concepts/live-nature-outcrops-gameplay.png) | Inspect 2 · exposed cuts, chips and facet contrast as heaps shrink. Check the collision core. |
| Soil and [grain](../pkg/live3d/grain.blood), sown, sprouting, young, tall green, ripe | [Stage grid](concepts/bloodshot-catalogue/nature.png) · [on foot](concepts/one-style-walk-fields.png) | Inspect 2 · heads, stalk lean, plot edges and distant stage changes. Preserve road clearance. |
| [Greenery](../pkg/live3d/kit_greenery.blood), tufts, flowers, verge, moss, bushes, shrubs, saplings and miniature pines | [Woodland kit](../pkg/live3d/kit_woodland.blood) · [ruin shrubs](concepts/ruins-shrubs/ledges.png) | Inspect 3 · repetition, seams and ground contact. Preserve [#337](https://github.com/RNGesus/roadfolk/pull/337) leaf lighting. |
| Terrain surfaces, shore, water, mountain strata and snow | [Map](../pkg/scene/terrain.blood) · [walk](../pkg/walk/terrain_paint.blood) · [slope](concepts/mountain-ground/near-before-after.png) | Context 3 · check footing and readable silhouettes on slopes. Shared terrain rendering needs its own review. |

### Animals, people and goods

[Figure jobs](../pkg/pixfolk/queue.blood) include separate map figures and wares. For animals compare the [map herd](../pkg/live3d/animals.blood), [source sculpts](../pkg/live3d/sculpts.blood), [voxel forms](../pkg/vox/nature.blood) and [walk atlas](../assets/walk-animals.png). Inspect four facing directions and four stride frames, plus grazing where available. A sculpt-only edit can miss the visible pose.

| Family and variants | Evidence | Priority and inspection |
| --- | --- | --- |
| Deer and Stag, walking and grazing | [Antlers](concepts/animals/road-and-pens/antlers.png) · [grazing](concepts/animals/road-and-pens/grazing.mp4) | 2 · antler gaps, grazing neck and hoof contact. |
| PackDonkey with and without cargo | [Saddle](concepts/animals/road-and-pens/rack.png) · [route](concepts/animals/road-and-pens/route.mp4) | 2 · pannier width, load height and hoof rhythm. |
| Donkey and Foal | [Profiles](concepts/animals/road-and-pens/profiles.png) · [pens](concepts/animals/road-and-pens/paddocks.mp4) | 2 · ear silhouettes, young proportions, gate and fence clearance. |
| Pig and Piglet | [Pose sheet](concepts/animals/road-and-pens/poses.png) · [pens](concepts/animals/road-and-pens/pens.png) | 3 · snout, leg separation and young scale. Check current use before changing legacy pen art. |
| [Outfits](../pkg/pixfolk/pixfolk.blood) · CarrierCap, CarrierBare, Farm, Woodcutter, Forester, Hunter, Fisher, Quarry, Prospector | [Trades](concepts/settlers-trades.png) · [appearance variants](concepts/settlers/female-254/README.md) · [prospector](concepts/prospecting/prospector-front.png) | 2 · check three body variants, shirt masks, four directions, standing and four walk frames, loaded and empty. Keep the pixel silhouettes and visible team colours. |
| [Tool poses](../pkg/vox/models.blood) · Chop, Pick, Dig, Fish, Reap, Sow, Shoot, Gather, Sample | [Worker reference](settler-fidelity.md) · [fieldwork](concepts/prospecting/fieldwork.png) · [walk atlas](../assets/walk-settlers.png) | 2 · hand and tool contact through three frames per facing. Check the pick, rod line, bow, hook and scythe at actual size. |
| [Counter and gestures](../pkg/pixfolk/atlas.blood) · three counter frames, Greet, Stretch, Look, Wipe, eight crew frames | [Workers](concepts/workers/walk-in.mp4) · [crew](../pkg/walk/crew.blood) | 3 · check hands, held objects, shirt masks and headroom during restoration. |
| [20 wares](../pkg/vox/props.blood), also [source atlas](../assets/wares.png) | [Road loads](concepts/roads/donkey-and-cargo.png) · [flag stacks](concepts/flag-wares/map.png) · [soy and tofu](concepts/soy-tofu-wares-176/lineup.png) | 2 · compare all groups below in stock, on carriers, at flags and on pack animals before changing the tiny silhouettes. |

| Ware group | All variants from [simulation order](../pkg/sim/economy.blood) | Distinction to check |
| --- | --- | --- |
| Construction | Log, Plank, Stone, Tools | Endgrain, parallel edges, broken rock and tool head |
| Harvest and food | Grain, Flour, Water, Bread, Fish, TofuBlock, Soybeans, Beer | Sack versus sheaf, barrel tops, loaf cuts, tail, pale tofu and pods |
| Ore and money | Coal, IronOre, Iron, Gold, Coin | Dark lumps, rusty lumps, ingot profile, metallic hue and coin rim |
| Equipment and livestock | Sword, Shield, Donkey | Guard and blade, shield boss and foal silhouette |

### Boats, roads, shared props and construction

| Family and variants | Evidence | Priority and inspection |
| --- | --- | --- |
| [Personal skiff](../pkg/walk/skiff.blood), shore and underway | [Target](concepts/personal-boat/skiff-front.png) · [crossing](concepts/personal-boat/crossing.mp4) | 2 · hull and oar clearance, waterline and bank approach. Compare the Fisher hull before sharing anything. |
| [Transport ferry](../pkg/walk/ferry.blood), four planks, frames, sides, fittings, loaded and empty | [Target](concepts/transport-boat/ferry-front.png) · [stages](concepts/transport-boat/lineup.png) · [crossing](concepts/transport-boat/crossing.mp4) | 2 · readable assembly, load attachment and reversible bow. |
| [Flags](../pkg/live3d/pennant.blood), empty to full queues, roads and junctions | [Pennant](concepts/road-pennants/pennant.mp4) · [flag on slope](concepts/flag-wares/hillside.png) · [roads](concepts/roads/close.png) | 3 · junction overlap, flag folds, uphill contact and cargo spacing. |
| [Survey signs](../pkg/live3d/survey_sign.blood), spent and 1–3 clumps of coal, iron, gold or granite | [Map specimens](../pkg/scene/survey_sign.blood) · [grades](concepts/prospecting/reserves.png) | Keep the countable clumps from [#329](https://github.com/RNGesus/roadfolk/pull/329). Inspect 3 · both faces and dusk contrast. |
| [Site boards](../pkg/walk/boards.blood), foundations, scaffolding, bills, work and removal | [Board](concepts/site-boards/lineup.png) · [construction](../pkg/walk/scene_ground.blood) · [demolition](concepts/demolition/removal.mp4) | 3 · clearance of text, materials and approach. Preserve pickable dimensions. |
| [Workshop kit](../pkg/live3d/kit_workshop.blood), blades, axe, bench, anvil, hammer, grindstone, tools, lantern and chips | [Bench](concepts/workshops/street.png) · [yard details](concepts/yards/batch-2/yard-details.png) | 2 · compare the local Woodcutter axe with other tools. Reuse a form only after two callers need it. |
| [Yard kit](../pkg/live3d/kit_props.blood), crates, sacks, casks, barrels, hay, bread, straw, trough, sign, rope, wheel, racks and boards | [Yards](concepts/yards/README.md) · [shared cargo](concepts/cargo-props/walk.png) · [soy yards](concepts/soy-tofu-yards-177/lineup.png) | 2 · seams, rope paths and support. Check all affected yard owners before changing a shared primitive. |
| Walls, [openings](../pkg/live3d/kit_openings.blood), doors, shutters, beams, [roofs](../pkg/live3d/kit_roof.blood), turrets, banners and [masonry](../pkg/live3d/stonework.blood) | [Fitted details](concepts/headquarters/closeup.png) · [building sheet](concepts/live-buildings-lineup.png) | 3 · preserve working tile and joint rhythm. Inspect threshold gaps, shadow leaks and fascia thickness. |

### Ruins and portals

Check both [accent palettes](../pkg/live3d/ruins.blood), rotated map bakes, the walk model on its actual slope, detached pieces and [effects](../pkg/live3d/ruins_effects.blood). Include the untouched landmark, three restoration tiers and the [four delivery and work previews](../pkg/digs/digs.blood) per tier. The mesh report samples the base bodies and pieces, not the entire restoration sequence.

| Family | Reference and captures | Priority and inspection |
| --- | --- | --- |
| Highland Watchtower, cyan / spring green, two floating pieces | [Painting](concepts/ruins/highland-watchtower-front.png) · [repairs](concepts/restoration/tower/stages.png) | 2 · crown silhouette, arch contact and levitating fragments. |
| Lakeshore Harbour Light, amber / ice blue, one floating piece | [Painting](concepts/ruins/lakeshore-harbour-light-front.png) · [repairs](concepts/restoration/harbour/stages.png) | 2 · beacon twist, pier and shoreline contact through repair. |
| Woodland Shrine, violet / rose | [Painting](concepts/ruins/woodland-shrine-front.png) · [Bloodshot seal](concepts/bloodshot/seal.jpg) · [repairs](concepts/restoration/shrine/stages.png) | 3 · retain carved seal and roots. Inspect stair and courtyard clearance. |
| Meadow Stone Ring, crimson / emerald, two floating pieces | [Painting](concepts/ruins/meadow-stone-ring-front.png) · [repairs](concepts/restoration/ring/stages.png) | 2 · overlapping stones, glyph readability and shrub spacing. |
| [Arch, Oval, Dormant](../pkg/live3d/portal.blood) | [HQ gate](concepts/portals/arch-lineup.png) · [oval](concepts/portals/oval-lineup.png) · [dormant](concepts/portals/dormant.png) · [trip](concepts/portals/trip.mp4) | 3 · both faces, cooldown and landing clearance. Keep the opening empty. |

## Coverage and verification

- The [illustrated sprites](../assets/buildings/sprites/illustrated/) include legacy Hunter, Pig Farm and Slaughterhouse paintings. [Sprite mapping](../pkg/assets/sprites.blood) uses Metalworks for Toolmaker and uses the Castle for Headquarters. Keep legacy references separate from the active building count. [Original sheet](../assets/buildings/reference.png).
- Run `tools/mesh-report buildings trees ruins` before and after each batch. This baseline has 127 records covering 27 building bodies, Castle, 43 yards, 20 extra poses, two Mill parts, 16 tree records and 18 ruin bodies and pieces. Verify other families via their actual render paths.
- For a reproducible baseline use `tools/capture --lineup --kinds Sawmill --zoom 2.8 --size 740x520 --screenshot target/sawmill.png`. Use a larger canvas for Headquarters. Also capture 6×, the same settlement and a full walk turn. Record changed motion as a cropped MP4.
- For each batch record the reference, matched captures, cost, review findings, remaining risks and PR here. Run focused quick cases and `tools/blood quick` for native changes. Keep slow coverage with the nightly run. A mesh count alone cannot establish frame time.
