//! Saving and loading a [`World`]: a compact, dependency-free binary encoding of the whole simulation
//! state. A loaded world continues exactly as the saved one would have (same ticks, same RNG draws).
//!
//! Layout: the magic `RFWORLD`, the format version, an FNV-1a hash of the body, then the body. Integers
//! are LEB128 varints (signed ones zig-zagged), so the mostly small numbers take a byte or two each.
//! Enums are stored as their position in a fixed list; bump [`FORMAT`] whenever a stored type or
//! the order of `Ware::ALL` / `BuildingKind::ALL` changes, and old saves are refused cleanly
//! instead of loading as garbage.
//!
//! State added since format 1 goes in optional sections after the format-1 body, each written only
//! when it holds something. A world without such state saves exactly as format 1 did, and a save
//! that lacks a section loads with its default. A later section needs the ones before it, so they
//! are written (empty if need be) whenever a later one is. Sections so far:
//! 1. Carriers queued at full flags ([`Flag::waiting`]).
//! 2. Ruins found ([`World::found`]) and dig sites ([`Building::dig`]). Ruins themselves are derived
//!    on load, so a found ruin or dig site whose ruin is no longer there is dropped.
//! 3. Remaining portal cooldown in ticks. Portal locations still come from digs. Written as 0 when
//!    there is none but a later section follows.
//! 4. Workers walking in to finished trade buildings ([`World::recruits`]), each as its building and
//!    walker. A save without it has none; tools already on the road to, or in the stock of, an
//!    unstaffed building still staff it on arrival, as they did before.
//!
//! Each format change (a new section, or a new [`FORMAT`]) commits one small fixture saved by that
//! version to `tests/fixtures/`. `tests/save_fixtures.rs` loads every fixture there on every build
//! and checks it plays on to the checksum stored in `tests/fixtures/checksums.txt`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::economy::*;
use crate::map::*;
use crate::rng::Rng;
use crate::ruins::Ruins;
use crate::world::*;

const MAGIC: &[u8; 7] = b"RFWORLD";
/// Version of the encoding. Saves of any other version are refused.
pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not a world save at all.
    NotASave,
    /// A save from another version of the game.
    Version(u32),
    /// Damaged or cut short.
    Corrupt(&'static str),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not a Roadfolk save"),
            LoadError::Version(v) => write!(
                f,
                "saved by another version of the game (format {v}, this one reads {FORMAT})"
            ),
            LoadError::Corrupt(what) => write!(f, "the save is damaged ({what})"),
        }
    }
}

impl std::error::Error for LoadError {}

impl World {
    /// The whole simulation state as bytes (see the module docs for the layout).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut body = Writer::default();
        write_world(&mut body, self);
        let mut out = Vec::with_capacity(body.0.len() + 24);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&fnv(&body.0).to_le_bytes());
        out.extend_from_slice(&body.0);
        out
    }

    /// The format version of a world save, without decoding it (`None` if it is not one).
    pub fn format_of(bytes: &[u8]) -> Option<u32> {
        (bytes.len() >= 11 && &bytes[..MAGIC.len()] == MAGIC)
            .then(|| u32::from_le_bytes(bytes[7..11].try_into().expect("4 bytes")))
    }

    /// A world saved with [`World::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<World, LoadError> {
        let head = MAGIC.len() + 4 + 8;
        if bytes.len() < head || &bytes[..MAGIC.len()] != MAGIC {
            return Err(LoadError::NotASave);
        }
        let version = u32::from_le_bytes(bytes[7..11].try_into().expect("4 bytes"));
        if version != FORMAT {
            return Err(LoadError::Version(version));
        }
        let hash = u64::from_le_bytes(bytes[11..19].try_into().expect("8 bytes"));
        let body = &bytes[head..];
        if fnv(body) != hash {
            return Err(LoadError::Corrupt("checksum mismatch"));
        }
        let mut r = Reader { data: body, pos: 0 };
        let mut world = read_world(&mut r)?;
        if r.pos != body.len() {
            return Err(LoadError::Corrupt("trailing bytes"));
        }
        validate(&world)?;
        world.ruins = Ruins::of_loaded(&world);
        // Found ruins and digs refer to ruins by centre node; drop those the map no longer has.
        let centres: BTreeSet<NodeId> = world.ruins.all().iter().map(|r| r.node).collect();
        world.found.retain(|n| centres.contains(n));
        for b in &mut world.buildings {
            if b.dig.is_some_and(|d| !centres.contains(&d.ruin)) {
                b.dig = None;
            }
        }
        Ok(world)
    }
}

