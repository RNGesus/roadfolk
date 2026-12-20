//! Digs at ruins (#17): finding ruins, staking a dig site, the three tiers and their bills, the
//! portals they open, and how all that saves.
use sim::save::LoadError;
use sim::*;

/// Every ruin of this seed can be reached by a road from the headquarters.
const SEED: u64 = 5;

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
    }
}

/// Ticks until `done`, at most `max`.
fn run_until(world: &mut World, max: u32, done: impl Fn(&World) -> bool) {
    for _ in 0..max {
        if done(world) {
            return;
        }
        world.tick();
    }
    assert!(done(world), "not done after {max} ticks");
}

/// Ruin centres, nearest the headquarters first.
fn ruin_nodes(world: &World) -> Vec<NodeId> {
    let hq = world.buildings[world.hq as usize].node;
    let mut nodes: Vec<NodeId> = world.ruins.all().iter().map(|r| r.node).collect();
    nodes.sort_by_key(|&n| (world.map.dist(n, hq), n));
    nodes
}

fn flag_node(world: &World, b: u32) -> NodeId {
    world.flags[world.buildings[b as usize].flag as usize].node
}

fn connect_site(world: &mut World, site: u32) {
    let road = Command::BuildRoad {
        from: world.flags[world.hq_flag() as usize].node,
        to: flag_node(world, site),
    };
    world.apply(road).unwrap();
    let path = world.roads.last().unwrap().path.clone();
    let mut last = 0;
    for (i, &n) in path.iter().enumerate().take(path.len() - 2) {
        if i >= last + 3 && world.can_place_flag(n) {
            world.apply(Command::PlaceFlag(n)).unwrap();
            last = i;
        }
    }
}

fn stake(world: &mut World, ruin: NodeId, connect: bool) -> u32 {
    let spot = world.dig_spot(ruin).expect("an attached dig site");
    let gate = world.building_gate(BuildingKind::DigSite, spot).unwrap();
    world
        .apply(Command::PlaceBuilding(BuildingKind::DigSite, spot))
        .unwrap();
    let site = world.dig_site(ruin).unwrap();
    assert_eq!(flag_node(world, site), gate);
    if connect {
        connect_site(world, site);
    }
    site
}

/// Every unit of `w` in the world that is not used up: in warehouses, on the move, or delivered
/// to a site still under construction. Only the dig consumes anything in these tests.
fn unspent(world: &World, w: Ware) -> u32 {
    let moving = world.goods.values().filter(|g| g.ware == w).count() as u32;
    let delivered: u32 = world
        .buildings
        .iter()
        .map(|b| match b.state {
            BuildState::Construction { delivered, .. } => delivered[w],
            BuildState::Active => 0,
        })
        .sum();
    world.stored()[w] + moving + delivered
}

fn unspent_all(world: &World) -> Stock {
    Stock(Ware::ALL.map(|w| unspent(world, w)))
}

fn spent(before: &Stock, world: &World) -> Stock {
    let now = unspent_all(world);
    Stock(Ware::ALL.map(|w| before[w] - now[w]))
}

fn active(site: u32) -> impl Fn(&World) -> bool {
    move |w: &World| w.buildings[site as usize].is_active()
}

#[test]
fn every_map_has_ruins_to_dig() {
    assert_eq!(World::new(SEED).ruins.all().len(), 5);
}

#[test]
fn ruins_are_found_once_and_only_where_they_stand() {
    let mut world = World::new(SEED);
    let ruin = world.ruins.all()[0].clone();
    let hq = world.buildings[world.hq as usize].node;
    assert_eq!(
        world.apply(Command::DiscoverRuin(hq)),
        Err("There is no ruin here")
    );
    let edge = *ruin.footprint.last().unwrap();
    assert_ne!(edge, ruin.node);
    world.apply(Command::DiscoverRuin(edge)).unwrap();
    world.apply(Command::DiscoverRuin(ruin.node)).unwrap();
    assert_eq!(
        world.found.iter().copied().collect::<Vec<_>>(),
        vec![ruin.node],
        "found once, by its centre"
    );
}

