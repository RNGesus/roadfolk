use sim::scenario::{self, Scenario};
use sim::*;

fn run_observed(world: &mut World, metrics: &mut TransportMetrics, ticks: u32) {
    for _ in 0..ticks {
        world.tick();
        metrics.observe(world);
    }
}

#[test]
fn transport_metrics_do_not_affect_world_checksum() {
    let mut plain = World::new(7);
    scenario::build_scenario(&mut plain, Scenario::Bottleneck);
    for _ in 0..TICKS_PER_SECOND * 180 {
        plain.tick();
    }

    let mut observed = World::new(7);
    scenario::build_scenario(&mut observed, Scenario::Bottleneck);
    let mut metrics = TransportMetrics::new(&observed);
    run_observed(&mut observed, &mut metrics, TICKS_PER_SECOND * 180);

    assert_eq!(plain.checksum(), observed.checksum());
    assert!(metrics.summary(&observed).completed_deliveries > 0);
}

#[test]
fn disconnected_demo_reports_route_disconnected_until_linked() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        let built = scenario::build_scenario(&mut world, Scenario::Disconnected);
        assert!(
            built.len() >= 5,
            "seed {seed}: expected starter village + disconnected site"
        );

        let disconnected: Vec<u32> = built
            .iter()
            .copied()
            .filter(|&b| !world.connected_to_hq(world.buildings[b as usize].flag))
            .collect();
        assert_eq!(
            disconnected.len(),
            1,
            "seed {seed}: exactly one disconnected site"
        );
        let stalled = disconnected[0] as usize;

        let mut metrics = TransportMetrics::new(&world);
        run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 180);

        let diags = metrics.diagnose_building(&world, stalled);
        assert!(
            !diags.is_empty(),
            "seed {seed}: disconnected site should report missing wares"
        );
        assert!(
            diags
                .iter()
                .all(|d| d.issue == SupplyIssue::RouteDisconnected),
            "seed {seed}: disconnected site should classify every missing ware as RouteDisconnected: {diags:?}"
        );
        assert_eq!(
            metrics.summary(&world).disconnected_sites,
            1,
            "seed {seed}: summary counts 1 disconnected site"
        );

        // All connected starter sites should finish normally.
        for &id in &built {
            if id as usize != stalled {
                assert!(
                    world.buildings[id as usize].is_active(),
                    "seed {seed}: connected site {id} finished"
                );
            }
        }

        // Laying the single missing road unblocks the site and lets it finish.
        let flag = world.buildings[stalled].flag;
        assert!(
            scenario::connect_flag(&mut world, flag),
            "seed {seed}: disconnected site is reachable"
        );
        run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 180);
        assert!(
            world.buildings[stalled].is_active(),
            "seed {seed}: site finishes once connected"
        );
        assert_eq!(
            metrics.summary(&world).disconnected_sites,
            0,
            "seed {seed}: no disconnected sites remain"
        );
    }
}

