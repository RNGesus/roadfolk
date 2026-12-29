#!/usr/bin/env python3
"""Summarise agent token usage for one project across T3 Code, Claude Code, Codex and Pi.

Sources (all read-only):
  - T3 Code's state database: per-turn usage for Claude, Codex and Antigravity threads.
  - Pi session transcripts: T3 records no usage for Pi, so Pi always comes from these.
  - Claude Code transcripts, only with --images: which images were read, and how many
    tokens they cost when first read and when resent until the next compaction.

Usage:
  python3 -I tools/token-report.py                  # per provider/model, then the heaviest threads
  python3 -I tools/token-report.py --since 2026-12-01 --top 20
  python3 -I tools/token-report.py --by day
  python3 -I tools/token-report.py --images         # include Claude image usage
  python3 -I tools/token-report.py --json           # machine-readable

The private local cache stores usage summaries, including Pi thread titles (up
to 55 characters). Use --no-cache to skip it. The T3 database is queried live.

Token counts are as the providers report them. Input includes cached input. Image tokens are
estimated from image dimensions (long edge <= 1568 px, <= 1.15 MP, width*height/750), and the
resend figure is an upper bound: it assumes an image stays in context until compaction.
"""

import argparse
import base64
import collections
from contextlib import suppress
import glob
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import stat
import struct
import sys
import tempfile

HOME = os.path.expanduser("~")
DEFAULT_T3_DB = "/opt/t3code/userdata/statev2.sqlite"

T3_QUERY = """
select p.provider, t.thread_id, t.title,
       coalesce(json_extract(t.payload_json, '$.modelSelection.model'), '?'),
       substr(pt.started_at, 1, 10),
       json_extract(pt.payload_json, '$.turnTokenUsage')
from orchestration_v2_projection_provider_turns pt
join orchestration_v2_projection_provider_threads p on p.provider_thread_id = pt.provider_thread_id
join orchestration_v2_projection_threads t on t.thread_id = pt.thread_id
join projection_projects pj on pj.project_id = t.project_id
where pj.title = ? and p.provider is not 'pi' and json_extract(pt.payload_json, '$.turnTokenUsage') is not null
"""


def usage_row(provider, thread, title, model, day, inp, cached, cache_write, out):
    return {"provider": provider, "thread": thread, "title": title, "model": model, "day": day,
            "turns": 1, "input": inp, "cached": cached, "cache_write": cache_write, "output": out}


def t3_rows(db_path, project):
    """Usage per turn from T3. Pi rows are skipped: T3 leaves their usage empty."""
    if not os.path.exists(db_path):
        return []
    con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    try:
        rows = []
        for provider, thread, title, model, day, usage in con.execute(T3_QUERY, (project,)):
            u = json.loads(usage)
            if "inputTokens" not in u:
                continue
            model = (u.get("models") or [model])[0]  # the model that ran, not the thread's current pick
            rows.append(usage_row(provider, thread, title, model, day or "?", u.get("inputTokens", 0),
                                  u.get("cachedInputTokens", 0), u.get("cacheCreationTokens", 0),
                                  u.get("outputTokens", 0)))
        return rows
    finally:
        con.close()


def cache_directory():
    """Only store summaries in an owner-private directory."""
    base = Path(os.environ.get("XDG_CACHE_HOME") or os.path.join(HOME, ".cache"))
    if not base.is_absolute():
        return None
    directory = base / "roadfolk/token-report"
    try:
        directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        info = directory.lstat()
        if stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid() and not info.st_mode & 0o077:
            return directory
    except OSError:
        pass
    return None


def records(source):
    for line in source:
        try:
            record = json.loads(line)
        except ValueError:
            continue  # Interrupted or still being written.
        if isinstance(record, dict):
            yield record


def fingerprint(source):
    st = os.fstat(source.fileno())
    return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns


def session_events(path, extract, cache, since=None):
    """Reuse unchanged files. Always replay cross-file deduplication in path order."""
    with open(path, errors="replace") as source:
        if cache is None:
            return list(extract(records(source), since))
        stamp = fingerprint(source)
        name = hashlib.sha256(os.fsencode(os.path.abspath(path))).hexdigest()
        dest = cache / f"{extract.__name__}-{name}"
        # Bind the checksum to the schema, source and options. A partial write,
        # changed file or different image window must miss.
        key = repr((1, name, stamp, since, extract.__name__)).encode()
        try:
            blob = dest.read_bytes()
            if blob[:32] == hashlib.sha256(key + blob[32:]).digest():
                return json.loads(blob[32:])
        except (OSError, ValueError):
            pass
        events = list(extract(records(source), since))
        if fingerprint(source) != stamp:
            return events
    # A full or read-only cache must not prevent reporting.
    with suppress(OSError):
        data = json.dumps(events, separators=(",", ":")).encode()
        tmp = tempfile.NamedTemporaryFile(dir=cache, delete=False)
        try:
            with tmp:
                tmp.write(hashlib.sha256(key + data).digest())
                tmp.write(data)
            os.replace(tmp.name, dest)
        finally:
            Path(tmp.name).unlink(missing_ok=True)
    return events