// ------------------------------------------------------------------ world

fn write_world(w: &mut Writer, world: &World) {
    w.u64(world.seed);
    w.u64(world.tick);
    w.u64(world.rng.state());
    write_map(w, &world.map);
    w.list(&world.flags, |w, f| {
        w.u32(f.node);
        w.list(&f.goods, |w, &g| w.u32(g));
        w.list(&f.roads, |w, &r| w.u32(r));
        w.opt(f.building);
    });
    w.list(&world.roads, |w, r| {
        w.list(&r.path, |w, &n| w.u32(n));
        w.u32(r.ends[0]);
        w.u32(r.ends[1]);
        w.u32(r.carrier);
        w.opt(r.donkey);
        w.u32(r.load);
    });
    w.list(&world.buildings, |w, b| {
        w.u32(kind_index(b.kind));
        w.u32(b.node);
        w.u32(b.flag);
        match b.state {
            BuildState::Construction {
                delivered,
                progress,
            } => {
                w.u8(0);
                w.stock(&delivered);
                w.u32(progress);
            }
            BuildState::Active => w.u8(1),
        }
        w.stock(&b.stock);
        w.stock(&b.incoming);
        w.list(&b.output, |w, &ware| w.u32(ware.idx() as u32));
        w.bool(b.staffed);
        w.opt(b.worker);
        w.u32(b.work_timer);
        w.u32(b.cycles);
        w.bool(b.exhausted);
    });
    w.list(&world.carriers, |w, c| {
        w.u32(c.road);
        write_walker(w, &c.walker);
        w.u64(c.idx as u64);
        match c.job {
            CarrierJob::Joining => w.u8(0),
            CarrierJob::Idle => w.u8(1),
            CarrierJob::ToMiddle => w.u8(2),
            CarrierJob::Fetch { end, good } => {
                w.u8(3);
                w.u64(end as u64);
                w.u32(good);
            }
            CarrierJob::Deliver { end } => {
                w.u8(4);
                w.u64(end as u64);
            }
        }
        w.opt(c.carrying);
        w.bool(c.donkey);
    });
    w.list(&world.workers, |w, k| {
        w.u32(k.building);
        w.u32(kind_index(k.kind));
        write_walker(w, &k.walker);
        w.u8(match k.state {
            WorkerState::Inside => 0,
            WorkerState::GoingOut => 1,
            WorkerState::Working => 2,
            WorkerState::Returning => 3,
        });
        w.u32(k.timer);
        w.opt(k.carrying.map(|ware| ware.idx() as u32));
        w.opt(k.target);
        w.opt(k.prey);
    });
    w.u64(world.goods.len() as u64);
    for (&id, g) in &world.goods {
        w.u32(id);
        w.u32(g.ware.idx() as u32);
        w.opt(g.flag);
        w.opt(g.dest);
        w.opt(g.next_road);
        w.bool(g.reserved);
    }
    w.u64(world.animals.len() as u64);
    for (&id, a) in &world.animals {
        w.u32(id);
        write_walker(w, &a.walker);
        w.bool(a.hunted);
        w.u32(a.timer);
    }
    // Reserved nodes are few: store their indices.
    let reserved: Vec<u32> = (0..world.reserved.len() as u32)
        .filter(|&i| world.reserved[i as usize])
        .collect();
    w.list(&reserved, |w, &n| w.u32(n));
    w.u32(world.hq);
    w.stock(&world.produced);
    w.stock(&world.stock_target);
    w.stock(&world.stored);
    w.u32(world.next_good);
    w.u32(world.next_animal);
    // Optional sections, up to the last one that holds something.
    let queues: Vec<(u32, &Vec<u32>)> = world
        .flags
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.waiting.is_empty())
        .map(|(i, f)| (i as u32, &f.waiting))
        .collect();
    let digs: Vec<(u32, Dig)> = world
        .buildings
        .iter()
        .enumerate()
        .filter_map(|(i, b)| b.dig.map(|d| (i as u32, d)))
        .collect();
    let recruiting = !world.recruits.is_empty();
    let cooling = world.portal_cooldown > 0 || recruiting;
    let digging = !world.found.is_empty() || !digs.is_empty() || cooling;
    // Optional section 1: queues at full flags, as (flag, carriers in arrival order).
    if !queues.is_empty() || digging {
        w.list(&queues, |w, (f, q)| {
            w.u32(*f);
            w.list(q, |w, &c| w.u32(c));
        });
    }
    // Optional section 2: ruin centres found, then dig sites as (building, ruin centre, tier).
    // Whether a site's tier is finished is its building's state.
    if digging {
        let found: Vec<NodeId> = world.found.iter().copied().collect();
        w.list(&found, |w, &n| w.u32(n));
        w.list(&digs, |w, &(b, d)| {
            w.u32(b);
            w.u32(d.ruin);
            w.u8(d.tier);
        });
    }
    // Optional section 3: the portal cooldown.
    if cooling {
        w.u32(world.portal_cooldown);
    }
    // Optional section 4: workers walking in, as (building, walker).
    if recruiting {
        w.list(&world.recruits, |w, k| {
            w.u32(k.building);
            write_walker(w, &k.walker);
        });
    }
}