#[test]
fn long_road_demo_drives_high_transit_and_improves_when_split() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        let built = scenario::build_scenario(&mut world, Scenario::LongRoad);
        assert!(
            built.len() >= 5,
            "seed {seed}: expected distant cluster of >= 5 buildings, got {}",
            built.len()
        );

        let hq_flag = world.hq_flag();
        assert_eq!(
            world.flags[hq_flag as usize].roads.len(),
            1,
            "seed {seed}: HQ must feed the distant cluster through one spine road"
        );
        let spine_id = world.flags[hq_flag as usize].roads[0];
        let spine_steps = world.roads[spine_id as usize].path.len() - 1;
        assert!(
            spine_steps >= 10,
            "seed {seed}: spine should be >= 10 steps, got {spine_steps}"
        );

        for &b in &built {
            assert!(
                world.connected_to_hq(world.buildings[b as usize].flag),
                "seed {seed}: site {b} connected"
            );
        }

        // Compare against an identical world where we split the long spine into 3-4 step segments first.
        let mut split_world = World::new(seed);
        scenario::build_scenario(&mut split_world, Scenario::LongRoad);
        let spine_path = split_world.roads[spine_id as usize].path.clone();
        let segments = spine_steps.div_ceil(scenario::DEMO_SEGMENT);
        let mut placed_splits = 0usize;
        for k in 1..segments {
            let base = (k * spine_steps / segments) as isize;
            let placed = [0isize, -1, 1, -2, 2].into_iter().any(|delta| {
                let idx = base + delta;
                idx > 1
                    && (idx as usize) + 2 < spine_path.len()
                    && split_world
                        .apply(Command::PlaceFlag(spine_path[idx as usize]))
                        .is_ok()
            });
            assert!(
                placed,
                "seed {seed}: split {k}/{segments} along long spine must succeed"
            );
            placed_splits += 1;
        }
        assert_eq!(
            split_world.roads.len(),
            world.roads.len() + placed_splits,
            "seed {seed}: every spine split should create a new road segment"
        );

        let mut unsplit_metrics = TransportMetrics::new(&world);
        run_observed(&mut world, &mut unsplit_metrics, TICKS_PER_SECOND * 240);

        let mut split_metrics = TransportMetrics::new(&split_world);
        run_observed(&mut split_world, &mut split_metrics, TICKS_PER_SECOND * 240);

        let unsplit = unsplit_metrics.summary(&world);
        let split = split_metrics.summary(&split_world);

        assert!(
            unsplit.max_transit_secs >= 25.0,
            "seed {seed}: long unsplit road should cause >= 25s max transit, got {:.1}s",
            unsplit.max_transit_secs
        );
        assert!(
            unsplit.max_flag_dwell_secs >= 20.0,
            "seed {seed}: long unsplit road should cause >= 20s flag dwell, got {:.1}s",
            unsplit.max_flag_dwell_secs
        );
        assert!(
            unsplit.avg_delay_ratio >= metrics::DELAY_RATIO_CONGESTED,
            "seed {seed}: long unsplit road delay ratio should be congested (>={:.1}x), got {:.2}x",
            metrics::DELAY_RATIO_CONGESTED,
            unsplit.avg_delay_ratio
        );
        assert!(
            split.avg_transit_secs < unsplit.avg_transit_secs,
            "seed {seed}: splitting the spine should cut avg transit ({:.1}s split vs {:.1}s unsplit)",
            split.avg_transit_secs,
            unsplit.avg_transit_secs
        );
    }
}

#[test]
fn bottleneck_demo_saturates_flag_and_diagnoses_delayed_sites() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        let built = scenario::build_scenario(&mut world, Scenario::Bottleneck);
        assert!(
            built.len() >= 10,
            "seed {seed}: expected >= 10 bottleneck buildings, got {}",
            built.len()
        );

        let hq_flag = world.hq_flag();
        assert_eq!(
            world.flags[hq_flag as usize].roads.len(),
            1,
            "seed {seed}: all HQ traffic must funnel through one spine road"
        );
        for &b in &built {
            assert!(
                world.connected_to_hq(world.buildings[b as usize].flag),
                "seed {seed}: site {b} connected"
            );
        }

        let mut metrics = TransportMetrics::new(&world);
        let mut saw_delayed_diag = false;
        // Sample periodically while traffic builds up and jams the funnel.
        for _ in 0..8 {
            run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 30);
            if metrics.summary(&world).delayed_sites > 0 {
                saw_delayed_diag = true;
            }
        }

        let s = metrics.summary(&world);
        assert_eq!(
            s.max_flag_occupancy, FLAG_CAPACITY,
            "seed {seed}: bottleneck should fill a flag to {FLAG_CAPACITY}/{FLAG_CAPACITY}"
        );
        assert!(
            s.max_road_load >= DONKEY_LOAD,
            "seed {seed}: bottleneck spine should exceed DONKEY_LOAD ({DONKEY_LOAD}), got {}",
            s.max_road_load
        );
        assert!(
            s.max_flag_dwell_secs >= 25.0,
            "seed {seed}: bottleneck should cause >= 25s flag dwell, got {:.1}s",
            s.max_flag_dwell_secs
        );
        assert!(
            s.blocked_carrier_secs > 0.0,
            "seed {seed}: full funnel flag should block carriers"
        );
        assert!(
            saw_delayed_diag,
            "seed {seed}: Works Office diagnostics should detect at least one delayed site"
        );
    }
}

