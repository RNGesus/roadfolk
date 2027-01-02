# Toolmaker and Armory

Left to right: the painting, the model before, the model now.

![Toolmaker](toolmaker.png)

- The bench turns the corner of the bay, with one arm brought forward on the left. Against the back wall it
  showed as a sliver, and the open bay read as paving.
- The tools hang on a dark board behind that arm, and a bright cross-peen hammer lies on the bench.
- The hammers, saw and tongs have clearer shapes and hang on pegs, clear of the bench. The rail on the outside
  wall is lower, so the heads stand clear of the eave.

![Armory](armory.png)

- Two visored helms replace four small domes, on a shorter shelf that shows under the arch.
- The suit's breastplate and pauldrons, on a low trestle, replace a shallow disc.
- The shields behind the shelf are gone, so the top of the arch stays dark. A dark gap parts the helms from
  the breastplate.

Before above after at zoom 2.8, enlarged three times:

![Play zoom](play-zoom.png)

In a settlement at zoom 2.8, before and after:

![Settlement](settlement.png)

On foot and at dusk, before above after:

![From the front](walk-front.png)
![Dusk](dusk.png)

From the street, and the outside rail, before and after:

![Street](street.png)
![Outside rail](outside-rail.png)

From straight ahead, the suit outside the Armory still covers part of the left helm, and the Toolmaker's
lantern part of the saw. Further right, the helms would close the gap to the breastplate on the map.

```sh
tools/capture --lineup --kinds Toolmaker,Armory --zoom 6 --size 1000x1110 --screenshot pair.png
tools/capture --lineup --kinds Toolmaker,Armory --zoom 2.8 --size 480x540 --screenshot play.png
tools/capture --walk-lineup DIR --kinds Toolmaker,Armory --turntable 8 --size 760x620
tools/capture --walk-lineup DIR --kinds Toolmaker,Armory --warmup 2200 --size 1440x1100
tools/capture --demo --seed 7 --warmup 9600 --size 1280x800 --look-at 30,36 --zoom 2.8 --screenshot map.png
```
