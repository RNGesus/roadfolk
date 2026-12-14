use sim::save::{LoadError, FORMAT};
use sim::*;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

/// A busy world: the demo economy a few minutes in (carriers on the way, goods on flags, workers out).
fn busy(seed: u64) -> World {
    let mut world = World::new(seed);
    scenario::build_demo_economy(&mut world);
    run(&mut world, 20 * 60 * 4 + 7);
    world
}

#[test]
fn a_loaded_world_continues_exactly_like_the_saved_one() {
    for seed in [3, 42] {
        let mut original = busy(seed);
        let bytes = original.to_bytes();
        let mut loaded = World::from_bytes(&bytes).expect("loads");
        assert_eq!(loaded.to_bytes(), bytes, "seed {seed}: loading and saving again gives the same bytes");
        assert_eq!(loaded.checksum(), original.checksum());
        assert_eq!(loaded.seed, seed);

        // Player input after loading behaves the same too.
        for w in [&mut original, &mut loaded] {
            let _ = scenario::auto_place(w, BuildingKind::Storehouse);
        }
        run(&mut original, 3_000);
        run(&mut loaded, 3_000);
        assert_eq!(loaded.to_bytes(), original.to_bytes(), "seed {seed}: same state 3000 ticks later");
    }
}

#[test]
fn a_fresh_world_round_trips() {
    let world = World::new(7);
    let loaded = World::from_bytes(&world.to_bytes()).unwrap();
    assert_eq!(loaded.checksum(), world.checksum());
    assert_eq!(loaded.map.terrain, world.map.terrain);
    assert_eq!(loaded.map.height, world.map.height);
}

#[test]
fn keep_all_round_trips_in_the_existing_stock_targets() {
    let mut world = World::new(7);
    let original = world.to_bytes();
    world.apply(Command::KeepAll { ware: Ware::Bread, on: true }).unwrap();
    let mut loaded = World::from_bytes(&world.to_bytes()).unwrap();
    for ware in Ware::ALL {
        assert_eq!(loaded.keeps_all(ware), matches!(ware, Ware::Log | Ware::Plank | Ware::Stone | Ware::Bread));
    }
    loaded.apply(Command::KeepAll { ware: Ware::Bread, on: false }).unwrap();
    assert_eq!(loaded.to_bytes(), original);
}

#[test]
fn damaged_or_foreign_data_is_refused() {
    let bytes = busy(5).to_bytes();
    assert_eq!(World::from_bytes(b"hello").err(), Some(LoadError::NotASave));
    assert_eq!(World::from_bytes(&[]).err(), Some(LoadError::NotASave));

    let mut other = bytes.clone();
    other[7..11].copy_from_slice(&(FORMAT + 1).to_le_bytes());
    assert_eq!(World::from_bytes(&other).err(), Some(LoadError::Version(FORMAT + 1)));

    let mut flipped = bytes.clone();
    let mid = bytes.len() / 2;
    flipped[mid] ^= 0x10;
    assert!(matches!(World::from_bytes(&flipped), Err(LoadError::Corrupt(_))));

    for cut in [20, bytes.len() / 3, bytes.len() - 1] {
        assert!(World::from_bytes(&bytes[..cut]).is_err(), "cut at {cut}");
    }
}

#[test]
fn saves_are_compact() {
    let bytes = busy(42).to_bytes();
    assert!(bytes.len() < 64 * 1024, "{} bytes", bytes.len());
}
