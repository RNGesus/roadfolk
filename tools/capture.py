#!/usr/bin/env -S python3 -I
"""Run the game with a shared bake cache for identical executables."""

from contextlib import suppress
import hashlib
import os
from pathlib import Path
import shutil
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from blood import is_local, release
from worktree_cache import cache_dir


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


def bake_dir(exe, env):
    # The game still validates each slot against /proc/self/exe and,
    # for models, the GPU. Writes are atomic even across concurrent captures.
    if is_local():
        with suppress(OSError):
            directory = cache_dir(ROOT, env, "bakes")
            if directory and exe.is_file():
                key = hashlib.sha256(exe.read_bytes()).hexdigest()
                path = directory / key
                path.mkdir(mode=0o700, exist_ok=True)
                if path.is_symlink():
                    raise OSError("Unsafe shared bake directory")
                os.utime(path, follow_symlinks=False)
                with suppress(OSError):
                    trim_bakes(directory)
                return path
    # CI, exported sources or no writable shared cache.
    key = hashlib.sha256(os.fsencode(exe.resolve())).hexdigest()[:16]
    return ROOT / "target" / "capture-cache" / key


def trim_bakes(directory):
    # Keep eight recently used builds and give concurrent batches an hour.
    entries = [(p.lstat().st_mtime, p) for p in directory.iterdir()
               if len(p.name) == 64 and not p.name.strip("0123456789abcdef")
               and not p.is_symlink() and p.is_dir()]
    for stamp, path in sorted(entries, reverse=True)[8:]:
        if stamp < time.time() - 3600 and path.lstat().st_mtime == stamp:
            shutil.rmtree(path)


def capture_env(exe):
    env = os.environ.copy()
    env.setdefault("MESA_SHADER_CACHE_DIR", env.get("XDG_CACHE_HOME") or str(Path.home() / ".cache"))
    env["XDG_CACHE_HOME"] = str(bake_dir(exe, env))
    return env


if __name__ == "__main__":
    os.chdir(ROOT)
    try:
        game = capture_binary()
        os.execve(game, [game, *sys.argv[1:]], capture_env(game))
    except (OSError, RuntimeError) as error:
        sys.exit(f"capture: {error}")