#[test]
fn dig_sites_go_beside_found_ruins_one_each() {
    let mut world = World::new(SEED);
    let [a, b, ..] = ruin_nodes(&world)[..] else {
        panic!()
    };
    let mut preview = world.clone();
    preview.apply(Command::DiscoverRuin(a)).unwrap();
    let spot = preview.dig_spot(a).unwrap();
    let refused = world.apply(Command::PlaceBuilding(BuildingKind::DigSite, spot));
    assert_eq!(
        refused,
        Err("Choose a found ruin without a dig"),
        "not before the ruin is found"
    );
    assert!(
        !BuildingKind::placeable().any(|k| k == BuildingKind::DigSite),
        "not in the build menu"
    );

    world.apply(Command::DiscoverRuin(a)).unwrap();
    let far = (0..world.map.len() as NodeId)
        .find(|&n| world.can_place(BuildingKind::Well, n) && world.map.dist(a, n) > 5)
        .unwrap();
    assert!(
        world
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, far))
            .is_err(),
        "not away from ruins"
    );
    world
        .apply(Command::PlaceBuilding(BuildingKind::DigSite, spot))
        .unwrap();
    let site = world.buildings.len() as u32 - 1;
    assert_eq!(
        world.buildings[site as usize].dig,
        Some(Dig { ruin: a, tier: 1 })
    );
    assert_eq!(world.dig_site(a), Some(site));
    assert_eq!(world.buildings[site as usize].cost(), DigTier::of(1).cost());
    assert_eq!(world.dig_spot(a), None);
    let second = world.map.neighbor(spot, E).unwrap();
    assert!(
        world
            .apply(Command::PlaceBuilding(BuildingKind::DigSite, second))
            .is_err(),
        "one site per ruin"
    );

    // Another found ruin takes its own site.
    world.apply(Command::DiscoverRuin(b)).unwrap();
    let other = world.dig_spot(b).unwrap();
    world
        .apply(Command::PlaceBuilding(BuildingKind::DigSite, other))
        .unwrap();
    assert_eq!(
        world.buildings.last().unwrap().dig,
        Some(Dig { ruin: b, tier: 1 })
    );

    assert_eq!(
        world.apply(Command::PostDig { site }),
        Err("The current dig isn't finished yet")
    );
    assert_eq!(
        world.apply(Command::PostDig { site: world.hq }),
        Err("Not a dig site")
    );
}

