"""Tests for the release comparison that need neither a GPU nor a browser."""

import json
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).with_name("webgpu")
runner = runpy.run_path(str(HERE / "run.py"))
trials = runner["trials"]
samples = runpy.run_path(str(HERE / "report.py"))["samples"]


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