fn read_world(r: &mut Reader) -> Result<World, LoadError> {
    let seed = r.u64()?;
    let tick = r.u64()?;
    let rng = Rng::from_state(r.u64()?);
    let map = read_map(r)?;
    let flags = r.list(|r| {
        Ok(Flag {
            node: r.u32()?,
            goods: r.list(|r| r.u32())?,
            roads: r.list(|r| r.u32())?,
            building: r.opt()?,
            waiting: Vec::new(),
        })
    })?;
    let roads = r.list(|r| {
        Ok(Road {
            path: r.list(|r| r.u32())?,
            ends: [r.u32()?, r.u32()?],
            carrier: r.u32()?,
            donkey: r.opt()?,
            load: r.u32()?,
        })
    })?;
    let buildings = r.list(|r| {
        let kind = r.kind()?;
        let node = r.u32()?;
        let flag = r.u32()?;
        let state = match r.u8()? {
            0 => BuildState::Construction {
                delivered: r.stock()?,
                progress: r.u32()?,
            },
            1 => BuildState::Active,
            _ => return Err(LoadError::Corrupt("building state")),
        };
        Ok(Building {
            kind,
            node,
            flag,
            state,
            // The game restores visual ages from optional slot metadata.
            completed_at: if state == BuildState::Active { tick } else { 0 },
            stock: r.stock()?,
            incoming: r.stock()?,
            output: r.list(|r| r.ware())?,
            staffed: r.bool()?,
            worker: r.opt()?,
            work_timer: r.u32()?,
            cycles: r.u32()?,
            exhausted: r.bool()?,
            dig: None,
        })
    })?;
    let carriers = r.list(|r| {
        let road = r.u32()?;
        let walker = read_walker(r)?;
        let idx = r.u64()? as usize;
        let job = match r.u8()? {
            0 => CarrierJob::Joining,
            1 => CarrierJob::Idle,
            2 => CarrierJob::ToMiddle,
            3 => CarrierJob::Fetch {
                end: r.end()?,
                good: r.u32()?,
            },
            4 => CarrierJob::Deliver { end: r.end()? },
            _ => return Err(LoadError::Corrupt("carrier job")),
        };
        Ok(Carrier {
            road,
            walker,
            idx,
            job,
            carrying: r.opt()?,
            donkey: r.bool()?,
        })
    })?;
    let workers = r.list(|r| {
        Ok(Worker {
            building: r.u32()?,
            kind: r.kind()?,
            walker: read_walker(r)?,
            state: match r.u8()? {
                0 => WorkerState::Inside,
                1 => WorkerState::GoingOut,
                2 => WorkerState::Working,
                3 => WorkerState::Returning,
                _ => return Err(LoadError::Corrupt("worker state")),
            },
            timer: r.u32()?,
            carrying: r.opt()?.map(ware_at).transpose()?,
            target: r.opt()?,
            prey: r.opt()?,
        })
    })?;
    let mut goods = BTreeMap::new();
    for _ in 0..r.len()? {
        let id = r.u32()?;
        let good = Good {
            ware: r.ware()?,
            flag: r.opt()?,
            dest: r.opt()?,
            next_road: r.opt()?,
            reserved: r.bool()?,
        };
        goods.insert(id, good);
    }
    let mut animals = BTreeMap::new();
    for _ in 0..r.len()? {
        let id = r.u32()?;
        animals.insert(
            id,
            Animal {
                walker: read_walker(r)?,
                hunted: r.bool()?,
                timer: r.u32()?,
            },
        );
    }
    let mut reserved = vec![false; map.len()];
    for n in r.list(|r| r.u32())? {
        *reserved
            .get_mut(n as usize)
            .ok_or(LoadError::Corrupt("reserved node"))? = true;
    }
    let mut world = World {
        seed,
        tick,
        map,
        rng,
        flags,
        roads,
        buildings,
        carriers,
        workers,
        recruits: Vec::new(),
        goods,
        animals,
        reserved,
        hq: r.u32()?,
        ruins: Ruins::default(),
        found: BTreeSet::new(),
        portal_cooldown: 0,
        produced: r.stock()?,
        stock_target: r.stock()?,
        stored: r.stock()?,
        next_good: r.u32()?,
        next_animal: r.u32()?,
    };
    // Optional section 1 (absent from saves made before flag queues): carriers queued at full flags.
    if r.pos < r.data.len() {
        for (f, queue) in r.list(|r| Ok((r.u32()?, r.list(|r| r.u32())?)))? {
            let flag = world
                .flags
                .get_mut(f as usize)
                .ok_or(LoadError::Corrupt("flag queue"))?;
            if queue.is_empty() || !flag.waiting.is_empty() {
                return Err(LoadError::Corrupt("flag queue"));
            }
            flag.waiting = queue;
        }
    }
    // Optional section 2 (absent from saves made before digs): ruins found and dig sites.
    if r.pos < r.data.len() {
        for n in r.list(|r| r.u32())? {
            if !world.found.insert(n) {
                return Err(LoadError::Corrupt("found ruin"));
            }
        }
        for (b, ruin, tier) in r.list(|r| Ok((r.u32()?, r.u32()?, r.u8()?)))? {
            let taken = world
                .buildings
                .iter()
                .any(|x| x.dig.is_some_and(|d| d.ruin == ruin));
            let building = world
                .buildings
                .get_mut(b as usize)
                .ok_or(LoadError::Corrupt("dig site"))?;
            if building.kind != BuildingKind::DigSite
                || building.dig.is_some()
                || taken
                || !world.found.contains(&ruin)
                || !(1..=DigTier::ALL.len() as u8).contains(&tier)
            {
                return Err(LoadError::Corrupt("dig site"));
            }
            building.dig = Some(Dig { ruin, tier });
        }
    }
    // Optional section 3: a trip still cooling down (0 only when a later section follows).
    if r.pos < r.data.len() {
        world.portal_cooldown = r.u32()?;
        let last = r.pos == r.data.len();
        if world.portal_cooldown > PORTAL_COOLDOWN || (last && world.portal_cooldown == 0) {
            return Err(LoadError::Corrupt("portal cooldown"));
        }
    }
    // Optional section 4 (absent from saves made before #39): workers walking in.
    if r.pos < r.data.len() {
        world.recruits = r.list(|r| {
            Ok(Recruit {
                building: r.u32()?,
                walker: read_walker(r)?,
            })
        })?;
        if world.recruits.is_empty() {
            return Err(LoadError::Corrupt("recruits"));
        }
    }
    Ok(world)
}

