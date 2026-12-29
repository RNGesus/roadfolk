"""Capture or compare Roadfolk's reference screenshots on Linux."""

import argparse
import os
from pathlib import Path
import subprocess
import sys

# -I ignores the script directory; import our checked-in helpers.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from blood import release
from capture import ROOT, capture_binary, capture_env

GROUPS = ("demo", "buildings", "nature", "walk-lineup", "walk-test")
KINDS = ("Mill", "Bakery", "Well")
WALK_STAGES = ("placement", "route", "construction", "wildlife", "stock", "stock-map")


def run(argv, env=None):
    cmd = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, errors="replace")
    if cmd.returncode:
        raise RuntimeError(f"{' '.join(map(str, argv))} exited {cmd.returncode}:\n{cmd.stdout.rstrip()}")
    return cmd.stdout


def capture(directory, only=GROUPS):
    directory = directory.resolve()
    directory.mkdir(parents=True, exist_ok=True)
    if any(directory.iterdir()):
        raise ValueError(f"{directory}: capture needs a new or empty directory")

    exe = capture_binary()
    env = capture_env(exe)
    command = [exe, "--seed", "7", "--size", "1600x1000", "--ui-scale", "1"]
    walk_lineup = directory / "walk-lineup"
    walk_test = directory / "walk-test"
    for folder in (walk_lineup, walk_test):
        if folder.name in only:
            folder.mkdir()

    plan = [
        (["--demo", "--warmup", "12000", "--zoom", "2.8", "--screenshot", directory / "demo.png"],
         [directory / "demo.png"]),
        (["--lineup", "--zoom", "1.5", "--screenshot", directory / "buildings.png"],
         [directory / "buildings.png"]),
        (["--lineup", "--nature", "--zoom", "2.8", "--screenshot", directory / "nature.png"],
         [directory / "nature.png"]),
        (["--walk-lineup", walk_lineup, "--kinds", ",".join(KINDS)],
         [walk_lineup / f"{kind.lower()}.png" for kind in KINDS]),
        (["--walk-test", "--screenshot", walk_test / "settlement.png"],
         [walk_test / f"settlement-{stage}.png" for stage in WALK_STAGES]
         + [walk_test / "settlement.png"]),
    ]
    for group, (flags, files) in zip(GROUPS, plan, strict=True):
        if group not in only:
            continue
        log = run([*command, *flags], env)
        for file in files:
            if not file.is_file() or file.stat().st_size == 0:
                raise RuntimeError(f"capture did not write {file}:\n{log.rstrip()}")
            print(file.relative_to(directory), flush=True)


def pngs(directory):
    if not directory.is_dir():
        raise ValueError(f"{directory}: expected a screenshot directory")
    return {path.relative_to(directory) for path in directory.rglob("*.png") if path.is_file()}


def compare(base, new, out):
    if out is not None and any(out.resolve().is_relative_to(p.resolve()) for p in (base, new)):
        raise ValueError("--out must be outside the input directories")
    before, after = pngs(base), pngs(new)
    if not (before | after):
        raise ValueError("no PNGs to compare")
    exe = os.environ.get("PNGDIFF_BIN") or release("pngdiff.main", "pngdiff")
    status = 0
    for shot in sorted(before | after):
        if shot not in before or shot not in after:
            side = "BASE" if shot not in before else "NEW"
            print(f"{shot}: missing from {side}")
            status = max(status, 1)
            continue
        command = [exe]
        if out is not None:
            command.extend(["--out", out / shot])
        command.extend(["--", base / shot, new / shot])
        result = subprocess.run(command, capture_output=True, text=True)
        if result.returncode in (0, 1):
            print(f"{shot}: {result.stdout.strip()}")
            status = max(status, result.returncode)
        else:
            print(f"{shot}: {result.stderr.strip() or 'pngdiff failed'}")
            status = 2
    return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    cap = commands.add_parser("capture", help="build once and capture the reference set")
    cap.add_argument("directory", type=Path, metavar="DIR")
    cap.add_argument("--only", choices=GROUPS, nargs="+", default=GROUPS, help="capture selected groups")
    cmp = commands.add_parser("compare", help="compare PNGs at matching relative paths")
    cmp.add_argument("base", type=Path, metavar="BASE")
    cmp.add_argument("new", type=Path, metavar="NEW")
    cmp.add_argument("--out", type=Path, metavar="DIFFDIR", help="write overlays for differing images")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            capture(args.directory, args.only)
            return 0
        return compare(args.base, args.new, args.out)
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        print(f"shots: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
