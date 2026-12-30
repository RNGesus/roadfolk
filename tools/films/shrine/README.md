# Woodland shrine · Bloodshot film study

A standalone, silent eight-second film from Roadfolk revision `b8ca748`, seed 7, shrine at 36,55.
Watch the [matched comparison](../../../docs/concepts/ruins/woodland-shrine-renderers.mp4) with Roadfolk on the left and Bloodshot on the right.
The scene and exporter are versioned here. Regenerate the mesh and texture locally.
The game itself has no dependency on the studio.

## Render in Bloodshot

Set up [Bloodshot](https://github.com/anomalyco/bloodshot/tree/e883e63dcbfd97fd748c684e29caae4e3e78e107) at `e883e63dcbfd97fd748c684e29caae4e3e78e107` and its matching Blood 0.0.23 toolchain and packages. Place `shrine.blood` under `src/examples/flagship/` in that studio workspace. Use its normal native build settings and compile the entry point `bloodshot.shrine.main`. On this Linux host the build used Clang 22, wgpu-native 29.0.1.1 and FFmpeg. For standard installations with the studio's system dependencies configured, build from its root and run from this directory.

```sh
blood build bloodshot.shrine.main --release -o target/shrine
```

Set STUDIO to the absolute path of the studio checkout. In this directory, run the following commands. The first generates the inputs from the local game checkout.

```sh
./export/regenerate.sh "$(cd ../../.. && pwd)"
BLOODSHOT_TRACE=wgpu "$STUDIO/target/shrine" --still seal.png --at f83
BLOODSHOT_TRACE=wgpu ./render.sh
```

The script writes `target/films/shrine/shrine.mp4` under the game checkout in eight 30-frame ranges. The sequences use absolute frame numbers. FFmpeg joined them with stream copy.

## What matches

The shot uses the revised overgrown woodland shrine from the walk. The 96,948 triangles, their normals, nine camera poses, cubic interpolation, 40° vertical field of view, 240 frame times and 16:10 framing follow the game study. The export rotates Roadfolk's Z-up scene into Bloodshot's Y-up frame. Tree and quarry meshes near the gate, terrain heights, petals and the worn approach also come from the game.

## What changes

Bloodshot uses its own materials, ray-traced light, diffuse probes, contact shadows, animated mist volumes and grade. It traces three samples per pixel with one bounce, one probe iteration and three denoising passes. The seed is fixed. The game uses its own ink pass, procedural surface shading, atmosphere and particle effects. The studio scene approximates foliage transmission and stone grain, remaps some vertex colours, samples the ground on a two-unit grid and approximates distant scenery. It does not duplicate every terrain decal or lighting cue.

## Capture inputs

The source under `export/` rebuilds the mesh from Roadfolk. Rerun `export/regenerate.sh` after model changes with the absolute path to the Roadfolk root. It uses a temporary copy of the game so it can expose the private shrine_approach mesh locally. This step uses only Blood 0.0.26 and the standard shell tools. The script outputs shrine.bin and mineral.rgba next to this README. No additional image assets or network calls are required for an already provisioned studio.

The procedural pigment reads the original seed-4113 noise samples from
`export/shrine/noise.f64le`, not a pre-rendered texture. These little-endian
doubles are four standard normal lattices (8×7, 26×12, 63×59, 165×165) and
55 uniform coordinate pairs, in row-major order from a single NumPy
`default_rng(4113)` stream. They pin the random input independently of
the installed libraries. Blood does the interpolation, nearest-site distances,
shading, geometry grouping and packing. Both outputs matched the previous
export byte for byte at 9f00ea25.