fn write_map(w: &mut Writer, m: &Map) {
    w.u32(m.w);
    w.u32(m.h);
    for i in 0..m.len() {
        w.i64(m.height[i] as i64);
        w.u8(match m.terrain[i] {
            Terrain::Water => 0,
            Terrain::Grass => 1,
            Terrain::Mountain => 2,
        });
        match m.object[i] {
            Object::None => w.u8(0),
            Object::Tree { age } => {
                w.u8(1);
                w.u32(age);
            }
            Object::Rock { amount } => {
                w.u8(2);
                w.u8(amount);
            }
            Object::Field { age } => {
                w.u8(3);
                w.u32(age);
            }
            Object::Flag(f) => {
                w.u8(4);
                w.u32(f);
            }
            Object::Building(b) => {
                w.u8(5);
                w.u32(b);
            }
        }
        w.opt(m.road[i]);
        let r = m.resource[i];
        w.u8(deposit_index(r.kind));
        w.u8(r.amount);
    }
}

/// The smallest map side a save may have. Loading regenerates the map from the seed to place the
/// ruins (`Ruins::of_loaded`), and `Map::generate` needs room for the start's hill 12 nodes from
/// the centre: smaller maps can make it panic. New games are at least 64 a side.
const MIN_MAP_SIDE: u32 = 25;

