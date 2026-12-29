"""Run with python3 -I tools/test_web_dev.py (no WASM build required)."""

import contextlib
import gzip
import http.client
import io
import json
import os
from pathlib import Path
import runpy
import shutil
import tempfile
import threading
import time
import unittest
from unittest.mock import Mock, patch

web_dev = runpy.run_path(str(Path(__file__).with_name("web-dev.py")))
Builds = web_dev["Builds"]
DevServer = web_dev["DevServer"]
write_gzip = web_dev["write_gzip"]


def start_dev_server(register_cleanup, tune_origin=None):
    server = DevServer(("127.0.0.1", 0), tune_origin)
    server.daemon_threads = False  # server_close waits for handlers before we unpatch the files.
    register_cleanup(server.server_close)
    # shutdown() otherwise waits up to half a second on an idle server.
    thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.005})
    thread.start()
    register_cleanup(thread.join)
    register_cleanup(server.shutdown)
    return server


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
        # A fresh server gives each write test its own private key.
        self.server = start_dev_server(self.addCleanup, self.proxy_origin)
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


class WasmDeliveryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(scratch.cleanup)
        cls.root = Path(scratch.name) / "delivery"
        cls.tune = cls.root / "tune.txt"
        cls.raw = b"\x00asm\x01\x00\x00\x00" + bytes(range(256)) * 4
        files = patch.dict(DevServer.__init__.__globals__, OUT=cls.root, TUNE=cls.tune,
                           VARIANTS=cls.root / "variants", NOTES=cls.root / "notes.md")
        cls.addClassCleanup(files.stop)
        files.start()
        cls.server = start_dev_server(cls.addClassCleanup)

    def setUp(self):
        # DevServer captures the directory at startup. Recreate its contents for each case.
        self.root.mkdir()
        self.addCleanup(shutil.rmtree, self.root)
        wasm = self.root / "native.wasm"
        wasm.write_bytes(self.raw)
        write_gzip(wasm, self.root / "native.wasm.gz")
        self.compressed = (self.root / "native.wasm.gz").read_bytes()
        self.tune.write_text("test.size = 1\n")

    def request(self, method, path, accept=None):
        headers = {} if accept is None else {"Accept-Encoding": accept}
        conn = http.client.HTTPConnection("127.0.0.1", self.server.server_port, timeout=5)
        try:
            conn.request(method, path, headers=headers)
            response = conn.getresponse()
            return response.status, {k.lower(): v for k, v in response.getheaders()}, response.read()
        finally:
            conn.close()

    def test_gzip_response_round_trips_for_get_and_head_with_query(self):
        for method in ("GET", "HEAD"):
            for accept in ("gzip", "br, gzip;q=0.5", "GZIP"):
                with self.subTest(method=method, accept=accept):
                    status, headers, body = self.request(method, "/native.wasm?v=123", accept)
                    self.assertEqual(status, 200)
                    self.assertEqual(headers.get("content-type"), "application/wasm")
                    self.assertEqual(headers.get("content-encoding"), "gzip")
                    self.assertEqual(headers.get("content-length"), str(len(self.compressed)))
                    self.assertEqual(headers.get("vary"), "Accept-Encoding")
                    if method == "GET":
                        self.assertEqual(body, self.compressed)
                        self.assertEqual(gzip.decompress(body), self.raw)
                    else:
                        self.assertEqual(body, b"")

    def test_raw_fallback_for_other_clients_and_q_zero(self):
        for accept in (None, "", "identity", "br", "gzip;q=0", "gzip; q=0.0", "br, gzip;q=0"):
            with self.subTest(accept=accept):
                status, headers, body = self.request("GET", "/native.wasm?v=9", accept)
                self.assertEqual(status, 200)
                self.assertEqual(headers.get("content-type"), "application/wasm")
                self.assertNotIn("content-encoding", headers)
                self.assertEqual(headers.get("content-length"), str(len(self.raw)))
                self.assertEqual(headers.get("vary"), "Accept-Encoding")
                self.assertEqual(body, self.raw)
        status, headers, body = self.request("HEAD", "/native.wasm", "gzip;q=0")
        self.assertEqual(status, 200)
        self.assertNotIn("content-encoding", headers)
        self.assertEqual(headers.get("content-length"), str(len(self.raw)))
        self.assertEqual(body, b"")

    def test_missing_gzip_sidecar_falls_back_to_raw(self):
        (self.root / "native.wasm.gz").unlink()
        for method in ("GET", "HEAD"):
            with self.subTest(method=method):
                status, headers, body = self.request(method, "/native.wasm", "gzip")
                self.assertEqual(status, 200)
                self.assertEqual(headers.get("content-type"), "application/wasm")
                self.assertNotIn("content-encoding", headers)
                self.assertEqual(headers.get("content-length"), str(len(self.raw)))
                self.assertEqual(headers.get("vary"), "Accept-Encoding")
                self.assertEqual(body, self.raw if method == "GET" else b"")

    def test_tuning_page_and_live_asset(self):
        (self.root / "tune.html").write_text("tuning")
        self.assertEqual(self.request("GET", "/tune")[2], b"tuning")
        self.assertEqual(self.request("GET", "/assets/tune.txt")[2], b"test.size = 1\n")

    def test_tuning_route_is_not_rewritten(self):
        status, headers, body = self.request("GET", "/tune.txt?x=1", "gzip")
        self.assertEqual(status, 200)
        self.assertEqual(body, b"test.size = 1\n")
        self.assertEqual(headers.get("content-type"), "text/plain; charset=utf-8")
        self.assertNotIn("content-encoding", headers)
        self.assertNotIn("vary", headers)


