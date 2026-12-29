"""Tests for the release comparison that need neither a GPU nor a browser."""

import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).with_name("webgpu")
runner = runpy.run_path(str(HERE / "run.py"))
trials = runner["trials"]
samples = runpy.run_path(str(HERE / "report.py"))["samples"]


class PixelToolTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.source = self.root / "apps/pngdiff/pixels.blood"
        for name in ("package.blood", "workspace.blood", "package.lock", "tools/blood.py",
                     "apps/pngdiff/package.blood", "apps/pngdiff/main.blood", "apps/pngdiff/pixels.blood"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name)
        self.tool = runner["pixel_tool"]
        self.version = b"blood 0.0.26"
        self.builds = 0
        self.enterContext(patch.dict(self.tool.__globals__, ROOT=self.root))
        self.enterContext(patch.dict(os.environ, PIXELS_BIN="", BLOOD_CPU="generic"))
        self.enterContext(patch("subprocess.run", side_effect=self.compile))

    def compile(self, cmd, **kwargs):
        if cmd == ["blood", "--version"]:
            return subprocess.CompletedProcess(cmd, 0, stdout=self.version)
        self.assertEqual(cmd[1:5], ["build", "pngdiff.pixels.main", "--release", "-o"])
        self.builds += 1
        output = Path(cmd[-1])
        output.write_text(f"build {self.builds}")
        output.chmod(0o755)
        if self.source.read_text() == "editing":
            self.source.write_text("updated during build")
        return subprocess.CompletedProcess(cmd, int(self.source.read_text() == "broken"))

    def test_reuse_across_suites_and_ignore_unrelated_edits(self):
        exe = self.tool("captures")
        self.assertEqual(exe, self.root / "target/release/pixels")
        self.source.touch()
        self.source.with_name("pixels_tests.blood").write_text("new test")
        (self.root / "web.js").write_text("changed")
        for suite in ("staged", "sampling", "motion"):
            self.assertEqual(self.tool(suite), exe)
        self.assertEqual(self.builds, 1)

    def test_content_changes_file_set_and_toolchain_invalidate(self):
        self.tool("captures")
        old = self.source.stat()
        self.source.write_bytes(b"x" * old.st_size)
        os.utime(self.source, ns=(old.st_atime_ns, old.st_mtime_ns))
        self.assertEqual(self.tool("captures").read_text(), "build 2")
        extra = self.source.with_name("extra.blood")
        extra.touch()
        self.assertEqual(self.tool("captures").read_text(), "build 3")
        extra.unlink()
        self.assertEqual(self.tool("captures").read_text(), "build 4")
        (self.root / "package.lock").write_text("new dependencies")
        self.assertEqual(self.tool("captures").read_text(), "build 5")
        self.version = b"next compiler"
        self.assertEqual(self.tool("captures").read_text(), "build 6")
        os.environ["BLOOD_CPU"] = "native"
        self.assertEqual(self.tool("captures").read_text(), "build 7")

    def test_damaged_binary_and_failed_rebuild(self):
        exe = self.tool("motion")
        exe.write_text("changed")
        self.assertEqual(self.tool("motion").read_text(), "build 2")
        exe.chmod(0o644)
        self.assertEqual(self.tool("motion").read_text(), "build 3")
        exe.unlink()
        self.assertEqual(self.tool("motion").read_text(), "build 4")
        self.source.write_text("broken")
        with self.assertRaisesRegex(RuntimeError, "Could not build"):
            self.tool("motion")
        self.assertEqual(exe.read_text(), "build 4")
        self.source.write_text("fixed")
        self.assertEqual(self.tool("motion").read_text(), "build 6")

    def test_unverified_binary_and_mid_build_edit(self):
        exe = self.tool("staged")
        exe.with_suffix(".sha256").unlink()
        self.assertEqual(self.tool("staged").read_text(), "build 2")
        self.source.write_text("editing")
        with self.assertRaisesRegex(RuntimeError, "inputs changed"):
            self.tool("staged")
        self.assertEqual(exe.read_text(), "build 2")
        self.assertEqual(self.tool("staged").read_text(), "build 4")


class BrowserTrials(unittest.TestCase):
    def test_other_suites_and_explicit_validator_skip_toolchain_checks(self):
        tool = runner["pixel_tool"]
        with patch.dict(os.environ, PIXELS_BIN=""), patch("subprocess.run") as build:
            for suite in ("all", "diagnostics", "first", "verify", "smoke", "interrupt"):
                self.assertIsNone(tool(suite))
            os.environ["PIXELS_BIN"] = "/prebuilt/pixels"
            for suite in ("captures", "staged", "sampling", "motion"):
                self.assertEqual(tool(suite), "/prebuilt/pixels")
            build.assert_not_called()

    def test_wait_retry_requires_the_original_tab(self):
        retry = runner["retry_wait"]
        self.assertTrue(retry("timed out: Runtime.evaluate"))
        self.assertTrue(retry('{"code":"page_wedged","data":{"replaced":false}}'))
        self.assertFalse(retry('{"code":"page_wedged","data":{"replaced":true},"error":"timed out: Runtime.evaluate"}'))
        self.assertFalse(retry('{"code":"page_wedged"}'))
        self.assertFalse(retry("The renderer crashed"))

    def test_staged_captures_dont_mix_cache_histories(self):
        pages = [p for _, p in trials("staged", 1, ["map", "walk"])]
        for i, (scene, backend) in enumerate((s, b) for s in ("map", "walk") for b in ("webgl2", "webgpu")):
            clear, cold, warm = pages[i * 3:i * 3 + 3]
            self.assertEqual(clear, {"mode": "clear"})
            self.assertEqual(cold, dict(mode="staged", scene=scene, backend=backend, cache="cold"))
            self.assertEqual(warm, dict(cold, cache="warm"))

    def test_equal_orders_and_isolated_cache_pairs(self):
        plan = list(trials("all", 4, ["map", "walk"]))
        first = []
        for n in range(5):
            pages = [p for i, p in plan if i == n]
            self.assertEqual(len(pages), 14)
            self.assertEqual([p["mode"] for p in pages[:2]], ["catalogue"] * 2)
            for i in range(2, 14, 3):
                clear, cold, warm = pages[i:i + 3]
                self.assertEqual(clear, {"mode": "clear"})
                self.assertEqual(cold["cache"], "cold")
                self.assertEqual(warm, dict(cold, cache="warm"))
            if n:
                first.append([pages[i]["backend"] for i in (0, 3, 9)])
        for first_in_scene in zip(*first):
            self.assertEqual(first_in_scene.count("webgpu"), 2)
        self.assertTrue(all("diagnose" not in p for _, p in plan))

    def test_incomplete_or_mixed_runs_cannot_be_reported(self):
        pages = [dict(p, run=i, scene="map", cache="off", diagnostic=False, driver=p["backend"], browser="chrome",
                      contexts=[p["backend"]], devices=int(p["backend"] == "webgpu"),
                      inputs="game", wasm="module") for i, p in trials("first", 2, None)]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "times.jsonl"

            def read(rows):
                path.write_text("\n".join(map(json.dumps, rows)))
                return samples([path])

            self.assertEqual(len(read(pages)), 1)
            with self.assertRaises(ValueError):
                read(pages[:-1])
            for edit in (dict(inputs="new"), dict(wasm="changed"), dict(diagnostic=True),
                         dict(driver="new"), dict(devices=2), dict(contexts=["webgpu", "webgl2"])):
                with self.subTest(edit=edit), self.assertRaises(ValueError):
                    read([*pages[:-1], dict(pages[-1], **edit)])


if __name__ == "__main__":
    unittest.main()
