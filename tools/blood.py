#!/usr/bin/env -S python3 -I
"""Run Blood with local worker limits and reuse verified release builds."""

import os
import sys

WASM_FLAGS = ["--target", "wasm32-unknown-unknown", "--emit", "cdylib"]


def limit_workers(env):
    if env.get("BLOOD_JOBS"):
        return
    try:
        cpus = len(os.sched_getaffinity(0))
        load = os.getloadavg()[0]
    except (AttributeError, OSError):
        return  # Keep Blood's default if the host cannot report load or affinity.
    if load >= cpus / 2:
        env["BLOOD_JOBS"] = str(min(3, cpus))


def is_local():
    return os.environ.get("CI", "").lower() not in ("true", "1")


def main(args):
    if args[:1] == ["handoff"]:
        from handoff import main as handoff
        handoff(args[1:])
        return
    if is_local():
        # Only standard release builds from this checkout. Other options,
        # targets, working directories and output paths go straight to Blood.
        if (len(args) >= 5 and args[0] == "build" and args[-3:-1] == ["--release", "-o"]
                and args[2:-3] in ([], WASM_FLAGS)):
            root = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
            out = os.path.abspath(args[-1])
            if (os.getcwd() == root and os.path.dirname(out) == os.path.join(root, "target/release")
                    and all(part.isidentifier() for part in args[1].split("."))):
                release(args[1], os.path.basename(out), wasm=bool(args[2:-3]))
                return
        limit_workers(os.environ)
        if args[:1] == ["test"]:
            # The game still checks the exact test executable and GPU. Leave
            # XDG_CACHE_HOME alone so Blood can find its normal dependencies.
            os.environ["ROADFOLK_TEST_PROFILE"] = "release" if "--release" in args else "dev"
            if os.environ.get("BLOOD_NO_VERDICT_CACHE") == "1":
                del os.environ["BLOOD_NO_VERDICT_CACHE"]
                print("Roadfolk: verdict caching enabled. Invoke blood directly for an uncached profile.",
                      file=sys.stderr)
    os.execvp("blood", ["blood", *args])


# Compatibility for Python callers. The standalone Blood tool owns the build and cache.
def release(entry, name, *, wasm=False):
    """Ensure target/release/NAME is current and return its absolute path."""
    import subprocess
    from pathlib import Path
    if not name or name in (".", "..") or Path(name).name != name:
        raise ValueError(f"Expected an executable name, got {name!r}")
    root = Path(__file__).resolve().parents[1]
    command = [root / "tools/build", *(["--wasm"] if wasm else []), entry, name]
    result = subprocess.run(command, cwd=root, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or f"Could not build {entry}")
    return root / "target/release" / name


if __name__ == "__main__":
    sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
    try:
        main(sys.argv[1:])
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"Roadfolk: {error}")
