"""Tests for the release comparison that need neither a GPU nor a browser."""

import contextlib
import http.server
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, patch

HERE = Path(__file__).with_name("webgpu")
runner = runpy.run_path(str(HERE / "run.py"))
trials = runner["trials"]
samples = runpy.run_path(str(HERE / "report.py"))["samples"]


def cli(*arguments):
    stdout, stderr = io.StringIO(), io.StringIO()
    with (patch.object(sys, "argv", ["run.py", *arguments]),
          contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr)):
        try:
            runner["main"]()
        except SystemExit as error:
            return error.code, stdout.getvalue(), stderr.getvalue()
    return 0, stdout.getvalue(), stderr.getvalue()


class CommandLine(unittest.TestCase):
    def plan(self, *arguments):
        code, out, err = cli(*arguments, "--plan")
        self.assertEqual((code, err), (0, ""))
        return {mode: int(count) for mode, count in (line.split(": ", 1) for line in out.splitlines())}

    def test_plan_counts_without_building_or_launching_a_browser(self):
        fail = MagicMock(side_effect=AssertionError("plan touched a runtime resource"))
        with (tempfile.TemporaryDirectory() as tmp,
              patch.dict(runner["main"].__globals__, open=fail, pixel_tool=fail, fingerprint=fail, bench=fail),
              patch.object(http.server, "ThreadingHTTPServer", fail),
              patch.object(tempfile, "TemporaryDirectory", fail),
              patch.object(Path, "mkdir", fail),
              patch.object(subprocess, "run", fail)):
            for suite, default, quick in [
                ("all", {"catalogue": 10, "clear": 30, "play": 60}, {"catalogue": 6, "clear": 6, "play": 12}),
                ("play", {"clear": 30, "play": 60}, {"clear": 6, "play": 12}),
                ("catalogue", {"catalogue": 10}, {"catalogue": 6}),
                ("first", {"first": 10}, {"first": 6}),
            ]:
                with self.subTest(suite=suite):
                    self.assertEqual(self.plan(suite), default)
                    self.assertEqual(self.plan(suite, "--quick"), quick)
            output = Path(tmp) / "nested" / "plan"
            self.assertEqual(self.plan("captures", "--output", str(output)), {"capture": 34})
            self.assertFalse(output.exists())
            self.assertEqual(self.plan("all", "--quick", "--scenes", "map", "walk"),
                             {"catalogue": 6, "clear": 12, "play": 24})
        fail.assert_not_called()

    def test_quick_rejects_explicit_runs_and_unsupported_suites(self):
        code, out, err = cli("play", "--quick", "--runs", "2", "--plan")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("--quick", err)
        self.assertIn("--runs", err)
        for suite in ("diagnostics", "captures", "staged", "motion", "smoke", "verify", "interrupt", "sampling"):
            with self.subTest(suite=suite):
                code, out, err = cli(suite, "--quick", "--plan")
                self.assertEqual((code, out), (2, ""))
                self.assertIn("--quick", err)


class BrowserTrials(unittest.TestCase):
    def test_only_capture_suites_without_an_override_need_a_pixel_build(self):
        tool = runner["pixel_tool"]
        build = MagicMock(return_value="built")
        with patch.dict(os.environ, PIXELS_BIN=""), patch.dict(tool.__globals__, release=build):
            for suite in ("all", "diagnostics", "first", "play", "catalogue", "verify", "smoke", "interrupt"):
                self.assertIsNone(tool(suite), suite)
            captures = ("captures", "staged", "sampling", "motion")
            with patch.dict(os.environ, PIXELS_BIN="/prebuilt/pixels"):
                for suite in captures:
                    self.assertEqual(tool(suite), "/prebuilt/pixels", suite)
            build.assert_not_called()
            for suite in captures:
                self.assertEqual(tool(suite), "built", suite)
                build.assert_called_once_with("pngdiff.pixels.main", "pixels")
                build.reset_mock()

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
