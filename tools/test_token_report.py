"""Run with python3 -I tools/test_token_report.py."""

import base64
import importlib.util
import json
import os
from pathlib import Path
import sqlite3
import struct
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("token_report", TOOLS / "token-report.py")
token_report = importlib.util.module_from_spec(spec)
spec.loader.exec_module(token_report)


def png_b64(w, h):
    head = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", w, h) + b"\x08\x06\0\0\0"
    return base64.b64encode(head + b"\0" * 32).decode()


def write_jsonl(path, records):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as fh:
        for r in records:
            fh.write(json.dumps(r) + "\n")


class TokenReportTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        env = patch.dict(os.environ, XDG_CACHE_HOME=str(self.root / "xdg"))
        env.start()
        self.addCleanup(env.stop)

    def tearDown(self):
        self.tmp.cleanup()

    def make_t3(self):
        db = self.root / "state.sqlite"
        con = sqlite3.connect(db)
        con.executescript("""
            create table projection_projects (project_id text, title text);
            create table orchestration_v2_projection_threads (thread_id text, project_id text, title text, payload_json text);
            create table orchestration_v2_projection_provider_threads (provider_thread_id text, provider text);
            create table orchestration_v2_projection_provider_turns (provider_thread_id text, thread_id text, started_at text, payload_json text);
            insert into projection_projects values ('p1', 'roadfolk'), ('p2', 'other');
            insert into orchestration_v2_projection_threads values
              ('t1', 'p1', 'Art round', '{"modelSelection":{"model":"opus"}}'),
              ('t2', 'p1', 'Pi job', '{}'),
              ('t3', 'p2', 'Elsewhere', '{}');
            insert into orchestration_v2_projection_provider_threads values ('pt1', 'claudeAgent'), ('pt2', 'pi'), ('pt3', 'codex');
        """)
        usage = lambda i, c, o: json.dumps({"turnTokenUsage": {"inputTokens": i, "cachedInputTokens": c, "outputTokens": o,
                                                         "models": ["claude-opus-5-5"] if o == 20 else []}})
        con.executemany("insert into orchestration_v2_projection_provider_turns values (?,?,?,?)", [
            ("pt1", "t1", "2026-12-01T10:00:00Z", usage(1000, 900, 10)),
            ("pt1", "t1", "2026-12-02T10:00:00Z", usage(2000, 1800, 20)),
            ("pt1", "t1", "2026-12-02T11:00:00Z", "{}"),
            ("pt2", "t2", "2026-12-01T10:00:00Z", usage(5, 0, 1)),
            ("pt3", "t3", "2026-12-01T10:00:00Z", usage(99999, 0, 9)),
        ])
        con.commit()
        con.close()
        return db

    def test_t3_rows_filter_project_and_skip_pi(self):
        rows = token_report.t3_rows(str(self.make_t3()), "roadfolk")
        self.assertEqual([(r["provider"], r["input"], r["model"]) for r in rows],
                         [("claudeAgent", 1000, "opus"), ("claudeAgent", 2000, "claude-opus-5-5")])

    def test_pi_rows_include_cache_and_dedupe(self):
        msg = {"type": "message", "id": "a1", "timestamp": "2026-12-03T01:00:00Z",
               "message": {"role": "assistant", "usage": {"input": 10, "cacheRead": 90, "cacheWrite": 0, "output": 5}}}
        write_jsonl(self.root / "pi/--x-roadfolk--/s1.jsonl", [
            {"type": "model_change", "provider": "opencode-go", "modelId": "flash"},
            {"type": "message", "id": "u0", "message": {"role": "user", "content": [{"type": "text", "text": "Fix  the\nwell"}]}},
            msg, msg,
            {"type": "message", "id": "u1", "message": {"role": "user"}}])
        write_jsonl(self.root / "pi/--other--/s2.jsonl", [msg | {"id": "b"}])
        rows = token_report.pi_rows(str(self.root / "pi"), "roadfolk")
        self.assertEqual(len(rows), 1)
        self.assertEqual((rows[0]["input"], rows[0]["cached"], rows[0]["model"], rows[0]["title"]),
                         (100, 90, "opencode-go/flash", "Fix the well"))

    def test_cached_pi_rows_track_rewrites_deletion_and_fork_order(self):
        cache = token_report.cache_directory()
        path = self.root / "pi/roadfolk"
        a, b = path / "a.jsonl", path / "b.jsonl"
        msg = {"type": "message", "id": "m", "timestamp": "2026-12-01",
               "message": {"role": "assistant", "usage": {"input": 1}}}

        def read():
            return token_report.pi_rows(self.root / "pi", "roadfolk", cache)

        write_jsonl(b, [msg])
        expected = read()
        with patch.object(token_report, "records", side_effect=AssertionError("unnecessary scan")):
            self.assertEqual(read(), expected)
        write_jsonl(a, [msg, msg | {"id": "n"}])
        self.assertEqual([(r["thread"], r["turns"]) for r in read()], [("a.jsonl", 1), ("a.jsonl", 0)])
        a.unlink()
        self.assertEqual(read(), expected)
        old = b.stat()
        msg["message"]["usage"]["input"] = 9
        replacement = path / "replacement"
        write_jsonl(replacement, [msg])
        os.utime(replacement, ns=(old.st_atime_ns, old.st_mtime_ns))
        replacement.replace(b)
        self.assertEqual(read()[0]["input"], 9)
        partial = json.dumps(msg | {"id": "x"})
        with b.open("a") as f:
            f.write(partial[:10])
        self.assertEqual(len(read()), 1)
        with b.open("a") as f:
            f.write(partial[10:] + "\n")
        self.assertEqual(len(read()), 2)

    def test_session_changing_during_scan_is_not_cached(self):
        cache = token_report.cache_directory()
        path = self.root / "a.jsonl"
        write_jsonl(path, [{"type": "model_change"}])

        def changing(records, since):
            yield from records
            with path.open("a") as f:
                f.write("{}\n")

        self.assertEqual(len(token_report.session_events(path, changing, cache)), 1)
        self.assertEqual(list(cache.iterdir()), [])

    def test_bad_cache_is_rebuilt_and_unsafe_cache_is_ignored(self):
        cache = token_report.cache_directory()
        write_jsonl(self.root / "pi/roadfolk/a.jsonl", [
            {"type": "message", "id": "a", "message": {"role": "assistant", "usage": {"input": 12}}}])
        rows = token_report.pi_rows(self.root / "pi", "roadfolk", cache)
        entry, = cache.iterdir()
        entry.write_bytes(b"damaged")
        self.assertEqual(token_report.pi_rows(self.root / "pi", "roadfolk", cache), rows)
        self.assertNotEqual(entry.read_bytes(), b"damaged")
        self.assertEqual(entry.stat().st_mode & 0o077, 0)
        cache.chmod(0o755)
        self.assertIsNone(token_report.cache_directory())

    def test_no_cache_bypasses_both_reads_and_writes_and_db_is_live(self):
        import contextlib
        import io
        db = self.make_t3()

        def run(*extra):
            out = io.StringIO()
            args = ["--t3-db", str(db), "--pi-sessions", str(self.root / "pi"), "--json", *extra]
            with contextlib.redirect_stdout(out):
                self.assertEqual(token_report.main(args), 0)
            return json.loads(out.getvalue())

        before = run("--no-cache")
        self.assertFalse((self.root / "xdg").exists())
        self.assertEqual(run(), before)
        with contextlib.closing(sqlite3.connect(db)) as con, con:
            con.execute("delete from orchestration_v2_projection_provider_turns where started_at like '2026-12-01%'")
        with patch.object(token_report, "cache_directory", side_effect=AssertionError("unexpected cache access")):
            live = run("--no-cache")
        self.assertEqual(live["totals"][0]["input"], 2000)
        self.assertEqual(run(), live)

    def test_image_tokens_downscale(self):
        self.assertEqual(token_report.image_tokens(png_b64(750, 100)), 100)
        # 3000x2000 is scaled to fit 1.15 MP: about 1533 tokens.
        self.assertAlmostEqual(token_report.image_tokens(png_b64(3000, 2000)), 1533, delta=2)

    def test_claude_images_split_live_and_resend(self):
        img = {"type": "image", "source": {"data": png_b64(750, 100)}}
        call = lambda mid: {"type": "assistant", "message": {"id": mid, "usage": {"cache_read_input_tokens": 1000}}}
        write_jsonl(self.root / "cl/-x-roadfolk/s.jsonl", [
            {"type": "assistant", "message": {"id": "m1", "usage": {"input_tokens": 500}, "content": [
                {"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "agent-browser press w; agent-browser screenshot /s/live.png"}},
                {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "/s/live.png"}},
                {"type": "tool_use", "id": "r2", "name": "Read", "input": {"file_path": "/s/sheet.png"}}]}},
            {"type": "user", "uuid": "u1", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "r1", "content": [img]},
                {"type": "tool_result", "tool_use_id": "r2", "content": [img]}]}},
            call("m2"), call("m2"), call("m3"),
            {"type": "system", "subtype": "compact_boundary"},
            call("m4")])
        im = token_report.claude_images(str(self.root / "cl"), "roadfolk")
        self.assertEqual(im["context"], 3500)
        self.assertEqual(im["kinds"]["live browser screenshot"], {"images": 1, "first_read": 100, "resent": 200})
        self.assertEqual(im["kinds"]["other image read"]["resent"], 200)
        self.assertEqual((im["steering_sessions"], im["steering_commands"]), (1, 1))

    def test_image_cache_replays_forks_and_obeys_since(self):
        cache = token_report.cache_directory()
        source = self.root / "cl"
        image = {"type": "image", "source": {"data": png_b64(750, 100)}}
        events = [
            {"type": "assistant", "timestamp": "2026-12-01", "message": {"content": [
                {"type": "tool_use", "id": "t", "name": "Read", "input": {"file_path": "/private.png"}}]}},
            {"type": "user", "timestamp": "2026-12-01", "uuid": "x", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t", "content": [image]}]}},
            {"type": "assistant", "timestamp": "2026-12-02", "message": {"id": "m", "usage": {"input_tokens": 2}}}]
        write_jsonl(source / "roadfolk/a.jsonl", events)
        write_jsonl(source / "roadfolk/b.jsonl", events + [
            {"type": "assistant", "timestamp": "2026-12-02", "message": {"id": "n", "usage": {"input_tokens": 7}}}])
        first = token_report.claude_images(source, "roadfolk", cache=cache)
        self.assertEqual(first["context"], 9)
        self.assertEqual(first["kinds"]["other image read"], {"images": 1, "first_read": 100, "resent": 200})
        with patch.object(token_report, "records", side_effect=AssertionError("unexpected scan")):
            self.assertEqual(token_report.claude_images(source, "roadfolk", cache=cache), first)
        for entry in cache.iterdir():
            self.assertNotIn(b"private.png", entry.read_bytes())
            self.assertNotIn(image["source"]["data"].encode(), entry.read_bytes())
        later = token_report.claude_images(source, "roadfolk", "2026-12-02", cache)
        self.assertEqual(later["kinds"], {})
        self.assertEqual(later["context"], 9)

    def test_main_json(self):
        import io, contextlib
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = token_report.main(["--t3-db", str(self.make_t3()), "--pi-sessions", str(self.root / "none"),
                                      "--since", "2026-12-02", "--json"])
        self.assertEqual(code, 0)
        report = json.loads(out.getvalue())
        self.assertEqual(report["totals"][0] | {}, {"provider": "claudeAgent", "threads": 1, "turns": 1,
                                                    "input": 2000, "cached": 1800, "cache_write": 0, "output": 20})


if __name__ == "__main__":
    unittest.main()
