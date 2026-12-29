#!/usr/bin/env -S python3 -I
"""Run the installed Blood CLI with Roadfolk's local worker and verdict defaults."""

import os
import sys


def limit_workers():
    if os.environ.get("BLOOD_JOBS"):
        return
    try:
        cpus = len(os.sched_getaffinity(0))
        load = os.getloadavg()[0]
    except (AttributeError, OSError):
        return  # Keep Blood's default if the host cannot report load or affinity.
    if load >= cpus / 2:
        os.environ["BLOOD_JOBS"] = str(min(3, cpus))


def main(args):
    if os.environ.get("CI", "").lower() not in ("true", "1"):
        limit_workers()
        if args[:1] == ["test"] and os.environ.get("BLOOD_NO_VERDICT_CACHE") == "1":
            del os.environ["BLOOD_NO_VERDICT_CACHE"]
            print("Roadfolk: verdict caching enabled. Invoke blood directly for an uncached profile.",
                  file=sys.stderr)
    os.execvp("blood", ["blood", *args])


if __name__ == "__main__":
    main(sys.argv[1:])
