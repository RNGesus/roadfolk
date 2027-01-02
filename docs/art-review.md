# Art review: how a model or effect gets built and approved

See the [model catalogue](bloodshot-catalogue.md) for priorities, previous passes and review results.

Concepts come from image generation ([imagegen.md](imagegen.md)) and are modelled in code
([painting-to-model.md](painting-to-model.md)). That step kept failing in the same ways:

- The modeller judged its own work. Outline overlap and a glance at screenshots said "close"; the user then found a
  model that looked wrong from the start, or an effect that looked horrible (the stone ring's vapour, 2026-12-02).
- The user was the only real reviewer, and had to put taste into words ("more like vapour swirling up") and
  then guess what to ask for next.
- Each round jumped from painting to finished model with effects, so problems stacked up and were hard to name.
- Concepts were idealised paintings, so they asked for things the renderer can't do (painted wisps from
  soft dots), and nobody found out until the thing was built.

So the work now goes in stages, each checked by an independent reviewer before the user sees it, and the user
**picks** between real renders or **tunes** them live instead of describing fixes.

## 1. Stages, each with a gate

Don't start a stage before the one before it has passed. A problem is cheapest in the stage that makes it.

| Stage | What exists | What the gate checks |
|---|---|---|
| Concept | The image set of [imagegen.md](imagegen.md); the user approves the front. | Identity, mood, part list. |
| Blockout | Masses only: no bevels, vegetation or effects, flat part colours (`--debug-parts`). | Silhouette, proportions, part count and placement, the gaps. `--walk-lineup DIR --ruins` gives the overlay and IoU against the painting. |
| Shapes | Bevels, breakup, vegetation clumps, ink. | Form quality: nothing loaf-like, boxy or noisy; reads at play zoom. |
| Materials | Colours, grains, emissive parts. | Colours against the sampled concept colours, light and shade. |
| Effects | Glow, vapour, motion, with their look in knobs (section 4). | Density, colour, shape and motion against the target; quiet enough. |

At each gate: build, run the independent check (section 5), fix what it finds, and only then show the user a sheet
(section 3) or the tuning page (section 4). The user answers with a pick or a yes/no, and that decision is recorded
in the subject's brief (for ruins, [ruins.md](ruins.md)).

