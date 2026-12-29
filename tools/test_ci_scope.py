"""Check selective CI against changed paths, including both sides of renames."""

from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / ".github/ci-scope.sh"


class ScopeTest(unittest.TestCase):
    def test_scope(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def git(*args):
                return subprocess.check_output(["git", "-c", "user.name=Test", "-c", "user.email=t@example.org",
                                                *args], cwd=root, text=True).strip()

            def scope(base):
                return subprocess.check_output(["bash", SCRIPT, base], cwd=root, text=True).strip()

            git("init", "-q")
            (root / "game").touch()
            git("add", ".")
            git("commit", "-qm", "base", "--no-gpg-sign")
            base = git("rev-parse", "HEAD")
            tool = root / "apps/turntable"
            tool.mkdir(parents=True)
            (tool / "input with spaces").touch()
            (root / "README.md").touch()
            git("add", ".")
            git("commit", "-qm", "tool", "--no-gpg-sign")
            self.assertEqual(scope(base), "tools_only=true")
            self.assertEqual(scope(""), "tools_only=false")
            git("mv", "game", "apps/turntable/game")
            git("commit", "-qm", "rename", "--no-gpg-sign")
            self.assertEqual(scope(git("rev-parse", "HEAD^")), "tools_only=false")
            self.assertEqual(scope(base), "tools_only=false")


if __name__ == "__main__":
    unittest.main()