/// Tier t needs t ruins found and tier t - 1 done; each tier's bill arrives in full (bread, tools,
/// iron and coins as well as planks and stone) and nothing more is spent while it waits.
#[test]
fn tiers_unlock_with_ruins_found_and_take_exactly_their_bill() {
    let mut world = World::new(SEED);
    let ruins = ruin_nodes(&world);
    world.apply(Command::DiscoverRuin(ruins[0])).unwrap();
    assert_eq!(
        world.can_post_dig(ruins[0], 2),
        Err("Find more ruins to unlock the next dig")
    );
    let before = unspent_all(&world);
    let site = stake(&mut world, ruins[0], true);
    let network = (
        flag_node(&world, site),
        world.flags.len(),
        world.roads.len(),
    );
    assert!(world.portals().is_empty());
    run_until(&mut world, 20_000, active(site));
    assert_eq!(spent(&before, &world), DigTier::of(1).cost());
    let hq = world.buildings[world.hq as usize].node;
    assert_eq!(
        world.portals(),
        vec![Portal::Headquarters(hq), Portal::Ruin(ruins[0])]
    );
    // A dig site is staffed when a dig finishes; nobody walks in to it (#39).
    assert!(world.buildings[site as usize].staffed && world.recruit_for(site).is_none());

    // Tier 2 waits for a second ruin, at this ruin and at a newly found one alike.
    assert_eq!(
        world.apply(Command::PostDig { site }),
        Err("Find more ruins to unlock the next dig")
    );
    world.apply(Command::DiscoverRuin(ruins[1])).unwrap();
    assert_eq!(
        world.can_post_dig(ruins[1], 2),
        Err("The dig before this one isn't finished")
    );
    assert_eq!(world.can_post_dig(ruins[1], 1), Ok(()));
    let before = unspent_all(&world);
    world.apply(Command::PostDig { site }).unwrap();
    assert_eq!(world.buildings[site as usize].digs_done(), 1);
    assert_eq!(
        world.portals().len(),
        2,
        "the portal stays open while tier 2 is dug"
    );
    run_until(&mut world, 30_000, active(site));
    assert_eq!(spent(&before, &world), DigTier::of(2).cost());
    run(&mut world, 8);
    assert!(
        world.buildings[site as usize].staffed && world.recruits.is_empty(),
        "nobody walks in for a later dig"
    );

    // Tier 3 needs a third ruin. The headquarters gets the bread for it but has no iron or coins:
    // the site gets the rest of its bill and then waits without spending more.
    assert_eq!(
        world.apply(Command::PostDig { site }),
        Err("Find more ruins to unlock the next dig")
    );
    world.apply(Command::DiscoverRuin(ruins[2])).unwrap();
    let hq_b = world.hq as usize;
    world.buildings[hq_b].stock[Ware::Bread] += 3;
    let before = unspent_all(&world);
    world.apply(Command::PostDig { site }).unwrap();
    let bill = DigTier::of(3).cost();
    let mut without_metal = bill;
    without_metal[Ware::Iron] = 0;
    without_metal[Ware::Coin] = 0;
    let delivered = |w: &World| match w.buildings[site as usize].state {
        BuildState::Construction { delivered, .. } => delivered,
        BuildState::Active => panic!("finished without iron and coins"),
    };
    run_until(&mut world, 30_000, |w| delivered(w) == without_metal);
    let stalled = world.stored();
    run(&mut world, 5_000);
    assert_eq!(delivered(&world), without_metal);
    assert_eq!(
        world.stored(),
        stalled,
        "nothing more leaves the stores during the stall"
    );
    assert_eq!(
        spent(&before, &world),
        Stock::ZERO,
        "nothing is used up during the stall"
    );

    world.buildings[hq_b].stock[Ware::Iron] += 5;
    world.buildings[hq_b].stock[Ware::Coin] += 3;
    let before = Stock(Ware::ALL.map(|w| {
        before[w]
            + if w == Ware::Iron {
                5
            } else if w == Ware::Coin {
                3
            } else {
                0
            }
    }));
    run_until(&mut world, 30_000, active(site));
    assert_eq!(spent(&before, &world), bill);
    assert_eq!(world.stored()[Ware::Iron], 1);
    assert_eq!(world.stored()[Ware::Coin], 1);
    assert_eq!(world.buildings[site as usize].digs_done(), 3);
    assert_eq!(
        (
            flag_node(&world, site),
            world.flags.len(),
            world.roads.len()
        ),
        network
    );
    assert_eq!(
        world.apply(Command::PostDig { site }),
        Err("Every dig at this ruin is done")
    );
    assert_eq!(world.portals().len(), 2);
}

/// A site off the roads gets nothing and spends nothing; connected, it gets its bill and no more.
#[test]
fn a_site_off_the_roads_waits_without_spending() {
    let mut world = World::new(SEED);
    let ruin = ruin_nodes(&world)[0];
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    let before = unspent_all(&world);
    let stored = world.stored();
    let site = stake(&mut world, ruin, false);
    run(&mut world, 5_000);
    assert_eq!(world.stored(), stored);
    assert_eq!(
        world.buildings[site as usize].state,
        BuildState::Construction {
            delivered: Stock::ZERO,
            progress: 0
        }
    );

    connect_site(&mut world, site);
    run_until(&mut world, 20_000, active(site));
    run(&mut world, 2_000);
    assert_eq!(spent(&before, &world), DigTier::of(1).cost());
}