/// The largest height, up or down, a save may hold. New maps run from 2 to about 31. Within this
/// bound, the height differences and sums the game compares can't overflow.
pub const MAX_HEIGHT: i32 = 4096;

fn read_map(r: &mut Reader) -> Result<Map, LoadError> {
    let (w, h) = (r.u32()?, r.u32()?);
    if w < MIN_MAP_SIDE || h < MIN_MAP_SIDE || w > 4096 || h > 4096 {
        return Err(LoadError::Corrupt("map size"));
    }
    let n = (w * h) as usize;
    // Every node takes at least five bytes: refuse sizes the data cannot hold before allocating.
    if n > r.data.len() {
        return Err(LoadError::Corrupt("map size"));
    }
    let mut m = Map {
        w,
        h,
        height: Vec::with_capacity(n),
        terrain: Vec::with_capacity(n),
        object: Vec::with_capacity(n).into(),
        road: Vec::with_capacity(n),
        resource: Vec::with_capacity(n),
    };
    for _ in 0..n {
        let height = r.i64()?;
        if !(-MAX_HEIGHT as i64..=MAX_HEIGHT as i64).contains(&height) {
            return Err(LoadError::Corrupt("height"));
        }
        m.height.push(height as i32);
        m.terrain.push(match r.u8()? {
            0 => Terrain::Water,
            1 => Terrain::Grass,
            2 => Terrain::Mountain,
            _ => return Err(LoadError::Corrupt("terrain")),
        });
        m.object.push(match r.u8()? {
            0 => Object::None,
            1 => Object::Tree { age: r.u32()? },
            2 => Object::Rock { amount: r.u8()? },
            3 => Object::Field { age: r.u32()? },
            4 => Object::Flag(r.u32()?),
            5 => Object::Building(r.u32()?),
            _ => return Err(LoadError::Corrupt("map object")),
        });
        m.road.push(r.opt()?);
        let kind = *DEPOSITS
            .get(r.u8()? as usize)
            .ok_or(LoadError::Corrupt("deposit"))?;
        m.resource.push(Resource {
            kind,
            amount: r.u8()?,
        });
    }
    Ok(m)
}

fn write_walker(w: &mut Writer, k: &Walker) {
    w.u32(k.pos);
    w.opt(k.next);
    w.u32(k.step);
    w.u64(k.path.len() as u64);
    for &n in &k.path {
        w.u32(n);
    }
}

fn read_walker(r: &mut Reader) -> Result<Walker, LoadError> {
    let mut k = Walker::new(r.u32()?);
    k.next = r.opt()?;
    k.step = r.u32()?;
    k.path = r.list(|r| r.u32())?.into_iter().collect::<VecDeque<_>>();
    Ok(k)
}

