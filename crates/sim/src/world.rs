//! The economy: flags, roads, carriers, goods, buildings and their workers.
//!
//! Core rules (classic "road economy"):
//! * Roads connect flags. Each road has exactly one carrier shuttling goods between its two flags.
//! * A flag holds at most `FLAG_CAPACITY` goods, so traffic jams are real.
//! * Every good knows its destination building and picks its next road with Dijkstra over the flag graph.
//! * Buildings request inputs; a dispatcher matches requests with free goods or headquarters stock.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use crate::map::*;
use crate::rng::Rng;

pub const TICKS_PER_SECOND: u32 = 20;
/// Ticks to walk from one node to the next.
pub const STEP_TICKS: u32 = 6;
pub const FLAG_CAPACITY: usize = 8;
pub const BUILD_TICKS: u32 = 120;
/// A producer stops working when this many finished goods wait inside.
pub const OUTPUT_CAP: usize = 3;
pub const UNREACHABLE: u32 = u32::MAX;
const NO_PARENT: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Ware {
    Log,
    Plank,
    Stone,
}

impl Ware {
    pub const ALL: [Ware; 3] = [Ware::Log, Ware::Plank, Ware::Stone];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Ware::Log => "Logs",
            Ware::Plank => "Planks",
            Ware::Stone => "Stones",
        }
    }
}