#[test]
fn shrine_deliveries_end_at_the_entrance() {
    let mut world = World::new(7);
    let ruin = world
        .ruins
        .all()
        .iter()
        .find(|r| r.kind == RuinKind::Shrine)
        .unwrap()
        .node;
    let (x, y) = world.map.xy(ruin);
    let entry = world.map.node(x, y + 2);
    assert!(!world.can_place_flag(entry));
    assert!(world.can_place_flag(world.map.node(x, y + 3)));
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    let site = stake(&mut world, ruin, false);
    assert_eq!(flag_node(&world, site), entry);
    connect_site(&mut world, site);
    let loaded = reload(&world);
    assert_eq!(loaded.ruins.at(entry).unwrap().node, ruin);
    assert_eq!(flag_node(&loaded, site), entry);
    assert!(loaded.connected_to_hq(loaded.buildings[site as usize].flag));
}

#[test]
fn an_existing_delivery_flag_and_road_are_shared() {
    let mut world = World::new(SEED);
    let ruin = ruin_nodes(&world)[0];
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    // The entrance itself is reserved until the dig starts. Connect its approach.
    let shrine = world.ruins.at(ruin).unwrap();
    let entry = shrine.shrine_entry(&world.map).unwrap();
    let gate = world.map.neighbor(entry, SE).unwrap();
    let hq = flag_node(&world, world.hq);
    world
        .apply(Command::BuildRoad { from: hq, to: gate })
        .unwrap();
    let flag = world.flag_at(gate).unwrap();
    let id = stake(&mut world, ruin, false);
    assert_eq!(world.buildings[id as usize].flag, flag);
    assert_eq!(world.flags[flag as usize].building, Some(id));
    assert_eq!((world.flags.len(), world.roads.len()), (2, 1));
    run_until(&mut world, 40_000, active(id));
}

#[test]
fn a_passing_road_supplies_the_ruin_without_a_spur() {
    let mut world = World::new(7);
    let ruin = world.map.node(36, 55);
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    let from = flag_node(&world, world.hq);
    let to = world.map.node(31, 54);
    world.apply(Command::BuildRoad { from, to }).unwrap();
    let road = world.roads[0].path.clone();
    let site = stake(&mut world, ruin, false);
    let gate = flag_node(&world, site);
    assert!(road.contains(&gate));
    assert_ne!(gate, to);
    assert_eq!(world.roads.len(), 2);
    let tiles: usize = world.roads.iter().map(|r| r.path.len()).sum();
    assert_eq!(tiles, road.len() + 1);
    assert!(world.connected_to_hq(world.buildings[site as usize].flag));
    assert_eq!(reload(&world).ruins, world.ruins);
}

#[test]
fn a_crowded_shoreline_needs_room_for_both_the_site_and_the_flag() {
    for (size, seed, x, y) in [
        (96, 12, 68, 69),
        (96, 13, 65, 67),
        (96, 34, 61, 73),
        (96, 35, 61, 73),
        (128, 0, 57, 123),
    ] {
        let mut world = World::with_size(seed, size);
        let ruin = world.map.node(x, y);
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        assert_eq!(world.dig_spot(ruin), None);
        // Simulate woodcutters opening the shoreline. Water and the arch stay off limits.
        for n in world.nodes_within(ruin, 3) {
            let object = &mut world.map.object[n as usize];
            if matches!(object, Object::Tree { .. }) {
                *object = Object::None;
            }
        }
        let site = stake(&mut world, ruin, false);
        let arch = world.ruins.at(ruin).unwrap().arch;
        assert_ne!(Some(world.buildings[site as usize].node), arch);
        assert_ne!(Some(flag_node(&world, site)), arch);
        assert_eq!(reload(&world).ruins, world.ruins);
    }
}

