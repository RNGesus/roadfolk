#!/usr/bin/env bash
# Run all three gameplay scenarios. --full adds screenshot-only art and PNGs.
set -euo pipefail
cd "$(dirname "$0")/.."
usage() {
    echo "usage: $0 [--fast | --full [OUTPUT_DIR] | OUTPUT_DIR]" >&2
    exit 2
}

case ${1:-} in
    ''|--fast) output_dir= ;;
    --full) shift; output_dir=${1:-target/walk-test} ;;
    -*) usage ;;
    *) output_dir=$1 ;; # Existing capture scripts pass just a directory.
esac
(( $# <= 1 )) || usage
if [[ -n $output_dir ]]; then
    mkdir -p -- "$output_dir"
fi

if [[ -z ${ROADFOLK_BIN:-} ]]; then
    ROADFOLK_BIN=target/release/roadfolk
    mkdir -p target/release
    tools/blood.py build native.main --release -o "$ROADFOLK_BIN"
fi

scenario() {
    if [[ -n $output_dir ]]; then
        ROADFOLK_BIN="$ROADFOLK_BIN" tools/capture.py "$1" --seed 7 --screenshot "$output_dir/$2.png"
    else
        "$ROADFOLK_BIN" "$1" --seed 7
    fi
}

scenario --walk-test settlement
scenario --dig-test dig
scenario --portal-test portal
