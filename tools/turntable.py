#!/usr/bin/env python3
"""Pack one or two native building turntables into a portable, offline viewer."""

import argparse
import base64
import json
from pathlib import Path
import re
import secrets
import sys

# Use the same PNG checks as the reference screenshot tool, without decoding pixels.
TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import pngdiff


def frames(directory, kind):
    """Check the count embedded in every filename, even on an interrupted capture."""
    files = sorted(directory.glob(f"{kind.lower()}-???-???.png"))
    if not files:
        raise ValueError(f"{directory}: no turntable for {kind}")
    if not 4 <= len(files) <= 120 or any(
        p.name != f"{kind.lower()}-{len(files):03}-{i:03}.png" for i, p in enumerate(files)
    ):
        raise ValueError(f"{directory}: missing or mixed frames for {kind}, recapture in an empty directory")
    return files


def pack(kind, directories, out, blind=False):
    if not re.fullmatch("[a-zA-Z]+", kind):
        raise ValueError("use a building kind such as IronMine")
    if out.suffix.lower() != ".html":
        raise ValueError("the viewer needs an .html extension")
    if len(directories) not in (1, 2) or (blind and len(directories) != 2):
        raise ValueError("choose one or two captures, or two for --blind")
    groups = [frames(d, kind) for d in directories]
    if len(groups) == 2 and len(groups[0]) != len(groups[1]):
        raise ValueError("choose captures with the same frame count")
    if blind and secrets.randbelow(2):
        groups.reverse()
    template = (TOOLS / "turntable.html").read_text(encoding="utf-8")
    size = None
    sets = []
    for group in groups:
        images = []
        for path in group:
            data = path.read_bytes()
            try:
                chunks = pngdiff.chunks(data)
                header, fields = next(chunks, (None, None))
                if header != b"IHDR" or len(fields) != pngdiff.HEADER.size:
                    raise ValueError("missing or malformed PNG header")
                dimensions = pngdiff.HEADER.unpack(fields)[:2]
                # Check through IEND. A capture interrupted mid-frame can still
                # have a valid header and the right number of files.
                for _ in chunks:
                    pass
            except ValueError as error:
                raise ValueError(f"{path}: {error}") from error
            if size is not None and size != dimensions:
                raise ValueError(f"{path}: choose captures with the same --size")
            size = dimensions
            images.append("data:image/png;base64," + base64.b64encode(data).decode("ascii"))
        sets.append(images)
    payload = json.dumps(dict(kind=kind, images=sets, blind=blind), separators=(",", ":"))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(template.replace("/*CAPTURES*/null", payload), encoding="utf-8")
    if blind:
        print(f"A = {groups[0][0].parent}, B = {groups[1][0].parent}")
    print(out.resolve())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", help="e.g. IronMine")
    parser.add_argument("first", type=Path, help="first --walk-lineup DIR --turntable N capture")
    parser.add_argument("second", type=Path, nargs="?", help="optional second capture to compare")
    parser.add_argument("--out", type=Path, required=True, help="standalone HTML file")
    parser.add_argument("--blind", action="store_true", help="shuffle A and B and print the key here only")
    args = parser.parse_args()
    directories = [args.first] if args.second is None else [args.first, args.second]
    try:
        pack(args.kind, directories, args.out, args.blind)
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