#[test]
fn the_predicted_road_reaches_each_ruin_without_crossing_the_dig() {
    let initial = World::new(7);
    for ruin in ruin_nodes(&initial) {
        let mut world = initial.clone();
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
        let hq = flag_node(&world, world.hq);
        let spot = world.dig_spot(ruin).unwrap();
        let predicted = pods::link(&world, Some(BuildingKind::DigSite), spot, &[hq]).unwrap();
        let id = stake(&mut world, ruin, false);
        let gate = flag_node(&world, id);
        world
            .apply(Command::BuildRoad { from: gate, to: hq })
            .unwrap();
        let path = &world.roads[0].path;
        assert_eq!(predicted, (path.len() as u32 - 1, hq));
        for &n in path {
            assert_ne!(n, spot);
            assert!(n == gate || !world.ruins.blocks_road(n));
        }
    }
}

#[test]
fn attached_digs_keep_their_ruins_and_portal_arches_on_reload() {
    for seed in 0..=20 {
        let mut world = World::new(seed);
        let original = world.ruins.clone();
        for ruin in ruin_nodes(&world) {
            world.apply(Command::DiscoverRuin(ruin)).unwrap();
            let id = stake(&mut world, ruin, false);
            let site = world.buildings[id as usize].node;
            let landmark = world.ruins.at(ruin).unwrap();
            let inside = matches!(landmark.kind, RuinKind::Shrine | RuinKind::StoneRing);
            assert_eq!(landmark.footprint.contains(&site), inside);
            assert_ne!(world.map.terrain[site as usize], Terrain::Water);
            assert_ne!(site, ruin);
            assert_ne!(Some(site), landmark.arch);
            assert_ne!(Some(flag_node(&world, id)), landmark.arch);
        }
        let loaded = reload(&world);
        assert_eq!(loaded.ruins, original);
        assert_eq!(loaded.flags.len(), loaded.ruins.all().len() + 1);
    }
}

/// A dig in a working settlement, by the same commands at the same ticks.
fn script(seed: u64) -> World {
    let mut world = World::new(seed);
    let ruins = ruin_nodes(&world);
    world.apply(Command::DiscoverRuin(ruins[0])).unwrap();
    world.apply(Command::DiscoverRuin(ruins[1])).unwrap();
    let site = stake(&mut world, ruins[0], true);
    scenario::build_demo_economy(&mut world);
    run(&mut world, 6_000);
    world.apply(Command::PostDig { site }).unwrap();
    run(&mut world, 1_000);
    world
}

#[test]
fn the_same_commands_give_the_same_checksum() {
    let (a, b) = (script(SEED), script(SEED));
    assert_eq!(a.checksum(), b.checksum());
    assert_eq!(a.to_bytes(), b.to_bytes());
    assert!(!a.portals().is_empty(), "the script finishes tier 1");
    assert_eq!(
        a.buildings[a.dig_site(ruin_nodes(&a)[0]).unwrap() as usize]
            .dig
            .unwrap()
            .tier,
        2
    );

    // Finding ruins alone changes the checksum.
    let mut plain = World::new(SEED);
    let mut found = plain.clone();
    found
        .apply(Command::DiscoverRuin(ruin_nodes(&found)[3]))
        .unwrap();
    assert_ne!(plain.checksum(), found.checksum());
    run(&mut plain, 100);
    run(&mut found, 100);
    assert_ne!(plain.checksum(), found.checksum());
}

fn reload(world: &World) -> World {
    let bytes = world.to_bytes();
    let loaded = World::from_bytes(&bytes).expect("loads");
    assert_eq!(
        loaded.to_bytes(),
        bytes,
        "loading and saving again gives the same bytes"
    );
    assert_eq!(loaded.checksum(), world.checksum());
    assert_eq!(loaded.found, world.found);
    let digs = |w: &World| {
        w.buildings
            .iter()
            .map(|b| (b.dig, b.state))
            .collect::<Vec<_>>()
    };
    assert_eq!(digs(&loaded), digs(world));
    assert_eq!(loaded.portals(), world.portals());
    assert_eq!(loaded.stored(), world.stored());
    loaded
}