def pi_usage(records, _since):
    model, title = "?", None
    for d in records:
        m = d.get("message")
        if title is None and isinstance(m, dict) and m.get("role") == "user":
            text = " ".join(b.get("text", "") for b in m.get("content") or [] if isinstance(b, dict))
            title = " ".join(text.split())[:55] or None
        if d.get("type") == "model_change":
            model = f"{d.get('provider', '')}/{d.get('modelId', '')}"
        if d.get("type") != "message" or not isinstance(m, dict) or m.get("role") != "assistant":
            continue
        u = m.get("usage")
        if u:
            cached, written = u.get("cacheRead", 0), u.get("cacheWrite", 0)
            yield (d.get("id"), title, model, (d.get("timestamp") or "?")[:10],
                   u.get("input", 0) + cached + written, cached, written, u.get("output", 0))


def pi_rows(sessions_dir, project, cache=None):
    """Usage per assistant message from Pi transcripts whose folder names the project."""
    rows, seen, turns = [], set(), set()
    for path in sorted(glob.glob(os.path.join(sessions_dir, f"*{project}*", "*.jsonl"))):
        thread = os.path.basename(path)
        for mid, title, model, day, *usage in session_events(path, pi_usage, cache):
            if mid in seen:
                continue
            seen.add(mid)
            row = usage_row("pi", thread, title or thread, model, day, *usage)
            # Pi has no turn boundary. Count one turn per thread and day.
            row["turns"] = int((thread, day) not in turns)
            turns.add((thread, day))
            rows.append(row)
    return rows


