#!/bin/bash
set -eu
project=${1:?Pass the absolute path to the Roadfolk checkout}
here="$(cd "$(dirname "$0")" && pwd)"
workspace=$(mktemp -d)
trap 'rm -rf -- "$workspace"' EXIT
cd "$workspace"
cp -r "$project"/{apps,pkg,workspace.blood,package.blood,package.lock} .
cp -r "$here/shrine" .
sed -i '/"apps\/nativeweb"/a\        "shrine"' workspace.blood
sed -i 's/^priv fn shrine_approach(/pub fn shrine_approach(/' pkg/walk/scene_ground.blood
blood build shrine.main --release -o export-model
./export-model
python3 -I "$here/pack.py"
python3 -I "$here/mineral.py"
cp shrine.bin mineral.rgba "$here/../"
