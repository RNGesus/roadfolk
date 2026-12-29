#!/usr/bin/env bash
# Run one or all gameplay scenarios. --full adds screenshot-only art and PNGs.
set -euo pipefail
cd "$(dirname "$0")/.."
usage() {
    echo "usage: $0 [--scenario settlement|dig|portal] [--fast | --full [OUTPUT_DIR] | OUTPUT_DIR]" >&2
    exit 2
}

selected=
if [[ ${1:-} == --scenario ]]; then
    case ${2:-} in
        settlement|dig|portal) selected=$2; shift 2 ;;
        *) usage ;;
    esac
fi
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
    [[ -z $selected || $selected == "$2" ]] || return 0
    if [[ -n $output_dir ]]; then
        ROADFOLK_BIN="$ROADFOLK_BIN" tools/capture.py "$1" --seed 7 --screenshot "$output_dir/$2.png"
    else
        "$ROADFOLK_BIN" "$1" --seed 7
    fi
}

scenario --walk-test settlement
scenario --dig-test dig
scenario --portal-test portal
