"""Portable turntable comparisons. No display or GPU needed."""

from pathlib import Path
import base64
import json
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turntable


def png(rows, channels):
    def chunk(name, body):
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    w = len(rows[0]) // channels
    ihdr = struct.pack(">IIBBBBB", w, len(rows), 8, 6 if channels == 4 else 2, 0, 0, 0)
    raw = b"".join(b"\x00" + row for row in rows)
    compressed = zlib.compress(raw)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed[:5])
            + chunk(b"IDAT", compressed[5:]) + chunk(b"IEND", b""))


class TurntableTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.out = self.root / "view.html"

    def capture(self, name, frames=4, width=1):
        directory = self.root / name
        directory.mkdir()
        for index in range(frames):
            image = png([bytes([10 + index, 30, ord(name[0])]) * width], 3)
            (directory / f"ironmine-{frames:03}-{index:03}.png").write_bytes(image)
        return directory

    def test_viewer_contains_all_frames_and_no_local_paths(self):
        first, second = self.capture("original"), self.capture("new")
        with patch("turntable.secrets.randbelow", return_value=1), patch("builtins.print") as log:
            turntable.pack("IronMine", [first, second], self.out, blind=True)
            log.assert_any_call(f"A = {second}, B = {first}")
        page = self.out.read_text(encoding="utf-8")
        self.assertNotIn(str(self.root), page)
        self.assertNotIn("/*CAPTURES*/", page)
        self.assertIn('"blind":true', page)
        self.assertEqual(page.count("data:image/png;base64,"), 8)

    def test_mixed_or_incomplete_captures_are_rejected(self):
        first = self.capture("v1")
        with self.assertRaisesRegex(ValueError, "same frame count"):
            turntable.pack("IronMine", [first, self.capture("v2", 6)], self.out)
        with self.assertRaisesRegex(ValueError, "same --size"):
            turntable.pack("IronMine", [first, self.capture("v3", width=2)], self.out)
        (first / "ironmine-004-003.png").unlink()
        with self.assertRaisesRegex(ValueError, "missing or mixed"):
            turntable.pack("IronMine", [first], self.out)
        self.assertFalse(self.out.exists())

    def test_blind_order_keeps_each_parts_view_with_its_model(self):
        normal = [self.capture("left"), self.capture("right")]
        parts = [self.capture("a"), self.capture("b")]
        with self.assertRaisesRegex(ValueError, "one --parts directory"):
            turntable.pack("IronMine", normal, self.out, parts=parts[:1])
        with patch("turntable.secrets.randbelow", return_value=1), patch("builtins.print"):
            turntable.pack("IronMine", normal, self.out, blind=True, parts=parts)
        payload = self.out.read_text(encoding="utf-8").split("const capture = ", 1)[1]
        data, _ = json.JSONDecoder().raw_decode(payload)
        for key, sources in [("images", normal), ("parts", parts)]:
            for urls, directory in zip(data[key], reversed(sources), strict=True):
                first = (directory / "ironmine-004-000.png").read_bytes()
                self.assertEqual(base64.b64decode(urls[0].split(",")[1]), first)

    def test_no_html_or_glob_injection_from_kind(self):
        with self.assertRaises(ValueError):
            turntable.pack("</script>", [self.root], self.out)

    def test_interrupted_last_frame_does_not_replace_a_good_viewer(self):
        directory = self.capture("current")
        with patch("builtins.print"):
            turntable.pack("IronMine", [directory], self.out)
        previous = self.out.read_bytes()
        last = directory / "ironmine-004-003.png"
        last.write_bytes(last.read_bytes()[:-25])
        with self.assertRaisesRegex(ValueError, last.name):
            turntable.pack("IronMine", [directory], self.out)
        self.assertEqual(self.out.read_bytes(), previous)

    def test_corrupt_crc_is_rejected(self):
        directory = self.capture("crc")
        last = directory / "ironmine-004-003.png"
        data = bytearray(last.read_bytes())
        data[-1] ^= 0xFF
        last.write_bytes(data)
        with self.assertRaisesRegex(ValueError, f"{last.name}: bad"):
            turntable.pack("IronMine", [directory], self.out)
        self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()
