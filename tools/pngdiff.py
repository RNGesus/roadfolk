#!/usr/bin/env -S python3 -I
"""Compare non-interlaced 8-bit RGB/RGBA PNGs, including alpha. No dependencies."""

import argparse
from dataclasses import dataclass
import math
from pathlib import Path
import struct
import sys
import zlib


SIGNATURE = b"\x89PNG\r\n\x1a\n"
HEADER = struct.Struct(">IIBBBBB")
CHUNK = struct.Struct(">I4s")
U32 = struct.Struct(">I")
PIXEL = struct.Struct("4B")
DIM = bytes(i // 3 for i in range(256))
HIGHLIGHT = b"\xff\x20\xa0\xff"


def chunks(data):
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


def unfilter(kind, row, prev, bpp):
    if kind == 0:
        return row
    if kind == 2:
        return bytes((a + b) & 255 for a, b in zip(row, prev))
    if kind not in (1, 3, 4):
        raise ValueError(f"invalid PNG filter {kind}")
    row = bytearray(row)
    if kind == 1:
        for i in range(bpp, len(row)):
            row[i] = (row[i] + row[i - bpp]) & 255
    elif kind == 3:
        for i in range(len(row)):
            left = row[i - bpp] if i >= bpp else 0
            row[i] = (row[i] + (left + prev[i]) // 2) & 255
    else:  # Paeth: choose the neighbor nearest left + up - upper-left.
        for i in range(bpp):
            row[i] = (row[i] + prev[i]) & 255
        for i in range(bpp, len(row)):
            left, up, corner = row[i - bpp], prev[i], prev[i - bpp]
            dl, du = up - corner, left - corner
            a, b, c = abs(dl), abs(du), abs(dl + du)
            row[i] = (row[i] + (left if a <= b and a <= c else up if b <= c else corner)) & 255
    return row


def scanlines(data):
    stream = chunks(data)
    kind, header = next(stream, (None, b""))
    if kind != b"IHDR" or len(header) != HEADER.size:
        raise ValueError("missing or malformed IHDR")
    w, h, depth, color, compression, filtering, interlace = HEADER.unpack(header)
    if not w or not h or w * h > 40_000_000:
        raise ValueError(f"invalid or oversized PNG ({w}x{h})")
    if depth != 8 or color not in (2, 6) or any((compression, filtering, interlace)):
        raise ValueError("expected a non-interlaced 8-bit RGB/RGBA PNG")
    bpp = 4 if color == 6 else 3
    data_chunks = []
    for kind, body in stream:
        if kind == b"IDAT":
            data_chunks.append(body)
        elif kind == b"tRNS" or (kind[:1].isupper() and kind != b"PLTE"):
            raise ValueError(f"unsupported PNG chunk {kind!r}")
    stride = w * bpp
    expected = (stride + 1) * h
    decoder = zlib.decompressobj()
    raw = decoder.decompress(b"".join(data_chunks), expected + 1)
    if len(raw) != expected or not decoder.eof or decoder.unused_data:
        raise ValueError("invalid PNG image data length")
    if raw[::stride + 1].translate(None, b"\x00\x01\x02\x03\x04"):
        raise ValueError("invalid PNG scanline filter")
    return w, h, bpp, raw


def decode(data):
    w, h, bpp, raw = scanlines(data)
    stride = w * bpp
    rows, prev = [], bytes(stride)
    for pos in range(0, len(raw), stride + 1):
        prev = unfilter(raw[pos], raw[pos + 1:pos + 1 + stride], prev, bpp)
        if bpp == 3:
            rgba = bytearray(b"\xff" * (w * 4))
            for i in range(3):
                rgba[i::4] = prev[i::3]
            rows.append(bytes(rgba))
        else:
            rows.append(bytes(prev))
    return w, h, rows


def write_overlay(path, w, h, scanlines):
    def chunk(kind, body):
        return CHUNK.pack(len(body), kind) + body + U32.pack(zlib.crc32(body, zlib.crc32(kind)))

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(SIGNATURE + chunk(b"IHDR", HEADER.pack(w, h, 8, 6, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(scanlines, level=3)) + chunk(b"IEND", b""))


@dataclass(frozen=True)
class Diff:
    pixels: int
    changed: int = 0
    squared_error: int = 0
    bbox: tuple[int, int, int, int] | None = None

    @property
    def percent(self):
        return 100 * self.changed / self.pixels

    def __str__(self):
        mse = self.squared_error / (4 * self.pixels)
        psnr = f"{10 * math.log10(255 ** 2 / mse):.1f} dB" if mse else "inf"
        return (f"{self.changed}/{self.pixels} pixels differ ({self.percent:.4f}%), "
                f"PSNR {psnr}, bbox {self.bbox or '-'}")


def compare(base, new, out=None):
    def read(decoder, data, path):
        try:
            return decoder(data)
        except (ValueError, zlib.error) as error:
            raise ValueError(f"{path}: {error}") from error

    base_data, new_data = base.read_bytes(), new.read_bytes()
    if base_data == new_data:
        # Validate even identical files, but don't undo the filters in Python.
        w, h, _, _ = read(scanlines, base_data, base)
        return Diff(w * h)
    w, h, before = read(decode, base_data, base)
    new_w, new_h, after = read(decode, new_data, new)
    if (w, h) != (new_w, new_h):
        raise ValueError(f"sizes differ: {w}x{h} vs {new_w}x{new_h}")
    if before == after:
        return Diff(w * h)

    changed = error = 0
    left, top, right, bottom = w, h, -1, -1
    overlay = bytearray()
    opaque = b"\xff" * w
    for y, (p, q) in enumerate(zip(before, after)):
        if out is not None:
            dimmed = bytearray(q.translate(DIM))
            dimmed[3::4] = opaque
        if p != q:
            first, last = w, -1
            for x, (a_px, b_px) in enumerate(zip(PIXEL.iter_unpack(p), PIXEL.iter_unpack(q))):
                if a_px == b_px:
                    continue
                if last < 0:
                    first = x
                last = x
                changed += 1
                r, g = a_px[0] - b_px[0], a_px[1] - b_px[1]
                b, a = a_px[2] - b_px[2], a_px[3] - b_px[3]
                error += r * r + g * g + b * b + a * a
                if out is not None:
                    dimmed[4 * x:4 * x + 4] = HIGHLIGHT
            left, top = min(left, first), min(top, y)
            right, bottom = max(right, last), y
        if out is not None:
            overlay.append(0)  # No PNG filter on this scanline.
            overlay.extend(dimmed)
    if out is not None:
        if out.resolve() in (base.resolve(), new.resolve()) or (
            out.exists() and (out.samefile(base) or out.samefile(new))
        ):
            raise ValueError("diff output must not overwrite an input image")
        write_overlay(out, w, h, overlay)
    return Diff(w * h, changed, error, (left, top, right, bottom))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("--out", type=Path, help="write a highlighted PNG only if pixels differ")
    parser.add_argument("--threshold", type=float, default=0, metavar="PERCENT",
                        help="maximum changed-pixel percentage allowed (default: 0)")
    args = parser.parse_args()
    if not 0 <= args.threshold <= 100:
        parser.error("--threshold must be between 0 and 100")
    try:
        diff = compare(args.base, args.new, args.out)
    except (OSError, ValueError) as error:
        print(f"pngdiff: {error}", file=sys.stderr)
        return 2
    print(diff)
    return int(diff.percent > args.threshold)


if __name__ == "__main__":
    sys.exit(main())
