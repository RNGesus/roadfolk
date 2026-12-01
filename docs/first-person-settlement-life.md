# First-person mode: The Walking Steward

Design proposal, not current gameplay. All prices are first-playtest values.

**Make the village worth walking through before giving the player a reason to shortcut it.** At the quarry, a worker turns over a slab and uncovers a bronze rim. On the way back, an empty-handed carrier tips her cap; the next one is balancing a stone and walks straight past. Later, the plank pile beside the slab is gone, the trench has timber sides, and someone has set the lens they found on a cloth for you. The road and the people, not a notification, tell you what happened.

Offer this as an opt-in start. Classic keeps its unrestricted **F Walk / F Map** toggle. The steward can place buildings and roads on foot from day one. No device is required to find home, inspect a shortage, or play the ordinary economy.

## Settlement life comes first

| Encounter | What the player sees | What makes it believable |
|---|---|---|
| Passing a carrier | One tips her cap; another only nods. | Trigger on approach within roughly two road steps, in sight and in front of the settler. Pick at most one greeter. Most passes are silent; no repeat until the player leaves and returns. Start with a two-minute per-settler cooldown and 15 seconds between greetings village-wide. |
| Quiet road | A carrier shifts weight, rubs a shoulder, or looks down the road. | Choose a habitual idle per person and vary its timing. A real pickup interrupts it immediately. Nobody puts down a load or delays a delivery to greet you. |
| Waiting for supplies | The foreman stands at the empty timber rack, looking toward the flag. Inspecting the board says “Planks: 2 here, 1 on the road, 1 missing.” | Drive both the pose and the board from actual demand. Do not have a worker complain about undelivered timber while standing beside a full stack. |
| A finished dig | The crew brushes off the find; a nearby idle settler turns toward the reveal. Later the cut is fenced and has a little marker. | One brief response, then back to work. A late-arriving player still sees the changed place and can collect the find. |

Start with three readable silhouettes for the existing pixel people: **cap-tip, shoulder stretch, and look down the road**. Vary pauses, not just frame speed; let people stand still. Use a seed and a stable worker/carrier key for habits, not the economy RNG. No simulated friendship, new pathfinding, dialogue tree, or voice recording is necessary. A quiet-greetings option suppresses the attention cues without hiding useful work states.

## Digs are building projects, not loot rolls

A worked resource exposes a *lead*: e.g. a bronze edge in quarry stone, then a stamped plate in iron-bearing rock. Record the lead even if the player is elsewhere or that deposit runs out. Guarantee a reachable first lead near HQ, with a signpost hint if it goes unnoticed. Stake a buildable patch beside it, attach its flag to a road, and post a known bill of materials. Carriers supply it; the crew works once the bill is filled. Progress continues while the player is away.

| Commission | Exact cost per job | Guaranteed first find |
|---|---|---|
| Shore up a shallow cut | 4 planks, 2 stone, 1 bread | **Survey Lens**, lifted from the bronze rim in the stone |
| Open a buried freight gallery | 6 planks, 4 stone, 2 tools, 2 bread | **Paired Freight Seals**, fitted to the stamped iron plate |
| Uncover a deep vault | 8 planks, 8 stone, 4 iron, 4 bread, 2 coins | **Gate pattern**, engraved on the buried arch |

Each commission type has the same price and result on every seed. Mark a layer worked exactly once. Further veins can offer the same jobs for named display finds instead of duplicate powers; show the reward before committing. A stall costs no extra supplies. Reveal stages physically: pegs and string → delivered timber and shoring → exposed object → signed landmark. The first job is payable from starting stores; later jobs pull on food, smelting and minting. Do not require the player to click to excavate each stone.

## What the finds let you do

