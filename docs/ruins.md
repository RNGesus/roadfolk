# Ruins

Every region except the headquarters region (`RegionKind::Seat`) has one landmark ruin. A ruin was built by
someone before the settlers. It is fixed scenery: you can't build on its ground and you can't remove it. It
stands above the tree line, so in first person you can steer by it from neighbouring regions. It takes its
region's root as its name ("the Tower of Randoja"). Later it becomes a dig site, and once dug it holds a
portal for the player.

## Files

All images are in [`concepts/ruins/`](concepts/ruins/). Each ruin has three, named `<ruin>-<view>.png`:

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
- **Harbour light:** the back is close to a mirror of the front. Keep the front's water side and quay, and use the back
  only for the sandy land side and its rocks and bushes.
- **Shrine:** the back shows the rear wall ring and the roots on the other side; use it for those. The vapour rises from
  the door's seam, as in the front.
- **Stone ring:** the back gets the count and the floating wrong. Keep seven uprights and two fallen stones, and make
  the capstones clearly float above the uprights, as in the front. Use the back only for the far side's spacing and
  bushes.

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
| Tower to its top course | 70 | 3.6× | about 3.5× |
| Crown parapet | 72.9 | | |
| Floating slab and chip | about 85 (slab top), 89.5 (chip top) | | |

At this height it stands far above the woods round it, as the distance painting has it.

