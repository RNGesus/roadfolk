#!/usr/bin/env python3
"""Live browser build of Roadfolk.

Builds nativeweb for WebGPU with a WebGL 2 fallback and watches the Blood workspace, browser host and assets.
Open pages reload after a successful build. A failed build keeps the last good module.
Run with --once to publish a static site in target/web or --host 127.0.0.1 for local use.
Pass game options in the query, e.g. ?demo&seed=7&zoom=2.8.

Art knobs (docs/art-review.md): open the private tuning link printed at startup to edit
assets/tune.txt. Reload the game with ?tune to apply changes without a rebuild. Saved
variants live in target/tune-variants/NAME.txt (knobs that differ from the committed file), notes
sent from the page in target/tune-notes.md.
"""

import argparse
import functools
import gzip
import hashlib
import http.server
import json
import os
import re
import secrets
import shutil
import stat
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from blood import is_local, release
from worktree_cache import shared_output

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "web"
WATCHED = [ROOT / path for path in ("pkg", "apps", "web", "assets", "workspace.blood", "package.blood", "package.lock")]
IGNORED_DIRS = frozenset(("target", ".git"))
TEST_SUFFIXES = ("_tests.blood", "_spec.blood")
WEB_TEST_FILES = frozenset(("probe.blood", "build_probe.py"))
ANSI = re.compile(r"\x1b\[[0-9;]*m")
TUNE = ROOT / "assets" / "tune.txt"
VARIANTS = ROOT / "target" / "tune-variants"
NOTES = ROOT / "target" / "tune-notes.md"
KNOB = re.compile(r"^(\s*)([\w.-]+)(\s*=\s*)([^#\s]+)([ \t]*)(.*)$")
NAME = re.compile(r"^[a-z0-9][a-z0-9-]{0,40}$")
tune_lock = threading.Lock()


def log(msg):
    print(f"{time.strftime('%H:%M:%S')}  {msg}", flush=True)


# Keep immutable names between scans, never file metadata.
watched_path = functools.lru_cache(maxsize=1024)(Path)


def snapshot():
    """Modification times of every watched file."""
    seen = {}
    tune_names = (TUNE.name, TUNE.with_suffix(".txt.tmp").name)
    web = str(ROOT / "web")
    sources = (str(ROOT / "pkg") + os.sep, str(ROOT / "apps") + os.sep)
    tune_dir = str(TUNE.parent)
    pending = []
    for base in WATCHED:
        try:
            info = base.stat()
        except OSError:
            continue
        if stat.S_ISDIR(info.st_mode):
            pending.append(str(base))
        elif stat.S_ISREG(info.st_mode):
            seen[base] = info.st_mtime_ns
    while pending:
        directory = pending.pop()
        source = (directory + os.sep).startswith(sources)
        try:
            entries = os.scandir(directory)
        except OSError:
            continue
        with entries:
            for entry in entries:
                name = entry.name
                if entry.is_dir(follow_symlinks=False):
                    if name not in IGNORED_DIRS:
                        pending.append(entry.path)
                    continue
                if source and (name == "tests.blood" or name.endswith(TEST_SUFFIXES)):
                    continue
                if directory == web and (name in WEB_TEST_FILES or name.endswith(".mjs")):
                    continue
                if name in tune_names and directory == tune_dir:
                    continue
                try:
                    info = entry.stat()
                except FileNotFoundError:
                    continue
                if stat.S_ISDIR(info.st_mode):
                    # os.walk did not follow symlinks to directories or include them as files.
                    continue
                seen[watched_path(entry.path)] = info.st_mtime_ns
    return seen


def changed_paths(before, after):
    """Watched files whose modification time changed, appeared or disappeared."""
    changed = before.keys() - after.keys()
    for path, stamp in after.items():
        if before.get(path) != stamp:
            changed.add(path)
    return changed


def host_path(path):
    """Whether a watched file is copied by publish_host_files()."""
    web = ROOT / "web"
    return ((path.parent == web and path.suffix in (".html", ".js"))
            or path.is_relative_to(web / "gpu"))


def write_gzip(source, destination):
    """Write a deterministic gzip sidecar (no filename or timestamp)."""
    with open(source, "rb") as src, open(destination, "wb") as dst:
        with gzip.GzipFile(filename="", mode="wb", fileobj=dst, compresslevel=6, mtime=0) as gz:
            shutil.copyfileobj(src, gz)


