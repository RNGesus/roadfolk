#!/bin/bash
# Render the eight one-second takes with absolute frame numbers.
set -eu
cd "$(dirname "$0")"
: "${STUDIO:?Set STUDIO to the full Bloodshot checkout}"
if [[ $STUDIO != /* || ! -x "$STUDIO/target/shrine" ]]; then
    echo 'Build the shrine film first (see README.md).' >&2
    exit 1
fi
if [[ ! -s shrine.bin || ! -s mineral.rgba ]]; then
    ./export/regenerate.sh "$(cd ../../.. && pwd)"
fi
dest="../../../target/films/shrine"
mkdir -p "$dest"
temp=$(mktemp -d "$dest/takes.XXXXXX")
for start in {0..210..30}; do
    "$STUDIO/target/shrine" --render "$temp/$start.mp4" --from "f$start" --to "f$((start+30))" \
        --size 1440x900 --fps 30 --no-audio --backend ffmpeg --crf 15
    echo "file '$start.mp4'" >> "$temp/frames.txt"
done
ffmpeg -v error -y -f concat -safe 0 -i "$temp/frames.txt" -c copy -movflags +faststart "$dest/shrine.mp4"
echo "$dest/shrine.mp4"
