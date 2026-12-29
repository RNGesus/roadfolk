#!/usr/bin/env python3
"""Time Roadfolk's WebGL 2 renderer in a private, GPU-enabled Chromium session.

Run python3 -I tools/web-dev.py --once first. Each run takes about 2½ minutes
and prints a JSON line per scene. No live server or saved browser profile needed.
"""

import argparse
import fcntl
import json
from pathlib import Path
import runpy
import secrets
import shutil
from statistics import median
import subprocess
import sys
import threading

SCENES = [
    ("map", "demo&seed=7&warmup=12000&zoom=2.8&agent"),
    ("walk", "walk&demo&seed=7&warmup=12000&agent"),
]
GPU_ARGS = "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist"


def benchmark(origin, runs, build_path, build):
    session = "roadfolk-bench-" + secrets.token_hex(6)
    samples = {mode: [] for mode, _ in SCENES}

    def browser(*args):
        run = subprocess.run(["agent-browser", "--session", session, "--json", *args],
                             capture_output=True, text=True, timeout=150)
        if run.returncode:
            raise RuntimeError(run.stdout.strip() or run.stderr.strip() or "agent-browser failed")
        return json.loads(run.stdout)["data"]

    try:
        script = Path(__file__).with_suffix(".mjs").resolve()
        browser("--args", GPU_ARGS, "--init-script", str(script), "--idle-timeout", "3m", "open", "about:blank")
        browser("set", "viewport", "1280", "720")
        for i in range(runs):
            for mode, query in (SCENES if i % 2 == 0 else reversed(SCENES)):
                print(f"{session}  run {i + 1}/{runs}  {mode}", file=sys.stderr, flush=True)
                browser("open", f"{origin}/?backend=webgl2&{query}")
                browser("wait", "--fn", "!!window.roadfolkBenchmark", "--timeout", "120000")
                result = browser("eval", "window.roadfolkBenchmark").get("result")
                if json.loads(build_path.read_text()) != build:
                    raise RuntimeError("Web build changed during the benchmark")
                if not isinstance(result, dict):
                    raise RuntimeError("No benchmark result from the game page")
                if "error" in result:
                    raise RuntimeError(result["error"])
                if (result["mode"], result["seed"], result["width"], result["height"]) != (mode, "7", 1280, 720):
                    raise RuntimeError(f"Unexpected game scene: {result}")
                samples[mode].append(result)
                print(json.dumps({"run": i + 1, "build": build["id"], **result}), flush=True)
                browser("open", "about:blank")
    finally:
        browser("close")

    for mode, rows in samples.items():
        wasm = median(row["wasmMs"] for row in rows)
        first = median(row["firstFrameMs"] for row in rows)
        early = median(row["early"]["fps"] for row in rows)
        later = median(row["later"]["fps"] for row in rows)
        print(f"{mode} medians  WASM {wasm:.1f} ms  first frame {first:.0f} ms  "
              f"early {early:.1f} fps  later {later:.1f} fps", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=3, help="samples per scene (default 3)")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    if not shutil.which("agent-browser"):
        parser.error("agent-browser with Chromium is required")

    web = runpy.run_path(str(Path(__file__).with_name("web-dev.py")))
    path = web["OUT"] / "build.json"
    # Wait for the other browser runner before pinning this run's build.
    with open("/tmp/roadfolk-browser-perf.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        state = json.loads(path.read_text()) if path.is_file() else {}
        if not state.get("ok") or not state.get("id") or state.get("building"):
            parser.error("build the game first with python3 -I tools/web-dev.py --once")
        with web["DevServer"](("127.0.0.1", 0)) as server:
            server.daemon_threads = False  # Drain outstanding requests after closing the browser.
            thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
            thread.start()
            try:
                benchmark(f"http://127.0.0.1:{server.server_port}", args.runs, path, state)
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as error:
        sys.exit(f"Browser benchmark failed: {error}")
