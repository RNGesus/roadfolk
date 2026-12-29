#!/usr/bin/env python3
"""Check matched JSONL timing series, retain every page in CSV and print medians."""

import argparse
from collections import defaultdict
import csv
import json
from pathlib import Path
from statistics import median

BACKENDS = ("webgl2", "webgpu")
TIMES = ("open", "first", "nextRefresh", "firstFence", "walk", "ready", "frames",
         "pendingAtReady", "snapshotsDrained", "prepare", "submit", "complete", "fromNavigation")
PACING = ("n", "p50", "p95", "p99", "max", "over25", "over33", "fps")


def samples(paths):
    inputs = set()
    devices = {}
    groups = defaultdict(list)
    for path in paths:
        for line in path.read_text().splitlines():
            page = json.loads(line)
            engine, mode = page["backend"], page["mode"]
            if mode not in ("first", "play", "catalogue") or page["diagnostic"]:
                raise ValueError(f"{path} contains a non-timing trial")
            inputs.add((page["inputs"], page["wasm"], page["browser"]))
            if (engine not in BACKENDS or page["contexts"] != [engine] or
                    page["devices"] != int(engine == "webgpu") or
                    devices.setdefault(engine, page["driver"]) != page["driver"]):
                raise ValueError(f"{path} changed renderer or device")
            if mode == "play":
                if page["steady"]["n"] != 300 or page["counters"]["pending"]:
                    raise ValueError(f"{path} contains an incomplete play trial")
                if page["cache"] == "cold" and any(page["hits"].values()):
                    raise ValueError("Cold page had cache hits")
                if page["cache"] == "warm" and not all(page["hits"].values()):
                    raise ValueError("Warm page missed an entire cache")
            group = (mode, page["scene"], page["cache"])
            groups[group].append(page)
    if len(inputs) != 1:
        raise ValueError("Expected one browser and one release build")
    rounds = max(p["run"] for pages in groups.values() for p in pages)
    if not rounds or rounds % 2:
        raise ValueError("Use an even number of measured rounds after round zero")
    for group, pages in groups.items():
        order = [(p["run"], p["backend"]) for p in pages]
        expected = [(i, b) for i in range(rounds + 1) for b in BACKENDS]
        if sorted(order) != expected or sum(b == "webgpu" for _, b in order[2::2]) * 2 != rounds:
            raise ValueError(f"Unpaired or unbalanced series {group}")
        if group[0] == "play" and any(("play", group[1], k) not in groups for k in ("cold", "warm")):
            raise ValueError(f"Unpaired cache conditions for {group[1]}")
    return groups


def record(page):
    row = {k: page[k] for k in ("run", "mode", "scene", "cache", "backend")}
    row.update({name: page.get(name) for name in TIMES})
    for key in ("models", "figures"):
        row["hits_" + key] = page["hits"][key]
        slot = page["backend"] if key == "models" else key
        row["stored_" + key] = page.get("committed", {}).get(slot)
    for key in ("loading", "steady"):
        row.update({key + "_" + name: (page.get(key) or {}).get(name) for name in PACING})
    return {k: round(v, 4) if isinstance(v, float) else v for k, v in row.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path)
    parser.add_argument("--csv", type=Path, help="write each page including warm-ups")
    args = parser.parse_args()
    groups = samples(args.paths)
    if args.csv:
        rows = [record(page) for pages in groups.values() for page in pages]
        with args.csv.open("w", newline="") as out:
            writer = csv.DictWriter(out, list(rows[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    print("Workload / cache / metric         WebGL 2      WebGPU    Change")
    for (mode, scene, cache), pages in groups.items():
        fields = {"first": ["first", "firstFence"], "catalogue": ["submit", "complete"],
                  "play": ["first", "ready", "loading_p95", "loading_max",
                           "steady_p50", "steady_p95", "steady_p99", "steady_over25"]}[mode]
        pairs = [[record(p) for p in pages if p["run"] and p["backend"] == b] for b in BACKENDS]
        for field in fields:
            gl, gpu = (median(row[field] for row in rows) for rows in pairs)
            change = f"{(gpu / gl - 1):+.1%}" if gl else "—"
            title = f"{scene} {cache}" if mode == "play" else mode
            print(f"{title} {field:<{31 - len(title)}}{gl:9.2f} {gpu:11.2f} {change:>9}")


if __name__ == "__main__":
    main()