#[test]
fn digs_save_mid_dig_and_after_the_portal_opens() {
    let mut world = World::new(SEED);
    let ruins = ruin_nodes(&world);
    world.apply(Command::DiscoverRuin(ruins[0])).unwrap();
    world.apply(Command::DiscoverRuin(ruins[1])).unwrap();
    let before = unspent_all(&world);
    let site = stake(&mut world, ruins[0], true);

    // Mid-dig: part of the bill delivered.
    let some = |w: &World| match w.buildings[site as usize].state {
        BuildState::Construction { delivered, .. } => delivered.total() >= 3,
        BuildState::Active => false,
    };
    run_until(&mut world, 20_000, some);
    let mut loaded = reload(&world);
    run(&mut world, 1_500);
    run(&mut loaded, 1_500);
    assert_eq!(
        loaded.to_bytes(),
        world.to_bytes(),
        "the loaded dig goes on like the saved one"
    );
    run_until(&mut loaded, 20_000, active(site));
    assert_eq!(spent(&before, &loaded), DigTier::of(1).cost());

    // Finished: the portals reload once each, and posting tier 2 adds none.
    let mut world = reload(&loaded);
    assert_eq!(world.portals().len(), 2);
    world.apply(Command::PostDig { site }).unwrap();
    let world = reload(&world);
    assert_eq!(world.portals().len(), 2);
    let mut portals = world.portals();
    portals.dedup();
    assert_eq!(portals.len(), 2);
}

#[test]
fn found_ruins_and_digs_of_vanished_ruins_are_dropped_on_load() {
    let mut world = World::new(SEED);
    let ruin = ruin_nodes(&world)[0];
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    let site = stake(&mut world, ruin, true);
    run_until(&mut world, 20_000, active(site));
    assert_eq!(world.portals().len(), 2);

    // As if the generator no longer put a ruin there.
    let gone = world.buildings[world.hq as usize].node;
    world.found = [gone].into();
    world.buildings[site as usize].dig = Some(Dig {
        ruin: gone,
        tier: 1,
    });
    let loaded = World::from_bytes(&world.to_bytes()).expect("loads");
    assert!(loaded.found.is_empty());
    assert_eq!(loaded.buildings[site as usize].dig, None);
    assert_eq!(
        loaded.buildings[site as usize].kind,
        BuildingKind::DigSite,
        "the site itself stays"
    );
    assert!(loaded.portals().is_empty());
}

#[test]
fn a_dig_on_anything_but_a_dig_site_is_refused() {
    let mut world = World::new(SEED);
    let ruin = ruin_nodes(&world)[0];
    world.apply(Command::DiscoverRuin(ruin)).unwrap();
    let hq = world.hq as usize;
    world.buildings[hq].dig = Some(Dig { ruin, tier: 1 });
    assert_eq!(
        World::from_bytes(&world.to_bytes()).err(),
        Some(LoadError::Corrupt("dig site"))
    );
}

#[test]
fn saves_from_before_digs_load_with_nothing_found() {
    let bytes = include_bytes!("fixtures/jammed-flags-f240d52.rfworld");
    let world = World::from_bytes(bytes).expect("an old save loads");
    assert!(world.found.is_empty());
    assert!(world.buildings.iter().all(|b| b.dig.is_none()));
    assert!(world.portals().is_empty());

    let fresh = World::new(SEED);
    let found = {
        let mut w = fresh.clone();
        w.apply(Command::DiscoverRuin(ruin_nodes(&w)[0])).unwrap();
        w
    };
    assert!(
        found.to_bytes().len() > fresh.to_bytes().len(),
        "found ruins are stored"
    );
    assert_eq!(reload(&found).found.len(), 1);
}

