#!/usr/bin/env bash
# Checkout fetches two generations. A PR merge has the base as first parent.
# For a multi-commit push or any unknown comparison, keep all game checks.
set -euo pipefail
base=${1:-}
if [[ $base =~ ^[0-9a-f]{40}$ && $(git rev-parse --verify -q HEAD^1) == "$base" ]]; then
    paths=$(mktemp)
    trap 'rm -f "$paths"' EXIT
    git diff --name-only --no-renames -z "$base" HEAD > "$paths"
    if [[ -s $paths ]]; then
        while IFS= read -r -d '' path; do
            case $path in
                *.md|docs/*.png|docs/*.mp4) ;;
                apps/pngdiff/*|apps/turntable/*|tools/turntable.py|tools/turntable.html|tools/shots.py|tools/shots.sh) ;;
                *) echo tools_only=false; exit 0 ;;
            esac
        done < "$paths"
        echo tools_only=true
        exit 0
    fi
fi
echo tools_only=false
