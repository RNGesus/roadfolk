"""Portable turntable comparisons. No display or GPU needed."""

from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turntable
from test_pngdiff import png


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


if __name__ == "__main__":
    unittest.main()
