# From painting to model

The comparison lineup pairs building models with their reference paintings from
`assets/buildings/sprites/illustrated/`. In play, the map shows a plot until the building
sprite is ready. Construction uses a faint preview of the model (`Art.portrait`).
A painting bends the camera, scale and light so that what matters faces you.
A model has real geometry, real occlusion and a footprint it must stay inside. The
overhead view uses one fixed camera, but in the walk players see every side. This page records
the rules that held up, the strategies that failed, and how to check a model. The stages, gates,
independent review and tuning that every new model and effect goes through are in
[art-review.md](art-review.md).

Start with the decisions in this guide, [the art notes](art-notes.md) and the subject's brief.
Use paintings for inspiration. A correction that made the model work in play takes precedence
over a detail in the original illustration. Judge the result at game zoom and from the ground.

The style rules every model follows are in [live3d-style.md](live3d-style.md); its section 5
("Judgement") covers the props a building shows, fidelity, noise, gameplay zoom, chunky tiles,
filling the footprint, open bays, doors, foliage and colour. That is not repeated here.

## The camera conflict

The game looks at every model along (1, 1) in plan and 30° down. Only two walls show, the +x
face (lower left on screen) and the +y face (lower right), each at 45°. Most paintings are drawn
nearer to frontal, with the building's identity (a furnace mouth, an open bay) turned towards
the viewer.

**Keep the game's camera. Don't turn the geometry to copy the painting's view.**
- The smelter's furnace was rebuilt as an octagon with its mouth turned to face the camera
  head on. The user rejected it ("does not look at all"), and the previous version came back.
- The well was turned to face the camera and looked worse, so it was turned back.

Get the painting's effect another way. Put the identity on one of the two visible walls, bring
it forward, make it big, and light it (see below).

## Rules

How firmly each rule is established:
- **Strong:** repeated, or approved by the user.
- **Pending:** one case, not yet confirmed.

1. **Recognisable first, faithful second.** (Strong.)
   - Most complaints were "what is this building?":
     - "isn't recognizable enough" (hunter);
     - "does not show that it is a brewery";
     - "could look more well-like".
   - Answer with the trade's unmistakable things before matching the painting's details.
2. **Make identity props bigger than life, and model them properly.** (Strong.)
   - The paintings enlarge them, so a model at true scale loses them. Size them against the
     carrier until they read at zoom 2.8, typically 1.3–1.5× real size. Examples: the
     hunter's antlers and pelt, the brewery's casks and sign, the mines' carts, the
     toolmaker's anvil and grindstone.
   - Shapes must also say what they are. The armory's suit of armour was a stack of rounded
     shapes that read as a grey blob. It became a helmet with a visor slit and crest, a
     ridged breastplate, shoulder plates, arms with gauntlets and legs.
3. **What sits in an opening sits inside it.** (Pending.)
   - A fire or a display stays behind the opening's face, partly covered by the arch or jamb.
     That covering is what makes it read as inside.
   - The smelter's fire was moved forward to show more of it, and then read as spilling out
     of the furnace ("too far out").
   - Light the inside with `Model.lamp` placed in the opening, not in front of it. A light in
     front washes out the steps below.
4. **Fire is layered and moves.** (Strong for the layering.)
   - The layers are a red-orange `Flame` outside, an orange `Ember` body and a yellow `Blaze`
     heart, on a bed of embers.
   - It flickers through baked poses (see live3d-style.md §6). A single yellow glow reads as
     a yellow lump.
5. **A roof hides what is under it.** (Strong.)
   - Under a low roof the contents go dark, or out of sight under the eave. Raise the eave
     over the open side or flatten the pitch until the contents show.
   - Examples: the smelter's coal heap; the dark bays of the toolmaker and armory (solved
     with a lamp).
