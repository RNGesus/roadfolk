"""Capture or compare Roadfolk's reference screenshots on Linux."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

# -I ignores the script directory; import only our checked-in helper.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pngdiff

ROOT = Path(__file__).resolve().parent.parent
KINDS = ("Mill", "Bakery", "Well")
WALK_STAGES = ("placement", "route", "construction", "wildlife")


def run(argv, env=None):
    cmd = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, errors="replace")
    if cmd.returncode:
        raise RuntimeError(f"{' '.join(map(str, argv))} exited {cmd.returncode}:\n{cmd.stdout.rstrip()}")
    return cmd.stdout


def capture(directory):
    if not shutil.which("xvfb-run"):
        raise ValueError("capture requires xvfb-run (and xauth)")
    directory = directory.resolve()
    directory.mkdir(parents=True, exist_ok=True)
    if any(directory.iterdir()):
        raise ValueError(f"{directory}: capture needs a new or empty directory")

    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    run(["cargo", "build", "--quiet", "--release", "--locked", "-p", "roadfolk",
         "--target-dir", target])
    command = [target / "release" / "roadfolk", "--seed", "7", "--size", "1600x1000",
               "--ui-scale", "1"]
    env = dict(os.environ, LIBGL_ALWAYS_SOFTWARE="1")
    env.pop("ROADFOLK_OFFSCREEN", None)  # The game starts its own Xvfb.
    walk_lineup = directory / "walk-lineup"
    walk_test = directory / "walk-test"
    for folder in (walk_lineup, walk_test):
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
    for flags, files in plan:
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
    status = 0
    for shot in sorted(before | after):
        if shot not in before or shot not in after:
            side = "BASE" if shot not in before else "NEW"
            print(f"{shot}: missing from {side}")
            status = max(status, 1)
            continue
        try:
            diff = pngdiff.compare(base / shot, new / shot, out / shot if out is not None else None)
        except (OSError, ValueError) as error:
            print(f"{shot}: {error}")
            status = 2
        else:
            print(f"{shot}: {diff}")
            status = max(status, int(diff.changed != 0))
    return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    cap = commands.add_parser("capture", help="build once and capture the reference set")
    cap.add_argument("directory", type=Path, metavar="DIR")
    cmp = commands.add_parser("compare", help="compare PNGs at matching relative paths")
    cmp.add_argument("base", type=Path, metavar="BASE")
    cmp.add_argument("new", type=Path, metavar="NEW")
    cmp.add_argument("--out", type=Path, metavar="DIFFDIR", help="write overlays for differing images")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            capture(args.directory)
            return 0
        return compare(args.base, args.new, args.out)
    except (OSError, RuntimeError, ValueError) as error:
        print(f"shots: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
