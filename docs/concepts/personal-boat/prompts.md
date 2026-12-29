# Personal boat · #218

## skiff-front.png

Create a single original painted game asset concept on transparent background. A tiny one-person wooden river skiff viewed isometrically from 30 degrees above, three-quarter angle, raised sharp prow in lower left and short flat transom in upper right. About 2.45 times as long as wide. Warm high sunshine from viewer left. Charming early 90s European road-building strategy game illustration. Hand painted gouache, rich warm hues, deliberately chunky planar bevels, bold dark brown inked silhouette, little drybrush scuffs. Design for readability when small. No people, oars, sail, gear, scenery, lettering, shadow underneath, waves or water. A compact but elegant clinker hull sweeping up towards the bow, three overlapping warm chestnut and honey plank strakes, dark tarred waterline and dark oak rib knees inside, thick golden raised gunwales with a narrow faded brick-red painted stripe directly below on both sides. One broad low honey board bench spanning the middle, lengthwise plank floor. At bow a short dark square oak stem with a chamfered bright endgrain top, two turns of thick wheat-coloured rope wrapped round it, and a small triangular wooden foredeck immediately behind. A few dark forged iron nailheads. No extra decoration. Empty open interior. Large centered subject with ample transparent padding, full boat visible.

## Model and captures

The skiff is about 6.03 walk units long and 2.45 wide. The rail rises from 0.90 amidships to 1.18 at the bow. The highest point is the end grain of the stem at 1.477 above drawn water. Two turns of rope mark the heading below the player's 2.6-unit eye. The hull uses the fisher's warm planks, a narrow red stripe and dark oak ribs. The rope wraps the stem like the copper bands around the harbour light’s posts.

- [Painting and model](lineup.png) pairs the concept with the walk mesh on the water.
- [Gameplay](game.png) shows launch, turning and the landing prompt at the original −5° pitch.
- [Looking down](close.png) shows the foredeck and footwell at two pitches.
- [Hull](angles.png) and [banks](banks.png) use an external camera for inspection. The last row of the bank comparison is back on foot.
- [Crossing](crossing.mp4) follows the player in the native game at 30 fps. The crop keeps the bow and the Q prompts in view.

For the comparison, both runs used the seed 2 preview at 1280 × 800 with in-memory saves. The stand-in comes from `2cce828c`. A temporary native test drove Q, a left and right turn, W, a look down and back up, Q to land at (21, 6), then W on foot. For the external views only, the test moved the viewing camera after the game prepared the frame. The camera orbit and input script are absent from the game.

```sh
target/release/roadfolk --seed 2 --walk --look-at 17,6 --circle -90,1 --look-up -5 --dig-stage 1,4 --size 1280x800
```