- **Survey Lens — see, don't build.** Activate when ready for **10 seconds of isometric view, once per 60 seconds measured from activation**. Pan, inspect and pin one location; building and road orders stay on foot. Return early or automatically to the exact place and facing you left, not wherever the map was panned. Keep one charge ready indefinitely; no automatic camera jump, flashing reminder or lost opportunity. Measure both intervals in unpaused play time, independent of sim speed, so fast-forward doesn't shorten the ten seconds. An untimed overview assist can be offered independently of Classic mode.
- **Freight Seals — prepare the next job.** At one storehouse, choose a second connected storehouse (HQ counts), a ware, a destination reserve and a minimum to leave at source. Example: “Keep 4 bread at East Quarry for the deep vault; leave at least 4 at home.” On activation and then **every five simulation minutes**, send up to four units toward the unmet reserve. Include in-transit units when checking the shortfall. A seal binds the load to its destination; ordinary carriers still take it flag to flag. At arrival set the bread aside for the nominated project, or let the player release it. This buys a choice the nearest-first dispatcher can't make: **tomorrow's crew gets its bread despite today's competing demand**. Mark the reserved stack with a cloth seal. No route, spare stock, space at the flag, or shortfall? Show why, skip what can't ship, and never accumulate missed batches. One standing order in the prototype, editable without resetting its clock. No five-minute button to babysit.
- **Paired gates — a public work, not a goods network.** After finding the pattern, stake two legal, road-supplied arches. **Each end: 24 stone, 16 planks, 8 iron, 4 coins**; **total: 48 stone, 32 planks, 16 iron, 8 coins**. Deliver in stages (footings, frame, fittings); don't require everything in warehouse stock at once. When both ends are finished, walk up and choose *Cross*. Only the player travels, landing on a clear spot beside the far arch; carriers, goods and donkeys still need the road. No toll in the first version. Test HQ ↔ distant dig before adding more pairs: if the crossing isn't worth that build on a 64×64 map, make the arch an optional monument rather than a mandatory unlock.

## More ideas worth trying

1. **A bell you can interpret.** One strike when the last crate reaches a dig. The raised pennant means the same thing with sound off. No repeated idle chimes.
2. **Local directions.** Ask an idle carrier “Where's the dig?” They point along the first road you should take. More useful on foot than another quest arrow; never required for navigation.
3. **A shelf at HQ.** Each recovered object gets a place and a short label naming the site that found it. This gives later digs a purpose without piling on powers.
4. **Small scenes that don't need the player.** Two idle carriers already near the same flag exchange a glance; a donkey shakes its pack after a delivery. Don't reroute people to stage the scene. Save markets, daily schedules and crowds for later.

## Build and test in this order

1. **One lively road.** In `crates/game/src/pixfolk.rs` and `walk/scene.rs`, try the three poses on existing visible settlers before adding people. Watch the same road twice: habits should be recognizable, a job should always pre-empt an idle, and simply looking at a carrier must never change the world checksum. Check sprite bake time and walk frame time on native and web.
2. **One quarry, one cut, one lens.** Extend the plank/stone building bill in `crates/sim/src/economy.rs` to support a project `Stock`; use the delivered/incoming counters in `world.rs`. Reuse the walk's material display, grouping large counts into stacks. Test a stalled road and save/load mid-dig, mid-view and after collection: no lost stock, duplicate find or lens teleport. Persist walk pose, mode and lens time alongside the view in `crates/game/src/saves.rs`; keep project state in `crates/sim/src/save.rs`.
3. **Two stores and competing bread demand.** Add a sim command for the standing order and an explicit reserved destination rather than ordinary flexible warehouse routing. Prove that a five-minute dispatch conserves bread, respects both reserves, survives save/load in transit and doesn't interrupt normal deliveries. Playtest whether staging stock before posting the next bill actually helps; don't add a caravan AI to rescue a weak order.
4. **One gate pair, then balance.** A seed-7 demo headless run made 46 planks and 37 stone by minute five (cumulative production, **not** available stock). The gate pair already exceeds that stone output, before counting its refined goods. Test several fresh starts as well as demo economies; record the time to the lens, what ordinary construction is delayed, and whether anyone returns to use the gates. First success criterion: a player can explain what a settler was waiting for, get the lens, and find their way back to that same worker without a tutorial popup.