/// Cross-references must point at things that exist, so a damaged save fails here instead of
/// panicking somewhere in the simulation later.
fn validate(w: &World) -> Result<(), LoadError> {
    let bad = |what| Err(LoadError::Corrupt(what));
    let n = w.map.len() as u32;
    let (flags, roads, buildings, carriers, workers) = (
        w.flags.len() as u32,
        w.roads.len() as u32,
        w.buildings.len() as u32,
        w.carriers.len() as u32,
        w.workers.len() as u32,
    );
    let node = |x: u32| x < n;
    let walker =
        |k: &Walker| node(k.pos) && k.next.is_none_or(node) && k.path.iter().all(|&x| node(x));
    for i in 0..n as usize {
        let ok = match w.map.object[i] {
            Object::Flag(f) => f < flags,
            Object::Building(b) => b < buildings,
            _ => true,
        };
        if !ok || w.map.road[i].is_some_and(|r| r >= roads) {
            return bad("map references");
        }
    }
    let mut queued = vec![false; w.carriers.len()];
    for (fi, f) in w.flags.iter().enumerate() {
        for &c in &f.waiting {
            // A queued carrier stands with a good at the end of its road that is this flag.
            let here = |k: &Carrier| match k.job {
                CarrierJob::Deliver { end } => {
                    k.carrying.is_some()
                        && w.roads
                            .get(k.road as usize)
                            .is_some_and(|r| r.ends[end] == fi as u32)
                }
                _ => false,
            };
            if !w.carriers.get(c as usize).is_some_and(here)
                || std::mem::replace(&mut queued[c as usize], true)
            {
                return bad("flag queue");
            }
        }
        if !node(f.node)
            || f.roads.iter().any(|&r| r >= roads)
            || f.goods.iter().any(|g| !w.goods.contains_key(g))
            || f.building.is_some_and(|b| b >= buildings)
        {
            return bad("flag");
        }
    }
    for r in &w.roads {
        if r.path.len() < 2
            || !r.path.iter().all(|&x| node(x))
            || r.ends.iter().any(|&f| f >= flags)
            || r.carrier >= carriers
            || r.donkey.is_some_and(|c| c >= carriers)
        {
            return bad("road");
        }
    }
    for b in &w.buildings {
        if !node(b.node) || b.flag >= flags || b.worker.is_some_and(|k| k >= workers) {
            return bad("building");
        }
    }
    for c in &w.carriers {
        let len = w.roads.get(c.road as usize).map_or(0, |r| r.path.len());
        let job_ok = match c.job {
            CarrierJob::Fetch { good, .. } => w.goods.contains_key(&good),
            _ => true,
        };
        if c.road >= roads
            || c.idx >= len
            || !walker(&c.walker)
            || !job_ok
            || c.carrying.is_some_and(|g| !w.goods.contains_key(&g))
        {
            return bad("carrier");
        }
    }
    for k in &w.workers {
        if k.building >= buildings || !walker(&k.walker) || k.target.is_some_and(|x| !node(x)) {
            return bad("worker");
        }
    }
    // At most one recruit per building, and only for a trade building still waiting for its worker.
    let mut called = vec![false; w.buildings.len()];
    for k in &w.recruits {
        let open = w
            .buildings
            .get(k.building as usize)
            .is_some_and(|b| !b.staffed && b.kind.worker_walks_in());
        let step = k.walker.step < STEP_TICKS;
        if !open
            || !step
            || !walker(&k.walker)
            || std::mem::replace(&mut called[k.building as usize], true)
        {
            return bad("recruit");
        }
    }
    for g in w.goods.values() {
        if g.flag.is_some_and(|f| f >= flags)
            || g.dest.is_some_and(|b| b >= buildings)
            || g.next_road.is_some_and(|r| r >= roads)
        {
            return bad("good");
        }
    }
    if w.animals.values().any(|a| !walker(&a.walker)) {
        return bad("animal");
    }
    if w.hq >= buildings || w.reserved.len() != n as usize {
        return bad("headquarters");
    }
    Ok(())
}

// ------------------------------------------------------------- enum codes

/// Deposits in the order saves store them. Like `Ware::ALL` and `BuildingKind::ALL`, only append
/// (the `enum_tables_only_grow_at_the_end` test pins the order).
pub const DEPOSITS: [Deposit; 6] = [
    Deposit::None,
    Deposit::Fish,
    Deposit::Coal,
    Deposit::Iron,
    Deposit::Gold,
    Deposit::Granite,
];

