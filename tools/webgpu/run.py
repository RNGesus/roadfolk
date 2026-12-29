#!/usr/bin/env python3
"""Compare the release browser renderers in a private hardware session.

First run python3 -I tools/web-dev.py --once. Each navigation creates a
fresh game. Timed suites include a discarded round. Load and pacing tests
pair a cold run with a warm run on the same origin. The lock spans all
navigations, including setup, validation and browser shutdown.
"""

import argparse
import base64
import fcntl
import functools
import hashlib
import http.server
import json
import os
from pathlib import Path
import secrets
import shutil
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


def retry_wait(message):
    """The browser may still be inside a synchronous Wasm capture."""
    try:
        response = json.loads(message)
    except ValueError:
        return "timed out: Runtime.evaluate" in message
    if isinstance(response, dict) and response.get("code") == "page_wedged":
        data = response.get("data")
        return isinstance(data, dict) and data.get("replaced") is False
    return "timed out: Runtime.evaluate" in message


def trials(suite, runs, scenes):
    if suite == "sampling":
        for scene in scenes or ("map", "far", "close"):
            for schedule in ("split", "together", "wide"):
                yield 1, dict(mode="sampling", scene=scene, backend="webgl2", schedule=schedule)
        return
    if suite == "verify":
        yield 1, dict(mode="catalogue", backend="webgl2", verify="record")
        yield 1, dict(mode="catalogue", backend="webgpu", verify="compare")
        yield 1, dict(mode="clear")
        for cache, action in [("cold", "record"), ("warm", "identical")]:
            yield 1, dict(mode="play", scene="map", backend="webgpu", cache=cache, verify=action, gaps=60)
        return
    if suite == "interrupt":
        for mode in ("interrupt", "loss-picking", "recover", "loss-photo", "loss-bake", "loss-quota"):
            yield 1, dict(mode=mode, backend="webgl2" if mode == "recover" else "webgpu")
        return
    if suite == "smoke":
        for mode, backend in (("unsupported", "webgpu"), ("fallback", "auto"), ("loss", "webgpu")):
            yield 1, dict(mode=mode, backend=backend)
        yield 1, dict(mode="clear")
        for backend, cache in (("webgl2", "cold"), ("webgpu", "figures"), ("webgpu", "warm"), ("webgl2", "warm")):
            trial = dict(mode="input", backend=backend, cache=cache, diagnose=1)
            if cache != "warm":
                trial["switch"] = 1
            yield 1, trial
        return
    if suite == "motion":
        for scene in scenes or ("map", "traverse"):
            for backend in BACKENDS:
                yield 1, dict(mode="motion", scene=scene, backend=backend)
        return
    if suite == "captures":
        for scene in scenes or ("map", "far", "close", "ruin", "palette", "stock", "menu", "noon", "night",
                                "lineup", "mill", "parts", "animals", "walk", "tower", "side", "forest"):
            for backend in BACKENDS:
                yield 1, dict(mode="capture", scene=scene, backend=backend)
        return
    if suite == "staged":
        for scene in scenes or ("map", "far", "walk", "forest"):
            for backend in BACKENDS:
                yield 1, dict(mode="clear")
                for cache in ("cold", "warm"):
                    yield 1, dict(mode="staged", scene=scene, backend=backend, cache=cache)
        return
    diagnose = suite == "diagnostics"
    extra = {"diagnose": 1} if diagnose else {}
    for run in ([1] if diagnose else range(runs + 1)):
        order = BACKENDS if run % 2 == 0 else BACKENDS[::-1]
        if suite == "first":
            for backend in order:
                yield run, dict(mode="first", backend=backend)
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
    digest = hashlib.sha256()
    for path in sorted(WEB.rglob("*")):
        if path.is_file() and path.name not in ("build.json", "native.wasm.gz"):
            digest.update(path.relative_to(WEB).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return dict(build=manifest["id"], inputs=digest.hexdigest(),
                wasm=hashlib.sha256((WEB / "native.wasm").read_bytes()).hexdigest())


def packaged(origin, browser, args, build):
    """Run the actual index on the disposable interrupt suite origin."""
    def verify(mode, backend):
        browser("wait", "--fn", "!!window.checkPackaged", "--timeout", "30000")
        result = browser("eval", f"checkPackaged('{mode}', '{backend}')")["result"]
        if build != fingerprint():
            raise RuntimeError("The web build changed during the comparison")
        expect = args.expect_webgpu if backend == "webgpu" else args.expect_gl
        if mode != "disabled" and expect and expect.lower() not in json.dumps(result["driver"]).lower():
            raise RuntimeError(f"Unverified hardware: {result['driver']}")
        print(json.dumps({**build, "suite": "packaged", **result}), flush=True)

    for mode, requested in [
        ("default", ""), ("auto", "auto"), ("control", "webgl2"), ("missing", "webgpu"),
        ("loss", "webgpu"), ("quota", "webgpu"), ("trap", "webgpu"),
        ("disabled", "webgpu"), ("fallback", ""), ("fallback-auto", "auto"),
    ]:
        query = "?seed=7&warmup=120&agent" + ("&backend=" + requested if requested else "")
        browser("open", f"{origin}/target/web/{query}#{mode}")
        verify(mode, "webgl2" if mode == "control" or mode.startswith("fallback") else "webgpu")
        if mode in ("loss", "quota", "trap"):
            browser("click", "#status a")
            browser("wait", "--url", "**/target/web/?backend=webgl2*")
            verify(mode + "-return", "webgl2")
        browser("open", "about:blank")


def pixel_inputs(command):
    """The validator only depends on its package and locked Blood libraries."""
    # The blood executable on PATH can redirect to a different workspace toolchain.
    version = subprocess.run(["blood", "--version"], cwd=ROOT, stdout=subprocess.PIPE)
    if version.returncode:
        raise RuntimeError("Could not identify the Blood toolchain")
    digest = hashlib.sha256(version.stdout)
    env = {k: v for k, v in os.environ.items() if k.startswith("BLOOD_") and k != "BLOOD_JOBS"}
    digest.update(json.dumps([command, env, os.uname().machine], sort_keys=True, default=str).encode())
    for tool in (env.get("BLOOD_CC") or "clang", env.get("BLOOD_LD") or "ld.lld"):
        if path := shutil.which(tool):
            exe = Path(path).resolve()
            digest.update(f"{exe}:{exe.stat().st_ctime_ns}\0".encode())
    files = [ROOT / name for name in ("package.blood", "workspace.blood", "package.lock", "tools/blood.py")]
    files.extend(sorted((ROOT / "apps/pngdiff").rglob("*.blood")))
    for path in files:
        if not path.name.endswith("_tests.blood"):
            digest.update(path.relative_to(ROOT).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def pixel_stamp(inputs, exe):
    return f"{inputs} {hashlib.sha256(exe.read_bytes()).hexdigest()}\n".encode()


def pixel_tool(suite):
    if suite not in ("captures", "staged", "sampling", "motion"):
        return None
    if exe := os.environ.get("PIXELS_BIN"):
        return exe
    exe = ROOT / "target/release/pixels"
    stamp = exe.with_suffix(".sha256")
    command = [ROOT / "tools/blood.py", "build", "pngdiff.pixels.main", "--release"]
    inputs = pixel_inputs(command)
    if exe.is_file() and os.access(exe, os.X_OK) and stamp.is_file():
        if stamp.read_bytes() == pixel_stamp(inputs, exe):
            return exe

    # Publish only a successful build. If interrupted between replacements,
    # the executable digest will disagree with the old stamp.
    exe.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=exe.parent) as tmp:
        candidate = Path(tmp) / exe.name
        build = subprocess.run([*command, "-o", candidate], cwd=ROOT, stdout=sys.stderr)
        if build.returncode or not candidate.is_file() or not os.access(candidate, os.X_OK):
            raise RuntimeError("Could not build the capture validator")
        if inputs != pixel_inputs(command):
            raise RuntimeError("Capture validator inputs changed during the build")
        record = Path(tmp) / stamp.name
        record.write_bytes(pixel_stamp(inputs, candidate))
        candidate.replace(exe)
        record.replace(stamp)
    return exe


def check_capture(exe, mode, path):
    result = subprocess.run([exe, "--check", mode, "--", path], capture_output=True, text=True)
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"Capture check failed: {path}")
    return result.stdout.strip()


