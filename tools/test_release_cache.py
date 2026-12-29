"""Release cache tests use a fake compiler and a temporary workspace."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from release_cache import ensure
WASM = ["--target", "wasm32-unknown-unknown", "--emit", "cdylib"]
WASM_HEADER = b"\0asm\x01\0\0\0"


class ReleaseCacheTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.source = self.root / "apps/pngdiff/pixels.blood"
        for name in ("package.blood", "workspace.blood", "package.lock", "tools/blood.py", "tools/release_cache.py",
                     "tools/worktree_cache.py",
                     "apps/pngdiff/package.blood", "apps/pngdiff/main.blood", "apps/pngdiff/pixels.blood"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name)
        self.env = {"BLOOD_CPU": "generic"}
        self.packages = {"pngdiff": ("apps/pngdiff", ["image"])}
        self.version = b"blood 0.0.26"
        self.builds = 0
        stub = patch("subprocess.run", side_effect=self.compile)
        self.addCleanup(stub.stop)
        stub.start()

    def tool(self, entry="pngdiff.pixels.main", name="pixels"):
        return ensure(self.root, entry, name, self.env, reuse=True)

    def compile(self, cmd, **kwargs):
        if cmd == ["blood", "--version"]:
            return subprocess.CompletedProcess(cmd, 0, stdout=self.version)
        if cmd[1:3] == ["pkg", "info"]:
            if cmd[3] == "image":
                source, deps = {"kind": "git", "hash": "locked"}, []
            else:
                path, deps = self.packages[cmd[3]]
                source = {"kind": "workspace", "path": path}
            return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps(dict(source=source, deps=deps)))
        self.assertEqual(cmd[1], "build")
        self.assertEqual(cmd[-3:-1], ["--release", "-o"])
        self.builds += 1
        output = Path(cmd[-1])
        if cmd[3:-3] == WASM:
            output.write_bytes(WASM_HEADER + str(self.builds).encode())
        else:
            output.write_text(f"build {self.builds}")
            output.chmod(0o755)
        if self.source.read_text() == "editing":
            self.source.write_text("updated during build")
        return subprocess.CompletedProcess(cmd, int(self.source.read_text() == "broken"))

    def test_reuse_ignores_unrelated_edits(self):
        exe = self.tool()
        self.assertEqual(exe, self.root / "target/release/pixels")
        self.source.touch()
        self.source.with_name("pixels_tests.blood").write_text("new test")
        (self.root / "web.js").write_text("changed")
        self.assertEqual(self.tool(), exe)
        self.assertEqual(self.builds, 1)

    def test_workspace_membership_rechecks_resolution_and_preserves_settings(self):
        manifest = self.root / "workspace.blood"
        original = 'Workspace { toolchain: "0.0.26" members: ["apps/pngdiff"] }'
        manifest.write_text(original)
        self.tool()
        added = original.replace("]", ' "apps/other"]')
        manifest.write_text(added)
        self.assertEqual(self.tool().read_text(), "build 1")
        self.packages["pngdiff"] = "apps/pngdiff", ["other"]
        self.packages["other"] = "apps/other", []
        (self.root / "apps/other").mkdir()
        (self.root / "apps/other/package.blood").touch()
        manifest.write_text(added + "\n")
        self.assertEqual(self.tool().read_text(), "build 2")
        manifest.write_text(added.replace("26", "27"))
        self.assertEqual(self.tool().read_text(), "build 3")
        manifest.write_text(added.replace("members:", "custom: true members:"))
        self.assertEqual(self.tool().read_text(), "build 4")

    def test_shared_key_ignores_only_unrelated_members(self):
        manifest = self.root / "workspace.blood"
        original = 'Workspace { toolchain: "0.0.26" members: ["apps/pngdiff"] }'
        shared = self.root / "shared"
        shared.mkdir()
        with patch("worktree_cache.cache_dir", return_value=shared):
            manifest.write_text(original)
            self.tool()
            manifest.write_text(original.replace("]", ' "apps/other"]'))
            self.assertEqual(self.tool(name="second").read_text(), "build 1")
            manifest.write_text(original.replace("26", "27"))
            self.assertEqual(self.tool(name="third").read_text(), "build 2")

    def test_wasm_target_linker_and_module_contents(self):
        def wasm():
            return ensure(self.root, "pngdiff", "example", self.env, flags=WASM, reuse=True)

        self.tool("pngdiff", "example")
        module = wasm()
        self.assertEqual(module.read_bytes(), WASM_HEADER + b"2")
        self.assertEqual(wasm(), module)  # No native execute bit required.
        self.assertEqual(self.builds, 2)
        module.write_bytes(WASM_HEADER + b"damaged")
        wasm()
        self.assertEqual(self.builds, 3)
        linker = self.root / "wasm-ld"
        linker.touch()
        linker.chmod(0o755)
        self.env["BLOOD_WASM_LD"] = str(linker)
        wasm()
        linker.rename(self.root / "old-linker")
        wasm()
        self.assertEqual(self.builds, 5)
        self.assertEqual(self.tool("pngdiff", "example").read_text(), "build 6")

    def test_content_changes_file_set_and_toolchain_invalidate(self):
        self.tool()
        old = self.source.stat()
        self.source.write_bytes(b"x" * old.st_size)
        os.utime(self.source, ns=(old.st_atime_ns, old.st_mtime_ns))
        self.assertEqual(self.tool().read_text(), "build 2")
        extra = self.source.with_name("extra.blood")
        extra.touch()
        self.assertEqual(self.tool().read_text(), "build 3")
        extra.unlink()
        self.assertEqual(self.tool().read_text(), "build 4")
        (self.root / "package.lock").write_text("new dependencies")
        self.assertEqual(self.tool().read_text(), "build 5")
        self.version = b"next compiler"
        self.assertEqual(self.tool().read_text(), "build 6")
        self.env["BLOOD_CPU"] = "native"
        self.assertEqual(self.tool().read_text(), "build 7")

    def test_damaged_binary_and_failed_rebuild(self):
        exe = self.tool()
        exe.write_text("changed")
        self.assertEqual(self.tool().read_text(), "build 2")
        exe.chmod(0o644)
        self.assertEqual(self.tool().read_text(), "build 3")
        exe.unlink()
        self.assertEqual(self.tool().read_text(), "build 4")
        self.source.write_text("broken")
        with self.assertRaisesRegex(RuntimeError, "Could not build"):
            self.tool()
        self.assertEqual(exe.read_text(), "build 4")
        self.source.write_text("fixed")
        self.assertEqual(self.tool().read_text(), "build 6")

    def test_unverified_binary_and_mid_build_edit(self):
        exe = self.tool()
        exe.with_suffix(".build.json").unlink()
        self.assertEqual(self.tool().read_text(), "build 2")
        self.source.write_text("editing")
        with self.assertRaisesRegex(RuntimeError, "inputs changed"):
            self.tool()
        self.assertEqual(exe.read_text(), "build 2")
        self.assertEqual(self.tool().read_text(), "build 4")

    def test_shared_outputs_are_independent_and_rechecked_against_local_sources(self):
        for name in ("worktree", "shared"):
            (self.root / name).mkdir()
        other = self.root / "worktree"
        for name in ("package.blood", "workspace.blood", "package.lock"):
            shutil.copyfile(self.root / name, other / name)
        for name in ("apps", "tools"):
            shutil.copytree(self.root / name, other / name)
        with patch("worktree_cache.cache_dir", return_value=self.root / "shared"):
            first = self.tool()
            second = ensure(other, "pngdiff.pixels.main", "pixels", self.env, reuse=True)
            self.assertEqual(self.builds, 1)
            self.assertFalse(first.samefile(second))
            self.assertTrue(os.access(second, os.X_OK))
            second.write_text("changed outside build")
            self.assertEqual(first.read_text(), "build 1")
            ensure(other, "pngdiff.pixels.main", "pixels", self.env, reuse=True)
            self.assertEqual(second.read_text(), "build 1")
            (other / "apps/pngdiff/main.blood").write_text("different branch")
            ensure(other, "pngdiff.pixels.main", "pixels", self.env, reuse=True)
            self.assertEqual(second.read_text(), "build 2")
            self.assertEqual(self.builds, 2)

    def test_shared_hit_cannot_publish_after_an_input_change(self):
        shared = self.root / "shared"
        shared.mkdir()
        with patch("worktree_cache.cache_dir", return_value=shared):
            exe = self.tool()
            exe.unlink()

        def edit(*args):
            self.source.write_text("updated while waiting")
            return shared

        with patch("worktree_cache.cache_dir", side_effect=edit):
            with self.assertRaisesRegex(RuntimeError, "inputs changed"):
                self.tool()
            self.assertFalse(exe.exists())
        self.assertEqual(self.builds, 1)

    def test_explicit_fresh_build_skips_both_caches(self):
        self.tool()
        self.env["ROADFOLK_BUILD_CACHE"] = "0"
        with patch("worktree_cache.cache_dir", side_effect=AssertionError("shared cache accessed")):
            self.assertEqual(self.tool().read_text(), "build 2")

    def test_graph_changes_and_transitive_native_sources(self):
        for name, deps in (("app", ["engine"]), ("engine", ["platform"]), ("platform", [])):
            directory = "pkg/" + name
            self.packages[name] = directory, deps
            folder = self.root / directory
            folder.mkdir(parents=True)
            (folder / "package.blood").touch()

        def game():
            return self.tool("app.main", "game").read_text()

        self.assertEqual(game(), "build 1")
        self.source.write_text("unrelated")
        self.assertEqual(game(), "build 1")
        for i, name in enumerate(("platform.c", "local.h", "gpu.blood"), start=2):
            (self.root / "pkg/platform" / name).write_text("new input")
            self.assertEqual(game(), f"build {i}")
        self.packages["engine"] = "pkg/engine", []
        (self.root / "pkg/engine/package.blood").write_text("removed dependency")
        self.assertEqual(game(), "build 5")
        (self.root / "pkg/platform/gpu.blood").unlink()
        self.assertEqual(game(), "build 5")

    def test_entry_changes_at_same_output_and_corrupt_stamp(self):
        exe = self.tool()
        self.assertEqual(self.tool("pngdiff.main").read_text(), "build 2")
        exe.with_suffix(".build.json").write_text("{")
        self.assertEqual(self.tool("pngdiff.main").read_text(), "build 3")
        self.assertEqual(self.tool(name="second").read_text(), "build 4")
        self.assertEqual(self.tool("pngdiff.main").read_text(), "build 3")


if __name__ == "__main__":
    unittest.main()
