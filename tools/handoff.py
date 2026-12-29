"""Reuse successful native handoffs only within one repository and host boot."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from blood import is_local
from worktree_cache import shared_output

STEPS = (("check",), ("lint",), ("test", "--all-reaching"), ("test", "--all-reaching", "--release"))


def host(root, env):
    # The boot ID alone misses driver or system package upgrades.
    gpu = subprocess.check_output(["eglinfo", "-B", "-p", "surfaceless"], cwd=root, env=env,
                                  stderr=subprocess.DEVNULL, timeout=10)
    if b"OpenGL ES profile renderer:" not in gpu:
        raise OSError("no EGL renderer")
    version = subprocess.check_output(["blood", "--version"], cwd=root, env=env)
    tools = ["blood", env.get("BLOOD_CC") or "clang", env.get("BLOOD_LD") or "ld.lld"]
    if not env.get("DISPLAY"):
        tools.extend(["Xvfb", "xvfb-run"])
    paths = [Path("/proc/sys/kernel/random/boot_id"), Path("/var/lib/dpkg/status"), Path("/etc/ld.so.cache")]
    for name in tools:
        exe = shutil.which(name)
        if not exe:
            raise OSError(f"missing {name}")
        paths.append(Path(exe).resolve())
    digest = hashlib.sha256(version + gpu)
    for path in paths:
        digest.update(os.fsencode(path))
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def key(root, env):
    settings = {k: v for k, v in env.items()
                if k.startswith(("BLOOD_", "ROADFOLK_", "MESA_", "GL", "EGL_", "LD_", "XDG_", "LIBGL_", "DRI_"))
                or k in ("PATH", "HOME", "DISPLAY", "CPATH", "C_INCLUDE_PATH", "LIBRARY_PATH", "SDKROOT")}
    digest = hashlib.sha256(json.dumps([host(root, env), settings], sort_keys=True).encode())
    files = [root / name for name in ("package.blood", "workspace.blood", "package.lock", "tools/blood.py",
                                      "tools/handoff.py", "tools/worktree_cache.py")]
    # Reject unfamiliar layouts rather than skipping a new package root.
    members = re.search(r'members:\s*\[([^]]*)\]', (root / "workspace.blood").read_text())
    if not members or re.sub(r'"(?:apps|pkg)/[a-zA-Z0-9_-]+"|[\s,]', "", members[1]):
        raise OSError("unknown workspace layout")

    def fail(error):
        raise error

    for name in ("apps", "pkg", "assets", "fixtures"):
        base = root / name
        if base.is_symlink():
            raise OSError("cannot verify linked inputs")
        for directory, subdirs, names in os.walk(base, onerror=fail):
            folder = Path(directory)
            if any((folder / item).is_symlink() for item in subdirs + names):
                raise OSError("cannot verify linked inputs")
            files.extend(folder / item for item in names if not item.endswith(".pyc"))
    # The native ruin review test draws models beside these paintings.
    files.extend((root / "docs/concepts/ruins").glob("*-front.png"))
    if (root / "blood-lint.json").exists():
        files.append(root / "blood-lint.json")
    for path in sorted(files):
        digest.update(os.fsencode(path.relative_to(root)) + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def run_checks(root, env):
    for step in STEPS:
        cmd = ["tools/blood.py", *step]
        if step[0] == "test" and not env.get("DISPLAY") and shutil.which("xvfb-run"):
            cmd = ["xvfb-run", "-a", *cmd]
        print("+", *cmd, flush=True)
        result = subprocess.run(cmd, cwd=root, env=env)
        if result.returncode:
            raise RuntimeError(f"{' '.join(cmd)} failed ({result.returncode})")


def handoff(root, env, fresh):
    if not is_local():
        return run_checks(root, env)
    try:
        inputs = key(root, env)
    except (OSError, subprocess.SubprocessError) as error:
        print(f"Running without handoff reuse ({error})", flush=True)
        return run_checks(root, env)

    with tempfile.TemporaryDirectory() as tmp:
        receipt = Path(tmp) / "passed"
        with shared_output(root, env, inputs, receipt, group="handoffs", refresh=fresh) as hit:
            if not hit:
                run_checks(root, env)
            # A second checkout can wait for minutes behind an identical run.
            # Recheck on both paths before accepting or publishing the result.
            if key(root, env) != inputs:
                raise RuntimeError("Handoff inputs changed. Repeat on the final revision.")
            if hit:
                print(f"Reused native check, lint, debug and release passes from {receipt.read_text()} ({inputs[:12]})")
            else:
                receipt.write_text(datetime.now(timezone.utc).isoformat(timespec="seconds"))
                print(f"Native handoff passed ({inputs[:12]})")


def main(argv):
    parser = argparse.ArgumentParser(prog="tools/blood.py handoff", description=__doc__)
    parser.add_argument("--fresh", action="store_true", help="repeat all four steps and replace the previous result")
    args = parser.parse_args(argv)
    env = os.environ.copy()
    env.setdefault("BLOOD_TEST_TIMEOUT_MS", "300000")
    handoff(Path(__file__).resolve().parents[1], env, args.fresh)