def image_tokens(b64):
    """Estimate image tokens from the PNG header; JPEGs fall back to a size-based guess."""
    head = base64.b64decode(b64[:64] + "=" * (-len(b64[:64]) % 4), validate=False) if b64 else b""
    if head[:8] == b"\x89PNG\r\n\x1a\n" and len(head) >= 24:
        w, h = struct.unpack(">II", head[16:24])
        if w and h:
            s = min(1.0, 1568 / max(w, h), (1_150_000 / (w * h)) ** 0.5)
            return int(w * s * h * s / 750)
    return max(1, len(b64) * 3 // 4 // 60) if b64 else 0


SHOT = re.compile(r"agent-browser[^;&|\n]*?screenshot[^;&|\n]*?([\w.$/{}-]+\.(?:png|jpe?g|webp))")
STEER = re.compile(r"agent-browser[^;&|\n]*?\b(press|keydown|keyup|click|mouse|type|fill|scroll)\b")


def image_events(records, since):
    """Keep only IDs, categories and counts, never commands or image bytes."""
    shots, tools = set(), {}
    for d in records:
        if since and (d.get("timestamp") or "9")[:10] < since:
            continue
        if d.get("type") == "system" and d.get("subtype") == "compact_boundary":
            yield ("reset", None)
        m = d.get("message")
        if not isinstance(m, dict):
            continue
        if d.get("type") == "assistant":
            for b in m.get("content") or []:
                if isinstance(b, dict) and b.get("type") == "tool_use":
                    inp = b.get("input") or {}
                    tools[b.get("id")] = (b.get("name"), os.path.basename(inp.get("file_path") or ""))
                    command = inp.get("command") or ""
                    shots.update(os.path.basename(s) for s in SHOT.findall(command))
                    yield ("tool", b.get("id"), bool(STEER.search(command)))
            u = m.get("usage")
            if u:
                yield ("usage", m.get("id"), u.get("input_tokens", 0) + u.get("cache_read_input_tokens", 0)
                       + u.get("cache_creation_input_tokens", 0))
        elif d.get("type") == "user" and isinstance(m.get("content"), list):
            for b in m["content"]:
                if not (isinstance(b, dict) and b.get("type") == "tool_result" and isinstance(b.get("content"), list)):
                    continue
                for x in b["content"]:
                    if not (isinstance(x, dict) and x.get("type") == "image"):
                        continue
                    tokens = image_tokens((x.get("source") or {}).get("data", ""))
                    name, file_name = tools.get(b.get("tool_use_id"), ("?", ""))
                    if file_name in shots:
                        kind = "live browser screenshot"
                    elif name == "Read":
                        kind = "other image read"
                    else:
                        kind = f"image from {name}"
                    yield ("image", d.get("uuid"), b.get("tool_use_id"), kind, tokens)


def claude_images(projects_dir, project, since=None, cache=None):
    """Forks repeat their parent's messages, tools and images."""
    stats = collections.defaultdict(lambda: {"images": 0, "first_read": 0, "resent": 0})
    seen_msg, seen_img, seen_tool = set(), set(), set()
    steering, context = collections.Counter(), 0
    pattern = os.path.join(projects_dir, f"*{project}*", "**", "*.jsonl")
    for path in sorted(glob.glob(pattern, recursive=True)):
        session = os.path.basename(path)[:8]
        live = collections.Counter()
        for event in session_events(path, image_events, cache, since):
            match event:
                case ("reset", _):
                    live.clear()
                case ("tool", tool, active) if tool not in seen_tool:
                    seen_tool.add(tool)
                    if active:
                        steering[session] += 1
                case ("usage", mid, tokens) if mid not in seen_msg:
                    seen_msg.add(mid)
                    context += tokens
                    for kind, amount in live.items():
                        stats[kind]["resent"] += amount
                case ("image", mid, tool, kind, tokens):
                    live[kind] += tokens
                    if (mid, tool) not in seen_img:
                        seen_img.add((mid, tool))
                        stats[kind]["images"] += 1
                        stats[kind]["first_read"] += tokens
    return {"context": context, "kinds": dict(stats),
            "steering_sessions": len(steering), "steering_commands": sum(steering.values())}


def group(rows, keys):
    out = {}
    for r in rows:
        k = tuple(r[key] for key in keys)
        if k not in out:
            out[k] = dict(zip(keys, k), threads=set(), turns=0, input=0, cached=0, cache_write=0, output=0)
        g = out[k]
        g["threads"].add(r["thread"])
        for f in ("turns", "input", "cached", "cache_write", "output"):
            g[f] += r[f]
    result = sorted(out.values(), key=lambda g: -g["input"])
    for g in result:
        g["threads"] = len(g["threads"])
    return result


def mega(n):
    return f"{n / 1e6:,.1f}M"


def table(title, groups, label_keys):
    print(f"\n{title}")
    labels = [" ".join(str(g[k]) for k in label_keys)[:60] for g in groups]
    width = max([len(s) for s in labels] + [10])
    print(f"  {'':{width}} {'threads':>7} {'turns':>6} {'input':>10} {'cached':>6} {'output':>8}")
    for label, g in zip(labels, groups):
        share = f"{100 * g['cached'] / g['input']:.0f}%" if g["input"] else "-"
        print(f"  {label:{width}} {g['threads']:>7} {g['turns']:>6} {mega(g['input']):>10} {share:>6} "
              f"{mega(g['output']):>8}")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--project", default="roadfolk", help="T3 project title and transcript folder match")
    ap.add_argument("--since", help="only usage on or after YYYY-MM-DD")
    ap.add_argument("--by", choices=["provider", "day", "thread"], default="provider")
    ap.add_argument("--top", type=int, default=10, help="heaviest threads to list (0 hides them)")
    ap.add_argument("--images", action="store_true", help="scan Claude transcripts for image cost")
    ap.add_argument("--no-cache", action="store_true", help="skip reading and writing transcript summaries")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--t3-db", default=os.environ.get("T3_STATE_DB", DEFAULT_T3_DB))
    ap.add_argument("--pi-sessions", default=os.path.join(HOME, ".pi/agent/sessions"))
    ap.add_argument("--claude-projects", default=os.path.join(HOME, ".claude/projects"))
    args = ap.parse_args(argv)

    cache = None if args.no_cache else cache_directory()
    rows = t3_rows(args.t3_db, args.project) + pi_rows(args.pi_sessions, args.project, cache)
    if args.since:
        rows = [r for r in rows if r["day"] >= args.since]
    if not rows:
        print(f"No usage found for project {args.project!r}.", file=sys.stderr)
        return 1

    keys = {"provider": ["provider", "model"], "day": ["day"], "thread": ["provider", "thread", "title"]}[args.by]
    report = {"totals": group(rows, ["provider"]), "groups": group(rows, keys),
              "top_threads": group(rows, ["provider", "thread", "title"])[:args.top] if args.top else []}
    if args.images:
        report["images"] = claude_images(args.claude_projects, args.project, args.since, cache)

    if args.json:
        json.dump(report, sys.stdout, indent=1)
        print()
        return 0

    days = sorted(r["day"] for r in rows)
    print(f"Token usage for {args.project}, {days[0]} to {days[-1]}"
          " (input includes cached; Pi from its transcripts, the rest from T3)")
    table("Totals", report["totals"], ["provider"])
    if args.by == "day":
        report["groups"].sort(key=lambda g: g["day"])
    if args.by != "thread" or not args.top:
        table(f"By {args.by}", report["groups"], [k for k in keys if k != "thread"])
    if args.top:
        table(f"Top {args.top} threads", report["top_threads"], ["provider", "title"])
    if args.images:
        im = report["images"]
        print(f"\nImages in Claude transcripts (context total {mega(im['context'])};"
              " resent = upper bound until compaction)")
        for kind, s in sorted(im["kinds"].items(), key=lambda kv: -kv[1]["resent"]):
            share = f"{100 * s['resent'] / im['context']:.1f}%" if im["context"] else "-"
            print(f"  {kind:26} {s['images']:>6} images  first read {mega(s['first_read']):>8}"
                  f"  resent {mega(s['resent']):>8} ({share} of context)")
        print(f"  agent-browser steering: {im['steering_commands']} commands in {im['steering_sessions']} sessions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
