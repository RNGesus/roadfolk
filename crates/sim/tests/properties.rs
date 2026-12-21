//! Property-based checks (#98): rules that hold for every seed and every history of player input,
//! not just the worlds a test spells out. [proptest](https://proptest-rs.github.io/proptest/)
//! generates a seed and a history (commands near the headquarters with ticks between them), runs
//! it and checks the rule. When a rule breaks, it shrinks the history to a short one that still
//! breaks it and prints that, so a failure reads as a list of steps.
//!
//! Each property states its rule, where the rule comes from, and the limits of what it generates.
//!
//! ```sh
//! cargo test -p sim --test properties                       # the default, quick campaign
//! PROPTEST_CASES=500 cargo test -p sim --test properties    # a longer campaign
//! PROPTEST_RNG_SEED=314159 cargo test -p sim --test properties  # a campaign you can share
//! ```
//!
//! A failure is saved under `crates/sim/proptest-regressions/` and replayed first on every later
//! run. Commit that file with the fix; for a bug worth naming, also copy the shrunk history into an
//! ordinary `#[test]`.
mod support;

use std::collections::VecDeque;
use std::sync::OnceLock;

use proptest::prelude::*;
use proptest::test_runner::{FileFailurePersistence, TestCaseError};
use sim::*;

/// Cases per property unless `PROPTEST_CASES` is set. Histories tick the world, so keep the
/// default run in step with the rest of `cargo test`.
fn config(cases: u32) -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = cases;
    }
    // Stop shrinking a failure after a minute: a shorter history is nice, not necessary.
    if std::env::var_os("PROPTEST_MAX_SHRINK_ITERS").is_none() {
        config.max_shrink_iters = 1_024;
    }
    if std::env::var_os("PROPTEST_MAX_SHRINK_TIME").is_none() {
        config.max_shrink_time = 60_000;
    }
    // proptest looks for `lib.rs` beside the test file to place its failure file; name it instead
    // (relative to `crates/sim`, where Cargo runs the test). `None` means
    // `PROPTEST_DISABLE_FAILURE_PERSISTENCE` is set.
    if config.failure_persistence.is_some() {
        config.failure_persistence = Some(Box::new(FileFailurePersistence::Direct(
            "proptest-regressions/properties.txt",
        )));
    }
    config
}

// ------------------------------------------------------------------------------------ histories

/// The furthest a generated command reaches from the headquarters, in nodes along each axis.
const REACH: i32 = 12;
/// Index ranges for flags and buildings, and for ruins (every map has five). Small ranges shrink
/// in a few steps and read well in a failure.
const INDICES: usize = 64;
const RUINS: usize = 5;
/// The most ticks one step runs: one game minute.
const MAX_TICKS: u32 = 1_200;

/// One step of a generated history. Steps name things by offset from the headquarters or by index
/// into what exists when the step runs, so a shrunk history still means something.
#[derive(Clone, Debug)]
enum Step {
    PlaceFlag {
        dx: i32,
        dy: i32,
    },
    /// A road from an existing flag (index modulo the flag count) to a node near the headquarters.
    BuildRoad {
        from: usize,
        dx: i32,
        dy: i32,
    },
    /// Any kind from the build menu (index into `BuildingKind::placeable`), at a node.
    PlaceBuilding {
        kind: usize,
        dx: i32,
        dy: i32,
    },
    /// What the game's build palette does: pick a spot near the headquarters and connect it.
    AutoPlace {
        kind: usize,
    },
    /// Connect a flag (index modulo the flag count) to the headquarters' network.
    Connect {
        flag: usize,
    },
    KeepAll {
        ware: usize,
        on: bool,
    },
    /// Targets up to twice `MAX_STOCK_TARGET`, so half of them are refused.
    SetStockTarget {
        ware: usize,
        target: u32,
    },
    /// A node of a ruin (index modulo the ruin count), up to one step from its centre.
    DiscoverRuin {
        ruin: usize,
        dx: i32,
        dy: i32,
    },
    /// What the walk does at a ruin (index modulo the ruin count): find it, stake its dig site and
    /// connect the site.
    Dig {
        ruin: usize,
    },
    /// The next tier at a building: mostly a dig site (index among them), else any building.
    PostDig {
        building: usize,
        dig_site: bool,
    },
    /// Two open portals, by index into `World::portals`.
    Travel {
        from: usize,
        to: usize,
    },
    Tick(u32),
}