class WasmBuildTest(unittest.TestCase):
    def test_gzip_is_deterministic_and_round_trips(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            source = root / "native.wasm"
            raw = b"\x00asm" + bytes(range(256)) * 20
            source.write_bytes(raw)
            first, second = root / "first.gz", root / "second.gz"
            write_gzip(source, first)
            write_gzip(source, second)
            self.assertEqual(first.read_bytes(), second.read_bytes())
            self.assertEqual(gzip.decompress(first.read_bytes()), raw)
            self.assertEqual(first.read_bytes()[4:8], b"\x00\x00\x00\x00")


class HostRefreshTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        tmp = Path(scratch.name)
        self.repo = tmp / "repo"
        self.out = tmp / "out"
        (self.repo / "web" / "gpu").mkdir(parents=True)
        (self.repo / "assets").mkdir()
        (self.repo / "assets" / "icon.svg").write_text("<svg/>")
        (self.repo / "web" / "index.html").write_text("old page")
        (self.repo / "web" / "host.js").write_text("old host")
        self.layout = self.repo / "web" / "gpu" / "layout.js"
        self.layout.write_text("export const offset = 1;")
        (self.repo / "web" / "gpu" / "LICENSE").write_text("notice")
        self.out.mkdir()
        (self.out / "native.wasm").write_bytes(b"old wasm")
        (self.out / "native.wasm.gz").write_bytes(b"old gzip")
        self.globals = Builds.build.__globals__
        files = patch.dict(self.globals, OUT=self.out, ROOT=self.repo)
        self.addCleanup(files.stop)
        files.start()
        self.module = tmp / "nativeweb.wasm"
        self.module.write_bytes(b"built wasm")
        self.compiler = Mock(return_value=self.module)
        self.globals["release"] = self.compiler
        self.builds = Builds(watch=True)
        self.host = self.repo / "web" / "host.js"

    def publish(self, *changed, check_release=True):
        self.compiler.reset_mock()
        old_id = self.builds.state["id"]
        self.assertTrue(self.builds.build(changed))
        self.assertEqual(self.compiler.call_count, int(check_release))
        state = json.loads((self.out / "build.json").read_text())
        self.assertNotEqual(old_id, state["id"])
        self.assertTrue(state["ok"])
        self.assertFalse(state["building"])
        self.assertIsNone(state["error"])

    def modules(self):
        return [(self.out / name).read_bytes() for name in ("native.wasm", "native.wasm.gz")]

    def test_one_shot_keeps_old_module_pair_until_gzip_succeeds(self):
        self.builds = Builds()
        painting = Path("assets/buildings/sprites/illustrated/well.png")
        (self.repo / painting).parent.mkdir(parents=True)
        (self.repo / painting).write_bytes(b"painting")
        previous = self.modules()
        with patch.dict(self.globals, write_gzip=Mock(side_effect=OSError("disk full"))):
            self.assertFalse(self.builds.build())
        self.assertEqual(self.modules(), previous)
        self.assertFalse(self.builds.state["ok"])
        self.assertFalse(list(self.out.glob("*.tmp")))

        self.publish()
        self.compiler.assert_called_once_with("nativeweb", "nativeweb.wasm", wasm=True)
        raw, gz = self.modules()
        self.assertEqual(raw, self.module.read_bytes())
        self.assertEqual(gzip.decompress(gz), raw)
        self.assertEqual((self.out / painting).read_bytes(), b"painting")
        self.assertEqual((self.out / "gpu/LICENSE").read_text(), "notice")

    def test_watch_republishes_host_and_gpu_without_compiling_or_compressing(self):
        self.publish()
        version = self.out / "gpu-version.js"
        before = version.read_text()
        self.assertRegex(before, r'^export default "[0-9a-f]{64}";')
        modules = self.modules()
        page = self.repo / "web" / "index.html"
        page.write_text("updated")
        self.host.write_text("new host")
        self.layout.write_text("export const offset = 2;")
        shader = self.layout.with_name("extra.wgsl")
        shader.write_text("shader")
        with patch.dict(self.globals, write_gzip=lambda *_: self.fail("unexpected gzip")):
            self.publish(page, self.host, self.layout, shader, check_release=False)
            for path in (page, self.host, self.layout, shader):
                dest = self.out / path.relative_to(self.repo / "web")
                self.assertEqual(dest.read_bytes(), path.read_bytes())
            self.assertNotEqual(before, version.read_text())
            shader.unlink()
            self.publish(shader, check_release=False)
            self.assertFalse((self.out / "gpu/extra.wgsl").exists())
        self.assertEqual(self.modules(), modules)

    def test_startup_mixed_or_unknown_changes_and_missing_outputs_check_release(self):
        self.publish(self.host)  # Existing files alone cannot prime the watcher.
        for path in ("assets/icon.svg", "pkg/sim/world.blood", "workspace.blood",
                     "package.blood", "package.lock", "web/probe.blood", "web/sub/page.html"):
            with self.subTest(path=path):
                self.publish(self.host, self.repo / path)
        for name in ("native.wasm", "native.wasm.gz"):
            (self.out / name).unlink()
            self.publish(self.host)
            self.assertTrue((self.out / name).is_file())
        self.builds = Builds(watch=False)
        self.publish()
        self.publish(self.host)

    def test_restart_once_and_asset_saves_reuse_module_and_gzip(self):
        old = self.repo / "assets/old/file.txt"
        old.parent.mkdir()
        old.write_text("obsolete")
        self.publish()
        self.assertTrue((self.out / "assets/old/file.txt").is_file())
        old.unlink()
        old.parent.rmdir()
        self.layout.unlink()
        paths = [self.out / name for name in ("native.wasm", "native.wasm.gz")]
        before = [p.stat().st_ctime_ns for p in paths]
        icon = self.repo / "assets/icon.svg"
        icon.write_text("changed")
        self.host.write_text("also changed")
        with patch.dict(self.globals, write_gzip=lambda *_: self.fail("unexpected compression")):
            self.publish(icon)
            self.builds = Builds()
            self.publish()
            self.builds = Builds(watch=True)
            self.publish()
        self.assertEqual([p.stat().st_ctime_ns for p in paths], before)
        self.assertEqual((self.out / "icon.svg").read_text(), "changed")
        self.assertEqual((self.out / "assets/icon.svg").read_text(), "changed")
        self.assertEqual((self.out / "host.js").read_text(), "also changed")
        self.assertFalse((self.out / "assets/old").exists())
        self.assertFalse((self.out / "gpu/layout.js").exists())
        self.assertFalse(list(self.out.glob("*.sha256")))

    def test_repair_damaged_outputs_and_recompress_new_module(self):
        self.publish()
        raw, gz = self.out / "native.wasm", self.out / "native.wasm.gz"
        original = self.modules()
        raw_time = raw.stat().st_ctime_ns
        gz.write_bytes(gzip.compress(b"another build"))
        self.publish(self.host)
        self.assertEqual(raw.stat().st_ctime_ns, raw_time)
        self.assertEqual(self.modules(), original)
        gzip_time = gz.stat().st_ctime_ns
        raw.write_bytes(b"other wasm")
        self.publish(self.host)
        self.assertEqual(gz.stat().st_ctime_ns, gzip_time)
        self.assertEqual(self.modules(), original)
        self.module.write_bytes(b"new wasm")
        self.publish(self.repo / "apps/nativeweb/nativeweb.blood")
        self.assertEqual(raw.read_bytes(), b"new wasm")
        self.assertEqual(gzip.decompress(gz.read_bytes()), b"new wasm")

    def test_new_web_output_reuses_shared_gzip_only_for_identical_wasm(self):
        shared = self.repo / "shared"
        shared.mkdir()
        with (patch.dict(os.environ, CI="", ROADFOLK_BUILD_CACHE="1"),
              patch("worktree_cache.cache_dir", return_value=shared)):
            self.publish()
            original = self.modules()
            self.out = self.repo / "other/target/web"
            self.globals["OUT"] = self.out
            self.builds = Builds()
            with patch.dict(self.globals, write_gzip=lambda *_: self.fail("unexpected recompression")):
                self.publish()
            self.assertEqual(self.modules(), original)
            self.module.write_bytes(b"edited")
            self.publish()
            self.assertEqual(gzip.decompress(self.modules()[1]), b"edited")

    def test_errors_keep_last_good_module_and_require_a_release_check(self):
        self.publish()
        modules = self.modules()
        for failure in ("compile", "publish"):
            good_id = self.builds.state["id"]
            if failure == "compile":
                self.compiler.side_effect = RuntimeError("broken")
                self.assertFalse(self.builds.build({self.repo / "package.lock"}))
                self.compiler.side_effect = None
            else:
                with patch.object(Builds, "publish_host_files", side_effect=OSError("broken")):
                    self.assertFalse(self.builds.build({self.host}))
            self.assertEqual(self.modules(), modules)
            self.assertEqual(self.builds.state["id"], good_id)
            self.assertFalse(self.builds.state["ok"])
            self.assertIn("broken", self.builds.state["error"])
            self.publish(self.host)
            self.publish(self.host, check_release=False)

    def test_watcher_removes_a_deleted_module_after_a_failed_build(self):
        removed = self.repo / "web/removed.js"
        removed.write_text("old module")
        broken = self.repo / "pkg/broken.blood"
        broken.parent.mkdir()
        published = self.out / "removed.js"

        def delete_and_break():
            self.assertTrue(published.is_file())
            removed.unlink()
            broken.touch()
            self.compiler.side_effect = RuntimeError("broken")

        def recover():
            self.assertFalse(json.loads((self.out / "build.json").read_text())["ok"])
            self.assertTrue(published.is_file())
            broken.unlink()
            self.compiler.side_effect = None

        def stop():
            self.assertTrue(json.loads((self.out / "build.json").read_text())["ok"])
            self.assertFalse(published.exists())
            raise KeyboardInterrupt

        polls = iter((delete_and_break, recover, stop))
        clock = Mock(wraps=time)
        # The watcher polls every second. The shorter sleep lets saves settle.
        clock.sleep.side_effect = lambda seconds: next(polls)() if seconds == 1.0 else None
        with (patch.dict(self.globals, WATCHED=[self.repo / "web", self.repo / "pkg"], time=clock,
                         DevServer=Mock(), addresses=lambda *_: [("Local", "http://localhost/")]),
              patch("sys.argv", ["web-dev.py"]), contextlib.redirect_stdout(io.StringIO())):
            web_dev["main"]()
        self.assertIsNone(next(polls, None))


class WatchedFilesTest(unittest.TestCase):
    def test_watch_list_includes_build_inputs_and_excludes_tests_and_live_tuning(self):
        root = web_dev["ROOT"]
        seen = web_dev["snapshot"]()
        for rel in ("assets/walk-settlers.png", "assets/walk-animals.png", "assets/wares.png",
                    "pkg/sim/world.blood", "apps/nativeweb/nativeweb.blood",
                    "web/host.js", "workspace.blood", "package.blood", "package.lock"):
            with self.subTest(path=rel):
                self.assertIn(root / rel, seen)
        for rel in ("assets/tune.txt", "pkg/sim/save_tests.blood", "apps/native/native_tests.blood",
                    "web/test_abi.mjs", "web/mock_gl.mjs", "web/probe.blood", "web/build_probe.py"):
            with self.subTest(path=rel):
                self.assertNotIn(root / rel, seen)

    def test_snapshot_skips_non_build_files_and_preserves_paths_and_stamps(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            included = ("pkg/sim/world.blood", "apps/nativeweb/nativeweb.blood",
                        "web/host.js", "web/gpu/layout.js", "web/gpu/live.mjs", "assets/icon.svg", "assets/tests.blood",
                        "workspace.blood", "package.blood", "package.lock", "pkg/tune.txt")
            for rel in included:
                path = root / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(rel)
            world = root / "pkg/sim/world.blood"
            stamp = 1_700_000_000_123_456_789
            os.utime(world, ns=(stamp, stamp))
            for rel in ("pkg/sim/world_tests.blood", "pkg/sim/world_spec.blood",
                        "pkg/sim/tests.blood", "apps/native/native_tests.blood",
                        "web/test_abi.mjs", "web/mock_gl.mjs", "web/probe.blood",
                        "web/build_probe.py", "pkg/sim/target/cache.blood", "web/.git/HEAD"):
                path = root / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(rel)
            tune = root / "assets" / "tune.txt"
            tune.write_text("test.size = 1\n")
            tune.with_suffix(".txt.tmp").write_text("temporary")
            with patch.dict(web_dev["snapshot"].__globals__, ROOT=root, WATCHED=[root], TUNE=tune):
                seen = web_dev["snapshot"]()
            self.assertEqual(set(seen), {root / rel for rel in included})
            self.assertEqual(seen[world], stamp)

    def test_snapshot_reports_edits_additions_and_deleted_files_and_roots(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            pkg = root / "pkg"
            old = pkg / "old.blood"
            nested = pkg / "sub" / "gone.js"
            web = root / "web"
            keep = web / "host.js"
            extra = web / "extra.js"
            for path in (old, nested, keep, extra):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("content")
            manifest = root / "workspace.blood"
            manifest.touch()
            with patch.dict(web_dev["snapshot"].__globals__, WATCHED=[pkg, web, manifest],
                            TUNE=root / "assets" / "tune.txt"):
                before = web_dev["snapshot"]()
                self.assertEqual(set(before), {old, nested, keep, extra, manifest})
                added = web / "added.js"
                added.touch()
                newer = before[manifest] + 1_000_000
                os.utime(manifest, ns=(newer, newer))
                extra.unlink()
                middle = web_dev["snapshot"]()
                self.assertEqual(middle[manifest], newer)
                self.assertEqual(web_dev["changed_paths"](before, middle), {extra, added, manifest})
                shutil.rmtree(pkg)
                after = web_dev["snapshot"]()
            self.assertEqual(set(after), {keep, added, manifest})
            self.assertEqual(web_dev["changed_paths"](middle, after), {old, nested})

    def test_snapshot_preserves_symlink_semantics(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            watched = root / "watched"
            outside = root / "outside"
            watched.mkdir()
            outside.mkdir()
            target = outside / "target.txt"
            target.write_text("target")
            link = watched / "link.txt"
            link.symlink_to(target)
            (watched / "linked").symlink_to(outside, target_is_directory=True)
            (watched / "broken.txt").symlink_to(outside / "missing.txt")
            real = watched / "real.blood"
            real.write_text("real")
            stamp = 1_700_000_000_123_456_789
            os.utime(target, ns=(stamp, stamp))
            with patch.dict(web_dev["snapshot"].__globals__, WATCHED=[watched],
                            TUNE=root / "assets" / "tune.txt"):
                before = web_dev["snapshot"]()
                self.assertEqual(set(before), {link, real})
                self.assertEqual(before[link], stamp)
                self.assertEqual(before[link], target.stat().st_mtime_ns)
                newer = stamp + 1_000_000_000
                os.utime(target, ns=(newer, newer))
                after = web_dev["snapshot"]()
            self.assertEqual(web_dev["changed_paths"](before, after), {link})
            self.assertEqual(after[link], newer)


if __name__ == "__main__":
    unittest.main()
