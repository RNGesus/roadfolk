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

## Utility buildings for first person

The [original 1993 Settlers building roster](https://github.com/freeserf/freeserf/blob/master/src/building.h) did not have these buildings. They solve four problems that are harder from ground level: finding a route, diagnosing a stalled delivery, planning a build, and avoiding a long return trip. Put each service where players already pass. If a signpost or a site board does the job just as well, use that instead. The stories show the utility in use; they're not quests or unlock requirements.

### Wayhouse

On your first trip out from HQ, two dirt roads vanish into the trees. The open-sided wayhouse at their fork has a tall painted gable you can spot from the last bend. Under it, one board points towards home, the other towards the quarry and the old shrine. On the way back you recognize the gable before you can read the lettering.

Build one at a fork that serves several destinations, not at every flag. Read the arrows at a glance, or pick a known destination to see the next turn and the name of the following junction. Use the actual road graph so the board doesn't point along a removed road. One direction is a signpost; several routes are what might justify a wayhouse. The test: a new player can find the quarry and get home with fewer wrong turns than with a plain signpost.

### Works office

A half-built bakery looks idle. At the works office on the road through the district, its slate reads “Planks: 2 here, 0 incoming, 1 missing. Site flag not connected to a storehouse.” The board points you to the unconnected flag. You walk over and lay the missing link. On the way back you watch a carrier drop off the last plank; next time you pass, the slate is marked complete. Later, a second site stalls even though its road is intact; the slate reads “Delayed: waiting 28s at Quarry flag (full)” so you know which junction to relieve instead of blaming the sawmill.

Start with a board on the site fence; build a district office only if checking several projects in one stop saves repeat walks. Show the difference between **stock unavailable**, **route disconnected**, **delayed on the road** (naming the bottleneck flag), and **supplies on the road** (with an ETA), using actual stock, dispatch, connectivity, and live transport telemetry. Let the player pin the relevant flag or site and go there directly. The office doesn't reroute carriers or replace the storehouse. The test: a player can tell which site needs action — and whether the fix is a missing link, more stock, or splitting a congested road — without checking every site in person.

#### Transport performance parameters

Measured by a non-authoritative observer (`crates/sim/src/metrics.rs`) over fixed simulation ticks (`20 ticks/s`, `6 ticks = 0.3s` per road step, `8`-good flag capacity), so tracking never alters `World::checksum()` or save-file compatibility:

| Parameter | What it measures | Initial playtest thresholds (calibrated on seed 7) |
|---|---|---|
| **Time to target (transit time)** | Elapsed sim time from destination assignment to delivery, compared against pure free-flow walking time (`shortest_steps × 0.3s`) as a **delay ratio**. | `≤ 4.0×` flowing (seed-7 `economy` averages `12.1s`, `3.68×`); `4.0×–7.0×` congested; `> 7.0×` stalled (`long-road` / `bottleneck` hit `9.9×–10.8×`, `40–46s` avg). |
| **Flag dwell time** | Sim time a good sits waiting at its current flag (plus per-flag average and peak dwell across hops). | `< 10s` flowing (seed-7 `economy` is `1.8s` avg, `9.6s` p95); `10s–25s` busy; `≥ 25s` stalled (triggers **delayed on the road**; `long-road` / `bottleneck` reach `35–48s` p95 and `> 160s` max). |
| **Flag saturation & blocked carriers** | Flag occupancy (`goods / 8`), ticks at `8/8` capacity, and carrier-ticks spent frozen in `Deliver` waiting to unload at a full flag. | Any carrier blocked at an `8/8` flag immediately marks that flag busy and marks it stalled after `5s` dwell. |
| **Order-to-delivery lead time** | Elapsed time from unmet building demand to delivery, separating production shortages from road congestion. | Reported alongside per-site diagnosis (**route disconnected**, **stock unavailable**, **delayed**, **on the road**). |

Scripted stress demos (`--demo disconnected|long-road|bottleneck|shortage`, plus `--headless` and `crates/sim/tests/transport_demos.rs`) construct real buildings and roads that trigger each state on demand and verify that laying the missing link or splitting a long spine road measurably improves the numbers.

### Surveyor’s yard

A patch looks big enough for a farm from the roadside. At the surveyor's table you preview the farm, its flag and the connecting road together. The farm fits, but its flag leaves no legal connection to the road at that spot. You move the draft before spending a plank, then see the new footprint marked by stakes when you walk the field.

Start with one local draft at the HQ table. Use the same placement rules and costs as the ordinary build tools. A draft neither reserves land nor requests wares, and you can adjust, discard or confirm it at the site without walking back to the table. Ordinary on-foot building stays available. A separate yard earns its place only if planning several steps together prevents failed layouts or repeated scouting. The test: the player lays out a site and its connection on the first attempt without switching to overhead.

### Ferry house

You walked around the lake to find the harbour light. From its quay you can see the roofs of your town just across the water. With a road-supplied ferry house at each bank, you can step aboard and cross instead of hiking around the same shore again.

Try one short crossing where boarding and travel together are clearly faster than walking around. The boat serves the player on demand: no timetable, fare, rowing minigame or freight. Both shores remain reachable on foot; the ferry joins opposite banks, while the proposed gates link distant places more freely. The test: players choose it again on ordinary return trips, not just the first time.

## Digs are building projects, not loot rolls

A worked resource exposes a *lead*: e.g. a bronze edge in quarry stone, then a stamped plate in iron-bearing rock. Record the lead even if the player is elsewhere or that deposit runs out. Guarantee a reachable first lead near HQ, with a hint at the wayhouse or a plain signpost if it goes unnoticed. Stake a buildable patch beside it, attach its flag to a road, and post a known bill of materials. Carriers supply it; the crew works once the bill is filled. Progress continues while the player is away.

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
3. **Display finds.** Later digs can add named pieces to the HQ porch instead of granting duplicate powers. No separate building needed.
4. **Small scenes that don't need the player.** Two idle carriers already near the same flag exchange a glance; a donkey shakes its pack after a delivery. Don't reroute people to stage the scene. Save markets, daily schedules and crowds for later.

## Build and test in this order

1. **One useful fork and one blocked site.** On an HQ-to-quarry walk (or `--demo disconnected`, `long-road`, `bottleneck`, `shortage`), compare a plain signpost with the wayhouse board, and check whether the site slate lets the player identify and fix a missing connection, a stock shortage, or a jammed junction flag. Try one farm-and-road draft at the HQ table before giving it a yard. Use stand-ins before modelling buildings. On the same road, try the three poses on existing settlers in `crates/game/src/pixfolk.rs` and `walk/scene.rs`: habits should be recognizable, work should pre-empt idles, and simply looking at a carrier must never change the world checksum. Check sprite bake time and walk frame time on native and web.
2. **One quarry, one cut, one lens.** Extend the plank/stone building bill in `crates/sim/src/economy.rs` to support a project `Stock`; use the delivered/incoming counters in `world.rs`. Reuse the walk's material display, grouping large counts into stacks. Test a stalled road and save/load mid-dig, mid-view and after collection: no lost stock, duplicate find or lens teleport. Persist walk pose, mode and lens time alongside the view in `crates/game/src/saves.rs`; keep project state in `crates/sim/src/save.rs`.
3. **Two stores and competing bread demand.** Add a sim command for the standing order and an explicit reserved destination rather than ordinary flexible warehouse routing. Prove that a five-minute dispatch conserves bread, respects both reserves, survives save/load in transit and doesn't interrupt normal deliveries. Playtest whether staging stock before posting the next bill actually helps; don't add a caravan AI to rescue a weak order.
4. **One gate pair, then balance.** A seed-7 demo headless run made 46 planks and 37 stone by minute five (cumulative production, **not** available stock). The gate pair already exceeds that stone output, before counting its refined goods. Test several fresh starts as well as demo economies; record the time to the lens, what ordinary construction is delayed, and whether anyone returns to use the gates. First success criterion: a player can explain what a settler was waiting for, get the lens, and find their way back to that same worker without a tutorial popup. The ferry is a separate experiment, not an unlock step; try it only if playtesters keep retracing a long lakeshore route.