/// What a step does in a particular world.
#[derive(Clone, Debug)]
enum Action {
    Apply(Command),
    AutoPlace(BuildingKind),
    Connect(u32),
    Dig(NodeId),
    Tick(u32),
    Nothing,
}

/// Kinds a `PlaceBuilding` step may name: the build menu's. Dig sites go at ruins, which
/// `Step::Dig` covers.
fn placeable() -> Vec<BuildingKind> {
    BuildingKind::placeable().collect()
}

fn offset() -> impl Strategy<Value = (i32, i32)> {
    (-REACH..=REACH, -REACH..=REACH)
}

fn step() -> impl Strategy<Value = Step> {
    let kinds = placeable().len();
    prop_oneof![
        3 => offset().prop_map(|(dx, dy)| Step::PlaceFlag { dx, dy }),
        3 => (0..INDICES, offset())
            .prop_map(|(from, (dx, dy))| Step::BuildRoad { from, dx, dy }),
        3 => (0..kinds, offset())
            .prop_map(|(kind, (dx, dy))| Step::PlaceBuilding { kind, dx, dy }),
        6 => (0..kinds).prop_map(|kind| Step::AutoPlace { kind }),
        2 => (0..INDICES).prop_map(|flag| Step::Connect { flag }),
        1 => (0..Ware::COUNT, any::<bool>()).prop_map(|(ware, on)| Step::KeepAll { ware, on }),
        1 => (0..Ware::COUNT, 0..=2 * MAX_STOCK_TARGET)
            .prop_map(|(ware, target)| Step::SetStockTarget { ware, target }),
        1 => (0..RUINS, -1..=1, -1..=1)
            .prop_map(|(ruin, dx, dy)| Step::DiscoverRuin { ruin, dx, dy }),
        2 => (0..RUINS).prop_map(|ruin| Step::Dig { ruin }),
        2 => (0..INDICES, prop::bool::weighted(0.75))
            .prop_map(|(building, dig_site)| Step::PostDig { building, dig_site }),
        1 => (0..4usize, 0..4usize).prop_map(|(from, to)| Step::Travel { from, to }),
        5 => (1..=MAX_TICKS).prop_map(Step::Tick),
    ]
}

/// A game: any seed, mostly on the default map (the larger ones cost more and share the same
/// start), half of them set up as one of the demo scenarios, then the steps.
#[derive(Clone, Debug)]
struct Game {
    seed: u64,
    size: u32,
    start: Option<scenario::Scenario>,
    steps: Vec<Step>,
}

impl Game {
    fn world(&self) -> World {
        let mut world = World::with_size(self.seed, self.size);
        if let Some(start) = self.start {
            scenario::build_scenario(&mut world, start);
        }
        world
    }
}

fn start() -> impl Strategy<Value = Option<scenario::Scenario>> {
    use scenario::Scenario::*;
    // `None` first: proptest shrinks towards it.
    prop_oneof![
        Just(None),
        prop::sample::select(vec![Economy, Disconnected, LongRoad, Bottleneck, Shortage])
            .prop_map(Some),
    ]
}

fn game(steps: std::ops::RangeInclusive<usize>) -> impl Strategy<Value = Game> {
    // The default size first: proptest shrinks towards it.
    let size = prop_oneof![
        8 => Just(World::DEFAULT_MAP_SIZE),
        1 => Just(World::MAP_SIZES[1]),
        1 => Just(World::MAP_SIZES[2]),
    ];
    (
        any::<u64>(),
        size,
        start(),
        prop::collection::vec(step(), steps),
    )
        .prop_map(|(seed, size, start, steps)| Game {
            seed,
            size,
            start,
            steps,
        })
}

