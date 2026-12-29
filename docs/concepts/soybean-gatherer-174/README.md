# Wild soybean gatherer · #174

The gatherer has a square ochre roof with one central chimney. Look for the two baskets hanging in the shade and the picking hook beside the window. The [forester comparison](lineup.png) shows how the buildings read at map zoom 2.8.

![Approved painting and native model](painting-vs-model.png)

The [front painting](gatherer-front.png) sets the silhouette. The [plan and elevations](gatherer-plan.png) use one set of model coordinates. The [turnaround](gatherer-turnaround.png), [rear](gatherer-back.png) and [distance view](gatherer-distance.png) come from the game. The painting contains no effects, so it doubles as the [effects-free reference](gatherer-noeffects.png). See the [prompts](prompts.md) and [original hut](gatherer-baseline.png).

## From the map to the doorstep

The original hut is on the left in each pair. The standing basket sits below the casement on the +X wall. A cantilevered oak rail on the +Y wall supports the hanging pair. The model keeps its own baskets and hook even where no walk yard can fit.

![Map at 2.8](gameplay.png)

![On foot](close.png)

![Door and flag approach](approach.png)

The small plot extends 6.64 units either way from the centre. The plaster walls span 8.2 × 8.2. The eave stands at 7, one unit below a standard house. The chimney reaches 13.14, just above the first mature oak crown. The step spans 3.6 units, centred on the door. Below door height the nearest rack vertex is 0.95 units from the centre of the track. That leaves 0.05 beyond its widest worn edge. The 75° flag approach, ground and collisions are unchanged. The path meets the corner beside the step, as it did on the original hut.

The painting uses four broad pods per basket. The model staggers five smaller ones at different angles to show the seed bulges from both walls. It uses the village's ochre tiles, oak, limestone, plaster, wicker, straw and shoot greens. The basket reference from #176 uses golden straw `#f4cc60`, a green midtone of `#689834` and bright `#b0e848` tips. Looked at end-on, some pods can still read as leaves. The roof hips catch more light than the painted corners.

## Picking and returning

[Watch three seconds of gameplay](gathering.mp4) with the map above the first-person view. In the picking sheet, the map pair comes first and the walk pair second. Each pair shows the old action above the new one. The final column shows the shared return pose.

![One picking cycle and the return](picking.png)

The return sheet shows the original build on the left. A passing settler hides the last few steps in the walk clip. The map follows the worker all the way to the hut.

![Return trip past the flag, before and after](return.png)

The gatherer reaches down with a bare hook, lifts a green pod and draws it over the basket. Both views keep the existing quarter-second steps and the hold on the last frame. Only the worker sprite contains the picked pod. No plant, drop or wildlife change is needed on the grass. On the way home, the raised hand and the load use the normal carrying animation and soybean ware. The worker keeps the straw hat and green shirt. The basket can hide the supporting hand, and the lift is easier to see from the side than from behind.

### With the new ware

The comparisons above use the branch's original ware. This separate integration capture combines the gatherer with the merged #176 ware at `15776610`. Both cameras look at (36,33) on frame 145 of the same return. The green heap clears the hat and the worker's face in both views.

![The shared raw basket on the homeward trip](shared-basket.png)

### Worker atlas

The walk sheet is still 1856 × 1536. Only the unused 576 × 192 region at (1280, 1344) changed. For the offline bake, iterate the walker and worker jobs from `pixfolk.jobs()`, turn each scene by its facing, then call `pixfolk.render_person` with the walk projection enabled. Fit each of the three bodies and the shared shirt mask with `WalkCells.fit`, blit them into that group's four rows and encode the RGBA buffer with `image.png_encode`. This reproduced the old sheet pixel for pixel before adding the gathering poses. The per-group pixel tests cover both projections.

## Review

The user approved the second front painting for modelling. Independent Claude Opus 5.6 reviews passed the revised blockout, the pod shapes, the finished building and the three-second worker clip. The finished building and the worker each scored 4/5 for shipping quality. The action is easiest to see on the side facing the camera. The arm and hook move while the torso stays upright.

## Reproduce the captures

Baseline `2a68eb6d`. Use a native release build on hardware EGL. Add `--screenshot FILE.png` to each still and use a fresh directory for each turntable.

| View | Arguments after `--seed 7` |
| --- | --- |
| Painting and model | `--lineup --kinds WildSoybeanGatherer --zoom 10 --size 1760x1080` |
| Forester comparison | `--lineup --kinds Forester,WildSoybeanGatherer --zoom 2.8 --size 900x500` |
| Turntable | `--walk-lineup DIR --kinds WildSoybeanGatherer --turntable 16 --size 960x800` |
| Flat parts | `--walk-lineup DIR --kinds WildSoybeanGatherer --turntable 8 --size 640x540 --debug-parts` |

For the map use `--demo --seed 7 --warmup 1580 --look-at 35,32 --screenshot-frame 1 --size 1200x900 --zoom 2.8`. For the on-foot captures use `--demo --seed 7 --warmup 1460 --look-at 35,32 --screenshot-frame 360 --size 1200x900 --zoom 2.8`. Add `--walk --look-up 1` and one of `--circle 0,1.05`, `--circle -35,1.10` or `--circle 40,0.96`. The distant view uses `--walk --circle 62,3.8 --look-up -4`.

For the worker use `--demo --seed 7 --warmup 1080 --look-at 37,33 --size 960x640 --screenshot-frame 1 --screenshot-count 180` with `--zoom 2.8` or `--walk`. Columns in the picking stills use frames 46, 61, 76, 91, 106 and 121. For the last second of the walk clip, change the focus to `--look-at 36,33` with `--screenshot-frame 121 --screenshot-count 60` so the worker stays in view on the return. The return still uses frame 145 in both views. The clip stacks the 800 × 324 map crop at (0,132) over the 800 × 374 walk crop at (0,170), sampled at 30 fps. The worker picks at (37,33) from tick 1019 through 1119, returns through (36,33) and (35,33), and reaches home at (35,32) at tick 1138. Both builds end the clip at tick 1140 with checksum `66ab7dcc3185a5a6` and the hut stills at tick 1580 with `476497b58abacd35`.