#[test]
fn shortage_demo_reports_stock_unavailable_on_connected_sites() {
    for seed in [1, 7, 42, 99] {
        let mut world = World::new(seed);
        let built = scenario::build_scenario(&mut world, Scenario::Shortage);
        assert!(
            built.len() >= 14,
            "seed {seed}: expected >= 14 buildings, got {}",
            built.len()
        );

        for &b in &built {
            assert!(
                world.connected_to_hq(world.buildings[b as usize].flag),
                "seed {seed}: site {b} connected"
            );
        }

        let mut metrics = TransportMetrics::new(&world);
        run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 240);

        assert_eq!(
            world.stored()[Ware::Stone],
            0,
            "seed {seed}: HQ stone stock should be exhausted"
        );
        let starved_sites: Vec<u32> = built
            .iter()
            .copied()
            .filter(|&b| {
                !world.buildings[b as usize].is_active()
                    && metrics
                        .diagnose_building(&world, b as usize)
                        .iter()
                        .any(|d| d.ware == Ware::Stone && d.issue == SupplyIssue::StockUnavailable)
            })
            .collect();
        assert!(
            !starved_sites.is_empty(),
            "seed {seed}: at least one connected site must diagnose Stone as StockUnavailable"
        );
        // Any unfinished Storehouse must also be included in diagnostics and settlement_issues.
        let unfinished_storehouses: Vec<u32> = built
            .iter()
            .copied()
            .filter(|&b| {
                world.buildings[b as usize].kind == BuildingKind::Storehouse
                    && !world.buildings[b as usize].is_active()
            })
            .collect();
        let issues = metrics.settlement_issues(&world);
        for sh in unfinished_storehouses {
            assert!(
                !metrics.diagnose_building(&world, sh as usize).is_empty(),
                "seed {seed}: under-construction Storehouse {sh} must not be skipped by diagnostics"
            );
            assert!(
                issues.iter().any(|i| matches!(i.kind, IssueKind::StockShortage { building, .. } if building == sh)),
                "seed {seed}: under-construction Storehouse {sh} must appear in settlement_issues"
            );
        }
        assert_eq!(
            metrics.summary(&world).disconnected_sites,
            0,
            "seed {seed}: no sites are disconnected"
        );
    }
}

#[test]
fn long_road_spine_is_splittable_across_many_seeds() {
    for seed in 0..30 {
        let mut world = World::new(seed);
        scenario::build_scenario(&mut world, Scenario::LongRoad);
        let hq_flag = world.hq_flag();
        let spine_id = world.flags[hq_flag as usize].roads[0];
        let spine_path = world.roads[spine_id as usize].path.clone();
        let spine_steps = spine_path.len() - 1;
        let segments = spine_steps.div_ceil(scenario::DEMO_SEGMENT);
        for k in 1..segments {
            let base = (k * spine_steps / segments) as isize;
            let placed = [0isize, -1, 1, -2, 2].into_iter().any(|delta| {
                let idx = base + delta;
                idx > 1
                    && (idx as usize) + 2 < spine_path.len()
                    && world
                        .apply(Command::PlaceFlag(spine_path[idx as usize]))
                        .is_ok()
            });
            assert!(
                placed,
                "seed {seed}: failed to place split {k}/{segments} along spine of {spine_steps} steps"
            );
        }
    }
}

