//! Bread chain (economy) goal trial, as `docs/live-steering.md` gives it to a first-person scout,
//! replayed with the same world commands the game's input sends. `sim::pods::plan` picks the two
//! hubs on the fresh world (the `?agent` snapshot's `podPlan`); `sim::pods::build` then places
//! each step the way `tools/place-flag.mjs --new --pod N --split` and `tools/place.mjs KIND --pod
//! N --split` do, preferring the planned tile:
//!
//! ```text
//! 2–5 Farms ─► Mill ─► Hub flag ─(trunk)─► HQ flag
//!                       │    ▲
//!              Bakery (leaf)  Well (leaf)
//! ```
//!
//! Keep all is on for Bread only. Both Bakeries must then run 6,000 ticks without a pause within
//! the first 20,000 ticks. Seven Farms in all, split 4+3 unless the picker needed a later search
//! (`pods::SEARCHES`).

use sim::pods::{self, PodPlan};
use sim::*;

/// Seeds the recipe must pass on, and the search that finds each one's layout. Seed 7 is the
/// docs' worked example; 32 (3+4 Farms) and 60 (2+5) need the later searches.
const SEEDS: [(u64, usize); 4] = [(7, 0), (20, 0), (32, 1), (60, 2)];
/// Ticks the world runs after planning before the first command: the live game plans on its
/// first `?agent` frames and runs a little before a scout pauses it. The planner's own trials
/// start at `pods::TRIAL_STARTS` (0, 100, 300, 400, 600, 800); these are the other hundreds in
/// that 0–800 window, so the test still checks starts the planner never tried.
const STARTS: [u32; 3] = [200, 500, 700];
const LIMIT: u32 = 20_000;
const STREAK: u32 = 6_000;

/// The longest stretch (ticks) in which both Bakeries run, and the tick it ends, within `limit`;
/// stops early once it reaches `enough`.
fn best_streak(world: &mut World, limit: u32, enough: u32) -> (u32, u32) {
    let bakeries: Vec<_> = (0..world.buildings.len())
        .filter(|&i| world.buildings[i].kind == BuildingKind::Bakery)
        .collect();
    let (mut streak, mut best, mut at) = (0, 0, 0);
    for tick in 1..=limit {
        world.tick();
        if bakeries
            .iter()
            .all(|&i| pods::bakery_running(&world.buildings[i]))
        {
            streak += 1;
            if streak > best {
                (best, at) = (streak, tick);
            }
        } else {
            streak = 0;
        }
        if best >= enough {
            break;
        }
    }
    (best, at)
}

/// The recipe after `start` ticks: Keep all on Bread, then the planned pods.
fn recipe(seed: u64, plan: &PodPlan, start: u32) -> Result<(World, [pods::Pod; 2]), &'static str> {
    let mut world = World::new(seed);
    for _ in 0..start {
        world.tick();
    }
    world
        .apply(Command::KeepAll {
            ware: Ware::Bread,
            on: true,
        })
        .unwrap();
    let hubs = [plan.pods[0].hub, plan.pods[1].hub];
    let built = pods::build(&mut world, hubs, Some(&plan.pods))?;
    Ok((world, built))
}

fn tile(world: &World, n: NodeId) -> (u32, u32) {
    world.map.xy(n)
}

