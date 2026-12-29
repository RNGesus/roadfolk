"""Check the launcher's decisions without starting a compiler or loading the machine."""

import os
from pathlib import Path
import runpy
import unittest
from unittest.mock import Mock, patch

main = runpy.run_path(str(Path(__file__).with_name("blood.py")))["main"]


class BloodLauncherTest(unittest.TestCase):
    def test_only_standard_local_release_builds_use_the_shared_cache(self):
        release = Mock()
        root = str(Path(__file__).resolve().parents[1])
        cmd = ["build", "example.admin.main", "--release", "-o", "target/release/admin"]
        with (patch.dict(os.environ, {}, clear=True), patch("os.getcwd", return_value=root),
              patch.dict(main.__globals__, release=release), patch("os.execvp") as execute):
            main(cmd)
            main([*cmd[:-1], str(Path(root) / cmd[-1])])
            self.assertEqual(release.call_count, 2)
            release.assert_called_with("example.admin.main", "admin", wasm=False)
            wasm = ["build", "nativeweb", "--target", "wasm32-unknown-unknown", "--emit", "cdylib",
                    "--release", "-o", "target/release/nativeweb.wasm"]
            main(wasm)
            release.assert_called_with("nativeweb", "nativeweb.wasm", wasm=True)
            execute.assert_not_called()
            for other in ([*cmd, "--symbols"], [*cmd[:-1], "target/custom"],
                          ["build", "nativeweb", "--target", "wasm32-unknown-unknown", *cmd[2:]]):
                main(other)
                execute.assert_called_with("blood", ["blood", *other])
            os.environ["CI"] = "true"
            main(cmd)
            execute.assert_called_with("blood", ["blood", *cmd])
            main(wasm)
            execute.assert_called_with("blood", ["blood", *wasm])
            self.assertEqual(release.call_count, 3)

    def launch(self, *args, load=6, cpus=12, **environment):
        with (patch.dict(os.environ, environment, clear=True),
              patch("os.getloadavg", return_value=(load, 0, 0), create=True),
              patch("os.sched_getaffinity", return_value=set(range(cpus)), create=True),
              patch("os.execvp") as execute):
            main(list(args))
            execute.assert_called_once_with("blood", ["blood", *args])
            return dict(os.environ)

    def test_idle_uses_default_and_busy_limits_builds_and_tests(self):
        self.assertNotIn("BLOOD_JOBS", self.launch("test", "sim", load=5.9))
        self.assertEqual(self.launch("test", "pkg/walk", "-k", "two words")["BLOOD_JOBS"], "3")
        self.assertEqual(self.launch("build", "native.main", "--release")["BLOOD_JOBS"], "3")
        self.assertEqual(self.launch("build", "nativeweb", cpus=2)["BLOOD_JOBS"], "2")

    def test_user_worker_setting_and_ci_are_preserved(self):
        for jobs in ("1", "5"):
            self.assertEqual(self.launch("test", "walk", BLOOD_JOBS=jobs)["BLOOD_JOBS"], jobs)
        ci = dict(CI="true", BLOOD_NO_VERDICT_CACHE="1")
        self.assertEqual(self.launch("test", "--all-reaching", **ci), ci)

    def test_local_test_bakes_are_separate_from_game_and_compiler_caches(self):
        env = self.launch("test", "native", XDG_CACHE_HOME="/test/cache")
        self.assertEqual(env["XDG_CACHE_HOME"], "/test/cache")
        self.assertEqual(env["ROADFOLK_TEST_PROFILE"], "dev")
        self.assertEqual(self.launch("test", "native", "--release")["ROADFOLK_TEST_PROFILE"], "release")
        self.assertNotIn("ROADFOLK_TEST_PROFILE", self.launch("run", "native.main"))

    def test_missing_load_information_leaves_blood_in_charge(self):
        with (patch.dict(os.environ, {}, clear=True),
              patch("os.getloadavg", side_effect=OSError, create=True),
              patch("os.execvp") as execute):
            main(["check"])
            execute.assert_called_once_with("blood", ["blood", "check"])
            self.assertNotIn("BLOOD_JOBS", os.environ)

    def test_local_test_keeps_verdict_cache_and_other_settings(self):
        with patch("sys.stderr") as stderr:
            env = self.launch("test", "sim", BLOOD_NO_VERDICT_CACHE="1", BLOOD_TEST_TIMEOUT_MS="90000")
        self.assertNotIn("BLOOD_NO_VERDICT_CACHE", env)
        self.assertEqual(env["BLOOD_TEST_TIMEOUT_MS"], "90000")
        self.assertTrue(stderr.write.called)


if __name__ == "__main__":
    unittest.main()
