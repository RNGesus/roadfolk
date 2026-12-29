# How the browser renderer works

[Results and reproduction](README.md) · [Host and Wasm contract](../../web/README.md)

## One device from the baker to the screen

Both renderers load the same `nativeweb` Wasm, assets and Blood simulation.
By default the host loads the [GPU platform](../../web/gpu/platform.js),
asks for a hardware adapter and requests one device. If preparation fails
before the game opens, the host selects WebGL 2. The strict `?backend=webgpu`
option disables this fallback. With WebGPU the game claims one `webgpu` canvas. The
staged game, screenshots and review sheets use the same path. A common JS
module handles Wasm memory views and the raw event queue. Native Linux
still links the GLES implementation. The extra imports in
[platform](../../pkg/platform/resident.blood) are reached only on Wasm.

1. **Bake.** Blood still builds meshes, fits cameras, selects the sun and
   the 24 sky directions, evaluates poses, and constructs shadow data.
   Blood selects [named programs](../../web/gpu/programs.js) at shader
   creation. Their entry points are authored in WGSL. A 4× MSAA sun pass
   and resolved sky tiles feed the lit pass. Texture copies place the
   640² sky tiles. Separate lit and part/depth targets are twice the
   sprite dimensions on each axis.
2. **Finish a pose.** [Two compute passes](../../web/gpu/post.wgsl)
   apply part boundaries, reduce 2×2 samples, straighten alpha, sharpen,
   ink silhouettes and extract surface data. Byte truncation follows the
   Blood operations. The work writes a padded RGBA8 colour picture and,
   when needed, a padded surface picture. The pose keeps eight replicated
   edge pixels on every side. The CPU retains anchors, dimensions, pens,
   emitters, shadows, animation metadata and handles.
3. **File and filter.** A complete model owns all its pictures in pose
   order. The existing Blood shelves choose UVs. Filing copies pictures
   on the device, including on growth and repack. A completed prefix can
   be displayed while the remainder bakes. A retiring ruin releases its
   previous pictures when its replacement is complete. Changed rectangles
   propagate outwards through all mip levels. Source and destination
   views name disjoint levels of the same texture.
4. **Map.** The renderer draws terrain, roads, shadows, models and surface
   weathering, animation, people, animals, plans and effects. The live
   mill has its own moving shadow and body. Earlier mills in view use
   cells on a shared page. The mill at rest for the palette and construction
   sites uses a GPU crop. Bloom, blur, grading and the HUD finish the
   frame. Menu maps, status panels and text use the same canvas.
5. **Walk.** The [walking shaders](../../web/gpu/walk.wgsl) handle the sky,
   depth, terrain, animated models, foliage, ruin occlusion, shadows,
   contacts, particles and placement. The scene resolves to an opaque
   presentation before the HUD. Blood still owns scene construction,
   visibility, retained chunks, picking, movement and simulation.

Offscreen targets keep the row order expected by the existing UVs. The
vertex shaders adjust Y and map GL clip depth to WebGPU's range. Pipeline
winding follows the target. The contact pass multiplies destination RGB
by one minus source RGB and preserves destination alpha. WebGPU's canvas
fill convention puts some horizontal HUD edges on the opposite pixel at
an exact half-pixel tie. The font and solid-colour vertices break those
ties by 1/256 pixel on screen. The build palette fell from 2,738 to 135
pixels over an 8/255 channel difference in the matched 1280×720 pair.
Stock and menu counts stayed unchanged.

[Command submission](../../web/gpu/commands.js) copies each draw's uniforms
into an aligned range. A later uniform change cannot affect a previously
encoded draw. Streamed vertices and indices are copied out of Wasm before
the import returns, then uploaded together at submission or when the
stream grows. Old buffers and textures stay valid until submission.
The renderer does not retain Wasm views across allocations or promises.

## What crosses the device boundary

| Path | Direction and purpose |
| --- | --- |
| Meshes and scene | CPU → GPU for indexed mesh buffers, streamed vertices and indices, draw uniforms, generated shadow maps, figures, glyphs, menu maps and artwork such as sailcloth. |
| New poses | GPU → GPU for sky tiles and padded pictures into the two sheets. Post-processing and mip generation execute on the device. Raw framebuffer read imports throw on this path. |
| Mill at rest | GPU → CPU once for four 32-bit bounds. A compute pass unpremultiplies and crops on the GPU. |
| Picking | GPU → CPU for one bit per newly needed texel at alpha ≥128. The mask batch deduplicates instances, includes each pose and pads storage offsets to the adapter's alignment. Cached CPU pictures can supply their own masks. |
| Optional persistence | GPU → CPU for cacheable missing model interiors. Transfers have 256-byte row pitches. Blood encodes the compact pixels with the existing metadata and checksum. The drawing bank continues to use its original device pictures. |
| Cache hits | CPU → GPU from a previously stored sprite through the normal shelf upload. A repack may upload these again. Late, unavailable or rejected records take the ordinary bake path. |
| Verification only | Final sheets, mips, screenshots and film frames leave the GPU for comparison. GL timings use a four-byte completion read. WebGPU uses queue completion. |

