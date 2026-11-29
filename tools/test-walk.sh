#!/usr/bin/env bash
# Exercise the rendered walk/build flow on a private X display.
set -euo pipefail
cd "$(dirname "$0")/.."
output_dir=${1:-target/walk-test}
mkdir -p "$output_dir"
cargo run --locked -p roadfolk -- --walk-test --seed 7 \
    --screenshot "$output_dir/settlement.png"
