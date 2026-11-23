"""Variant picker for the generated building sprites.

    python3 tools/sprites/picker.py page               # write assets/buildings/gen/picker.html
    python3 tools/sprites/picker.py apply 'keep: woodcutter_1 mill_5  redo: armory'

`page` builds a clickable page of every candidate (thumbnails in gen/thumbs/); it shows the current
picks preselected and produces a `keep: ... redo: ...` line. `apply` takes that line, records it in
assets/buildings/picks.toml, keeps the full-size cut-outs in gen/keep/ and exports the game sprites to
assets/buildings/sprites/<id>.png (downscaled, edge colours bled into the transparent area so mipmaps and
linear filtering don't pull in a grey fringe).
"""

import hashlib
import html
import json
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets" / "buildings"
GEN = ASSETS / "gen"
PICKS = ASSETS / "picks.toml"
SPRITES = ASSETS / "sprites"
KEEP = GEN / "keep"
GAME_WIDTH = 360  # max sprite width in pixels; buildings are at most ~320 px wide on screen at max zoom


def variants(bid: str) -> list[Path]:
    files = (GEN / "cut").glob(f"{bid}_*.png")
    files = [f for f in files if re.fullmatch(rf"{re.escape(bid)}_\d+", f.stem)]
    return sorted(files, key=lambda f: int(f.stem.rsplit("_", 1)[1]))


def load_picks() -> dict:
    return tomllib.loads(PICKS.read_text()) if PICKS.exists() else {"keep": {}, "redo": []}


def page() -> None:
    manifest = tomllib.loads((ASSETS / "buildings.toml").read_text())
    picks = load_picks()
    thumbs = GEN / "thumbs"
    thumbs.mkdir(exist_ok=True)
    keep = {k: str(v) for k, v in picks.get("keep", {}).items()}
    rows, stamp = [], []
    for b in manifest["building"]:
        cells = []
        hubs = b.get("hubs")
        for f in variants(b["id"]):
            # Mills: only towers with a known sail hub, shown with the sails the game will draw.
            if hubs is not None and f.stem.rsplit("_", 1)[1] not in hubs:
                continue
            preview = GEN / "preview" / f.name
            src = preview if hubs is not None and preview.exists() else f
            t = thumbs / (f.stem + ".webp")
            if not t.exists() or t.stat().st_mtime < src.stat().st_mtime:
                subprocess.run(["magick", str(src), "-resize", "192x192", "-quality", "88", str(t)], check=True)
            k = f.stem.rsplit("_", 1)[1]
            stamp.append(f"{f.stem}@{int(f.stat().st_mtime)}")
            cells.append(f'<button class="v" data-v="{k}" title="{f.stem}"><img src="{t}" alt="{f.stem}"><span>{k}</span></button>')
        tag = '<em>in game</em>' if b.get("status") == "in-game" else ""
        rows.append(
            f'<section data-id="{b["id"]}" class="{"wide" if len(cells) > 3 else ""} {"kept" if b["id"] in keep else ""}"><header><b>{html.escape(b["name"])}</b>{tag}'
            f'<button class="redo" title="none of these work: regenerate">redo</button></header>'
            f'<div class="vs">{"".join(cells)}</div></section>'
        )
    # Buildings marked redo last time have fresh variants by now, so they start undecided. The stamp
    # keys the page's local storage, so half-done picks survive a reload but not a new generation run.
    state = {"keep": keep, "redo": []}
    version = hashlib.sha1(" ".join(stamp).encode()).hexdigest()[:12]
    out = GEN / "picker.html"
    out.write_text(
        TEMPLATE.replace("%ROWS%", "\n".join(rows))
        .replace("%STATE%", json.dumps(state))
        .replace("%VERSION%", version)
        .replace("%KEPT%", str(len(keep)))
    )
    print(out)


