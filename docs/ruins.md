# Ruins

Every region except the headquarters region (`RegionKind::Seat`) has one landmark ruin. A ruin was built by
someone before the settlers. It stands above the tree line, so in first person you can steer by it from
neighbouring regions. It takes its region's root as its name ("the Tower of Randoja"). Find a ruin on
foot and the settlers can [restore it in three stages](#restoration). The first stage opens a portal.

## Files

All images are in [`concepts/ruins/`](concepts/ruins/). Each ruin has the [six-view set](imagegen.md#what-a-set-contains) named `<ruin>-<view>.png` (`front`, `back`, `turnaround`, `plan`, `noeffects`, `distance`), plus optional extra views such as `-right` (an elevation) and `-vapour*` (effect studies). The three most-used views:

| View | What it is | Use it for |
|---|---|---|
| `front` | The **approved concept painting**, from the game's overhead camera. | The target the model is checked against (identity, shapes, colours). |
| `back` | A generated painting of the side hidden from the overhead camera. | The sides you only see in first person. If it's missing, the modeller designs that side to match the front. |
| `distance` | A first-person concept view from a few regions away. | Checking the silhouette and glow read above the trees. |

These are concept paintings, not screenshots of the game. Drafts and rejected variants are not kept in the repo.

**Where front and back disagree, the front wins.** The back views were generated separately and drift in places:
- **Watchtower:** the back adds slit windows on the rear faces, which is fine. It also shows a second cyan seam
  by the rear corner, so the tower glows by two opposite corners: front and rear. The back paints that seam on the
  corner itself; the user had it set in from the corner like the front one (2026-12-02).
- **Harbour light.** Use the [front](concepts/ruins/lakeshore-harbour-light-front.png) for silhouette and quay,
  [no-effects](concepts/ruins/lakeshore-harbour-light-noeffects.png) for the stone and
  [vapour](concepts/ruins/lakeshore-harbour-light-vapour.png) for the plume. The
  [right elevation](concepts/ruins/lakeshore-harbour-light-right.png) governs the profile.
  Use the back only for the sandy bank, rocks and bushes. Keep the water on the front painting’s side.
  The [modelling sheet](#harbour-light-modelling-sheet) records which views to exclude.
- **Shrine.** The [approved 3D plan](#shrine-modelling-sheet) governs the gate and courtyard.
  Use the front painting for the stone, vegetation and vapour, and the back for the rear roots.
- **Stone ring:** the back gets the count and the floating wrong. Use the front's six visible uprights and two
  fallen stones. The capstones clearly float above them. Use the back for spacing and bushes only.

## Shared look

- **Built by someone else:** monolithic, seamless, slightly too tall or too precise next to the settlers' houses.
- **One impossible touch per ruin,** kept restrained (a floating fragment, floating capstones, a sealed perfect circle).
- **One cool accent colour per ruin,** as a glowing seam or crystal, and as vapour swirling up from it into the sky.
  It's small against the warm scene, and it is what you
  spot from far away. A map's second ruin of a kind takes that kind's second accent, so no two landmarks look alike:

  | Kind | First | Second |
  |---|---|---|
  | Watchtower | cyan | spring green |
  | Harbour light | amber | ice blue |
  | Shrine | violet | rose |
  | Stone ring | crimson | emerald |

  Only the glowing faces, halos, vapour and light change; the stone stays the same. A third repeat goes back to the first accent.
- **Vapour, not a flat halo.** The glow is vapour or fume: it gathers round its source, then swirls up into the sky
  in a twisting column, paler and thinner as it climbs, until it fades out. No dark rims or plates round the stone.
  The vapour concepts repaint the approved fronts with it (the tower has no vapour; its seams are its accent):

  | Stone ring | Harbour light | Shrine |
  |---|---|---|
  | ![Stone ring vapour](concepts/ruins/meadow-stone-ring-vapour.png) | ![Harbour light vapour](concepts/ruins/lakeshore-harbour-light-vapour.png) | ![Shrine vapour](concepts/ruins/woodland-shrine-vapour.png) |

  [The vapour's motion on one capstone](concepts/ruins/ruins-vapour-sheet.png) and
  [the stone ring's vapour on the overhead map](concepts/ruins/meadow-stone-ring-vapour-map.png).
- **Otherwise the house style:** chunky bevelled masses, heavy and immovable, leaf-cube vegetation; see
  [live3d-style.md](live3d-style.md) and [painting-to-model.md](painting-to-model.md).
- **On the overhead map, the same models baked to sprites,** at the scale that fits their footprint.

## Highland: the watchtower

| Front | Back | Distance |
|---|---|---|
| ![Watchtower, front](concepts/ruins/highland-watchtower-front.png) | ![Watchtower, back](concepts/ruins/highland-watchtower-back.png) | ![Watchtower from a distance](concepts/ruins/highland-watchtower-distance.png) |

**What to model:**
- **Mass:** a tall tapered square tower on a craggy outcrop, with a low door and two slit windows at the top.
- **Impossible touch:** the broken crown hovers in two pieces above the top.
- **Accent:** bright **cyan** glowing seams running up beside the front corner and the opposite rear corner, set a
  little into the face, not on the edge.

**References:**
- Keep one tall, continuous wall mass under a broken crown, with lookout slits that stay legible in shadow.
  [Hadleigh Castle, English Heritage](https://www.english-heritage.org.uk/siteassets/home/visit/places-to-visit/hadleigh-castle/hadleigh-hero.jpg)
- Seat the masonry directly on a crag and break the wall in broad steps so the loss reads against the sky.
  [Mow Cop folly, Methodist Heritage](https://d1yuutt686hfi0.cloudfront.net/media/images/Mow_Cop_folly_angle_2.2e16d0ba.fill-1200x630.jpg)
- Give dark basalt a weathered brown cast and enough value change to keep cut edges legible.
  [Umm el-Jimal basalt doorway](https://ummeljimal.org/gal/architecture/fixed/a6_f1.jpg)

### Watchtower modelling sheet

**Scale.** The island is 970 px wide at its widest row (y = 1382), which is the footprint's 54 units. That gives
17.9 px per unit and puts the node at (500, 1382).

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Tower to the high deck | about 69 | 3.6× | about 3.5× |
| Crown parapet | 73.5 | | |
| Floating slab and chip at rest | 86.3 (slab top), 91.2 (chip top) | | |

At this height it stands far above the woods round it, as the distance painting has it.

**Plan.** Looking down on the tower, +x runs right and +y runs up. The front painting looks in from the upper right.

```
                                  +y
           high crags       low rocks in the grass       front view
                 +----------------------------+              ↙
                 | low ledge             seam *
                 |   slab and chip above      |
         crags   |        broken deck         | door → path
                 |                            |
                 |                  high deck C
                 * rear seam                  C     high crags
                 +--------CCCCCCCCCCCCCCCCCCCCC
                              −y
```

The two banks with the highest shoulders lie at −x +y and +x −y. The surviving parapet blocks (C) turn the +x −y corner.

**Parts**

| Part | Size (units) | Height z |
|---|---|---|
| Base course | 20.8 square at the foot and 20.6 at the head. The shoulder projects 0.65 past the shaft and catches grass. Shallow scars cut into the +x and +y faces, with a lip and a sloping return that die out below the crags | −9 to 26 |
| Shaft | 19.3 square, tapering to 18.8. The tower is centred at (+0.45, −0.45). Uneven faces meet at chipped corners, with a shallow scoop under the lit window. The upper stone stands back by up to 0.83 along a break, above a narrow undercut and a worn lower lip. One break climbs the shaded +y face. On the back, another climbs the −x face to its seam. A third steps down the −y face, turns the left corner and runs into the plinth on +x | 26–53 |
| Window block | 19.7 square at its foot and 19.8 at the head. A bevel joins the uneven top of the shaft to the overhang, 0.45 on each side. About 2 of plain stone stand above the slits | 54.2–61.5 |
| Slit window, one per face | 8.6 wide and 2.7 high at the throat. Centred in the ±y faces, 2.65 off centre on ±x away from the seam. A sill 1.0 high and jambs 0.62 wide roll back 0.8–1.15 around clipped corners, then continue another 1.8 into shadow | 56.6–59.3 |
| Crown parapet | Seven crisp, stepped blocks about 2.7–3.5 deep, nearly level, with small chipped inner corners. A corner block joins four on −y to two on +x, and the run steps down toward the break on the right. The beds sit just inside the fascia, and an inset return closes each joint when seen from below | nominal tops 72.33 at the corner, then 72.92, 72.55, 72.0 and 70.95 along −y, and 71.78 and 70.9 along +x |
| Crown deck | Eight tilted stones. Joints bend as they cross the deck. A drop exposes a chipped rim up to 1.65 wide. The outer wall reaches the lookout while the internal faces stop just below the next stone. The intact half breaks into two planes with a lower corner at either end. Across the break, the two halves of the next course tip in opposite directions, then step down to a shelf and a −x +y ledge, so the right shoulder breaks about a third of the crown's height (the user's pick of three depths, 2026-12-04). Cushions of olive moss fill the break's joints, each trimmed to its stone's flat lid inside the bevel, none at the parapet's foot (its shade there read as holes), with bare stone where the vein cuts back into the rim. Grass takes root in the troughs | high deck 69.0 and 68.5, corners 67.5 and 67.7, broken planes 67.2 and 67.55, shelf 66.35, ledge 65.05 |
| Door | Cut into +x, 2 towards the front corner. The throat is 3.8 wide and 10.7 high. The jambs are 1.66 wide and the chipped head 1.96 high, each with a broad dressed basalt face just proud of the wall. The earth passes between the jambs and continues 3.2 behind the throat to the shaded back | path 0.11 above local ground, lintel at 10.78 |
| Front seam | Cut into the +x face, 4.2 in from the lookout’s front corner. The two long edges follow a common rake past the overhang. Both banks slope down to the mineral. The far bank is broader so its shadow survives foreshortening. A slanted cut meets the dark cleft below. | Crystal about 35.2–64.9, cleft from 26 |
| Rear seam | Cut into the −x face, 4.2 in from the opposite corner. The stone closes round the tip under the lower broken roof edge. | Crystal about 35.2–63.6 |
| Floating slab | About 18 × 9 along −x +y, tipped about 10°. A ridge crosses the broad top planes. A transverse fracture offsets the two sides, with a few tufts in the joint. The sides break again below the bevel. Two long underside planes meet at a short heel under the thicker end | pivot (−0.25, 4.6, 83.95), stone 75.5–86.3 at rest |
| Floating chip | About 5 × 2.7, with a shallow feathered edge and a thick sheared end. It floats above the shoulder of the larger slab | pivot (−3.47, 8.38, 90.3), stone 88.3–91.2 at rest |
| Rocks | Two banks bedded into the wall. Each high shoulder tilts across a ridge and drops towards the exposed flank. Sloping shelves break up the sides. Uneven chamfers cut deeper at some corners. Smaller blocks fit against their toes, with stones strewn in the grass. The stones by the door share the others' tone | 20 rocks sunk about 2, the two tallest about 18, inner rear crags about 9, rear toe 4.9, other toe stones 1.8–6.0 |
| Bushes and grass | Eight olive leaf-cube clumps, radii 3.3–4.5, grow between rocks and on the shoulders behind each flank. Folded ochre-olive blades (their own highland grass grain, the user's pick; also on the floating slab) grow along the path and into the jambs, with pockets on the shelves and in joints on the tower | bushes rooted on the ground or at z 3.9–14.1 |
| Path | Packed warm earth and gravel, about 3.8 wide at the door, widening steadily as it runs out to the edge of the disc. Earth and turf share a surface, with a ragged verge picked out by grit and grass | ground level |

**Colours** sampled from the painting:

| Surface | RGB |
|---|---|
| Lit stone (+x face) | 119, 93, 76 (basalt set to 117, 101, 91) |
| Shaded stone (+y face) | 69, 61, 56 |
| Crags, lit | 105, 86, 74 |
| Top, with moss | 134, 107, 60 |
| Bushes | 154, 134, 17 |
| Path | 210, 150, 95 |
| Seam core | 12, 225, 224 |

The walk and the map bake light the tower's basalt and gravel with warm sun, cool sky and light reflected into the hollows. The stone breaks into broad flakes split across the grain. Most have weathered flush, with a scuffed interior and uneven colour to the edge; a few edges keep a hairline crack or a pale fresh chip. Shading turns gently across the broad shaft faces and stays sharp at bevels, pockets and fracture ledges. On chipped faces, the distance to the edge sets the width of the worn highlight. The vein's banks have their own shaded grain. The path has a finer, softer grain. The walk draws brown ink around the basalt at 48% of its usual width so the narrow worn lips remain visible.

**Effects:**
- Both crystal seams use the emissive rune grain on the bed of their cut, with a brighter core and dark outer facets. Small, faint cyan halos along the bed spill a little light onto the stone beside it. No mist.
- The slab bobs ±0.7 units over 7 s and turns 0.03 rad/s.
- The chip bobs ±0.5 units over 5.3 s and turns −0.08 rad/s.

### Applying the stone ring and shrine passes to the watchtower

- **Break the shoulder in planes.** [Improve Stone Ring Ruin Fidelity](t3-thread://v2/d72982db-2c06-4032-b77c-c8b5de647273/fc689533-25fb-4a81-9ff5-3b357c0b42f6)
  (`72cb5ca`) used unequal ridges and chipped bevels on its capstones. On the tower’s eight inner crags,
  keep a broad bed against the wall and drop the outer part more steeply across an oblique ridge.
  Vary the width and depth of the chamfer around the rim. Keep a ledge below it, with enough stone
  between the ledge and the chamfer even at the low end. The twelve outer rocks taper faster and
  have wider corner cuts. The twenty centres and nominal heights stay fixed. Keep the same warm
  basalt as the tower. A cooler grey trial made the foot look like a different material in every view.
- **Root the verge in the hillside.** [Improve Shrine Ruin Fidelity](t3-thread://v2/d72982db-2c06-4032-b77c-c8b5de647273/9eddc9b0-d5e2-492d-9c96-fecd958db33d)
  (`59d7df9`) samples terrain in the model’s frame. At the tower, a flat disc buried the path uphill and
  left a visible lip downhill. Sample both rises and dips for the gravel, ground tufts, low shrubs and
  loose scree. Keep the main rocks, shelf tufts and masonry fixed. The path and turf share one mesh.
  Fade the gravel into grass over the last five units and sink the outer row just below the ground.
  The map and lineup use a flat height sample.
- **Group the foliage.** Use the ring’s matte leaf lighting to carry warm yellow light down the sides
  of the olive clumps. Plant the tower’s folded blades in short banks that taper at both ends.
  Leave gaps across the path and put the higher tufts on the actual chipped shoulders.
- **Check the cuts separately.** The tower has no vapour. Each seam clips the wall triangles into
  strips. The banks follow straight guides while the recessed centre retains relief from the underlying
  facets. A continuous pale highlight on the near lip read as a raised rod from below. Set both lips
  just inside the guide, shade both returns toward the bed and widen the foreshortened return.
  Vary the direction and brightness of the crystal facets without moving the banks. Between the slanted ends,
  the two bed edges sit 0.47 and 0.42 behind the guide. The centre varies from about 0.16 to 0.57.
  Check both ends of each cut and the crossing under the window. Keep the round 8 slab and chip.
- **Check the glow on the map.** The walk depth-tests the halos against the wall. The map draws them
  over a flat sprite, so the far seam used to show through the lookout as a second row of cyan dots.
  For the tower only, test each seam’s rotated face normal against the map view and keep the near
  halos. Both cuts and both rows of lights remain in the walk.

The chamfered shoulders give up a little front silhouette overlap with the painting (0.880 to 0.872
in the 1440 × 1280 lineup). Compare the front with the door and flank in the walk, where the old
squared ledges and floating ground were most visible. The blind reviewer preferred this warm version
to the original for the recessed cuts, grounded foot and clean map. It scored 3/5 for shipping polish,
below the required 4. The later grey trial lost to the original and was dropped.

In the [next pass](concepts/ruins/highland-watchtower-lineup.png), the mineral bed breaks into fifteen
short, oblique crystal flakes with a darker rim and brighter centre, and wider, softer halos spill cyan
light onto both banks of each cut while stopping short of the top notch. The tallest rear crags step back
in two planes toward the back corner so the perched bush reads cleanly, and the plinth’s closed top cap
takes a softer shade so the ledge blends better in fog without opening the corner ink hull. Check the
[walk view](concepts/ruins/highland-watchtower-walk.png), the
[vein close-ups](concepts/ruins/highland-watchtower-veins.png), the
[plinth and rear crags](concepts/ruins/highland-watchtower-base.png), and the
[seven-second walk clip](concepts/ruins/highland-watchtower-walk.mp4).

**Review on seed 7.** Use `--seed 7 --size 1440x1280 --walk-lineup target/tower-review --ruins watchtower`
for the full island. In the walk, start with `--demo --seed 7 --walk --look-at 56,44` and add a view below.
Use `--demo --seed 7 --look-at 56,44 --zoom 2.8` for the baked sprite.

| View | Extra arguments |
|---|---|
| Door and uphill path | `--circle -24,2.4 --look-up 7` |
| Downhill edge | `--circle 16,2.3 --look-up 8` |
| Front and rear channels | `--circle -15,2 --look-up 56` and `--circle 166,2.1 --look-up 53` |
| Looking up on approach | `--circle 0,3.55 --look-up 35` |
| Distance | `--circle -25,9 --look-up 12` |

## Lakeshore: the harbour light

| Front | Right | Back | Distance |
|---|---|---|---|
| ![Harbour light, front](concepts/ruins/lakeshore-harbour-light-front.png) | ![Harbour light, right](concepts/ruins/lakeshore-harbour-light-right.png) | ![Harbour light, back](concepts/ruins/lakeshore-harbour-light-back.png) | ![Harbour light from a distance](concepts/ruins/lakeshore-harbour-light-distance.png) |

**What to model:**
- **Mass:** two tapered pillars with copper-red bands, joined under a broken stone ring.
- **Setting:** a stone quay half in the water, paired wooden jetty posts, a sandy bank behind.
- **Impossible touch:** a faceted crystal floats inside the ring.
- **Accent:** a dark **orange** crystal with a small **amber** glow, and amber fume rising from it out through the
  ring's break into the sky.
- **Placement:** it stands on the shoreline, half in the water.

**References:**
- A battered stone shaft with broad masonry courses and a darker base.
  [Dover Roman Pharos, British Listed Buildings](https://s3.britishlistedbuildings.co.uk/lbimg/101/258/537/101258537-5762-800.jpg)
- Paired jetty piles at irregular surviving heights, with gaps where the deck has gone.
  [Swanage Old Pier, Swanage Pier Trust](https://www.swanagepiertrust.com/userfiles/images/landingpage/About-Us/digtal_tour_old-pier-2004440.jpg)
- A large opening in the beacon's head keeps the silhouette readable when the lower structure disappears.
  [Portara of Naxos, Manfred Werner](https://commons.wikimedia.org/wiki/File:Naxos_%CE%9D%CE%AC%CE%BE%CE%BF%CF%82_Chora_2020-08-20_33_Portara_%CE%A0%CE%BF%CF%81%CF%84%CE%AC%CF%81%CE%B1.jpg)

### Harbour light modelling sheet

**Approved geometry (2026-12-13).** Keep the crown upright in one plane through both pier centres.
Use the [right elevation](concepts/ruins/lakeshore-harbour-light-right.png), cropped from the valid
`RIGHT` panel, to check how the broken stub sits in front of the far arm. The mirrored sides of
`lakeshore-harbour-light-turnaround.png` omit the break. The `PLAN` panel of
`lakeshore-harbour-light-plan.png` shows the wrong orientation. Exclude both from modelling and review.
A top render can check alignment with the piers. There is no approved top painting to score it against.

**Scale.** The island spans 1115 px across the footprint’s 54 units. This gives 20.65 px per unit
(14.1 in the lineup’s 800 px panel) and puts the node a little in front of the pillars’ feet.
Measured against the island in the front painting, the light stands about 53 units tall.

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Pillars to their heads | 31.6 | 1.6× | about 1.5× |
| Ring top | 53.2 | 2.7× | about 2.5× |
| Crystal | centre at z 42.5, bobbing ±0.5 | | |

**Plan** (top-down, roughly to scale; +x right, +y up; the painting's camera looks down from the top
right, so the water is at the painting's front left):

```
                              +y
   . . . . . . . . . . . . . . . . . . . . . . . . .
   .        tufts    sand, pebbles      Q           .   camera
   .  boulders    sand                  Q           .     ↗
   . boulders             P2            Q    J2     .
   .  bush             ring             Q   water   .
   .   bush                 P1          Q           .
   .               bush                 Q    J1     .
   .                    bush  QQQQQQQQQQQ           .
   .                          water                 .
   . . . . . . . . . . . . . . . . . . . . . . . . .
                              -y
```

- `P1`, `P2`: the two pillars, the pair along the −45° diagonal with the cleft between them, facing the camera
  (+x +y). The ring stands over them.
- `Q`: the quay, an L. Its long arm runs along the water at the painting's front left (x 6.7–13.5, y −22.5 to
  18, ending where the sand does); its short arm, which has lost its upper course, runs back along the water
  at the painting's left, behind the posts (y −22.5 to −15.7, x −2 to 6.7), past the left pillar's foot.
- `J1`, `J2`: the two pairs of jetty posts.

**Parts** (the pair frame: +x along the pair towards the painting's left, +y towards the camera; the pair stands
0.85 to the left of the node and 5 behind it). The big faces are cut into cells about 1.6 across, so the sky
tracing doesn't smudge them:

| Part | Size (units) | Height z |
|---|---|---|
| Pillar feet | The shaft stones run down into the sand, with the centre split open to the ground. Seven irregular, tilted footing blocks sit around each foot; the joint above them sits at a different height on each side. | At ground level |
| Pillar shafts | Each pier tapers from 10.84 wide and 15.1 deep at the foot to 5.8 wide and 7 deep at the collar. An uneven joint divides the courses. | above the foot to 27 |
| Cleft | Open between the piers, about 2.1 wide at the foot and 1.4 at the collar. A patch of water shows at the bottom. | |
| Copper bands | A separate bevelled collar on each pillar, tipped up towards its outer edge. | 27–29.35 |
| Heads | Two projecting capitals support the shoulders and central lintel. | 29.3–31.5 |
| Keystone | A bevelled wedge, 4 wide at its broadest, with a narrower pendant hanging below the bands. | 24.4–31.45 |
| Ring | Seven bevelled radial stones. The inner ellipse has radii 7.35 and 7.7 about z 41.8, the outer 12.45 and 11.95 about z 41.1. Both centres sit 0.4 towards the painting’s right. Each stone straddles the same plane. The free end has a slanting cut and a broader bevel that fades into the full section over 12°. | top about 53.2 |
| Broken stub | Three overlapping chipped ledges bedded into the short arm. The high point sits behind the near ledge in the right elevation. The cut is at 20.4°, the top terminal at 73°, measured up from the painting’s right. | about 43–47 |
| Quay | Two staggered courses of bevelled blocks, 6.8 deep. The upper course steps back from the mossy lower one. | −6 to 2.6 and 1.9 to 5.2 |
| Jetty posts | Two pairs of split driftwood posts, 2.5 across and 3.2 apart, with different heights and top cuts. Each post has a riveted dark iron band; a short iron bar joins each pair. Moss and ripples sit at the waterline. | tops about 7–10 |
| Landward side | Scalloped sand and pebbles. Nineteen sandstone rocks in four clusters, six around the rear bush. The tops slope away from an oblique ridge into uneven chamfers. Seven short banks of folded sea grass taper into open sand, with separate tufts by the feet and quay. | |
| Bushes | Two olive bushes behind the piers (r 5.6 and 5.0), each built from four overlapping crowns of leaf cubes | about 6–10 tall |

The painting stands its island well above the water, so the quay drops two courses to it. In the game the
water lies just under the shore, so the quay stands up out of it as a wall instead, its top level with the
pillars' feet.

**Colours** sampled from the painting:

| Surface | RGB |
|---|---|
| Lit stone | 245, 189, 138 |
| Stone, turned from the sun | 207, 158, 113 |
| Ring top | 251, 198, 154 |
| Copper band | 148, 102, 64 lit, 126, 65, 40 in shade |
| Sand | 239, 179, 117 |
| Bushes | 193, 164, 36 lit, 105, 102, 26 in shade |
| Water | 137, 177, 176 |
| Posts and straps | 163, 102, 58 |
| Crystal | 113, 41, 1 |
| Glow | 239, 159, 53 |

The model's base colours: sandstone 214, 182, 148; old copper 150, 86, 62 (stone-grained, not shiny); shore
leaves 64, 76, 14 to 186, 182, 46; sand clay at 0.92.

**Crystal.** The 32 facets have dark rims and brighter centres. A stable hash picks out a few hot
facets. The glints move with the turning stone. The ice-blue repeat uses a shallower range of
shadows so the dark edges do not join into a mesh. The halo follows the crystal’s bob on both
cameras. In the walk its distance boost starts four steps away and reaches full strength at eight.
The near arm still hides the crystal when seen directly along the pier axis.

#### Applying the continuous curl to the harbour light

The [stone ring and shrine pass](#applying-the-stone-ring-pass-to-the-shrine) showed why thinning a narrow
plume on the map breaks the tip into beads. The crystal has a soft fold and a finer, lighter edge. Walk and map keep all 300 samples along the two strands. The map halves their individual alpha
before adjusting for the background. Only an optional surrounding cloud loses samples. The crystal’s
`wrap` is zero. Both cameras draw the same soft brush, with opacity falling as `(1 − r²)²` from centre to edge.

Keep the two strands subtle. They start on opposite sides of the gem, slightly below its centre,
and ease into the rising curl over the first 22% of their life. A narrower brush and lower opacity
(0.105 per sample before fading) let sky show through the bend. The amber fold stays golden and
the repeat keeps its ice-blue tint. Both taper and lighten as they rise. The crystal needs an early bend to clear
the top stone, so its horizontal drift uses `1 − (1 − u)^curl`. At the current settings it travels 7.4
units towards the break while climbing 19 units over nine seconds. The source bobs with the crystal.
Its direction stays aligned with the opening as the gem turns. The walk depth-tests the plume against
the stone. The map draws a soft halo behind the gem sprite so the amber facets remain legible at 2×.

A second wave travels up the two strands in opposite phases. Each strand narrows, brightens and
moves sideways as the wave passes. Its influence falls to zero at the source and tip. The
`harbour-light.vapour.flow` knob sets the speed (3.1 radians per second). Set it to zero to
isolate the slow sway.

**Pier shading.** Both sides of the cleft catch warm light at the mouths. The stone and water
darken toward the middle, measured against the taper of the shafts. The gap stays open, so a
head-on camera can still see the background. Each long corner chamfer takes its lighting angle
from the full course. This keeps changes in its width from creating bright patches at the foot.
The joint bevels keep their own normals.

**Shore.** In the walk, sample the terrain in the quay’s rotated frame. The sand follows it with
0.09 units of clearance and turns down at the turf. Root the tufts, pebbles, bushes and rocks
on that same slope. Keep the piers, quay and posts level. The map and lineup keep a flat shore.

**Waterline.** Each lower block has a broken crest close to the wall and a second set of scallops
bowing towards the posts. The same tapered stroke runs around the post feet, grading from pale foam
to teal. The walk samples lake height at each segment’s midpoint in world space, skips dry segments
and places the stroke 0.12 above the surface. The map and lineup use a flat water datum.
Reflected light lifts the walk’s shadows near the sand and water, fading out by z 7.

**Check in play.** With `--demo --seed 7`, compare `--walk --look-at 26,11 --circle -45,3.2 --look-up 33`
against `--look-at 26,11 --zoom 2`. Watch the [seven-second walk clip](concepts/ruins/harbour-light-walk.mp4)
for breaks as the two strands cross. Check the lake silhouette with `--walk --look-at 26,17 --look-up 12`
and the ice-blue repeat with `--walk --look-at 55,5 --look-up 28`. For the landward bank use
`--walk --look-at 26,11 --circle -5,2.6 --look-up 6`. Turn to `--circle -35,3.2 --look-up 12` at
the same node to check light inside the cleft. The close view is also in the tuning page.

The [daylight comparison](concepts/ruins/harbour-light-sunlight.mp4) shows the original
harbour on the left and moving sunlight on the right. Follow the crescent across the grass,
then look at the [mooring posts and quay](concepts/ruins/harbour-sun-quay.jpg) as the
sun drops. The crystal stays luminous. The bushes transmit a quarter of direct sunlight.
The [walking view](concepts/ruins/harbour-sun-walk.jpg) uses `--circle -45,4.6 --look-up 23`.

In the [next pass](concepts/ruins/harbour-light-lineup.png), the curved crown blocks share smooth
normals along each arc and skip per-facet noise so the ring stays free of horizontal striping while
keeping the straight planar ellipse over the piers ([sides](concepts/ruins/harbour-light-sides.png)).
The inner pier stone sits prouder deep inside the cleft to seal oblique sky slivers while leaving a
clean head-on gap, and the landward sand bank rounds smoothly into the short quay without a protruding
corner shard. Check the [gameplay views](concepts/ruins/harbour-light-gameplay.png), the
[amber and ice-blue close-ups](concepts/ruins/harbour-light-close.png), and the
[seven-second walk clip](concepts/ruins/harbour-light-walk.mp4).

## Woodland: the shrine

| Front | Back | Distance |
|---|---|---|
| ![Shrine, front](concepts/ruins/woodland-shrine-front.png) | ![Shrine, back](concepts/ruins/woodland-shrine-back.png) | ![Shrine from a distance](concepts/ruins/woodland-shrine-distance.png) |

**What to model:**
- **Mass:** a split pointed arch over a sealed round stone door, with a low broken wall ring behind it.
- **Vegetation.** Group folded ivy leaves along climbing stems. Let the roots show between clusters.
- **Impossible touch:** the roots grow around the door but never on it.
- **Accent:** **violet** vapour rising from the door's seam up through the arch, plus thin violet marks on the door rim.

**References:**
- Ivy gathers at the foot and climbs one edge in clumps, leaving the tall opening and pale gable legible.
  [St Mary's, Tintern, Roy Parkhouse on Geograph](https://www.geograph.org.uk/photo/204622)
- A high surviving wall with an opening to the sky and a low return showing how much of the chapel is gone.
  [St Anthony's Chapel, Kim Traynor on Geograph](https://www.geograph.org.uk/photo/2809940)
- A precisely shaped opening or seal inside one massive slab, with its thickness visible at the edge.
  [Ħaġar Qim stone opening](https://dtmflier.com/mlt-51.html)

### Shrine modelling sheet

**Approved geometry (2026-12-12).** The user confirmed the centred entrance and circular
courtyard. Use the [overhead model view](concepts/ruins-shrine-top.png) as the reference for
alignment. Keep the gate square to the courtyard diameter and the wall at a constant radius.
The painting's perspective hides more of the wall on one side. Preserve the plan even when
that changes how much wall the game camera shows behind each shoulder.

**Scale.** The painting's widest row is 1104 px across, corresponding to 54 walk units in the lineup
(20.44 px per unit, or 13.2 in the lineup's 800 px panel). This art calibration is independent of the
larger footprint reserved in play. That row is the top of the wall ring's right end, about 4 above the
ground. The grass island's own middle is 0.77 of the way down the painting, one reference radius from
its front edge. The lineup anchors the shrine's node there, as it anchors the stone ring at its plinth.
Anchoring at the widest row would put the slab 13 in front of the node and the front boulders off the
reference island.

The original plan sketch gave the apex a height of 30. The front painting suggests about 50
against the island width. The approved model uses 48.8.

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Door top | 23.3 | 1.2× | about 1× |
| Lancet | 24.9–44.4 | | |
| Apex | 48.8 | 2.5× | about 2.5× |
| Wall ring | 1–4 courses of 1.84 | under two fifths of a house | |

**Plan.** The diagram shows the slab frame from above, with +y towards the camera.
The model turns this frame by −45° into place.

```
                       −y (back)
                     W  W  W  W  W
               W           │           W
           W               │               W
         W                 │                 W
        W      yard        C                  W
         W                 │                 W
           W               │               W
       R4 R3  W   [========S========]   W F1  F2
        R1           jamb  │  jamb       F3
            R2           path           B1
              B5    B4     │     B2
                    B3     │
                      +y (front)
   −x (viewer’s right)           +x (viewer’s left)
```

- `C` is the courtyard centre. The vertical line marks the diameter through the passage.
- `S` is the slab, 16.8 across from x −3.9 to 12.9. Its front stands at y −1. Its back slopes
  towards it as it rises, with depth 13 − 0.16z before the ridge narrows.
- `F` marks the ivy-covered blocks, `R` the broken stack and `B` the fallen boulders.
- `W` is the sandstone wall. Its centre is (4.2, −19.4) in the slab frame.

**Front alignment.** Check the [overhead view](#screenshots) first. The painting shows more
courtyard on the right because of the viewpoint. In plan the gate cuts straight across the circle.
The line from the centre of the yard through the middle of the passage meets the façade at 90°.
The wall centreline intersects the front plane at y −1, 16.18 units either side of the passage centre.
The blocks follow the tangent of the same circle all the way around. The broken courses, shoulders,
ivy and roots keep their individual shapes. A low run opposite the gate leaves the lancet clear.

The passage edges are at x −0.9 and 9.3. Their midpoint, x 4.2, sets the disc, lancet, peak, path
through the gate and courtyard diameter. The landmark node is at (4.2, 0) in the slab frame.
Subtract that origin before the shared −45° turn for the mesh, effects, ground samples, path and
collision circles. Entering the walk on the shrine node places the camera on that diameter when
the approach is clear.

| Part | Size in the slab frame | Height z |
|---|---|---|
| Jambs and lintel | Recessed posts with separate, flared bearing blocks. Two chips break the lower edge between them. | 7.6 clearance in the middle for a 4.5-unit settler |
| Door | Sealed stone disc of radius 6.9, with a dark groove on both faces and four violet ticks on the front | 9.5–23.3, middle 16.4 |
| Lancet | A real opening up to 7.6 wide, with a sloping reveal on both faces | 24.9–44.4 |
| Gable | Ivy climbs the left slope. The right edge steps down from the peak. | 48.8 at the peak |
| Wall ring | Radius 24.5, running from 48.68° round the back to −228.68°. The height profile has 40 intervals. Staggered blocks average about 3.7 long and 2.9 deep. | Up to about 7.3 on either side of the low rear run |

**Colours** (sampled from the painting):

| Part | Painted |
|---|---|
| Slab, lit | 168, 119, 80 |
| Slab, in shadow | 108, 80, 51 |
| Door disc | 101, 74, 57 |
| Wall | pale sandstone |
| Grass | 174, 137, 43, warm olive |

The base colours before weathering and lighting are brownstone (156, 125, 94) and sandstone (214, 182, 148).
The disc sits darker than the slab. The thin violet ticks use the emissive `Rune` grain.

**Ivy.** On the climbing vine and the small tree at the right, each spray has five broad leaves.
Each leaf folds along a central ridge, with its tip and edges turned down. The blades use the ring’s
matte lighting with a neutral UV so the shader leaves the outline to the mesh. Dark olive sprays fill
gaps under the sunlit tips. Thin shoots trail across the rock, leaving stretches of wood and the
edge of the disc exposed.

Check the [front and sides](#screenshots) and the close view at
`--demo --seed 7 --walk --look-at 36,55 --circle 0,1.9 --look-up 13`.
From the path the leaves should form loose, connected groups. At the gate look for the folds, the
breaks between the leaves and the thin stems where the vine crosses bare stone.

**Moss.** Low olive cushions grow along the coping stones, in the joints and at the foot of the
wall. The top patches follow the spans and slopes of the laid blocks. Smaller lobes break up the
edges, with the darkest green where each patch meets the stone. The same shapes soften the feet
of the rocks and the grass edge. The climbing ivy has its own seed so edits to the moss leave it
in place.

For a close check use `--demo --seed 7 --walk --look-at 36,55 --circle 180,3.2 --look-up 0`.
Use `--circle 150,3.05` to see the joints in profile and `--circle 220,2.85` for the coping.
Look for low, uneven edges and contact with the stone at each step down the wall.

### Applying the stone ring pass to the shrine

[Improve Stone Ring Ruin Fidelity](t3-thread://v2/d72982db-2c06-4032-b77c-c8b5de647273/fc689533-25fb-4a81-9ff5-3b357c0b42f6)
and commit `72cb5ca` supplied the vapour and ground techniques. The shrine’s old cloud spread across
the disc, left a gap in the arch and all but disappeared above the peak at play zoom.

- **Keep the curl continuous.** The ring uses overlapping soft dots with a darker fold and a paler edge.
  Keep the samples close together along the rising curve. Scatter them at the source, then draw them
  together and taper the radius. Reducing the sample count breaks a narrow tip into beads.
- **Fit the source.** The ring’s clouds turn with the floating stones. On the shrine, groups of four
  dots leave the upper 127° of the seal. Each group spreads into a soft billow and takes 29 seconds
  to rise 35 units. The cloud drifts back through the opening, leaving sky on either side, and fades
  above the ridge. The rim glow has its own 50 dots in the walk.
- **Check both cameras.** Walk depth hides the curl behind the stone. The flat map fades it out between
  the lancet top and peak. Both views keep all 400 rising samples. The map halves their initial opacity,
  restores contrast as they rise over grass and uses 25 rim dots. Check the fully baked sprite at 2×.
- **Anchor the vegetation.** Use the ring’s matte leaf lighting and golden tufts in irregular banks at rock
  feet, with gaps along the approach. The yard fades from olive (170, 150, 66) to green (122, 150, 62)
  over three units. In the walk, rising ground lifts the grass and low root tips. The stone stays fixed.
  One graded strip carries the worn path across the terrain, avoiding overlapping surfaces on slopes.

**Review on seed 7.** [Build the game](../README.md#getting-started-on-linux), then run
`target/release/roadfolk --seed 7 --size 1600x1000 --walk-lineup target/shrine-review --ruins shrine`.
For the front use `--demo --seed 7 --walk --look-at 36,55 --circle 0,3.8 --look-up 16`, then
`--circle 0,5 --look-up 13` for distance. For the map use `--demo --seed 7 --look-at 36,55 --zoom 2`.

**How to read the overlay.** At 20.44 px per unit the approved geometry scored 0.774 silhouette
intersection over union against the painting. The old offset gate and squeezed wall scored 0.815.
These numbers measure overlap in one projection. Use the overlay to locate visible differences
and the overhead view to judge alignment. The tests in
[live3d_tests.blood](../pkg/live3d/live3d_tests.blood) hold the gate's direction and the finished mesh:
`blood test pkg/live3d -k Shrine -k landmark`.

The blind still comparison favoured the revised curl, scoring effects 2→3 and distance readability
and overall polish 3→4 out of 5. That review preceded the final centring, darker curl and new ivy.

In the [next pass](concepts/ruins/woodland-shrine-pass-lineup.png), the front arch has bevelled
wedge stones and the right shoulder steps out in ledges. The brownstone has patches of pale grain
and small pits. Three dark splits taper into the seal, each with a lighter edge. Check the
[walk view](concepts/ruins/woodland-shrine-pass-walk.png) for the main splits and the
[close view](concepts/ruins/woodland-shrine-pass-close.png) for the branches. Watch the
[cloud in motion](concepts/ruins/woodland-shrine-pass-rim.mp4) where it passes behind the ridge.

The [Bloodshot shoulder](../pkg/live3d/shrine_carving.blood) uses two fitted stones to form a
recessed break below the chipped crown. Check the right edge of the opening from an angle
to see the two lips catch the sun at different heights. The forked root wraps over the
terrace below and disappears when the path is cleared. The break stays visible after repair.

### Woodland sunlight

The [six-second daylight comparison](concepts/ruins/woodland-shrine-sunlight.mp4) holds the
camera still and advances the sun from dawn to dusk. The original walk is on the left.
Watch the ivy on the left pillar and the shadow moving over the approach on the right.
The new walk keeps the game’s stone grain, ink and leaf colours. Stone blocks direct sun,
while an ivy-only shadow lets a quarter through. The cast fades away by five tile steps
from the shrine origin. See the [walk rendering notes](../pkg/walk/API.md#lighting-and-drawing).

The [earlier studio study](concepts/ruins/woodland-shrine-renderers.mp4) compares the original
walk against a separate Bloodshot render. The [film and exporter](../tools/films/shrine/README.md)
can be rerun against a future studio version without adding its renderer to the game.

## Meadow: the stone ring

| Front | Back | Distance |
|---|---|---|
| ![Stone ring, front](concepts/ruins/meadow-stone-ring-front.png) | ![Stone ring, back](concepts/ruins/meadow-stone-ring-back.png) | ![Stone ring from a distance](concepts/ruins/meadow-stone-ring-distance.png) |

**What to model:**
- **Mass:** six craggy standing stones in a ring with yellow lichen marks, two fallen stones, and a low plinth in
  the centre. You can walk inside the ring.
- **Impossible touch:** two capstones float above the uprights.
- **Accent:** **crimson** vapour gathers on the floating capstones and swirls up off them into the sky.

**References:**
- Space the stones irregularly round a grassy centre and vary their heights without losing the circle.
  [Castlerigg, English Heritage](https://www.english-heritage.org.uk/siteassets/home/learn/histories/prehistoric-monuments/castlerigg-feature.jpg)
- The tallest survivors have wide slab faces and different tips, so gaps and silhouettes read from a distance.
  [Stones of Stenness, Orkney.com](https://www.orkney.com/site/assets/files/20328/1b9a2008.jpg)
- Keep each lintel broad enough to look heavy and aligned over its uprights, so a clear gap shows the suspension.
  [Stonehenge trilithon, English Heritage](https://www.english-heritage.org.uk/siteassets/home/visit/places-to-visit/stonehenge/sce-images/sh-trilithon.jpg)

### Stone ring modelling sheet

**Scale.** The footprint is 5 × 5 nodes, 90 units across. The painted island is 1227 px wide, which gives
13.6 px per unit. The island's widest row is the front stones' and the hedge's, well below the ring's middle,
so the lineup puts the node at the plinth's middle instead, 62% of the way down the painting.

The painting looks down more steeply than the map camera, about 40° instead of 30°. A round ring can't match
the painted feet from both sides and from front to back, so the stones go where their painted outlines are,
on a ring 33–40 units out that is a little deeper than wide along the view.

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Tallest uprights (back left, back middle) | 29–31 | 1.5–1.6× | about 1.4× |
| Other uprights | 25–27 | 1.3× | about 1.2× |
| Big capstone | floats at z 36–50 | | |
| Small capstone | floats at z 32–41 | | |

**Plan** (top-down, about 4 units per character; +x right, +y up; the painting's camera looks down from the top right):

```
                             +y
   . . . . . . . . . . . . . . . . . . . . . . .
   .       S4 (27)                  S6 (25)     .   camera
   .  S3 (25)                          F8       .     ↗
   .   cap 2                        (stump 13)  .
   .  S2 (29)          plinth       path        .
   .   cap 1                          F7        .
   .       S1 (31)            S5 (26)  (fallen) .
   .  hedge round the back half, bushes in gaps .
   . . . . . . . . . . . . . . . . . . . . . . .
                             -y
```

**Parts** (angles measured from +x towards +y; the painting's front is 45°):

| Part | Where | Size at the foot (units) | Cut top |
|---|---|---|---|
| S1, back left | 282°, r 36; broad face turned to 240° | broad face 19.2 wide, 11 thick, 31 tall | tipped 18° towards 30° |
| S2, back middle | 232°, r 33 | 14.4 × 8, 29 tall | 14° towards 200° |
| S3, back right of middle | 206°, r 35 | 11.6 × 7.6, 25 tall | 22° towards 115° |
| S4, right | 162°, r 37; face turned to 205° | 17.2 × 10.4, 27 tall | 12° towards 300° |
| S5, front left | 349°, r 40; face turned to 10° | 14.8 × 10.4, 26 tall | 20° towards 245° |
| S6, front right | 94°, r 40; face turned to 65° | 17.2 × 10.4, 25 tall | 16° towards 160° |
| Fallen F7, front left | 22°, r 40.2 | a long slab lying on its side, about 16 long, 9 wide, 7 high, one end a little sunk | |
| Fallen F8, front right | 63°, r 38.2 | the stump of an upright, about 12 wide, 10 thick, 8 high | |
| Plinth | the middle, a little back (−2.9, −2.6) | About 28 across the view and 13 deep, with an irregular chipped edge and different bevels. The side facing the path stands taller, while turf spills over the sides and back. | |
| Big capstone | over S1 and S2, along the pair, level | 36 long, 14 deep, 11 thick; the left hump 5 over the saddle, the right 2; bottom 5 above S1 | |
| Small capstone | over S3 and S4, along the pair, its near end tipped up 4° | 30 long, 10 deep, 7.5 thick; humps 2.8 and 2.2 over the saddle; bottom 5 above S4 | |
| Path | from the front edge (45°) between F7 and F8 to the plinth | five broken patches of trodden earth, 4.4–5.8 across | |
| Hedge and bushes | twelve separate yellow-olive clumps of big leaf cubes (r 4.4–6) round the back half, grass between them; 8–10 tall round the back, 5–6 at the sides; three more about 6 tall in the gaps between the back stones, five in the side gaps | | |

The back-centre pair looks inwards. The painting shows the others as wide slabs too, so S1, S4, S5 and S6 are
turned until their broad faces are within 20–35° of the camera, sized to the painted widths (in the lineup's
800 px panel the island is drawn at 8.4 px per unit, not 13.6). They're thick enough, 10–11, to stay heavy slabs
when seen edge-on from inside the ring.

**Uprights.** Each is a ten-sided prism in five bands, widest at its foot and narrowing straight to 1/1.3 of
that at the top (0.7 for the four turned to the camera, 0.56 for the two at the sides, so they read as tapering
slabs rather than posts), its top a little over to one side. The corners of the middle bands
are knocked in or out by up to 0.85, so every face breaks into chisel facets. The top is cut off by one plane, tipped
10–25° a different way on each stone and covering about two thirds of the top. Chamfers run round it, three of them
cut deep. The lichen is two or three flat four-leaf crosses per stone, set 0.1 proud of the face the painting shows by
casting onto its facets, each cross one flat part so no ink or dark cube shows inside it. Grass tufts gather
round the plinth's foot.

**Capstones.** The larger stone rises in two steps to a tilted crest, then drops to a low spur.
The smaller has a saddle between two unequal shoulders. Flakes have broken off along both ridges,
leaving broad sloping cuts that vary in depth. The underside of each stone bevels in to a nearly flat bed.

**Colours** sampled from the painting:

| Surface | RGB |
|---|---|
| Lit stone | 186, 145, 109 |
| Stone in shade | 115, 93, 74 |
| Capstone top | 146, 112, 85 |
| Grass | 181, 164, 66 |
| Path | 198, 172, 68 |
| Bushes | 150, 138, 22 |
| Lichen | about 230, 170, 30 |
| Haze | 89, 42, 39 |

The stone starts at RGB (178, 154, 127). Patches of pale mineral crust follow the grain across the
facets. Ochre lichen gathers in small colonies, with taller yellow-olive bushes in the rear gaps.
Yellow-tipped grass grows along the feet of the fallen stones and across the path between worn patches.

**Effects**
- The `stone-ring.vapour.*` controls in `assets/tune.txt` keep the user's live settings.
  Each capstone has a cloud of 240 overlapping puffs around it and 115 in the rising column.
  The map draws 120 around the stone and keeps all 115 in the curl at reduced opacity so the
  narrow tip stays continuous. The cloud pools on the shoulders and fades underneath to keep the gaps clear.
- A darker inner strand and a pale edge gather into a curl that rises 23.6 units above the large capstone and about 20
  above the small one. The curls move out of step and fade from rose-crimson to pale grey-rose.
  In the walk each cloud turns and bobs with its capstone while the wind stays fixed.
  On the map the cloud and the baked stone bob together without turning.
- **Decision (2026-12-17):** no red/emissive seams on either floating capstone; the vapour alone carries the stone ring's accent.
- The capstones bob ±0.6 units over 8–10 s and turn slowly.

In the [next pass](concepts/ruins/meadow-stone-ring-pass-lineup.png), the fallen entrance stones are
chiseled cleanly (removing the left slab's protruding bevel fin and reshaping the right stump into a
flat-topped block with a lower shelf), entrance grass roots on rising ground without moving the stone,
the foreground shrubs use smaller leaf cubes, stray upright cracks are removed, the small capstone's
waist is widened, the red seams on both floating slabs are removed altogether, and the dusty burgundy
vapour stays above the capstone undersides with both strands legible on the map
([sides](concepts/ruins/meadow-stone-ring-pass-sides.png), [close-up](concepts/ruins/meadow-stone-ring-pass-close.png),
[gameplay views](concepts/ruins/meadow-stone-ring-pass-gameplay.png), and
[six-second walk clip](concepts/ruins/meadow-stone-ring-pass-walk.mp4)).

## Planned

The remaining work covers settler reactions and tasks that give the player items. See
the original proposal [#17](https://github.com/RNGesus/roadfolk/issues/17), rewards [#44](https://github.com/RNGesus/roadfolk/issues/44),
and build tasks and items [#20](https://github.com/RNGesus/roadfolk/issues/20). See the first-person plan [#43](https://github.com/RNGesus/roadfolk/issues/43).

## As built

### Placement

`sim::ruins` places one ruin per region outside the seat. Ruins are **derived** like the regions, from the
landscape, the seed and the headquarters, and are never saved:
- The save format and the checksum don't change. Old saves gain their ruins on load.
- A ruin is left out if an older save has occupied its footprint or a forester or farmer is on the way to plant
  there. Foraging leaves no object behind, so a gatherer's reservation does not displace a ruin
  or an arch.
- The footprint reaches one step from the centre for the tower and beacon, two for the stone ring.
  The shrine reserves two steps plus five tiles for the rear wall and shoulder, 24 tiles in all.
  The original three-step disc still governs world generation, portal placement and wildlife.
- Only the supply yard and the shrine's entrance flag may occupy the grounds.
  Ordinary building, planting and road routes stay outside.
- Settlers walk round it.

**Choosing the spot.** The site is the best-scoring spot in the region:
- Prefers high ground away from home.
- Avoids flat building grass and ore.
- Needs fairly even ground, and keeps clear of the headquarters and the other ruins.
- Rules relax in three passes if nothing fits. The shrine has a final fallback that allows more uneven ground
  around the yard but keeps the slab's footing fairly level.
- The harbour light needs grass with two to four water neighbours, so it stands on the shoreline with open water on one side.

**Road and foot access.** After selecting all original sites, the generator checks
which ones have a dry connection to home inside the playable border. For a
disconnected landmark it repeats the same search on connected land, leaving space
for the other landmarks and their portals. A forest along the route may still need
clearing. Discoveries and projects in older saves keep their original centres, even
on an island. An undiscovered island ruin also stays put if an older settlement
already occupies the proposed mainland site.

**Names** come from the region root: "the Tower of Hartriren", "the Beacon of Harrola", "the Shrine of Fendola",
"the Stones of Arra" (seed 7). A map with two lakeshore regions gets two harbour lights; the second ("the Beacon of
Arlimor" on seed 7) is variant 1 and takes the second accent (see Shared look).

**Older saves.** Every site chosen stays reserved for the spacing checks, even when an older save's flag, road or
building leaves its ruin out. So what an old save put on one ruin never moves another one.

<a id="digs"></a>

### Restoration

The ruin itself changes over three projects. You can leave the area or switch views while the
settlers work. A delay costs nothing, and several ruins can be under repair at once.

**Finding a ruin.** Only on foot. In the walk a ruin counts as found the first time the player:
- comes within **3 steps** of its footprint (`walk::FIND_NEAR`, node distance from the tile underfoot), facing
  any way, or
- looks at it: the centre of the view rests on its stones within **12 steps** (`walk::FIND_SIGHT`, 216 walk
  units). The pick ray stops at the ground, trees, flags and buildings, so a ruin behind a hill or a wood isn't
  found from afar.

The game then sends `Command::DiscoverRuin`, which the sim saves (save section 2). Under the region's name a
notice reads "Found the Tower of Randoja" for five seconds and explains how to start restoration.
The map never discovers ruins.

**Starting work.** Press **B**, choose **Restore ruin** under Logistics, then select the landmark
in either view. Click its grounds, the masonry or even a floating piece. On foot, move within
six steps of the part you want to select. Its grounds and delivery flag light up in the preview.
The tool appears when a found ruin has room for supplies and a flag. A wooded shoreline may
need clearing first.

The settlers stack supplies in the shrine's yard or just inside the stone ring. At a tower or
harbour light they use a dry tile along the edge, preferring level ground towards the front.
The first project claims a free flag, splits a passing road or places a flag at the ruin. The
shrine favours the entrance two rows in front unless an existing connection or a blocked approach
calls for another spot. The other ruins use the edge of their grounds. Connect the highlighted
flag to your road network. A long route may need relay flags. One flag serves all three stages.
At a stone ring the flag stays clear of the permanent south-east upright, which reaches
beyond the edge of the reserved ground.

**Ordering repairs.** Select the ruin to check deliveries and work progress. When the crew
finishes, the scaffolding comes down and the repairs remain. The panel offers the next job and
lists its cost, or explains how to unlock it. Find two ruins to start the second stage, three
to start the third. Complete each stage in order at the same ruin.

| Stage | Supplies | Work after delivery |
|---|---|---|
| 1 | 4 planks, 2 stone, 1 bread | 30 s |
| 2 | 6 planks, 4 stone, 2 tools, 2 bread | 60 s |
| 3 | 8 planks, 8 stone, 4 iron, 4 bread, 2 coins | 90 s |

| Landmark | Stage 1 | Stage 2 | Stage 3 |
|---|---|---|---|
| Watchtower | Shore up the base | Mend the walls | Rebuild the crown |
| Harbour light | Repair the quay | Mend both pillars | Light the beacon |
| Shrine | Clear the gateway | Mend the wall and arch | Light the door seal |
| Stone ring | Clear the grounds | Raise the fallen stones | Align the capstones |

The five loose boulders outside the shrine leave with the first repair. The flanking
outcrops and the tree ledge stay. Walkers can cross the cleared ground as soon as the
new model appears, including when a saved project resumes.

**Personal boat.** Finishing **Repair the quay** at any harbour light also gives you a boat.
The sim reads the completed repair from the saved yard, including during later projects and in
older saves. Loading opens the map as usual. The boat, like your walking position, has no saved
coordinates.

In first person, face open water within one tile step and press **Q** to launch. Steer with
the arrows or a right-drag, move with **WASD** and hold **Shift** to speed up. Face a clear,
low bank and press **Q** to go ashore. The same key works anywhere you have room to launch
or land. You can cross without flags, a route or a harbour. **F** returns you to the boat
after checking the map, even if you pan away. Go ashore to find ruins or enter a portal.

**Water routes.** Mend both pillars to connect shoreline flags with **2 Road**. The first flag
receives four planks and builds the boat in 600 ticks. The route has the usual 40-step limit.
Every intermediate tile must be open interior water. A blue preview marks a crossing, and the
second shore needs only a flag. Each completed route has one boat. It takes one waiting settler
before fetching another ware and finishes an existing load first. Donkeys stay on land.
A cut releases outstanding orders, salvages unfinished supplies and carried cargo, and lets
interrupted jobs request another worker with the recovered tools.

**Harbours.** Light the beacon to unlock the Harbour in Logistics. Each is a separate small
building on one unoccupied grass tile next to playable water. No neighbouring building or
height difference over two is allowed. The water stays free. The gate uses an adjacent
unclaimed flag if present. Otherwise it checks dry flag sites clockwise from southeast.
The construction bill is three planks and two stone. Once built, a Harbour has no projects,
recruit or production cycle. Removing one leaves its flag and water routes in service.

**Portals.** Finishing the first stage lights the crystal in the ground beside the stonework
and opens an upright oval above it. The first such repair anywhere opens the headquarters arch.
Only the player travels. Carriers, goods and donkeys keep to the roads. The walk graph and
`tools/walk-to.mjs` stay walking-only.

- **Where portals appear.** Every ruin with a reserved approach has a diamond set into the ground.
  [Placement](../pkg/walk/portals.blood) uses the same spot for the walk model, aim and map sprite.
- **Approach tiles.** The sim keeps one tile clear per portal from the start. Nothing can be built, flagged
  or planted there. Roads can cross it. The landscape determines the tiles. When loading an older save
  with an occupied tile, the next clear candidate is used.
  - A ruin's approach (`Ruin::arch`) is one step beyond its siting radius, or two at the stone ring to
    clear its fallen stones. If a harbour has no safe spot on the first ring, the search
    extends up to two steps farther along the bank, leaving a landing beyond the yard.
    All other landmarks get their usual choice first.
    The seal sits up to 17.5 walk units inward along that approach, allowing
    room for its corners against the landmark. If a tree, rock or building occupies that spot, the
    seal stays closer to its approach. Both states use the same slope.
  - The headquarters' approach (`Ruins::hq_arch`) is two steps out, preferably west or east, away
    from the flag. The arch stands 31 walk units from the centre of the enlarged headquarters,
    or 23 units on older saves with the smaller footprint.
  - Each opening faces outward. A trip lands on the first clear neighbour of the approach that can be
    reached in a straight line, trying the front first, then the sides and finally the rear.
- **Travelling.** On foot, within two steps of an open portal and looking at it, the prompt reads "E  Travel" with the
  portal's name. E opens the travel menu, which lists every other open portal by name. Click one to go, or
  press Esc or right-click to cancel. A portal with no landing is listed as blocked and can't be picked. The
  menu closes the other panels and holds the walk still. The player arrives on the landing facing away from the
  portal, with a short flash and the region's name notice, still within reach of that portal.
- **Cooldown.** Travel is free. Each trip starts one shared cooldown of 30 simulation seconds (600 ticks), so
  pausing freezes it and faster game speeds run it down sooner. While it runs, looking at an open portal shows
  "Ready in Ns" instead of the prompt, and E does nothing.
- **In the sim.** `Command::Travel { from, to }` refuses a trip during the cooldown or between portals that
  aren't two different open ones, and otherwise only sets `World::portal_cooldown`, which each tick counts
  down. The game checks the walker's distance, aim and landing before sending it; the walker's position stays
  out of the sim. The checksum includes the cooldown while it runs. The save writes it as optional section 3
  only while it runs, so a save without a cooldown is byte for byte what it was before, and older saves load
  with no cooldown.

**Supplies.** The first bill lies loose, one slot per unit. The larger bills use two rows of
piles, up to four units of a ware per pile. The third bill's 26 units make seven piles. Missing
supplies leave boxes on the map and bare patches in the walk. Completed yards leave no building
or collision box.

**Saves and tools.** The existing `DigSite` building records the supply tile and flag.
Save section 2 records the ruin and tier. An active yard has finished that tier. A yard under
construction has finished the tier before it. [World.restoration](../pkg/sim/world.blood)
derives both views and the walk's collision shapes from those fields. Loading an earlier save
keeps the original tile, road, flag, deliveries and progress. Neither the models nor the portals
add save data. The `dig` fields of the agent state keep their original meaning.

Use `--seed 7 --dig-stage 2,2 --look-at 56,44 --zoom 2.8` to see the tower under repair.
Add `--walk` for eye level. The first number picks the tier (1–3). The second picks an empty
bill (1), a partial delivery (2), work nearly complete (3) or finished repairs (4). This
stages every ruin with room for a yard and disables saving, including with `--continue`.

[The native checks](../README.md#testing) include `--dig-test` and `--portal-test`.
[Pre-restoration saves](../fixtures/restoration/) from `5076153` (three seed-7 tier saves plus the seed-46 island-ring save) check completed tiers,
real delivery routes and byte-for-byte compatibility. The [Rust save](../fixtures/saves/dig-economy-0c73355.sav)
starts midway through the second repair with its yard outside the shrine grounds. Its original
carriers bring the remaining supplies. The [old excavation studies](concepts/digs/README.md)
document the previous art.

#### Portal models

The [ruin study](concepts/portals/oval-front.png) shows the dark and lit crystal. The
[model](../pkg/live3d/portal_oval.blood) has a raised faceted jewel on nine paving
stones with a brass inlay. Warm bevels pick out the four corner stones at eye level. When the
portal opens, the whole socket glows, brightest where the oval meets the crystal. The hollow
oval leaves the ruin visible through it. The walk traces its soft fringe along the same curve
as the solid rim. In [the live tuning file](../assets/tune.txt),
`portal.rim-glow` controls the fringe and `portal.crystal-glow` controls the light around the socket.
See the [comparison](concepts/portals/oval-lineup.png) and [four sides](concepts/portals/oval-sides.png).

At headquarters the [painting](concepts/portals/arch-front.png) sets the nine wedge stones, two gold collars and turquoise
inlay. The [turnaround](concepts/portals/arch-turnaround.png) combines the elevations, plan and rear studies.
Where the generated views disagree, both faces get the front's light and jewel. The opening stays empty.
The light is steady and the cooldown is shown by the prompt.

The two feet adjust to the slope independently. The jambs leave at least 17 walk units clear below the
spring of the arch, about one step. The crown stands about 22 units high, matching the top of a mature
tree (17–23).
The map bakes all three models at the ruins' scale. The arch uses a three-quarter view. The oval
turns towards the map camera and uses a wider stroke so its rim survives at map size. A small copy
of each painting appears while the sprite bakes.

For the headquarters [comparison](concepts/portals/arch-lineup.png) and [four sides](concepts/portals/arch-sides.png),
run `target/release/roadfolk --walk-lineup target/arch --ruins portal --size 1440x1440`.
The painting studies use the angle of each reference. The oblique portraits use the map camera.
For the [map pair](concepts/portals/arch-map.png), run `--portal-test --seed 7 --zoom 2.8 --screenshot target/portal.png`.

| Before restoration | After the first stage |
|---|---|
| ![Dormant crystal](concepts/portals/dormant.png) | ![Open oval](concepts/portals/oval-close.png) |

| Beside the Beacon of Arlimor | Beside headquarters |
|---|---|
| ![An open oval beside the Beacon of Arlimor](concepts/portals/ruin-oval.png) | ![Arch beside headquarters](concepts/portals/hq-arch.png) |

[Watch the trip from headquarters to a ruin (MP4)](concepts/portals/trip.mp4).

### Models and effects

Each model is in `pkg/live3d/ruins.blood` (and its per-ruin files) and built from the house kit (bevelled `hewn` blocks, crags, leaf-cube bushes,
tufts). Ink is drawn round the stone only.

**In the walk** (`pkg/walk/ruins.blood`):
- The walk fits each body to its own terrain and reuses it until its restoration stage changes.
- Each floating piece has its own buffer. The crown and its chip become a single
  hovering stone after the third repair. The two aligned capstones keep bobbing
  together without turning out of alignment. Only the transforms change each frame.
- Halos and vapour are soft billboard dots, tinted with the ruin's accent and worked out from the clock each frame.
  The vapour's dots come from `Mist.puffs` / `Mist.puffs_with`, which the map uses too, so it moves the same in both.
  Every ruin's vapour has the stone ring's cloud knobs (`wrap`, `surround`, ...): round a shell the size of its
  source (`Mist.shell`), or for the shrine round the door's rim (`MistSource.Rim`, limited by `arc`).
  The harbour’s wrap is off. The shrine uses a faint wrap at the seam.
- The tower's seam and the shrine's door ticks use a new emissive grain (`Rune`). The lit shader draws it unlit.
- Every ruin has walk collision: circles round its masses.
- The stone ring is open in the middle, so you can walk inside it.
- The shrine's opening under the door is open too: you walk through between the legs into the yard. A test walks
  a settler's body straight from in front of the slab to the yard's middle.

**On the overhead map** (`live3d.ruin_for_map`, queued by `ModelBank.want_ruins` in `pkg/bake/catalog.blood`):
- Each ruin is its walk model baked to a sprite, scaled by `MAP_SCALE` (32 px a node on the map against 18 units a
  node in the walk) so it covers its footprint as in the walk.
- The stone is cut off just under the ground, since the map's ground is flat.
- Each floating piece is its own sprite, and the map bobs it as the walk does.
- Halos and vapour use the accent colour. Vapour rises with the piece it follows. The map uses
  the walk’s `Mist.puffs` / `Mist.puffs_with` with every rising sample and half the surrounding cloud samples.
- The harbour light is baked turned to face its water, in sixteenths of a turn. The walk uses the exact shore angle.
- Each distinct kind, accent, orientation and stage on the map gets a sprite. While a new stage bakes,
  the last complete body and its moving pieces stay together.

### Where the models differ from the paintings

- **Watchtower:**
  - The crown is one floating slab plus a small chip, as in the painting.
  - The broken top is a handful of flat-planed chunks; the painting's edge is more ragged and its blocks more finely jointed.
  - The seams' glow onto the stone is a row of faint halos, softer than the painting's.
  - The seam leans out slightly past the lookout. Its mineral core is broken into short oblique flakes, softer than the painting's crispest crystal chips.
  - The rear shoulders are chamfered back toward the corner, though still slightly simpler than the painted rocks. At distance the walk’s haze washes out more of the basalt.
- **Harbour light:**
  - The model turns its quay side (model +x) to the nearest water, so in play it faces the lake, not the overhead camera.
  - The seven stones include the broken stub. In profile the joint below the cap can look like a dark slit.
  - Seen side-on along the shore, the ring hides the crystal. It shows from the land side and the water side.
  - The painted plume has finer folds and more mist around the gem. Across the lake the near arm
    covers most of the ember. The warm halo shows beside the stone.
  - The map layers the crystal over the baked stone even at angles where the walk hides it.
- **Shrine:**
  - The arch is two thick slabs: a pointed left gable and a stepped, broken right side.
  - The sealed door is a stone disc in a dark rim with four violet ticks.
  - The slab stands on two jambs with a walk-through opening about 7.6 units tall at the middle. That places the
    disc higher than in the painting, with the lintel reaching up under it.
  - The back repeats the disc and groove. Only the front has the four ticks.
  - The flanking rocks are blockier than the painting and the rear courses more regular. The ivy leaves have sharper tips than the painted ones.
  - The violet cloud is wider and softer than the painted curl. The disc’s smaller branches fade before the main splits.
- **Stone ring:**
  - Six uprights and two fallen stones. The extra upright from the initial brief was dropped to match the front.
  - The capstones float over the pairs 1–2 and 3–4.
  - Vapour wraps and rises off both capstones. By user decision (2026-12-17), neither floating slab has a red
    emissive seam (differing from the small slab's seam in the front painting); the vapour alone carries the
    accent. The cloud fades smoothly around the upper shoulders.
  - The lichen is flat and four-lobed. The painted vapour has finer internal wisps than the model.
    The hedge still shows individual leaf cubes at eye level.

### Remaining art work

All four landmarks are playable. The accepted models are the starting point for future art, not final
art sign-off. Make one small change at a time and compare the same lineup, sides and walk views against the
current model. Keep `assets/tune.txt` and the user-selected watchtower crown intact unless a new choice is made.
The next pass, the user's directions and the review history for each ruin are in its issue: watchtower
[#31](https://github.com/RNGesus/roadfolk/issues/31), harbour light [#32](https://github.com/RNGesus/roadfolk/issues/32), shrine [#33](https://github.com/RNGesus/roadfolk/issues/33), stone ring [#34](https://github.com/RNGesus/roadfolk/issues/34).

### Screenshots

Native captures from seed 7. The watchtower lineup and sides show the revised foot. The harbour lineup includes headroom for the full plume. Its four side views
have the plume turned off to expose the fracture. The shrine lineup, sides, plan and [walk clip](concepts/ruins-shrine-vapour.mp4)
show the current pass. The group shots and older stone ring captures predate the vapour changes.

| Ruin | Painting and model | Four sides |
|---|---|---|
| Watchtower | ![](concepts/ruins-watchtower-lineup.png) | ![](concepts/ruins-watchtower-sides.png) |
| Harbour light | ![](concepts/ruins-harbour-light-lineup.png) | ![](concepts/ruins-harbour-light-sides.png) |
| Shrine | ![](concepts/ruins-shrine-lineup.png) | ![](concepts/ruins-shrine-sides.png) |
| Stone ring | ![](concepts/ruins-stone-ring-lineup.png) | ![](concepts/ruins-stone-ring-sides.png) |

**Harbour light in play.** Each pair compares `3c4e7d4` on the left with the follow-up on the right.
The crops use frame 10 at 1600 × 1000 and the [same six cameras](#applying-the-continuous-curl-to-the-harbour-light).
The [walk clip](concepts/ruins-harbour-vapour.mp4) starts on that frame and covers seven seconds at 30 fps.

![Amber and ice-blue crystals, lake silhouette, map, landward bank and pier shading before and after](concepts/ruins-harbour-light-walk.png)

**The watchtower's seam close up:** painting and model.
![Watchtower seam, painting and model](concepts/ruins-watchtower-seam.png)

**The shrine from above.** The gate spans the opening in the circular wall. The approach points through the centre of the yard.
![Shrine from above](concepts/ruins-shrine-top.png)

**First person, seed 7:**
- Up close: ![Ruins up close](concepts/ruins-walk-near.png)
- From a distance: ![Ruins from a distance](concepts/ruins-walk-far.png)
- The stone ring from behind, its vapour rising from this side too: ![The stone ring from behind](concepts/ruins-walk-ring-back.png)
- The stone ring's vapour: [MP4](concepts/ruins-ring-vapour.mp4); the harbour light's fume: [MP4](concepts/ruins-harbour-vapour.mp4)
- The tower's floating crown: [MP4](concepts/ruins-tower-floating.mp4)

**Second accent (earlier comparison):** the Beacon of Harrola (amber) and the Beacon of Arlimor (ice blue), seed 7.
![Two harbour lights](concepts/ruins-walk-harbours.png)

**On the overhead map,** baked from the models (tower, stone ring, shrine, and the two harbour lights):
![Ruins on the map](concepts/ruins-map.png)
- The tower's crown bobbing on the map: [MP4](concepts/ruins-map-floating.mp4)

**To look again:**
- `target/release/roadfolk --seed 7 --walk-lineup DIR --ruins` writes the lineups: the painting
  beside the model, the outline overlay, four sides, and a plan from overhead (`ruin-NAME-top.png`).
- `--walk --seed 7 --look-at 56,44` steps into the walk facing the tower. The browser takes `?demo&seed=7&walk&look-at=56,44`.

### Reviewing restoration

The [restoration gallery](concepts/restoration/README.md) shows the starting point
and all three repairs for the four landmarks. Follow a row to compare both accents,
inspect the scaffolding or replay the last ticks of each project.

Build the release game first. Use a fresh output directory for each capture.

```sh
game=target/release/roadfolk
"$game" --walk-lineup target/progress --ruins watchtower --ruin-stages --size 2800x1280
"$game" --walk-lineup target/mending --ruins watchtower --dig-stage 2,2 --ruin-variant 1 --size 1600x1280
"$game" --walk-lineup target/stone --ruins watchtower --dig-stage 3,4 --turntable 12 --size 800x800
"$game" --walk-lineup target/parts --ruins watchtower --dig-stage 3,4 --turntable 12 --size 800x800 --debug-parts
python3 -I tools/turntable.py Watchtower target/stone --parts target/parts --out target/stone.html
```

The first command fixes the camera, scale and clock across seven columns. Read from left to right
from the untouched ruin through work and completion for each tier. Accent 0 is above accent 1.
Try `--size 3360x960` for the wide shrine and `--size 3360x1280` for the ring and its vapour.

The comparison, outline overlay, side and top views take one `--dig-stage T,S` and one
`--ruin-variant 0|1`. Stages 1–3 show the same scaffold on the current repair. Stage 4
shows that repair finished. Omit both flags to see the original model in its first accent.
The paintings always show the original ruins.

Staged comparisons fit all seven appearances in one frame. The renderer pads the reference
wherever the model reaches its edge. This keeps the floating stones, work platforms and foot
of the island in the outline score. The model and painting keep their original scale and alignment.

The turntable uses a fixed pose throughout the turn. Use the names `Watchtower`, `HarbourLight`,
`Shrine` and `StoneRing` with the viewer. The corresponding `--ruins` filters are `watchtower`,
`harbour`, `shrine` and `ring`. Part colours cover the stone and moving pieces and omit effects.
Use a real map and walk capture to check terrain, suppliers, delivery flags and portal access.

## Readability at small size

These are general lessons about readability, not art to copy:
- One tall stone profile among low buildings and roads establishes a landmark at a glance.
  [The Settlers (1993), gameplay capture](https://spillhistorie.no/2016/10/27/levende-skjermbilde-the-settlers/)
- Isolated light and dark masses survive reduction against busy grass. Keep the ruin's major gaps readable before
  adding masonry seams. [Warlords II (1993), gameplay capture](https://s3-eu-west-1.amazonaws.com/games.snapshot/810/80037-Warlords2.jpg)