def module_times():
    """Detect replacement, removal or damage between live host-only saves."""
    try:
        return tuple((OUT / name).stat().st_ctime_ns for name in ("native.wasm", "native.wasm.gz"))
    except FileNotFoundError:
        return None


def publish_tree(source, destination, *, exclude=()):
    """Keep generated asset and GPU directories in sync across branch switches."""
    shutil.copytree(source, destination, dirs_exist_ok=True, ignore=shutil.ignore_patterns(*exclude))
    for path in sorted(destination.rglob("*"), reverse=True):
        relative = path.relative_to(destination)
        if (source / relative).exists() and not any(part in exclude for part in relative.parts):
            continue
        if path.is_dir() and not path.is_symlink():
            path.rmdir()
        else:
            path.unlink()


def gpu_version(directory):
    """Fingerprint every JS module, including layouts outside exported functions."""
    digest = hashlib.sha256()
    for path in sorted(directory.glob("*.js")):
        digest.update(path.name.encode() + b"\0" + path.read_bytes() + b"\0")
    return f'export default "{digest.hexdigest()}";\n'


class Builds:
    """Builds into OUT and keeps build.json up to date for the pages."""

    def __init__(self, watch=False):
        self.state = {"watch": watch, "id": None, "ok": False, "building": False, "error": None}
        self.module_times = None
        OUT.mkdir(parents=True, exist_ok=True)

    @staticmethod
    def publish_host_files():
        for src in (ROOT / "web").iterdir():
            if src.suffix in (".html", ".js"):
                shutil.copyfile(src, OUT / src.name)
        gpu = ROOT / "web" / "gpu"
        publish_tree(gpu, OUT / "gpu")
        (OUT / "gpu-version.js").write_text(gpu_version(gpu))

    @staticmethod
    def publish_files():
        Builds.publish_host_files()
        publish_tree(ROOT / "assets", OUT / "assets", exclude=("gen", "tune.txt.tmp"))
        shutil.copyfile(ROOT / "assets" / "icon.svg", OUT / "icon.svg")

    def write_state(self, **change):
        self.state.update(change)
        tmp = OUT / "build.json.tmp"
        tmp.write_text(json.dumps(self.state))
        tmp.replace(OUT / "build.json")

    def build(self, changed=()):
        host_only = (self.state["watch"] and self.state["ok"] and changed
                     and all(host_path(p) for p in changed)
                     and self.module_times and self.module_times == module_times())
        self.write_state(building=True)
        try:
            if host_only:
                self.publish_host_files()
            elif not self.build_wasm():
                return False
            # A renamed module must no longer be importable at its old URL.
            for path in changed:
                if host_path(path) and not path.exists() and path != ROOT / "web" / "gpu-version.js":
                    (OUT / path.relative_to(ROOT / "web")).unlink(missing_ok=True)
        except OSError as exc:
            error = f"could not publish web build: {exc}"
            log(f"build failed: {error}")
            self.write_state(building=False, ok=False, error=error)
            return False

        if not host_only:
            self.module_times = module_times()
        previous = int(self.state["id"] or 0)
        build_id = str(max(int(time.time() * 1000), previous + 1))
        self.write_state(id=build_id, building=False, ok=True, error=None)
        if host_only:
            log("refreshed web host without rebuilding Wasm")
        return True

    def build_wasm(self):
        log("building…")
        t0 = time.time()
        try:
            module = release("nativeweb", "nativeweb.wasm", wasm=True)
        except RuntimeError as exc:
            error = errors_of(str(exc))
            log(f"build failed after {time.time() - t0:.1f}s: {error}")
            self.write_state(building=False, ok=False, error=error)
            return False

        raw, gz = OUT / "native.wasm", OUT / "native.wasm.gz"
        # Keep cache metadata outside the served site. A matching pair needs
        # neither compression nor replacement, even after a watcher restart.
        stamp = OUT.parent / "web-wasm.sha256"
        data = module.read_bytes()
        digest = hashlib.sha256(data).digest()
        raw_ok = raw.is_file() and raw.read_bytes() == data
        reuse = os.environ.get("ROADFOLK_BUILD_CACHE") != "0"
        gzip_ok = (reuse and gz.is_file() and stamp.is_file()
                   and stamp.read_bytes() == digest + hashlib.sha256(gz.read_bytes()).digest())

        wasm_tmp = OUT / "native.wasm.tmp"
        gz_tmp = OUT / "native.wasm.gz.tmp"
        try:
            if not raw_ok:
                wasm_tmp.write_bytes(data)
            if not gzip_ok:
                key = hashlib.sha256(b"wasm-gzip-level6-v1" + digest).hexdigest() if reuse and is_local() else None
                with shared_output(ROOT, os.environ, key, gz_tmp) as hit:
                    if not hit:
                        write_gzip(raw if raw_ok else wasm_tmp, gz_tmp)
                digest += hashlib.sha256(gz_tmp.read_bytes()).digest()
            self.publish_files()
            # Never serve stale gzip with a newer raw module, even if the second
            # rename fails. Requests during the switch can use the raw module.
            if not raw_ok:
                if not gzip_ok:
                    gz.unlink(missing_ok=True)
                wasm_tmp.replace(raw)
            if not gzip_ok:
                gz_tmp.replace(gz)
                stamp.write_bytes(digest)
        finally:
            wasm_tmp.unlink(missing_ok=True)
            gz_tmp.unlink(missing_ok=True)
        status = "reused Wasm and gzip" if raw_ok and gzip_ok else "published Wasm"
        log(f"{status} in {time.time() - t0:.1f}s ({len(data) / 1e6:.1f} MB); open pages reload")
        return True


