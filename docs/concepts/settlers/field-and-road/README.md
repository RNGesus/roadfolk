# Settlers on the road and at work

The [trade lineup](lineup.png) uses the [original outfit sheet](../../settlers-trades.png)
as its reference. Its eight figures and two facings are the ones in the map bake.
The [new map scene](gameplay.png) keeps the original pixel scale. A [junction](map.png)
shows how the same faces and hands read at normal zoom and one step closer.

The [street view](street.png) and [two portraits](walk.png) show the same workers at
noon and dusk. A bare-headed carrier has the original straight moustache with a warm
brown upper edge. Its lower edge stays intact when his hand moves up to the load.
The two lighter pixels between his eyes and the even cheeks keep his expression calm.

The [woodcutter, stonecutter and farmer](work.png) use a lower camera for the walk.
Those poses are now in the walk texture alongside the standing and walking figures.
The hat brims, feet and tool grips stay visible from the street. These workers also
appear while the map is still preparing its own sprites.

## Watch in motion

Each three-second clip places the previous version on the left and the revised
one on the right. The native renderer records every other frame of a fixed 60 Hz replay.

- [On the road at noon](walk.mp4)
- [At the junction on the map at dusk](map.mp4)
- [Axe swing](axe.mp4)

## Reproduce the views

See [pixel settler fidelity](../../../settler-fidelity.md) for the sheet and atlas
commands. The lineup uses map slots 4 and 14 in each outfit row. The street
and map captures use the same seed, zoom and clock on each side.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
"$bin" --demo --seed 7 --ui-scale 1 --size 1600x1000 --look-at 33,33 --walk \
    --circle 0,1.35 --look-up -6 --warmup 9600 --screenshot target/street.png
"$bin" --demo --seed 7 --ui-scale 1 --size 1600x1000 --look-at 33,33 --walk \
    --circle 0,1.35 --look-up -6 --warmup 12000 --screenshot target/load.png
"$bin" --demo --seed 7 --ui-scale 1 --size 1600x1000 --look-at 33,34 \
    --zoom 2.8 --warmup 120 --screenshot target/market.png
"$bin" --demo --seed 7 --ui-scale 1 --size 1152x720 --look-at 31,25 --walk \
    --circle 0,1.05 --look-up -6 --warmup 8300 --screenshot target/axe.png
```