#[test]
fn under_construction_storehouse_diagnosed_then_cleared_when_active() {
    let mut world = World::new(7);
    let hq = world.buildings[world.hq as usize].node;
    let spot = (0..world.map.len() as NodeId)
        .filter(|&n| {
            (4..=10).contains(&world.map.dist(n, hq))
                && world.can_place(BuildingKind::Storehouse, n)
        })
        .find(|&n| {
            let f = world.map.neighbor(n, SE).unwrap();
            world.flag_at(f).is_none() && world.map.road[f as usize].is_none()
        })
        .expect("free spot for an unconnected Storehouse");
    world
        .apply(Command::PlaceBuilding(BuildingKind::Storehouse, spot))
        .unwrap();
    let sh = (world.buildings.len() - 1) as u32;

    let mut metrics = TransportMetrics::new(&world);
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 15);

    let diags = metrics.diagnose_building(&world, sh as usize);
    assert!(
        diags
            .iter()
            .all(|d| d.issue == SupplyIssue::RouteDisconnected)
            && !diags.is_empty(),
        "disconnected Storehouse site must report RouteDisconnected: {diags:?}"
    );
    assert!(
        metrics
            .settlement_issues(&world)
            .iter()
            .any(|i| matches!(i.kind, IssueKind::DisconnectedSite { building } if building == sh)),
        "disconnected Storehouse site must appear in settlement_issues"
    );

    // Connect it and let it finish; once active as a warehouse it has no supply diagnostics.
    let flag = world.buildings[sh as usize].flag;
    assert!(scenario::connect_flag(&mut world, flag));
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 180);
    assert!(world.buildings[sh as usize].is_active());
    assert!(metrics.diagnose_building(&world, sh as usize).is_empty());
}

#[test]
fn road_split_resets_peak_load_step_length() {
    let mut world = World::new(7);
    scenario::build_scenario(&mut world, Scenario::LongRoad);
    let spine_id = world.flags[world.hq_flag() as usize].roads[0];
    let orig_steps = world.roads[spine_id as usize].path.len() - 1;
    let mid_node = world.roads[spine_id as usize].path[orig_steps / 2];

    let mut metrics = TransportMetrics::new(&world);
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 180);
    let before = metrics
        .summary(&world)
        .worst_road
        .expect("spine has load before split");
    assert_eq!(before.0, spine_id);
    assert_eq!(before.2, orig_steps);
    let peak_before = before.1;

    // Splitting the spine shortens road `spine_id`; its old pre-split peak must not be paired
    // with the new shorter step count.
    world.apply(Command::PlaceFlag(mid_node)).unwrap();
    let new_steps = world.roads[spine_id as usize].path.len() - 1;
    assert!(new_steps < orig_steps);
    run_observed(&mut world, &mut metrics, 1);
    if let Some((rid, load, steps)) = metrics.summary(&world).worst_road {
        if rid == spine_id {
            assert_eq!(steps, new_steps);
            assert!(
                load <= world.roads[spine_id as usize].load.max(1) || load < peak_before,
                "split road should not retain stale pre-split peak {peak_before} with new step count {new_steps}"
            );
        }
    }
}

#[test]
fn mine_food_shortage_uses_food_label_and_active_starvation_starts_when_empty() {
    let mut world = World::new(7);
    let mine = scenario::auto_place(&mut world, BuildingKind::CoalMine).expect("coal mine");
    let mut metrics = TransportMetrics::new(&world);
    // Let the mine finish building and receive initial food from HQ.
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 180);
    assert!(world.buildings[mine as usize].is_active());

    // Give the mine 2 Bread so after consuming 1 to start a 6s cycle it sits at 1/2 (non-empty,
    // below cap 2) and must not accumulate starvation waiting_ticks.
    world.buildings[mine as usize].stock[Ware::Bread] = 2;
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 3);
    assert!(world.buildings[mine as usize].stock[Ware::Bread] >= 1);
    assert!(
        metrics
            .diagnose_building(&world, mine as usize)
            .iter()
            .all(|d| d.waiting_ticks == 0),
        "non-empty active input slot should not accumulate starvation waiting_ticks"
    );

    // Drain all food from HQ and the mine (and clear in-flight food) to trigger a clean Food shortage.
    let hq = world.hq as usize;
    for &w in FOOD {
        world.buildings[hq].stock[w] = 0;
        world.buildings[mine as usize].stock[w] = 0;
    }
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 30);
    let diags = metrics.diagnose_building(&world, mine as usize);
    let food_diag = diags
        .iter()
        .find(|d| d.issue == SupplyIssue::StockUnavailable)
        .expect("mine out of food reports StockUnavailable");
    assert!(food_diag.is_food_group);
    assert_eq!(food_diag.label(), "Food");
    // Starvation started only when the slot emptied (<= ~35s ago), not back at tick 0 (~215s ago).
    assert!(
        food_diag.waiting_ticks <= (TICKS_PER_SECOND * 40) as u64,
        "waiting_ticks should reflect starvation duration, not building age (got {} ticks)",
        food_diag.waiting_ticks
    );
}