**Plan** (top-down, about 2 units per character; +x right, +y up; the painting's camera looks down from the top right):

```
                              +y
   . . . . . . . . . . . . . . . . . . . . . . . . . . .
   .  R5 (h 19)     R6 (h 14)         bush    R7 (h 7)  .   camera
   .     R4 (h 16)       chip                R8 (h 6)   .     ↗
   .          +------------------------* front corner (+x +y); the seam runs
   .          |                        |   beside it in the +x face, z 40-67
   .  R3      | right corner broken    |                .
   . (h 12)   | down; slab floats      |                .
   .          | over this half         |== door ==> path to the +x edge
   .  R2      |  TOWER 21 x 21         C   (+x face)    .
   . (h 10)   |                        C   R9 (h 10)    .
   .          *CCCCCCCCCCCCCCCCCCCCCCCCC  crown remnant  .
   .  rear corner (-x -y): seam   R0 (h 16)   R1 (h 20)  .
   .      bush      R10 (h 8)       bush      R11 (h 18) .
   . . . . . . . . . . . . . . . . . . . . . . . . . . .
                              -y
```

- `C`: the crown remnant, which still stands along the −y edge and the back half of the +x edge.
- `R`: crags. On screen the left is +x −y (bottom right here) and the right is −x +y (top left).

**Parts:**

| Part | Size (units) | Height z |
|---|---|---|
| Base course | 20.8 square, hardly tapering; steps out 0.75 past the shaft, grass tufts on that shoulder; cut into cells 1.4 across, so the rocks' shadow on it doesn't smear far up; two cracks, on the +x and +y faces | 0–26, reaching below ground |
| Shaft | 19.3 square, tapering to 18.8; centred 0.45 towards screen-left (+x −y) like the painting's. Each face broken into a few broad planes a little in or out of the plain block, split either way into triangles, each cell a shade lighter or darker; the cut corners chipped back unevenly and lit warmer (the front corner only a little), and chipped deeper twice: under the window block at the left corner, and partway down the front corner. A strip either side of each seam stays flat. The fractures: the stone above set back a little over a narrow worn ledge, each tapering out at its ends. On the shaded +y face one climbs from just past the front corner towards the outer edge in uneven steps; on the back, one climbs the −x face towards its seam, and one steps down the −y face, round the left corner, and drops across the lit +x face's outer part into the plinth; between them it runs on unseen, so the lit and shaded faces' breaks stay apart, as painted. A broad shallow scoop under the left window | 26–53 |
| Window block | 19.7 square, overhanging the shaft by 0.45 a side over a bevelled foot from the shaft's uneven top (about 52.4–53) to 54.2, part of the block so only one joint shows; chamfered corners, as are the shaft's; plain stone runs on 2 above the windows before the crown's joint | 54.2–61.5 |
| Slit window, one per face | on the two faces with a seam (±x), in the middle of what the seam leaves (2.65 off the face's middle, away from the seam); on the ±y faces, in the middle; 8.6 long, 2.7 high, black all through, cut into the block: bevelled stone reveals 0.8 wide (the sill 1.3) slope in to the opening, the sill lit pale and the head in shade, each reveal's inner half a shade darker, and inside it narrow inner reveals fall into shadow (sill dim, jambs darker, head darkest); each sill a little different in depth (1.15–1.45), its outer half in pieces that catch the light unevenly, as worn stone does; built as one part with the window block | 56.6–59.3 |
| Crown parapet | thick, uneven cut blocks, 2.8–3.6 deep and 1.9–3.2 long, each a little tipped, with joints between: a corner block, then four along the −y edge, the last chipped and sloping down to the break; two more along the +x edge, each a step down; each block's rim bevelled | 72.2 at the left corner; 72.9, 72.5, 72.1, then the chipped one 71.0 towards the back; 71.6 and 70.8 on the +x edge |
| Crown, rest | seven broken chunks, all one part so no ink rules them off, each a tilted plane bevelled only along the edges where it drops to a lower one or to the outside, so the top edges read worn and chunky: the whole left half's deck in one piece (a joint there drew a dark seam); its front and back corners split off and sloping down to them, so the seams' tips run up into a broken edge; then the break in three bands across (skew lines from the front to the back), each a step lower: two chunks split along the middle, a shelf, and a low ledge at the screen-right (−x +y) corner; tufts of moss in its troughs; one crack runs down the +x face from the lip | 69.8 on the whole half, 67.4–67.9 at its corners; the break 66.8–67.2, 64.6, 62.6 |
| Door | on the +x face 2 units towards the front corner (+y), 3.8 wide, between broad jambs (1.7 wide, from the ground) under a thick lintel 2.1 deep, a little tipped; a low worn sill almost flush with the ground, so the path runs into it | 0.5–11.2 |
| Front seam | in the +x face, its middle 4.2 in from the front (+x +y) corner, straight up, and leaning out gently from z 47 on a wedge of the shaft's stone so it runs past the window block's overhang nearly straight, as painted; both ends cut at a slant, lower on the groove's side. 2.2 across, as the painting's: a dark teal groove wall on the far side; a crystal 1.3 wide of faceted glowing cells 1.8–3.6 long, cut by slanting joints and by cracks every 0.3–0.8, each split into narrow darker rim facets and two brighter middle facets of different shades, a few of them washed pale, the cells meeting square where the seam bends so no joint shows there; a thin dark line; a chipped pale lip, ragged at its outer edge, lit by the glow on the corner side. Under its foot the split runs on down the shaft's flat strip as a dark joint, almost to the plinth, as painted | 40–67 (the joint 28.4–40) |
| Rear seam | the same in the −x face, 4.2 in from the rear (−x −y) corner (the back painting has it on the corner; set in at the user's request) | 40 to 64.2, under the broken top |
| Floating slab | a faceted lump: an irregular 7-sided top about 16 × 9, its long axis across the view (along −x +y), tipped about 11° to the screen-right, its top rising to a ridge 2.2–3 above the rim towards the back, kinked where a fracture crosses it; at least 4 thick everywhere (a blunt nose on the left), about 10 at the right; its top's edge bevelled down about 0.7 and broken once more between each two corners; the side broken in an uneven ring of facets partway down; the underside closes to a blunt heel of three points under the right end, not a spike, and is a shade darker (× 0.78), so from the ground it stands off the crown with sky under it | centre (−2.4, 0.2, 81.4); heel about z 71.6, top about z 85; clear of the crown from the front and in play |
| Floating chip | a shallow splinter about 4.6 × 2, its six-sided top sloping down to one end, the other broken off steep, with a ridge and a short keel; over the slab's high shoulder, a little behind it | (−8.5, 2.0), z about 86.3–89.5; a narrow gap of air over the slab |
| Rocks | on bare earth (a yard r 17.5, out to the path, fading into the grass), 19 broad angular `outcrop`s, sunk 2 into the ground: the inner ones taper little and break into rougher facets, so they sit against the wall; their tops broad, pale and only a little off level, sloping down away from the tower, each worn back round its rim in a bevel between the two tones, chipped deeper at a corner or two. Screen-left (+x −y) and screen-right (−x +y) masses step down outwards in tiers, small half-sunk wedges at the tall ones' toes; a lower mass at the back; low flat ones at the front by the path; six small stones strewn round them | left mass to z 18, right to 18, back 9–14, front 1.8–4, toe wedges 3.2–4.2; out to r 26 |
| Bushes | eight rounded bushes, r 3.6–4.2, built as the oak's crown (leaf-cube clumps round a dark heart), olive-yellow on top to dark olive underneath, tucked between the rocks on the ground; grass tufts on the crown, round the rocks' feet and in the gaps between them, either side of the sill, along the path's edges and on the base course's shoulder | |
| Path | trodden earth in eight broken patches from the sill out to the +x edge, 3.8 wide at the door widening to 6, tufts fraying its edges | |

**Colours** sampled from the painting:

| Surface | RGB |
|---|---|
| Lit stone (+x face) | 119, 93, 76 (basalt set to 112, 100, 86) |
| Shaded stone (+y face) | 69, 61, 56 |
| Crags, lit | 105, 86, 74 |
| Top, with moss | 134, 107, 60 |
| Bushes | 154, 134, 17 |
| Path | 210, 150, 95 |
| Seam core | 12, 225, 224 |

The tower has its own basalt grain in the walk and the map bake. Fine grit runs through broader patches of warm iron stain. Shaded faces take cooler sky light, with some light reflected back into the hollows between rocks. Worn faces and bevels pick out the edges of the stone.

**Effects:**
- The seams use the emissive `Rune` grain in cyan, in shades set so the walk renders them at the painting's colours
  (the walk lights a glowing face 1.4 to 2 times brighter than its shade). The whole seam stands 0.15 further off its face than its layers' own lifts, past the ink shell round the stone beside it, so the band's joint lines stop at its lips. A row of faint halos (r 1.7, every 2.4 up, stopping short of the top)
  spills a little cyan onto the stone either side, as painted. No mist.
- The slab bobs ±0.7 units over 7 s and turns 0.03 rad/s.
- The chip bobs ±0.5 units over 5.3 s and turns −0.08 rad/s.

## Lakeshore: the harbour light

| Front | Back | Distance |
|---|---|---|
| ![Harbour light, front](concepts/ruins/lakeshore-harbour-light-front.png) | ![Harbour light, back](concepts/ruins/lakeshore-harbour-light-back.png) | ![Harbour light from a distance](concepts/ruins/lakeshore-harbour-light-distance.png) |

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

**Scale.** The island is 1115 px wide at its widest row, the footprint's 54 units. That gives 20.65 px per unit
(14.1 in the lineup's 800 px panel) and puts the node a little in front of the pillars' feet.

The plan sheet gives the whole light as 32 units tall. Measured against the front painting's island it stands
53 tall, so the front painting wins, as it does for the other three.

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Pillars to their heads | 31.6 | 1.6× | about 1.5× |
| Ring top | 51 | 2.6× | about 2.5× |
| Crystal | floats at z 36–41, in the ring's middle | | |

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
| Base course | one block under each pillar, 0.5 proud of the shaft, its top level with the quay's; moss creeping up its foot | −3 to 7.6 (moss to 1.4) |
| Pillar shafts | across the view, each tapers from 10 wide at the ground to 6.8 at its band; front to back, from 13 deep to 8, so the side view is a broad trapezoid. Two blocks each, with an inked joint a little out of level at z 15.5, chamfered corners and a crack down each front. The right-hand pillar is a shade darker, as painted | 7.6–24.3 |
| Cleft | the inner faces stay upright: 2.5 apart at the foot, 2 at the band. A dark warm-brown wall down the middle of the gap keeps it in shadow from every side | |
| Copper bands | round each pillar, 0.2 proud, with a 0.35 lip on top | 24.3–26.9 |
| Heads | two courses on each pillar, 0.3 then 0.7 proud of the band, so the upper steps out; a gap of about 1 between the two heads | 26.9–28.8, 28.8–31.6 |
| Keystone | a lit wedge 1.5 wide at its squared point and 5 at its top, its side edges bevelled so it reads as a wedge, its front 0.3 proud of the upper heads'. It runs the heads' full height between them, so its edges are the joints between the two heads, and hangs down to just under the bands, in front of the ring's bottom stone | 23–31.4 |
| Ring | seven stones, 6.2 inside and 12.4 outside (a band 6.2 thick), 4.8 deep; its middle 0.4 to the right of the cleft. Open at the top right from 18° to 70° (0° the painting's right, turning up over the top) | middle at 38.6; 26.2–51 |
| Broken stub | three chunks on the right arm's end | about 44–49 |
| Quay | boxy butted hewn blocks, 5–8 long and 6.8 deep, flat-topped with only a 0.4 chamfer on the top edges (no dome), the top course's tops ±0.3 uneven and a shade darker than the sides, so the joints still read in the sun, in two courses 3.8 high: the lower stands in the water with a moss band at the waterline, the upper sits flush over it with its joints staggered | −6 to 3.8; 3.8–7.6, level with the pillars' base course |
| Jetty posts | two pairs of driftwood posts, 2.5 across and 3.2 apart, cut off at uneven heights, moss at the waterline; a copper band round each post, joined by two straps round the pair | tops at 6.4–8.1 |
| Landward side | sand patches with pebbles round the right and front (+y); six rounded sandstone boulders (crags, 3–5 across) in a row along the sand's back edge behind the right pillar; thirteen tufts of sea grass, thickest against the boulders and the pillars' feet | |
| Bushes | four yellow-green leaf-cube bushes, built as the oak's crown: a big one (r 5.6) behind the right pillar, one behind the left, two more at the back | about 6–10 tall |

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

**Effects:**
- The crystal is a dark orange faceted gem, 5 across (0.4 of the hole), in the emissive `Rune` grain, its facets
  never darker than half its colour (so it doesn't go black against the glow from behind) and brighter where the sun
  would catch them. It bobs and turns slowly in the ring's middle.
- A small amber glow round it: three soft dots stacked smaller and stronger inwards, facing the eye, the largest
  reaching 4 from its middle, so it is deep orange at the crystal and fades out with no edge. It breathes slowly and
  shows over the trees from a distance.
- Amber fume (`Mist`) gathers round the crystal and rises 30 in two strands twisting round each other, slanting to the
  painting's right from the start so it leaves through the ring's break, paler towards the top. It bobs with the
  crystal but doesn't turn with it, or the spin would swing its slant round.

## Woodland: the shrine

| Front | Back | Distance |
|---|---|---|
| ![Shrine, front](concepts/ruins/woodland-shrine-front.png) | ![Shrine, back](concepts/ruins/woodland-shrine-back.png) | ![Shrine from a distance](concepts/ruins/woodland-shrine-distance.png) |

**What to model:**
- **Mass:** a split pointed arch over a sealed round stone door, with a low broken wall ring behind it.
- **Vegetation:** roots and ivy climb the stone; translate them into leaf-cube clumps and simple root shapes.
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

**Scale.** The painting's widest row is 1104 px across, the footprint's 54 units. That gives 20.44 px per unit
(13.2 in the lineup's 800 px panel). But that row is the top of the wall ring's right end, about 4 above the
ground. The grass island's own middle is 0.77 of the way down the painting, where its front edge is a
footprint's radius away. So the lineup anchors the shrine's node there, as it anchors the stone ring at its
plinth. Anchoring at the widest row would put the slab 13 in front of the node and the front boulders off
the footprint.

The plan sheet gives the apex as 30 tall. Measured against the front painting's island it stands 50 tall, so
the front painting wins, as it does for the other three.

**Size against the walk:**

| Part | Height (units) | Against a house (19.4) | Against a grown tree (17–23) |
|---|---|---|---|
| Door top | 21 | 1.1× | about 1× |
| Lancet | 27–43 | | |
| Apex | 50 | 2.6× | about 2.5× |
| Wall ring | 3–4.5 | a garden wall | |

**Plan** (top-down, roughly to scale, in the slab frame: +x towards the painting's left, +y towards the
camera; the frame is turned −45° into place, as the harbour light's is):

```
                         -y (back)
                  W  W  W  W  W  W  W
              W                       W
           W                             W
          W   yard (grass, orange flowers) W
          W                                W
           W                             W
        R4 R3 W [========S========] W F1  F2
       R1       legs  |door|  legs     F3
        R2                               B1
            B4        B3          B2
                        +y (camera)
   -x (painting's right)                +x (painting's left)
```

- `S`: the slab, 15.5 across (x −3.2 to 12.3) and 4.4 deep (y −1 to −5.4), centred a little to the painting's
  left of the node and just behind it.
- `F1`–`F3`: the ivy-covered blocks on the painting's left. `R1`–`R4`: the stacked broken blocks against the
  slab's right side and the tall block in front of them. `B1`–`B4`: fallen boulders out front.
- `W`: the low wall ring round the yard behind. The slab is the yard's gate: the ring's middle lies straight
  behind the door, and its two ends come round to meet the great blocks either side of the slab, as the plan
  sheet shows.

**Parts** (the slab frame, z up from the ground):

| Part | Size (units) | Height z |
|---|---|---|
| Legs | two square legs under the door panel: the left 2 wide (x 9.6–11.6), the right 2.1 (x −1.1 to −3.2); the opening between them is 10.7 wide and 7.5 tall, so a settler (4.5 tall) walks through into the yard with 3 to spare | 0–7.5 |
| Door panel | the slab's lower half, x −3.2 to 12.3, flat-faced | 7.5–26.8 |
| Door | a sealed round stone disc, 6.6 radius, its middle at x 4, set in a dark groove on both faces, its foot 0.6 over the lintel; four violet ticks at the quarters of its rim | 8.1–21.3, middle 14.7 |
| Lancet | a pointed-oval opening through the slab, 6.6 wide at z 34, its middle at x 3.7 | 26.8–42.9 |
| Left gable | upright to z 40 on its outer edge (x 12.3 to 10.2), then sloping to the apex at x 4.1 | to 50 |
| Right gable | broken down in steps from the apex: x 3 at z 48, x −1.1 at 44.6, x −3.2 at 38 | 38–48 |
| Right column (R1–R4) | four broken blocks stacked against the slab's right side, x −3.2 to −8.5, each narrower and lower-topped than the one below, tops aslant | 0–36 |
| Right front block (R3) | a tall block 10.5 across, 8 deep, x −4.9 to −15.4, y −3 to 5, its top sloping down to the painting's right | top 14–17 |
| Lower blocks | a low block in front of R3 (x −3 to −9, y 6.5–11.5), and one by the left leg (x 10.5–15) | 6–8.5 |
| Left blocks (F1–F3) | a great block x 10.8–22, y −4 to 5, its top stepped and aslant; a lower block outside it; both under ivy | top 20; 8.5 |
| Boulders | chunky fallen blocks out front, 2–6 tall | 2–6 |
| Wall ring | 35 sandstone blocks 2.7 long, 2.3 deep, 1.6 high, in 1–3 courses, the joints staggered, a few gaps. Round a circle of radius 20 whose middle is straight behind the door (x 4, y −17), from 44° round the back to −226°, so its ends meet F1 and R3 | 0–5 |

**Colours** (sampled from the painting):

| Part | Painted |
|---|---|
| Slab, lit | 168, 119, 80 |
| Slab, in shadow | 108, 80, 51 |
| Door disc | 101, 74, 57 |
| Wall | pale sandstone |
| Grass | 174, 137, 43, warm olive |

The model's base colours: the shrine stone ("brownstone") 150, 112, 82; the wall the harbour light's sandstone,
214, 182, 148.

**Vegetation:**
- Ivy climbs the left edge of the gable from the left blocks to near the apex, in leaf-cube clumps that stand
  out past the outline, as painted.
- Roots: a trunk down the left blocks' front and one down the right front block, each a smooth tube that sways
  as it comes down. At the foot it splits into a fan of roots that crawl over the ground: three buttressed
  main roots and a thinner one, each forking once. None touches the door.
- The yard is warm olive grass (156, 160, 88) inside the wall and out in front, fading to green (128, 162, 92)
  over a 2.5 wide feathered rim; a few orange flowers; thicker tufts round the rocks' feet and inside the wall,
  none on the path through the door.
- A leafy clump on the right front block, small clumps and tufts at the feet.

**Effects:**
- Violet vapour rises from the top of the door's seam as a wisp: two strands of soft dots twisting round each
  other, swaying wider as they climb, up through the lancet (stepping back into it, so the stone above hides
  them) and on to a thin curl above the apex, paler as it goes.
- A soft violet glow hugs the top of the door's rim, with a fainter wash down its left side; the groove's top
  third is faintly violet (128, 100, 255 at half strength), lit from within.
- The four violet ticks on the rim, in the emissive `Rune` grain.

## Meadow: the stone ring

| Front | Back | Distance |
|---|---|---|
| ![Stone ring, front](concepts/ruins/meadow-stone-ring-front.png) | ![Stone ring, back](concepts/ruins/meadow-stone-ring-back.png) | ![Stone ring from a distance](concepts/ruins/meadow-stone-ring-distance.png) |

**What to model:**
- **Mass:** seven craggy standing stones in a ring with yellow lichen marks, two fallen stones, and a flat plinth in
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
| Lowest upright, behind the front right one | 12 | | |
| Big capstone | floats at z 36–50 | | |
| Small capstone | floats at z 32–41 | | |

**Plan** (top-down, about 4 units per character; +x right, +y up; the painting's camera looks down from the top right):

```
                             +y
   . . . . . . . . . . . . . . . . . . . . . . .
   .       S4 (27)      S7 (12)     S6 (25)     .   camera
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
| S7, hidden behind S6 in the painting's view | 125°, r 30 | 11.2 × 7.2, 12 tall | 15° towards 60° |
| Fallen F7, front left | 16°, r 37 | a long slab lying along the ring on its side, 21 long, 9 wide, 7 high, one end a little sunk | |
| Fallen F8, front right | 63°, r 37 | the stump of an upright, 13 wide, 8.4 thick, 8 high | snapped off at 35° |
| Plinth | the middle, a little back (−2.9, −2.6) | an uneven nine-sided slab 28 across the view and 13 deep, its edge 1–1.8 high, grass over its middle | |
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

**Capstones.** Each is a rounded oblong with blunt, square-ish ends. Its top is a broad crown rising to a spine of
two humps, each a short blunt ridge, with a saddle between. Its sides are steep. Underneath, a chamfer runs in to a nearly flat
bottom.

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

The model's base colours: megalith 164, 144, 116; meadow leaves 60, 66, 12 to 172, 160, 32; path (sack) 222,
186, 134 at 0.84; plinth megalith at 0.72.

**Effects:**
- Crimson vapour (`Mist`) wraps each capstone and rises off it, as the vapour concept paints it. The look is
  the user's, tuned live on `/tune.html` (the `stone-ring.vapour.*` knobs in `assets/tune.txt`; see
  docs/art-review.md):
  - A cloud of 240 faint soft dots (r about 3.2, alpha 0.16) sits on a shell 2 out from the stone all round it.
    It circles the stone slowly, each dot fading in and out on its own clock and drifting up into the column.
  - Dots gather along the capstone's top, linger briefly, then draw in to a column of two strands twisting round
    each other. The column climbs 28 (24 over the small capstone), swaying as a wave runs up it, and curls over
    to the painting's right near the top.
  - It turns from rose-crimson at the stone to a pale grey-rose and fades out. It turns and bobs with its
    capstone. The dots face the eye, are drawn back to front by depth, and aren't fogged, so they carry from far
    away.
- There is no seam: the user had the small capstone's crimson seam removed (2026-12-02), so the vapour is the
  ring's whole accent.
- The capstones bob ±0.6 units over 8–10 s and turn slowly.

## As built

### Placement

`sim::ruins` places one ruin per region outside the seat. Ruins are **derived** like the regions, from the
landscape, the seed and the headquarters, and are never saved:
- The save format and the checksum don't change. Old saves gain their ruins on load.
- A ruin is left out if an older save has already built, paved or planted on its footprint.
- The footprint is one step round the centre node, or two for the stone ring.
- Nothing can be built, flagged, paved or planted there, and nothing can remove a ruin.
- Settlers walk round it.

**Choosing the spot.** The site is the best-scoring spot in the region:
- Prefers high ground away from home.
- Avoids flat building grass and ore.
- Needs fairly even ground, and keeps clear of the headquarters and the other ruins.
- Rules relax in three passes if nothing fits.
- The harbour light needs grass with two to four water neighbours, so it stands on the shoreline with open water on one side.

**Names** come from the region root: "the Tower of Hartriren", "the Beacon of Harrola", "the Shrine of Fendola",
"the Stones of Arra" (seed 7). A map with two lakeshore regions gets two harbour lights; the second ("the Beacon of
Arlimor" on seed 7) is variant 1 and takes the second accent (see Shared look).

**Older saves.** Every site chosen stays reserved for the spacing checks, even when an older save's flag, road or
building leaves its ruin out. So what an old save put on one ruin never moves another one.

### Models and effects

Each model is in `live3d::ruins` and built from the house kit (bevelled `hewn` blocks, crags, leaf-cube bushes,
tufts). Ink is drawn round the stone only.

**In the walk** (`walk::ruins`):
- The body is uploaded to the GPU once per kind and accent.
- Each floating piece (tower slab and chip, harbour crystal, the two capstones) is its own buffer. Only its transform moves it: a slow bob and turn, with no re-upload.
- Halos and vapour are soft billboard dots, tinted with the ruin's accent and worked out from the clock each frame.
  The vapour's dots come from `Mist::puffs`, which the map uses too, so it moves the same in both.
  Every ruin's vapour has the stone ring's cloud knobs (`wrap`, `surround`, ...): round a shell the size of its
  source (`Mist::shell`), or for the shrine round the door's rim (`Mist::rim`, limited by `arc`). The harbour's and
  shrine's clouds are off (`wrap = 0`) until their vapour pass is picked.
- The tower's seam and the shrine's door ticks use a new emissive grain (`Rune`). The lit shader draws it unlit.
- Every ruin has walk collision: circles round its masses.
- The stone ring is open in the middle, so you can walk inside it.
- The shrine's opening under the door is open too: you walk through between the legs into the yard. A test walks
  a settler's body straight from in front of the slab to the yard's middle.

**On the overhead map** (`live3d::ruins::for_map`, baked by `art::Art::want_ruins`):
- Each ruin is its walk model baked to a sprite, scaled by `MAP_SCALE` (32 px a node on the map against 18 units a
  node in the walk) so it covers its footprint as in the walk.
- The stone is cut off just under the ground, since the map's ground is flat.
- Each floating piece is its own sprite, and the map bobs it as the walk does.
- Halos and vapour are drawn round them in the accent colour: the vapour from the same `Mist::puffs` as the walk,
  every second dot, rising with the piece it follows.
- The harbour light is baked turned to face its water, in sixteenths of a turn, as in the walk.
- A sprite is baked for each kind, accent and turn the map has, right after the buildings' models. Until then a
  simple drawn stand-in shows.

### Where the models differ from the paintings

- **Watchtower:**
  - The crown is one floating slab plus a small chip, as in the painting.
  - The broken top is a handful of flat-planed chunks; the painting's edge is more ragged and its blocks more finely jointed.
  - The seams' glow onto the stone is a row of faint halos, softer than the painting's.
  - The seam leans out a little over the window block's overhang; the painting's runs dead straight past it.
- **Harbour light:**
  - The model turns its quay side (model +x) to the nearest water, so in play it faces the lake, not the overhead camera.
  - The ring has seven large voussoirs and a broken stub.
  - Seen side-on along the shore, the ring hides the crystal. It shows from the land side and the water side.
  - The painting's wide amber halo is a small glow plus fume rising through the break, as the vapour concept paints it.
- **Shrine:**
  - The arch is two thick slabs: a pointed left gable and a stepped, broken right side.
  - The sealed door is a stone disc in a dark rim with four violet ticks.
  - The slab stands on two legs with a walk-through opening 7.5 tall under the door, so the door sits higher than
    in the painting, right on the lintel.
  - The back of the slab repeats the door (rim and ticks) instead of showing plain stone.
  - The flanking rocks are blockier than the painting's crags.
  - The violet vapour is a two-strand wisp of soft dots, a little brighter and taller than the painted swirl.
  - The wall ring is centred on the gate, as the plan sheet draws it, not off to the painting's right as the
    front painting shows it: the slab is the yard's gate on the ring. So from the painting's view the ring
    hides mostly behind the slab (IoU 0.867 against the painting, 0.903 before).
- **Stone ring:**
  - Seven uprights (the painting shows six from its angle) and two fallen stones.
  - The capstones float over the pairs 1–2 and 3–4.
  - The painting's dark crimson halo is vapour wrapping the capstones and rising off them, as the vapour concept
    paints it. The painting's thin crimson seam on the small capstone is left out at the user's request. The cloud
    is made of soft dots, so up close it reads a little beaded, and the column's top curls the same way on both
    capstones.
  - The lichen is flat yellow four-leaf crosses.

### Screenshots

| Ruin | Painting and model | Four sides |
|---|---|---|
| Watchtower | ![](concepts/ruins-watchtower-lineup.png) | ![](concepts/ruins-watchtower-sides.png) |
| Harbour light | ![](concepts/ruins-harbour-light-lineup.png) | ![](concepts/ruins-harbour-light-sides.png) |
| Shrine | ![](concepts/ruins-shrine-lineup.png) | ![](concepts/ruins-shrine-sides.png) |
| Stone ring | ![](concepts/ruins-stone-ring-lineup.png) | ![](concepts/ruins-stone-ring-sides.png) |

**The watchtower's seam close up:** painting and model.
![Watchtower seam, painting and model](concepts/ruins-watchtower-seam.png)

**The shrine from above:** the slab is the gate on the wall ring, as the plan sheet draws it.
![Shrine from above](concepts/ruins-shrine-top.png)

**First person, seed 7:**
- Up close: ![Ruins up close](concepts/ruins-walk-near.png)
- From a few regions away, above the trees: ![Ruins from a distance](concepts/ruins-walk-far.png)
- The stone ring from behind, its vapour rising from this side too: ![The stone ring from behind](concepts/ruins-walk-ring-back.png)
- The stone ring's vapour: [MP4](concepts/ruins-ring-vapour.mp4); the harbour light's fume: [MP4](concepts/ruins-harbour-vapour.mp4)
- The tower's floating crown: [MP4](concepts/ruins-tower-floating.mp4)

**Second accent:** the Beacon of Harrola (amber) and the Beacon of Arlimor (ice blue), seed 7.
![Two harbour lights](concepts/ruins-walk-harbours.png)

**The shrine's opening,** tall enough to walk through into the yard: ![The shrine's opening](concepts/ruins-walk-shrine-door.png)

**On the overhead map,** baked from the models (tower, stone ring, shrine, and the two harbour lights):
![Ruins on the map](concepts/ruins-map.png)
- The tower's crown bobbing on the map: [MP4](concepts/ruins-map-floating.mp4)

**To look again:**
- `cargo run --release -p roadfolk -- --seed 7 --walk-lineup DIR --ruins` writes the lineups: the painting
  beside the model, the outline overlay, four sides, and a plan from overhead (`ruin-NAME-top.png`).
- `--walk --seed 7 --look-at 56,48` steps into the walk facing the tower. The browser takes `?demo&seed=7&walk&look-at=56,48`.

## Readability at small size

These are general lessons about readability, not art to copy:
- One tall stone profile among low buildings and roads establishes a landmark at a glance.
  [The Settlers (1993), gameplay capture](https://spillhistorie.no/2016/10/27/levende-skjermbilde-the-settlers/)
- Isolated light and dark masses survive reduction against busy grass. Keep the ruin's major gaps readable before
  adding masonry seams. [Warlords II (1993), gameplay capture](https://s3-eu-west-1.amazonaws.com/games.snapshot/810/80037-Warlords2.jpg)