def errors_of(stderr):
    """The compiler's error messages, without the progress lines."""
    return ANSI.sub("", stderr).strip()[-12000:]


def knobs(text):
    """The `key = value` pairs of a knob file, in order."""
    found = {}
    for line in text.splitlines():
        m = KNOB.match(line)
        if m:
            try:
                found[m.group(2)] = float(m.group(4))
            except ValueError:
                pass
    return found


def number(v):
    return f"{v:.4f}".rstrip("0").rstrip(".") if v != int(v) else str(int(v))


def set_knobs(changes):
    """Rewrites the values of existing knobs in assets/tune.txt, keeping its comments in their column.
    A knob whose range says `int` is rounded to a whole number."""
    with tune_lock:
        lines = TUNE.read_text().splitlines(keepends=True)
        matches = [KNOB.match(line.rstrip("\n")) for line in lines]
        cols = [len(m.group(1) + m.group(2) + m.group(3) + m.group(4) + m.group(5)) for m in matches if m and m.group(6)]
        usual = max(set(cols), key=cols.count) if cols else 0
        for i, (line, m) in enumerate(zip(lines, matches)):
            if not m or m.group(2) not in changes:
                continue
            lead, key, eq, old, gap, rest = m.groups()
            value = changes[key]
            if re.match(r"#\s*\S+\s+int\b", rest):
                value = round(value)
            head = lead + key + eq + number(value)
            tail = (" " * max(1, usual - len(head)) + rest) if rest else ""
            lines[i] = head + tail + ("\n" if line.endswith("\n") else "")
        tmp = TUNE.with_suffix(".txt.tmp")
        tmp.write_text("".join(lines))
        tmp.replace(TUNE)


STARTING_TUNE = TUNE.read_text() if TUNE.is_file() else ""


def committed_tune():
    """The knob file as committed, or as it was when the server started if it isn't committed yet."""
    run = subprocess.run(["git", "show", "HEAD:assets/tune.txt"], cwd=ROOT, capture_output=True, text=True)
    return run.stdout if run.returncode == 0 else STARTING_TUNE