fn describe(world: &World, plan: &PodPlan) -> String {
    let t = |n| tile(world, n);
    plan.pods
        .iter()
        .map(|p| {
            format!(
                "hub {:?} (trunk {}) Bakery {:?} Mill {:?} Well {:?} Farms {:?}",
                t(p.hub),
                p.trunk,
                t(p.bakery),
                t(p.mill),
                t(p.well),
                p.farms.iter().map(|&f| t(f)).collect::<Vec<_>>()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[test]
fn picked_hub_pods_keep_both_bakeries_running_for_6000_ticks() {
    for (seed, search) in SEEDS {
        let plan = pods::plan(&World::new(seed)).expect("a plan");
        println!(
            "seed {seed}: {}; trial streaks {:?} after {} layouts",
            describe(&World::new(seed), &plan),
            plan.streaks,
            plan.tried
        );
        assert!(
            plan.fits,
            "seed {seed}: plan doesn't fit: {:?}",
            plan.reason
        );
        assert_eq!(plan.search, search, "seed {seed}: found by search {search}");
        assert_eq!(
            plan.pods.each_ref().map(|p| p.farms.len()),
            pods::SEARCHES[search].farms
        );
        for start in STARTS {
            assert!(
                !pods::TRIAL_STARTS.contains(&start),
                "start {start} is one the planner trials"
            );
            let (mut world, built) = recipe(seed, &plan, start)
                .unwrap_or_else(|e| panic!("seed {seed} start {start}: {e}"));
            assert_eq!(
                built, plan.pods,
                "seed {seed} start {start}: the tools follow the plan"
            );
            let count = |kind| world.buildings.iter().filter(|b| b.kind == kind).count();
            let kinds = [
                BuildingKind::Bakery,
                BuildingKind::Mill,
                BuildingKind::Well,
                BuildingKind::Farm,
            ];
            assert_eq!(kinds.map(count), [2, 2, 2, 7]);
            let (dist, _) = world.flag_dijkstra(world.hq_flag());
            assert!(
                dist.iter().all(|&d| d != UNREACHABLE),
                "every flag linked to the HQ"
            );
            for b in world
                .buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Bakery)
            {
                let flag = &world.flags[b.flag as usize];
                assert_eq!(
                    flag.roads.len(),
                    1,
                    "Bakery flag {:?} is a leaf",
                    tile(&world, flag.node)
                );
            }
            // 2–3 step segments, except where no tile of a longer one can take a flag (`--split`
            // leaves those and reports them as `unsplit`).
            for r in &world.roads {
                let len = r.path.len() - 1;
                assert!(
                    len >= 2
                        && (len <= 3 || !(2..=len - 2).any(|i| world.can_place_flag(r.path[i]))),
                    "segment of {len} steps from {:?}",
                    tile(&world, r.path[0])
                );
            }
            let (best, at) = best_streak(&mut world, LIMIT, STREAK);
            let p = world.produced;
            println!(
                "  start {start}: best streak {best} ending at tick {at}; produced Grain {} Flour {} Water {} Bread {}",
                p[Ware::Grain],
                p[Ware::Flour],
                p[Ware::Water],
                p[Ware::Bread]
            );
            assert!(
                best >= STREAK,
                "seed {seed} start {start}: both Bakeries ran at most {best} ticks without a pause (to tick {at})"
            );
        }
    }
}

/// The game steps the planner a few hundred ticks a frame; the plan must not depend on that,
/// also when it goes on to later searches. Seed 36's first two searches build no whole layout, so
/// they go from pairs straight to the next search.
#[test]
fn planner_in_steps_matches_one_run() {
    let seed_36 = [
        (0, "hubs"),
        (0, "pairs"),
        (1, "hubs"),
        (1, "pairs"),
        (2, "hubs"),
        (2, "pairs"),
        (2, "trials"),
    ];
    for (seed, expect) in [
        (7, &[(0, "hubs"), (0, "pairs"), (0, "trials")][..]),
        (36, &seed_36[..]),
    ] {
        let world = World::new(seed);
        let whole = pods::plan(&world).unwrap();
        let mut planner = pods::Planner::new(&world);
        let mut stages = Vec::new();
        let stepped = loop {
            let (stage, ..) = planner.progress();
            if stages.last() != Some(&(planner.search(), stage)) {
                stages.push((planner.search(), stage));
            }
            if let Some(done) = planner.step(600) {
                break done.clone().unwrap();
            }
        };
        assert_eq!(stages, expect, "seed {seed}");
        assert_eq!(
            (stepped.pods, stepped.streaks, stepped.tried, stepped.search),
            (whole.pods, whole.streaks, whole.tried, whole.search)
        );
    }
}

/// Seeds 1–60, one per map (seeds 2k and 2k+1 share one): does the picker's layout fit the
/// start stock, which search found it (`pods::SEARCHES`, with each pod's Farms), the best
/// both-working streak within 20,000 ticks from tick 0, and how long planning took.
/// `cargo test -p sim --release --test bread_pods -- --ignored --nocapture`
#[test]
#[ignore]
fn report_picked_pods_on_seeds_1_to_60() {
    let mut maps = std::collections::HashSet::new();
    println!(
        "| seed | fits | search (Farms) | hubs (trunk) | layouts tried | Plank/Stone/Tools | best streak | ends at | pass | plan ms |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    let mut passed = (0, 0);
    let mut slowest = (0, 0);
    for seed in 1..=60u64 {
        let fresh = World::new(seed);
        if !maps.insert((fresh.map.height.clone(), fresh.buildings[0].node)) {
            continue;
        }
        let started = std::time::Instant::now();
        let plan = pods::plan(&fresh);
        let ms = started.elapsed().as_millis();
        slowest = slowest.max((ms, seed));
        let plan = match plan {
            Ok(plan) => plan,
            Err(e) => {
                println!("| {seed} | no plan: {e} | | | | | | | | {ms} |");
                continue;
            }
        };
        let hubs = plan
            .pods
            .iter()
            .map(|p| format!("{:?} ({})", tile(&fresh, p.hub), p.trunk))
            .collect::<Vec<_>>()
            .join(", ");
        let search = format!(
            "{} ({}+{})",
            plan.search,
            plan.pods[0].farms.len(),
            plan.pods[1].farms.len()
        );
        let c = plan.cost;
        let fits = if plan.fits {
            "yes".to_string()
        } else {
            format!("no: {}", plan.reason.unwrap_or("?"))
        };
        let (best, at) = match recipe(seed, &plan, 0) {
            Ok((mut world, _)) => best_streak(&mut world, LIMIT, LIMIT),
            Err(e) => {
                println!(
                    "| {seed} | {fits} | {search} | {hubs} | {} | | build failed: {e} | | | {ms} |",
                    plan.tried
                );
                continue;
            }
        };
        let pass = best >= STREAK;
        if plan.fits {
            passed.1 += 1;
            if pass {
                passed.0 += 1;
            }
        }
        println!(
            "| {seed} | {fits} | {search} | {hubs} | {} | {}/{}/{} | {best} | {at} | {} | {ms} |",
            plan.tried,
            c[Ware::Plank],
            c[Ware::Stone],
            c[Ware::Tools],
            if pass { "yes" } else { "no" }
        );
    }
    println!(
        "{} of {} fitting maps passed; slowest plan {} ms (seed {})",
        passed.0, passed.1, slowest.0, slowest.1
    );
}