def bench(origin, args, pixels):
    session = "roadfolk-gpu-" + secrets.token_hex(6)
    identity, views = {}, {}
    build = fingerprint()

    def browser(*command):
        run = subprocess.run(["agent-browser", "--session", session, "--json", *command],
                             capture_output=True, text=True, timeout=250)
        if run.returncode:
            raise RuntimeError(run.stdout.strip() or run.stderr.strip())
        return json.loads(run.stdout)["data"]

    try:
        init = ["--init-script", str(HERE / "packaged.js")] if args.suite == "interrupt" else []
        browser("--args", FLAGS, *init, "--idle-timeout", "6m", "open", "about:blank")
        browser("set", "viewport", "1280", "720")
        if args.suite == "interrupt":
            packaged(origin, browser, args, build)
        if args.save:
            # This is the disposable runner origin. A capture has read-only
            # access to the slot through the normal page interface.
            browser("open", origin + "/web/build.json")
            data = base64.b64encode(args.save.read_bytes()).decode()
            browser("eval", "window.slot = ''")
            for offset in range(0, len(data), 65536):
                browser("eval", f"void (window.slot += '{data[offset:offset+65536]}')")
            browser("eval", "localStorage.setItem('roadfolk/autosave.sav', window.slot)")
        for run, trial in trials(args.suite, args.runs, args.scenes):
            if args.save:
                trial["saved"] = 1
            if args.seams and trial["mode"] == "catalogue":
                trial["seams"] = 1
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
                    if attempt or not retry_wait(str(err)):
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
                expect = args.expect_webgpu if backend == "webgpu" else args.expect_gl
                if expect and expect.lower() not in json.dumps(result["driver"]).lower():
                    raise RuntimeError(f"Unverified hardware: {result['driver']}")
            if trial["mode"] in ("capture", "staged", "sampling"):
                name = trial["scene"]
                if trial["mode"] == "sampling":
                    name += "-" + trial["schedule"]
                if trial["mode"] == "staged":
                    view = result["view"]
                    if not view["camera"] or view != views.setdefault(name, view):
                        raise ValueError(f"Unmatched staged camera, tick or elapsed time for {name}")
                    name += "-" + trial["cache"]
                path = args.output / f"{name}-{backend}.png"
                browser("screenshot", str(path.resolve()))
                if trial["mode"] == "sampling":
                    result["frameHash"] = check_capture(pixels, "sampling", path)
                else:
                    check_capture(pixels, "still", path)
            if trial["mode"] == "motion":
                folder = args.output / trial["scene"] / backend
                if result["film"] != 60:
                    raise ValueError(f"Expected 60 motion frames in {folder}")
                folder.mkdir(parents=True, exist_ok=True)
                for i in range(result["film"]):
                    image = browser("eval", f"window.film[{i}]")["result"]
                    (folder / f"{i:02}.png").write_bytes(base64.b64decode(image, validate=True))
                check_capture(pixels, "motion", folder)
            print(json.dumps({**build, "run": run, **result}), flush=True)
            if trial["mode"] == "sampling":
                current = {key: result[key] for key in ("view", "atlas", "frameHash")}
                before = views.setdefault(trial["scene"], current)
                changed = [key for key in current if before[key] != current[key]]
                if changed:
                    raise ValueError(f"{name} changed {', '.join(changed)}")
            browser("open", "about:blank")
    finally:
        browser("close")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", choices=["all", "first", "catalogue", "play", "diagnostics", "captures", "staged", "motion", "smoke", "verify", "interrupt", "sampling"])
    parser.add_argument("--runs", type=int, default=4, help="timed rounds after round zero")
    parser.add_argument("--scenes", nargs="+", help="override play or capture scenes")
    parser.add_argument("--save", type=Path, help="use a saved world for map or walking captures")
    parser.add_argument("--expect-gl", help="required hardware substring in the unmasked GL renderer")
    parser.add_argument("--expect-webgpu", help="required hardware substring in WebGPU adapter information")
    parser.add_argument("--seams", action="store_true", help="audit the raw parts and geometry in verify")
    parser.add_argument("--output", type=Path, default=ROOT / "target/webgpu")
    args = parser.parse_args()
    if args.seams and args.suite != "verify":
        parser.error("--seams requires verify")
    if args.runs < 1:
        parser.error("--runs must be positive")
    if args.save:
        if args.suite not in ("captures", "motion"):
            parser.error("--save is only valid for captures or motion")
        args.scenes = args.scenes or ["map", "walk"]
    args.output.mkdir(parents=True, exist_ok=True)
    # Serve only the packaged game and the harness, under a disposable loopback origin.
    with open("/tmp/roadfolk-browser-perf.lock", "a") as lock, tempfile.TemporaryDirectory() as tmp:
        fcntl.flock(lock, fcntl.LOCK_EX)
        pixels = pixel_tool(args.suite)
        base = Path(tmp)
        (base / "target").mkdir()
        for path, dest in [("web", WEB), ("assets", WEB / "assets"), ("target/web", WEB), ("renderer-check", HERE)]:
            (base / path).symlink_to(dest, target_is_directory=True)
        handler = functools.partial(Handler, directory=tmp)
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            thread = threading.Thread(target=server.serve_forever)
            thread.start()
            try:
                bench(f"http://127.0.0.1:{server.server_port}", args, pixels)
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
        sys.exit(f"Browser comparison failed: {error}")
