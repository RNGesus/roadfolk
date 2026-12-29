"""Exercise handoff sharing with linked fixture checkouts and no compiler or GPU."""

import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import handoff


class HandoffTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        base = Path(scratch.name)
        self.root, self.other = base / "first", base / "second"
        self.env = {"XDG_CACHE_HOME": str(base / "cache")}
        for name in ("package.blood", "workspace.blood", "package.lock", "tools/blood.py", "tools/handoff.py",
                     "tools/worktree_cache.py", "pkg/x/main.blood", "apps/y/test.c", "fixtures/world", "assets/art",
                     "docs/concepts/ruins/tower-front.png"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name)
        (self.root / "workspace.blood").write_text('Workspace { members: ["pkg/x" "apps/y"] }')
        for args in (["init", "-q"], ["add", "."],
                     ["-c", "user.name=Test", "-c", "user.email=t@example.org", "commit", "-qm", "test", "--no-gpg-sign"],
                     ["worktree", "add", "-q", "--detach", self.other, "HEAD"]):
            subprocess.run(["git", *args], cwd=self.root, check=True)
        self.enterContext(patch.dict(os.environ, CI=""))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.host = self.enterContext(patch.object(handoff, "host", return_value="verified"))
        self.checks = self.enterContext(patch.object(handoff, "run_checks"))

    def run_at(self, root, fresh=False):
        handoff.handoff(root, self.env, fresh)

    def test_share_only_matching_inputs(self):
        self.run_at(self.root)
        self.run_at(self.other)
        self.checks.assert_called_once()
        painting = "docs/concepts/ruins/tower-front.png"
        for name in ("apps/y/test.c", "pkg/x/new_tests.blood", "assets/art", "fixtures/world", "package.lock", painting):
            (self.other / name).write_text("edited")
            self.run_at(self.other)
        (self.other / painting).unlink()
        self.run_at(self.other)
        self.host.return_value = "driver changed"
        self.run_at(self.other)
        self.env["BLOOD_CC"] = "new compiler"
        self.run_at(self.other)
        self.assertEqual(self.checks.call_count, 10)

    def test_failed_refresh_and_mid_run_change_cannot_pass(self):
        self.run_at(self.root)
        self.checks.side_effect = RuntimeError("failed")
        with self.assertRaisesRegex(RuntimeError, "failed"):
            self.run_at(self.other, fresh=True)
        self.checks.side_effect = lambda root, env: (root / "fixtures/world").write_text("new")
        with self.assertRaisesRegex(RuntimeError, "inputs changed"):
            self.run_at(self.root)
        self.checks.side_effect = None
        self.run_at(self.other)
        self.assertEqual(self.checks.call_count, 4)

    def test_recheck_after_wait_and_bypass_in_ci_or_unknown_host(self):
        self.run_at(self.root)
        self.host.side_effect = ["verified", "changed"]
        with self.assertRaisesRegex(RuntimeError, "inputs changed"):
            self.run_at(self.other)
        self.host.side_effect = OSError("no GPU probe")
        self.run_at(self.root)
        with patch.dict(os.environ, CI="true"):
            self.host.side_effect = AssertionError("probing in CI")
            self.run_at(self.root)
        self.assertEqual(self.checks.call_count, 3)


if __name__ == "__main__":
    unittest.main()
