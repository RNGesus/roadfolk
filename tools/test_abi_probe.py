"""Probe isolation and reuse without installing Blood."""

import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

build = runpy.run_path(str(Path(__file__).resolve().parents[1] / "web/build_probe.py"))["build"]


class ProbeTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        for name in ("package.blood", "package.lock", "tools/blood.py", "tools/release_cache.py",
                     "tools/worktree_cache.py",
                     "pkg/platform/package.blood", "pkg/platform/gpu.blood", "pkg/sim/package.blood",
                     "pkg/sim/world.blood", "web/probe.blood", "web/build_probe.py"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name)
        (self.root / "workspace.blood").write_text('Workspace {\n  toolchain: "1.2.3"\n}')
        self.workspaces = []
        for stub in (patch.dict(os.environ, CI=""), patch("subprocess.run", side_effect=self.compile)):
            stub.start()
            self.addCleanup(stub.stop)

    def compile(self, cmd, *, cwd, **kwargs):
        if cmd == ["blood", "--version"]:
            return subprocess.CompletedProcess(cmd, 0, stdout=b"blood 1.2.3")
        self.assertEqual(cmd[:-1], ["blood", "build", "probe", "--target", "wasm32-unknown-unknown",
                                   "--emit", "cdylib", "-o"])
        self.workspaces.append(cwd)
        self.assertIn('toolchain: "1.2.3"', (cwd / "workspace.blood").read_text())
        self.assertIn("pub fn probe_stride", (cwd / "platform/gpu.blood").read_text())
        self.assertNotIn("probe_stride", (self.root / "pkg/platform/gpu.blood").read_text())
        if (cwd / "probe/probe.blood").read_text() == "broken":
            return subprocess.CompletedProcess(cmd, 1, stderr="probe error")
        Path(cmd[-1]).write_bytes(b"\0asm\x01\0\0\0" + bytes([len(self.workspaces)]))
        return subprocess.CompletedProcess(cmd, 0)

    def test_only_prepare_on_miss_and_keep_assertions_out_of_the_key(self):
        path = build(self.root)
        (self.root / "web/test_abi.mjs").write_text("new assertion")
        with patch("shutil.copytree", side_effect=AssertionError("unexpected workspace copy")):
            self.assertEqual(build(self.root), path)
        self.assertEqual(len(self.workspaces), 1)
        for name in ("web/probe.blood", "web/build_probe.py", "pkg/platform/gpu.blood",
                     "pkg/sim/world.blood", "package.lock"):
            previous = path.read_bytes()
            (self.root / name).write_text("changed")
            self.assertNotEqual(build(self.root).read_bytes(), previous, name)
        self.assertTrue(all(not cwd.exists() for cwd in self.workspaces))

    def test_failure_retains_the_good_module_and_ci_always_compiles(self):
        path = build(self.root)
        original = path.read_bytes()
        source = self.root / "web/probe.blood"
        source.write_text("broken")
        with self.assertRaisesRegex(RuntimeError, "probe error"):
            build(self.root)
        self.assertFalse(self.workspaces[-1].exists())
        self.assertEqual(path.read_bytes(), original)
        source.write_text("web/probe.blood")
        self.assertEqual(build(self.root).read_bytes(), original)
        with patch.dict(os.environ, CI="true"):
            self.assertNotEqual(build(self.root).read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
