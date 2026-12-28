# WebGPU in the Roadfolk browser game

The default is WebGL 2. To select WebGPU, build with
`python3 -I tools/web-dev.py --host 127.0.0.1` and open
`/?backend=webgpu&demo&seed=7&warmup=12000&zoom=2.8` on the printed origin.
Press **F** to walk or add `&walk`. Use `?backend=webgl2` for the control.
Only `?backend=auto` can select WebGL 2 on a failed capability check.
A lost device offers a WebGL 2 restart on a new page.

The same Blood simulation, saves, assets and release Wasm drive both
renderers. One WebGPU device bakes, files and samples the colour and
surface atlases, draws the map or walk, composites the UI and presents
to one WebGPU canvas. See the [rendering and transfer design](design.md)
for colour, alpha, depth, cache, failure handling and the Bloodshot shader review.

## Scope and evidence

- The full offline catalogue contains 95 models and 151 poses. The
  separate staged map workload bakes 93 models with 149 poses and
  prepares 536 figure jobs. Just 101 model poses go on that map's sheets.
  The pen animals use Blood figures during play.
- Matched static views cover the map at different zooms, noon and night
  lighting, the palette, stock panel, menu, mills, animals, debug parts,
  the castle and Watchtower, and several first-person views. Motion
  checks use fixed-step frames. A separate scripted repair replaces a
  landmark while the game is running.
- The input check uses the page's actual keyboard and pointer listeners.
  It pauses the game, inspects a legal placement, checks roof picking
  above the HQ's ground tile, resizes the canvas, walks, returns and
  checks the paused save byte for byte.
- Failure checks cover no adapter, loss after setup, loss during baking,
  interruption of the initial crop, and loss or page close during a
  mask read. A pending speed change must appear in the autosave. A
  failed initial crop must leave an earlier save untouched.

## Evaluation in progress

The implementation is available for review. The paired hardware series
and the final visual review are still running. The migration decision
depends on the full catalogue, startup, steady pacing, visible differences
and fallback. Keep WebGL 2 as the default during evaluation.

## Reproduce

Use the [pinned native prerequisites](../../README.md#testing), Blood 0.0.25,
Python with Pillow, Node, agent-browser with Chromium, and a hardware
WebGPU adapter. The example pins the two driver strings for the machine
used here. Supply the identifiers of the same physical GPU on your own
system. A matching vendor alone cannot distinguish adapters on every
multi-GPU machine.

```bash
blood --version
tools/sync-blood-skill.sh --strict
blood pkg fetch
python3 -I tools/web-dev.py --once
ROADFOLK_WASM="$PWD/target/web/native.wasm" node web/test_abi.mjs

mkdir -p target/comparison
run_roadfolk_comparison() {
  python3 -I tools/webgpu/run.py "$@" --expect-gl 'radeonsi renoir' --expect-webgpu gcn-5
}
run_roadfolk_comparison smoke >target/comparison/smoke.jsonl
run_roadfolk_comparison interrupt >target/comparison/interrupt.jsonl
run_roadfolk_comparison verify >target/comparison/verify.jsonl
run_roadfolk_comparison captures --output target/comparison/images >target/comparison/images.jsonl
python3 -I tools/webgpu/pixels.py target/comparison/images
run_roadfolk_comparison motion --scenes map traverse repair --output target/comparison/film >target/comparison/film.jsonl
python3 -I tools/webgpu/pixels.py target/comparison/film
run_roadfolk_comparison captures --save fixtures/saves/dig-economy-0c73355.sav \
  --scenes map --output target/comparison/save >target/comparison/save.jsonl

scenes=(map walk far forest traverse)
run_roadfolk_comparison diagnostics --scenes "${scenes[@]}" >target/comparison/diagnostics.jsonl
run_roadfolk_comparison first --runs 4 >target/comparison/first.jsonl
run_roadfolk_comparison all --runs 4 --scenes "${scenes[@]}" >target/comparison/all.jsonl
python3 -I tools/webgpu/report.py target/comparison/{first,all}.jsonl --csv target/comparison/timings.csv
```

[The runner](../../tools/webgpu/run.py) holds
`/tmp/roadfolk-browser-perf.lock` across each series. It opens a private
Chromium session on a disposable loopback origin, serves the packaged game
and calls the normal host. It checks the input digest on every page. Leave
the build alone during a comparison. The Linux browser arguments add
`--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=native`
to the project's ANGLE GL/EGL hardware setup. These are local test flags.
Normal players use their browser's own support.

- Every navigation creates a new game. No renderer shares a graphics
  context with the other. The guard checks the main canvas, detached
  canvases and OffscreenCanvas before the host loads. A hidden tab,
  unidentified/software adapter, changed device, unexpected context,
  extra GPU device, silent fallback or wrong work count invalidates the run.
- Round zero warms the browser, compiler and driver caches. It stays in
  the page data and is excluded from all medians. Four measured rounds
  alternate the leading backend for each scene. The runner deletes only
  the test origin's sprite database before each cold/warm pair. Both
  paths use the same release inputs. The server serves raw Wasm over
  local HTTP. These numbers cannot predict network download time.
- The catalogue queues both HQs, all ruin kinds, animals and the normal
  models. It allocates the sheets and drains setup before timing geometry
  through pose generation, post-processing, shadow transfer, atlas filing
  and mips. The final fence is a one-pixel GL read or WebGPU queue
  completion. The page data includes separate setup, submission and
  navigation-through-completion times.
- Play uses seed 7, a 64² economy after 12,000 ticks, and a 1280×720 canvas
  at device scale 1. First and ready are navigation to the first returned
  game frame and to the frame that submitted all 93 models and 536 figure
  jobs. Walk also requires the first-person scene. The loading gaps start
  after the first frame and include the last loading frame. Allow three
  seconds to settle, then keep 300 consecutive frame-return gaps. Each
  percentile uses nearest rank within its page. Report the median of page
  statistics, including the per-page maximum. These gaps include CPU,
  queue, browser and refresh effects. They do not measure uncapped GPU
  throughput or physical display time.
- The first-frame-only suite stops before a second frame can delay the
  fence. Diagnostics separately instrument browser APIs, introduce fences
  and count payloads. Storage counts are checked with a readonly transaction
  after the last sample. The reporting script rejects diagnostics, mixed
  builds and incomplete pairs.
- Captures take fixed-step game frames and use browser screenshots to check
  presentation. The motion check takes one PNG every third simulation frame
  before the browser recycles the canvas. Compare the lossless sources
  before cropping and encoding the MP4s. The movement keys are held for
  fixed frame counts. Elapsed-time play can end at slightly different
  camera positions. Only the fixed-step images are matched pixel by pixel.
