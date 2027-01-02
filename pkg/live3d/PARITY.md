# Live mesh parity

The original 207-mesh reference run used Rust revision `7fd822c` and Blood 0.0.23 on Linux x86-64. The comparison used local-space triangles before GPU upload. For the sailcloth the reference skipped loading the linen texture, keeping the Rust vertex, normal, UV and index calculations.

[The regression tests](live3d_tests.blood) check vertex and index counts, both bounds corners within 0.00002 model units, finite positions, normals and UVs, index ranges, light references, and building metadata. The scratch comparison also checked the complete vertex and index streams. All 207 meshes matched on index order, part or opacity bytes and material codes.

| Group | Meshes | Vertices | Indices |
| --- | ---: | ---: | ---: |
| Baked buildings and both HQ sizes | 25 | 2,266,802 | 3,280,056 |
| Building poses | 20 | 1,665,989 | 2,424,183 |
| Live mill tower, rotor and cloth | 3 | 107,676 | 155,484 |
| Map and walk trees | 16 | 68,784 | 103,176 |
| Stone heaps | 24 | 130,080 | 169,296 |
| Soil and wheat | 6 | 50,968 | 53,460 |
| Map herd and poses | 48 | 247,584 | 362,304 |
| Walk animal sculpts | 35 | 57,080 | 84,840 |
| Yard clusters | 30 | 137,932 | 190,308 |
| **Total** | **207** | **4,732,895** | **6,823,107** |

The maximum absolute differences per component were 7.63e-06 in position, 1.64e-05 in normal and 0.000128 in UV. The largest distance between corresponding bounds corners was 4.92e-07 model units. Roof mottling differed by one byte level on 374 vertices across the storehouse, woodcutter, fisher, pig farm, donkey breeder and mint, including the mint poses.

## Digs, portals and landmark ruins

An additional run against the Rust builders at `a48a291` used Blood 0.0.23 and Clang 19 on Linux x86-64. The same 53 reference meshes were checked in development and release. Combined with the original run, the fixtures cover 260 meshes, 8,146,246 vertices and 11,579,904 indices.

| Group | Meshes | Vertices | Indices |
| --- | ---: | ---: | ---: |
| Dig shadow and 12 poses | 13 | 291,641 | 426,171 |
| Headquarters arch | 3 | 49,436 | 69,678 |
| Dormant seal | 3 | 12,759 | 16,677 |
| Lit oval | 3 | 24,279 | 33,957 |
| Watchtower | 10 | 386,608 | 501,654 |
| Harbour light | 7 | 316,468 | 451,392 |
| Shrine | 4 | 879,312 | 1,166,592 |
| Stone ring | 10 | 1,452,848 | 2,090,676 |
| **Additional total** | **53** | **3,413,351** | **4,756,797** |

This table records the migration baseline. Restoration retired the 13 excavation meshes.
The woodland shrine now uses Bloodshot for the broken shoulder, terrace and forked root.
Its overgrown mesh has 216,597 vertices and 290,844 indices. The shrine fixtures check
the new mesh in the same four configurations and retain the original bounding boxes.

The Rust capture used the default `dig.depth` of 0.74 and all four stages of each tier. Each portal was sampled on flat ground, in the map bake and on a slope. Each ruin includes the body and every floating piece for both flat-ground accents and for variant 0 baked at 0.67 radians, plus the variant 0 body on a dry slope. The slope callback returns `0.13 * x - 0.04 * y`. Flat harbour captures use lake level zero. The dry pass omits foam.

The scratch comparison checked the full streams in order. Vertex and index counts, all indices, RGBA bytes (including the ink part ID) and material codes matched exactly. The largest distance between corresponding bounding-box corners was 8.53e-06 model units. Maximum component differences were 1.15e-05 for positions, 6.74e-05 for normals and 8.23e-04 for finite UV values. Each Rust watchtower body has 392 NaNs in the unused second UV component of material 22. Blood gives those vertices a finite zero. The highland shader uses the first component for the rim.