[Persistence](../../web/gpu/persistence.js) uses at most three active
transfers and 24 MiB of staging buffers. Busy slots leave keys queued
for later slices. Before staging, check whether a record arrived while
the model was baking. That can save a readback even if the record arrived
too late to skip the bake. A record already returned and rejected by the
Blood decoder remains eligible for repair. Mapping may finish out of order.
Completion can only
supply an optional write for that key. It cannot change which model the
player sees or the order in which the bank accepts cache hits. Abort,
quota failure or a disappeared tab can leave a cold record for next time.

Crop and mask reads are different. The game needs their results for
placement or the next input. The host waits **between** Wasm calls.
The first read finishes before `roadfolk_ready`. The masks belong to the
frame just drawn and are consumed before the next input batch. A close
during that wait uses the most recent complete set of masks, delivers
queued input and invokes the game's normal quit handling. No JSPI,
shared memory or busy polling is required.

## Why the pictures match as closely as they do

- **Sky visibility.** [The earlier experiment](https://github.com/RNGesus/roadfolk/blob/674e33c75d542a4ddb7210a38bb9d3c61792f283/docs/webgpu-resident/pipeline.md)
  used a GL probe. This renderer makes a fixed compatibility choice.
  On the reference GL driver, views 6, 12 and 18 sample the right edge
  of the preceding row. The WGSL uses explicit integer arithmetic for
  those three cells. On the same release catalogue, using a regular
  six-column grid instead increased the number of colour pixels differing
  by more than 8 from 10,685 to 265,122. Surface differences stayed at
  1,061. GL implementations with other rounding can differ from this
  reference. No device identification or GL call selects the rule.
- **Cache history.** A skipped bake can leave differently sized targets
  in the rig and change interpolation in a later soil picture. WebGPU
  allocates the exact required dimensions for each job and reuses an
  exact fit. The staged renderer files each newly completed prefix in
  order. This prevents a different set of cache hits within a 20 ms
  slice from changing the shelf positions or the point of repack.
  Capture mode keeps the existing whole-batch packing. The separate
  [WebGL scheduling issue](https://github.com/RNGesus/roadfolk/issues/191)
  remains open.
- **Depth and materials.** Keep the painted material, coverage and
  depth rules. Coplanar parts can still exchange a few pixels and
  change ink lines. [Castle sill work](https://github.com/RNGesus/roadfolk/pull/190)
  is open and outside this branch. The [wider geometry audit](https://github.com/RNGesus/roadfolk/issues/192)
  is also open. No geometry, light direction, global depth bias or
  simulation rules changed to improve the comparison.
- **Floating-point noise.** The same `fract`-based material function appears
  in both languages. At the lattice point (−1, −1, 0), evaluating the
  product with the decimal constants gives about 8488.9981. Rounding
  each operation to single precision can give 8489.0. The fractional
  part then jumps from almost one to zero. [Ground probes](ground-and-picking.md)
  subsequently showed that jump under the lineup animals on the reference
  device. The result does not establish the cause of other shifted facets.
  Replacing the noise function would change the reference artwork.

## Bloodshot shader review

The upstream sources examined were from
[Anomaly Bloodshot at 43c4445](https://github.com/anomalyco/bloodshot/tree/43c44453433f67cad85a317160c778c6e806de51/src/linux).
The [MIT notice](../../web/gpu/LICENSE) travels in the static build.
The standalone compilation checks below used Chromium's WebGPU compiler.
An include that needs the rest of Bloodshot can be valid in its original program.

| Upstream candidate | Browser result and decision |
| --- | --- |
| [stamp/mips](https://github.com/anomalyco/bloodshot/blob/43c44453433f67cad85a317160c778c6e806de51/src/linux/stamp/mips.wgsl.inc) | Compiles alone. Reused the area-weighted box footprint for non-power-of-two levels. [Roadfolk's adaptation](../../web/gpu/mips.wgsl) uses filtered regions, a four-load fast path for even sizes and RGBA8 level views. It avoids packing and unpacking a separate half-float storage bank. A general footprint can straddle three rows and three columns. |
| [geometry](https://github.com/anomalyco/bloodshot/blob/43c44453433f67cad85a317160c778c6e806de51/src/linux/geometry.wgsl.inc) | Compiles alone. The warp and child paths manually sample image data. Their records, four-tap interpolation and level selection would replace the existing mesh and sampler contract. The sprite path draws procedural discs. The triangle path expects packed storage records. Keep the existing indexed quads, UVs and hardware mip sampling. |
| [display](https://github.com/anomalyco/bloodshot/blob/43c44453433f67cad85a317160c778c6e806de51/src/linux/display.wgsl.inc) | Needs shared parameters including `p`. Its premultiplied layers, linear-to-sRGB transfer, tone response, optional grain and dither would change the picture. Keep Roadfolk's code-value averaging, straight-alpha atlas, premultiplied live targets and original composite. Surface channels are data. |
| [trace/gpu](https://github.com/anomalyco/bloodshot/tree/43c44453433f67cad85a317160c778c6e806de51/src/linux/trace/gpu) | Light, closure, texture and detail snippets depend on helpers such as `sq`, `unit`, `texelAt` and `hash32`. Their scene/closure tables, ray texture differentials, probe weights and physical shading would require new data and a different material response. Keep the existing painted light, occlusion and material functions shared between the baker and walk. |

The reusable part was the mip footprint. No complete upstream shader fit
unchanged. The cost comparison here concerns operations and data layouts.
The hardware comparison measures the complete Roadfolk backends only.