fn near_hq(world: &World, dx: i32, dy: i32) -> NodeId {
    let (x, y) = world.map.xy(world.buildings[world.hq as usize].node);
    let clamp = |v: u32, d: i32, max: u32| (v as i32 + d).clamp(0, max as i32 - 1) as u32;
    world
        .map
        .node(clamp(x, dx, world.map.w), clamp(y, dy, world.map.h))
}

fn pick<T: Copy>(items: &[T], i: usize) -> Option<T> {
    (!items.is_empty()).then(|| items[i % items.len()])
}

impl Step {
    fn action(&self, world: &World) -> Action {
        let flag =
            |i: usize| (!world.flags.is_empty()).then(|| world.flags[i % world.flags.len()].node);
        let ruins: Vec<NodeId> = world.ruins.all().iter().map(|r| r.node).collect();
        let ware = |i: usize| Ware::ALL[i];
        let cmd = match *self {
            Step::PlaceFlag { dx, dy } => Command::PlaceFlag(near_hq(world, dx, dy)),
            Step::BuildRoad { from, dx, dy } => match flag(from) {
                Some(from) => Command::BuildRoad {
                    from,
                    to: near_hq(world, dx, dy),
                },
                None => return Action::Nothing,
            },
            Step::PlaceBuilding { kind, dx, dy } => {
                Command::PlaceBuilding(placeable()[kind], near_hq(world, dx, dy))
            }
            Step::AutoPlace { kind } => return Action::AutoPlace(placeable()[kind]),
            Step::Connect { flag } => {
                return match world.flags.len() {
                    0 => Action::Nothing,
                    n => Action::Connect((flag % n) as u32),
                };
            }
            Step::KeepAll { ware: w, on } => Command::KeepAll { ware: ware(w), on },
            Step::SetStockTarget { ware: w, target } => Command::SetStockTarget {
                ware: ware(w),
                target,
            },
            Step::DiscoverRuin { ruin, dx, dy } => match pick(&ruins, ruin) {
                Some(n) => {
                    let (x, y) = world.map.xy(n);
                    let at = |v: u32, d: i32| (v as i32 + d).max(0) as u32;
                    let (x, y) = (
                        at(x, dx).min(world.map.w - 1),
                        at(y, dy).min(world.map.h - 1),
                    );
                    Command::DiscoverRuin(world.map.node(x, y))
                }
                None => return Action::Nothing,
            },
            Step::Dig { ruin } => {
                return pick(&ruins, ruin).map_or(Action::Nothing, Action::Dig);
            }
            Step::PostDig { building, dig_site } => {
                let sites: Vec<u32> = (0..world.buildings.len() as u32)
                    .filter(|&b| !dig_site || world.buildings[b as usize].dig.is_some())
                    .collect();
                match pick(&sites, building) {
                    Some(site) => Command::PostDig { site },
                    None => return Action::Nothing,
                }
            }
            Step::Travel { from, to } => {
                let open = world.portals();
                match (pick(&open, from), pick(&open, to)) {
                    (Some(from), Some(to)) => Command::Travel { from, to },
                    _ => return Action::Nothing,
                }
            }
            Step::Tick(n) => return Action::Tick(n),
        };
        Action::Apply(cmd)
    }
}

