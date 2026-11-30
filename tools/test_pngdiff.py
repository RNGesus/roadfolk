"""Run with python3 -I tools/test_pngdiff.py."""

from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import pngdiff


def png(rows, channels, filters=None):
    def chunk(name, body):
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    w = len(rows[0]) // channels
    ihdr = struct.pack(">IIBBBBB", w, len(rows), 8, 6 if channels == 4 else 2, 0, 0, 0)
    previous = bytes(len(rows[0]))
    raw = bytearray()
    for row, kind in zip(rows, filters if filters is not None else [0] * len(rows)):
        raw.append(kind)
        for i, value in enumerate(row):
            left = row[i - channels] if i >= channels else 0
            up = previous[i]
            corner = previous[i - channels] if i >= channels else 0
            p = left + up - corner
            paeth = min((left, up, corner), key=lambda x: abs(p - x))
            bias = (0, left, up, (left + up) // 2, paeth)[kind]
            raw.append((value - bias) % 256)
        previous = row
    compressed = zlib.compress(raw)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed[:5])
            + chunk(b"IDAT", compressed[5:]) + chunk(b"IEND", b""))


class PngDiffTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.base = self.root / "base.png"
        self.new = self.root / "new.png"
        self.overlay = self.root / "overlay.png"

    def test_all_filters_and_opaque_rgb_match_rgba(self):
        rows = [bytes((i * j + i * 31 + j * 73) % 256 for i in range(12)) for j in range(5)]
        opaque = [b"".join(bytes(pixel) + b"\xff" for pixel in struct.iter_unpack("3B", row))
                  for row in rows]
        self.base.write_bytes(png(rows, 3, range(5)))
        self.new.write_bytes(png(opaque, 4, reversed(range(5))))
        self.assertEqual(pngdiff.decode(self.base.read_bytes()), (4, 5, opaque))
        self.assertEqual(pngdiff.compare(self.base, self.new, self.overlay).changed, 0)
        self.assertFalse(self.overlay.exists())

    def test_alpha_rgb_and_overlay(self):
        pixel = b"\x06\x09\x0c\xff"
        self.base.write_bytes(png([pixel * 2, pixel * 2], 4))
        self.new.write_bytes(png([pixel + b"\x06\x09\x0c\xf5", b"\x0a\x09\x0c\xff" + pixel], 4))
        diff = pngdiff.compare(self.base, self.new, self.overlay)
        self.assertEqual((diff.changed, diff.percent, diff.squared_error, diff.bbox), (2, 50, 116, (0, 0, 1, 1)))
        self.assertIn("39.5 dB", str(diff))
        _, _, rows = pngdiff.decode(self.overlay.read_bytes())
        dim = b"\x02\x03\x04\xff"
        self.assertEqual(rows, [dim + pngdiff.HIGHLIGHT, pngdiff.HIGHLIGHT + dim])
        with self.assertRaisesRegex(ValueError, "must not overwrite"):
            pngdiff.compare(self.base, self.new, self.new)

    def test_threshold_cli(self):
        self.base.write_bytes(png([b"\xff" * 6], 3))
        self.new.write_bytes(png([b"\xff" * 3 + b"\0" * 3], 3))
        command = [sys.executable, "-I", TOOLS / "pngdiff.py", self.base, self.new]
        failed = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(failed.returncode, 1, failed.stderr)
        self.assertEqual(len(failed.stdout.splitlines()), 1)
        allowed = subprocess.run(command + ["--threshold", "50", "--out", self.overlay], capture_output=True)
        self.assertEqual(allowed.returncode, 0, allowed.stderr)
        self.assertTrue(self.overlay.exists())

    def test_suite_reports_missing_and_changed_shots(self):
        base, new, out = (self.root / name for name in ("base", "new", "diffs"))
        for path in (base / "walk", new / "walk"):
            path.mkdir(parents=True)
        white = png([b"\xff" * 3], 3)
        black = png([b"\x00" * 3], 3)
        for directory in (base, new):
            (directory / "same.png").write_bytes(white)
        (base / "walk" / "changed.png").write_bytes(white)
        (new / "walk" / "changed.png").write_bytes(black)
        (base / "missing.png").write_bytes(white)
        result = subprocess.run([TOOLS / "shots.sh", "compare", base, new, "--out", out],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 3)
        self.assertIn("missing.png: missing from NEW", result.stdout)
        self.assertEqual(list(out.rglob("*.png")), [out / "walk" / "changed.png"])

    def test_sizes_and_malformed_png(self):
        valid = png([b"\xff" * 6], 3)
        for data in (valid[:-1], valid[:-1] + bytes([valid[-1] ^ 1]), b"not PNG"):
            self.base.write_bytes(data)
            with self.assertRaises(ValueError):
                pngdiff.compare(self.base, self.base)
        self.base.write_bytes(valid)
        self.new.write_bytes(png([b"\xff" * 3], 3))
        with self.assertRaisesRegex(ValueError, "sizes differ"):
            pngdiff.compare(self.base, self.new)


if __name__ == "__main__":
    unittest.main()
