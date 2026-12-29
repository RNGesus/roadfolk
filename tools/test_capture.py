"""Run with python3 -I tools/test_capture.py."""

import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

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
        for name in ("blood.py", "capture.py", "worktree_cache.py", "test-walk.sh"):
            shutil.copy2(TOOLS / name, tools / name)
        self.env = dict(os.environ)
        for key in ("ROADFOLK_BIN", "XDG_CACHE_HOME", "MESA_SHADER_CACHE_DIR"):
            self.env.pop(key, None)
        self.record_path = self.root / "records.jsonl"
        self.env.update(CI="", HOME=str(self.root), CAPTURE_RECORD=str(self.record_path))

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
        run = Mock(return_value=release)
        with patch.dict(os.environ, self.env, clear=True), patch.dict(tool["capture_binary"].__globals__, release=run):
            self.assertEqual(tool["capture_binary"](), release)
            run.assert_called_once_with("native.main", "roadfolk")
            self.assertNotIn("XDG_CACHE_HOME", os.environ)
            os.environ["ROADFOLK_BIN"] = "bin/other"
            self.assertEqual(tool["capture_binary"](), self.checkout / "bin/other")
            run.assert_called_once()

    def test_prebuilt_and_override_forward_arguments_from_checkout_root(self):
        prebuilt = self.fake_game("target/release/roadfolk")
        args = ["--walk-test", "--seed", "7", "--screenshot", "shot name.png"]
        [record] = self.run_tool("capture.py", *args, ROADFOLK_BIN=str(prebuilt))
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

    def test_linked_checkouts_share_only_matching_game_bytes(self):
        def git(*args):
            subprocess.run(["git", *args], cwd=self.checkout, check=True)

        first = self.fake_game("bin/game")
        git("init", "-q")
        git("add", "tools", "bin")
        git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
            "commit", "-q", "--no-gpg-sign", "-m", "fixture")
        other = self.root / "other"
        git("worktree", "add", "-q", "--detach", other, "HEAD")
        self.env.update(ROADFOLK_BIN="bin/game", XDG_CACHE_HOME=str(self.root / "cache"))
        [original] = self.run_tool("capture.py")
        shared = Path(original["xdg"])
        self.assertTrue(shared.is_relative_to(self.root / "cache/roadfolk/bakes"))
        self.checkout = other
        [linked] = self.run_tool("capture.py")
        self.assertEqual(linked["xdg"], original["xdg"])
        self.assertEqual(linked["mesa"], self.env["XDG_CACHE_HOME"])
        (other / "bin/game").write_text(GAME + "# different build")
        [changed] = self.run_tool("capture.py")
        self.assertNotEqual(changed["xdg"], original["xdg"])
        [restored] = self.run_tool("capture.py", ROADFOLK_BIN=str(first))
        self.assertEqual(restored["xdg"], original["xdg"])
        for env in ({"CI": "true"}, {"XDG_CACHE_HOME": str(first)}):
            [local] = self.run_tool("capture.py", **env)
            self.assertTrue(Path(local["xdg"]).is_relative_to(other / "target/capture-cache"))

    def test_retention_keeps_recent_batches_and_unrelated_files(self):
        trim = runpy.run_path(str(TOOLS / "capture.py"))["trim_bakes"]
        entries = [self.root / f"{i:064x}" for i in range(10)]
        for path in entries:
            path.mkdir()
            (path / "slot").touch()
        notes = self.root / "notes"
        notes.mkdir()
        os.utime(notes, (1, 1))
        trim(self.root)
        self.assertTrue(all(path.exists() for path in entries))
        for i, path in enumerate(entries):
            os.utime(path, (i + 1, i + 1))
        trim(self.root)
        self.assertTrue(notes.exists())
        self.assertEqual([path for path in entries if path.exists()], entries[2:])

    def test_one_scenario_with_and_without_images(self):
        self.env["ROADFOLK_BIN"] = str(self.fake_game("game"))
        [portal] = self.run_tool("test-walk.sh", "--scenario", "portal")
        self.assertEqual(portal["argv"][1:], ["--portal-test", "--seed", "7"])
        [dig] = self.run_tool("test-walk.sh", "--scenario", "dig", "--full", "shots")
        self.assertEqual(dig["argv"][1:], ["--dig-test", "--seed", "7", "--screenshot", "shots/dig.png"])
        invalid = subprocess.run([self.checkout / "tools/test-walk.sh", "--scenario", "typo"],
                                 env=self.env, capture_output=True)
        self.assertEqual(invalid.returncode, 2)

    def test_capture_only_runs_selected_groups(self):
        capture = runpy.run_path(str(TOOLS / "shots.py"))["capture"]
        output = self.root / "selected"

        def shoot(argv, env):
            Path(argv[-1]).write_bytes(b"shot")
        run = Mock(side_effect=shoot)
        with patch.dict(capture.__globals__, capture_binary=lambda: "game", capture_env=lambda _: {}, run=run):
            capture(output, ["nature", "demo", "demo"])
        self.assertEqual(run.call_count, 2)
        self.assertEqual(set(output.iterdir()), {output / "nature.png", output / "demo.png"})

    def test_variants_keep_labels_and_duplicate_stems_but_share_identical_inputs(self):
        render = runpy.run_path(str(TOOLS / "variants.py"))["render"]
        args = argparse.Namespace(variants=["first", "copy", "last"], view="seed=7", size="320x200",
                                  jobs=1, reference=None, out=str(self.root / "result.png"), crop=None)
        variants = {"first": ("same", "one", ""), "copy": ("alias", "two", "x = 1.0"),
                    "last": ("same", "three", "x = 2")}
        tunes = []

        def execute(cmd, **kwargs):
            if cmd[0] == "game":
                tunes.append(Path(cmd[-3]).read_text())
                Path(cmd[-1]).touch()
            else:
                self.assertEqual(cmd.count("-i"), 3)
                for label in ("one", "two", "three"):
                    self.assertIn(label, cmd[cmd.index("-filter_complex") + 1])
            return subprocess.CompletedProcess(cmd, 0)
        with (patch.dict(render.__globals__, committed=lambda: "x = 1", variant=variants.get),
              patch("subprocess.run", side_effect=execute)):
            private = self.root / "private"
            private.mkdir()
            render(args, "game", {}, "ffmpeg", private)
        for stem in ("same", "alias", "same-2"):
            self.assertTrue((self.root / (stem + ".png")).is_file())
        self.assertEqual(tunes, ["x = 1.0\n", "x = 2.0\n"])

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
