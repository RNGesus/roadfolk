//! The economy: flags, roads, carriers, goods, buildings and their workers.
//!
//! Core rules (classic "road economy"):
//! * Roads connect flags. Each road has one carrier shuttling goods between its two flags; a busy road
//!   also gets a donkey from a warehouse, if one is in stock, which walks there along the roads.
//! * A flag holds at most `FLAG_CAPACITY` goods, so traffic jams are real. Carriers that find a flag full
//!   queue up, and freed slots go to them in arrival order before anyone else can fill them.
//! * Every good knows its destination building and picks its next road with Dijkstra over the flag graph.
//! * Buildings request inputs; a dispatcher matches requests with free goods or warehouse stock.
//! * A finished trade building's worker walks in from the nearest connected warehouse along the
//!   roads, taking the trade's tool from that warehouse's stock if it needs one; miners eat food.
//!
//! What each building kind needs and makes lives in the `economy` table.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

use crate::economy::*;
use crate::map::*;
use crate::rng::Rng;
use crate::ruins::{Ruin, RuinKind, Ruins};

pub const TICKS_PER_SECOND: u32 = 20;
/// Ticks to walk from one node to the next.
pub const STEP_TICKS: u32 = 6;
pub const FLAG_CAPACITY: usize = 8;
/// A producer stops working when this many finished goods wait inside.
pub const OUTPUT_CAP: usize = 3;
pub const UNREACHABLE: u32 = u32::MAX;
const NO_PARENT: u32 = u32::MAX;
/// Road load (a decaying sum of goods waiting for the road) above which it asks for a donkey.
/// The steady-state load is 64x the average number of goods waiting.
pub const DONKEY_LOAD: u32 = 64 * 2;
/// Wild game roaming the map.
const MAX_ANIMALS: usize = 20;
/// Default stock target: producers pause while the warehouses hold this many of their product.
pub const STOCK_TARGET: u32 = 16;
/// The highest number the player can set as a stock target; **Keep all** lifts the limit instead.
pub const MAX_STOCK_TARGET: u32 = 99;
const ROAD_LIMIT: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildState {
    Construction { delivered: Stock, progress: u32 },
    Active,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub kind: BuildingKind,
    pub node: NodeId,
    /// Delivery destination. All three dig tiers use the same flag at the ruin.
    pub flag: u32,
    pub state: BuildState,
    /// Tick when construction finished. Only meaningful for active buildings.
    pub completed_at: u64,
    /// Inputs waiting to be processed (warehouse stock for warehouses).
    pub stock: Stock,
    /// Goods already on their way here.
    pub incoming: Stock,
    /// Finished goods waiting to be put on the flag.
    pub output: Vec<Ware>,
    /// The worker has arrived (with a tool, if the trade needs one).
    pub staffed: bool,
    /// The field worker, for buildings whose worker goes outside.
    pub worker: Option<u32>,
    pub work_timer: u32,
    /// Production cycles finished (cycles through multiple outputs).
    pub cycles: u32,
    /// A mine that found nothing left to dig.
    pub exhausted: bool,
    /// A dig site's ruin and tier. While under construction the site works on `tier`; once
    /// active, `tier` is finished. `None` for every other kind (and for a site whose ruin a
    /// loaded save no longer has).
    pub dig: Option<Dig>,
}

/// What a dig site is digging (#17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dig {
    /// The centre node of the ruin, which identifies it (ruins are derived, not saved).
    pub ruin: NodeId,
    /// 1 to `DigTier::ALL.len()`.
    pub tier: u8,
}

/// Shared wait after a player trip, in simulation ticks.
pub const PORTAL_COOLDOWN: u32 = 30 * TICKS_PER_SECOND;

/// A portal the player can travel through (#18). Derived from the digs, never saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Portal {
    /// At the headquarters' node, once any ruin has one.
    Headquarters(NodeId),
    /// At a ruin's centre node, once its first dig is finished.
    Ruin(NodeId),
}

impl Building {
    /// Old saves have the HQ flag on the first southeast tile. Keep the smaller
    /// model and collision box there without moving any roads or changing saves.
    pub fn size_on(&self, map: &Map) -> Size {
        if self.kind == BuildingKind::Headquarters
            && map
                .neighbor(self.node, SE)
                .is_some_and(|n| map.object[n as usize] == Object::Flag(self.flag))
        {
            Size::Large
        } else {
            self.kind.size()
        }
    }

    pub fn is_active(&self) -> bool {
        self.state == BuildState::Active
    }

