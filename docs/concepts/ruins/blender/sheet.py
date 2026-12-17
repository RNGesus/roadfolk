"""After ring.py, run python3 -I docs/concepts/ruins/blender/sheet.py with the same ROADFOLK_TRIAL."""
import os
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out = Path(os.environ["ROADFOLK_TRIAL"])
here = Path(__file__).parent
ink, accent, paper = "#372b26", "#904125", "#faf6ec"
font_dir = Path("/usr/share/fonts/truetype/freefont")
views = ("front", "right", "left")


def label(xy, text, size, colour=ink, face="SansBold", anchor="lm"):
    font = ImageFont.truetype(str(font_dir / f"Free{face}.ttf"), size)
    draw.text(xy, text, font=font, fill=colour, anchor=anchor)


def tile(im, x, y, width):
    pic = im.convert("RGBA").resize((width, width), Image.Resampling.LANCZOS)
    page.paste(pic, (x, y), pic)


def header(title, subtitle):
    label((42, 48), title, 44, face="SerifBold")
    label((43, 95), subtitle, 22, accent, "Sans")
    draw.line((42, 126, page.width - 42, 126), fill="#c6afa0", width=2)


page = Image.new("RGB", (1480, 1490), paper)
draw = ImageDraw.Draw(page)
header("Harbour light   /   Broken crown", "Sandstone study     •     Same cameras, piers, crystal and lighting for both meshes")
for j, view in enumerate(views):
    label((372 + j*380, 162), view.upper(), 19, accent, anchor="mm")
label((1360, 162), "DISTANCE", 17, accent, anchor="mm")
target = Image.open(here.parent / "lakeshore-harbour-light-turnaround.png")
for row, (name, title) in enumerate([("target", "Painting"), ("current", "Game mesh"), ("trial", "Blender")]):
    y = 193 + 397*row
    label((40, y + 184), title, 24)
    for j, view in enumerate(views):
        if row == 0:
            x = [281, 827, 1900][j]
            im = target.crop((x-167, -15, x+167, 319))
        else:
            im = Image.open(out / f"{name}-{view}.png")
        tile(im, 187 + 380*j, y, 370)
        tile(im, 1316, y + 37 + j*103, 88)
    draw.line((42, y + 382, 1438, y + 382), fill="#dccfc0")
label((42, 1413), "Approved geometry: straight upright ellipse in the pier plane (painted side bow and unbroken sides are outdated).", 20, ink, "Sans")
label((42, 1450), "Blender 5.3   /   EEVEE     •     Static mesh comparison with shared study materials. No game effects.", 20, accent, "Sans")
page.save(here / "comparison.png")

page = Image.new("RGB", (1240, 626), paper)
draw = ImageDraw.Draw(page)
header("Sweep study   /   One curved path", "Live3D geometry     •     Seventeen sections along a twelve-unit rise")
for j, (name, title) in enumerate([("plain", "Rectangular section"), ("bevel", "Chamfered corners"), ("twist", "Chamfer + 126° roll")]):
    x = 35 + j*390
    tile(Image.open(out / f"{name}.png"), x, 146, 390)
    label((x+195, 575), title, 24, anchor="mm")
page.save(here / "sweep.png")
