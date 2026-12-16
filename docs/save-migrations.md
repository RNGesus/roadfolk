# Save migrations

Status: **proposal**, not started. Under [AGENTS.md](../AGENTS.md) this is `lead` work, because it changes
save compatibility.

## Where we are

Saves have no migrations. Old saves keep loading only because the format has never changed in a way that
format 1 can't read.

- **World data** ([`crates/sim/src/save.rs`](../crates/sim/src/save.rs)): `RFWORLD`, then `FORMAT`
  (still `1`), then an FNV-1a hash of the body, then the body. A save with any other format number is
  refused ("saved by another version of the game"), and nothing converts it.
- **Growing within format 1:** new state goes in optional sections after the format-1 body. A section is
  written only when it holds something, and a save without it loads with a default. There is one section so
  far: carriers queued at full flags.
- **Derived state is rebuilt on load:** ruins aren't saved. `Ruins::of_loaded` regenerates the map from the
  seed to find untouched objects. If the generator has changed the terrain, it falls back to the saved objects.
- **Save slot metadata** ([`crates/game/src/saves.rs`](../crates/game/src/saves.rs)): `RFSAVE1` followed by
  `key=value` lines. Unknown keys are ignored and missing keys get defaults. A test covers an old slot
  without `completed=`.

## The gaps

1. **Raising `FORMAT` breaks every existing save.** The comment in `save.rs` says to raise it whenever a
   stored type changes or `Ware::ALL` / `BuildingKind::ALL` is reordered. Either change refuses every player
   save and every fixture, such as `crates/sim/tests/fixtures/jammed-flags-f240d52.rfworld`.
2. **Nothing enforces raising it.** Wares, building kinds and deposits are stored by their position in
   `Ware::ALL`, `BuildingKind::ALL` and `DEPOSITS`. Insert a ware in the middle, forget to raise `FORMAT`,
   and old saves load with the wrong wares. The body hash doesn't catch this because it only detects
   corrupted bytes. The round-trip tests don't catch it either, because a reordered list still writes back
   exactly the bytes it read.
3. **Recordings and fixtures depend on the format.** Recordings for debugging (a periodic world save plus a
   `(tick, Command)` log) and replay fixtures are only usable within one format.

## Proposal

Ordered by priority. Each step stands on its own.

### 1. Pin the format-1 tables (guard, small)

Add a test that lists the names in `Ware::ALL`, `BuildingKind::ALL` and `DEPOSITS` in order. It fails when a
list is reordered or an entry is inserted mid-list. The failure message should say to either append the new
entry at the end or raise `FORMAT` and add a reader (step 3). Appending at the end stays compatible, so the
test only checks the prefix.

### 2. Load every fixture on every build (guard, small)

Add a test that decodes every `*.rfworld` file and save slot under `crates/sim/tests/fixtures/`, checks the
counts, runs a few hundred ticks and compares the checksum with a stored value. This catches format changes
that weren't flagged and changes in sim behaviour that would make replays drift. Commit one small fixture per
format when the format changes, so old formats stay covered.

### 3. Keep readers for old formats (migration)

When `FORMAT` goes up, keep the old decoder instead of refusing old saves:

```rust
match version {
    FORMAT => read_current(body),
    1 => read_v1(body).map(upgrade_v1),
    v => Err(LoadError::Version(v)),
}
```

- Each `read_vN` stays frozen. It owns its own copy of the enum tables of its time, so later reorders can't
  affect it.
- `upgrade_vN` fills new state with defaults, as the optional sections do today. Keep upgrades in a chain
  (v1 → v2 → current) so each step is small and tested separately.
- Saving always writes the current format. A loaded old save is upgraded the next time it is saved.
- The game shows the same "another version" message only for formats newer than its own.

### 4. Store names for enums (optional)

Write the ware and building-kind lists by name once in the header and store indices into that header list,
instead of indices into `ALL`. Reordering or inserting entries then stops being a format change at all. It
costs a few hundred bytes per save. Do this together with the first `FORMAT` bump, not on its own.

## Not in scope

- Changes to the map generator. Saves store the map, so a different generator doesn't break them. It only
  changes which ruins `of_loaded` can rebuild.
- Save slot metadata. Key-value lines already tolerate missing and unknown keys.

## When to do it

Steps 1 and 2 are cheap and protect us now. Do step 3 (and 4) before the first change that has to raise
`FORMAT`. Until then, keep extending format 1 with optional sections.
