"""Windmill sails drawn over a sail-less mill sprite (the image model can't draw them reliably).

The game draws the same geometry every frame with a rotating angle; this module renders a still for the
picker preview. The sails turn in a vertical plane facing the lower left (parallel to the sprite's lit,
left-facing walls), so a circle in that plane projects to the screen through the isometric basis
    across = (0.707, 0.354) per unit,  up = (0, -0.866) per unit.

    python3 tools/sprites/sails.py      # write gen/preview/mill_<k>.png for every mill with a hub
"""

import math
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets" / "buildings"
GEN = ASSETS / "gen"

ACROSS = (0.707, 0.354)
UP = (0.0, -0.866)
CANVAS = (236, 224, 196)
WOOD = (122, 84, 52)
OUTLINE = (46, 32, 22)


def to_screen(hub, a, b):
    """Plane coordinates (a along ACROSS, b along UP) to screen pixels."""
    return (hub[0] + a * ACROSS[0] + b * UP[0], hub[1] + a * ACROSS[1] + b * UP[1])


def blade_polys(hub, radius, angle):
    """Yield (kind, points) polygons for the four sails, kind in {canvas, wood}."""
    for i in range(4):
        th = angle + i * math.pi / 2
        c, s = math.cos(th), math.sin(th)

        def pt(r, t):  # r along the blade, t across it (trailing side)
            return to_screen(hub, r * c - t * s, r * s + t * c)

        w = radius * 0.035
        yield "wood", [pt(0, -w), pt(radius, -w), pt(radius, w), pt(0, w)]
        r0, r1, width = radius * 0.22, radius, radius * 0.24
        yield "canvas", [pt(r0, w), pt(r1, w), pt(r1, width), pt(r0, width)]
        for t in (width / 3, 2 * width / 3, width):
            yield "bar", [pt(r0, t), pt(r1, t)]
        n = 7
        for j in range(n + 1):
            r = r0 + (r1 - r0) * j / n
            yield "bar", [pt(r, w), pt(r, width)]


def hub_poly(hub, radius, n=20):
    return [to_screen(hub, radius * math.cos(2 * math.pi * k / n), radius * math.sin(2 * math.pi * k / n)) for k in range(n)]


def draw_sails(img, hub, radius, angle):
    """Draw onto a PIL RGBA image (anti-aliased by supersampling)."""
    from PIL import Image, ImageDraw

    ss = 3
    layer = Image.new("RGBA", (img.width * ss, img.height * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    scale = lambda pts: [(x * ss, y * ss) for x, y in pts]
    hub_s = (hub[0], hub[1])
    lw = max(2, int(radius * 0.012 * ss))
    polys = list(blade_polys(hub_s, radius, angle))
    for kind, pts in polys:
        if kind == "canvas":
            d.polygon(scale(pts), fill=CANVAS + (235,), outline=OUTLINE + (255,), width=lw)
    for kind, pts in polys:
        if kind == "bar":
            d.line(scale(pts), fill=WOOD + (255,), width=lw)
    for kind, pts in polys:
        if kind == "wood":
            d.polygon(scale(pts), fill=WOOD + (255,), outline=OUTLINE + (255,), width=lw)
    d.polygon(scale(hub_poly(hub_s, radius * 0.08)), fill=WOOD + (255,), outline=OUTLINE + (255,), width=lw)
    img.alpha_composite(layer.resize(img.size, Image.LANCZOS))


def sail_radius(sprite_height):
    return sprite_height * 0.45


def previews():
    from PIL import Image

    manifest = tomllib.loads((ASSETS / "buildings.toml").read_text())
    mill = next(b for b in manifest["building"] if b["id"] == "mill")
    out_dir = GEN / "preview"
    out_dir.mkdir(exist_ok=True)
    for k, hub in mill.get("hubs", {}).items():
        src = GEN / "cut" / f"mill_{k}.png"
        if not src.exists():
            continue
        im = Image.open(src).convert("RGBA")
        r = sail_radius(im.height)
        pad = int(r)
        canvas = Image.new("RGBA", (im.width + 2 * pad, im.height + pad), (0, 0, 0, 0))
        canvas.alpha_composite(im, (pad, pad))
        draw_sails(canvas, (hub[0] + pad, hub[1] + pad), r, math.radians(52))
        canvas = canvas.crop(canvas.getbbox())
        canvas.save(out_dir / f"mill_{k}.png")
        print(out_dir / f"mill_{k}.png")


if __name__ == "__main__":
    previews()