pub type Stock = [u32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BuildingKind {
    Headquarters,
    Woodcutter,
    Forester,
    Quarry,
    Sawmill,
}

impl BuildingKind {
    pub const PLACEABLE: [BuildingKind; 4] =
        [BuildingKind::Woodcutter, BuildingKind::Forester, BuildingKind::Quarry, BuildingKind::Sawmill];

    pub fn name(self) -> &'static str {
        match self {
            BuildingKind::Headquarters => "Headquarters",
            BuildingKind::Woodcutter => "Woodcutter",
            BuildingKind::Forester => "Forester",
            BuildingKind::Quarry => "Quarry",
            BuildingKind::Sawmill => "Sawmill",
        }
    }

    pub fn cost(self) -> Stock {
        match self {
            BuildingKind::Headquarters => [0, 0, 0],
            BuildingKind::Woodcutter | BuildingKind::Forester | BuildingKind::Quarry => [0, 2, 0],
            BuildingKind::Sawmill => [0, 2, 2],
        }
    }

    /// How many of each input the building wants to keep in stock.
    pub fn input_capacity(self) -> Stock {
        match self {
            BuildingKind::Sawmill => [4, 0, 0],
            _ => [0, 0, 0],
        }
    }

    pub fn has_field_worker(self) -> bool {
        matches!(self, BuildingKind::Woodcutter | BuildingKind::Forester | BuildingKind::Quarry)
    }

    /// (search radius, work ticks, rest ticks) for workers that go out into the field.
    fn field_params(self) -> (u32, u32, u32) {
        match self {
            BuildingKind::Woodcutter => (7, 50, 30),
            BuildingKind::Forester => (5, 40, 50),
            BuildingKind::Quarry => (7, 70, 30),
            _ => (0, 0, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildState {
    Construction { delivered: Stock, progress: u32 },
    Active,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub kind: BuildingKind,
    pub node: NodeId,
    pub flag: u32,
    pub state: BuildState,
    /// Inputs waiting to be processed (or warehouse stock for the headquarters).
    pub stock: Stock,
    /// Goods already on their way here.
    pub incoming: Stock,
    /// Finished goods waiting to be put on the flag.
    pub output: Vec<Ware>,
    pub worker: Option<u32>,
    pub work_timer: u32,
}

impl Building {
    pub fn is_active(&self) -> bool {
        self.state == BuildState::Active
    }

    /// Outstanding request for `w` that nobody is delivering yet.
    pub fn demand(&self, w: Ware) -> u32 {
        let i = w.idx();
        match &self.state {
            BuildState::Construction { delivered, .. } => {
                self.kind.cost()[i].saturating_sub(delivered[i] + self.incoming[i])
            }
            BuildState::Active => self.kind.input_capacity()[i].saturating_sub(self.stock[i] + self.incoming[i]),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Flag {
    pub node: NodeId,
    pub goods: Vec<u32>,
    pub roads: Vec<u32>,
    pub building: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Road {
    /// Nodes from `ends[0]`'s flag to `ends[1]`'s flag, inclusive.
    pub path: Vec<NodeId>,
    pub ends: [u32; 2],
    pub carrier: u32,
}

#[derive(Clone, Debug)]
pub struct Good {
    pub ware: Ware,
    /// Flag the good is lying at (None while carried).
    pub flag: Option<u32>,
    pub dest: Option<u32>,
    pub next_road: Option<u32>,
    /// A carrier is on its way to pick this good up.
    pub reserved: bool,
}

#[derive(Clone, Debug)]
pub struct Walker {
    pub pos: NodeId,
    pub next: Option<NodeId>,
    /// Ticks spent on the current step towards `next`.
    pub step: u32,
    pub path: VecDeque<NodeId>,
}

impl Walker {
    pub fn new(pos: NodeId) -> Self {
        Walker { pos, next: None, step: 0, path: VecDeque::new() }
    }

    fn set_path(&mut self, path: Vec<NodeId>) {
        self.path = path.into();
        self.next = self.path.pop_front();
        self.step = 0;
    }

    fn stop(&mut self) {
        self.next = None;
        self.path.clear();
        self.step = 0;
    }

    /// Advance one tick. Returns true when standing still (arrived).
    fn tick(&mut self) -> bool {
        if let Some(n) = self.next {
            self.step += 1;
            if self.step >= STEP_TICKS {
                self.pos = n;
                self.step = 0;
                self.next = self.path.pop_front();
            }
        }
        self.next.is_none()
    }

    pub fn is_moving(&self) -> bool {
        self.next.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarrierJob {
    Idle,
    ToMiddle,
    Fetch { end: usize, good: u32 },
    Deliver { end: usize },
}

#[derive(Clone, Debug)]
pub struct Carrier {
    pub road: u32,
    pub walker: Walker,
    /// Index into the road path where the carrier last stopped.
    pub idx: usize,
    pub job: CarrierJob,
    pub carrying: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerState {
    Inside,
    GoingOut,
    Working,
    Returning,
}

#[derive(Clone, Debug)]
pub struct Worker {
    pub building: u32,
    pub kind: BuildingKind,
    pub walker: Walker,
    pub state: WorkerState,
    pub timer: u32,
    pub carrying: Option<Ware>,
    pub target: Option<NodeId>,
}

/// Player input. In a lockstep multiplayer game these are the only things sent over the network.
#[derive(Clone, Debug)]
pub enum Command {
    PlaceFlag(NodeId),
    BuildRoad { from: NodeId, to: NodeId },
    PlaceBuilding(BuildingKind, NodeId),
}

pub struct World {
    pub tick: u64,
    pub map: Map,
    pub rng: Rng,
    pub flags: Vec<Flag>,
    pub roads: Vec<Road>,
    pub buildings: Vec<Building>,
    pub carriers: Vec<Carrier>,
    pub workers: Vec<Worker>,
    /// BTreeMap (not HashMap) so iteration order is deterministic.
    pub goods: BTreeMap<u32, Good>,
    /// Nodes a worker is heading to (tree to cut, spot to plant...).
    pub reserved: Vec<bool>,
    pub hq: u32,
    pub produced: Stock,
    next_good: u32,
}

impl World {
    pub fn new(seed: u64) -> World {
        let map = Map::generate(64, 64, seed);
        let n = map.len();
        let mut world = World {
            tick: 0,
            map,
            rng: Rng::new(seed.wrapping_add(1)),
            flags: Vec::new(),
            roads: Vec::new(),
            buildings: Vec::new(),
            carriers: Vec::new(),
            workers: Vec::new(),
            goods: BTreeMap::new(),
            reserved: vec![false; n],
            hq: 0,
            produced: [0; 3],
            next_good: 0,
        };
        let center = world.map.node(world.map.w / 2, world.map.h / 2);
        let spot = (0..n as NodeId)
            .filter(|&i| world.can_place_building(i))
            .min_by_key(|&i| (world.map.dist(i, center), i))
            .expect("no space for headquarters");
        let hq = world.place_building(BuildingKind::Headquarters, spot);
        let b = &mut world.buildings[hq as usize];
        b.state = BuildState::Active;
        b.stock = [0, 24, 16];
        world.hq = hq;
        world
    }

    // ---------------------------------------------------------------- queries

    pub fn flag_at(&self, n: NodeId) -> Option<u32> {
        match self.map.object[n as usize] {
            Object::Flag(f) => Some(f),
            _ => None,
        }
    }

    pub fn hq_flag(&self) -> u32 {
        self.buildings[self.hq as usize].flag
    }

    /// A flag may go here (possibly splitting a road).
    pub fn can_place_flag(&self, n: NodeId) -> bool {
        self.flag_spot_ok(n, true)
    }

    fn flag_spot_ok(&self, n: NodeId, allow_road: bool) -> bool {
        let m = &self.map;
        let i = n as usize;
        m.is_interior(n)
            && m.terrain[i] != Terrain::Water
            && m.object[i] == Object::None
            && (allow_road || m.road[i].is_none())
            && !self.reserved[i]
            && m.neighbors(n).all(|nb| !matches!(m.object[nb as usize], Object::Flag(_)))
    }

    pub fn can_place_building(&self, n: NodeId) -> bool {
        let m = &self.map;
        let i = n as usize;
        if !m.is_interior(n)
            || m.terrain[i] != Terrain::Grass
            || m.object[i] != Object::None
            || m.road[i].is_some()
            || self.reserved[i]
        {
            return false;
        }
        for nb in m.neighbors(n) {
            let j = nb as usize;
            if (m.height[j] - m.height[i]).abs() > 2
                || m.terrain[j] == Terrain::Water
                || matches!(m.object[j], Object::Building(_))
            {
                return false;
            }
        }
        let f = m.neighbor(n, SE).unwrap();
        match m.object[f as usize] {
            Object::Flag(fid) => self.flags[fid as usize].building.is_none(),
            _ => self.flag_spot_ok(f, true),
        }
    }

    /// Shortest legal road from the flag at `from` to `to` (excluding `from`, including `to`).
    pub fn find_road_path(&self, from: NodeId, to: NodeId) -> Option<Vec<NodeId>> {
        if from == to || self.flag_at(from).is_none() {
            return None;
        }
        if self.flag_at(to).is_none() && !self.flag_spot_ok(to, true) {
            return None;
        }
        let m = &self.map;
        let passable = |n: NodeId| {
            let i = n as usize;
            n == to || (m.terrain[i] != Terrain::Water && m.object[i] == Object::None && m.road[i].is_none())
        };
        let (parent, _) = self.bfs(from, 40, passable, Some(to));
        path_from(&parent, from, to)
    }

    /// Dijkstra over the flag graph. Returns (distance, road used to arrive) per flag.
    /// `via[f]` is therefore the next road a good at `f` should take to reach `src`.
    pub fn flag_dijkstra(&self, src: u32) -> (Vec<u32>, Vec<Option<u32>>) {
        let n = self.flags.len();
        let mut dist = vec![UNREACHABLE; n];
        let mut via = vec![None; n];
        let mut heap = BinaryHeap::new();
        dist[src as usize] = 0;
        heap.push(Reverse((0u32, src)));
        while let Some(Reverse((d, f))) = heap.pop() {
            if d > dist[f as usize] {
                continue;
            }
            for &r in &self.flags[f as usize].roads {
                let road = &self.roads[r as usize];
                let other = if road.ends[0] == f { road.ends[1] } else { road.ends[0] };
                // Length plus a congestion penalty, so goods avoid jammed flags.
                let w = (road.path.len() as u32 - 1) * 2 + self.flags[other as usize].goods.len() as u32;
                let nd = d + w;
                if nd < dist[other as usize] {
                    dist[other as usize] = nd;
                    via[other as usize] = Some(r);
                    heap.push(Reverse((nd, other)));
                }
            }
        }
        (dist, via)
    }

    pub fn connected_to_hq(&self, flag: u32) -> bool {
        self.flag_dijkstra(self.hq_flag()).0[flag as usize] != UNREACHABLE
    }

    /// Breadth-first search over nodes. Returns parent links and visit order.
    fn bfs(
        &self,
        start: NodeId,
        max_depth: u32,
        passable: impl Fn(NodeId) -> bool,
        stop_at: Option<NodeId>,
    ) -> (Vec<u32>, Vec<NodeId>) {
        let n = self.map.len();
        let mut parent = vec![NO_PARENT; n];
        let mut depth = vec![0u32; n];
        let mut order = vec![start];
        parent[start as usize] = start;
        let mut head = 0;
        while head < order.len() {
            let cur = order[head];
            head += 1;
            if Some(cur) == stop_at {
                break;
            }
            if depth[cur as usize] >= max_depth {
                continue;
            }
            for nb in self.map.neighbors(cur) {
                if parent[nb as usize] == NO_PARENT && passable(nb) {
                    parent[nb as usize] = cur;
                    depth[nb as usize] = depth[cur as usize] + 1;
                    order.push(nb);
                }
            }
        }
        (parent, order)
    }

    // --------------------------------------------------------------- commands

    pub fn apply(&mut self, cmd: Command) -> Result<(), &'static str> {
        match cmd {
            Command::PlaceFlag(n) => {
                if !self.flag_spot_ok(n, true) {
                    return Err("Can't place a flag here (too close to another flag?)");
                }
                match self.map.road[n as usize] {
                    Some(r) => {
                        self.split_road(r, n);
                    }
                    None => {
                        self.place_flag(n);
                    }
                }
                Ok(())
            }
            Command::BuildRoad { from, to } => {
                let tail = self.find_road_path(from, to).ok_or("No valid road path")?;
                let fa = self.flag_at(from).unwrap();
                let fb = match self.flag_at(to) {
                    Some(f) => f,
                    None => match self.map.road[to as usize] {
                        Some(r) => self.split_road(r, to),
                        None => self.place_flag(to),
                    },
                };
                let mut path = Vec::with_capacity(tail.len() + 1);
                path.push(from);
                path.extend(tail);
                self.add_road(path, fa, fb);
                Ok(())
            }
            Command::PlaceBuilding(kind, n) => {
                if kind == BuildingKind::Headquarters {
                    return Err("Only one headquarters");
                }
                if !self.can_place_building(n) {
                    return Err("Can't build here");
                }
                self.place_building(kind, n);
                Ok(())
            }
        }
    }

    fn place_flag(&mut self, n: NodeId) -> u32 {
        let id = self.flags.len() as u32;
        self.flags.push(Flag { node: n, goods: Vec::new(), roads: Vec::new(), building: None });
        self.map.object[n as usize] = Object::Flag(id);
        id
    }

    fn place_building(&mut self, kind: BuildingKind, n: NodeId) -> u32 {
        let f = self.map.neighbor(n, SE).unwrap();
        let fid = match self.flag_at(f) {
            Some(id) => id,
            None => match self.map.road[f as usize] {
                Some(r) => self.split_road(r, f),
                None => self.place_flag(f),
            },
        };
        let id = self.buildings.len() as u32;
        self.flags[fid as usize].building = Some(id);
        self.map.object[n as usize] = Object::Building(id);
        self.buildings.push(Building {
            kind,
            node: n,
            flag: fid,
            state: BuildState::Construction { delivered: [0; 3], progress: 0 },
            stock: [0; 3],
            incoming: [0; 3],
            output: Vec::new(),
            worker: None,
            work_timer: 0,
        });
        id
    }

    fn add_road(&mut self, path: Vec<NodeId>, fa: u32, fb: u32) -> u32 {
        let rid = self.roads.len() as u32;
        for &n in &path[1..path.len() - 1] {
            self.map.road[n as usize] = Some(rid);
        }
        self.flags[fa as usize].roads.push(rid);
        self.flags[fb as usize].roads.push(rid);
        let mid = path.len() / 2;
        let cid = self.carriers.len() as u32;
        self.carriers.push(Carrier {
            road: rid,
            walker: Walker::new(path[mid]),
            idx: mid,
            job: CarrierJob::Idle,
            carrying: None,
        });
        self.roads.push(Road { path, ends: [fa, fb], carrier: cid });
        rid
    }

    /// Put a flag in the middle of a road: the road becomes two roads, each with its own carrier.
    fn split_road(&mut self, r: u32, n: NodeId) -> u32 {
        let ri = r as usize;
        let old = self.roads[ri].path.clone();
        let k = old.iter().position(|&x| x == n).expect("node not on road");
        let [a, b] = self.roads[ri].ends;
        self.map.road[n as usize] = None;
        let f = self.place_flag(n);
        let r2 = self.roads.len() as u32;
        for &x in &old[k + 1..old.len() - 1] {
            self.map.road[x as usize] = Some(r2);
        }
        if let Some(slot) = self.flags[b as usize].roads.iter_mut().find(|x| **x == r) {
            *slot = r2;
        }
        self.flags[f as usize].roads = vec![r, r2];
        self.roads[ri].path = old[..=k].to_vec();
        self.roads[ri].ends = [a, f];

        // Cancel whatever the old carrier was doing; a carried good is dropped at the new flag.
        let ci = self.roads[ri].carrier as usize;
        if let CarrierJob::Fetch { good, .. } = self.carriers[ci].job {
            if let Some(g) = self.goods.get_mut(&good) {
                g.reserved = false;
            }
        }
        if let Some(gid) = self.carriers[ci].carrying.take() {
            self.flags[f as usize].goods.push(gid);
            let g = self.goods.get_mut(&gid).unwrap();
            g.flag = Some(f);
            g.reserved = false;
            g.next_road = None;
        }
        let new_ci = self.carriers.len() as u32;
        let seg2 = old[k..].to_vec();
        let c = &mut self.carriers[ci];
        c.walker.stop();
        c.job = CarrierJob::Idle;
        let pi = old.iter().position(|&x| x == c.walker.pos).unwrap_or(k);
        let new_carrier = if pi <= k {
            // Old carrier stays on the first half; a new one takes the second half.
            c.idx = pi;
            let mid = seg2.len() / 2;
            self.roads.push(Road { path: seg2.clone(), ends: [f, b], carrier: new_ci });
            Carrier { road: r2, walker: Walker::new(seg2[mid]), idx: mid, job: CarrierJob::Idle, carrying: None }
        } else {
            c.road = r2;
            c.idx = pi - k;
            self.roads.push(Road { path: seg2, ends: [f, b], carrier: ci as u32 });
            self.roads[ri].carrier = new_ci;
            let mid = (k + 1) / 2;
            Carrier { road: r, walker: Walker::new(old[mid]), idx: mid, job: CarrierJob::Idle, carrying: None }
        };
        self.carriers.push(new_carrier);
        for fl in [a, b, f] {
            self.reroute_flag(fl);
        }
        f
    }

    // ------------------------------------------------------------- simulation

    pub fn tick(&mut self) {
        self.tick += 1;
        self.grow_trees();
        for b in 0..self.buildings.len() {
            self.update_building(b);
        }
        for w in 0..self.workers.len() {
            self.update_worker(w);
        }
        for c in 0..self.carriers.len() {
            self.update_carrier(c);
        }
        if self.tick % 4 == 0 {
            self.dispatch();
        }
    }

    fn grow_trees(&mut self) {
        for o in &mut self.map.object {
            if let Object::Tree { age } = o {
                if *age < TREE_MATURE {
                    *age += 1;
                }
            }
        }
    }

    fn update_building(&mut self, b: usize) {
        let kind = self.buildings[b].kind;
        match self.buildings[b].state {
            BuildState::Construction { delivered, progress } => {
                if delivered == kind.cost() {
                    let progress = progress + 1;
                    if progress >= BUILD_TICKS {
                        self.buildings[b].state = BuildState::Active;
                        self.on_completed(b);
                    } else {
                        self.buildings[b].state = BuildState::Construction { delivered, progress };
                    }
                }
            }
            BuildState::Active => {
                let fid = self.buildings[b].flag;
                if !self.buildings[b].output.is_empty() && self.flags[fid as usize].goods.len() < FLAG_CAPACITY {
                    let ware = self.buildings[b].output.remove(0);
                    self.spawn_good(ware, fid, None);
                }
                if kind == BuildingKind::Sawmill {
                    let bl = &mut self.buildings[b];
                    if bl.work_timer > 0 {
                        bl.work_timer -= 1;
                        if bl.work_timer == 0 {
                            bl.output.push(Ware::Plank);
                            self.produced[Ware::Plank.idx()] += 1;
                        }
                    } else if bl.stock[Ware::Log.idx()] > 0 && bl.output.len() < OUTPUT_CAP {
                        bl.stock[Ware::Log.idx()] -= 1;
                        bl.work_timer = 80;
                    }
                }
            }
        }
    }

    fn on_completed(&mut self, b: usize) {
        let kind = self.buildings[b].kind;
        if kind.has_field_worker() {
            let wid = self.workers.len() as u32;
            self.workers.push(Worker {
                building: b as u32,
                kind,
                walker: Walker::new(self.buildings[b].node),
                state: WorkerState::Inside,
                timer: 20,
                carrying: None,
                target: None,
            });
            self.buildings[b].worker = Some(wid);
        }
    }

    fn update_worker(&mut self, wi: usize) {
        let arrived = self.workers[wi].walker.tick();
        let b = self.workers[wi].building as usize;
        let kind = self.workers[wi].kind;
        let home = self.buildings[b].node;
        let (radius, work_ticks, rest_ticks) = kind.field_params();
        match self.workers[wi].state {
            WorkerState::Inside => {
                if self.workers[wi].timer > 0 {
                    self.workers[wi].timer -= 1;
                    return;
                }
                if self.buildings[b].output.len() >= OUTPUT_CAP {
                    return;
                }
                match self.find_target(kind, home, radius) {
                    Some((target, path)) => {
                        self.reserved[target as usize] = true;
                        let w = &mut self.workers[wi];
                        w.target = Some(target);
                        w.walker.set_path(path);
                        w.state = WorkerState::GoingOut;
                    }
                    None => self.workers[wi].timer = rest_ticks * 3,
                }
            }
            WorkerState::GoingOut => {
                if arrived {
                    let w = &mut self.workers[wi];
                    w.state = WorkerState::Working;
                    w.timer = work_ticks;
                }
            }
            WorkerState::Working => {
                if self.workers[wi].timer > 0 {
                    self.workers[wi].timer -= 1;
                    return;
                }
                let t = self.workers[wi].target.take().unwrap();
                let ti = t as usize;
                self.reserved[ti] = false;
                let carrying = match kind {
                    BuildingKind::Woodcutter => {
                        if matches!(self.map.object[ti], Object::Tree { .. }) {
                            self.map.object[ti] = Object::None;
                            Some(Ware::Log)
                        } else {
                            None
                        }
                    }
                    BuildingKind::Quarry => match self.map.object[ti] {
                        Object::Rock { amount } => {
                            self.map.object[ti] =
                                if amount <= 1 { Object::None } else { Object::Rock { amount: amount - 1 } };
                            Some(Ware::Stone)
                        }
                        _ => None,
                    },
                    BuildingKind::Forester => {
                        if self.map.object[ti] == Object::None && self.map.road[ti].is_none() {
                            self.map.object[ti] = Object::Tree { age: 0 };
                        }
                        None
                    }
                    _ => None,
                };
                let path = self.walk_path(t, home);
                let w = &mut self.workers[wi];
                w.carrying = carrying;
                w.walker.set_path(path);
                w.state = WorkerState::Returning;
            }
            WorkerState::Returning => {
                if arrived {
                    let w = &mut self.workers[wi];
                    w.state = WorkerState::Inside;
                    w.timer = rest_ticks;
                    if let Some(ware) = w.carrying.take() {
                        self.buildings[b].output.push(ware);
                        self.produced[ware.idx()] += 1;
                    }
                }
            }
        }
    }

    fn find_target(&mut self, kind: BuildingKind, home: NodeId, radius: u32) -> Option<(NodeId, Vec<NodeId>)> {
        let (parent, candidates) = {
            let m = &self.map;
            let reserved = &self.reserved;
            let walkable =
                |n: NodeId| m.terrain[n as usize] != Terrain::Water && !matches!(m.object[n as usize], Object::Building(_));
            let (parent, order) = self.bfs(home, radius, walkable, None);
            let ok = |n: NodeId| {
                let i = n as usize;
                if reserved[i] {
                    return false;
                }
                match kind {
                    BuildingKind::Woodcutter => matches!(m.object[i], Object::Tree { age } if age >= TREE_MATURE),
                    BuildingKind::Quarry => matches!(m.object[i], Object::Rock { .. }),
                    BuildingKind::Forester => {
                        m.dist(n, home) >= 2
                            && m.terrain[i] == Terrain::Grass
                            && m.object[i] == Object::None
                            && m.road[i].is_none()
                            && m.neighbors(n)
                                .all(|nb| !matches!(m.object[nb as usize], Object::Building(_) | Object::Flag(_)))
                    }
                    _ => false,
                }
            };
            let candidates: Vec<NodeId> = if kind == BuildingKind::Forester {
                order.into_iter().skip(1).filter(|&n| ok(n)).collect()
            } else {
                order.into_iter().skip(1).find(|&n| ok(n)).into_iter().collect()
            };
            (parent, candidates)
        };
        if candidates.is_empty() {
            return None;
        }
        let target = candidates[self.rng.range(candidates.len() as u32) as usize];
        path_from(&parent, home, target).map(|p| (target, p))
    }

    fn walk_path(&self, from: NodeId, to: NodeId) -> Vec<NodeId> {
        let m = &self.map;
        let walkable = |n: NodeId| {
            n == to
                || (m.terrain[n as usize] != Terrain::Water && !matches!(m.object[n as usize], Object::Building(_)))
        };
        let (parent, _) = self.bfs(from, 64, walkable, Some(to));
        path_from(&parent, from, to).unwrap_or_else(|| vec![to])
    }

    fn update_carrier(&mut self, ci: usize) {
        if !self.carriers[ci].walker.tick() {
            return;
        }
        let rid = self.carriers[ci].road;
        let len = self.roads[rid as usize].path.len();
        let end_idx = |e: usize| if e == 0 { 0 } else { len - 1 };
        match self.carriers[ci].job {
            CarrierJob::ToMiddle => {
                self.carriers[ci].idx = len / 2;
                self.carriers[ci].job = CarrierJob::Idle;
                self.carrier_look_for_work(ci);
            }
            CarrierJob::Idle => self.carrier_look_for_work(ci),
            CarrierJob::Fetch { end, good } => {
                let f = self.roads[rid as usize].ends[end];
                self.flags[f as usize].goods.retain(|&g| g != good);
                if let Some(g) = self.goods.get_mut(&good) {
                    g.flag = None;
                }
                let c = &mut self.carriers[ci];
                c.idx = end_idx(end);
                c.carrying = Some(good);
                c.job = CarrierJob::Deliver { end: 1 - end };
                self.carrier_walk_to(ci, end_idx(1 - end));
            }
            CarrierJob::Deliver { end } => {
                let f = self.roads[rid as usize].ends[end];
                self.carriers[ci].idx = end_idx(end);
                let Some(gid) = self.carriers[ci].carrying else {
                    self.carriers[ci].job = CarrierJob::Idle;
                    return;
                };
                let dest_flag = self.goods[&gid].dest.map(|d| self.buildings[d as usize].flag);
                if dest_flag == Some(f) {
                    self.carriers[ci].carrying = None;
                    self.carriers[ci].job = CarrierJob::Idle;
                    self.deliver(gid);
                    self.carrier_look_for_work(ci);
                } else if self.flags[f as usize].goods.len() < FLAG_CAPACITY {
                    self.carriers[ci].carrying = None;
                    self.carriers[ci].job = CarrierJob::Idle;
                    self.put_good_on_flag(gid, f);
                    self.carrier_look_for_work(ci);
                } else if let Some(other) = self.flags[f as usize].goods.iter().copied().find(|g| {
                    let g = &self.goods[g];
                    g.next_road == Some(rid) && !g.reserved
                }) {
                    // Flag is full but something wants to travel back: swap goods (prevents deadlock).
                    self.flags[f as usize].goods.retain(|&g| g != other);
                    self.goods.get_mut(&other).unwrap().flag = None;
                    self.put_good_on_flag(gid, f);
                    self.carriers[ci].carrying = Some(other);
                    self.carriers[ci].job = CarrierJob::Deliver { end: 1 - end };
                    self.carrier_walk_to(ci, end_idx(1 - end));
                }
                // else: wait at the full flag.
            }
        }
    }

    fn carrier_look_for_work(&mut self, ci: usize) {
        let rid = self.carriers[ci].road;
        let road = &self.roads[rid as usize];
        let len = road.path.len();
        let idx = self.carriers[ci].idx;
        let order = if idx * 2 <= len - 1 { [0, 1] } else { [1, 0] };
        for e in order {
            let f = road.ends[e];
            let found = self.flags[f as usize].goods.iter().copied().find(|g| {
                let g = &self.goods[g];
                g.next_road == Some(rid) && !g.reserved
            });
            if let Some(gid) = found {
                self.goods.get_mut(&gid).unwrap().reserved = true;
                self.carriers[ci].job = CarrierJob::Fetch { end: e, good: gid };
                self.carrier_walk_to(ci, if e == 0 { 0 } else { len - 1 });
                return;
            }
        }
        if idx != len / 2 {
            self.carriers[ci].job = CarrierJob::ToMiddle;
            self.carrier_walk_to(ci, len / 2);
        }
    }

    fn carrier_walk_to(&mut self, ci: usize, target: usize) {
        let c = &self.carriers[ci];
        let path = &self.roads[c.road as usize].path;
        let from = c.idx;
        let nodes: Vec<NodeId> = if target > from {
            path[from + 1..=target].to_vec()
        } else {
            path[target..from].iter().rev().copied().collect()
        };
        self.carriers[ci].walker.set_path(nodes);
    }

    fn spawn_good(&mut self, ware: Ware, flag: u32, dest: Option<u32>) -> u32 {
        let id = self.next_good;
        self.next_good += 1;
        self.goods.insert(id, Good { ware, flag: None, dest, next_road: None, reserved: false });
        self.put_good_on_flag(id, flag);
        id
    }

    fn put_good_on_flag(&mut self, gid: u32, f: u32) {
        self.flags[f as usize].goods.push(gid);
        let next = self.route(gid, f);
        let g = self.goods.get_mut(&gid).unwrap();
        g.flag = Some(f);
        g.reserved = false;
        g.next_road = next;
    }

    fn route(&self, gid: u32, at: u32) -> Option<u32> {
        let dest = self.goods[&gid].dest?;
        let df = self.buildings[dest as usize].flag;
        if df == at {
            return None;
        }
        self.flag_dijkstra(df).1[at as usize]
    }

    fn reroute_flag(&mut self, f: u32) {
        for gid in self.flags[f as usize].goods.clone() {
            if !self.goods[&gid].reserved {
                let next = self.route(gid, f);
                self.goods.get_mut(&gid).unwrap().next_road = next;
            }
        }
    }

    fn deliver(&mut self, gid: u32) {
        let g = self.goods.remove(&gid).unwrap();
        let Some(b) = g.dest else { return };
        let i = g.ware.idx();
        let bl = &mut self.buildings[b as usize];
        match &mut bl.state {
            BuildState::Construction { delivered, .. } => delivered[i] += 1,
            BuildState::Active => bl.stock[i] += 1,
        }
        bl.incoming[i] = bl.incoming[i].saturating_sub(1);
    }

    /// Match free goods and headquarters stock with building requests, and refresh routes.
    fn dispatch(&mut self) {
        let mut cache: BTreeMap<u32, (Vec<u32>, Vec<Option<u32>>)> = BTreeMap::new();

        let free: Vec<u32> =
            self.goods.iter().filter(|(_, g)| g.flag.is_some() && !g.reserved).map(|(&id, _)| id).collect();
        for gid in free {
            let (ware, f, mut dest) = {
                let g = &self.goods[&gid];
                (g.ware, g.flag.unwrap(), g.dest)
            };
            // Goods without a consumer (or just heading to storage) look for a building that needs them.
            let flexible = dest.map_or(true, |d| d == self.hq);
            if flexible {
                let dist = &cache.entry(f).or_insert_with(|| self.flag_dijkstra(f)).0;
                let mut best: Option<(u32, u32)> = None;
                for (bi, b) in self.buildings.iter().enumerate() {
                    if bi as u32 == self.hq || b.demand(ware) == 0 {
                        continue;
                    }
                    let d = dist[b.flag as usize];
                    if d != UNREACHABLE && best.map_or(true, |(bd, _)| d < bd) {
                        best = Some((d, bi as u32));
                    }
                }
                if let Some((_, bi)) = best {
                    self.buildings[bi as usize].incoming[ware.idx()] += 1;
                    dest = Some(bi);
                } else if dest.is_none() && dist[self.hq_flag() as usize] != UNREACHABLE {
                    dest = Some(self.hq);
                }
                self.goods.get_mut(&gid).unwrap().dest = dest;
            }
            if let Some(d) = dest {
                let df = self.buildings[d as usize].flag;
                if df == f {
                    self.flags[f as usize].goods.retain(|&g| g != gid);
                    self.deliver(gid);
                    continue;
                }
                let via = cache.entry(df).or_insert_with(|| self.flag_dijkstra(df)).1[f as usize];
                self.goods.get_mut(&gid).unwrap().next_road = via;
            }
        }

        // Headquarters hands out stock to whoever asks.
        let hq = self.hq as usize;
        let hf = self.hq_flag();
        let dist = cache.entry(hf).or_insert_with(|| self.flag_dijkstra(hf)).0.clone();
        for bi in 0..self.buildings.len() {
            if bi == hq || dist[self.buildings[bi].flag as usize] == UNREACHABLE {
                continue;
            }
            for ware in Ware::ALL {
                while self.buildings[bi].demand(ware) > 0
                    && self.buildings[hq].stock[ware.idx()] > 0
                    && self.flags[hf as usize].goods.len() < FLAG_CAPACITY
                {
                    self.buildings[hq].stock[ware.idx()] -= 1;
                    self.buildings[bi].incoming[ware.idx()] += 1;
                    self.spawn_good(ware, hf, Some(bi as u32));
                }
            }
        }
    }

    /// Hash of the whole simulation state. Two runs with the same seed + commands must match.
    pub fn checksum(&self) -> u64 {
        let mut h = Fnv::default();
        h.add(self.tick);
        h.add(self.rng.state());
        for o in &self.map.object {
            h.add(match *o {
                Object::None => 0,
                Object::Tree { age } => 1 | (age as u64) << 8,
                Object::Rock { amount } => 2 | (amount as u64) << 8,
                Object::Flag(f) => 3 | (f as u64) << 8,
                Object::Building(b) => 4 | (b as u64) << 8,
            });
        }
        for b in &self.buildings {
            for v in b.stock.iter().chain(&b.incoming) {
                h.add(*v as u64);
            }
            h.add(b.output.len() as u64);
            h.add(b.work_timer as u64);
        }
        for c in &self.carriers {
            h.add(c.walker.pos as u64);
            h.add(c.walker.step as u64);
        }
        for w in &self.workers {
            h.add(w.walker.pos as u64);
            h.add(w.timer as u64);
        }
        for (id, g) in &self.goods {
            h.add(*id as u64);
            h.add(g.flag.map_or(u64::MAX, |f| f as u64));
            h.add(g.dest.map_or(u64::MAX, |d| d as u64));
        }
        h.0
    }
}

/// Path from `start` (excluded) to `goal` (included) using BFS parent links.
fn path_from(parent: &[u32], start: NodeId, goal: NodeId) -> Option<Vec<NodeId>> {
    if parent[goal as usize] == NO_PARENT {
        return None;
    }
    let mut path = Vec::new();
    let mut cur = goal;
    while cur != start {
        path.push(cur);
        cur = parent[cur as usize];
    }
    path.reverse();
    Some(path)
}

struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn add(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}