def accepts_gzip(header):
    """Serve the sidecar only for explicit gzip support, never gzip;q=0."""
    for item in header.lower().split(","):
        coding, sep, params = item.partition(";")
        if coding.strip() != "gzip":
            continue
        if not sep:
            return True
        match = re.fullmatch(r"q\s*=\s*(\d+(?:\.\d*)?)", params.strip())
        if match and 0 < float(match[1]) <= 1:
            return True
    return False


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript", ".json": "application/json"}

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        if self.path.split("?", 1)[0] == "/native.wasm":
            self.send_header("Vary", "Accept-Encoding")
        super().end_headers()

    def send_head(self):
        # Shared by GET and HEAD. Leave raw files and all other routes to the
        # standard handler, including when a rebuild is swapping the sidecar.
        if self.path.split("?", 1)[0] != "/native.wasm":
            return super().send_head()
        encodings = ",".join(self.headers.get_all("Accept-Encoding", []))
        if not accepts_gzip(encodings):
            return super().send_head()
        try:
            body = (Path(self.directory) / "native.wasm.gz").open("rb")
        except FileNotFoundError:
            return super().send_head()
        try:
            self.send_response(200)
            self.send_header("Content-Type", "application/wasm")
            self.send_header("Content-Encoding", "gzip")
            self.send_header("Content-Length", str(os.fstat(body.fileno()).st_size))
            self.end_headers()
            return body
        except Exception:
            body.close()
            raise

    def reply(self, code, body, kind="text/plain; charset=utf-8"):
        data = body.encode() if isinstance(body, str) else body
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/tune":
            self.path = "/tune.html"
        if path in ("/tune.txt", "/assets/tune.txt"):
            return self.reply(200, TUNE.read_text())
        if path == "/tune/committed":
            return self.reply(200, committed_tune())
        if path == "/tune/variants":
            names = sorted(p.stem for p in VARIANTS.glob("*.txt")) if VARIANTS.is_dir() else []
            return self.reply(200, json.dumps(names), "application/json")
        if path.startswith("/tune/variants/"):
            name = path.rsplit("/", 1)[1]
            file = VARIANTS / f"{name}.txt"
            if NAME.match(name) and file.is_file():
                return self.reply(200, file.read_text())
            return self.reply(404, "no such variant")
        return super().do_GET()

    def can_write_tune(self):
        # Do not trust proxy headers, or expose the key in any GET response. The startup
        # link carries it in a fragment, which stays in the developer's browser.
        hosts = self.headers.get_all("Host", [])
        origins = self.headers.get_all("Origin", [])
        keys = self.headers.get_all("X-Roadfolk-Tune-Key", [])
        if len(hosts) != 1 or len(origins) != 1 or len(keys) != 1:
            return False
        direct = f"http://{hosts[0].lower().removesuffix(':80')}"
        return (origins[0] in (direct, self.server.tune_origin)
                and keys[0].isascii() and secrets.compare_digest(keys[0], self.server.tune_key))

    def do_POST(self):
        if not self.can_write_tune():
            return self.reply(403, "Open the private tuning link printed by tools/web-dev.py on this origin")
        path = self.path.split("?")[0]
        try:
            size = int(self.headers.get("Content-Length", 0))
        except ValueError:
            return self.reply(400, "invalid content length")
        if size < 0:
            return self.reply(400, "invalid content length")
        if size > 65536:
            return self.reply(413, "too large")
        try:
            body = json.loads(self.rfile.read(size) or b"{}")
        except ValueError:
            return self.reply(400, "expected JSON")
        if path == "/tune":
            # {key: value}: only knobs already in the file, only finite numbers.
            known = knobs(TUNE.read_text())
            if not isinstance(body, dict) or not body:
                return self.reply(400, "expected {key: value}")
            changes = {}
            for key, value in body.items():
                if key not in known or not isinstance(value, (int, float)) or value != value or abs(value) == float("inf"):
                    return self.reply(400, f"bad knob {key!r}")
                changes[key] = float(value)
            set_knobs(changes)
            return self.reply(200, "ok")
        if path.startswith("/tune/variants/"):
            # Saves the knobs that differ from the committed file as a variant.
            name = path.rsplit("/", 1)[1]
            if not NAME.match(name):
                return self.reply(400, "a variant name is lowercase letters, digits and dashes")
            base, now = knobs(committed_tune()), knobs(TUNE.read_text())
            lines = [f"# {str(body.get('about', '')).strip()[:200]}\n"] if isinstance(body, dict) and body.get("about") else []
            lines += [f"{k} = {number(v)}\n" for k, v in now.items() if base.get(k) != v]
            VARIANTS.mkdir(parents=True, exist_ok=True)
            (VARIANTS / f"{name}.txt").write_text("".join(lines))
            return self.reply(200, "ok")
        if path == "/tune/note":
            if not isinstance(body, dict) or not str(body.get("text", "")).strip():
                return self.reply(400, "empty note")
            base, now = knobs(committed_tune()), knobs(TUNE.read_text())
            changed = [f"`{k} = {number(v)}`" for k, v in now.items() if base.get(k) != v]
            entry = (f"\n## {time.strftime('%Y-%m-%d %H:%M')}, view: {str(body.get('view', ''))[:200]}, "
                     f"variant: {str(body.get('variant', '') or 'none')[:60]}\n\n{str(body['text']).strip()[:4000]}\n\n"
                     f"Changed from committed: {', '.join(changed) or 'nothing'}\n")
            NOTES.parent.mkdir(parents=True, exist_ok=True)
            with NOTES.open("a") as f:
                f.write(entry)
            log(f"tune note: {str(body['text']).strip()[:80]}")
            return self.reply(200, "ok")
        return self.reply(404, "not found")

    def log_message(self, *args):
        pass