/// Run `action`; for a command, the result of `World::apply`.
fn run(world: &mut World, action: Action) -> Option<Result<(), &'static str>> {
    match action {
        Action::Apply(cmd) => return Some(world.apply(cmd)),
        Action::AutoPlace(kind) => {
            let _ = scenario::auto_place(world, kind);
        }
        Action::Connect(flag) => {
            let _ = scenario::connect_flag(world, flag);
        }
        Action::Dig(ruin) => {
            let _ = world.apply(Command::DiscoverRuin(ruin));
            // The ruin's one excavation spot (#102), as the walk's build button offers it.
            if let Some(n) = world.dig_spot(ruin)
                && world
                    .apply(Command::PlaceBuilding(BuildingKind::DigSite, n))
                    .is_ok()
            {
                let flag = world.buildings.last().expect("just placed").flag;
                let _ = scenario::connect_flag(world, flag);
            }
        }
        Action::Tick(n) => {
            for _ in 0..n {
                world.tick();
            }
        }
        Action::Nothing => {}
    }
    None
}

fn play(world: &mut World, steps: &[Step]) {
    for step in steps {
        let action = step.action(world);
        run(world, action);
    }
}

// ----------------------------------------------------------------------------------- invariants

macro_rules! check {
    ($cond:expr, $($why:tt)+) => {
        if !$cond {
            return Err(TestCaseError::fail(format!($($why)+)));
        }
    };
}

/// Roads join two flags along neighbouring nodes, and the map, the flags and the roads agree on
/// which road is where.
fn roads_agree(world: &World) -> Result<(), TestCaseError> {
    let map = &world.map;
    for (fi, f) in world.flags.iter().enumerate() {
        check!(
            map.object[f.node as usize] == Object::Flag(fi as u32),
            "flag {fi} is not on the map at its node"
        );
        check!(
            map.neighbors(f.node).all(|nb| world.flag_at(nb).is_none()),
            "flag {fi} has a flag beside it"
        );
        for &r in &f.roads {
            check!(
                world.roads[r as usize].ends.contains(&(fi as u32)),
                "flag {fi} lists road {r}, which doesn't end there"
            );
        }
    }
    for (n, o) in world.map.object.iter().enumerate() {
        if let Object::Flag(f) = o {
            check!(
                world.flags[*f as usize].node == n as NodeId,
                "node {n} shows flag {f}, which stands elsewhere"
            );
        }
    }
    for (ri, road) in world.roads.iter().enumerate() {
        let r = ri as u32;
        let path = &road.path;
        check!(path.len() >= 2, "road {ri} is shorter than one step");
        for (end, node) in road.ends.iter().zip([path[0], path[path.len() - 1]]) {
            check!(
                world.flags[*end as usize].node == node,
                "road {ri} doesn't end at flag {end}"
            );
            check!(
                world.flags[*end as usize].roads.contains(&r),
                "flag {end} doesn't list its road {ri}"
            );
        }
        for pair in path.windows(2) {
            check!(
                map.neighbors(pair[0]).any(|nb| nb == pair[1]),
                "road {ri} jumps between nodes that aren't neighbours"
            );
        }
        for &n in &path[1..path.len() - 1] {
            check!(
                map.road[n as usize] == Some(r),
                "the map doesn't show road {ri} on its node {n}"
            );
        }
    }
    for (n, road) in map.road.iter().enumerate() {
        if let Some(r) = road {
            let path = &world.roads[*r as usize].path;
            check!(
                path[1..path.len() - 1].contains(&(n as NodeId)),
                "the map shows road {r} on node {n}, which isn't on it"
            );
        }
    }
    // `connected_to_hq` against a plain walk over the roads from the headquarters' flag.
    let mut reached = vec![false; world.flags.len()];
    let mut queue = VecDeque::from([world.hq_flag()]);
    reached[world.hq_flag() as usize] = true;
    while let Some(f) = queue.pop_front() {
        for &r in &world.flags[f as usize].roads {
            for end in world.roads[r as usize].ends {
                if !std::mem::replace(&mut reached[end as usize], true) {
                    queue.push_back(end);
                }
            }
        }
    }
    for (fi, &reached) in reached.iter().enumerate() {
        check!(
            world.connected_to_hq(fi as u32) == reached,
            "connected_to_hq({fi}) is {}, but the roads say {reached}",
            !reached
        );
    }
    Ok(())
}

