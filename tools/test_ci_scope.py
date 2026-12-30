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
            self.assertEqual(scope(base), "tools_only=true\nsettlers=false")
            self.assertEqual(scope(""), "tools_only=false\nsettlers=true")
            git("mv", "game", "apps/turntable/game")
            git("commit", "-qm", "rename", "--no-gpg-sign")
            self.assertEqual(scope(git("rev-parse", "HEAD^")), "tools_only=false\nsettlers=false")
            self.assertEqual(scope(base), "tools_only=false\nsettlers=true")

            def changed(*names):
                for name in names:
                    path = root / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.touch()
                git("add", ".")
                git("commit", "-qm", "change", "--no-gpg-sign")
                return scope(git("rev-parse", "HEAD^"))

            self.assertEqual(changed("apps/settlers/draw.blood"), "tools_only=true\nsettlers=true")
            for name in ("assets/walk-settlers.png", "pkg/vox/models.blood", "pkg/walk/carriers.blood",
                         "pkg/scene/sprites.blood", "apps/native/settlement.blood"):
                self.assertEqual(changed(name), "tools_only=false\nsettlers=true", name)
            self.assertEqual(changed("apps/native/main.blood", "pkg/pixfolk/gestures.blood"),
                             "tools_only=false\nsettlers=true")
            git("mv", "apps/settlers/draw.blood", "apps/turntable/draw.blood")
            git("commit", "-qm", "move tool", "--no-gpg-sign")
            self.assertEqual(scope(git("rev-parse", "HEAD^")), "tools_only=true\nsettlers=true")
            self.assertEqual(changed("pkg/sim/roads.blood", "pkg/pixfolk/README.md"),
                             "tools_only=false\nsettlers=false")


if __name__ == "__main__":
    unittest.main()
