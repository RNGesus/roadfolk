# Broken edges on mine and quarry rock

The left column shows `f99fb49a` and the right shows `896beee5`. Each pair
uses the same camera, lighting and crop at native resolution.

The deepest chips catch the most light. A pale edge crosses the neighbouring
facets, and the cooler shade just below it fades halfway down the stone.
Look under the crane and along the low step at the front of the rear view.

![Quarry flank from the road and rear from the walk lineup](quarry.png)

Coal needs a stronger highlight than the pale stone. Follow the short steps
below the slate roof. The iron ore pockets keep their rust-red colour.

![Rear views of the Coal, Iron and Granite Mines](mines.png)

At 2.8× the timber portals and loaded carts still stand out against the rock.

![Coal and iron on the map](map.png)
![Quarry, Coal Mine and Iron Mine beside their paintings](lineup.png)

## Reproduce the views

Run on each revision with a separate output directory. The Gold Mine is
the control. Its four-view PNG matched byte for byte.

```sh
out="target/mine-rock-$(git rev-parse --short HEAD)"
mkdir -p "$out/saves"
ROADFOLK_BIN=$(tools/build native.main roadfolk)
export ROADFOLK_BIN ROADFOLK_SAVE_DIR="$PWD/$out/saves"
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk \
  --look-at 32,38 --circle 168,1.32 --look-up 0 --screenshot "$out/flank.png"
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk \
  --look-at 41,39 --circle 172,1.95 --look-up 2 --screenshot "$out/iron-back.png"
tools/capture --walk-lineup "$out/pits" --size 1600x1200 \
  --kinds Quarry,CoalMine,IronMine,GraniteMine,GoldMine
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 \
  --look-at 39,38 --zoom 2.8 --screenshot "$out/map.png"
tools/capture --lineup --kinds Quarry,IronMine,CoalMine --zoom 2.8 \
  --size 480x860 --screenshot "$out/lineup.png"
```
