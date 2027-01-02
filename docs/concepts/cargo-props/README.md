# Cargo props

Barrel heads, crate panels and sacks from the shared kit. Each pair shows the model before on the
left and now on the right.

![Zoom 2.8, enlarged three times](play-zoom.png)

- The Brewery rack still counts as five barrels. Four boards to a head read as stripes, so each has
  three, with the grain along them.
- The boards lie over a dark face that shows in the joints, and a head or a crate's boards are one
  ink part, so the joints aren't drawn twice.

![Zoom 6](lineup.png)

- Crate boards sit behind the old frame and braces. The dark faces behind them are the crate's old
  sides, in the same place, because the grass is planted by them.
- Sacks have six deep neck folds in place of nine shallow ones, lit by the lie of the cloth. An open
  mouth with a strong flare read as a flower from above, so it stands nearly upright.

On foot by the fisher and the bakery in town:

![Street](street.png)

![The Brewery and Storehouse on foot](walk.png)

At dusk:

![Dusk](dusk.png)

Use the same `--kinds` in the same order for both builds. `201668de` is before, `b4325f7a` is now.

```sh
tools/capture --lineup --kinds Bakery,Brewery,Storehouse --zoom 2.8 --size 480x790 --screenshot play.png
tools/capture --lineup --kinds Bakery,Brewery,Storehouse --zoom 6 --size 1000x1660 --screenshot lineup.png
tools/capture --walk-lineup walk --kinds Bakery,Brewery,Storehouse --size 1600x1200
tools/capture --walk-lineup dusk --kinds Brewery,Storehouse --warmup 2200 --size 1440x1100
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at 39,26 --circle -18,1.32 --look-up -8 --screenshot fisher.png
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --walk --look-at 32,28 --circle -64,1.25 --look-up -8 --screenshot bakery.png
```
