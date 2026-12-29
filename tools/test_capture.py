"""Run with python3 -I tools/test_capture.py."""

import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parent
GAME = """#!%s
import json, os, sys
with open(os.environ["CAPTURE_RECORD"], "a") as fh:
    fh.write(json.dumps({
        "argv": sys.argv,
        "cwd": os.getcwd(),
        "xdg": os.environ.get("XDG_CACHE_HOME"),
        "mesa": os.environ.get("MESA_SHADER_CACHE_DIR"),
    }) + "\\n")
""" % sys.executable


class CaptureToolsTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.checkout = self.root / "checkout"
        tools = self.checkout / "tools"
        tools.mkdir(parents=True)
        for name in ("capture.py", "test-walk.sh"):
            shutil.copy2(TOOLS / name, tools / name)
        self.env = dict(os.environ)
        for key in ("ROADFOLK_BIN", "XDG_CACHE_HOME", "MESA_SHADER_CACHE_DIR"):
            self.env.pop(key, None)
        self.record_path = self.root / "records.jsonl"
        self.env.update(HOME=str(self.root), CAPTURE_RECORD=str(self.record_path))

    def fake_game(self, relative):
        path = self.checkout / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(GAME)
        path.chmod(0o755)
        return path

    def run_tool(self, name, *args, **env):
        self.record_path.write_text("")
        result = subprocess.run([self.checkout / "tools" / name, *args],
                                cwd=self.root, env=self.env | env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        return [json.loads(line) for line in self.record_path.read_text().splitlines()]

    def test_build_uses_original_environment_and_explicit_binary_skips_it(self):
        tool = runpy.run_path(str(self.checkout / "tools" / "capture.py"))
        release = self.checkout / "target/release/roadfolk"
        with patch.dict(os.environ, self.env, clear=True), patch("subprocess.run") as run:
            self.assertEqual(tool["capture_binary"](build=True), release)
            run.assert_called_once_with([self.checkout / "tools/blood.py", "build", "native.main", "--release", "-o", release],
                                        cwd=self.checkout, check=True)
            self.assertNotIn("XDG_CACHE_HOME", os.environ)
            os.environ["ROADFOLK_BIN"] = "bin/other"
            self.assertEqual(tool["capture_binary"](build=True), self.checkout / "bin/other")
            run.assert_called_once()

    def test_prebuilt_and_override_forward_arguments_from_checkout_root(self):
        prebuilt = self.fake_game("target/release/roadfolk")
        args = ["--walk-test", "--seed", "7", "--screenshot", "shot name.png"]
        [record] = self.run_tool("capture.py", *args)
        self.assertEqual(record["argv"], [str(prebuilt), *args])
        self.assertEqual(record["cwd"], str(self.checkout))
        self.assertEqual(record["mesa"], str(self.root / ".cache"))

        custom = self.fake_game("bin/custom-game")
        [record] = self.run_tool("capture.py", "--dig-test", ROADFOLK_BIN="bin/custom-game")
        self.assertEqual(record["argv"], [str(custom), "--dig-test"])

    def test_cache_is_stable_per_resolved_binary_and_preserves_mesa_choice(self):
        first = self.fake_game("bin/first")
        self.fake_game("bin/second")
        alias = self.root / "first-link"
        alias.symlink_to(first)
        self.env["XDG_CACHE_HOME"] = "/original/xdg"

        def capture(path, **env):
            [record] = self.run_tool("capture.py", "--walk-test", ROADFOLK_BIN=path, **env)
            self.assertEqual(record["mesa"], env.get("MESA_SHADER_CACHE_DIR", "/original/xdg"))
            cache = Path(record["xdg"])
            self.assertTrue(cache.is_relative_to(self.checkout / "target" / "capture-cache"))
            return cache

        cache = capture("bin/first")
        self.assertNotEqual(capture("bin/second"), cache)
        self.assertEqual(capture(alias), cache)
        self.assertEqual(capture("bin/first", MESA_SHADER_CACHE_DIR="/explicit/mesa"), cache)

    def test_walk_full_uses_capture_cache_and_plain_keeps_original_environment(self):
        self.fake_game("bin/game")
        self.env.update(ROADFOLK_BIN="bin/game", XDG_CACHE_HOME="/original/xdg")
        [capture] = self.run_tool("capture.py", "--walk-test")
        scenarios = [("--walk-test", "settlement"), ("--dig-test", "dig"), ("--portal-test", "portal")]
        output = self.root / "shots"
        full = self.run_tool("test-walk.sh", "--full", output)
        plain = self.run_tool("test-walk.sh")
        for (flag, name), shot, fast in zip(scenarios, full, plain, strict=True):
            self.assertEqual(shot["argv"][1:], [flag, "--seed", "7", "--screenshot", str(output / f"{name}.png")])
            self.assertEqual(shot["xdg"], capture["xdg"])
            self.assertEqual(fast["argv"][1:], [flag, "--seed", "7"])
            self.assertEqual(fast["xdg"], "/original/xdg")
            self.assertIsNone(fast["mesa"])


if __name__ == "__main__":
    unittest.main()
