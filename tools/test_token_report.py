"""Run with python3 -I tools/test_token_report.py."""

import base64
import importlib.util
import json
import os
from pathlib import Path
import sqlite3
import struct
import sys
import tempfile
import unittest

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
