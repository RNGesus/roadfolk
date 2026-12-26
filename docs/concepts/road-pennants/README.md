# Road pennants

The tiny blue flag in the [painted tower detail](lineup.png) suggests the
colours for a road junction. The road flag has a single point that stays
recognisable among moving carriers. A bright upper fold makes the cloth easy
to see from either approach. The two bindings, tapered oak shaft and stone
socket become visible as you walk up to the post.

[The road network](gameplay.png) · [A walk past the castle](walk.png) ·
[Day and night](light.png)

| Check | Matched views | Motion |
| --- | --- | --- |
| The pole separates the three rear slots from the five front ones | [Map, including a full junction](map.png) | [Market road](market.mp4) |
| The top and bottom bindings stay put as the breeze travels to the tip | [A junction from both sides](junction.png) | [Roadside](pennant.mp4) |
| The sun reaches both faces of the cloth | [Beside the wheat](fields.png) | |

Paired clips show the old flag on the left and the new flag on the right.
They use three seconds of native gameplay with a fixed capture clock.
In the field lineup the wheat hides the tip from one of the two viewpoints.

The map and walk use the same cross-sections and clock in
[`pennant.blood`](../../../pkg/live3d/pennant.blood). The map gives the
shaft a slightly wider profile so it still reads at low zoom. The walk uses
a six-sided post and lights the visible face of the thin cloth. The base sits
below the road surface. The two projections each reuse one set of post
vertices and translate it on the stack. Neither needs a new texture.

## Repeat the views

Run these commands from the repository root. The first map and walk share an
eight-ware junction. The next two views show a quieter road and the back of
its flag.

```sh
mkdir -p target/release
blood build native.main --release -o target/release/roadfolk
bin=target/release/roadfolk
scratch=$(mktemp -d)
road_view() {
    name=$1
    shift
    "$bin" --demo --seed 7 --size 1600x1000 --ui-scale 1 --look-at 33,34 "$@" --screenshot "$scratch/$name.png"
}
road_view market --warmup 120 --zoom 2.8
road_view busy --warmup 120 --walk --circle -12,0.84 --look-up -6
road_view road --warmup 9600 --walk --circle -12,0.84 --look-up -6
road_view reverse --warmup 9600 --walk --circle 172,0.65 --look-up -4
road_view night --warmup 4600 --walk --circle -12,0.82 --look-up -5
"$bin" --walk-lineup "$scratch" --nature --seed 7 --size 1600x1000
```

The workspace tests sample a full breeze cycle and check the post bounds,
the fixed hoist, the taper and the position of the moving point. The slot
test compares each front, rear and combined draw order to a stable depth
sort, including empty flags and lists that wrap around the eight slots.
