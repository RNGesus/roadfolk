#!/usr/bin/env python3
"""Pack one or two native model turntables into a portable, offline viewer."""

import argparse
import base64
import json
from pathlib import Path
import re
import secrets
import struct
import zlib

TOOLS = Path(__file__).resolve().parent
SIGNATURE = b"\x89PNG\r\n\x1a\n"
HEADER = struct.Struct(">IIBBBBB")
CHUNK = struct.Struct(">I4s")
U32 = struct.Struct(">I")


def chunks(data):
    """Yield PNG chunks, validating container framing and CRCs without decoding pixels."""
    if not data.startswith(SIGNATURE):
        raise ValueError("not a PNG")
    pos = len(SIGNATURE)
    while pos + 12 <= len(data):
        size, kind = CHUNK.unpack_from(data, pos)
        end = pos + CHUNK.size + size
        if end + U32.size > len(data):
            break
        body = memoryview(data)[pos + CHUNK.size:end]
        if zlib.crc32(body, zlib.crc32(kind)) != U32.unpack_from(data, end)[0]:
            raise ValueError(f"bad {kind!r} checksum")
        pos = end + U32.size
        if kind == b"IEND":
            if size or pos != len(data):
                raise ValueError("invalid IEND")
            return
        yield kind, body
    raise ValueError("truncated PNG or missing IEND")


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


def pack(kind, directories, out, blind=False, parts=None):
    if not re.fullmatch("[a-zA-Z]+", kind):
        raise ValueError("use a model name such as IronMine or PackDonkey")
    if out.suffix.lower() != ".html":
        raise ValueError("the viewer needs an .html extension")
    if len(directories) not in (1, 2) or (blind and len(directories) != 2):
        raise ValueError("choose one or two captures, or two for --blind")
    if parts is not None and len(parts) != len(directories):
        raise ValueError("supply one --parts directory per capture, in the same order")
    order = list(directories)
    if blind and secrets.randbelow(2):
        order.reverse()
        if parts:
            parts = parts[::-1]
    groups = [frames(d, kind) for d in order + (parts or [])]
    if len({len(group) for group in groups}) != 1:
        raise ValueError("choose captures with the same frame count")
    template = (TOOLS / "turntable.html").read_text(encoding="utf-8")
    size = None
    sets = []
    for group in groups:
        images = []
        for path in group:
            data = path.read_bytes()
            try:
                stream = chunks(data)
                header, fields = next(stream, (None, None))
                if header != b"IHDR" or len(fields) != HEADER.size:
                    raise ValueError("missing or malformed PNG header")
                width, height = HEADER.unpack(fields)[:2]
                if not width or not height:
                    raise ValueError(f"invalid PNG dimensions ({width}x{height})")
                dimensions = width, height
                # Check through IEND. A capture interrupted mid-frame can still
                # have a valid header and the right number of files.
                for _ in stream:
                    pass
            except ValueError as error:
                raise ValueError(f"{path}: {error}") from error
            if size is not None and size != dimensions:
                raise ValueError(f"{path}: choose captures with the same --size")
            size = dimensions
            images.append("data:image/png;base64," + base64.b64encode(data).decode("ascii"))
        sets.append(images)
    model = dict(kind=kind, images=sets[:len(order)], blind=blind)
    if parts:
        model["parts"] = sets[len(order):]
    payload = json.dumps(model, separators=(",", ":"))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(template.replace("/*CAPTURES*/null", payload), encoding="utf-8")
    if blind:
        print(f"A = {groups[0][0].parent}, B = {groups[1][0].parent}")
    print(out.resolve())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", help="model name, e.g. IronMine or PackDonkey")
    parser.add_argument("first", type=Path, help="first --walk-lineup DIR --turntable N capture")
    parser.add_argument("second", type=Path, nargs="?", help="optional second capture to compare")
    parser.add_argument("--parts", nargs="+", type=Path, help="matching --debug-parts directories")
    parser.add_argument("--out", type=Path, required=True, help="standalone HTML file")
    parser.add_argument("--blind", action="store_true", help="shuffle A and B and print the key here only")
    args = parser.parse_args()
    directories = [args.first] if args.second is None else [args.first, args.second]
    try:
        pack(args.kind, directories, args.out, args.blind, args.parts)
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
