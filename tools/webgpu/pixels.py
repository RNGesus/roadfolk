#!/usr/bin/env python3
"""Compare matched browser screenshots. Save an 8x RGB difference for inspection."""

import argparse
import json
from pathlib import Path
from PIL import Image, ImageChops, ImageStat


def compare(gl, gpu, output=None):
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    pairs = sorted(args.directory.glob("*-webgpu.png"))
    if not pairs:
        parser.error("No captures found")
    for path in pairs:
        name = path.name.removesuffix("-webgpu.png")
        with Image.open(args.directory / f"{name}-webgl2.png") as gl, Image.open(path) as gpu:
            result = compare(gl, gpu, args.directory / f"{name}-diff.png")
            print(json.dumps({"scene": name, **result}))


if __name__ == "__main__":
    main()