When a user approves a 3D layout, check future changes against that layout. For the
[shrine](ruins.md#shrine-modelling-sheet), use the overhead view to check that the entrance
is centred on the circular yard. The perspective painting hides part of the wall, so a higher
outline overlap can reward a distorted circle.

## 2. Paint over the game, not over an ideal

The first concept sets identity. **Every later target is a paintover of a real capture from the game,** at the
game's camera and in the game's look:

1. Capture the current state: the lineup's "model, as the painting sees it" half, or a walk or map screenshot.
2. Hand that capture to image generation as the locked base. Change only the thing under review ("replace the
   pink cloud over each capstone with …"), and keep the renderer's look: flat-shaded facets, dark ink outlines,
   leaf cubes, the same light. Ask for several distinct takes when the direction is open.
3. Keep the capture and the paintover side by side in `docs/concepts/<set>/`, named
   `<subject>-<view>-paintover-<topic>.png`, with the prompt in `prompts.md` as usual.
4. Build towards the paintover and compare at the same camera: a side-by-side tile on the variant sheet
   (`tools/variants --with`), and `tools/blood run pngdiff.main --release -- BASE NEW` for a pixel diff.

A paintover of the game shows what the engine can reach. If the paintover itself needs something the renderer can't
draw, that comes out before anything is built (see section 6 for the limits of soft-dot vapour).

## 3. Pick, don't describe

When something looks wrong, render real variants and let the user pick:

```sh
FFMPEG=/path/to/ffmpeg tools/variants --view "demo&seed=7&walk&look-at=18,9" \
    --crop 1000:520:100:40 --with docs/concepts/ruins/meadow-stone-ring-vapour.png \
    committed thin-wisps faint-veil single-trail no-vapour
```

- A variant is a knob file in `target/tune-variants/NAME.txt`. It lists only the knobs that differ from the
  committed `assets/tune.txt`, and its first comment line says what it tries; that line becomes its label.
- Make the variants **distinct directions**, not small steps: the current version, three or four different
  ideas, a "none" baseline, and the target tile.
- Every variant is shot natively at the same view and the same moment of the animation, so only the knobs differ.
- The user answers with a name, or "that one, but less of X". The winning values go into `assets/tune.txt`
  and are committed; variant files stay out of the repo.

### Compare mesh data before and after an edit

Use `tools/mesh-report` to check a Bloodshot refactor or a paint pass on
the CPU. Run the same command on the same host before and after editing.

```sh
mkdir -p target
tools/mesh-report Farm CoalMine > target/before.txt
# Edit the models, then run the comparison.
tools/mesh-report Farm CoalMine > target/after.txt
diff -u target/before.txt target/after.txt
```

Each line identifies one mesh with vertex and index counts and separate
SHA-256 hashes for geometry and RGB. Geometry includes positions, normals,
grain codes, UVs, ink IDs, index order, part count and roof height. For an
RGB-only pass use `--geometry-only` on both runs and expect an empty diff.
Check the full report too to see which meshes changed colour.

- A building name includes its extra poses and yard props. `buildings` covers
  all kinds, both headquarters sizes and the Mill rotor and sailcloth.
- `trees` covers map and walk trees, including saplings. `ruins` covers
  both accents on flat ground at the initial stage, including floating parts.

The report covers the generated mesh buffers. Check placement, animation,
lighting, effects and the final look in the game as usual.

### Compare two models through a full turn

The native turntable uses the walk's meshes and lighting. It prepares each model once
and moves the camera round it with the scene held still. Framing depends on the subject
and the viewport, so a change to the roof height leaves the ground in the same place.

Capture a baseline before changing the model. Use a fresh directory for each round.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
target/release/roadfolk --walk-lineup target/ore-v1 \
    --kinds IronMine,CoalMine --turntable 24 --size 960x800 --seed 7
# Edit the model, rebuild, then capture with the same options.
blood build native.main --release -o target/release/roadfolk
target/release/roadfolk --walk-lineup target/ore-v2 \
    --kinds IronMine,CoalMine --turntable 24 --size 960x800 --seed 7
tools/turntable IronMine target/ore-v1 target/ore-v2 --out target/iron.html
```

Open `target/iron.html` directly. Both views move together. Drag to turn, scroll over a
detail to zoom, and Shift-drag or choose **Pan** to move it into view. The arrow keys step
one frame, plus and minus zoom, and Home resets the view. On a narrow screen the views stack.
The file includes its PNGs and works offline. Keep generated files under `target/`.

To see where a part goes behind another, repeat each capture with `--debug-parts`
into a separate directory. Pass these directories in the same order as the lit views.
The **Parts** button keeps the angle, pan and zoom while switching both views.

```sh
tools/turntable IronMine target/ore-v1 target/ore-v2 \
    --parts target/parts-v1 target/parts-v2 --out target/iron.html
```

Colours follow the kit's part IDs, which repeat after 255 and can change between
versions. Separate meshes such as sails, animals and residents keep their usual colours.

For an unobstructed look at the animals, replace `--kinds …` with `--animals`.
This captures the walk's standing and grazing poses without a pen, trees or a carried load.

```sh
target/release/roadfolk --walk-lineup target/herds \
    --animals --turntable 24 --size 960x800 --seed 7
tools/turntable PackDonkey target/herds --out target/donkey.html
```

Choose `Stag`, `Doe`, `GrazingStag`, `GrazingDoe`, `PackDonkey`, `Donkey`, `Foal`,
`Pig` or `Piglet`. Adults and young of one species share a camera. Parts mode applies
only to buildings. Check moving animals with a separate clip from the walk.

The default uses the same pose renderer as the pens. To compare the 3D source
against the drawing seen at eye level, repeat the capture with `--sculpts` in
a second directory. Animals drawn as meshes give the same picture in both modes.

```sh
target/release/roadfolk --walk-lineup target/sculpts \
    --animals --sculpts --turntable 24 --size 960x800 --seed 7
tools/turntable PackDonkey target/sculpts target/herds --out target/pack.html
```

The front is 0°. At 24 frames each step covers 15°. The native capture accepts 4–120 frames.
Use a multiple of eight to include head-on views of each wall. Pass one directory for a
single model, or two with `--blind` for a random A/B order. The key prints only in the terminal.
Keep the seed, size, number of frames and `--warmup` ticks the same for comparisons.
The regular four-view lineup, map at zoom 2.8 and moving gameplay clips still matter.

### Record motion in the running game

Use a fresh output directory and a release build. This records two seconds on foot with
one GPU context. It advances the same simulation, animation clock and camera that make
a single still. The screenshot mode leaves saved games alone.

```sh
target/release/roadfolk --seed 7 --walk --look-at 56,44 --circle 0,5.5 --look-up 22 \
    --dig-stage 3,4 --size 1280x960 --screenshot-frame 360 --screenshot-count 120 \
    --screenshot target/motion/tower.png
ffmpeg -framerate 60 -start_number 1 -i target/motion/tower-%06d.png \
    -vf 'crop=680:840:300:60,fps=30' -c:v libx264 -crf 18 -pix_fmt yuv420p \
    -movflags +faststart -an target/motion/tower.mp4
```

With `--screenshot-count`, the first PNG always has number 000001 and shows the
`--screenshot-frame` you requested. Here, `tower-000120.png` matches a single still
at frame 479, after the location sign has cleared. You can save 2–600 consecutive frames per run at 60 Hz. Adjust the crop
to keep the moving parts and nearby stone in frame. Commit the cropped MP4 with the
review shots. Leave the source frames under `target/`.

For hardware encoding on Linux, choose a VAAPI render node you can access that supports
H.264 encoding. Replace `/dev/dri/renderD128` with that device. The crop and frame rate
conversion happen before upload. If the encoder or device is unavailable, use the
`libx264` command above.

```sh
ffmpeg -vaapi_device /dev/dri/renderD128 -framerate 60 -start_number 1 \
    -i target/motion/tower-%06d.png \
    -vf 'crop=680:840:300:60,fps=30,format=nv12,hwupload' -c:v h264_vaapi -qp 16 \
    -movflags +faststart -an target/motion/tower-vaapi.mp4
ffprobe -v error -count_frames -show_entries \
    stream=codec_type,codec_name,width,height,avg_frame_rate,nb_read_frames,duration \
    target/motion/tower-vaapi.mp4
```

Expect one H.264 video stream at 680×840, with 60 frames at 30 fps over two seconds and no audio.

For a moving camera, or matched before-and-after clips of a landmark, use [`tools/film`](films.md).

## 4. Tune live

Numbers that are a matter of taste (opacity, size, rise, colour mix, sway) live in `assets/tune.txt`, not in
code. Each line is `key = value   # min..max  what it does`. The same values are built into the game as defaults; it
reads the file only when asked to, and then again whenever it changes:

- **In the browser:** run `tools/web-dev` and open the **Private tuning link** printed at startup.
  The embedded game requires WebGPU and a secure context. Use HTTPS or loopback.
  The link's fragment grants write access for that server run. Keep it private; `/tune.html` without the key is
  read-only in a fresh tab. For a different direct address, copy the fragment onto that address's `/tune.html`.
  Use loopback or a trusted encrypted connection when tuning remotely (for HTTPS behind a proxy, pass
  `--tune-origin https://HOST` with the exact browser origin). The game is on the left and the sliders are on the
  right. A slider rewrites `assets/tune.txt`, and the game (opened with `?tune`) picks it up without a rebuild.
  - **Views** are the `@view Name = query` lines of `tune.txt`.
    Picking one opens only the knob sections of the ruin it names ("Watchtower, looking up" opens `watchtower.*`), so
    the page stays short. Keep each model to a handful of knobs.
  - **Variants** flips between the saved sets; **Save** stores the current knobs as a new one.
  - **Send note** appends a note to `target/tune-notes.md`, with the view, the variant and every knob that differs
    from the committed file. Read the notes before the next round.
- **Natively:** `--tune [FILE]` re-reads FILE (default `assets/tune.txt`) whenever it changes.
- **Adding a knob:** add its line to `assets/tune.txt` with a range and a short description, and its default to
  `live3d.ruin_knob` (ruins and portals) or `built_in` in `apps/native/knobs.blood` (everything else). Read it where
  it's drawn, every frame, through the `knob` function that the drawing code is handed, or as a field of the game's
  `Knobs`. The tests fail when a default differs from the file, and when either has a knob that the
  other lacks.

## 5. The independent check

Use a fresh, independent reviewer for each round. For 3D modelling and shading changes,
follow the [`art_review` rule in AGENTS.md](../AGENTS.md#roadfolk-agent-routing)
for the read-only reviewer, effort and what to do if Opus is unavailable.

- Give the reviewer only the pictures and the rubric. Match the camera for the target
  (concept or paintover) and render. Include matched before-and-after views at gameplay
  scale and close up, from several angles where applicable.
- After the last geometry or shading fix, recapture the affected views and clips for review
  and the PR. For a continuous shape, inspect a full turn; for repeating motion, check a full cycle.
- Randomise the A/B labels. Leave out the modeller’s account of the change and how close it is.
- Ask for differences first, with specific examples of changes to the painted style,
  silhouette, highlights and shadows. Then score the rubric.

| # | Rubric item | Score 1–5 |
|---|---|---|
| 1 | Silhouette and proportions against the target | |
| 2 | Part count and placement, gaps under floating parts | |
| 3 | Form quality: nothing loaf-like, boxy, noisy or broken | |
| 4 | Colour and material against the target | |
| 5 | Effects: density, colour, shape and motion against the target; never heavier than it | |
| 6 | Reads at gameplay zoom and from a distance | |
| 7 | Would this pass in a polished, shipped game? | |

**Pass:** no item below 3, and item 7 at 4 or more. The reviewer also gives the five worst problems, ranked, each
with where on the image it is. Fix and re-check up to five rounds. Then report to the user anyway, with the
reviewer's verdict attached. **Never call a stage matching or done when the reviewer failed it.**

## 6. What the reviewer and the user get

- A sheet: target | current | variants, at the same camera, labelled.
- The reviewer's verdict and its top problems.
- What was decided earlier and what is open, with open points as choices between renders, not as questions in prose.
- For motion, a short cropped MP4 from the running game.

**Known limits of the tools, so a target doesn't ask for them:**
- Sparse billboard dots show as beads in narrow wisps (the `thin-wisps` and `single-trail` stone ring trials).
  The [stone ring and shrine passes](ruins.md#applying-the-stone-ring-pass-to-the-shrine) kept the full
  sample count along each curl, tapered its width and used a brush that fades smoothly at its edge.
  Check the curl against sky in motion and against grass at map zoom. Its finest edges still look softer
  than the painted wisps.

## 7. Roles, and what made a round work

The watchtower's 2026-12-04 round (commits `54a915c`–`5a8bc50`) was the first that a blind reviewer preferred on
every part. Earlier rounds plateaued: crown, shaft and base each ran four or five rounds of geometry nudges and all
failed. The working habits below apply across models. For new reviews, follow [section 5](#5-the-independent-check) and the
[current `art_review` rule](../AGENTS.md#roadfolk-agent-routing).

**What helped:**
- **Material and light, not more shape nudges.** The big step came from the surface: a weathered stone grain, light
  bounced into hollows, and openings and fractures cut into the stone instead of applied to it. When geometry rounds
  stop gaining, change the surface.
- **A numbered list of open problems** from the last blind review, each tied to a view, as the brief.
- **Freedom to find problems nobody reported.** The modeller checked views the lineup hides and fixed what it found
  there (striped sills, inner crown faces showing through), and threw away its own changes that didn't help.
- **More views than the front.** The four sides and the 35° walk-up shot exposed the slab gap closing and faces
  showing through.
- **Guardrails:** the other ruins re-rendered pixel-identical, and commits are split into readable chunks.
- **A blind review against the last pushed state.** It caught where the round made things worse (parapet, vein,
  door frame, path), so the round wasn't taken as a win wholesale.

### Historical staffing and usage

The watchtower team divided the work as follows.

| Role | Who | Responsibilities in that round |
|---|---|---|
| Modeller | Codex GPT-6.2 Astra, xhigh | Art changes only: geometry, materials, shaders, effects |
| Reviewer | Claude Opus, medium, fresh each round | Blind A/B review |
| Coordinator | Claude (the main thread) | Baseline renders, review sheets, briefs, docs, tests, lint, commits, pushes, tooling |

The team used a different provider for review. One watchtower round cost about 21% of the
weekly ChatGPT Plus allowance. Two starts hit the five-hour cap within about 25 minutes each.
To conserve that budget, the team recommended a fixed render script, a short brief with
image locations, and a render budget for just the model under review. The advice at the
time was to start one task per round and resume it only if a usage cap interrupted it.
