use sim::{NodeId, Object, RegionKind, Terrain, World};
use std::collections::{HashSet, VecDeque};

#[test]
fn region_names_are_deterministic_and_unique() {
    for seed in 0..32 {
        let world = World::new(seed);
        let regions = world.regions();
        assert_eq!(regions, World::new(seed).regions());
        let mut roots = HashSet::new();
        let mut names = HashSet::new();
        for r in regions.all() {
            assert!(
                !r.root.trim().is_empty() && roots.insert(&r.root),
                "seed {seed}: {:?}",
                r.root
            );
            assert!(
                r.name.contains(&r.root) && names.insert(&r.name),
                "seed {seed}: {:?}",
                r.name
            );
        }
        if [1, 7, 19, 31].contains(&seed) {
            println!(
                "Seed {seed}: {}",
                regions
                    .all()
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
}

#[test]
fn regions_partition_the_map_into_connected_places_with_geographic_anchors() {
    use RegionKind::*;

    for seed in 0..32 {
        let world = World::new(seed);
        let map = &world.map;
        let regions = world.regions();
        assert!((5..=7).contains(&regions.all().len()), "seed {seed}");
        let hq = world.buildings[world.hq as usize].node;
        assert_eq!(regions.get(regions.at(hq)).kind, Seat);
        assert_eq!(
            regions
                .get(regions.at(world.flags[world.hq_flag() as usize].node))
                .kind,
            Seat
        );
        let nodes = 0..map.len() as NodeId;
        let mut visited = HashSet::new();
        for r in regions.all() {
            assert_eq!(regions.at(r.anchor), r.id);
            match r.kind {
                Seat => assert_eq!(r.anchor, hq),
                Lakeshore => {
                    assert_eq!(map.terrain[r.anchor as usize], Terrain::Grass);
                    assert!(
                        map.neighbors(r.anchor)
                            .any(|n| map.terrain[n as usize] == Terrain::Water)
                    );
                }
                Highland => assert_eq!(map.terrain[r.anchor as usize], Terrain::Mountain),
                Woodland | Meadow => assert_eq!(map.terrain[r.anchor as usize], Terrain::Grass),
            }
            let mut queue = VecDeque::from([r.anchor]);
            visited.insert(r.anchor);
            while let Some(n) = queue.pop_front() {
                queue.extend(
                    map.neighbors(n)
                        .filter(|&m| regions.at(m) == r.id && visited.insert(m)),
                );
            }
            let area = nodes.clone().filter(|&n| regions.at(n) == r.id).count();
            assert!(area >= 20, "seed {seed}: {} only has {area} nodes", r.name);
        }
        assert_eq!(visited.len(), map.len(), "seed {seed}: region disconnected");
        for kind in [Lakeshore, Highland, Woodland, Meadow] {
            assert!(
                regions.all().iter().any(|r| r.kind == kind),
                "seed {seed}: no {kind:?}"
            );
        }
    }
}

#[test]
fn geography_survives_tree_changes_and_save_load_without_changing_simulation() {
    let mut world = World::new(7);
    // These are the sim checksum and v1 save body hash with the seven-node headquarters.
    let bytes = world.to_bytes();
    assert_eq!(world.checksum(), 12_656_410_553_934_198_433);
    assert_eq!(World::format_of(&bytes), Some(1));
    assert_eq!(&bytes[11..19], &0x1c66_1e5f_35d8_2f5e_u64.to_le_bytes());
    let regions = world.regions();
    assert_eq!(world.to_bytes(), bytes);
    for o in &mut world.map.object {
        if matches!(*o, Object::Tree { .. }) {
            *o = Object::None;
        }
    }
    assert_eq!(world.regions(), regions);
    assert_eq!(
        World::from_bytes(&world.to_bytes()).unwrap().regions(),
        regions
    );
}
