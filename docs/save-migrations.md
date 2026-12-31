# Opening older saves

Roadfolk writes world format **2** and reads formats **1 and 2**. The support
window is the current format and its immediate predecessor. No released world
format has aged out yet. Both raw `.rfworld` exports and the world inside
an `RFSAVE1` slot follow this rule.

Loading or previewing a world leaves its bytes alone. To keep the original,
back it up first and save the game in a different manual slot. Normal autosaves
still run during play, when switching games and on exit, including browser page
exit. A supported autosave can therefore become format 2 on exit.

The Load menu keeps incompatible slots visible. Continue skips unsupported
formats. A readable slot description can hide damaged world data. If a
selected game fails to decode, Continue returns to the menu without starting
a replacement game. An in-game load failure leaves the current game running.

- **Newer format** — open it with a Roadfolk build that supports that format.
- **Too old** — use a build that reads the old format and writes the next one.
  Open a copy, save to a new slot, and check that it loads before moving on.
  Repeat with the next build if necessary. There are no expired formats or
  named bridge releases to list today.
- **Damaged or unreadable** — keep the file and try a backup. Editing the
  version number cannot repair the contents.

Roadfolk refuses to overwrite a slot it cannot decode, including the autosave.
Use another manual slot. After making a backup, you can explicitly delete the
blocked slot in Load game to free it. See [save locations](../README.md#menu-saves-and-seeds).

## Transfer a browser save

1. In the **original browser profile**, open **Download saved games** on the
   startup screen, or open `saves.html` beside the game. Keep the original
   scheme, host, port and path. An HTTP address and its HTTPS replacement
   have separate storage. Close other game tabs and refresh the list.
2. Download each slot you want to keep. This requires neither WebGPU nor
   the game module. Each download contains the original slot bytes, including
   the camera and game metadata when present. Keep the files until you have
   checked the restored games. Options and sprite caches stay on the old site.
3. On the destination, use either route below.

**Browser** — open `saves.html` at the new game address over HTTPS or
localhost. With other Roadfolk tabs closed, choose one file and press
**Restore save**. The game's Wasm decoder checks the file locally. The
page copies it into the first empty manual slot and shows its number.
Choose **Load game** and select that slot. Import accepts files up to
8 MiB and needs enough free site storage for the encoded copy.

**Native Linux** — close Roadfolk. Copy the file to an unused manual slot
named exactly `slot1.sav` through `slot8.sav` in the
[save directory](../README.md#menu-saves-and-seeds). Start Roadfolk,
choose **Load game** and select that slot. For an isolated test from a
checkout, set `ROADFOLK_SAVE_DIR` to a new directory containing only the
copied slot and run `tools/blood run native.main -- --continue`.

If the list is empty, check the original address and profile before
clearing anything. If the browser denies access, allow storage there and
reload. Files already removed from site storage cannot be recovered here.

## On disk

The [slot wrapper](../pkg/contracts/saves.blood) still contains metadata lines
and a zero byte. The [world](../pkg/sim/save.blood) begins with `RFWORLD`,
a little-endian 32-bit version and a 64-bit FNV-1a checksum of the entire body.

Format 1 has fixed tables, including 20 values per stock, and fields for hunts.
Its reader validates references before cancelling unfinished hunts and releasing
their reservations. Food already in transit keeps travelling. This upgrade
happens in memory.

Format 2 begins the checksummed body with ware, building kind and deposit
dictionaries, in that order. Each has a varint count followed by varint byte
lengths and UTF-8 machine IDs (at most 64 bytes each). Each dictionary must be
a complete permutation of its IDs. All stocks, including targets, use file
order. Individual references use zero-based indices, with optional indices
offset by one. Deposits use a single byte. Keep IDs stable across display
changes and runtime reorderings. Fixed union tags are explicit. Format 2 drops
the old hunt fields. The building dictionary has its original 26 entries
unless the world contains a Harbour, in which case it also includes `harbour`.
Both readers accept omitted trailing sections.

Section 5 records delivery priorities and missed assignments. Section 6
records transport boats and their plank orders. Saves with boats and no
priorities include a zero count in section 5. Format 1 saves from the
sailing branch used section 5 for boats. The reader recognises those
worlds by their roads through water.

Format 2 can also include section 7, a cosmetic draw counter followed
by one appearance byte per building and then per carrier in save order.
Recruits and field workers share the appearance of their building’s
resident. Without section 7 the reader assigns appearances in save
order using the world seed.
When section 7 follows an empty section 6, both the boat and order
counts are zero. Older builds cannot read saves containing section 7.

## Moving the window

1. Before changing the writer, keep a small fixture from it and verify replay.
   Record the last verified bridge **here and in the obsolete-format message**
   when retiring a reader. Give the input and output formats, a real release
   tag or full reachable Git revision, and the steps to resave. For example,
   when 3 ships, verify a revision that reads 1 and writes 2. Keep earlier
   bridge records for players who missed multiple upgrades.
2. Freeze the outgoing reader's IDs, widths, fields and defaults. Split shared
   parsing where the layouts diverge. Change the version and writer together,
   keep only the previous reader and its direct upgrade, and retire the oldest
   reader. Changing a required dictionary's membership needs a format decision.
   Never reuse an ID or infer a missing mapping.
3. Add a small new save under [fixtures/saves](../fixtures/saves) and record
   its counts and 300-tick checksum in `checksums.txt`. Preserve historical
   bytes. When a format expires, test its files for refusal and recovery
   guidance instead of silently excluding them from discovery.
4. Run the [native checks](../README.md#testing) and `node web/test_game.mjs`.
   Compare uninterrupted play with a mid-job slot reload, including world bytes,
   checksums, ruin and portal sites, reservations, deliveries and completion.
   Exercise failed resumes, previews, quit and page exit with isolated storage.