def apply(line: str) -> None:
    keep_part, _, redo_part = line.partition("redo:")
    keep_part = keep_part.replace("keep:", " ")
    manifest = tomllib.loads((ASSETS / "buildings.toml").read_text())
    known = {b["id"] for b in manifest["building"]}
    picks = load_picks()
    keep = {k: v for k, v in picks.get("keep", {}).items() if k in known}
    for tok in keep_part.split():
        bid, _, k = tok.rpartition("_")
        if bid not in known or not (GEN / "cut" / f"{tok}.png").exists():
            sys.exit(f"unknown variant: {tok}")
        keep[bid] = int(k)
    redo = sorted(set(redo_part.split()))
    if unknown := set(redo) - known:
        sys.exit(f"unknown building ids: {', '.join(sorted(unknown))}")
    for bid in redo:
        keep.pop(bid, None)
    SPRITES.mkdir(exist_ok=True)
    KEEP.mkdir(exist_ok=True)
    for bid, k in keep.items():
        shutil.copy(GEN / "cut" / f"{bid}_{k}.png", KEEP / f"{bid}.png")
        export(KEEP / f"{bid}.png", SPRITES / f"{bid}.png")
    for bid in redo:
        (SPRITES / f"{bid}.png").unlink(missing_ok=True)
        (KEEP / f"{bid}.png").unlink(missing_ok=True)
    lines = ["# Chosen sprite variants (tools/sprites/picker.py apply). Kept cut-outs live in sprites/<id>.png.", ""]
    lines += [f"redo = {json.dumps(redo)}", "", "[keep]"]  # top-level keys must precede the table
    lines += [f"{bid} = {keep[bid]}" for bid in sorted(keep)] + [""]
    PICKS.write_text("\n".join(lines))
    missing = sorted(known - set(keep) - set(redo))
    print(f"kept {len(keep)}, redo {len(redo)}, unpicked {len(missing)}: {' '.join(missing)}")


