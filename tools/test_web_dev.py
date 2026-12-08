"""Run with python3 -I tools/test_web_dev.py (no WASM build required)."""

import http.client
import json
from pathlib import Path
import runpy
import tempfile
import threading
import unittest
from unittest.mock import patch

web_dev = runpy.run_path(str(Path(__file__).with_name("web-dev.py")))
DevServer = web_dev["DevServer"]


class TuneWriteTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        self.tune = root / "tune.txt"
        self.variants = root / "variants"
        self.notes = root / "notes.md"
        self.tune.write_text("test.size = 1\n")
        files = patch.dict(DevServer.__init__.__globals__, OUT=root, TUNE=self.tune, VARIANTS=self.variants,
                           NOTES=self.notes, committed_tune=lambda: "test.size = 1\n")
        self.addCleanup(files.stop)
        files.start()
        self.proxy_origin = "https://preview.example"
        self.server = DevServer(("127.0.0.1", 0), self.proxy_origin)
        self.addCleanup(self.server.server_close)
        thread = threading.Thread(target=self.server.serve_forever)
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)
        self.origin = f"http://127.0.0.1:{self.server.server_port}"

    def request(self, method, path, body=None, *, key=None, origin=None):
        headers = {}
        if key is not None:
            headers["X-Roadfolk-Tune-Key"] = key
        if origin is not None:
            headers["Origin"] = origin
        conn = http.client.HTTPConnection("127.0.0.1", self.server.server_port, timeout=5)
        try:
            conn.request(method, path, json.dumps(body) if body is not None else None, headers)
            response = conn.getresponse()
            return response.status, response.read().decode()
        finally:
            conn.close()

    def test_write_routes_require_both_key_and_origin(self):
        key = self.server.tune_key
        for path, body in [("/tune", {"test.size": 2}), ("/tune/variants/demo", {}), ("/tune/note", {"text": "hi"})]:
            for supplied_key, origin in [(None, self.origin), ("wrong", self.origin), ("é", self.origin),
                                         (key, None), (key, "null"), (key, "http://elsewhere.example"),
                                         (key, self.origin.replace("http:", "https:"))]:
                with self.subTest(path=path, origin=origin, has_key=supplied_key is not None):
                    status, _ = self.request("POST", path, body, key=supplied_key, origin=origin)
                    self.assertEqual(status, 403)
        self.assertEqual(self.tune.read_text(), "test.size = 1\n")
        self.assertFalse(self.variants.exists())
        self.assertFalse(self.notes.exists())

    def test_authenticated_writes_and_public_reads(self):
        key = self.server.tune_key
        for path, body in [("/tune", {"test.size": 2}), ("/tune/variants/demo", {}), ("/tune/note", {"text": "hi"})]:
            with self.subTest(path=path):
                status, _ = self.request("POST", path, body, key=key, origin=self.origin)
                self.assertEqual(status, 200)
        self.assertEqual(self.request("GET", "/tune.txt"), (200, "test.size = 2\n"))
        self.assertEqual((self.variants / "demo.txt").read_text(), "test.size = 2\n")
        self.assertIn("`test.size = 2`", self.notes.read_text())

    def test_configured_proxy_origin_still_requires_key(self):
        def write(key):
            return self.request("POST", "/tune", {"test.size": 2}, key=key, origin=self.proxy_origin)[0]

        self.assertEqual(write(None), 403)
        self.assertEqual(write(self.server.tune_key), 200)


if __name__ == "__main__":
    unittest.main()
