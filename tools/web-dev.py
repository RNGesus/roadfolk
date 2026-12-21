#!/usr/bin/env python3
"""Live browser build of Roadfolk.

Builds the game for WebAssembly (WebGL 2), serves it, and rebuilds when Rust sources, Cargo files,
web files or embedded art change. Open pages reload themselves after each successful build; a
failed build keeps the last good one running and shows the compiler error on the page.

    python3 -I tools/web-dev.py [--port 8080] [--host 0.0.0.0] [--once]

Like `vite --host`, it listens on every interface and prints the local and network addresses
(including the Tailscale name). Pass --host 127.0.0.1 to keep it on this machine. --once builds
into target/web and exits (a static copy you can serve anywhere). Cargo's build artifacts still use
its configured target directory, including CARGO_TARGET_DIR.
Page options use the game's flags as query parameters, e.g. ?demo&seed=7&zoom=2.8 or
?lineup&kinds=Bakery,Well. Native file capture and walk-test flags are not available in the browser.

Art knobs (docs/art-review.md): open the private tuning link printed at startup to edit
assets/tune.txt. The game (opened with ?tune) picks up changes live, without a rebuild. Saved
variants live in target/tune-variants/NAME.txt (knobs that differ from the committed file), notes
sent from the page in target/tune-notes.md.
"""

import argparse
import functools
import gzip
import http.server
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "web"
TARGET = "wasm32-unknown-unknown"
WATCHED = [ROOT / "crates", ROOT / "web", ROOT / "assets" / "buildings" / "sprites" / "illustrated",
           ROOT / "assets" / "buildings" / "mill3d", ROOT / "assets" / "icon.svg",
           ROOT / "assets" / "walk-settlers.png", ROOT / "assets" / "walk-animals.png",
           ROOT / "assets" / "wares.png", ROOT / "vendor" / "miniquad" / "js" / "gl.js",
           ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
ANSI = re.compile(r"\x1b\[[0-9;]*m")
TUNE = ROOT / "assets" / "tune.txt"
VARIANTS = ROOT / "target" / "tune-variants"
NOTES = ROOT / "target" / "tune-notes.md"
KNOB = re.compile(r"^(\s*)([\w.-]+)(\s*=\s*)([^#\s]+)([ \t]*)(.*)$")
NAME = re.compile(r"^[a-z0-9][a-z0-9-]{0,40}$")
tune_lock = threading.Lock()


def log(msg):
    print(f"{time.strftime('%H:%M:%S')}  {msg}", flush=True)


def cargo_env():
    env = dict(os.environ)
    # The repository's mise config is for the sprite tools; use the installed Rust toolchain.
    ignored = str(ROOT / "mise.toml")
    env["MISE_IGNORED_CONFIG_PATHS"] = ignored + (":" + env["MISE_IGNORED_CONFIG_PATHS"] if env.get("MISE_IGNORED_CONFIG_PATHS") else "")
    env["CARGO_TERM_COLOR"] = "never"
    return env


def cargo_metadata():
    run = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT, env=cargo_env(),
                         check=True, capture_output=True, text=True)
    return json.loads(run.stdout)


def gl_js(meta):
    """miniquad's JavaScript loader, from the exact miniquad version in Cargo.lock."""
    for pkg in meta["packages"]:
        if pkg["name"] == "miniquad":
            return Path(pkg["manifest_path"]).parent / "js" / "gl.js"
    sys.exit("miniquad not found in cargo metadata")


def snapshot():
    """Modification times of every watched file."""
    seen = {}
    for base in WATCHED:
        if base.is_file():
            seen[base] = base.stat().st_mtime_ns
            continue
        for dirpath, dirnames, filenames in os.walk(base):
            dirnames[:] = [d for d in dirnames if d not in ("target", ".git")]
            for name in filenames:
                p = Path(dirpath) / name
                try:
                    seen[p] = p.stat().st_mtime_ns
                except FileNotFoundError:
                    pass
    return seen


def write_gzip(source, destination):
    """Write a deterministic gzip sidecar (no filename or timestamp)."""
    with open(source, "rb") as src, open(destination, "wb") as dst:
        with gzip.GzipFile(filename="", mode="wb", fileobj=dst, compresslevel=6, mtime=0) as gz:
            shutil.copyfileobj(src, gz)


