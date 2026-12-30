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
        tools_only=true
        settlers=false
        while IFS= read -r -d '' path; do
            case $path in
                *.md|docs/*.png|docs/*.mp4) continue ;;
                apps/settlers/*|apps/pngdiff/*|apps/turntable/*|tools/turntable.py|tools/turntable.html|tools/shots.py|tools/shots.sh) ;;
                *) tools_only=false ;;
            esac
            # Keep looking after a game change. A later path may affect sprites.
            case $path in
                apps/settlers/*|assets/walk-settlers.png|pkg/pixfolk/*|pkg/vox/*|pkg/assets/font.blood|\
                pkg/sim/economy.blood|pkg/scene/sprites.blood|pkg/walk/carriers.blood|pkg/walk/scene_draw.blood|pkg/walk/sprites.blood|\
                apps/native/figure_cache.blood|apps/native/settlement.blood|apps/native/studio.blood|apps/native/trail.blood) settlers=true ;;
            esac
        done < "$paths"
        echo "tools_only=$tools_only"
        echo "settlers=$settlers"
        exit 0
    fi
fi
echo tools_only=false
echo settlers=true