fn deposit_index(d: Deposit) -> u8 {
    DEPOSITS
        .iter()
        .position(|&x| x == d)
        .expect("every deposit is listed") as u8
}

fn kind_index(k: BuildingKind) -> u32 {
    BuildingKind::ALL
        .iter()
        .position(|&x| x == k)
        .expect("every kind is listed") as u32
}

fn ware_at(i: u32) -> Result<Ware, LoadError> {
    Ware::ALL
        .get(i as usize)
        .copied()
        .ok_or(LoadError::Corrupt("ware"))
}

// ------------------------------------------------------------- primitives

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u64(&mut self, mut v: u64) {
        loop {
            let byte = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.0.push(byte);
                return;
            }
            self.0.push(byte | 0x80);
        }
    }

    fn u32(&mut self, v: u32) {
        self.u64(v as u64);
    }

    fn i64(&mut self, v: i64) {
        self.u64(((v << 1) ^ (v >> 63)) as u64);
    }

    fn bool(&mut self, v: bool) {
        self.u8(v as u8);
    }

    /// `None` as 0, `Some(v)` as `v + 1`.
    fn opt(&mut self, v: Option<u32>) {
        self.u64(v.map_or(0, |v| v as u64 + 1));
    }

    fn stock(&mut self, s: &Stock) {
        for &v in &s.0 {
            self.u32(v);
        }
    }

    fn list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Writer, &T)) {
        self.u64(items.len() as u64);
        for it in items {
            each(self, it);
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> Result<u8, LoadError> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or(LoadError::Corrupt("cut short"))?;
        self.pos += 1;
        Ok(b)
    }

    fn u64(&mut self) -> Result<u64, LoadError> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.u8()?;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(LoadError::Corrupt("number too long"))
    }

    fn u32(&mut self) -> Result<u32, LoadError> {
        u32::try_from(self.u64()?).map_err(|_| LoadError::Corrupt("number out of range"))
    }

    fn i64(&mut self) -> Result<i64, LoadError> {
        let v = self.u64()?;
        Ok((v >> 1) as i64 ^ -((v & 1) as i64))
    }

    fn bool(&mut self) -> Result<bool, LoadError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(LoadError::Corrupt("flag byte")),
        }
    }

    fn opt(&mut self) -> Result<Option<u32>, LoadError> {
        match self.u64()? {
            0 => Ok(None),
            v => u32::try_from(v - 1)
                .map(Some)
                .map_err(|_| LoadError::Corrupt("number out of range")),
        }
    }

    /// A list length, checked against what is left (every item takes at least one byte).
    fn len(&mut self) -> Result<usize, LoadError> {
        let n = self.u64()?;
        if n > (self.data.len() - self.pos) as u64 {
            return Err(LoadError::Corrupt("list length"));
        }
        Ok(n as usize)
    }

    fn list<T>(
        &mut self,
        mut each: impl FnMut(&mut Self) -> Result<T, LoadError>,
    ) -> Result<Vec<T>, LoadError> {
        let n = self.len()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(each(self)?);
        }
        Ok(out)
    }

    fn stock(&mut self) -> Result<Stock, LoadError> {
        let mut s = Stock::ZERO;
        for v in &mut s.0 {
            *v = self.u32()?;
        }
        Ok(s)
    }

    fn ware(&mut self) -> Result<Ware, LoadError> {
        ware_at(self.u32()?)
    }

    fn kind(&mut self) -> Result<BuildingKind, LoadError> {
        BuildingKind::ALL
            .get(self.u32()? as usize)
            .copied()
            .ok_or(LoadError::Corrupt("building kind"))
    }

    /// A road end: 0 or 1.
    fn end(&mut self) -> Result<usize, LoadError> {
        match self.u64()? {
            e @ (0 | 1) => Ok(e as usize),
            _ => Err(LoadError::Corrupt("road end")),
        }
    }
}

/// FNV-1a over bytes, to catch damaged saves.
fn fnv(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
