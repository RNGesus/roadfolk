#!/usr/bin/env -S python3 -I
"""Run the built game with a private image cache for this worktree and executable."""

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "target" / "release" / "roadfolk"


def capture_binary(*, build):
    override = os.environ.get("ROADFOLK_BIN")
    if override:
        # Match test-walk.sh's checkout-relative paths and PATH lookup.
        if "/" in override:
            return ROOT / override
        found = shutil.which(override)
        if not found:
            sys.exit(f"ROADFOLK_BIN not found on PATH: {override}")
        return Path(found).absolute()
    if build:
        RELEASE.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([ROOT / "tools/blood.py", "build", "native.main", "--release", "-o", RELEASE],
                       cwd=ROOT, check=True)
    return RELEASE


def capture_env(exe):
    # Reuse the directory across rebuilds. The game validates the executable
    # bytes and GPU itself, so old slots get replaced when needed.
    key = hashlib.sha256(os.fsencode(exe.resolve())).hexdigest()[:16]
    env = os.environ.copy()
    env.setdefault("MESA_SHADER_CACHE_DIR", env.get("XDG_CACHE_HOME") or str(Path.home() / ".cache"))
    env["XDG_CACHE_HOME"] = str(ROOT / "target" / "capture-cache" / key)
    return env


if __name__ == "__main__":
    os.chdir(ROOT)
    game = capture_binary(build=False)
    try:
        os.execve(game, [game, *sys.argv[1:]], capture_env(game))
    except OSError as error:
        sys.exit(f"capture: {error}")