/// A world where the first `count` ruins each have a finished first dig, so the headquarters and
/// those ruins have open portals.
fn world_with_open_portals(count: usize) -> World {
    let mut world = World::new(SEED);
    let ruins = ruin_nodes(&world);
    let chosen: Vec<NodeId> = ruins.into_iter().take(count).collect();
    for &ruin in &chosen {
        world.apply(Command::DiscoverRuin(ruin)).unwrap();
    }
    let mut sites = Vec::new();
    for &ruin in &chosen {
        sites.push(stake(&mut world, ruin, true));
    }
    for site in sites {
        run_until(&mut world, 20_000, active(site));
    }
    assert_eq!(world.portals().len(), count + 1);
    world
}

#[test]
fn travel_needs_two_different_open_portals() {
    // Before any first dig is finished there are no open portals at all.
    let mut fresh = World::new(SEED);
    let hq_node = fresh.buildings[fresh.hq as usize].node;
    let hq = Portal::Headquarters(hq_node);
    let ruin_portal = Portal::Ruin(ruin_nodes(&fresh)[0]);
    let before = fresh.to_bytes();
    let checksum = fresh.checksum();
    assert!(fresh.portals().is_empty());
    for (from, to) in [(hq, ruin_portal), (ruin_portal, hq), (hq, hq)] {
        assert_eq!(
            fresh.apply(Command::Travel { from, to }),
            Err("Choose two different open portals")
        );
        assert_eq!(fresh.to_bytes(), before);
        assert_eq!(fresh.checksum(), checksum);
        assert_eq!(fresh.portal_cooldown, 0);
        assert_eq!(fresh.tick, 0);
    }

    let mut world = world_with_open_portals(2);
    let portals = world.portals();
    assert_eq!(portals.len(), 3, "the headquarters and two ruins are open");
    let closed = Portal::Ruin(ruin_nodes(&world)[2]);
    let wrong_hq = Portal::Headquarters(hq_node + 1);
    let refused = [
        (portals[0], portals[0]),
        (portals[1], portals[1]),
        (portals[2], portals[2]),
        (portals[0], closed),
        (closed, portals[0]),
        (portals[1], closed),
        (closed, portals[2]),
        (portals[0], wrong_hq),
        (wrong_hq, portals[2]),
    ];
    let before = world.to_bytes();
    let checksum = world.checksum();
    let unspent_before = unspent_all(&world);
    let tick = world.tick;
    for (from, to) in refused {
        assert_eq!(
            world.apply(Command::Travel { from, to }),
            Err("Choose two different open portals"),
            "{from:?} -> {to:?}"
        );
        assert_eq!(world.portal_cooldown, 0);
        assert_eq!(world.tick, tick);
        assert_eq!(unspent_all(&world), unspent_before);
        assert_eq!(world.to_bytes(), before, "a refused trip changes nothing");
        assert_eq!(world.checksum(), checksum);
    }
}