/// Every building covers exactly its node and footprint, and its flag knows it.
fn buildings_agree(world: &World) -> Result<(), TestCaseError> {
    let mut owner: Vec<Option<u32>> = vec![None; world.map.len()];
    for (bi, b) in world.buildings.iter().enumerate() {
        let id = bi as u32;
        let size = b.size_on(&world.map);
        for n in std::iter::once(b.node).chain(world.footprint(size, b.node)) {
            check!(
                world.map.object[n as usize] == Object::Building(id),
                "building {bi} ({}) doesn't cover node {n} of its footprint",
                b.kind.name()
            );
            check!(
                owner[n as usize].replace(id).is_none_or(|o| o == id),
                "node {n} lies under two buildings"
            );
        }
        check!(
            world.flags[b.flag as usize].building == Some(id),
            "building {bi}'s flag doesn't name it"
        );
    }
    for (fi, f) in world.flags.iter().enumerate() {
        if let Some(b) = f.building {
            check!(
                world.buildings[b as usize].flag == fi as u32,
                "flag {fi} names building {b}, whose flag is elsewhere"
            );
        }
    }
    for (n, o) in world.map.object.iter().enumerate() {
        if let Object::Building(b) = o {
            check!(
                owner[n] == Some(*b),
                "node {n} shows building {b}, outside its footprint"
            );
        }
    }
    Ok(())
}

/// Prefix a failure with the step it followed.
fn after(step: usize, e: TestCaseError) -> TestCaseError {
    match e {
        TestCaseError::Fail(why) => TestCaseError::fail(format!("after step {step}: {why}")),
        e => e,
    }
}

// ----------------------------------------------------------------------------------- properties