6. **Outbuildings attach to the building.** (Pending.)
   - A shed roof on its own posts, standing in the open, looks disconnected ("looks
     disconnected from the building"). Build it as a lean-to hung off a wall of the main
     building, and extend that building if needed.
   - Example: the smelter's coal shed.
7. **Rock is big irregular blocks in courses.** (Strong.)
   - Small even cubes read as sugar cubes or crates (the quarry's first pass). Use
     `outcrop`, as the quarry and the mines do.
8. **Repeated details belong to each part.** (Pending.)
   - Log end rings laid on a world grid instead of centred on each log looked wrong.
   - When a detail is wrong, fix where it sits rather than deleting it. After the rings were
     removed, the user said "I still want rings but they should be centered correctly".
9. **A thin prop must not line up with a long edge behind it.** (Pending.)
   - The woodcutter's axe handle disappeared against the sill beam. Angle it across the
     edges behind it.
10. **The building touches the ground.** (Pending.)
    - A stone apron or path, contact shading, and steps that join the flag path.
    - Effects below a pixel at game zoom don't count. On the mill, a worn-earth patch,
      tiles past the roof edge and flexing sail cloth were all invisible in game and were
      removed.
11. **Gates and pens are sized against the animal.** (Strong.)
    - A gate narrower than a pig was caught in review (from the old pig farm before the soybean
      economy). Pens fill the plot so the animals have room (donkey breeder).

## Strategies that failed

- **Projecting the painting onto simple geometry** (mill, first version): "too good to just
  have this plain 3D representation". Model the shapes and materials.
- **Turning geometry to face the camera** (smelter octagon, well). See above.
- **Marks that only read as noise**: score lines on loaves, rolled verge tiles, domed glossy
  tiles, round leaf balls. Already in live3d-style.md.
- **Deleting a detail the user asked to fix** (the woodcutter's log rings).
- **Detail below a pixel at game zoom** (the mill's ground patch, edge tiles and cloth flex).
- **Reporting "no glitches" after a scan.** Twice an agent's scan or "verified" claim missed
  what the user then saw at once: the armour blob, the fire placement, the detached shed, the
  mill's invisible details. A scan finds broken geometry. It doesn't judge whether a model
  reads.

## When a redesign looks worse

If a bigger change towards the painting comes out worse than what was there, restore the
previous version and carry over only the parts that worked. The smelter kept its new fire and
raised shed roof from the rejected octagon. Keep the failed attempt in the scratchpad until the
user has seen both.

## Checking a model

1. Run `blood test pkg/live3d`. It checks that every vertex is finite and compares each model with
   its recorded mesh, so a deliberate change needs new values there. Check the footprint, the height
   limit and that nothing of a wall reaches into its openings by eye. A NaN vertex
   hides footprint faults: one in the fisher's boat hid a shrub outside the plot.
   Clamp before `powf` on a sine or cosine.
2. Look at a baked model up close beside the painting: `?lineup&kinds=<Kind>&zoom=6`.
   Then add `&debug-parts` to look for glitches (see "Detecting glitches"). For the mill,
   use the settlement or the walk lineup instead.
3. Look at it in a settlement at zoom 2.8:
   `?demo&seed=7&warmup=12000&zoom=2.8`. This decides whether it reads.
4. Ask these questions of the model:
   - At zoom 2.8, can you tell what the building makes?
   - Is its identity prop visible, or hidden by a roof, jamb, post, the dark or a long edge
     behind it?
   - Does every outbuilding attach to something?
   - Does it fill the footprint diamond?
   - Does it touch the ground?
   - Do the colours match the painting's?
5. For anything that moves, record a cropped clip in the running game (live3d-style.md §6).
6. Show the user before and after crops beside the painting. Say what was looked at and what is
   a known compromise, rather than "verified" or "nothing broken".

## The walk sees every side

The first-person walk breaks the one-camera rule: a player can stand behind any building. A
model built only for the map is a stage flat from behind: blank back walls, a sign with no
emblem, a tower whose stones stop at the back, a sail rotor on a tower with no roof behind it.
What held up:
- **Add, don't move.** Back walls get their own windows and doors; the two front walls keep
  their shapes, so the map's sprite looks the same. Most back walls share the model's random
  stream, so the fronts' stone and tile jitter reshuffles; the map lineups before and after
  differed by only a few silhouette pixels (PSNR 42–50 dB). Parts laid after everything else
  (tower backs, mine seams, the wheat's hidden ears) get their own stream and change nothing.
- **A back door goes where the work goes out:** the woodcutter's to its log pile, the
  storehouse's to the yard. Not every building needs one; the soybean farm (formerly the pig
  farm) has only windows.
- **The same window band all round.** `back_wall` sizes and spaces the windows from the
  band the front uses, so the back matches the front's rhythm.
- **Keep the model shared when both views draw it live.** The mill uses the same kit-built
  tower, bearing, and rotor on the map and in the walk. Its painted illustration guided
  the model. Construction uses a still render of the mill once available.
- **Slopes get a footing, not stilts.** A building stands on the highest ground under its
  footprint, and the walk lays dry-stone courses from there down to the terrain. A plain flat
  skirt read as a concrete slab.

Check for unintended changes with the [reference screenshot workflow](../README.md#testing):
run `python3 -I tools/shots.py capture target/before` before the edit and repeat with
`target/after` afterwards. Use `python3 -I tools/shots.py compare target/before target/after
--out target/diffs` to highlight the pixels that changed. For a close-up of one baked model, capture the same
`--lineup --kinds <Kind> --zoom 6 --screenshot PATH` on both revisions and run
`tools/blood.py run pngdiff.main --release -- BASE NEW --out DIFF.png`. Check every side with native
`--walk-lineup DIR [--kinds …]`: one PNG per kind, four views round it. The command creates
the output directory if it is missing.
For problems that hide between those views, [rotate the two versions together](art-review.md#compare-two-models-through-a-full-turn).
Look along rails and across props leaning on rocks. Check that the wheels touch the rails
and that each timber can be followed from the ground to its support.

## Detecting glitches

A glitch is broken geometry, such as two parts that overlap or a shape that pokes through
another. It is not the same as a model that doesn't read. These are the kinds seen so far, and
what catches each one:

| Glitch | Example | Caught by |
|---|---|---|
| Wall dressing reaching into an opening | Corner stones (quoins) alternating long and short cut into the smelter's furnace mouth, so its sides looked ragged | The parts view and the eye |
| A beam or post across an opening | Sill beams and wall plates ran across doors and the armory's bay; a corner post stood inside the donkey breeder's door | The parts view and the eye |
| Parts outside the plot | A shrub past the fisher's footprint | Check the footprint in the lineup |
| NaN vertices | The fisher's boat (`powf` on a negative sine) | Finite-vertex test |
| Floating or buried parts, overlapping faces that flicker, slivers too thin to read | — | The parts view (below) and the eye |

**Restoration supports.** Run `blood test --release -k 'restoration: ground posts'` to
check each work platform against the stone that exists **before** its repair. The
[support tests](../pkg/live3d/restoration_support_tests.blood) trace into the
nearest stone face at both ends of each deck, at the crossbeam and the lower brace.
A floating bracket misses the wall. A buried one meets the wall before its knee.
The same probe can check a landing, a tread or the underside of a floating slab.

When adding a platform, include it in `scaffold_layout` and check that `stone_hit`
recognises the material it rests on. Look from below and from the side in the walk
as well. A bracket can reach the stone and still disappear in shadow from the road.

**Wall marks.** The kit records each opening and each piece of wall dressing it lays
(quoins, sill beams, wall plates, posts) in `Geo.walls`, using `Geo.mark`. The openings
(`hole = true`) tell `foot_greenery` (`pkg/live3d/kit_greenery.blood`) to keep grass off the
ground in front of a doorway and a little inside it. `live3d_tests.blood` checks wall-mark
counts on the bakery, well and wall kit. Check for overlaps in the parts view. A new wall
builder should mark its openings the same way so greenery keeps clear of them. The kit avoids dressing across openings itself: `quoins` takes the walls with
their holes and stops each course of corner stones short of them, and `half_timber` splits its
sill beam and wall plate around them. Pass every hole to both.

**The parts view.** Open the lineup with `&debug-parts` added, or run natively with
`--debug-parts`:
`?lineup&kinds=<Kind>&zoom=6&debug-parts`. Each part is drawn in its own flat
colour with plain sun shading and no textures. This shows:
- where a part really ends, such as a stone that runs into an opening;
- parts sunk into each other or floating above the ground;
- parts merged by mistake (one colour across what should be two pieces);
- slivers, and faces that flicker between two colours where they overlap.

Look at it next to the normal lineup at zoom 6. A clean parts view doesn't mean the model reads
(see "Strategies that failed").

## Case log

| Building | What the user saw | What worked |
|---|---|---|
| Mill | Plain 3D; poor ground contact | Stepped roof courses, linen sails, a stone apron |
| Bakery | "Slop" props; low fidelity; humpy tiles; flat steps | Real inputs and outputs, separate stones and tiles, chunky slab tiles, tall block steps |
| Forester | Door off to the side | Door moved, porch posts clear of it |
| Toolmaker | Lacked the painting's detail | Shallow lit bay, low tool rack, flagged floor |
| Woodcutter | Rings off-centre, axe lost against the sill | Rings centred per log, axe angled across the edges |
| Hunter | Not recognizable | Big antlers on the gable, pelt frame, bow, pine. Tines that ran along the beam hid behind it on the map; standing up off it, they read |
| Slaughterhouse | Hams hidden; dark gash in the smokehouse | The sign hangs off the long wall, not across the arch; the dome closes over its mouth and is laid in fitted rings of whole stones |
| Quarry | Stones looked odd | `outcrop` block hill |
| Mines | Unlike the paintings; coal mine unclear | Block hill, big portal and carts, colour per deposit |
| Pig farm, donkey breeder | Too small for the animals | Pens fill the plot, wide gates |
| Brewery | Didn't say brewery; roof too small, clay-coloured still | Cask rack, tankard sign, hops. A full-depth roof (its depth had been taken from the cellar's) and burnished copper |
| Well | Not well-like; then loose stones and a roof of two courses | Fitted rings under a coping of tapered slabs, small roof in smaller tiles, bucket; kept the original angle |
| Smelter | Unfinished; fire boring; then fire too far out; coal shed detached | Old furnace kept, layered flickering fire inside the mouth, shed as a lean-to (pending) |
| All stone walls and chimneys | "Looks like loosely attached stone plates"; dark seams down the corners | The headquarters' fitted stone, shared (`stonework.blood`): whole slabs that turn the corner, fine joints, small uneven bevels ("not that rough", "just not as perfect as the castle"). Arches stay round and stand out of the wall; squared off to fill the opening they looked awful. A perfectly even well coping was "a bit too clean": its slabs now differ |
| Armory, mint | Unused space; armour a blob | Larger houses, props at the edges, a modelled suit of armour |
| Headquarters | Towers placed oddly, "too far from reality" | A spired ashlar castle. The two-tower alternative was retired after the all-around comparison. The castle was first a tidy square with four equal turrets; it read better made irregular and tall (its own height limit, 3.2 × the half footprint) |
| Mint | The press was tiny and hidden in the portico | A big bronze fly press out in front of the portico with a swinging ball arm (animated), the coin sign beside it, not behind it |
| Farm | Green roof; didn't read as a farm | Thatch (a roof colour no other building has), a board barn with open wagon doors, a cart of sheaves, stooks, a bale stack; a smooth haystack read as an egg, then striped courses as a beehive, so bales replaced it |
| All buildings (walk) | "Buildings need to be modelled from all sides"; the mill looked unfinished in first person | Back windows and doors on every building, emblems on both sides of signs, towers coursed all round; a walk-only kit mill with a hipped roof and a bearing for the map's rotor; stone footings on slopes |