def export(src: Path, dst: Path) -> None:
    """Downscale a cut-out for the game and bleed its edge colours outwards under alpha 0."""
    import numpy as np
    from PIL import Image

    im = Image.open(src).convert("RGBA")
    if im.width > GAME_WIDTH:
        im = im.resize((GAME_WIDTH, round(im.height * GAME_WIDTH / im.width)), Image.LANCZOS)
    a = np.asarray(im, dtype=np.float32)
    rgb, alpha = a[..., :3].copy(), a[..., 3]
    known = alpha > 8
    for _ in range(24):  # grow the colour field one pixel ring at a time
        acc, cnt = np.zeros_like(rgb), np.zeros(alpha.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            k = np.roll(known, (dy, dx), (0, 1))
            acc += np.roll(rgb, (dy, dx), (0, 1)) * k[..., None]
            cnt += k
        grow = ~known & (cnt > 0)
        rgb[grow] = acc[grow] / cnt[grow][:, None]
        known |= grow
    rgb[~known] = rgb[known].mean(axis=0)
    out = np.dstack([rgb, alpha]).round().clip(0, 255).astype(np.uint8)
    Image.fromarray(out, "RGBA").save(dst, optimize=True)


TEMPLATE = """<!doctype html>
<html><head><meta charset="utf-8"><title>Sprite picker</title>
<style>
  :root { color-scheme: light dark; }
  body { margin: 0; font-family: var(--font-sans, system-ui, sans-serif); color: var(--foreground, #ddd); }
  .bar { position: sticky; top: 0; z-index: 2; display: flex; gap: 8px; align-items: center; padding: 8px 0;
         background: var(--background, #111); border-bottom: 1px solid var(--border, #333); }
  .bar textarea { flex: 1; height: 38px; resize: vertical; font: 12px var(--font-mono, monospace);
                  background: var(--code-background, #222); color: inherit; border: 1px solid var(--border, #333);
                  border-radius: var(--radius, 6px); padding: 6px; }
  .bar button, .redo { font: inherit; font-size: 12px; cursor: pointer; border-radius: var(--radius, 6px);
                       border: 1px solid var(--border, #444); background: var(--secondary, #222); color: inherit; padding: 6px 10px; }
  .count { font-size: 12px; color: var(--muted-foreground, #999); white-space: nowrap; }
  main { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); grid-auto-flow: dense; column-gap: 16px; }
  section { padding: 10px 0; border-bottom: 1px solid var(--border, #333); }
  section.wide { grid-column: 1 / -1; }
  body.hide-kept section.kept { display: none; }
  header { display: flex; gap: 8px; align-items: baseline; margin-bottom: 6px; }
  header b { font-size: 14px; }
  header em { font-style: normal; font-size: 11px; color: var(--info, #6af); }
  header .redo { margin-left: auto; padding: 2px 8px; font-size: 11px; }
  section.redone .redo { background: var(--destructive, #a33); color: var(--destructive-foreground, #fff); border-color: transparent; }
  section.redone .vs { opacity: .35; }
  section.done header b::after { content: " \\2713"; color: var(--success, #4c4); }
  .vs { display: flex; flex-wrap: wrap; gap: 6px; }
  .v { position: relative; width: 104px; height: 104px; padding: 4px; cursor: pointer; border-radius: var(--radius, 6px);
       background: #4f8f34; border: 3px solid transparent; }
  .v img { width: 100%; height: 100%; object-fit: contain; transition: transform .12s; }
  .v:hover img { transform: scale(1.5); position: relative; z-index: 1; }
  .v span { position: absolute; left: 4px; bottom: 2px; font-size: 11px; color: #fff; text-shadow: 0 1px 2px #000; }
  .v.on { border-color: var(--primary, #fc3); box-shadow: 0 0 0 2px var(--ring, #fc3); }
</style></head><body class="hide-kept">
<div class="bar">
  <span class="count" id="count"></span>
  <label class="count"><input type="checkbox" id="showkept"> show %KEPT% already kept</label>
  <textarea id="out" readonly></textarea>
  <button id="copy">Copy</button>
</div>
<main>
%ROWS%
</main>
<script>
  const state = %STATE%;
  try { Object.assign(state, JSON.parse(localStorage.getItem("roadfolk-picks-%VERSION%") || "null") || {}); } catch (e) {}
  const out = document.getElementById("out");
  function render() {
    let done = 0, total = 0;
    for (const s of document.querySelectorAll("section")) {
      const id = s.dataset.id, redo = state.redo.includes(id);
      total++;
      s.classList.toggle("redone", redo);
      s.classList.toggle("done", !redo && id in state.keep);
      if (redo || id in state.keep) done++;
      for (const b of s.querySelectorAll(".v")) b.classList.toggle("on", !redo && state.keep[id] === b.dataset.v);
    }
    const keep = Object.entries(state.keep).map(([id, v]) => id + "_" + v).join(" ");
    out.value = "keep: " + keep + (state.redo.length ? "  redo: " + state.redo.join(" ") : "");
    document.getElementById("count").textContent = done + " / " + total + " decided";
    try { localStorage.setItem("roadfolk-picks-%VERSION%", JSON.stringify(state)); } catch (e) {}
  }
  document.addEventListener("click", (e) => {
    const s = e.target.closest("section");
    if (!s) return;
    const id = s.dataset.id;
    if (e.target.closest(".redo")) {
      state.redo = state.redo.includes(id) ? state.redo.filter((x) => x !== id) : [...state.redo, id];
    } else if (e.target.closest(".v")) {
      const v = e.target.closest(".v").dataset.v;
      state.redo = state.redo.filter((x) => x !== id);
      if (state.keep[id] === v) delete state.keep[id]; else state.keep[id] = v;
    } else return;
    render();
  });
  document.getElementById("showkept").onchange = (e) => document.body.classList.toggle("hide-kept", !e.target.checked);
  document.getElementById("copy").onclick = async () => {
    out.select();
    try { await navigator.clipboard.writeText(out.value); } catch (e) { document.execCommand("copy"); }
  };
  render();
</script>
</body></html>
"""

if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "page":
        page()
    elif len(sys.argv) >= 3 and sys.argv[1] == "apply":
        apply(" ".join(sys.argv[2:]))
    else:
        sys.exit(__doc__)
