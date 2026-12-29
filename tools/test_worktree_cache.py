"""Cross-checkout sharing only touches private, disposable output directories."""

from concurrent.futures import ThreadPoolExecutor
import fcntl
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from worktree_cache import cache_dir, shared_output, trim


class WorktreeCacheTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        base = Path(scratch.name)
        self.root = base / "checkout"
        self.root.mkdir()
        self.env = {"XDG_CACHE_HOME": str(base / "cache")}
        self.key = hashlib.sha256(b"example").hexdigest()
        self.output = self.root / "artifact"
        subprocess.run(["git", "init", "-q", self.root], check=True)

    def test_isolated_repository_and_corrupt_entry(self):
        with shared_output(self.root, self.env, self.key, self.output) as hit:
            self.assertFalse(hit)
            self.output.write_bytes(b"good")
        directory = cache_dir(self.root, self.env)
        other = self.root.parent / "other"
        subprocess.run(["git", "init", "-q", other], check=True)
        self.assertNotEqual(directory, cache_dir(other, self.env))
        (directory / self.key).write_bytes(b"torn")
        with shared_output(self.root, self.env, self.key, self.output) as hit:
            self.assertFalse(hit)
            self.output.write_bytes(b"repaired")
        self.output.unlink()
        with shared_output(self.root, self.env, self.key, self.output) as hit:
            self.assertTrue(hit)
            self.assertEqual(self.output.read_bytes(), b"repaired")

    def test_linked_checkouts_use_the_same_directory(self):
        other = self.root.parent / "linked"
        subprocess.run(["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                        "commit", "-q", "--allow-empty", "--no-gpg-sign", "-m", "fixture"], cwd=self.root, check=True)
        subprocess.run(["git", "worktree", "add", "-q", "--detach", other, "HEAD"], cwd=self.root, check=True)
        self.assertEqual(cache_dir(self.root, self.env), cache_dir(other, self.env))

    def test_trim_leaves_active_builds_and_non_cache_files_alone(self):
        directory = cache_dir(self.root, self.env)
        active, old, latest = [directory / (char * 64) for char in "abc"]
        note = directory / "notes"
        for i, path in enumerate([active, old, latest, note]):
            path.write_bytes(b"abcd")
            os.utime(path, (i, i))
        with patch("worktree_cache.MAX_BYTES", 4), active.open("rb") as f:
            fcntl.flock(f, fcntl.LOCK_EX)
            trim(directory)
        self.assertEqual(set(directory.iterdir()), {active, latest, note})

    def test_failed_build_missing_cache_and_disabled_reuse(self):
        with self.assertRaisesRegex(RuntimeError, "failed"):
            with shared_output(self.root, self.env, self.key, self.output):
                self.output.write_bytes(b"partial")
                raise RuntimeError("failed")
        with shared_output(self.root, self.env, self.key, self.output) as hit:
            self.assertFalse(hit)
            self.output.write_bytes(b"good")
        with shared_output(self.root, self.env, None, self.output) as hit:
            self.assertFalse(hit)
        with shared_output(self.root, {"XDG_CACHE_HOME": str(self.output)}, self.key, self.output) as hit:
            self.assertFalse(hit)

    def test_same_input_waits_and_an_unrelated_input_does_not(self):
        entered = threading.Event()

        def request(key):
            path = self.root / key
            entered.set()
            with shared_output(self.root, self.env, key, path) as hit:
                if not hit:
                    path.write_bytes(b"new")
                return hit, path.read_bytes()

        with ThreadPoolExecutor(max_workers=2) as pool:
            with shared_output(self.root, self.env, self.key, self.output) as hit:
                self.assertFalse(hit)
                same = pool.submit(request, self.key)
                self.assertTrue(entered.wait(2))
                different = pool.submit(request, hashlib.sha256(b"other").hexdigest())
                self.assertEqual(different.result(timeout=3), (False, b"new"))
                self.assertFalse(same.done())
                self.output.write_bytes(b"first")
            self.assertEqual(same.result(timeout=3), (True, b"first"))


if __name__ == "__main__":
    unittest.main()
