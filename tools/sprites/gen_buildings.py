"""Generate building sprite candidates from assets/buildings/buildings.toml.

Runs FLUX.2 klein 4B locally (ROCm/CUDA) through diffusers, then cuts the backgrounds out with rembg
(installed via mise, see mise.toml) and writes a labelled contact sheet for picking the keepers.

    PY=~/.unsloth/studio/unsloth_studio/bin/python
    $PY -I tools/sprites/gen_buildings.py                    # every building, 3 variants each
    $PY -I tools/sprites/gen_buildings.py mill bakery -n 4   # just these, 4 variants
    $PY -I tools/sprites/gen_buildings.py --force woodcutter # regenerate existing variants

Output (git-ignored): assets/buildings/gen/{raw,cut}/<id>_<variant>.png and gen/sheet.png.
The model weights are read from the Hugging Face cache; nothing is downloaded or sent anywhere.
"""

import argparse
import glob
import os
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path

os.environ.setdefault("HF_HUB_OFFLINE", "1")

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets" / "buildings"
HUB = Path(os.environ.get("HF_HUB_CACHE", Path.home() / ".cache" / "huggingface" / "hub"))


def load_pipeline():
    import torch
    from diffusers import Flux2KleinPipeline, Flux2Transformer2DModel, GGUFQuantizationConfig

    base = glob.glob(str(HUB / "models--unsloth--FLUX.2-klein-4B" / "snapshots" / "*"))
    gguf = glob.glob(str(HUB / "models--unsloth--FLUX.2-klein-4B-GGUF" / "snapshots" / "*" / "flux-2-klein-4b-Q4_K_M.gguf"))
    if not base or not gguf:
        sys.exit("FLUX.2 klein 4B (base + Q4_K_M GGUF) not found in the Hugging Face cache")
    transformer = Flux2Transformer2DModel.from_single_file(
        gguf[0],
        quantization_config=GGUFQuantizationConfig(compute_dtype=torch.bfloat16),
        config=base[0],
        subfolder="transformer",
        torch_dtype=torch.bfloat16,
    )
    pipe = Flux2KleinPipeline.from_pretrained(base[0], transformer=transformer, torch_dtype=torch.bfloat16)
    pipe.set_progress_bar_config(disable=True)
    return pipe.to("cuda"), torch


def flood_matte(src: Path, dst: Path) -> None:
    """Cut a sprite off the flat, neutral background the prompt asks for.

    A pixel is background if it is neutral grey close to the backdrop colour, or a desaturated, darker,
    bluish grey (the faint cast shadows the model paints despite the prompt) - and only if it is connected
    to the image border through such pixels. The art's dark outlines stop that region, and colourful
    edges without an outline (thatch, foliage, lit wood) are never neutral, so they survive even where
    the background shows through gaps between straws or leaves.
    """
    import numpy as np
    from PIL import Image, ImageFilter
    from scipy import ndimage

    img = Image.open(src).convert("RGB")
    rgb = np.asarray(img, dtype=np.float32) / 255.0
    mx, mn = rgb.max(axis=2), rgb.min(axis=2)
    sat = (mx - mn) / np.maximum(mx, 1e-6)
    lum = rgb @ np.array([0.299, 0.587, 0.114], dtype=np.float32)
    border = np.concatenate([lum[0], lum[-1], lum[:, 0], lum[:, -1]])
    bg = float(np.median(border))
    backdrop = (sat < 0.09) & (np.abs(lum - bg) < 0.10)
    # The model likes to paint a pale, slightly warm sunbeam haze into the top-left corner.
    haze = (sat < 0.16) & (lum > bg - 0.02) & (lum < bg + 0.22)
    shadow = (sat < 0.22) & (lum < bg + 0.03) & (lum > bg - 0.38) & (rgb[..., 2] >= rgb[..., 0] - 0.02)
    labels, _ = ndimage.label(backdrop | haze | shadow)
    edge_labels = np.unique(np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]]))
    background = np.isin(labels, edge_labels[edge_labels > 0])
    # Pull the edge in by a pixel and soften it so no backdrop-coloured halo remains.
    mask = Image.fromarray(np.where(background, 0, 255).astype(np.uint8))
    img.putalpha(mask.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.6)))
    img.save(dst)