    pub fn spec(&self) -> &'static Spec {
        self.kind.spec()
    }

    /// What this building's construction takes: a dig site's current tier, else the kind's cost.
    pub fn cost(&self) -> Stock {
        match self.dig {
            Some(d) => DigTier::of(d.tier).cost(),
            None => self.kind.cost(),
        }
    }

    /// Ticks of construction work once the whole cost is on site.
    pub fn build_ticks(&self) -> u32 {
        match self.dig {
            Some(d) => DigTier::of(d.tier).ticks,
            None => self.kind.build_ticks(),
        }
    }

    /// Dig tiers finished at this site (0 for other buildings).
    pub fn digs_done(&self) -> u8 {
        match self.dig {
            Some(d) if self.is_active() => d.tier,
            Some(d) => d.tier - 1,
            None => 0,
        }
    }

    /// Fraction of the construction work done (1.0 once active).
    pub fn build_fraction(&self) -> f32 {
        match self.state {
            BuildState::Construction { progress, .. } => {
                progress as f32 / self.build_ticks() as f32
            }
            BuildState::Active => 1.0,
        }
    }

    /// Outstanding request for `w` that nobody is delivering yet.
    pub fn demand(&self, w: Ware) -> u32 {
        match &self.state {
            BuildState::Construction { delivered, .. } => {
                self.cost()[w].saturating_sub(delivered[w] + self.incoming[w])
            }
            BuildState::Active => {
                if self.kind.is_warehouse() {
                    return 0;
                }
                match self.kind.inputs().iter().find(|i| i.wares.contains(&w)) {
                    Some(slot) => {
                        let have: u32 = slot
                            .wares
                            .iter()
                            .map(|&x| self.stock[x] + self.incoming[x])
                            .sum();
                        slot.cap.saturating_sub(have)
                    }
                    None => 0,
                }
            }
        }
    }

    /// One of each input slot is in stock.
    pub fn inputs_ready(&self) -> bool {
        self.kind
            .inputs()
            .iter()
            .all(|slot| slot.wares.iter().any(|&w| self.stock[w] > 0))
    }

    fn consume_inputs(&mut self) {
        for slot in self.kind.inputs() {
            if let Some(&w) = slot.wares.iter().find(|&&w| self.stock[w] > 0) {
                self.stock[w] -= 1;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Flag {
    pub node: NodeId,
    pub goods: Vec<u32>,
    pub roads: Vec<u32>,
    pub building: Option<u32>,
    /// Carriers standing here with a good while the flag is full, in the order they arrived. The next
    /// free slots are theirs: other carriers, the flag's building and warehouse hand-outs wait until
    /// the queue is empty, so a busy junction cannot starve one road forever.
    pub waiting: Vec<u32>,
}

impl Flag {
    /// A good arriving now (not from a queued carrier) may be put down.
    pub fn has_room(&self) -> bool {
        self.goods.len() + self.waiting.len() < FLAG_CAPACITY
    }

    /// Carrier `ci` may put its good down: there is a free slot that no carrier queued before it is owed.
    pub fn has_room_for(&self, ci: u32) -> bool {
        let ahead = self
            .waiting
            .iter()
            .position(|&c| c == ci)
            .unwrap_or(self.waiting.len());
        self.goods.len() + ahead < FLAG_CAPACITY
    }
}

#[derive(Clone, Debug)]
pub struct Road {
    /// Nodes from `ends[0]`'s flag to `ends[1]`'s flag, inclusive.
    pub path: Vec<NodeId>,
    pub ends: [u32; 2],
    pub carrier: u32,
    /// Second carrier for busy roads.
    pub donkey: Option<u32>,
    /// Decaying sum of the goods waiting for this road (see `DONKEY_LOAD`).
    pub load: u32,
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
        Walker {
            pos,
            next: None,
            step: 0,
            path: VecDeque::new(),
        }
    }

    fn set_path(&mut self, path: impl IntoIterator<Item = NodeId>) {
        self.path.clear();
        self.path.extend(path);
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

    /// Where the walker will stand once the current step is finished.
    pub fn stop_node(&self) -> NodeId {
        self.next.unwrap_or(self.pos)
    }

    /// Ticks until the walker stands at the end of its path.
    pub fn ticks_left(&self) -> u32 {
        match self.next {
            Some(_) => (self.path.len() as u32 + 1)
                .saturating_mul(STEP_TICKS)
                .saturating_sub(self.step),
            None => 0,
        }
    }

    /// Replace the rest of the path, finishing the current step first.
    fn reroute(&mut self, path: impl IntoIterator<Item = NodeId>) {
        if self.is_moving() {
            self.path.clear();
            self.path.extend(path);
        } else {
            self.set_path(path);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarrierJob {
    /// Walking along the roads from a warehouse to its road (donkeys). A donkey loaded from a save
    /// made before #54 may still be on a cross-country path; it finishes that path first.
    Joining,
    Idle,
    ToMiddle,
    Fetch {
        end: usize,
        good: u32,
    },
    Deliver {
        end: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Carrier {
    pub road: u32,
    pub walker: Walker,
    /// Index into the road path where the carrier last stopped.
    pub idx: usize,
    pub job: CarrierJob,
    pub carrying: Option<u32>,
    pub donkey: bool,
}

impl Carrier {
    fn new(road: u32, pos: NodeId, idx: usize, donkey: bool) -> Carrier {
        Carrier {
            road,
            walker: Walker::new(pos),
            idx,
            job: CarrierJob::Idle,
            carrying: None,
            donkey,
        }
    }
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
    /// The animal a hunter is after.
    pub prey: Option<u32>,
}

/// A finished trade building's worker walking in from a warehouse along the roads (#39). The building
/// is staffed when they arrive; a field worker then starts from inside it.
#[derive(Clone, Debug)]
pub struct Recruit {
    pub building: u32,
    /// From the warehouse's door to its flag, along the roads, then in at the building's door.
    pub walker: Walker,
}

/// Wild game. Wanders around until a hunter picks it, then stands still.
#[derive(Clone, Debug)]
pub struct Animal {
    pub walker: Walker,
    pub hunted: bool,
    pub(crate) timer: u32,
}

/// Player input. In a lockstep multiplayer game these are the only things sent over the network.
#[derive(Clone, Debug)]
pub enum Command {
    PlaceFlag(NodeId),
    BuildRoad {
        from: NodeId,
        to: NodeId,
    },
    PlaceBuilding(BuildingKind, NodeId),
    KeepAll {
        ware: Ware,
        on: bool,
    },
    /// The player saw the ruin covering this node (any node of its footprint). Idempotent.
    DiscoverRuin(NodeId),
    /// Post the next dig tier at a dig site (a building id) whose current tier is finished.
    PostDig {
        site: u32,
    },
    /// The game checks the walker's aim and landing before requesting a trip.
    Travel {
        from: Portal,
        to: Portal,
    },
    /// Producers of `ware` pause once the warehouses together hold `target` (0 to
    /// [`MAX_STOCK_TARGET`]). Turns **Keep all** off for that ware.
    SetStockTarget {
        ware: Ware,
        target: u32,
    },
}

/// `Clone` lets planners (`pods::plan`) try layouts on a copy.
#[derive(Clone)]
pub struct World {
    /// The map seed this game was generated from.
    pub seed: u64,
    pub tick: u64,
    pub map: Map,
    pub rng: Rng,
    pub flags: Vec<Flag>,
    pub roads: Vec<Road>,
    pub buildings: Vec<Building>,
    pub carriers: Vec<Carrier>,
    pub workers: Vec<Worker>,
    /// Workers walking in to finished buildings, in the order they set out.
    pub recruits: Vec<Recruit>,
    /// BTreeMap (not HashMap) so iteration order is deterministic.
    pub goods: BTreeMap<u32, Good>,
    pub animals: BTreeMap<u32, Animal>,
    /// Nodes a worker is heading to (tree to cut, spot to plant...).
    pub reserved: Vec<bool>,
    pub hq: u32,
    /// Landmark ruins, derived from the map and seed (not saved).
    pub ruins: Ruins,
    /// Centre nodes of the ruins the player has found on foot. Dig sites are on `Building::dig`.
    pub found: BTreeSet<NodeId>,
    /// Remaining ticks until the player can use any portal again.
    pub portal_cooldown: u32,
    pub produced: Stock,
    /// Producers pause while the warehouses hold at least this many of their product.
    pub stock_target: Stock,
    /// Warehouse totals as of the start of this tick.
    pub(crate) stored: Stock,
    pub(crate) next_good: u32,
    pub(crate) next_animal: u32,
}

impl World {
    /// Side length in nodes of a newly generated world.
    pub const DEFAULT_MAP_SIZE: u32 = 64;
    /// The side lengths a new game offers (#21). Every size has the same start (flat core, ore
    /// mountain, lake), six regions and five ruins.
    pub const MAP_SIZES: [u32; 3] = [64, 96, 128];

    /// A new world on the default map size.
    pub fn new(seed: u64) -> World {
        Self::with_size(seed, Self::DEFAULT_MAP_SIZE)
    }

    /// A new world on a `size` × `size` map: the same seed and size always give the same world.
    /// The game offers [`World::MAP_SIZES`]; a loaded world keeps the size in its save.
    pub fn with_size(seed: u64, size: u32) -> World {
        let map = Map::generate(size, size, seed);
        let n = map.len();
        let pristine = map.object.clone();
        let mut world = World {
            seed,
            tick: 0,
            map,
            rng: Rng::new(seed.wrapping_add(1)),
            flags: Vec::new(),
            roads: Vec::new(),
            buildings: Vec::new(),
            carriers: Vec::new(),
            workers: Vec::new(),
            recruits: Vec::new(),
            goods: BTreeMap::new(),
            animals: BTreeMap::new(),
            reserved: vec![false; n],
            hq: 0,
            ruins: Ruins::default(),
            found: BTreeSet::new(),
            portal_cooldown: 0,
            produced: Stock::ZERO,
            stock_target: Stock(Ware::ALL.map(|w| {
                if w.always_kept() {
                    u32::MAX
                } else {
                    STOCK_TARGET
                }
            })),
            stored: Stock::ZERO,
            next_good: 0,
            next_animal: 0,
        };
        let center = world.map.node(world.map.w / 2, world.map.h / 2);
        let spot = (0..n as NodeId)
            .filter(|&i| world.can_place(BuildingKind::Headquarters, i))
            .min_by_key(|&i| (world.map.dist(i, center), i))
            .expect("no space for headquarters");
        let hq = world.place_building(BuildingKind::Headquarters, spot);
        let b = &mut world.buildings[hq as usize];
        b.state = BuildState::Active;
        b.staffed = true;
        b.stock = Stock::of(&[
            (Ware::Plank, 40),
            (Ware::Stone, 30),
            (Ware::Tools, 16),
            (Ware::Fish, 4),
            (Ware::Bread, 4),
            (Ware::Meat, 2),
        ]);
        world.hq = hq;
        for _ in 0..MAX_ANIMALS * 3 / 4 {
            world.spawn_animal();
        }
        // After the first animals, which keeps the generator's draws of older versions.
        world.ruins = Ruins::of_new(&world, &pristine);
        world
    }

    // ---------------------------------------------------------------- queries

    pub fn flag_at(&self, n: NodeId) -> Option<u32> {
        match self.map.object[n as usize] {
            Object::Flag(f) => Some(f),
            _ => None,
        }
    }

    pub fn hq_size(&self) -> Size {
        self.buildings[self.hq as usize].size_on(&self.map)
    }

    pub fn hq_flag(&self) -> u32 {
        self.buildings[self.hq as usize].flag
    }

    pub fn keeps_all(&self, ware: Ware) -> bool {
        self.stock_target[ware] == u32::MAX
    }

    /// Wares stored in all warehouses together.
    pub fn stored(&self) -> Stock {
        let mut s = Stock::ZERO;
        for b in self
            .buildings
            .iter()
            .filter(|b| b.is_active() && b.kind.is_warehouse())
        {
            s.add(&b.stock);
        }
        s
    }

    /// A flag may go here (possibly splitting a road).
    pub fn can_place_flag(&self, n: NodeId) -> bool {
        !self.ruins.blocks(n) && self.flag_clear(n)
    }

    fn flag_clear(&self, n: NodeId) -> bool {
        let m = &self.map;
        let i = n as usize;
        m.is_interior(n)
            && m.terrain[i] != Terrain::Water
            && m.object[i] == Object::None
            && !self.reserved[i]
            && m.neighbors(n)
                .all(|nb| !matches!(m.object[nb as usize], Object::Flag(_)))
    }

    fn covered_directions(size: Size) -> &'static [usize] {
        match size {
            Size::Castle => &[W, E, NW, NE, SW, SE],
            Size::Large => &[W, E, NW, NE],
            _ => &[],
        }
    }

    /// Extra nodes covered in addition to the building's centre.
    pub fn footprint(&self, size: Size, n: NodeId) -> Vec<NodeId> {
        Self::covered_directions(size)
            .iter()
            .filter_map(|&d| self.map.neighbor(n, d))
            .collect()
    }

    fn entrance(&self, size: Size, n: NodeId) -> Option<NodeId> {
        let front = self.map.neighbor(n, SE)?;
        if size == Size::Castle {
            self.map.neighbor(front, SE)
        } else {
            Some(front)
        }
    }

    /// The largest size class that fits at `n` (for placement hints), if any.
    pub fn max_size_at(&self, n: NodeId) -> Option<Size> {
        if self.map.terrain[n as usize] == Terrain::Mountain {
            return self.size_fits(Size::Mine, n).then_some(Size::Mine);
        }
        [Size::Large, Size::Medium, Size::Small]
            .into_iter()
            .find(|&s| self.size_fits(s, n))
    }

    pub fn can_place(&self, kind: BuildingKind, n: NodeId) -> bool {
        if kind == BuildingKind::DigSite {
            return self.dig_ruin_near(n).is_some();
        }
        self.size_fits(kind.size(), n)
    }

    pub fn size_fits(&self, size: Size, n: NodeId) -> bool {
        let m = &self.map;
        let free = |x: NodeId| {
            let i = x as usize;
            m.is_interior(x)
                && m.object[i] == Object::None
                && m.road[i].is_none()
                && !self.reserved[i]
                && !self.ruins.blocks(x)
        };
        let ground = if size == Size::Mine {
            Terrain::Mountain
        } else {
            Terrain::Grass
        };
        let slope = if size == Size::Mine { 4 } else { 2 };
        let h = m.height[n as usize];
        if !free(n) || m.terrain[n as usize] != ground {
            return false;
        }
        let mut nodes = [n; 7];
        let mut node_count = 1;
        for &d in Self::covered_directions(size) {
            let Some(x) = m.neighbor(n, d) else {
                return false;
            };
            if !free(x)
                || m.terrain[x as usize] != Terrain::Grass
                || (m.height[x as usize] - h).abs() > 1
            {
                return false;
            }
            nodes[node_count] = x;
            node_count += 1;
        }
        let nodes = &nodes[..node_count];
        for &x in nodes {
            for nb in m.neighbors(x) {
                let j = nb as usize;
                if nodes.contains(&nb) {
                    continue;
                }
                if (m.height[j] - h).abs() > slope
                    || m.terrain[j] == Terrain::Water
                    || matches!(m.object[j], Object::Building(_))
                {
                    return false;
                }
            }
        }
        // Medium buildings are wide: no trees or rocks poking through at the sides or behind.
        if size == Size::Medium {
            for d in [W, E, NW, NE] {
                let nb = m.neighbor(n, d).unwrap();
                if matches!(
                    m.object[nb as usize],
                    Object::Tree { .. } | Object::Rock { .. }
                ) {
                    return false;
                }
            }
        }
        let Some(f) = self.entrance(size, n) else {
            return false;
        };
        match m.object[f as usize] {
            Object::Flag(fid) => self.flags[fid as usize].building.is_none(),
            _ => self.can_place_flag(f),
        }
    }

    /// Shortest legal road from the flag at `from` to `to` (excluding `from`, including `to`).
    pub fn find_road_path(&self, from: NodeId, to: NodeId) -> Option<Vec<NodeId>> {
        if from == to || self.flag_at(from).is_none() {
            return None;
        }
        if self.flag_at(to).is_none() && !self.can_place_flag(to) {
            return None;
        }
        let passable = |n| n == to || self.road_open(n);
        let (parent, _) = self.bfs_parent_order([from], ROAD_LIMIT, passable, Some(to));
        path_from(&parent, from, to)
    }

    pub(crate) fn road_open(&self, n: NodeId) -> bool {
        let i = n as usize;
        self.map.terrain[i] != Terrain::Water
            && self.map.object[i] == Object::None
            && self.map.road[i].is_none()
            && !self.ruins.blocks_road(n)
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
                let other = if road.ends[0] == f {
                    road.ends[1]
                } else {
                    road.ends[0]
                };
                // Length plus a congestion penalty, so goods avoid jammed flags.
                let w = (road.path.len() as u32 - 1) * 2
                    + self.flags[other as usize].goods.len() as u32;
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

    /// The shortest walk along the roads from `from` to flag `to`, by road length: the nodes after
    /// `from` up to and including the flag's node. `from` is a flag or a node on a road; `None` if it
    /// is neither, or `to` can't be reached over roads. Settlers and donkeys only travel this way;
    /// field workers leave the roads for their own work.
    pub fn road_route(&self, from: NodeId, to: u32) -> Option<Vec<NodeId>> {
        // Ways onto the flag graph: (flag, nodes walked from `from` to reach it).
        let starts: Vec<(u32, Vec<NodeId>)> = match self.flag_at(from) {
            Some(f) => vec![(f, Vec::new())],
            None => {
                let r = self.map.road[from as usize]?;
                let road = &self.roads[r as usize];
                let i = road.path.iter().position(|&x| x == from)?;
                vec![
                    (road.ends[0], road.path[..i].iter().rev().copied().collect()),
                    (road.ends[1], road.path[i + 1..].to_vec()),
                ]
            }
        };
        let n = self.flags.len();
        let mut dist = vec![UNREACHABLE; n];
        // How each flag was reached: the road walked to get there, or the index into `starts`.
        let mut came: Vec<Result<u32, usize>> = vec![Err(0); n];
        let mut heap = BinaryHeap::new();
        for (si, (f, nodes)) in starts.iter().enumerate() {
            let d = nodes.len() as u32;
            if d < dist[*f as usize] {
                dist[*f as usize] = d;
                came[*f as usize] = Err(si);
                heap.push(Reverse((d, *f)));
            }
        }
        while let Some(Reverse((d, f))) = heap.pop() {
            if f == to {
                break;
            }
            if d > dist[f as usize] {
                continue;
            }
            for &r in &self.flags[f as usize].roads {
                let road = &self.roads[r as usize];
                let other = if road.ends[0] == f {
                    road.ends[1]
                } else {
                    road.ends[0]
                };
                let nd = d + road.path.len() as u32 - 1;
                if nd < dist[other as usize] {
                    dist[other as usize] = nd;
                    came[other as usize] = Ok(r);
                    heap.push(Reverse((nd, other)));
                }
            }
        }
        if dist[to as usize] == UNREACHABLE {
            return None;
        }
        let mut legs = Vec::new();
        let mut at = to;
        let start = loop {
            match came[at as usize] {
                Ok(r) => {
                    let road = &self.roads[r as usize];
                    let prev = if road.ends[1] == at {
                        road.ends[0]
                    } else {
                        road.ends[1]
                    };
                    legs.push((r, prev));
                    at = prev;
                }
                Err(si) => break si,
            }
        };
        let mut route = starts[start].1.clone();
        for &(r, f) in legs.iter().rev() {
            let path = &self.roads[r as usize].path;
            if self.roads[r as usize].ends[0] == f {
                route.extend_from_slice(&path[1..]);
            } else {
                route.extend(path[..path.len() - 1].iter().rev());
            }
        }
        Some(route)
    }

    /// Steps along the roads from flag `from` to every flag (`UNREACHABLE` where there is no way).
    pub fn road_steps(&self, from: u32) -> Vec<u32> {
        let mut dist = vec![UNREACHABLE; self.flags.len()];
        let mut heap = BinaryHeap::new();
        dist[from as usize] = 0;
        heap.push(Reverse((0u32, from)));
        while let Some(Reverse((d, f))) = heap.pop() {
            if d > dist[f as usize] {
                continue;
            }
            for &r in &self.flags[f as usize].roads {
                let road = &self.roads[r as usize];
                let other = if road.ends[0] == f {
                    road.ends[1]
                } else {
                    road.ends[0]
                };
                let nd = d + road.path.len() as u32 - 1;
                if nd < dist[other as usize] {
                    dist[other as usize] = nd;
                    heap.push(Reverse((nd, other)));
                }
            }
        }
        dist
    }

    /// The worker walking in to building `b`, if one is on the way.
    pub fn recruit_for(&self, b: u32) -> Option<&Recruit> {
        self.recruits.iter().find(|r| r.building == b)
    }

    /// A finished trade building still waits for its worker, and nobody is on the way. A tool trade
    /// with a tool in stock or on the road (from a save made before #39) is staffed by that tool
    /// instead.
    pub fn needs_recruit(&self, b: u32) -> bool {
        let bl = &self.buildings[b as usize];
        bl.is_active()
            && bl.kind.worker_walks_in()
            && !bl.staffed
            && !(bl.spec().tool && bl.stock[Ware::Tools] + bl.incoming[Ware::Tools] > 0)
            && self.recruit_for(b).is_none()
    }

    /// The walk along the roads from `from` to the middle of road `r` (see [`World::road_route`]).
    pub fn route_to_road(&self, from: NodeId, r: u32) -> Option<Vec<NodeId>> {
        let path = &self.roads[r as usize].path;
        let mid = path.len() / 2;
        if let Some(i) = path.iter().position(|&x| x == from) {
            return Some(if i <= mid {
                path[i + 1..=mid].to_vec()
            } else {
                path[mid..i].iter().rev().copied().collect()
            });
        }
        let ends = self.roads[r as usize].ends;
        let via0 = self.road_route(from, ends[0]).map(|mut p| {
            p.extend_from_slice(&path[1..=mid]);
            p
        });
        let via1 = self.road_route(from, ends[1]).map(|mut p| {
            p.extend(path[mid..path.len() - 1].iter().rev());
            p
        });
        match (via0, via1) {
            (Some(a), Some(b)) => Some(if b.len() < a.len() { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    pub fn connected_to_hq(&self, flag: u32) -> bool {
        self.flag_dijkstra(self.hq_flag()).0[flag as usize] != UNREACHABLE
    }

    /// Breadth-first search over nodes without allocating a per-node depth array.
    /// Returns parent links and visit order.
    fn bfs_parent_order(
        &self,
        starts: impl IntoIterator<Item = NodeId>,
        max_depth: u32,
        passable: impl Fn(NodeId) -> bool,
        stop_at: Option<NodeId>,
    ) -> (Vec<u32>, Vec<NodeId>) {
        let n = self.map.len();
        let mut parent = vec![NO_PARENT; n];
        let mut order: Vec<_> = starts.into_iter().collect();
        for &start in &order {
            parent[start as usize] = start;
        }
        let mut head = 0;
        let mut cur_depth = 0u32;
        let mut layer_end = order.len();
        while head < order.len() {
            if head == layer_end {
                cur_depth += 1;
                layer_end = order.len();
            }
            let cur = order[head];
            head += 1;
            if Some(cur) == stop_at {
                break;
            }
            if cur_depth >= max_depth {
                continue;
            }
            for nb in self.map.neighbors(cur) {
                if parent[nb as usize] == NO_PARENT && passable(nb) {
                    parent[nb as usize] = cur;
                    order.push(nb);
                }
            }
        }
        (parent, order)
    }

    /// Breadth-first search over nodes. Returns parent links, visit order and distances.
    fn bfs(
        &self,
        starts: impl IntoIterator<Item = NodeId>,
        max_depth: u32,
        passable: impl Fn(NodeId) -> bool,
        stop_at: Option<NodeId>,
    ) -> (Vec<u32>, Vec<NodeId>, Vec<u32>) {
        let n = self.map.len();
        let mut parent = vec![NO_PARENT; n];
        let mut depth = vec![UNREACHABLE; n];
        let mut order: Vec<_> = starts.into_iter().collect();
        for &start in &order {
            parent[start as usize] = start;
            depth[start as usize] = 0;
        }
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
        (parent, order, depth)
    }

    fn nodes_within_iter(&self, n: NodeId, r: u32) -> impl Iterator<Item = NodeId> + '_ {
        let m = &self.map;
        let (x, y) = m.xy(n);
        let x0 = x.saturating_sub(r + 1);
        let x1 = (x + r + 2).min(m.w);
        (y.saturating_sub(r)..(y + r + 1).min(m.h)).flat_map(move |yy| {
            (x0..x1).filter_map(move |xx| {
                let o = m.node(xx, yy);
                (m.dist(o, n) <= r).then_some(o)
            })
        })
    }

    /// Nodes within `r` steps of `n`, in node order.
    pub fn nodes_within(&self, n: NodeId, r: u32) -> Vec<NodeId> {
        self.nodes_within_iter(n, r).collect()
    }

    /// The dig site at the ruin centred on `ruin`, if one is staked.
    pub fn dig_site(&self, ruin: NodeId) -> Option<u32> {
        self.buildings
            .iter()
            .position(|b| b.dig.is_some_and(|d| d.ruin == ruin))
            .map(|b| b as u32)
    }

    /// One site per discovered landmark. The ring and shrine have room inside.
    /// At the tower and beacon prefer a level spot along the front edge.
    pub fn dig_spot(&self, ruin: NodeId) -> Option<NodeId> {
        let r = self.ruins.at(ruin)?;
        if r.node != ruin || !self.found.contains(&ruin) || self.dig_site(ruin).is_some() {
            return None;
        }
        let m = &self.map;
        let free = |n: NodeId| {
            let i = n as usize;
            m.is_interior(n)
                && m.terrain[i] != Terrain::Water
                && m.object[i] == Object::None
                && m.road[i].is_none()
                && !self.reserved[i]
                && m.neighbors(n)
                    .all(|x| !matches!(m.object[x as usize], Object::Building(_)))
        };
        // A tight shoreline may leave just one usable flag position.
        let fits = |&n: &NodeId| free(n) && self.ruin_gates(r, n).next().is_some();
        match r.kind {
            RuinKind::StoneRing => m.neighbor(ruin, SW).filter(fits),
            RuinKind::Shrine => m.neighbor(m.neighbor(ruin, E)?, SE).filter(fits),
            RuinKind::Watchtower | RuinKind::HarbourLight => self
                .nodes_within(ruin, 2)
                .into_iter()
                .filter(|&n| !self.ruins.blocks(n))
                .filter(fits)
                .min_by_key(|&n| {
                    let slope = m
                        .neighbors(n)
                        .map(|p| m.height[n as usize].abs_diff(m.height[p as usize]))
                        .max();
                    (m.xy(n).1 <= m.xy(ruin).1, slope)
                }),
        }
    }

    /// The shrine entrance and the free tiles touching the landmark. Keep an
    /// approach for a new road, excluding the future excavation and portal tiles
    /// as flag positions. Roads can still run through a portal.
    fn ruin_gates(&self, r: &Ruin, site: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let m = &self.map;
        let centre = r.node;
        let entry = r.shrine_entry(m);
        let touches = move |p| self.ruins.at(p).is_some_and(|other| other.node == centre);
        self.nodes_within(centre, r.kind.radius() + 1)
            .into_iter()
            .filter(move |&n| {
                if Some(n) == entry {
                    return self.flag_clear(n) && m.neighbors(n).any(|p| self.road_open(p));
                }
                if n == site || self.ruins.blocks(n) {
                    return false;
                }
                if !m.neighbors(n).any(touches) {
                    return false;
                }
                if let Some(f) = self.flag_at(n) {
                    return self.flags[f as usize].building.is_none();
                }
                self.can_place_flag(n)
                    && (m.road[n as usize].is_some()
                        || m.neighbors(n).any(|p| p != site && self.road_open(p)))
            })
    }

    /// Preview and construction share the same delivery point. Prefer a connected
    /// flag or road, then the shrine entrance, then a short approach from the network.
    pub fn building_gate(&self, kind: BuildingKind, site: NodeId) -> Option<NodeId> {
        if kind != BuildingKind::DigSite {
            return self.entrance(kind.size(), site);
        }
        let centre = self.dig_ruin_near(site)?;
        let r = self.ruins.at(centre)?;
        let m = &self.map;
        let (dist, _) = self.flag_dijkstra(self.hq_flag());
        let linked = |f: u32| dist[f as usize] != UNREACHABLE;
        let starts = self
            .flags
            .iter()
            .zip(dist.iter())
            .filter(|(_, d)| **d != UNREACHABLE)
            .map(|(f, _)| f.node);
        // Search once from every connected flag with the future site already blocked.
        let open = |n| n != site && self.road_open(n);
        let (_, _, steps) = self.bfs(starts, u32::MAX, open, None);
        let (cx, cy) = m.xy(centre);
        self.ruin_gates(r, site).min_by_key(|&n| {
            let (x, y) = m.xy(n);
            let flag = self.flag_at(n);
            let road = m.road[n as usize];
            let connected = flag.is_some_and(linked)
                || road.is_some_and(|id| linked(self.roads[id as usize].ends[0]));
            // The final step may end on a flag or a road.
            let distance = m
                .neighbors(n)
                .map(|p| steps[p as usize])
                .min()
                .unwrap()
                .saturating_add(1);
            let approach = (y < cy, y == cy, (2 * x + y % 2).abs_diff(2 * cx + cy % 2));
            (
                !connected,
                distance == UNREACHABLE,
                Some(n) != r.shrine_entry(m),
                distance > ROAD_LIMIT,
                flag.is_none(),
                road.is_none(),
                approach,
                m.dist(n, site),
            )
        })
    }

    /// Only the attached spot of a discovered ruin accepts a dig.
    pub fn dig_ruin_near(&self, n: NodeId) -> Option<NodeId> {
        self.found
            .iter()
            .copied()
            .find(|&r| self.map.dist(r, n) <= 2 && self.dig_spot(r) == Some(n))
    }

    /// Whether dig tier `tier` may be posted at the ruin centred on `ruin`: enough ruins found and
    /// the tier before finished there. Err gives the reason.
    pub fn can_post_dig(&self, ruin: NodeId, tier: u8) -> Result<(), &'static str> {
        if !self.found.contains(&ruin) {
            return Err("This ruin hasn't been found yet");
        }
        if tier as usize > DigTier::ALL.len() {
            return Err("Every dig at this ruin is done");
        }
        if self.found.len() < tier as usize {
            return Err("Find more ruins to unlock the next dig");
        }
        let done = self
            .dig_site(ruin)
            .map_or(0, |s| self.buildings[s as usize].digs_done());
        if done + 1 != tier {
            return Err("The dig before this one isn't finished");
        }
        Ok(())
    }

    /// Where the player can travel: a ruin whose first dig is finished has a portal, and the
    /// headquarters has one as soon as any ruin does. Headquarters first, then ruins in map order.
    pub fn portals(&self) -> Vec<Portal> {
        let ruins: Vec<Portal> = self
            .ruins
            .all()
            .iter()
            .filter(|r| {
                self.dig_site(r.node)
                    .is_some_and(|s| self.buildings[s as usize].digs_done() >= 1)
            })
            .map(|r| Portal::Ruin(r.node))
            .collect();
        if ruins.is_empty() {
            return ruins;
        }
        std::iter::once(Portal::Headquarters(self.buildings[self.hq as usize].node))
            .chain(ruins)
            .collect()
    }

    /// Units of `kind` a mine at `n` could still dig.
    pub fn deposit_left(&self, n: NodeId, kind: Deposit) -> u32 {
        self.nodes_within_iter(n, MINE_RADIUS)
            .map(|x| self.map.resource[x as usize])
            .filter(|r| r.kind == kind)
            .map(|r| r.amount as u32)
            .sum()
    }

    // --------------------------------------------------------------- commands

    pub fn apply(&mut self, cmd: Command) -> Result<(), &'static str> {
        match cmd {
            Command::KeepAll { ware, on } => {
                if ware.always_kept() {
                    return Err("Building materials are always kept");
                }
                self.stock_target[ware] = if on { u32::MAX } else { STOCK_TARGET };
                Ok(())
            }
            Command::SetStockTarget { ware, target } => {
                if ware.always_kept() {
                    return Err("Building materials are always kept");
                }
                if target > MAX_STOCK_TARGET {
                    return Err("Stock target too high: use Keep all to lift the limit");
                }
                self.stock_target[ware] = target;
                Ok(())
            }
            Command::PlaceFlag(n) => {
                if !self.can_place_flag(n) {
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
            Command::DiscoverRuin(n) => {
                let ruin = self.ruins.at(n).ok_or("There is no ruin here")?.node;
                self.found.insert(ruin);
                Ok(())
            }
            Command::Travel { from, to } => {
                if self.portal_cooldown > 0 {
                    return Err("The portals are recharging");
                }
                let open = self.portals();
                if from == to || !open.contains(&from) || !open.contains(&to) {
                    return Err("Choose two different open portals");
                }
                self.portal_cooldown = PORTAL_COOLDOWN;
                Ok(())
            }
            Command::PostDig { site } => {
                let b = self
                    .buildings
                    .get(site as usize)
                    .ok_or("No such building")?;
                let dig = b.dig.ok_or("Not a dig site")?;
                if !b.is_active() {
                    return Err("The current dig isn't finished yet");
                }
                self.can_post_dig(dig.ruin, dig.tier + 1)?;
                let b = &mut self.buildings[site as usize];
                b.dig = Some(Dig {
                    tier: dig.tier + 1,
                    ..dig
                });
                b.state = BuildState::Construction {
                    delivered: Stock::ZERO,
                    progress: 0,
                };
                Ok(())
            }
            Command::PlaceBuilding(kind, n) => {
                if kind == BuildingKind::Headquarters {
                    return Err("Only one headquarters");
                }
                let ruin = if kind == BuildingKind::DigSite {
                    let ruin = self
                        .dig_ruin_near(n)
                        .ok_or("Choose a found ruin without a dig")?;
                    self.can_post_dig(ruin, 1)?;
                    Some(ruin)
                } else if self.can_place(kind, n) {
                    None
                } else {
                    return Err(match kind.size() {
                        Size::Mine => "Mines go on a free mountain spot",
                        Size::Large | Size::Castle => "Not enough room for a large building here",
                        Size::Medium => "Not enough room for a medium building here",
                        Size::Small => "Can't build here",
                    });
                };
                let b = self.place_building(kind, n);
                self.buildings[b as usize].dig = ruin.map(|ruin| Dig { ruin, tier: 1 });
                Ok(())
            }
        }
    }

    fn place_flag(&mut self, n: NodeId) -> u32 {
        let id = self.flags.len() as u32;
        self.flags.push(Flag {
            node: n,
            goods: Vec::new(),
            roads: Vec::new(),
            building: None,
            waiting: Vec::new(),
        });
        self.map.object.set(n as usize, Object::Flag(id));
        id
    }

    fn place_building(&mut self, kind: BuildingKind, n: NodeId) -> u32 {
        let f = self.building_gate(kind, n).unwrap();
        let fid = match self.flag_at(f) {
            Some(id) => id,
            None => match self.map.road[f as usize] {
                Some(r) => self.split_road(r, f),
                None => self.place_flag(f),
            },
        };
        let id = self.buildings.len() as u32;
        self.flags[fid as usize].building = Some(id);
        self.map.object.set(n as usize, Object::Building(id));
        for x in self.footprint(kind.size(), n) {
            self.map.object.set(x as usize, Object::Building(id));
        }
        self.buildings.push(Building {
            kind,
            node: n,
            flag: fid,
            state: BuildState::Construction {
                delivered: Stock::ZERO,
                progress: 0,
            },
            completed_at: 0,
            stock: Stock::ZERO,
            incoming: Stock::ZERO,
            output: Vec::new(),
            staffed: false,
            worker: None,
            work_timer: 0,
            cycles: 0,
            exhausted: false,
            dig: None,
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
        self.carriers.push(Carrier::new(rid, path[mid], mid, false));
        self.roads.push(Road {
            path,
            ends: [fa, fb],
            carrier: cid,
            donkey: None,
            load: 0,
        });
        rid
    }

    /// Put a flag in the middle of a road: the road becomes two roads, each with its own carrier.
    /// A donkey stays on the half it is on.
    fn split_road(&mut self, r: u32, n: NodeId) -> u32 {
        let ri = r as usize;
        let old = self.roads[ri].path.clone();
        let k = old.iter().position(|&x| x == n).expect("node not on road");
        let [a, b] = self.roads[ri].ends;
        let crew: Vec<u32> = std::iter::once(self.roads[ri].carrier)
            .chain(self.roads[ri].donkey)
            .collect();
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
        let load = self.roads[ri].load / 2;
        let rd = &mut self.roads[ri];
        rd.path = old[..=k].to_vec();
        rd.ends = [a, f];
        rd.carrier = u32::MAX;
        rd.donkey = None;
        rd.load = load;
        self.roads.push(Road {
            path: old[k..].to_vec(),
            ends: [f, b],
            carrier: u32::MAX,
            donkey: None,
            load,
        });

        for cid in crew {
            let ci = cid as usize;
            // A donkey still on its way joins the first half; it re-plans its walk below.
            let joining = self.carriers[ci].job == CarrierJob::Joining;
            let (road, idx) = if joining {
                (r, 0)
            } else {
                self.release_carrier(ci, f);
                match old.iter().position(|&x| x == self.carriers[ci].walker.pos) {
                    Some(p) if p > k => (r2, p - k),
                    Some(p) => (r, p),
                    None => (r, k),
                }
            };
            let c = &mut self.carriers[ci];
            c.road = road;
            c.idx = idx;
            let rd = &mut self.roads[road as usize];
            if c.donkey {
                rd.donkey = Some(cid);
            } else {
                rd.carrier = cid;
            }
            if joining {
                self.rejoin(ci);
            }
        }
        for road in [r, r2] {
            if self.roads[road as usize].carrier == u32::MAX {
                let path = &self.roads[road as usize].path;
                let mid = path.len() / 2;
                let c = Carrier::new(road, path[mid], mid, false);
                self.roads[road as usize].carrier = self.carriers.len() as u32;
                self.carriers.push(c);
            }
        }
        for fl in [a, b, f] {
            self.reroute_flag(fl);
        }
        self.reroute_recruits();
        f
    }

    /// Re-plan a joining donkey's walk along the roads to the middle of its road, from where it
    /// will stand once its current step is done. A donkey off the roads (one loaded from a save
    /// made before #54, on its old cross-country path) keeps its path.
    fn rejoin(&mut self, ci: usize) {
        let c = &self.carriers[ci];
        let Some(path) = self.route_to_road(c.walker.stop_node(), c.road) else {
            return;
        };
        self.carriers[ci].walker.reroute(path);
    }

    /// Cancel whatever a carrier was doing; a carried good is dropped at flag `f`.
    fn release_carrier(&mut self, ci: usize, f: u32) {
        for fl in &mut self.flags {
            fl.waiting.retain(|&c| c != ci as u32);
        }
        if let CarrierJob::Fetch { good, .. } = self.carriers[ci].job
            && let Some(g) = self.goods.get_mut(&good)
        {
            g.reserved = false;
        }
        if let Some(gid) = self.carriers[ci].carrying.take() {
            self.flags[f as usize].goods.push(gid);
            let g = self.goods.get_mut(&gid).unwrap();
            g.flag = Some(f);
            g.reserved = false;
            g.next_road = None;
        }
        let c = &mut self.carriers[ci];
        c.walker.stop();
        c.job = CarrierJob::Idle;
    }

    // ------------------------------------------------------------- simulation

    pub fn tick(&mut self) {
        self.tick += 1;
        self.portal_cooldown = self.portal_cooldown.saturating_sub(1);
        self.stored = self.stored();
        self.map.object.grow();
        for b in 0..self.buildings.len() {
            self.update_building(b);
        }
        for w in 0..self.workers.len() {
            self.update_worker(w);
        }
        self.update_recruits();
        for c in 0..self.carriers.len() {
            self.update_carrier(c);
        }
        self.update_animals();
        if self.tick.is_multiple_of(4) {
            self.dispatch();
        }
    }

    fn update_building(&mut self, b: usize) {
        let kind = self.buildings[b].kind;
        match self.buildings[b].state {
            BuildState::Construction {
                delivered,
                progress,
            } => {
                if delivered == self.buildings[b].cost() {
                    let progress = progress + 1;
                    if progress >= self.buildings[b].build_ticks() {
                        // A trade's worker walks in (see `send_recruits`); a storehouse, the Works
                        // Office and a dig site (each tier) are staffed now.
                        self.buildings[b].state = BuildState::Active;
                        self.buildings[b].completed_at = self.tick;
                        if !kind.worker_walks_in() {
                            self.staff(b);
                        }
                    } else {
                        self.buildings[b].state = BuildState::Construction {
                            delivered,
                            progress,
                        };
                    }
                }
            }
            BuildState::Active => {
                let fid = self.buildings[b].flag;
                if !self.buildings[b].output.is_empty() && self.flags[fid as usize].has_room() {
                    let ware = self.buildings[b].output.remove(0);
                    self.spawn_good(ware, fid, None);
                }
                if !self.buildings[b].staffed {
                    // A tool delivered the way saves from before #39 did it staffs the building.
                    if self.buildings[b].stock[Ware::Tools] > 0 && kind.spec().tool {
                        self.buildings[b].stock[Ware::Tools] -= 1;
                        self.staff(b);
                    }
                    return;
                }
                match kind.spec().job {
                    Job::Produce { outputs, ticks, .. } => self.produce(b, outputs, ticks, None),
                    Job::Mine {
                        deposit,
                        output,
                        ticks,
                    } => self.produce(b, &[output], ticks, Some(deposit)),
                    Job::Warehouse | Job::WorksOffice | Job::Field { .. } | Job::Dig => {}
                }
            }
        }
    }

    /// Recruits walk on; one who reaches their building's door moves in.
    fn update_recruits(&mut self) {
        let mut i = 0;
        while i < self.recruits.len() {
            if self.recruits[i].walker.tick() {
                let b = self.recruits.remove(i).building as usize;
                if !self.buildings[b].staffed {
                    self.staff(b);
                }
            } else {
                i += 1;
            }
        }
    }

    /// Send a worker to each finished building that waits for one: from the nearest warehouse
    /// (by steps along the roads) that is connected to it and, for a tool trade, has a tool, which
    /// they take along. Without such a warehouse the building waits.
    fn send_recruits(&mut self) {
        for b in 0..self.buildings.len() as u32 {
            if !self.needs_recruit(b) {
                continue;
            }
            let tool = self.buildings[b as usize].spec().tool;
            let stocked = |w: &Building| {
                w.is_active() && w.kind.is_warehouse() && (!tool || w.stock[Ware::Tools] > 0)
            };
            if !self
                .buildings
                .iter()
                .enumerate()
                .any(|(w, bl)| w as u32 != b && stocked(bl))
            {
                continue;
            }
            let flag = self.buildings[b as usize].flag;
            let dist = self.road_steps(flag);
            let source = (0..self.buildings.len())
                .filter(|&w| w as u32 != b && stocked(&self.buildings[w]))
                .map(|w| (dist[self.buildings[w].flag as usize], w))
                .filter(|&(d, _)| d != UNREACHABLE)
                .min();
            let Some((_, w)) = source else { continue };
            let wf = self.buildings[w].flag;
            let start = self.flags[wf as usize].node;
            let Some(route) = self.road_route(start, flag) else {
                continue;
            };
            if tool {
                self.buildings[w].stock[Ware::Tools] -= 1;
            }
            // Even at the larger castle, the door is one step back from the flag.
            let mut walker = Walker::new(self.map.neighbor(start, NW).expect("warehouse door"));
            let mut path = vec![start];
            path.extend(route);
            path.push(self.buildings[b as usize].node);
            walker.set_path(path);
            self.recruits.push(Recruit {
                building: b,
                walker,
            });
        }
    }

    /// Re-plan every recruit's walk along the roads after the road network changed, from where
    /// they will stand once their current step is done. One stepping in at its building's door
    /// keeps going.
    fn reroute_recruits(&mut self) {
        for i in 0..self.recruits.len() {
            let r = &self.recruits[i];
            let b = &self.buildings[r.building as usize];
            let Some(mut path) = self.road_route(r.walker.stop_node(), b.flag) else {
                continue;
            };
            path.push(b.node);
            self.recruits[i].walker.reroute(path);
        }
    }

    /// The worker moves in: production can start, field workers get a body.
    fn staff(&mut self, b: usize) {
        let wid = self.workers.len() as u32;
        let bl = &mut self.buildings[b];
        bl.staffed = true;
        if let Job::Field { .. } = bl.kind.spec().job {
            bl.worker = Some(wid);
            let worker = Worker {
                building: b as u32,
                kind: bl.kind,
                walker: Walker::new(bl.node),
                state: WorkerState::Inside,
                timer: 20,
                carrying: None,
                target: None,
                prey: None,
            };
            self.workers.push(worker);
        }
    }

    /// Enough of everything this building makes is in store already.
    pub fn saturated(&self, kind: BuildingKind) -> bool {
        let out = kind.outputs();
        !out.is_empty() && out.iter().all(|&w| self.stored[w] >= self.stock_target[w])
    }

    /// Workshops and mines: wait for one of each input (and, for mines, something left to dig).
    fn produce(&mut self, b: usize, outputs: &[Ware], ticks: u32, dig: Option<Deposit>) {
        let saturated = self.saturated(self.buildings[b].kind);
        let bl = &mut self.buildings[b];
        if bl.work_timer > 0 {
            bl.work_timer -= 1;
            if bl.work_timer == 0 {
                let ware = outputs[bl.cycles as usize % outputs.len()];
                bl.cycles += 1;
                bl.output.push(ware);
                self.produced[ware] += 1;
            }
            return;
        }
        if bl.output.len() >= OUTPUT_CAP || !bl.inputs_ready() || saturated {
            return;
        }
        if let Some(kind) = dig {
            let node = bl.node;
            let spot = self.nodes_within_iter(node, MINE_RADIUS).find(|&x| {
                let r = self.map.resource[x as usize];
                r.kind == kind && r.amount > 0
            });
            let Some(spot) = spot else {
                self.buildings[b].exhausted = true;
                return;
            };
            let r = &mut self.map.resource[spot as usize];
            r.amount -= 1;
            if r.amount == 0 {
                r.kind = Deposit::None;
            }
        }
        let bl = &mut self.buildings[b];
        bl.consume_inputs();
        bl.work_timer = ticks;
    }

    fn update_worker(&mut self, wi: usize) {
        let arrived = self.workers[wi].walker.tick();
        let b = self.workers[wi].building as usize;
        let kind = self.workers[wi].kind;
        let home = self.buildings[b].node;
        let Job::Field {
            task,
            radius,
            work,
            rest,
        } = kind.spec().job
        else {
            return;
        };
        match self.workers[wi].state {
            WorkerState::Inside => {
                if self.workers[wi].timer > 0 {
                    self.workers[wi].timer -= 1;
                    return;
                }
                if self.buildings[b].output.len() >= OUTPUT_CAP || self.saturated(kind) {
                    return;
                }
                let found = if task == Task::Hunt {
                    self.find_prey(wi, home, radius)
                } else {
                    self.find_target(task, home, radius)
                };
                match found {
                    Some((target, path)) => {
                        self.reserved[target as usize] = true;
                        let w = &mut self.workers[wi];
                        w.target = Some(target);
                        w.walker.set_path(path);
                        w.state = WorkerState::GoingOut;
                    }
                    None => self.workers[wi].timer = rest * 3,
                }
            }
            WorkerState::GoingOut => {
                if arrived {
                    let w = &mut self.workers[wi];
                    w.state = WorkerState::Working;
                    w.timer = work;
                }
            }
            WorkerState::Working => {
                if self.workers[wi].timer > 0 {
                    self.workers[wi].timer -= 1;
                    return;
                }
                let t = self.workers[wi].target.take().unwrap();
                self.reserved[t as usize] = false;
                let carrying = self.finish_task(wi, task, t);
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
                    w.timer = rest;
                    if let Some(ware) = w.carrying.take() {
                        self.buildings[b].output.push(ware);
                        self.produced[ware] += 1;
                    }
                }
            }
        }
    }

    /// The worker is done at node `t`: change the map and return what they bring home.
    fn finish_task(&mut self, wi: usize, task: Task, t: NodeId) -> Option<Ware> {
        let ti = t as usize;
        match task {
            Task::CutTree => matches!(self.map.object[ti], Object::Tree { .. }).then(|| {
                self.map.object.set(ti, Object::None);
                Ware::Log
            }),
            Task::Quarry => match self.map.object[ti] {
                Object::Rock { amount } => {
                    self.map.object.set(
                        ti,
                        if amount <= 1 {
                            Object::None
                        } else {
                            Object::Rock { amount: amount - 1 }
                        },
                    );
                    Some(Ware::Stone)
                }
                _ => None,
            },
            Task::PlantTree => {
                if self.map.object[ti] == Object::None && self.map.road[ti].is_none() {
                    self.map.object.set(ti, Object::Tree { age: 0 });
                }
                None
            }
            Task::Farm => match self.map.object[ti] {
                Object::Field { age } if age >= GRAIN_RIPE => {
                    self.map.object.set(ti, Object::None);
                    Some(Ware::Grain)
                }
                Object::None if self.map.road[ti].is_none() => {
                    self.map.object.set(ti, Object::Field { age: 0 });
                    None
                }
                _ => None,
            },
            Task::Fish => {
                let water = self.map.neighbors(t).find(|&nb| {
                    let r = self.map.resource[nb as usize];
                    r.kind == Deposit::Fish && r.amount > 0
                })?;
                let r = &mut self.map.resource[water as usize];
                r.amount -= 1;
                if r.amount == 0 {
                    r.kind = Deposit::None;
                }
                Some(Ware::Fish)
            }
            Task::Hunt => {
                let prey = self.workers[wi].prey.take()?;
                self.animals.remove(&prey).map(|_| Ware::Meat)
            }
        }
    }

    fn find_target(
        &mut self,
        task: Task,
        home: NodeId,
        radius: u32,
    ) -> Option<(NodeId, Vec<NodeId>)> {
        let (parent, candidates) = {
            let m = &self.map;
            let reserved = &self.reserved;
            let ruins = &self.ruins;
            let walkable = |n: NodeId| {
                m.terrain[n as usize] != Terrain::Water
                    && !matches!(m.object[n as usize], Object::Building(_))
                    && !ruins.blocks(n)
            };
            let (parent, order) = self.bfs_parent_order([home], radius, walkable, None);
            let unreserved = order.get(1..).unwrap_or(&[]);
            // Free grass away from buildings and flags, for planting.
            let plantable = |n: NodeId| {
                let i = n as usize;
                !reserved[i]
                    && m.dist(n, home) >= 2
                    && m.terrain[i] == Terrain::Grass
                    && m.object[i] == Object::None
                    && m.road[i].is_none()
                    && !ruins.blocks(n)
                    && m.neighbors(n).all(|nb| {
                        !matches!(m.object[nb as usize], Object::Building(_) | Object::Flag(_))
                    })
            };
            let first = |ok: &dyn Fn(usize) -> bool| -> Vec<NodeId> {
                unreserved
                    .iter()
                    .copied()
                    .find(|&n| !reserved[n as usize] && ok(n as usize))
                    .into_iter()
                    .collect()
            };
            let candidates: Vec<NodeId> = match task {
                Task::CutTree => {
                    first(&|i| matches!(m.object[i], Object::Tree { age } if age >= TREE_MATURE))
                }
                Task::Quarry => first(&|i| matches!(m.object[i], Object::Rock { .. })),
                Task::Fish => first(&|i| {
                    m.neighbors(i as NodeId).any(|nb| {
                        let r = m.resource[nb as usize];
                        r.kind == Deposit::Fish && r.amount > 0
                    })
                }),
                Task::PlantTree => unreserved
                    .iter()
                    .copied()
                    .filter(|&n| plantable(n))
                    .collect(),
                Task::Farm => {
                    let ripe = first(
                        &|i| matches!(m.object[i], Object::Field { age } if age >= GRAIN_RIPE),
                    );
                    if ripe.is_empty() {
                        unreserved
                            .iter()
                            .copied()
                            .filter(|&n| plantable(n))
                            .collect()
                    } else {
                        ripe
                    }
                }
                Task::Hunt => Vec::new(),
            };
            (parent, candidates)
        };
        if candidates.is_empty() {
            return None;
        }
        let target = candidates[self.rng.range(candidates.len() as u32) as usize];
        path_from(&parent, home, target).map(|p| (target, p))
    }

    /// The nearest unhunted animal within `radius`; it stops where it is and waits for the hunter.
    fn find_prey(&mut self, wi: usize, home: NodeId, radius: u32) -> Option<(NodeId, Vec<NodeId>)> {
        let (id, spot) = self
            .animals
            .iter()
            .filter(|(_, a)| !a.hunted && !self.reserved[a.walker.stop_node() as usize])
            .map(|(&id, a)| {
                (
                    self.map.dist(home, a.walker.stop_node()),
                    id,
                    a.walker.stop_node(),
                )
            })
            .filter(|&(d, _, _)| d <= radius)
            .min()
            .map(|(_, id, spot)| (id, spot))?;
        let path = self.walk_path(home, spot);
        let a = self.animals.get_mut(&id).unwrap();
        a.hunted = true;
        a.walker.path.clear();
        self.workers[wi].prey = Some(id);
        Some((spot, path))
    }

    fn walk_path(&self, from: NodeId, to: NodeId) -> Vec<NodeId> {
        let m = &self.map;
        let walkable = |n: NodeId| {
            n == to
                || (m.terrain[n as usize] != Terrain::Water
                    && !matches!(m.object[n as usize], Object::Building(_))
                    && !self.ruins.blocks(n))
        };
        let (parent, _) = self.bfs_parent_order([from], 64, walkable, Some(to));
        path_from(&parent, from, to).unwrap_or_else(|| vec![to])
    }

    // ------------------------------------------------------------- wild game

    fn spawn_animal(&mut self) {
        let hq = self.buildings[self.hq as usize].node;
        for _ in 0..20 {
            let n = self.rng.range(self.map.len() as u32);
            let i = n as usize;
            if self.map.is_interior(n)
                && self.map.terrain[i] == Terrain::Grass
                && matches!(self.map.object[i], Object::None | Object::Tree { .. })
                && self.map.dist(n, hq) >= 8
                && !self.ruins.animal_blocked(n)
            {
                let id = self.next_animal;
                self.next_animal += 1;
                let timer = self.rng.range(100);
                self.animals.insert(
                    id,
                    Animal {
                        walker: Walker::new(n),
                        hunted: false,
                        timer,
                    },
                );
                return;
            }
        }
    }

    fn update_animals(&mut self) {
        if self.tick.is_multiple_of(600) && self.animals.len() < MAX_ANIMALS {
            self.spawn_animal();
        }
        let map = &self.map;
        let ruins = &self.ruins;
        let rng = &mut self.rng;
        for a in self.animals.values_mut() {
            if !a.walker.tick() || a.hunted {
                continue;
            }
            if a.timer > 0 {
                a.timer -= 1;
                continue;
            }
            // Amble a few steps in a random direction over open ground.
            let mut at = a.walker.pos;
            let dir = rng.range(6) as usize;
            let steps = 1 + rng.range(3);
            let mut path = Vec::new();
            for _ in 0..steps {
                let Some(nb) = map.neighbor(at, dir) else {
                    break;
                };
                let open = map.is_interior(nb)
                    && map.terrain[nb as usize] == Terrain::Grass
                    && matches!(
                        map.object[nb as usize],
                        Object::None | Object::Tree { .. } | Object::Field { .. }
                    )
                    && ruins.can_step(map, at, nb);
                if !open {
                    break;
                }
                path.push(nb);
                at = nb;
            }
            let timer = 30 + rng.range(150);
            a.walker.set_path(path);
            a.timer = timer;
        }
    }

    // ---------------------------------------------------------------- carriers

    fn update_carrier(&mut self, ci: usize) {
        if !self.carriers[ci].walker.tick() {
            return;
        }
        let rid = self.carriers[ci].road;
        let len = self.roads[rid as usize].path.len();
        let end_idx = |e: usize| if e == 0 { 0 } else { len - 1 };
        match self.carriers[ci].job {
            CarrierJob::Joining => {
                let path = &self.roads[rid as usize].path;
                let pos = self.carriers[ci].walker.pos;
                match path.iter().position(|&x| x == pos) {
                    Some(i) => {
                        self.carriers[ci].idx = i;
                        self.carriers[ci].job = CarrierJob::Idle;
                        self.carrier_look_for_work(ci);
                    }
                    None => {
                        // Off its road: it was split on the way, or a donkey from a save made before
                        // #54 finished its cross-country path somewhere else. Only such a donkey can
                        // stand off the roads, and only it walks cross-country again.
                        let p = match self.route_to_road(pos, rid) {
                            Some(p) => p,
                            None => self.walk_path(pos, path[len / 2]),
                        };
                        self.carriers[ci].walker.set_path(p);
                    }
                }
            }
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
                let dest_flag = self.goods[&gid]
                    .dest
                    .map(|d| self.buildings[d as usize].flag);
                if dest_flag == Some(f) {
                    self.flags[f as usize].waiting.retain(|&c| c != ci as u32);
                    self.carriers[ci].carrying = None;
                    self.carriers[ci].job = CarrierJob::Idle;
                    self.deliver(gid);
                    self.carrier_look_for_work(ci);
                } else if self.flags[f as usize].has_room_for(ci as u32) {
                    self.flags[f as usize].waiting.retain(|&c| c != ci as u32);
                    self.carriers[ci].carrying = None;
                    self.carriers[ci].job = CarrierJob::Idle;
                    self.put_good_on_flag(gid, f);
                    self.carrier_look_for_work(ci);
                } else if let Some(other) = self.flags[f as usize].goods.iter().copied().find(|g| {
                    let g = &self.goods[g];
                    g.next_road == Some(rid) && !g.reserved
                }) {
                    // Flag is full but something wants to travel back: swap goods (prevents deadlock).
                    self.flags[f as usize].waiting.retain(|&c| c != ci as u32);
                    self.flags[f as usize].goods.retain(|&g| g != other);
                    self.goods.get_mut(&other).unwrap().flag = None;
                    self.put_good_on_flag(gid, f);
                    self.carriers[ci].carrying = Some(other);
                    self.carriers[ci].job = CarrierJob::Deliver { end: 1 - end };
                    self.carrier_walk_to(ci, end_idx(1 - end));
                } else if !self.flags[f as usize].waiting.contains(&(ci as u32)) {
                    // Wait at the full flag, behind whoever got here first.
                    self.flags[f as usize].waiting.push(ci as u32);
                }
            }
        }
    }

    fn carrier_look_for_work(&mut self, ci: usize) {
        let rid = self.carriers[ci].road;
        let road = &self.roads[rid as usize];
        let len = road.path.len();
        let idx = self.carriers[ci].idx;
        let order = if idx * 2 < len { [0, 1] } else { [1, 0] };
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
        let road = c.road as usize;
        let from = c.idx;
        if target > from {
            let slice = &self.roads[road].path[from + 1..=target];
            self.carriers[ci].walker.set_path(slice.iter().copied());
        } else {
            let slice = &self.roads[road].path[target..from];
            self.carriers[ci]
                .walker
                .set_path(slice.iter().rev().copied());
        }
    }

    // ------------------------------------------------------------------ goods

    fn spawn_good(&mut self, ware: Ware, flag: u32, dest: Option<u32>) -> u32 {
        let id = self.next_good;
        self.next_good += 1;
        self.goods.insert(
            id,
            Good {
                ware,
                flag: None,
                dest,
                next_road: None,
                reserved: false,
            },
        );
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
        let w = g.ware;
        let bl = &mut self.buildings[b as usize];
        match &mut bl.state {
            BuildState::Construction { delivered, .. } => delivered[w] += 1,
            BuildState::Active => bl.stock[w] += 1,
        }
        bl.incoming[w] = bl.incoming[w].saturating_sub(1);
    }

    fn is_warehouse(&self, b: usize) -> bool {
        let bl = &self.buildings[b];
        bl.is_active() && bl.kind.is_warehouse()
    }

    /// Match free goods and warehouse stock with building requests, send donkeys to busy roads,
    /// and refresh routes.
    fn dispatch(&mut self) {
        let mut cache: BTreeMap<u32, (Vec<u32>, Vec<Option<u32>>)> = BTreeMap::new();
        let warehouses: Vec<usize> = (0..self.buildings.len())
            .filter(|&b| self.is_warehouse(b))
            .collect();

        let free: Vec<u32> = self
            .goods
            .iter()
            .filter(|(_, g)| g.flag.is_some() && !g.reserved)
            .map(|(&id, _)| id)
            .collect();
        for gid in free {
            let (ware, f, mut dest) = {
                let g = &self.goods[&gid];
                (g.ware, g.flag.unwrap(), g.dest)
            };
            // Goods without a consumer (or just heading to storage) look for a building that needs them,
            // else for the nearest warehouse.
            let flexible = dest.is_none_or(|d| self.is_warehouse(d as usize));
            if flexible {
                let dist = &cache.entry(f).or_insert_with(|| self.flag_dijkstra(f)).0;
                let mut best: Option<(u32, u32)> = None;
                for (bi, b) in self.buildings.iter().enumerate() {
                    if b.demand(ware) == 0 {
                        continue;
                    }
                    let d = dist[b.flag as usize];
                    if d != UNREACHABLE && best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, bi as u32));
                    }
                }
                if let Some((_, bi)) = best {
                    self.buildings[bi as usize].incoming[ware] += 1;
                    dest = Some(bi);
                } else if dest.is_none() {
                    dest = warehouses
                        .iter()
                        .map(|&w| (dist[self.buildings[w].flag as usize], w as u32))
                        .filter(|&(d, _)| d != UNREACHABLE)
                        .min()
                        .map(|(_, w)| w);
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

        // Warehouses hand out stock to whoever asks, nearest warehouse first.
        for &w in &warehouses {
            let wf = self.buildings[w].flag;
            cache.entry(wf).or_insert_with(|| self.flag_dijkstra(wf));
        }
        for bi in 0..self.buildings.len() {
            if self.is_warehouse(bi) {
                continue;
            }
            let bf = self.buildings[bi].flag as usize;
            for ware in Ware::ALL {
                while self.buildings[bi].demand(ware) > 0 {
                    let source = warehouses
                        .iter()
                        .filter_map(|&w| {
                            let wf = self.buildings[w].flag;
                            let d = cache[&wf].0[bf];
                            (d != UNREACHABLE
                                && self.buildings[w].stock[ware] > 0
                                && self.flags[wf as usize].has_room())
                            .then_some((d, w))
                        })
                        .min()
                        .map(|(_, w)| w);
                    let Some(w) = source else { break };
                    self.buildings[w].stock[ware] -= 1;
                    self.buildings[bi].incoming[ware] += 1;
                    let wf = self.buildings[w].flag;
                    self.spawn_good(ware, wf, Some(bi as u32));
                }
            }
        }

        self.send_recruits();

        // Busy roads get a donkey from the nearest warehouse that has one.
        for r in 0..self.roads.len() {
            let road = &self.roads[r];
            let waiting = road
                .ends
                .iter()
                .flat_map(|&f| &self.flags[f as usize].goods)
                .filter(|g| self.goods[g].next_road == Some(r as u32))
                .count() as u32;
            let load = road.load - road.load / 8 + waiting * 8;
            self.roads[r].load = load;
            if load < DONKEY_LOAD || self.roads[r].donkey.is_some() {
                continue;
            }
            let end = self.roads[r].ends[0] as usize;
            let source = warehouses
                .iter()
                .filter_map(|&w| {
                    let wf = self.buildings[w].flag;
                    let d = cache[&wf].0[end];
                    (d != UNREACHABLE && self.buildings[w].stock[Ware::Donkey] > 0)
                        .then_some((d, w))
                })
                .min()
                .map(|(_, w)| w);
            if let Some(w) = source {
                // Along the roads from the warehouse's flag to the middle of the road.
                let start = self.flags[self.buildings[w].flag as usize].node;
                let Some(path) = self.route_to_road(start, r as u32) else {
                    continue;
                };
                self.buildings[w].stock[Ware::Donkey] -= 1;
                let mut c = Carrier::new(r as u32, start, 0, true);
                c.job = CarrierJob::Joining;
                c.walker.set_path(path);
                self.roads[r].donkey = Some(self.carriers.len() as u32);
                self.carriers.push(c);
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
                Object::Field { age } => 5 | (age as u64) << 8,
            });
        }
        for r in &self.map.resource {
            h.add(r.amount as u64);
        }
        for b in &self.buildings {
            for v in b.stock.0.iter().chain(&b.incoming.0) {
                h.add(*v as u64);
            }
            h.add(b.output.len() as u64);
            h.add(b.work_timer as u64);
            h.add(b.staffed as u64);
        }
        for r in &self.roads {
            h.add(r.load as u64);
        }
        // Only non-empty queues, so worlds without waiting carriers hash as before queues existed.
        for (fi, f) in self
            .flags
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.waiting.is_empty())
        {
            h.add(fi as u64);
            for &c in &f.waiting {
                h.add(c as u64);
            }
        }
        for c in &self.carriers {
            h.add(c.walker.pos as u64);
            h.add(c.walker.step as u64);
        }
        for w in &self.workers {
            h.add(w.walker.pos as u64);
            h.add(w.timer as u64);
        }
        // Only while someone walks in, so worlds without recruits hash as before they existed.
        if !self.recruits.is_empty() {
            h.add(self.recruits.len() as u64);
            for r in &self.recruits {
                h.add(r.building as u64);
                h.add(r.walker.pos as u64);
                h.add(r.walker.step as u64);
            }
        }
        for (id, a) in &self.animals {
            h.add(*id as u64);
            h.add(a.walker.pos as u64);
        }
        for (id, g) in &self.goods {
            h.add(*id as u64);
            h.add(g.flag.map_or(u64::MAX, |f| f as u64));
            h.add(g.dest.map_or(u64::MAX, |d| d as u64));
        }
        // Only once something is found or dug, so older worlds hash as before digs existed.
        if !self.found.is_empty() || self.buildings.iter().any(|b| b.dig.is_some()) {
            h.add(self.found.len() as u64);
            for &n in &self.found {
                h.add(n as u64);
            }
            for (bi, b) in self.buildings.iter().enumerate() {
                let Some(d) = b.dig else { continue };
                h.add(bi as u64);
                h.add(d.ruin as u64);
                h.add(d.tier as u64);
                h.add(match b.state {
                    BuildState::Construction { progress, .. } => progress as u64,
                    BuildState::Active => u64::MAX,
                });
            }
        }
        if self.portal_cooldown > 0 {
            h.add(self.portal_cooldown as u64);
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