The landmark tests check both bounds corners within 0.00002, counts, finite attributes, ordered indices and the weighted part/material sum. Most also check ordered RGBA. The fingerprints start at `0xcbf29ce484222325`. For each u32 index or little-endian RGBA word, XOR the word then multiply by `0x100000001b3` with u64 wrapping. The tests also exercise seed 7 portal anchors before and after the first unlock, shrine access, glow, vapour, motion and sheet filtering.

Blood 0.0.29 accumulates vector dot products in higher precision. With the new math and the hand-written cross product removed, 46 nearly flat quads in the stone ring changed diagonal. The harbour crystal emitted the same painted triangles in a different order. Four well roof vertices lost one level of red. These differences broke byte comparisons without changing the intended artwork.

For those meshes the tests compare area-weighted mean colours of each material group to the pre-upgrade palette (one level per channel). They also check that poses and map transforms preserve the paint within a build. A twisted stone fixture checks that the sides fold outwards without prescribing a diagonal on a flat face.

## Buildings

Counts below are for base meshes after site dressing. The castle uses the enlarged site. The mill tower and both hub-local meshes are drawn live. DigSite uses a separate shadow bake and twelve poses. All 26 simulation kinds are covered.

The [Bloodshot armour](armour.blood) changes the Armory from the original Rust reference of 82,498 vertices and 120,096 indices to the counts below. The site bounds, lamp and smoke emitter are unchanged.

The [Donkey Breeder](donkeys.blood) keeps one post at each paddock corner. Removing four duplicate posts from the Rust mesh subtracts 384 vertices and 528 indices. The pen bounds and gate are unchanged.

The [Farm](farm.blood) shares the yard door jamb with the adjacent window and keeps the taller wheat-fence corner post. The two omitted timbers subtract 192 vertices and 264 indices. Its [thatch](kit_roof.blood) has one lofted sheet per course in place of a bevelled box per bundle. That subtracts 3,379 vertices, adds 24,342 indices and moves the back eaves out by up to 0.25 units. The ridge has a new profile, a flared saddle under crossed spars. The model's overall top stays at 11.028471 because that is the chimney's.

| Model | Vertices | Indices | Extra poses |
| --- | ---: | ---: | ---: |
| Bakery | 75,639 | 110,349 | 5 |
| Forester | 51,761 | 74,085 | 0 |
| Woodcutter | 43,644 | 62,724 | 0 |
| Sawmill | 59,510 | 86,418 | 0 |
| Toolmaker | 54,398 | 78,648 | 0 |
| Storehouse | 77,787 | 112,443 | 0 |
| Quarry | 24,129 | 32,313 | 0 |
| Fisher | 43,855 | 62,475 | 0 |
| Hunter | 53,152 | 76,716 | 0 |
| Well | 56,572 | 82,728 | 5 |
| Farm | 104,570 | 145,812 | 0 |
| PigFarm | 42,126 | 60,588 | 0 |
| Slaughterhouse | 90,653 | 133,029 | 0 |
| Brewery | 89,550 | 130,368 | 0 |
| DonkeyBreeder | 46,957 | 67,503 | 0 |
| CoalMine | 37,434 | 49,176 | 0 |
| IronMine | 37,038 | 48,636 | 0 |
| GoldMine | 36,642 | 48,240 | 0 |
| GraniteMine | 34,360 | 45,930 | 0 |
| IronSmelter | 127,873 | 185,925 | 4 |
| Armory | 81,768 | 123,840 | 0 |
| Mint | 81,048 | 117,330 | 6 |
| Headquarters (Castle) | 455,795 | 672,519 | 0 |
| WorksOffice | 59,748 | 86,970 | 0 |
| DigSite | 19,089 | 27,927 | 12 |
| Headquarters (Large) | 400,302 | 589,158 | 0 |
| Mill | 106,588 | 153,852 | 0 |
| rotor | 960 | 1,440 | 0 |
| sailcloth | 128 | 192 | 0 |

## Nature and animals

The [Bloodshot trunks, roots and branches](tree_wood.blood) change the tree counts
below. The original Rust totals at the top of this page remain historical. The
crown layouts, leaf colours, model bounds and growth thresholds are unchanged.

