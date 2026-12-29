#!/usr/bin/env -S python3 -I
"""Run the game with a private image cache for this worktree and executable."""

import hashlib
import os
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from blood import release


def capture_binary():
    override = os.environ.get("ROADFOLK_BIN")
    if override:
        # Match test-walk.sh's checkout-relative paths and PATH lookup.
        if "/" in override:
            return ROOT / override
        found = shutil.which(override)
        if not found:
            sys.exit(f"ROADFOLK_BIN not found on PATH: {override}")
        return Path(found).absolute()
    return release("native.main", "roadfolk")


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
    try:
        game = capture_binary()
        os.execve(game, [game, *sys.argv[1:]], capture_env(game))
    except (OSError, RuntimeError) as error:
        sys.exit(f"capture: {error}")
