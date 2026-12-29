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


def png(rows, channels):
    def chunk(name, body):
        return struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))

    w = len(rows[0]) // channels
    ihdr = struct.pack(">IIBBBBB", w, len(rows), 8, 6 if channels == 4 else 2, 0, 0, 0)
    raw = b"".join(b"\x00" + row for row in rows)
    compressed = zlib.compress(raw)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", compressed[:5])
            + chunk(b"IDAT", compressed[5:]) + chunk(b"IEND", b""))


def capture(directory, frames=4, width=1):
    directory.mkdir()
    for index in range(frames):
        image = png([bytes([10 + index, 30, ord(directory.name[0])]) * width], 3)
        (directory / f"ironmine-{frames:03}-{index:03}.png").write_bytes(image)
    return directory


class TurntableTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Exercise the launcher from another directory as the suite's only
        # build. CI disables cache reuse, so invoking release again is costly.
        with tempfile.TemporaryDirectory() as tmp:
            directory = capture(Path(tmp) / "one view")
            subprocess.run([sys.executable, "-I", TOOLS / "turntable.py", "IronMine", directory.name,
                            "--out", "nested/view.html"], cwd=tmp, check=True, stdout=subprocess.DEVNULL)
            cls.launched = (Path(tmp) / "nested/view.html").read_bytes()
        cls.binary = TOOLS.parent / "target/release/turntable"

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

    def test_launcher_and_binary_produce_the_same_viewer(self):
        self.invoke("IronMine", capture(self.root / "one view"))
        self.assertEqual(self.out.read_bytes(), self.launched)

    def test_mixed_or_incomplete_captures_are_rejected(self):
        first = capture(self.root / "v1")
        self.assertIn("same frame count", self.invoke("IronMine", first, capture(self.root / "v2", 6), code=2))
        self.assertIn("same --size", self.invoke("IronMine", first, capture(self.root / "v3", width=2), code=2))
        (first / "ironmine-004-003.png").unlink()
        self.assertIn("missing or mixed", self.invoke("IronMine", first, code=2))
        self.assertFalse(self.out.exists())

    def test_blind_order_keeps_each_parts_view_with_its_model(self):
        normal = [capture(self.root / "left"), capture(self.root / "right")]
        parts = [capture(self.root / "a"), capture(self.root / "b")]
        self.assertIn("one --parts directory", self.invoke("IronMine", *normal, "--parts", parts[0], code=2))
        key, output = self.invoke("IronMine", *normal, "--blind", "--parts", *parts).splitlines()
        self.assertEqual(output, str(self.out.resolve()))
        if key.startswith(f"A = {normal[1]},"):
            normal.reverse()
            parts.reverse()
        self.assertEqual(key, f"A = {normal[0]}, B = {normal[1]}")
        page = self.out.read_text(encoding="utf-8")
        self.assertNotIn(str(self.root), page)
        self.assertNotIn("/*CAPTURES*/", page)
        data, _ = json.JSONDecoder().raw_decode(page.split("const capture = ", 1)[1])
        self.assertTrue(data["blind"])
        for key, sources in [("images", normal), ("parts", parts)]:
            for urls, directory in zip(data[key], sources, strict=True):
                for url, path in zip(urls, sorted(directory.glob("*.png")), strict=True):
                    prefix, encoded = url.split(",", 1)
                    self.assertEqual(prefix, "data:image/png;base64")
                    self.assertEqual(base64.b64decode(encoded), path.read_bytes())

    def test_invalid_last_frame_never_publishes_a_partial_viewer(self):
        directory = capture(self.root / "current")
        last = directory / "ironmine-004-003.png"
        data = last.read_bytes()
        for case, corrupt in {
            "trailing data": data + b"extra",
            "missing IEND": data[:-12],
            "bad CRC": data[:40] + bytes([data[40] ^ 1]) + data[41:],
        }.items():
            with self.subTest(case=case):
                last.write_bytes(corrupt)
                self.assertIn(f"{last.name}: bad", self.invoke("IronMine", directory, code=2))
                self.assertFalse(self.out.exists())
        self.out.write_bytes(self.launched)
        last.write_bytes(data[:-25])  # Interrupted while writing the last frame.
        self.assertIn(last.name, self.invoke("IronMine", directory, code=2))
        self.assertEqual(self.out.read_bytes(), self.launched)
        self.assertEqual(set(self.root.iterdir()), {directory, self.out})

    def test_cli_options_and_frame_limits(self):
        for kind in ("</script>", "*", ""):
            with self.subTest(kind=kind):
                self.assertIn("model name", self.invoke(kind, self.root, code=2))
        self.assertIn("two for --blind", self.invoke("IronMine", self.root, "--blind", code=2))
        for n in (3, 121):
            self.assertIn("missing or mixed", self.invoke("IronMine", capture(self.root / str(n), n), code=2))
        self.out = self.root / "invalid.txt"
        self.assertIn(".html", self.invoke("IronMine", self.root, code=2))


if __name__ == "__main__":
    unittest.main()