class DevServer(http.server.ThreadingHTTPServer):
    def __init__(self, address, tune_origin=None):
        self.tune_key = secrets.token_urlsafe(32)
        self.tune_origin = tune_origin
        super().__init__(address, functools.partial(Handler, directory=str(OUT)))


def addresses(host, port):
    if host not in ("0.0.0.0", "::", ""):
        return [("Local" if host.startswith("127.") or host == "localhost" else "Network", f"http://{host}:{port}/")]
    found = [("Local", f"http://localhost:{port}/")]
    try:
        ips = subprocess.run(["hostname", "-I"], capture_output=True, text=True, timeout=5).stdout.split()
    except (OSError, subprocess.SubprocessError):
        ips = []
    for ip in ips:
        if ":" not in ip and not ip.startswith("127."):
            found.append(("Network", f"http://{ip}:{port}/"))
    try:
        ts = json.loads(subprocess.run(["tailscale", "status", "--json"], capture_output=True, text=True, timeout=5).stdout)
        name = (ts.get("Self") or {}).get("DNSName", "").rstrip(".")
        if name:
            found.append(("Network", f"http://{name}:{port}/"))
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    return found


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", type=int, default=int(os.environ.get("ROADFOLK_WEB_PORT", 8080)))
    ap.add_argument("--host", default=os.environ.get("ROADFOLK_WEB_HOST", "0.0.0.0"))
    ap.add_argument("--tune-origin", help="also allow this exact browser origin for authenticated tuning behind a proxy (e.g. https://dev.example.com)")
    ap.add_argument("--once", action="store_true", help="build target/web once and exit")
    args = ap.parse_args()
    if args.tune_origin is not None and not re.fullmatch(r"https?://[^/\s?#@]+", args.tune_origin):
        ap.error("--tune-origin must be an HTTP(S) origin with no path or trailing slash")

    builds = Builds(watch=not args.once)
    if args.once:
        sys.exit(0 if builds.build() else 1)

    # A fresh checkout can be opened as soon as the URL is printed. The
    # page polls build.json and reloads when the first module is ready.
    if not (OUT / "index.html").is_file():
        builds.publish_files()
    builds.write_state(building=True)
    server = DevServer((args.host, args.port), args.tune_origin)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    urls = addresses(args.host, server.server_port)
    home = urls[0][1]
    print("\n  Roadfolk live build\n")
    for label, url in urls:
        print(f"  ➜  {label + ':':9}{url}")
    print(f"\n  Options: {home}?demo&seed=7&zoom=2.8")
    print(f"  Private tuning link: {args.tune_origin + '/' if args.tune_origin else home}tune.html#key={server.tune_key}\n", flush=True)

    seen = snapshot()
    builds.build()
    pending = set()
    try:
        while True:
            time.sleep(1.0)
            now = snapshot()
            if now == seen:
                continue
            # Let a burst of saves settle, then build what is there.
            time.sleep(0.3)
            now = snapshot()
            # Keep removals until a successful publish, including across failures.
            pending.update(changed_paths(seen, now))
            seen = now
            if pending and builds.build(pending):
                pending.clear()
    except KeyboardInterrupt:
        print()
    finally:
        server.shutdown()


if __name__ == "__main__":
    main()
