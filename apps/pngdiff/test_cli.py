"""Black-box checks for the native comparison CLI and screenshot directory runner."""

import hashlib
import json
import os
from pathlib import Path
import runpy
import struct
import subprocess
import tempfile
import unittest
import zlib

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "tools"


def png(rows, channels, filters=None):
    def chunk(name, body):
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    w = len(rows[0]) // channels
    ihdr = struct.pack(">IIBBBBB", w, len(rows), 8, 6 if channels == 4 else 2, 0, 0, 0)
    previous = bytes(len(rows[0]))
    raw = bytearray()
    for row, kind in zip(rows, filters if filters is not None else [0] * len(rows)):
        raw.append(kind)
        if kind == 0:
            raw.extend(row)
            previous = row
            continue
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


def build(entry, name):
    exe = ROOT / "target/release" / name
    exe.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([TOOLS / "blood.py", "build", entry, "--release", "-o", exe], cwd=ROOT, check=True)
    return exe


class PngDiffTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = build("pngdiff.main", "pngdiff")

    def compare(self, code, *options):
        result = subprocess.run([self.exe, self.base, self.new, *options], capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result)
        return result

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
        result = self.compare(0, "--out", self.overlay)
        self.assertEqual(result.stdout.strip(), "0/20 pixels differ (0.0000%), PSNR inf, bbox -")
        self.assertFalse(self.overlay.exists())

    def test_alpha_rgb_and_overlay(self):
        pixel = b"\x06\x09\x0c\xff"
        self.base.write_bytes(png([pixel * 2, pixel * 2], 4))
        self.new.write_bytes(png([pixel + b"\x06\x09\x0c\xf5", b"\x0a\x09\x0c\xff" + pixel], 4))
        out = self.root / "sub dir" / "overlay.png"
        result = self.compare(1, "--out", out)
        self.assertEqual(result.stdout.strip(), "2/4 pixels differ (50.0000%), PSNR 39.5 dB, bbox (0, 0, 1, 1)")
        dim, highlight = b"\x02\x03\x04\xff", b"\xff\x20\xa0\xff"
        self.base.write_bytes(png([dim + highlight, highlight + dim], 4))
        self.new = out
        self.compare(0)

    def test_threshold_cli(self):
        self.base.write_bytes(png([b"\xff" * 6], 3))
        self.new.write_bytes(png([b"\xff" * 3 + b"\0" * 3], 3))
        result = self.compare(1, "--threshold", "49.99")
        self.assertIn("bbox (1, 0, 1, 0)", result.stdout)
        self.compare(0, "--threshold", "50", "--out", self.overlay)
        self.assertTrue(self.overlay.exists())
        for bad in ("-1", "101", "NaN", "inf", "text"):
            self.compare(2, "--threshold", bad)

    def test_display_rounds_ties_to_even_but_threshold_uses_the_exact_percentage(self):
        self.base.write_bytes(png([b"\0" * (128 * 3)], 3))
        self.new.write_bytes(png([b"\xff" * (61 * 3) + b"\0" * (67 * 3)], 3))
        result = self.compare(1, "--threshold", "47.6562")
        self.assertIn("61/128 pixels differ (47.6562%)", result.stdout)
        self.compare(0, "--threshold=47.65625")

    def test_protect_inputs_even_through_links(self):
        white, black = png([b"\xff" * 3], 3), png([b"\0" * 3], 3)
        self.base.write_bytes(white)
        self.new.write_bytes(black)
        hard = self.root / "hard"
        hard.hardlink_to(self.base)
        self.overlay.symlink_to(self.new)
        for out in (self.base, self.new, hard, self.overlay, self.root / "missing/../base.png"):
            self.assertIn("must not overwrite", self.compare(2, "--out", out).stderr)
        self.assertEqual(self.base.read_bytes(), white)
        self.assertEqual(self.new.read_bytes(), black)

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
                                capture_output=True, text=True, env={**os.environ, "PNGDIFF_BIN": str(self.exe)})
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(len(result.stdout.splitlines()), 3)
        self.assertIn("missing.png: missing from NEW", result.stdout)
        self.assertEqual(list(out.rglob("*.png")), [out / "walk" / "changed.png"])

        (new / "same.png").write_bytes(b"damaged")
        result = subprocess.run([TOOLS / "shots.sh", "compare", base, new],
                                capture_output=True, text=True, env={**os.environ, "PNGDIFF_BIN": str(self.exe)})
        self.assertEqual(result.returncode, 2)
        self.assertIn("same.png:", result.stdout)

    def test_sizes_and_malformed_png(self):
        valid = png([b"\xff" * 6], 3)
        broken_chunk = struct.pack(">I", 1) + b"tEXtX" + bytes(4)
        for data in (valid[:-1], valid[:-1] + bytes([valid[-1] ^ 1]), b"not PNG", valid + b"x",
                     valid[:33] + broken_chunk + valid[33:]):
            self.base.write_bytes(data)
            self.new.write_bytes(data)
            self.compare(2)
        self.base.write_bytes(valid)
        self.new.write_bytes(png([b"\xff" * 3], 3))
        self.assertIn("sizes differ", self.compare(2).stderr)


class BrowserPixelsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = build("pngdiff.pixels.main", "pixels")

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def reports(self, *args, code=0):
        result = subprocess.run([self.exe, self.root, *args], capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result)
        if code:
            return result.stderr
        return [json.loads(line) for line in result.stdout.splitlines()]

    def test_runner_validates_stills_sampling_and_motion(self):
        check = runpy.run_path(str(TOOLS / "webgpu/run.py"))["check_capture"]
        first, last = self.root / "00.png", self.root / "59.png"
        # A standard deviation of exactly one in blue qualifies. Alpha is ignored.
        rgb = bytes([20, 30, 40, 20, 30, 42]) * 640
        rgba = bytes([20, 30, 40, 0, 20, 30, 42, 255]) * 640
        first.write_bytes(png([rgb] * 720, 3))
        last.write_bytes(png([rgba] * 720, 4))
        self.assertEqual(check(self.exe, "still", first), "")
        for path in (first, last):
            self.assertEqual(check(self.exe, "sampling", path), hashlib.sha256(rgb * 720).hexdigest())
        with self.assertRaisesRegex(ValueError, "No movement"):
            check(self.exe, "motion", self.root)
        last.write_bytes(png([rgb] * 719 + [rgb[:-1] + b"\x29"], 3))
        self.assertEqual(check(self.exe, "motion", self.root), "")
        last.write_bytes(png([rgb] * 719, 3))
        for mode, path in (("still", last), ("motion", self.root)):
            with self.assertRaisesRegex(ValueError, "expected 1280x720"):
                check(self.exe, mode, path)
        flat = bytes([255, 255, 255, 0, 255, 255, 254, 255]) * 640
        last.write_bytes(png([flat] * 720, 4))
        for mode in ("still", "sampling"):
            with self.assertRaisesRegex(ValueError, "Bad presentation"):
                check(self.exe, mode, last)

    def test_still_and_motion_order_thresholds_and_alpha(self):
        # The first pixel differs only in alpha. The others straddle each cutoff.
        gl = png([bytes(7 * 4)], 4)
        rgb = [(0, 0, 0), (2, 0, 0), (0, 3, 0), (0, 0, 8), (0, 9, 0), (0, 0, 32), (0, 33, 255)]
        gpu = png([b"".join(map(bytes, rgb))], 3)
        for name in ('z "quoted"', "a"):
            (self.root / f"{name}-webgl2.png").write_bytes(gl)
            (self.root / f"{name}-webgpu.png").write_bytes(gpu)
        for driver, data in (("webgl2", gl), ("webgpu", gpu)):
            folder = self.root / "walk" / driver
            folder.mkdir(parents=True)
            for index in ("59", "00"):
                (folder / f"{index}.png").write_bytes(data)
        metrics = dict(pixels=7, changed=6, over2=5, over8=3, over32=1, maximum=255,
                       meanAbsoluteRGB=(2 / 7 + 45 / 7 + 295 / 7) / 3)
        self.assertEqual(self.reports(), [dict(scene="a", **metrics), dict(scene='z "quoted"', **metrics),
                                          dict(scene="walk", frame=1, **metrics), dict(scene="walk", frame=178, **metrics)])
        self.assertEqual(sorted(p.name for p in self.root.rglob("*-diff.png")), ["a-diff.png", 'z "quoted"-diff.png'])

    def test_ground_counts_separate_lattice_and_interpolated_noise(self):
        a, b = (132, 98, 28), (110, 82, 23)
        na, nb = (255, 255, 39), (0, 1, 39)
        la, lb = (127, 127, 255), (127, 127, 0)
        # Repeated coarse difference, exact thresholds, unchanged material,
        # mismatched coordinates and inconsistent hash output.
        samples = [(a, b, la, lb, na, nb),
                   (a, (124, 98, 28), la, lb, na, nb),
                   (a, b, (255, 0, 250), (255, 0, 0), (250, 125, 252), (0, 95, 2)),
                   (na, nb, la, lb, na, nb),
                   (a, b, la, (128, 127, 0), na, nb),
                   (a, b, la, (127, 127, 85), na, nb)]
        scenes = ("animals", "walk", "forest")
        for scene in scenes:
            paths = [self.root / f"{prefix}{scene}-{driver}.png"
                     for prefix in ("", "lattice-", "noise-") for driver in ("webgl2", "webgpu")]
            for path, pixels in zip(paths, zip(*samples)):
                path.write_bytes(png([b"".join(map(bytes, pixels))], 3))
        self.assertEqual(self.reports("--ground"), [
            dict(scene=scene, selected=3, atLimit=1, lowerHashAtLeast250=3, fineAtLeast250=1,
                 coarseOver30=2, coarseOver30AndColourOver8=1, cells={"-1,-1": 2}) for scene in scenes])
        self.assertFalse(list(self.root.glob("*-diff.png")))
        paths[4].write_bytes(paths[0].read_bytes())
        self.assertIn("No matching ground", self.reports("--ground", code=1))
        paths[4].write_bytes(png([bytes(3)], 3))
        self.assertIn("Different sizes", self.reports("--ground", code=1))

    def test_bad_capture_sets(self):
        self.assertIn("No captures found", self.reports(code=2))
        gpu = self.root / "x-webgpu.png"
        gpu.write_bytes(png([bytes(3)], 3))
        gl = self.root / "x-webgl2.png"
        self.assertIn(gl.name, self.reports(code=1))
        gl.write_bytes(png([bytes(6)], 3))
        self.assertIn("Different sizes", self.reports(code=1))
        gl.write_bytes(b"bad")
        self.assertIn("invalid or unsupported PNG", self.reports(code=1))
        gl.write_bytes(gpu.read_bytes())
        (self.root / "x-diff.png").symlink_to(gl)
        self.assertIn("must not overwrite", self.reports(code=1))


if __name__ == "__main__":
    unittest.main()
