#!/usr/bin/env -S python3 -I
"""Temporary import adapter for unmigrated Python callers."""

import os
import sys

def is_local():
    return os.environ.get("CI", "").lower() not in ("true", "1")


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
    os.execv(os.path.join(os.path.dirname(os.path.realpath(__file__)), "blood"), ["tools/blood", *sys.argv[1:]])
