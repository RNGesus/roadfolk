#!/usr/bin/env -S python3 -I
"""Render art-knob variants side by side, so a reviewer picks one instead of describing a fix.

    python3 -I tools/variants.py [--view QUERY] [--crop W:H:X:Y] [--with IMAGE] [--out FILE] VARIANT...

Each VARIANT is `committed` (assets/tune.txt as committed), a name in target/tune-variants/ (as the
/tune.html page of tools/web-dev.py saves them), or a knob file. A variant's knobs go over the committed
ones. Every variant is a native screenshot of the same view at the same moment of the animation
(`--tune FILE --screenshot`), cropped, labelled with its name and the first comment line of its file,
and tiled three to a row. `--with IMAGE` adds a reference tile first, e.g. the concept to match.

QUERY is a game URL query as /tune.html shows it (default: the stone ring up close on seed 7).
See docs/art-review.md. Needs ffmpeg on PATH (or FFMPEG=path) and Blood 0.0.26.
"""

import argparse
import concurrent.futures
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from capture import ROOT, capture_binary, capture_env

TUNE = ROOT / "assets" / "tune.txt"
VARIANTS = ROOT / "target" / "tune-variants"
WORK = ROOT / "target" / "variant-shots"
KNOB = re.compile(r"^\s*([\w.-]+)\s*=\s*([^#\s]+)")
FONTS = ["/usr/share/fonts/truetype/freefont/FreeSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf",
         "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
TILE = 800


def knobs(text):
    found = {}
    for line in text.splitlines():
        m = KNOB.match(line)
        if m:
            try:
                found[m.group(1)] = float(m.group(2))
            except ValueError:
                pass
    return found


def committed():
    run = subprocess.run(["git", "show", "HEAD:assets/tune.txt"], cwd=ROOT, capture_output=True, text=True)
    return run.stdout if run.returncode == 0 else TUNE.read_text()


def variant(name):
    """(label, about, knob text) of a variant name or file."""
    if name == "committed":
        return name, "assets/tune.txt as committed", ""
    path = VARIANTS / f"{name}.txt"
    if not path.is_file():
        path = Path(name)
    if not path.is_file():
        sys.exit(f"no variant {name!r} (not in {VARIANTS.relative_to(ROOT)}/ and not a file)")
    text = path.read_text()
    about = next((line.lstrip("# ").strip() for line in text.splitlines() if line.startswith("#")), "")
    return path.stem, about, text


def query_args(query):
    args = []
    for pair in filter(None, query.lstrip("?").split("&")):
        key, _, value = pair.partition("=")
        if key == "tune":
            continue
        args.append(f"--{key}")
        if value:
            args.append(value)
    return args


def drawtext(text, y, size):
    text = text.replace("\\", "\\\\").replace(":", "\\:").replace("'", "’").replace("%", "\\%")
    font = next((f"fontfile={f}" for f in FONTS if Path(f).is_file()), "font=Sans")
    return f"drawtext={font}:text='{text}':x=12:y={y}:fontsize={size}:fontcolor=white:box=1:boxcolor=black@0.6:boxborderw=6"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("variants", nargs="+")
    ap.add_argument("--view", default="demo&seed=7&walk&look-at=18,9")
    ap.add_argument("--size", default="1200x750")
    ap.add_argument("--crop", help="W:H:X:Y of each screenshot to keep")
    ap.add_argument("--with", dest="reference", help="an image to show first, e.g. the concept")
    ap.add_argument("--out", default=str(WORK / "sheet.png"))
    ap.add_argument("--jobs", type=int, default=3)
    args = ap.parse_args()

    ffmpeg = os.environ.get("FFMPEG") or shutil.which("ffmpeg")
    if not ffmpeg and shutil.which("mise"):
        installed = subprocess.run(["mise", "which", "ffmpeg"], cwd=ROOT, capture_output=True, text=True)
        if installed.returncode == 0:
            ffmpeg = installed.stdout.strip()
    if not ffmpeg:
        sys.exit("ffmpeg not found: put it on PATH or set FFMPEG")
    exe = capture_binary()
    env = capture_env(exe)
    shots = WORK / "shots"
    shots.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=shots) as tmp:
        render(args, exe, env, ffmpeg, Path(tmp))


def render(args, exe, env, ffmpeg, shot_dir):
    base = knobs(committed())
    shots, unique = [], {}
    for name in args.variants:
        label, about, text = variant(name)
        values = {**base, **knobs(text)}
        tune = "".join(f"{key} = {values[key]}\n" for key in sorted(values))
        # One game per distinct input. Preserve every label and tile position,
        # even when different files have the same stem or the same settings.
        if tune not in unique:
            file = shot_dir / f"{len(unique)}.tune.txt"
            file.write_text(tune)
            unique[tune] = (label, file, shot_dir / f"{len(unique)}.png")
        shots.append((label, about, *unique[tune][1:]))

    def shoot(shot):
        label, file, png = shot
        cmd = [str(exe), *query_args(args.view), "--size", args.size, "--tune", str(file), "--screenshot", str(png)]
        run = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True)
        if run.returncode or not png.is_file():
            sys.exit(f"{label}: {' '.join(cmd)} failed:\n{run.stdout}{run.stderr}")

    print(f"Rendering {len(shots)} variants of ?{args.view} ({len(unique)} distinct settings) …", flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        list(pool.map(shoot, unique.values()))

    # Keep the individual files available to reviewers. Compose from the
    # private copies so a concurrent sheet cannot change this one's inputs.
    used = set()
    for label, _, file, png in shots:
        stem = label
        index = 1
        while stem in used:
            index += 1
            stem = f"{label}-{index}"
        used.add(stem)
        for src, suffix in ((file, ".tune.txt"), (png, ".png")):
            copy = shot_dir / "export"
            shutil.copyfile(src, copy)
            dest = shot_dir.parent / (stem + suffix)
            copy.replace(dest)
        print(f"  {label}: {dest}", flush=True)

    tiles = []
    if args.reference:
        tiles.append((Path(args.reference), "target", "what to match", False))
    tiles += [(png, label, about, True) for label, about, _, png in shots]
    w, h = map(int, args.size.split("x"))
    if args.crop:
        w, h = map(int, args.crop.split(":")[:2])
    th = round(h * TILE / w / 2) * 2
    inputs, filters = [], []
    for i, (png, label, about, crop) in enumerate(tiles):
        inputs += ["-i", str(png)]
        # A game shot's alpha is whatever the blending left in the framebuffer, which the window
        # ignores: drop it, or the vapour comes out blended with the sheet's background.
        chain = ["format=rgb24"] if crop else []
        chain += [f"crop={args.crop}"] if crop and args.crop else []
        chain += [f"scale={TILE}:{th}:force_original_aspect_ratio=decrease", f"pad={TILE}:{th}:(ow-iw)/2:(oh-ih)/2:color=0x26201a",
                  drawtext(label, 10, 26)]
        if about:
            chain.append(drawtext(about[:90], 48, 17))
        filters.append(f"[{i}]{','.join(chain)}[t{i}]")
    n, cols = len(tiles), min(3, len(tiles))
    layout = "|".join(f"{(i % cols) * TILE}_{(i // cols) * th}" for i in range(n))
    stack = "".join(f"[t{i}]" for i in range(n))
    filters.append(f"{stack}xstack=inputs={n}:layout={layout}:fill=0x26201a" if n > 1 else f"{stack}null")
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([ffmpeg, "-loglevel", "error", "-y", *inputs, "-filter_complex", ";".join(filters), "-frames:v", "1", str(out)], check=True)
    print(f"Sheet: {out}")


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as error:
        sys.exit(str(error))
