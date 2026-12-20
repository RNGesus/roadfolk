# The buried sun

Part of #17. The approved front shows a single pavement being excavated beside the ruin. The first signed dig uncovers the left ray. The second brings the sun’s centre into view. The third exposes the full eight rays and the fracture on the right. The original ruin stays as it was.

![Signed milestones in the approved front study](dig-fronts.png)

## Modelling sheet

- Use the third front for the sun and the crack. Only the soil boundary moves. The same three uprights stay planted at the two ends and the shared rear corner.
- One Small footprint measures 13.28 units per side, or 46 world pixels across the map diamond. The posts reach 6.87 units above the base. A carrier stands about 7.5 high, a house eave about 8 and a mature oak about 12.
- In plan the rear joint is at (−5.1, −5.1). Each return spans 10.2 between post centres. The posts are 1.22 square. Two cords hang between them. Each side has two planks 1.34 high. A 2 by 1.82 plaque sits on the right post of a completed dig.
- The floor has no exposed stone sides. The opening is surrounded by a band of earth. The sun spans 11.04 units. Its rays and the plaque use the same motif.
- Samples from the fronts, averaged over small patches, give cap `#CA572D`, shaded board `#8F4D17`, soil `#6D381E`, stone `#F2C38C` and sun `#FCBB48`. Use the shared material palette when finishing.
- The front takes precedence over the plan’s stylised elevations and the side views’ simplified fence joints. The distance study suggests a setting. The actual dig stays below the trees. The no-effects front is identical because there is no glow or motion.

## Blockout

The four columns show the posted tier, arriving timber, the find with a ladder, then the signed landmark. Each new tier keeps the previous opening and shoring. The sign returns only on completion. The player approved A, the deeper cut. The blockout omits bevels, grass, fasteners, cap paint, ropes around the posts and most stone joints.

The native lineup uses `--lineup --kinds DigSite --zoom 5`. Add `--debug-parts` to check the joints. Use `--walk-lineup DIR --kinds DigSite` for all sides and `--dig-test --seed 7 --screenshot PATH.png` for live play. The map bakes the walk poses. All frames share the occlusion of the open floor, posts and ropes so the plaque casts no shadow before signing.

The Dig sites view in `/tune.html` shows all twelve poses. The reveal threshold changes live in play. The mesh depth needs a fresh bake. For native comparisons pass a knob file with `--tune FILE` at launch.

![Blockout showing three tiers and four stages](dig-blockout.png)

[Parts](dig-blockout-parts.png) · [First dig on the map](dig-blockout-gameplay.png) · [First signed cut on foot](dig-blockout-close.png) · [Final dig from four sides](dig-blockout-sides.png)

The initial blockout check failed on sharp corners and small-scale contrast. The second failed on stray pieces of a second ray in the first opening and cuts through the motif. The third independent comparison of the three signed milestones against the paintover passed with scores 5, 5, 4, 3, 5, 4 and 4. At the shapes gate, look at the first rim and the right-hand cracks. Ink, the sun colour and the soil texture need work when finishing.

The approved cut is 0.74 units deep. The alternate used 0.30. Both leave the top of the pavement under the soil. The bank under the site on a slope follows the building footing and can look square at eye level.

## Attachment to the ruin

Click the discovered ruin to stake the cut. The ring and shrine have space in their grounds. The [shrine flag](dig-shrine-gate.png) sits at the end of the entrance path, two rows in front of the arch. The tower and harbour light use an adjoining patch, preferring level ground on the near side. All four keep the centre clear. One road to the ruin’s delivery flag supplies all three digs. The excavation has no separate flag or path. Select the ruin or its dig to see the same bill and progress.

![First signed cut at the shrine, stone ring, watchtower and harbour light, in reading order](dig-attachments.png)

For these four map captures, add `--look-at` with `36,55`, `18,5`, `56,44` or `26,11` respectively to the seed 7 dig test. The four stages use the same site throughout. The test advances to noon for the signed view.
