"""Both timing commands must own the same lock for the entire browser session."""

from concurrent.futures import Future
import fcntl
import http.server
from pathlib import Path
import runpy
import sys
import tempfile
import threading
import unittest
from unittest.mock import MagicMock, patch

TOOLS = Path(__file__).parent


class BrowserLock(unittest.TestCase):
    def test_runners_wait_and_release_even_on_failure(self):
        for script, entry, args in [
            ("bench-web.py", "benchmark", ["--runs", "1"]),
            ("webgpu/run.py", "bench", ["catalogue", "--runs", "1"]),
        ]:
            with self.subTest(script=script), tempfile.TemporaryDirectory() as tmp:
                main = runpy.run_path(str(TOOLS / script))["main"]
                argv = [script, *args]
                if script == "webgpu/run.py":
                    argv += ["--output", tmp]
                root = Path(tmp)
                (root / "build.json").write_text('{"ok": true, "id": "test"}')
                server = MagicMock()
                web = {"OUT": root, "DevServer": server}
                lock = root / "private.lock"
                attempted = threading.Event()
                entered = threading.Event()

                def private_lock(path, mode):
                    self.assertEqual(str(path), "/tmp/roadfolk-browser-perf.lock")
                    handle = lock.open(mode)
                    attempted.set()
                    return handle

                def assert_locked(*_):
                    with lock.open("a") as probe, self.assertRaises(BlockingIOError):
                        fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)

                context = server.return_value
                context.__enter__.return_value.shutdown.side_effect = assert_locked
                context.__exit__.side_effect = assert_locked

                def browser(*params):
                    first = not entered.is_set()
                    entered.set()
                    assert_locked()
                    if entry == "benchmark":
                        self.assertEqual(params[-1]["id"], "rebuilt")
                    if first:
                        raise RuntimeError("browser failed")

                def start():
                    # A blocked flock must not hold up the suite on timeout.
                    result = Future()

                    def run():
                        try:
                            result.set_result(main())
                        except BaseException as error:
                            result.set_exception(error)

                    threading.Thread(target=run, daemon=True).start()
                    return result

                with (patch.dict(main.__globals__, {"open": private_lock, entry: browser}),
                      patch.object(sys, "argv", argv),
                      patch("shutil.which", return_value="agent-browser"),
                      patch.object(runpy, "run_path", return_value=web),
                      patch.object(http.server, "ThreadingHTTPServer", server)):
                    with lock.open("a") as holder:
                        fcntl.flock(holder, fcntl.LOCK_EX)
                        run = start()
                        self.assertTrue(attempted.wait(2), "runner did not open the shared lock")
                        self.assertFalse(entered.wait(0.1), "browser started while another run held the lock")
                        (root / "build.json").write_text('{"ok": true, "id": "rebuilt"}')
                    with self.assertRaisesRegex(RuntimeError, "browser failed"):
                        run.result(timeout=3)
                    self.assertTrue(entered.is_set())
                    with lock.open("a") as probe:
                        fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    # A second launch starts with a free lock and exits normally.
                    start().result(timeout=3)
                    self.assertEqual(context.__enter__.return_value.shutdown.call_count, 2)
                    self.assertEqual(context.__exit__.call_count, 2)
                    with lock.open("a") as probe:
                        fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)


if __name__ == "__main__":
    unittest.main()
