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
"""

import argparse
import functools
import http.server
import json
import os
import re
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
           ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
ANSI = re.compile(r"\x1b\[[0-9;]*m")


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
        for src in (ROOT / "web").iterdir():
            if src.is_file():
                shutil.copyfile(src, OUT / src.name)
        shutil.copyfile(self.gl_js, OUT / "gl.js")
        shutil.copyfile(ROOT / "assets" / "icon.svg", OUT / "icon.svg")
        tmp = OUT / "roadfolk.wasm.tmp"
        shutil.copyfile(self.wasm, tmp)
        tmp.replace(OUT / "roadfolk.wasm")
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


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript", ".json": "application/json"}

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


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
    ap.add_argument("--once", action="store_true", help="build target/web once and exit")
    args = ap.parse_args()

    installed = subprocess.run(["rustup", "target", "list", "--installed"], capture_output=True, text=True, env=cargo_env()).stdout
    if TARGET not in installed.split():
        sys.exit(f"The {TARGET} target is missing: rustup target add {TARGET}")

    builds = Builds()
    if args.once:
        sys.exit(0 if builds.build() else 1)

    server = http.server.ThreadingHTTPServer((args.host, args.port), functools.partial(Handler, directory=str(OUT)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    print("\n  Roadfolk live build\n")
    for label, url in addresses(args.host, args.port):
        print(f"  ➜  {label + ':':9}{url}")
    print(f"\n  Options: {addresses(args.host, args.port)[0][1]}?demo&seed=7&zoom=2.8\n", flush=True)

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
