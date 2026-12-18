//! Every save fixture loads on every build and continues exactly as it did when it was committed (#16).
//!
//! The test reads every file in `tests/fixtures/`: `.rfworld` exports (exactly [`World::to_bytes`])
//! and `.sav` game save slots (see `support/mod.rs`). A new fixture is picked up without editing
//! this file. For each one it checks the counts as loaded, runs [`TICKS`] ticks and compares
//! [`World::checksum`] with the line for that file in `tests/fixtures/checksums.txt`:
//!
//! ```text
//! <file> tick=<as saved> flags=… roads=… buildings=… carriers=… workers=… after=<ticks run> checksum=<hex>
//! ```
//!
//! - **It doesn't load:** the save format changed in a way old saves can't read. Keep the old
//!   format readable (#16) rather than editing the fixture.
//! - **Counts differ:** the loader now reads the same bytes differently.
//! - **Checksum differs:** the simulation now plays the same world differently, so recorded
//!   replays would drift. If that is intended, replace the line with the one the message prints.
//! - **No line:** a new fixture; add the line the message prints.
//!
//! Each change of the save format (a new optional section, or a new [`sim::save::FORMAT`]) commits
//! one small fixture saved by that version, named `<what>-<commit>.rfworld` or `.sav`, and its line.

mod support;

use std::path::Path;

use sim::*;
use support::*;

/// Ticks run after loading each fixture before comparing checksums.
const TICKS: u64 = 300;
const CHECKSUMS: &str = "checksums.txt";

/// The counts of a fixture as loaded, the start of its line after the file name.
fn counts(world: &World) -> String {
    format!(
        "tick={} flags={} roads={} buildings={} carriers={} workers={}",
        world.tick,
        world.flags.len(),
        world.roads.len(),
        world.buildings.len(),
        world.carriers.len(),
        world.workers.len(),
    )
}

#[test]
fn every_fixture_loads_and_plays_on_to_its_checksum() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let text = std::fs::read_to_string(dir.join(CHECKSUMS))
        .unwrap_or_else(|e| panic!("can't read {CHECKSUMS}: {e}"));
    let mut lines: Vec<(&str, &str)> = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (name, rest) = line
            .split_once(' ')
            .unwrap_or_else(|| panic!("{CHECKSUMS}: no values after the name: {line}"));
        assert!(
            lines.iter().all(|(n, _)| *n != name),
            "{CHECKSUMS}: {name} is listed twice"
        );
        lines.push((name, rest.trim()));
    }

    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .into_string()
                .expect("fixture names are UTF-8")
        })
        .filter(|n| n != CHECKSUMS)
        .collect();
    names.sort();
    for name in &names {
        assert!(
            name.ends_with(".rfworld") || name.ends_with(".sav"),
            "tests/fixtures/{name}: fixtures are .rfworld exports or .sav save slots, and every one is loaded"
        );
    }
    for (name, _) in &lines {
        assert!(
            names.iter().any(|n| n == name),
            "{CHECKSUMS} lists {name}, which isn't in tests/fixtures/"
        );
    }

    let mut problems = Vec::new();
    for name in &names {
        let mut world = load_world(dir.join(name));
        // Saving and loading again keeps the state, whatever format the fixture was saved in.
        let again = World::from_bytes(&world.to_bytes())
            .unwrap_or_else(|e| panic!("{name} loads but doesn't reload: {e}"));
        assert_eq!(
            again.checksum(),
            world.checksum(),
            "{name}: saving and loading again changes the world"
        );

        let loaded = counts(&world);
        for _ in 0..TICKS {
            world.tick();
        }
        let actual = format!("{loaded} after={TICKS} checksum={:016x}", world.checksum());
        match lines.iter().find(|(n, _)| n == name) {
            None => problems.push(format!(
                "{name} has no line in {CHECKSUMS}; add:\n{name} {actual}"
            )),
            Some((_, expected)) if *expected != actual => {
                let why = if !expected.starts_with(&format!("{loaded} ")) {
                    "loads differently (the save format is read differently)"
                } else {
                    "plays on differently (the simulation changed; replays would drift)"
                };
                problems.push(format!(
                    "{name} {why}\nexpected: {name} {expected}\nactual:   {name} {actual}\nIf that is intended, replace its line in {CHECKSUMS} with the actual one."
                ));
            }
            Some(_) => {}
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n\n"));
}
