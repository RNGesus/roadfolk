"""Portable turntable comparisons. No display or GPU needed."""

from pathlib import Path
import base64
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

TOOLS = Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
from blood import release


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
    @classmethod
    def setUpClass(cls):
        cls.binary = release("turntable.main", "turntable")

    def invoke(self, *args, code=0):
        env = dict(os.environ, ROADFOLK_TURNTABLE_TEMPLATE=str(TOOLS / "turntable.html"))
        result = subprocess.run([self.binary, *args, "--out", self.out], cwd=self.root, env=env,
                                text=True, capture_output=True)
        self.assertEqual(result.returncode, code, result)
        return result.stderr if code else result.stdout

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
        key = self.invoke("IronMine", first, second, "--blind").splitlines()
        self.assertIn(key[0], [f"A = {first}, B = {second}", f"A = {second}, B = {first}"])
        self.assertEqual(key[1], str(self.out.resolve()))
        page = self.out.read_text(encoding="utf-8")
        self.assertNotIn(str(self.root), page)
        self.assertNotIn("/*CAPTURES*/", page)
        self.assertIn('"blind":true', page)
        self.assertEqual(page.count("data:image/png;base64,"), 8)

    def test_mixed_or_incomplete_captures_are_rejected(self):
        first = self.capture("v1")
        self.assertIn("same frame count", self.invoke("IronMine", first, self.capture("v2", 6), code=2))
        self.assertIn("same --size", self.invoke("IronMine", first, self.capture("v3", width=2), code=2))
        (first / "ironmine-004-003.png").unlink()
        self.assertIn("missing or mixed", self.invoke("IronMine", first, code=2))
        self.assertFalse(self.out.exists())

    def test_blind_order_keeps_each_parts_view_with_its_model(self):
        normal = [self.capture("left"), self.capture("right")]
        parts = [self.capture("a"), self.capture("b")]
        self.assertIn("one --parts directory", self.invoke("IronMine", *normal, "--parts", parts[0], code=2))
        key = self.invoke("IronMine", *normal, "--blind", "--parts", *parts).splitlines()[0]
        if key.startswith(f"A = {normal[1]},"):
            normal.reverse()
            parts.reverse()
        self.assertEqual(key, f"A = {normal[0]}, B = {normal[1]}")
        payload = self.out.read_text(encoding="utf-8").split("const capture = ", 1)[1]
        data, _ = json.JSONDecoder().raw_decode(payload)
        for key, sources in [("images", normal), ("parts", parts)]:
            for urls, directory in zip(data[key], sources, strict=True):
                for url, path in zip(urls, sorted(directory.glob("*.png")), strict=True):
                    self.assertEqual(base64.b64decode(url.split(",")[1]), path.read_bytes())

    def test_no_html_or_glob_injection_from_kind(self):
        for kind in ("</script>", "*", ""):
            self.assertIn("model name", self.invoke(kind, self.root, code=2))

    def test_interrupted_last_frame_does_not_replace_a_good_viewer(self):
        directory = self.capture("current")
        self.invoke("IronMine", directory)
        previous = self.out.read_bytes()
        last = directory / "ironmine-004-003.png"
        last.write_bytes(last.read_bytes()[:-25])
        self.assertIn(last.name, self.invoke("IronMine", directory, code=2))
        self.assertEqual(self.out.read_bytes(), previous)
        self.assertEqual(set(self.root.iterdir()), {directory, self.out})

    def test_corrupt_crc_and_trailing_data_are_rejected(self):
        directory = self.capture("crc")
        last = directory / "ironmine-004-003.png"
        data = bytearray(last.read_bytes())
        for corrupt in [data + b"extra", data[:-12], data[:40] + bytes([data[40] ^ 1]) + data[41:]]:
            last.write_bytes(corrupt)
            self.assertIn(f"{last.name}: bad", self.invoke("IronMine", directory, code=2))
            self.assertFalse(self.out.exists())

    def test_cli_options_and_frame_limits(self):
        self.assertIn("two for --blind", self.invoke("IronMine", self.root, "--blind", code=2))
        for n in (3, 121):
            self.assertIn("missing or mixed", self.invoke("IronMine", self.capture(str(n), n), code=2))
        self.out = self.root / "invalid.txt"
        self.assertIn(".html", self.invoke("IronMine", self.root, code=2))

    def test_launcher_preserves_relative_paths_and_template_from_another_cwd(self):
        directory = self.capture("one view")
        result = subprocess.run([sys.executable, "-I", TOOLS / "turntable.py", "IronMine", directory.name,
                                 "--out", "nested/view.html"], cwd=self.root, text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result)
        self.invoke("IronMine", directory)
        self.assertEqual((self.root / "nested/view.html").read_bytes(), self.out.read_bytes())


if __name__ == "__main__":
    unittest.main()
