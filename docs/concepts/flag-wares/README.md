# Goods at a flag

Each pair shows eight goods waiting at a flag in the walk. Both views use the smoothed terrain
from #339, with `2ef8d5ec` on the left and `a42aa0f9` on the right.

On level ground by the castle:

![Level ground](flat.png)

- Goods lie in a ring of radius 4.5 in place of the map's tight offsets. The widest sprite is 3.4
  across and neighbours are 3.44 apart, so none run together or into the pole from any angle.
- Each stands on the lowest pixels it shows. They were planted by their anchors, so the ground cut
  off the bottom of every sprite.

On the hillside by the mine, the last from a low angle:

![Hillside](hillside.png)

- Goods lean with the slope across them. Planks and logs are drawn with the far end higher, so they
  lean only by what is left, and their shadows run back beneath that end.
- Each shadow samples the same ground as the goods at its centre and six corners. A small lift
  keeps it visible where a path crosses a hollow or the lake bed drops away.

At a cliff edge, with a drop of seven height steps:

![Cliff edge](cliff.png)

- The lean stops at 0.15, as more skews the pixels. The downhill side of a sprite can then sit a
  little above very steep ground.

The map keeps its own offsets. At zoom 2.8 the two builds draw the same file, byte for byte:

![Overhead map](map.png)

## Capture

The scene is the seed 7 demo economy after 600 ticks, with one flag filled to eight. The first set
holds eight sheaves, the second planks, log, stone and grain twice over. Fill the flag in a temporary
test, keeping any goods already there, since a carrier may be on its way to one:

```blood
let w = sim.World.new(7)
let _ = sim.scenario.build_demo_economy(mut w)
for _ in 0..600 { w.tick() }
for i in 0..w.flags[f].goods.len() { w.goods.vals[w.goods.pos(w.flags[f].goods[i])].ware = wares[i] }
for ware in wares[w.flags[f].goods.len()..].to_vec() {
    let id = w.next_good
    w.next_good += 1
    w.goods.insert(id, sim.Good { ware, flag: .Some(f), dest: .None, boat_order: .None, next_road: .None, reserved: false })
    w.flags[f].goods.push(id)
}
std.sys.Fs.write("target/saves/$name/autosave.sav", contracts.encode_save(contracts.SaveMeta.from_world(w), w))?
```

```sh
ROADFOLK_SAVE_DIR="$PWD/target/saves/NAME" target/release/roadfolk --continue --walk --size 1280x800 \
    --screenshot-frame 1 --look-at X,Y --circle DEG,STEPS --look-up DEG --screenshot out.png
```

| Flag | `--look-at` | `--circle` and `--look-up`, from the top |
| --- | --- | --- |
| 0, level | 33,34 | `180,0.8 -12` twice, `225,0.6 -14`, `270,0.9 -5` |
| 17, hillside | 42,40 | `45,0.8 -12` twice, `300,0.9 -5` |
| 16, cliff edge | 36,38 | `0,0.9 -8` twice, `35,0.8 -12` |

Each is a 720 × 440 crop 20 pixels below the centre. For the map use `--look-at 33,34 --zoom 2.8`
in place of `--walk` and the camera.
