"""Freshness checks for native workspace executables built through tools/blood.py."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def package_path(path):
    return (isinstance(path, str) and Path(path).parts and not Path(path).is_absolute()
            and ".." not in Path(path).parts)


def package_dirs(root, entry):
    """Ask Blood for the runtime dependency graph on misses, never on a cache hit."""
    pending = {entry.split(".")[0]}
    seen = set()
    dirs = []
    while pending:
        name = pending.pop()
        seen.add(name)
        result = subprocess.run(["blood", "pkg", "info", name, "--json"], cwd=root, stdout=subprocess.PIPE)
        if result.returncode:
            return []  # Let the normal build diagnose unsupported or unresolved packages.
        info = json.loads(result.stdout)
        source = info["source"]
        if source["kind"] == "workspace" and package_path(source["path"]):
            dirs.append(source["path"])
        elif source["kind"] != "git" or not source.get("hash"):
            return []  # Only the lockfile can stand in for external package contents.
        pending.update(set(info["deps"]) - seen)
    return sorted(dirs)


def fingerprint(root, command, dirs, env):
    # The executable on PATH can redirect to a different workspace toolchain.
    version = subprocess.run(["blood", "--version"], cwd=root, stdout=subprocess.PIPE)
    if version.returncode:
        raise RuntimeError("Could not identify the Blood toolchain")
    digest = hashlib.sha256(version.stdout)
    settings = {k: v for k, v in env.items() if (k.startswith("BLOOD_") and k != "BLOOD_JOBS")
                or k in ("CPATH", "C_INCLUDE_PATH", "LIBRARY_PATH", "SDKROOT")}
    digest.update(json.dumps([command, dirs, settings, os.uname().machine], sort_keys=True).encode())
    for tool in (env.get("BLOOD_CC") or "clang", env.get("BLOOD_LD") or "ld.lld"):
        if path := shutil.which(tool):
            exe = Path(path).resolve()
            digest.update(f"{exe}:{exe.stat().st_ctime_ns}\0".encode())
    files = [root / name for name in ("package.blood", "workspace.blood", "package.lock",
                                      "tools/blood.py", "tools/release_cache.py")]
    for directory in dirs:
        # Include package-local FFI sources and headers as well as Blood. Game
        # art and tuning files live outside the packages and load at runtime.
        for path in sorted((root / directory).rglob("*")):
            if path.name.endswith(("_tests.blood", "_spec.blood")) or path.name == "tests.blood":
                continue
            if path.suffix in (".blood", ".c", ".h", ".cc", ".cpp", ".hpp", ".inc", ".S", ".s", ".a", ".o"):
                files.append(path)
    for path in files:
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def current(root, exe, stamp, command, env):
    if not exe.is_file() or not os.access(exe, os.X_OK) or not stamp.is_file():
        return False
    try:
        record = json.loads(stamp.read_bytes())
        dirs = record["packages"]
        if not isinstance(dirs, list) or not dirs or not all(map(package_path, dirs)):
            return False
        return (record["inputs"] == fingerprint(root, command, dirs, env)
                and record["binary"] == hashlib.sha256(exe.read_bytes()).hexdigest())
    except (ValueError, KeyError, TypeError, FileNotFoundError):
        return False


def ensure(root, entry, name, env, *, reuse):
    exe = root / "target/release" / name
    stamp = exe.with_name(name + ".build.json")
    command = ["blood", "build", entry, "--release"]
    if reuse and current(root, exe, stamp, command, env):
        return exe

    exe.parent.mkdir(parents=True, exist_ok=True)
    dirs = package_dirs(root, entry) if reuse else []
    if dirs:
        inputs = fingerprint(root, command, dirs, env)
    # Publishing the binary first is safe even if interrupted. An old record
    # cannot validate a different executable. No machine-wide build lock.
    with tempfile.TemporaryDirectory(dir=exe.parent) as tmp:
        candidate = Path(tmp) / name
        build = subprocess.run([*command, "-o", candidate], cwd=root, env=env, stdout=sys.stderr)
        if build.returncode or not candidate.is_file() or not os.access(candidate, os.X_OK):
            raise RuntimeError(f"Could not build {entry}")
        if dirs:
            if inputs != fingerprint(root, command, dirs, env):
                raise RuntimeError(f"{entry} inputs changed during the build")
            record = Path(tmp) / stamp.name
            record.write_text(json.dumps(dict(packages=dirs, inputs=inputs,
                                              binary=hashlib.sha256(candidate.read_bytes()).hexdigest())))
        candidate.replace(exe)
        if dirs:
            record.replace(stamp)
    return exe