Each row sums the indicated meshes, including all facings and poses for animals. Each map herd species has four facings with a planted frame and two stride poses. Each walk sculpt was checked at frames 0 through 4, including the grazing frame for deer.

| Models | Meshes | Vertices | Indices |
| --- | ---: | ---: | ---: |
| Map oaks including sapling | 4 | 11,147 | 20,700 |
| Map pines including sapling | 4 | 19,788 | 32,832 |
| Walk oaks including sapling | 4 | 15,635 | 27,432 |
| Walk pines including sapling | 4 | 19,788 | 32,832 |
| Stone heap 0, sizes 0–3 | 4 | 22,048 | 28,584 |
| Stone heap 1, sizes 0–3 | 4 | 21,952 | 28,488 |
| Stone heap 2, sizes 0–3 | 4 | 22,408 | 28,944 |
| Stone heap 3, sizes 0–3 | 4 | 20,992 | 27,528 |
| Stone heap 4, sizes 0–3 | 4 | 21,064 | 27,600 |
| Stone heap 5, sizes 0–3 | 4 | 21,616 | 28,152 |
| Soil | 1 | 960 | 1,320 |
| Wheat stage 0 | 1 | 3,888 | 3,888 |
| Wheat stage 1 | 1 | 5,832 | 5,832 |
| Wheat stage 2 | 1 | 7,128 | 7,776 |
| Wheat stage 3 | 1 | 14,904 | 15,552 |
| Wheat stage 4 | 1 | 18,256 | 19,092 |
| Map pig | 12 | 49,200 | 72,288 |
| Map piglet | 12 | 49,200 | 72,288 |
| Map donkey | 12 | 74,592 | 108,864 |
| Map foal | 12 | 74,592 | 108,864 |
| Walk doe | 5 | 7,480 | 11,220 |
| Walk stag | 5 | 9,000 | 13,500 |
| Walk pack donkey | 5 | 11,480 | 17,040 |
| Walk pig | 5 | 6,080 | 8,940 |
| Walk piglet | 5 | 6,080 | 8,940 |
| Walk donkey | 5 | 8,480 | 12,600 |
| Walk foal | 5 | 8,480 | 12,600 |

## Yards

Clusters follow walk slot order. All 30 stay inside their declared clearance radius.

| Cluster | Vertices | Indices |
| --- | ---: | ---: |
| WoodcutterFirewoodRack | 3,368 | 4,248 |
| WoodcutterSawhorse | 1,106 | 1,440 |
| WoodcutterStumps | 1,464 | 1,926 |
| FisherNetFrame | 4,332 | 5,442 |
| FisherCatch | 9,328 | 13,092 |
| FisherOarsAndReeds | 5,004 | 6,894 |
| BakeryGardenBed | 5,296 | 6,876 |
| BakeryOvenWoodAndBench | 3,260 | 4,338 |
| BakerySupplyBarrels | 7,728 | 11,196 |
| ToolmakerCoalAndIron | 6,336 | 8,934 |
| ToolmakerTimberAndWheel | 4,940 | 6,834 |
| ToolmakerQuenchRack | 4,680 | 6,672 |
| QuarryDressedBlocks | 3,512 | 4,608 |
| QuarryMasonTrestle | 5,074 | 7,194 |
| QuarryStoneSled | 4,464 | 6,354 |
| ForesterNursery | 11,528 | 15,792 |
| ForesterPottingBench | 4,760 | 6,396 |
| ForesterWaterButt | 4,204 | 5,928 |
| SawmillPlanks | 2,400 | 3,312 |
| SawmillLogs | 1,448 | 1,800 |
| SawmillBladeStand | 2,412 | 3,258 |
| HunterGameRack | 4,240 | 5,976 |
| HunterDressingTable | 4,236 | 5,994 |
| HunterPacking | 3,596 | 4,758 |
| WellTrough | 3,488 | 5,052 |
| WellPails | 4,920 | 6,468 |
| WellBarrels | 5,264 | 7,632 |
| FarmSheaves | 9,500 | 12,522 |
| FarmBales | 2,048 | 2,892 |
| FarmGrain | 5,568 | 8,352 |
