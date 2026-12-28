#!/usr/bin/env python3
"""Compare the release browser renderers in a private hardware session.

First run python3 -I tools/web-dev.py --once. Each navigation creates a
fresh game. Timed suites include a discarded round. Load and pacing tests
pair a cold run with a warm run on the same origin. The lock spans all
navigations, including setup, validation and browser shutdown.
"""

import argparse
import fcntl
import functools
import hashlib
import http.server
import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import threading
from urllib.parse import urlencode

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WEB = ROOT / "target/web"
FLAGS = ("--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist,"
         "--enable-unsafe-webgpu,--enable-features=Vulkan,--use-vulkan=native")
BACKENDS = ("webgl2", "webgpu")


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


def trials(suite, runs, scenes):
    if suite == "verify":
        yield 1, dict(mode="catalogue", backend="webgl2", verify="record")
        yield 1, dict(mode="catalogue", backend="webgpu", verify="compare")
        yield 1, dict(mode="clear")
        for cache, action in [("cold", "record"), ("warm", "identical")]:
            yield 1, dict(mode="play", scene="map", backend="webgpu", cache=cache, verify=action, gaps=60)
        return
    if suite == "interrupt":
        for mode in ("interrupt", "loss-picking"):
            yield 1, dict(mode=mode, backend="webgpu")
        return
    if suite == "smoke":
        for mode, backend in (("unsupported", "webgpu"), ("fallback", "auto"), ("loss", "webgpu")):
            yield 1, dict(mode=mode, backend=backend)
        for backend in BACKENDS:
            yield 1, dict(mode="input", backend=backend, switch=1, diagnose=1)
        return
    if suite == "captures":
        for scene in scenes or ("map", "far", "close", "ruin", "palette", "stock", "menu", "noon", "night",
                                "lineup", "mill", "parts", "animals", "walk", "tower", "side", "forest"):
            for backend in BACKENDS:
                yield 1, dict(mode="capture", scene=scene, backend=backend)
        return
    diagnose = suite == "diagnostics"
    extra = {"diagnose": 1} if diagnose else {}
    for run in ([1] if diagnose else range(runs + 1)):
        order = BACKENDS if run % 2 == 0 else BACKENDS[::-1]
        if suite in ("catalogue", "diagnostics", "all"):
            for backend in order:
                yield run, dict(mode="catalogue", backend=backend, **extra)
        if suite in ("play", "diagnostics", "all"):
            for i, scene in enumerate(scenes or ("map", "walk", "forest")):
                for backend in (order if i % 2 == 0 else order[::-1]):
                    yield run, dict(mode="clear")
                    for cache in ("cold", "warm"):
                        yield run, dict(mode="play", scene=scene, backend=backend, cache=cache, **extra)


def fingerprint():
    manifest = json.loads((WEB / "build.json").read_text())
    if not manifest.get("ok") or manifest.get("building"):
        raise ValueError("Build with python3 -I tools/web-dev.py --once first")
    return dict(build=manifest["id"], wasm=hashlib.sha256((WEB / "native.wasm").read_bytes()).hexdigest())


def bench(origin, args):
    session = "roadfolk-gpu-" + secrets.token_hex(6)
    identity = {}
    build = fingerprint()

    def browser(*command):
        run = subprocess.run(["agent-browser", "--session", session, "--json", *command],
                             capture_output=True, text=True, timeout=250)
        if run.returncode:
            raise RuntimeError(run.stdout.strip() or run.stderr.strip())
        return json.loads(run.stdout)["data"]

    try:
        browser("--args", FLAGS, "--idle-timeout", "6m", "open", "about:blank")
        browser("set", "viewport", "1280", "720")
        for run, trial in trials(args.suite, args.runs, args.scenes):
            query = urlencode(trial)
            print(f"{session}  {run}  {query}", file=sys.stderr, flush=True)
            browser("open", f"{origin}/renderer-check/?{query}")
            # A fixed-time capture synchronously prepares the entire world.
            # Chromium can time out a CDP evaluation during that single Wasm
            # call. Retry only the wait on the same page, never a slow trial.
            for attempt in range(2):
                try:
                    browser("wait", "--fn", '!!document.querySelector("#result")?.dataset.status', "--timeout", "220000")
                    break
                except RuntimeError as err:
                    if attempt or "timed out: Runtime.evaluate" not in str(err):
                        raise
            result = browser("eval", 'JSON.parse(document.querySelector("#result").textContent)')["result"]
            if result.get("error"):
                raise RuntimeError(json.dumps(result))
            if trial["mode"] == "clear":
                continue
            if build != fingerprint():
                raise RuntimeError("The web build changed during the comparison")
            backend = trial["backend"]
            if result["backend"] != backend or result["mode"] != trial["mode"]:
                raise RuntimeError("Unexpected trial")
            if backend in BACKENDS and "driver" in result:
                if identity.setdefault(backend, result["driver"]) != result["driver"]:
                    raise RuntimeError("Renderer identity changed within the series")
            if trial["mode"] == "capture":
                path = args.output / f"{trial['scene']}-{backend}.png"
                browser("screenshot", str(path.resolve()))
                from PIL import Image, ImageStat
                with Image.open(path) as im:
                    if im.size != (1280, 720) or max(ImageStat.Stat(im.convert("RGB")).stddev) < 1:
                        raise ValueError(f"Bad presentation: {path}")
            print(json.dumps({**build, "run": run, **result}), flush=True)
            browser("open", "about:blank")
    finally:
        browser("close")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=["all", "catalogue", "play", "diagnostics", "captures", "smoke", "verify", "interrupt"])
    parser.add_argument("--runs", type=int, default=4, help="timed rounds after round zero")
    parser.add_argument("--scenes", nargs="+", help="override play or capture scenes")
    parser.add_argument("--output", type=Path, default=ROOT / "target/webgpu")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    args.output.mkdir(parents=True, exist_ok=True)
    # Serve only the packaged game and the harness, under a disposable loopback origin.
    with open("/tmp/roadfolk-browser-perf.lock", "a") as lock, tempfile.TemporaryDirectory() as tmp:
        fcntl.flock(lock, fcntl.LOCK_EX)
        base = Path(tmp)
        (base / "target").mkdir()
        for path, dest in [("web", WEB), ("assets", WEB / "assets"), ("target/web", WEB), ("renderer-check", HERE)]:
            (base / path).symlink_to(dest, target_is_directory=True)
        handler = functools.partial(Handler, directory=tmp)
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever)
            thread.start()
            try:
                bench(f"http://127.0.0.1:{server.server_port}", args)
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(f"Browser comparison failed: {error}")