#[test]
fn a_trip_is_free_and_starts_one_shared_cooldown() {
    let world = world_with_open_portals(2);
    let portals = world.portals();
    assert_eq!(portals.len(), 3);

    // Every pair of distinct open portals works from rest; the same portal never does.
    for &from in &portals {
        for &to in &portals {
            let mut trial = world.clone();
            let result = trial.apply(Command::Travel { from, to });
            if from == to {
                assert_eq!(result, Err("Choose two different open portals"));
                assert_eq!(trial.to_bytes(), world.to_bytes());
            } else {
                assert_eq!(result, Ok(()), "{from:?} -> {to:?}");
                assert_eq!(trial.portal_cooldown, PORTAL_COOLDOWN);
            }
        }
    }

    let mut world = world;
    let (from, to) = (portals[0], portals[1]);
    let mut only_cooldown = world.clone();
    let unspent_before = unspent_all(&world);
    let stored_before = world.stored();
    let checksum_before = world.checksum();
    let tick_before = world.tick;
    world.apply(Command::Travel { from, to }).unwrap();
    only_cooldown.portal_cooldown = PORTAL_COOLDOWN;
    assert_eq!(PORTAL_COOLDOWN, 600);
    assert_eq!(world.portal_cooldown, 600);
    assert_eq!(world.tick, tick_before, "a trip happens between ticks");
    assert_eq!(
        world.to_bytes(),
        only_cooldown.to_bytes(),
        "a trip changes only the cooldown"
    );
    assert_eq!(world.checksum(), only_cooldown.checksum());
    assert_ne!(
        world.checksum(),
        checksum_before,
        "the cooldown is part of the checksum"
    );
    assert_eq!(unspent_all(&world), unspent_before, "a trip costs nothing");
    assert_eq!(world.stored(), stored_before);
    assert_eq!(spent(&unspent_before, &world), Stock::ZERO);

    // One cooldown is shared by all portals, not per pair or endpoint.
    let after_trip = world.to_bytes();
    let checksum_after = world.checksum();
    for (a, b) in [
        (portals[0], portals[2]),
        (portals[1], portals[2]),
        (portals[2], portals[0]),
        (from, to),
    ] {
        assert_eq!(
            world.apply(Command::Travel { from: a, to: b }),
            Err("The portals are recharging")
        );
        assert_eq!(
            world.to_bytes(),
            after_trip,
            "a trip during cooldown changes nothing"
        );
        assert_eq!(world.checksum(), checksum_after);
        assert_eq!(world.portal_cooldown, PORTAL_COOLDOWN);
    }
}

#[test]
fn portal_cooldown_saves_loads_expires_exactly_and_continues_equivalently() {
    let base = world_with_open_portals(1);
    let portals = base.portals();
    assert_eq!(portals.len(), 2);
    let (from, to) = (portals[0], portals[1]);

    let mut world = base.clone();
    world.apply(Command::Travel { from, to }).unwrap();
    run(&mut world, 123);
    let remaining = PORTAL_COOLDOWN - 123;
    assert_eq!(world.portal_cooldown, remaining);

    let mut loaded = reload(&world);
    assert_eq!(
        loaded.portal_cooldown, remaining,
        "the cooldown is saved mid-recharge"
    );
    assert_eq!(loaded.checksum(), world.checksum());

    // Both keep cooling down in step and are still blocked on the last cooling tick.
    run(&mut world, remaining - 1);
    run(&mut loaded, remaining - 1);
    assert_eq!(world.portal_cooldown, 1);
    assert_eq!(loaded.portal_cooldown, 1);
    assert_eq!(loaded.to_bytes(), world.to_bytes());
    let frozen = world.to_bytes();
    assert_eq!(
        loaded.apply(Command::Travel { from, to }),
        Err("The portals are recharging")
    );
    assert_eq!(loaded.to_bytes(), frozen, "a refused trip changes nothing");
    assert_eq!(loaded.checksum(), world.checksum());

    // Exactly one tick later the shared cooldown is over.
    run(&mut world, 1);
    run(&mut loaded, 1);
    assert_eq!(world.portal_cooldown, 0);
    assert_eq!(loaded.portal_cooldown, 0);
    assert_eq!(loaded.tick, base.tick + u64::from(PORTAL_COOLDOWN));
    assert_eq!(loaded.to_bytes(), world.to_bytes());

    // A trip that is over leaves the simulation exactly where never travelling would.
    let mut control = base;
    run(&mut control, PORTAL_COOLDOWN);
    assert_eq!(control.portal_cooldown, 0);
    assert_eq!(
        control.to_bytes(),
        loaded.to_bytes(),
        "after expiry the trip leaves no trace"
    );
    assert_eq!(control.checksum(), loaded.checksum());
    assert_eq!(control.portals(), loaded.portals());

    // And travelling is possible again at that very tick.
    let mut again = loaded;
    again.apply(Command::Travel { from, to }).unwrap();
    assert_eq!(again.portal_cooldown, PORTAL_COOLDOWN);
}