def build_prompt(manifest: dict, b: dict, k: int) -> str:
    """Prompt for variant k. A `subject` list holds alternative concepts; the variants cycle through them."""
    subjects = b["subject"] if isinstance(b["subject"], list) else [b["subject"]]
    style = manifest["style"]
    text = style["prompt"].format(subject=subjects[k % len(subjects)], size=manifest["sizes"][b["size"]])
    return " ".join(text.split())


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("ids", nargs="*", help="building ids to generate (default: all)")
    ap.add_argument("-n", "--variants", type=int, default=3)
    ap.add_argument("--first", type=int, default=0, help="first variant index (e.g. add variants 3..5 with --first 3)")
    ap.add_argument("--steps", type=int, default=4, help="denoising steps (klein is distilled for 4)")
    ap.add_argument("--res", type=int, default=1024)
    ap.add_argument("--seed", type=int, default=1000, help="base seed; variant k uses seed + k")
    ap.add_argument("--no-reference", action="store_true", help="prompt only, ignore the style reference")
    ap.add_argument("--ref-split", type=int, metavar="N",
                    help="use the style reference only for variants below N, prompt-only above (compare both)")
    ap.add_argument("--force", action="store_true", help="regenerate variants that already exist")
    ap.add_argument("--skip-cut", action="store_true", help="skip background removal and the contact sheet")
    ap.add_argument("--recut", action="store_true", help="redo background removal for the selected buildings")
    ap.add_argument("--matte", choices=["flood", "rembg"], default="flood",
                    help="flood: key out the flat neutral background connected to the border (default, exact and fast); "
                         "rembg: segmentation model, for images without a clean background")
    args = ap.parse_args()

    manifest = tomllib.loads((ASSETS / "buildings.toml").read_text())
    buildings = manifest["building"]
    known = {b["id"] for b in buildings}
    unknown = set(args.ids) - known
    if unknown:
        sys.exit(f"unknown building ids: {', '.join(sorted(unknown))}")
    todo = [b for b in buildings if not args.ids or b["id"] in args.ids]

    raw_dir, cut_dir = ASSETS / "gen" / "raw", ASSETS / "gen" / "cut"
    raw_dir.mkdir(parents=True, exist_ok=True)
    cut_dir.mkdir(parents=True, exist_ok=True)

    jobs = [
        (b, k, raw_dir / f"{b['id']}_{k}.png")
        for b in todo
        for k in range(args.first, args.first + args.variants)
        if args.force or not (raw_dir / f"{b['id']}_{k}.png").exists()
    ]
    if jobs:
        from PIL import Image

        reference = None
        ref_path = ASSETS / manifest["style"]["reference"]
        if not args.no_reference:
            if not ref_path.exists():
                sys.exit(f"style reference {ref_path} missing (or pass --no-reference)")
            reference = Image.open(ref_path).convert("RGB")

        t0 = time.time()
        pipe, torch = load_pipeline()
        print(f"model loaded in {time.time() - t0:.0f}s; generating {len(jobs)} images "
              "(the first one can take minutes while GPU kernels are compiled)", flush=True)
        for i, (b, k, path) in enumerate(jobs, 1):
            t1 = time.time()
            # Buildings with `reference = false` in the manifest are prompt-only: for some shapes the
            # reference cottage dominates the result no matter what the prompt says.
            use_ref = reference is not None and b.get("reference", True) and (args.ref_split is None or k < args.ref_split)
            extra = {"image": [reference]} if use_ref else {}
            img = pipe(
                prompt=build_prompt(manifest, b, k),
                height=args.res,
                width=args.res,
                num_inference_steps=args.steps,
                generator=torch.Generator("cuda").manual_seed(args.seed + k),
                **extra,
            ).images[0]
            img.save(path)
            print(f"[{i}/{len(jobs)}] {path.name} {time.time() - t1:.1f}s", flush=True)
            (cut_dir / path.name).unlink(missing_ok=True)  # stale cut-out
    else:
        print("all variants exist (use --force to regenerate)")

    if args.skip_cut:
        return

    # Background removal for the selected buildings' raw images without a (fresh) cut-out.
    selected = [p for b in todo for p in sorted(raw_dir.glob(f"{b['id']}_*.png"))]
    pending = [p for p in selected if p.exists() and (args.recut or not (cut_dir / p.name).exists())]
    if pending:
        print(f"removing backgrounds from {len(pending)} images ({args.matte})", flush=True)
        if args.matte == "rembg":
            tmp = ASSETS / "gen" / "pending"
            shutil.rmtree(tmp, ignore_errors=True)
            tmp.mkdir()
            for p in pending:
                shutil.copy(p, tmp / p.name)
            subprocess.run(["mise", "exec", "--", "rembg", "p", "-m", "isnet-anime", str(tmp), str(cut_dir)], cwd=ROOT, check=True)
            shutil.rmtree(tmp)
        for p in pending:
            out = cut_dir / p.name
            if args.matte == "flood":
                flood_matte(p, out)
            subprocess.run(["magick", str(out), "-trim", "+repage", str(out)], check=True)

    # Contact sheet of everything requested, on grass green so cut-out fringes are visible.
    cuts = [str(p) for b in todo for p in sorted(cut_dir.glob(f"{b['id']}_*.png"))]
    if cuts:
        sheet = ASSETS / "gen" / "sheet.png"
        subprocess.run(
            ["magick", "montage", "-label", "%t", *cuts, "-background", "#4f8f34", "-fill", "white", "-pointsize", "18",
             "-tile", f"{max(args.variants, 3) * 2}x", "-geometry", "256x256+10+10", str(sheet)],
            check=True,
        )
        print(f"contact sheet: {sheet}")


if __name__ == "__main__":
    main()