proptest! {
    #![proptest_config(config(24))]

    /// **Rule:** after every step of any history, roads join flags along neighbouring nodes, the
    /// map, flags and roads agree, no flag stands beside another, and `connected_to_hq` matches
    /// the road network. Buildings cover exactly their footprint and never overlap.
    ///
    /// **Source:** the bookkeeping `World::apply`, `split_road` and `place_building` keep, which
    /// `save::validate` partly checks on loading.
    ///
    /// **Limits:** mostly the default map, new or a demo scenario, then 4 to 32 steps within 12 nodes of
    /// the headquarters (ruins anywhere), each up to a game minute.
    #[test]
    fn every_step_keeps_roads_and_buildings_consistent(game in game(4..=32)) {
        let mut world = game.world();
        roads_agree(&world)?;
        buildings_agree(&world)?;
        for (i, step) in game.steps.iter().enumerate() {
            let action = step.action(&world);
            run(&mut world, action);
            roads_agree(&world).map_err(|e| after(i, e))?;
            buildings_agree(&world).map_err(|e| after(i, e))?;
        }
    }

    /// **Rule:** a command the world refuses changes nothing: the saved bytes before and after
    /// are the same. A command it accepts does what its check promised: `can_place_flag`,
    /// `can_place` and `find_road_path` say in advance whether `PlaceFlag`, `PlaceBuilding` and
    /// `BuildRoad` succeed, and afterwards the flag, building or road is there.
    ///
    /// **Source:** the game greys out what the checks refuse (map palette, walk build button),
    /// and lockstep multiplayer needs refused commands to be harmless on every peer.
    ///
    /// **Limits:** as above; dig sites (staked by `Step::Dig`) and the headquarters are left to the
    /// dig and setup tests.
    #[test]
    fn commands_do_what_their_checks_promise(game in game(4..=32)) {
        let mut world = game.world();
        for (i, step) in game.steps.iter().enumerate() {
            let action = step.action(&world);
            let Action::Apply(cmd) = action.clone() else {
                run(&mut world, action);
                continue;
            };
            let expected = match cmd {
                Command::PlaceFlag(n) => Some(world.can_place_flag(n)),
                Command::PlaceBuilding(kind, n) => Some(world.can_place(kind, n)),
                Command::BuildRoad { from, to } => Some(world.find_road_path(from, to).is_some()),
                _ => None,
            };
            let (before, buildings, roads) =
                (world.to_bytes(), world.buildings.len(), world.roads.len());
            let result = world.apply(cmd.clone());
            if let Some(expected) = expected {
                prop_assert_eq!(result.is_ok(), expected, "step {}: {:?} gave {:?}", i, cmd, result);
            }
            match (result, cmd) {
                (Err(why), cmd) => prop_assert!(
                    world.to_bytes() == before,
                    "step {i}: {cmd:?} was refused ({why}) but changed the world"
                ),
                (Ok(()), Command::PlaceFlag(n)) => {
                    prop_assert!(world.flag_at(n).is_some(), "step {i}: no flag at {n}");
                }
                (Ok(()), Command::PlaceBuilding(kind, n)) => {
                    prop_assert_eq!(world.buildings.len(), buildings + 1);
                    let b = &world.buildings[buildings];
                    prop_assert!(b.kind == kind && b.node == n, "step {}: wrong building", i);
                }
                (Ok(()), Command::BuildRoad { from, to }) => {
                    // Ending on another road splits it first, so look at every road added.
                    prop_assert!(
                        world.roads[roads..]
                            .iter()
                            .any(|r| r.path[0] == from && r.path[r.path.len() - 1] == to),
                        "step {i}: no new road joins {from} and {to}"
                    );
                }
                (Ok(()), _) => {}
            }
        }
    }

    /// **Rule:** the same seed and history give the same world, byte for byte.
    ///
    /// **Source:** `sim` is deterministic: lockstep multiplayer and replaying an exported save
    /// (`tests/replay.rs`) rely on it.
    ///
    /// **Limits:** as above.
    #[test]
    fn the_same_history_gives_the_same_world(game in game(4..=32)) {
        let mut a = game.world();
        let mut b = game.world();
        play(&mut a, &game.steps);
        play(&mut b, &game.steps);
        prop_assert_eq!(a.checksum(), b.checksum());
        prop_assert!(a.to_bytes() == b.to_bytes(), "same checksum, different bytes");
    }

    /// **Rule:** a world saved at any point loads, saves the same bytes again, and from then on
    /// plays on exactly like the world it was saved from, whatever the player does next.
    ///
    /// **Source:** `docs/live-steering.md` (exported saves replay tick for tick) and the save
    /// slots, which must not change a game by saving and loading it.
    ///
    /// **Limits:** up to 16 steps before the save and 16 after.
    #[test]
    fn a_loaded_world_plays_on_like_the_saved_one(
        game in game(4..=16),
        after in prop::collection::vec(step(), 1..=16),
    ) {
        let mut original = game.world();
        play(&mut original, &game.steps);
        let bytes = original.to_bytes();
        let mut loaded = World::from_bytes(&bytes)
            .map_err(|e| TestCaseError::fail(format!("doesn't load: {e}")))?;
        // TODO(#100): a mined-out deposit can move a ruin on loading. Skip those cases until it's
        // fixed (`tests/save.rs` keeps one), then make this a `prop_assert_eq!`. Skip them before
        // comparing bytes: loading forgets a found ruin that moved, which changes the save.
        prop_assume!(loaded.ruins == original.ruins, "#100: a ruin moved on loading");
        prop_assert!(loaded.to_bytes() == bytes, "saving the loaded world gives other bytes");
        play(&mut original, &after);
        play(&mut loaded, &after);
        prop_assert_eq!(loaded.checksum(), original.checksum());
        prop_assert!(loaded.to_bytes() == original.to_bytes(), "same checksum, different bytes");
    }
}

