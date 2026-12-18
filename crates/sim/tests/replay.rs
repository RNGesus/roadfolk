//! Replay a world exported from a live game (`tools/export-save.mjs`, see docs/live-steering.md):
//!
//! ```sh
//! ROADFOLK_SAVE=target/steer/final.rfworld ROADFOLK_TICKS=2400 \
//!     cargo test -p sim --test replay -- --ignored --nocapture
//! ```
//!
//! `ROADFOLK_SAVE` is relative to the repo root (or absolute). `ROADFOLK_TICKS` defaults to 1200
//! (one game minute). The test prints the world as loaded and after the ticks: counts, every flag
//! and every consumer's input buffers. Copy it into a new test to assert on a reproduced problem.

mod support;

use std::path::PathBuf;

use sim::*;
use support::*;

const FIXTURE: &str = "tests/fixtures/jammed-flags-f240d52.rfworld";

#[test]
#[ignore = "needs ROADFOLK_SAVE=path; run with --ignored --nocapture"]
fn replay_an_exported_world() {
    let given = std::env::var_os("ROADFOLK_SAVE")
        .expect("set ROADFOLK_SAVE to a .rfworld file or a save slot");
    let ticks: u64 = std::env::var("ROADFOLK_TICKS").map_or(1200, |t| {
        t.parse().expect("ROADFOLK_TICKS is a number of ticks")
    });
    // Cargo runs tests in the crate directory; resolve relative paths from the repo root.
    let mut world = load_world(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(&given),
    );
    println!(
        "{}",
        report(&world, &format!("loaded {}", given.to_string_lossy()))
    );
    for _ in 0..ticks {
        world.tick();
    }
    println!("{}", report(&world, &format!("after {ticks} more ticks")));
}

#[test]
fn the_loader_reads_exports_and_save_slots() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let world = load_world(&path);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(
        world.to_bytes(),
        bytes,
        "a .rfworld file is exactly World::to_bytes"
    );
    assert_eq!((world.tick, world.seed), (12_000, 7));

    // A game save slot wraps the same bytes after its metadata lines.
    let mut slot = b"RFSAVE1\nname=Jam\ntick=12000\ncompleted=1,2\n\0".to_vec();
    slot.extend_from_slice(&bytes);
    assert_eq!(
        world_from_bytes(&slot).unwrap().checksum(),
        world.checksum()
    );

    assert!(
        world_from_bytes(b"RFSAVE1\nno world")
            .err()
            .unwrap()
            .contains("without a world")
    );
    assert!(world_from_bytes(b"nonsense").is_err());
    let mut damaged = bytes.clone();
    *damaged.last_mut().unwrap() ^= 1;
    assert!(
        world_from_bytes(&damaged)
            .err()
            .unwrap()
            .contains("damaged")
    );
}

#[test]
fn the_report_lists_every_flag_and_consumer() {
    let world = load_world(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE));
    let flags = flags_report(&world);
    assert_eq!(flags.lines().count(), world.flags.len());
    assert!(
        flags.contains(&format!("8/{FLAG_CAPACITY} goods")),
        "the jammed flags show as full:\n{flags}"
    );
    let consumers = consumers_report(&world);
    let expected = world
        .buildings
        .iter()
        .filter(|b| b.is_active() && !b.kind.inputs().is_empty())
        .count();
    assert_eq!(consumers.lines().count(), expected);
    assert!(
        consumers.contains("Bakery #") && consumers.contains("Flour "),
        "{consumers}"
    );
    assert!(report(&world, "x").starts_with("== x: tick 12000, seed 7: "));
}
