#!/usr/bin/env python3
"""Compare matched browser screenshots. Save an 8x RGB difference for inspection."""

import argparse
import json
from pathlib import Path


def compare(gl, gpu, output=None):
    from PIL import ImageChops, ImageStat

    if gl.size != gpu.size:
        raise ValueError(f"Different sizes: {gl.size}, {gpu.size}")
    diff = ImageChops.difference(gl.convert("RGB"), gpu.convert("RGB"))
    r, g, b = diff.split()
    channel = ImageChops.lighter(r, ImageChops.lighter(g, b))
    hist = channel.histogram()
    if output:
        diff.point(lambda x: min(255, x * 8)).save(output)
    return dict(pixels=sum(hist), changed=sum(hist[1:]), over2=sum(hist[3:]), over8=sum(hist[9:]),
                over32=sum(hist[33:]), maximum=channel.getextrema()[1],
                meanAbsoluteRGB=sum(ImageStat.Stat(diff).mean) / 3)


def ground(samples):
    """Count pixels that agree on the sampled cell and on each driver's hash across probes."""
    selected = clipped = wraps = coarse = visible = fine = 0
    cells = {}
    for a, b, la, lb, na, nb in samples:
        # Exclude untouched materials, mixed boundary samples and changed
        # cell coordinates. Values at either end of a channel may be clipped.
        if a == na or b == nb or la[:2] != lb[:2] or la[2] != na[0] or lb[2] != nb[0]:
            continue
        selected += 1
        clipped += any(value in (0, 255) for value in la[:2])
        wraps += abs(na[0] - nb[0]) >= 250
        fine += abs(na[2] - nb[2]) >= 250
        if abs(na[1] - nb[1]) > 30:
            coarse += 1
            visible += any(abs(x - y) > 8 for x, y in zip(a, b))
            key = f"{la[0] - 128},{la[1] - 128}"
            cells[key] = cells.get(key, 0) + 1
    if not selected:
        raise ValueError("No matching ground samples")
    return dict(selected=selected, atLimit=clipped, lowerHashAtLeast250=wraps,
                fineAtLeast250=fine, coarseOver30=coarse, coarseOver30AndColourOver8=visible, cells=cells)


def main():
    from PIL import Image

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--ground", action="store_true", help="compare the lattice and noise probe captures")
    args = parser.parse_args()
    if args.ground:
        for scene in ("animals", "walk", "forest"):
            images = []
            for prefix in ("", "lattice-", "noise-"):
                for driver in ("webgl2", "webgpu"):
                    with Image.open(args.directory / f"{prefix}{scene}-{driver}.png") as image:
                        images.append(image.convert("RGB"))
            if len({im.size for im in images}) != 1:
                raise ValueError(f"Different sizes for {scene}")
            samples = zip(*(im.getdata() for im in images), strict=True)
            print(json.dumps({"scene": scene, **ground(samples)}))
        return
    stills = sorted(args.directory.glob("*-webgpu.png"))
    motion = sorted(args.directory.glob("*/webgpu/*.png"))
    if not stills and not motion:
        parser.error("No captures found")
    for path in stills:
        name = path.name.removesuffix("-webgpu.png")
        with Image.open(args.directory / f"{name}-webgl2.png") as gl, Image.open(path) as gpu:
            result = compare(gl, gpu, args.directory / f"{name}-diff.png")
            print(json.dumps({"scene": name, **result}))
    for path in motion:
        scene = path.parent.parent
        with Image.open(scene / "webgl2" / path.name) as gl, Image.open(path) as gpu:
            result = compare(gl, gpu)
            print(json.dumps({"scene": scene.name, "frame": int(path.stem) * 3 + 1, **result}))


if __name__ == "__main__":
    main()