class Builds:
    """Builds into OUT and keeps build.json up to date for the pages."""

    def __init__(self):
        meta = cargo_metadata()
        self.gl_js = gl_js(meta)
        self.wasm = Path(meta["target_directory"]) / TARGET / "release" / "roadfolk.wasm"
        self.state = {"id": None, "ok": False, "building": False, "error": None}
        OUT.mkdir(parents=True, exist_ok=True)

    def write_state(self, **change):
        self.state.update(change)
        tmp = OUT / "build.json.tmp"
        tmp.write_text(json.dumps(self.state))
        tmp.replace(OUT / "build.json")

    def build(self):
        self.write_state(building=True)
        log("building…")
        t0 = time.time()
        cmd = ["cargo", "build", "--release", "--locked", "--target", TARGET, "-p", "roadfolk"]
        run = subprocess.run(cmd, cwd=ROOT, env=cargo_env(), capture_output=True, text=True)
        took = time.time() - t0
        if run.returncode != 0:
            error = errors_of(run.stderr)
            first = next((line for line in error.splitlines() if line.strip()), "unknown error")
            log(f"build failed after {took:.1f}s: {first}")
            self.write_state(building=False, ok=False, error=error)
            return False
        wasm_tmp = OUT / "roadfolk.wasm.tmp"
        gz_tmp = OUT / "roadfolk.wasm.gz.tmp"
        try:
            # Stage both artifacts before replacing either, so a failed build keeps the last good pair.
            shutil.copyfile(self.wasm, wasm_tmp)
            write_gzip(wasm_tmp, gz_tmp)
            for src in (ROOT / "web").iterdir():
                if src.is_file():
                    shutil.copyfile(src, OUT / src.name)
            shutil.copyfile(self.gl_js, OUT / "gl.js")
            shutil.copyfile(ROOT / "assets" / "icon.svg", OUT / "icon.svg")
            # Never serve stale gzip with a newer raw module, even if the second
            # rename fails. Requests during the switch can use the raw module.
            (OUT / "roadfolk.wasm.gz").unlink(missing_ok=True)
            wasm_tmp.replace(OUT / "roadfolk.wasm")
            gz_tmp.replace(OUT / "roadfolk.wasm.gz")
        except OSError as exc:
            for tmp in (wasm_tmp, gz_tmp):
                try:
                    tmp.unlink()
                except OSError:
                    pass
            error = f"could not publish web build: {exc}"
            log(f"build failed after {took:.1f}s: {error}")
            self.write_state(building=False, ok=False, error=error)
            return False
        took = time.time() - t0
        build_id = f"{int(time.time() * 1000)}"
        size = (OUT / "roadfolk.wasm").stat().st_size / 1e6
        log(f"built in {took:.1f}s ({size:.1f} MB); open pages reload")
        self.write_state(id=build_id, building=False, ok=True, error=None)
        return True


def errors_of(stderr):
    """The compiler's error messages, without the progress lines."""
    text = ANSI.sub("", stderr)
    keep = [line for line in text.splitlines() if not re.match(r"\s*(Compiling|Finished|Blocking|Updating|Downloaded?|Locking)\b", line)]
    return "\n".join(keep).strip()[-12000:] or text.strip()[-12000:]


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
        if self.path.split("?", 1)[0] == "/roadfolk.wasm":
            self.send_header("Vary", "Accept-Encoding")
        super().end_headers()

    def send_head(self):
        # Shared by GET and HEAD. Leave raw files and all other routes to the
        # standard handler, including when a rebuild is swapping the sidecar.
        if self.path.split("?", 1)[0] != "/roadfolk.wasm":
            return super().send_head()
        encodings = ",".join(self.headers.get_all("Accept-Encoding", []))
        if not accepts_gzip(encodings):
            return super().send_head()
        try:
            body = (Path(self.directory) / "roadfolk.wasm.gz").open("rb")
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
        if path == "/tune.txt":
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

    installed = subprocess.run(["rustup", "target", "list", "--installed"], capture_output=True, text=True, env=cargo_env()).stdout
    if TARGET not in installed.split():
        sys.exit(f"The {TARGET} target is missing: rustup target add {TARGET}")

    builds = Builds()
    if args.once:
        sys.exit(0 if builds.build() else 1)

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
    try:
        while True:
            time.sleep(1.0)
            now = snapshot()
            if now == seen:
                continue
            # Let a burst of saves settle, then build what is there.
            time.sleep(0.3)
            seen = snapshot()
            builds.build()
    except KeyboardInterrupt:
        print()
    finally:
        server.shutdown()


if __name__ == "__main__":
    main()
