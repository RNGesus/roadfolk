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

    def test_plan_keeps_default_counts(self):
        self.assertEqual(self.plan("all"), {"catalogue": 10, "clear": 30, "play": 60})
        self.assertEqual(self.plan("play"), {"clear": 30, "play": 60})
        self.assertEqual(self.plan("catalogue"), {"catalogue": 10})
        self.assertEqual(self.plan("first"), {"first": 10})

    def test_quick_uses_two_measured_rounds_and_map_only(self):
        self.assertEqual(self.plan("all", "--quick"), {"catalogue": 6, "clear": 6, "play": 12})
        self.assertEqual(self.plan("play", "--quick"), {"clear": 6, "play": 12})
        self.assertEqual(self.plan("catalogue", "--quick"), {"catalogue": 6})
        self.assertEqual(self.plan("first", "--quick"), {"first": 6})
        self.assertEqual(self.plan("all", "--quick", "--scenes", "map", "walk"),
                         {"catalogue": 6, "clear": 12, "play": 24})
        self.assertEqual(self.plan("play", "--quick", "--scenes", "map", "walk"),
                         {"clear": 12, "play": 24})

    def test_quick_rejects_explicit_runs_and_unsupported_suites(self):
        for suite in ("all", "play", "catalogue", "first"):
            with self.subTest(suite=suite):
                code, out, err = cli(suite, "--quick", "--runs", "2", "--plan")
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertIn("--quick", err)
                self.assertIn("--runs", err)
        for suite in ("diagnostics", "captures", "staged", "motion", "smoke", "verify", "interrupt", "sampling"):
            with self.subTest(suite=suite):
                code, out, err = cli(suite, "--quick", "--plan")
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertIn("--quick", err)

    def test_plan_needs_no_browser_build_output_or_server(self):
        main = runner["main"]
        fail = MagicMock(side_effect=AssertionError("plan touched a runtime resource"))
        commands = (
            (("run.py", "all", "--quick", "--plan"), "catalogue: 6"),
            (("run.py", "captures", "--plan"), "capture: 34"),
        )
        for argv, expected in commands:
            with self.subTest(command=argv), tempfile.TemporaryDirectory() as tmp:
                output = Path(tmp) / "nested" / "plan"
                stdout = io.StringIO()
                with (patch.object(sys, "argv", [*argv, "--output", str(output)]),
                      patch.dict(main.__globals__, {
                          "open": fail, "pixel_tool": fail, "fingerprint": fail, "bench": fail,
                      }),
                      patch.object(http.server, "ThreadingHTTPServer", fail),
                      patch.object(tempfile, "TemporaryDirectory", fail),
                      patch.object(Path, "mkdir", fail),
                      patch.object(subprocess, "run", fail),
                      contextlib.redirect_stdout(stdout)):
                    main()
                self.assertFalse(output.exists())
                self.assertIn(expected, stdout.getvalue())
        fail.assert_not_called()


class BrowserTrials(unittest.TestCase):
    def test_capture_suites_use_the_shared_release_binary(self):
        tool = runner["pixel_tool"]
        with (patch.dict(os.environ, PIXELS_BIN=""),
              patch.dict(tool.__globals__, release=lambda entry, name: (entry, name))):
            for suite in ("captures", "staged", "sampling", "motion"):
                self.assertEqual(tool(suite), ("pngdiff.pixels.main", "pixels"))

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
