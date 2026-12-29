"""Share build outputs and capture caches between linked checkouts of the same repository."""

from contextlib import contextmanager, suppress
import fcntl
import hashlib
import os
from pathlib import Path
import stat
import subprocess

MAX_BYTES = 512 * 1024 * 1024  # Per repository, best effort on writes.


def cache_dir(root, env, group="builds"):
    if not (root / ".git").exists():
        return None
    result = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                            cwd=root, capture_output=True)
    if result.returncode:
        return None
    repo = hashlib.sha256(result.stdout.rstrip(b"\n")).hexdigest()
    base = Path(env.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    if not base.is_absolute():
        return None
    directory = base / "roadfolk" / group / repo
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    info = directory.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        return None
    return directory


def trim(directory):
    """Keep the newest builds. Skip entries in use and unrelated files."""
    entries = []
    for path in directory.iterdir():
        if len(path.name) != 64 or path.name.strip("0123456789abcdef"):
            continue
        with suppress(FileNotFoundError):
            info = path.lstat()
            if stat.S_ISREG(info.st_mode):
                entries.append((info.st_mtime_ns, path, info))
    total = 0
    for _, path, info in sorted(entries, reverse=True):
        total += info.st_size
        if total > MAX_BYTES:
            with suppress(OSError), path.open("rb") as old:
                fcntl.flock(old, fcntl.LOCK_EX | fcntl.LOCK_NB)
                if path.lstat() == info:
                    path.unlink()


@contextmanager
def shared_output(root, env, key, destination, *, executable=False, group="builds", refresh=False):
    """On a miss the caller produces destination. Publish only after its checks pass."""
    slot = None
    hit = False
    try:
        try:
            directory = cache_dir(root, env, group) if key else None
            if directory:
                # The file itself is the lock. Only builders of this exact key wait.
                fd = os.open(directory / key, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
                slot = os.fdopen(fd, "r+b")
                info = os.fstat(fd)
                if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_uid != os.getuid():
                    raise OSError("Unsafe shared build entry")
                fcntl.flock(slot, fcntl.LOCK_EX)
                if refresh:
                    # Invalidate the previous success even if this run is interrupted.
                    slot.truncate(0)
                expected = slot.read(32)
                data = slot.read()
                # Bind the payload to its key. A short or misplaced file is a miss.
                hit = bool(data) and expected == hashlib.sha256(key.encode() + data).digest()
        except OSError:
            # An unavailable shared cache must not block an ordinary local build.
            if slot:
                slot.close()
            slot = None

        if hit:
            # Never link writable outputs back into the shared cache.
            destination.write_bytes(data)
            if executable:
                destination.chmod(destination.stat().st_mode | stat.S_IXUSR)
        yield hit
        if slot and not hit:
            with suppress(OSError):  # The staged local output is still usable.
                data = destination.read_bytes()
                slot.seek(0)
                slot.write(hashlib.sha256(key.encode() + data).digest())
                slot.write(data)
                slot.truncate()
                slot.flush()
                trim(directory)
    finally:
        if slot:
            with suppress(OSError):
                slot.close()