#[test]
fn fresh_metrics_seeds_current_flag_and_road_maxima() {
    let mut world = World::new(7);
    scenario::build_scenario(&mut world, Scenario::Bottleneck);
    for _ in 0..TICKS_PER_SECOND * 120 {
        world.tick();
    }
    let metrics = TransportMetrics::new(&world);
    let s = metrics.summary(&world);
    let live_max_occ = world.flags.iter().map(|f| f.goods.len()).max().unwrap_or(0);
    let live_max_load = world.roads.iter().map(|r| r.load).max().unwrap_or(0);
    assert!(live_max_occ > 0 && live_max_load > 0);
    assert_eq!(s.max_flag_occupancy, live_max_occ);
    assert_eq!(s.max_road_load, live_max_load);
    for (fi, f) in world.flags.iter().enumerate() {
        let snap = metrics.flag_snapshot(&world, fi as u32);
        assert!(snap.max_occupancy >= f.goods.len());
    }
}

#[test]
fn redirected_delivery_resets_transit_baseline() {
    // Run the balanced economy where warehouse-bound goods get redirected to consumers mid-route,
    // and ensure avg_delay_ratio stays sensible and bounded (no inflated two-leg distortion).
    let mut world = World::new(7);
    scenario::build_scenario(&mut world, Scenario::Economy);
    let mut metrics = TransportMetrics::new(&world);
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 300);
    let s = metrics.summary(&world);
    assert!(s.completed_deliveries > 200);
    assert!(
        s.avg_delay_ratio > 0.5 && s.avg_delay_ratio < metrics::DELAY_RATIO_CONGESTED,
        "balanced economy delay ratio should stay flowing (< {:.1}x), got {:.2}x",
        metrics::DELAY_RATIO_CONGESTED,
        s.avg_delay_ratio
    );
}

#[test]
fn works_office_builds_round_trips_and_surfaces_settlement_issues() {
    let mut world = World::new(7);
    let built = scenario::build_scenario(&mut world, Scenario::Disconnected);
    let office = built
        .iter()
        .copied()
        .find(|&b| world.buildings[b as usize].kind == BuildingKind::WorksOffice)
        .expect("disconnected demo places a Works office");

    let mut metrics = TransportMetrics::new(&world);
    run_observed(&mut world, &mut metrics, TICKS_PER_SECOND * 120);
    assert!(
        world.buildings[office as usize].is_active(),
        "Works office finishes building"
    );

    // Save/load round-trip preserves the Works office and checksum.
    let bytes = world.to_bytes();
    let loaded = World::from_bytes(&bytes).expect("world with WorksOffice loads");
    assert_eq!(loaded.checksum(), world.checksum());
    assert_eq!(
        loaded.buildings[office as usize].kind,
        BuildingKind::WorksOffice
    );

    // Settlement issue overview surfaces the disconnected Bakery and targets its flag.
    let issues = metrics.settlement_issues(&world);
    assert!(
        issues
            .iter()
            .any(|i| matches!(i.kind, IssueKind::DisconnectedSite { .. })),
        "Works office issue overview should include the disconnected site: {issues:?}"
    );
}
