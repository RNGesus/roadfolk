#!/usr/bin/env python3
"""Time a packaged Roadfolk build in a private, GPU-enabled Chromium session.

Run python3 -I tools/web-dev.py --once first. Each run takes about 2½ minutes
and prints a JSON line per scene. No live server or saved browser profile needed.
"""

import argparse
import json
from pathlib import Path
import runpy
import secrets
import subprocess
import sys
import threading

SCENES = [
    ("map", "demo&seed=7&warmup=12000&zoom=2.8&agent"),
    ("walk", "walk&demo&seed=7&warmup=12000&agent"),
]
GPU_ARGS = "--use-angle=gl-egl,--use-gl=angle,--ignore-gpu-blocklist"


def benchmark(origin, runs):
    session = "roadfolk-bench-" + secrets.token_hex(6)

    def browser(*args):
        run = subprocess.run(["agent-browser", "--session", session, "--json", *args],
                             capture_output=True, text=True, timeout=150)
        if run.returncode:
            raise RuntimeError(run.stdout or run.stderr)
        return json.loads(run.stdout)["data"]

    try:
        script = Path(__file__).with_suffix(".mjs").resolve()
        browser("--args", GPU_ARGS, "--init-script", str(script), "--idle-timeout", "3m", "open", "about:blank")
        browser("set", "viewport", "1280", "720")
        for i in range(runs):
            for mode, query in (SCENES if i % 2 == 0 else reversed(SCENES)):
                print(f"{session}  run {i + 1}/{runs}  {mode}", file=sys.stderr, flush=True)
                browser("open", f"{origin}/?{query}")
                browser("wait", "--fn", "!!window.roadfolkBenchmark", "--timeout", "120000")
                result = browser("eval", "window.roadfolkBenchmark")["result"]
                if "error" in result:
                    raise RuntimeError(result["error"])
                if (result["mode"], result["seed"], result["width"], result["height"]) != (mode, "7", 1280, 720):
                    raise RuntimeError(f"Unexpected game scene: {result}")
                print(json.dumps({"run": i + 1, **result}), flush=True)
                browser("open", "about:blank")
    finally:
        browser("close")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=3, help="samples per scene (default 3)")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")

    web = runpy.run_path(str(Path(__file__).with_name("web-dev.py")))
    path = web["OUT"] / "build.json"
    state = json.loads(path.read_text()) if path.is_file() else {}
    if not state.get("ok") or not state.get("id") or state.get("building"):
        parser.error("build the game first with python3 -I tools/web-dev.py --once")
    with web["DevServer"](("127.0.0.1", 0)) as server:
        thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
        thread.start()
        try:
            benchmark(f"http://127.0.0.1:{server.server_port}", args.runs)
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