proptest! {
    #![proptest_config(config(64))]

    /// **Rule:** a damaged save never crashes the game. Loading returns an error, or a world that
    /// saves and loads again. The damage here keeps the checksum valid, so it reaches the reader
    /// and `save::validate` rather than stopping at the checksum.
    ///
    /// **Source:** save slots and `.rfworld` files come from disk and other people.
    ///
    /// **Limits:** the committed fixtures and a new world; up to 8 overwritten bytes, or a cut.
    #[test]
    fn a_damaged_save_never_panics(
        fixture in 0..FIXTURES.len() + 1,
        edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..=8),
        cut in prop::option::of(any::<prop::sample::Index>()),
    ) {
        let mut bytes = saves()[fixture].clone();
        let body = 7 + 4 + 8;
        for (at, value) in edits {
            let i = body + at.index(bytes.len() - body);
            bytes[i] = value;
        }
        if let Some(at) = cut {
            bytes.truncate(body + at.index(bytes.len() - body));
        }
        let hash = fnv(&bytes[body..]);
        bytes[11..19].copy_from_slice(&hash.to_le_bytes());
        if let Ok(world) = World::from_bytes(&bytes) {
            prop_assert!(
                World::from_bytes(&world.to_bytes()).is_ok(),
                "a damaged save loaded, but its world doesn't save and load again"
            );
        }
    }

    /// **Rule:** **Keep all** and stock targets apply to every ware but building materials,
    /// which are always kept; targets above `MAX_STOCK_TARGET` are refused.
    ///
    /// **Source:** `Command::SetStockTarget` and the stock panel the settlement walk test drives.
    ///
    /// **Limits:** a new world; any ware, any target, in any order.
    #[test]
    fn stock_targets_follow_their_limits(
        commands in prop::collection::vec((0..Ware::COUNT, prop::option::of(stock_target())), 1..=12),
    ) {
        let mut world = World::new(3);
        for (w, target) in commands {
            let ware = Ware::ALL[w];
            let before = world.stock_target;
            let result = match target {
                Some(target) => world.apply(Command::SetStockTarget { ware, target }),
                None => world.apply(Command::KeepAll { ware, on: !world.keeps_all(ware) }),
            };
            if ware.always_kept() {
                prop_assert!(result.is_err(), "{:?} is always kept", ware);
                prop_assert!(world.keeps_all(ware));
                continue;
            }
            match target {
                Some(t) if t > MAX_STOCK_TARGET => {
                    prop_assert!(result.is_err());
                    prop_assert_eq!(world.stock_target, before);
                }
                Some(t) => {
                    prop_assert!(result.is_ok());
                    prop_assert_eq!(world.stock_target[ware], t);
                    prop_assert!(!world.keeps_all(ware));
                }
                None => {
                    prop_assert!(result.is_ok());
                    prop_assert_eq!(world.keeps_all(ware), before[ware] != u32::MAX);
                }
            }
        }
    }
}

/// Stock targets around the limit, half of them allowed, and now and then any number.
fn stock_target() -> impl Strategy<Value = u32> {
    prop_oneof![
        2 => 0..=MAX_STOCK_TARGET,
        1 => MAX_STOCK_TARGET + 1..=2 * MAX_STOCK_TARGET,
        1 => any::<u32>(),
    ]
}

/// The committed fixtures: worlds with goods, carriers, donkeys, workers walking in, and (the
/// game save slot) dig sites.
const FIXTURES: [&[u8]; 4] = [
    include_bytes!("fixtures/jammed-flags-f240d52.rfworld"),
    include_bytes!("fixtures/tool-on-road-0c35669.rfworld"),
    include_bytes!("fixtures/walk-in-072a6c2.rfworld"),
    include_bytes!("fixtures/dig-economy-0c73355.sav"),
];

/// The world bytes of every fixture, then of a new world; loaded once per test run.
fn saves() -> &'static [Vec<u8>] {
    static SAVES: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    SAVES.get_or_init(|| {
        let fixtures = FIXTURES
            .iter()
            .map(|bytes| support::world_from_bytes(bytes).expect("fixture loads"));
        fixtures
            .chain([World::new(7)])
            .map(|w| w.to_bytes())
            .collect()
    })
}

/// The save body's checksum, as `save.rs` computes it (FNV-1a, 64 bits).
fn fnv(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
