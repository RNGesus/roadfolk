//! Non-authoritative transport performance observer and Works Office diagnostics.
//!
//! Tracks delivery transit times, flag dwell times, flag saturation, blocked carriers, and
//! per-building supply diagnostics without mutating [`World`], touching the RNG, or affecting
//! [`World::checksum`] and save-file compatibility.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use crate::economy::{FOOD, Ware};
use crate::map::NodeId;
use crate::world::{
    BuildState, CarrierJob, FLAG_CAPACITY, STEP_TICKS, TICKS_PER_SECOND, UNREACHABLE, World,
};

/// Flag dwell above which a waiting good is considered busy/queued (10 s of sim time; calibrated
/// just above the seed-7 balanced economy's 9.6 s p95).
pub const FLAG_DWELL_BUSY_TICKS: u64 = 10 * TICKS_PER_SECOND as u64;
/// Flag dwell above which a waiting good is considered stalled/jammed (25 s of sim time; above
/// normal startup bursts while catching long-road and bottleneck queues cleanly).
pub const FLAG_DWELL_STALLED_TICKS: u64 = 25 * TICKS_PER_SECOND as u64;
/// Ratio of actual transit time to pure free-flow walking time (`steps * STEP_TICKS`) above which
/// a route is congested. Balanced multi-building economies average ~2–4x due to midpoint fetches.
pub const DELAY_RATIO_CONGESTED: f32 = 4.0;
/// Maximum recent completed samples retained for percentile summaries.
const SAMPLE_WINDOW: usize = 8192;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowState {
    #[default]
    Flowing,
    Busy,
    Stalled,
}

impl FlowState {
    pub fn label(self) -> &'static str {
        match self {
            FlowState::Flowing => "flowing",
            FlowState::Busy => "busy",
            FlowState::Stalled => "stalled",
        }
    }

    pub fn from_flag_dwell(dwell_ticks: u64, full_and_blocked: bool) -> Self {
        if dwell_ticks >= FLAG_DWELL_STALLED_TICKS
            || (full_and_blocked && dwell_ticks >= FLAG_DWELL_BUSY_TICKS / 2)
        {
            FlowState::Stalled
        } else if dwell_ticks >= FLAG_DWELL_BUSY_TICKS || full_and_blocked {
            FlowState::Busy
        } else {
            FlowState::Flowing
        }
    }
}

/// Diagnosed reason a building's requested ware is not yet on site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplyIssue {
    /// Site flag has no road path to any active warehouse.
    RouteDisconnected,
    /// Connected to a warehouse, nothing is incoming, and no reachable warehouse has stock.
    StockUnavailable,
    /// At least one incoming (or warehouse-queued) good is delayed at a bottleneck flag.
    DelayedOnRoad {
        flag: u32,
        dwell_ticks: u64,
        flag_full: bool,
        carrier_blocked: bool,
    },
    /// Supplies are moving normally along the road network.
    OnTheRoad { eta_ticks: u64, elapsed_ticks: u64 },
    /// The building's worker is walking in from a warehouse with its tool (#39).
    WorkerOnTheRoad { eta_ticks: u64 },
}

/// Works Office diagnostic row for one unmet ware (or food group) at a building or site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WareSupplyDiagnosis {
    pub ware: Ware,
    /// True when this diagnosis represents a multi-ware food slot (`FOOD`: fish/meat/bread)
    /// rather than one specific ware.
    pub is_food_group: bool,
    pub here: u32,
    pub incoming: u32,
    pub missing: u32,
    pub need: u32,
    /// Sim ticks since this building has continuously been waiting (construction or empty slot).
    pub waiting_ticks: u64,
    pub issue: SupplyIssue,
}

impl WareSupplyDiagnosis {
    /// Display label: `"Food"` for an unsatisfied food group, or the specific ware name.
    pub fn label(&self) -> &'static str {
        if self.is_food_group
            && (self.incoming == 0
                || !matches!(
                    self.issue,
                    SupplyIssue::DelayedOnRoad { .. } | SupplyIssue::OnTheRoad { .. }
                ))
        {
            slot_ware_label(FOOD, self.ware)
        } else {
            self.ware.name()
        }
    }
}

/// Live snapshot for inspecting a single flag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlagSnapshot {
    pub occupancy: usize,
    pub max_occupancy: usize,
    pub oldest_dwell_ticks: u64,
    pub max_dwell_ticks: u64,
    pub avg_dwell_ticks: f32,
    pub blocked_carriers: u32,
    pub ticks_at_capacity: u64,
    pub state: FlowState,
}

/// Urgency tier for entries shown in the Works Office settlement overview.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueSeverity {
    /// Highest urgency: disconnected site, blocked carrier, or stalled flag.
    High,
    /// Moderate urgency: busy/congested flag or missing storehouse stock.
    Medium,
}

/// One actionable problem surfaced by a built Works office.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// Site or active workshop has no road path to any active warehouse.
    DisconnectedSite { building: u32 },
    /// Building's requested ware is delayed or blocked at a specific bottleneck flag.
    DelayedDelivery {
        building: u32,
        ware: Ware,
        is_food_group: bool,
        here: u32,
        incoming: u32,
        missing: u32,
        flag: u32,
        dwell_ticks: u64,
        flag_full: bool,
        carrier_blocked: bool,
    },
    /// Connected building has unmet demand and zero stock in reachable warehouses.
    StockShortage {
        building: u32,
        ware: Ware,
        is_food_group: bool,
        here: u32,
        incoming: u32,
        missing: u32,
        waiting_ticks: u64,
    },
    /// A road flag is currently busy, stalled, or blocking carriers from unloading.
    CongestedFlag {
        flag: u32,
        occupancy: usize,
        oldest_dwell_ticks: u64,
        blocked_carriers: u32,
        state: FlowState,
    },
}

/// Entry on the Works Office issue board, paired with the map node to pin or jump to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettlementIssue {
    pub severity: IssueSeverity,
    pub target_node: NodeId,
    pub kind: IssueKind,
}

/// Aggregate transport performance metrics over the observed simulation interval.
#[derive(Clone, Debug, Default)]
pub struct TransportSummary {
    pub observed_ticks: u64,
    pub completed_deliveries: u64,
    pub in_flight_goods: usize,
    pub avg_transit_secs: f32,
    pub p50_transit_secs: f32,
    pub p95_transit_secs: f32,
    pub max_transit_secs: f32,
    pub avg_delay_ratio: f32,
    pub avg_flag_dwell_secs: f32,
    pub p95_flag_dwell_secs: f32,
    pub max_flag_dwell_secs: f32,
    pub avg_order_lead_secs: f32,
    pub max_flag_occupancy: usize,
    pub total_ticks_at_capacity: u64,
    pub blocked_carrier_secs: f32,
    pub max_road_load: u32,
    /// `(flag_id, max_dwell_secs, max_occupancy)` of the flag with the longest observed wait.
    pub worst_flag: Option<(u32, f32, usize)>,
    /// `(road_id, max_load, steps)` of the busiest road segment (with its step count when the peak occurred).
    pub worst_road: Option<(u32, u32, usize)>,
    pub disconnected_sites: usize,
    pub stock_starved_sites: usize,
    pub delayed_sites: usize,
}

#[derive(Clone, Debug)]
struct GoodTrace {
    ware: Ware,
    dest: Option<u32>,
    dispatched_at: Option<u64>,
    ideal_transit_ticks: u64,
    current_flag: Option<u32>,
    flag_since: u64,
    total_dwell_ticks: u64,
    /// Consecutive ticks the carrier carrying this good has been stalled at its current full flag.
    current_blocked_ticks: u64,
}

#[derive(Clone, Debug, Default)]
struct FlagStats {
    max_occupancy: usize,
    ticks_at_capacity: u64,
    current_blocked_carriers: u32,
    blocked_ticks: u64,
    completed_waits: u64,
    total_wait_ticks: u64,
    max_dwell_ticks: u64,
}

#[derive(Clone, Debug, Default)]
struct RoadStats {
    last_ends: [u32; 2],
    last_steps: usize,
    max_load: u32,
    max_load_steps: usize,
    carrying_ticks: u64,
    idle_ticks: u64,
    blocked_ticks: u64,
}

#[derive(Clone, Debug, Default)]
pub struct TransportMetrics {
    observed_ticks: u64,
    goods: BTreeMap<u32, GoodTrace>,
    flags: Vec<FlagStats>,
    roads: Vec<RoadStats>,
    /// Tracks whether each building was active on the previous tick so construction demand clocks
    /// are cleared once upon completion.
    building_active: Vec<bool>,
    /// Tick when `(building_id, slot_key_ware)` started continuously waiting (construction item
    /// still short of `cost`, unstaffed tool, or active input slot at `have == 0`).
    demand_since: BTreeMap<(u32, Ware), u64>,
    completed_deliveries: u64,
    total_transit_ticks: u64,
    max_transit_ticks: u64,
    delay_ratio_sum: f64,
    delay_ratio_count: u64,
    completed_dwells: u64,
    total_dwell_ticks: u64,
    max_dwell_ticks: u64,
    completed_orders: u64,
    total_order_lead_ticks: u64,
    blocked_carrier_ticks: u64,
    transit_samples: VecDeque<u64>,
    dwell_samples: VecDeque<u64>,
}

impl TransportMetrics {
    /// Create a fresh observer seeded from the current state of `world`.
    pub fn new(world: &World) -> Self {
        let mut m = Self::default();
        m.sync_sizes(world);
        let now = world.tick;

        // Seed current flag occupancies, road loads/topology, and blocked carriers so snapshots
        // taken immediately after `new()` never report maxima below live values.
        for (fi, f) in world.flags.iter().enumerate() {
            m.flags[fi].max_occupancy = f.goods.len();
        }
        for (ri, r) in world.roads.iter().enumerate() {
            let steps = r.path.len().saturating_sub(1);
            m.roads[ri].last_ends = r.ends;
            m.roads[ri].last_steps = steps;
            m.roads[ri].max_load = r.load;
            m.roads[ri].max_load_steps = steps;
        }
        for c in &world.carriers {
            if let CarrierJob::Deliver { end } = c.job {
                if !c.walker.is_moving() && c.carrying.is_some() {
                    let target_flag = world.roads[c.road as usize].ends[end] as usize;
                    m.flags[target_flag].current_blocked_carriers += 1;
                }
            }
        }
        let mut free_flow_cache = BTreeMap::new();
        for (&gid, g) in &world.goods {
            let ideal = g.dest.map_or(0, |dest| {
                ideal_ticks_for_good(world, gid, g.flag, dest, &mut free_flow_cache)
            });
            m.goods.insert(
                gid,
                GoodTrace {
                    ware: g.ware,
                    dest: g.dest,
                    dispatched_at: g.dest.map(|_| now),
                    ideal_transit_ticks: ideal,
                    current_flag: g.flag,
                    flag_since: now,
                    total_dwell_ticks: 0,
                    current_blocked_ticks: 0,
                },
            );
        }
        m.update_demand_clocks(world, now);
        m
    }

    fn sync_sizes(&mut self, world: &World) {
        if self.flags.len() < world.flags.len() {
            self.flags
                .resize_with(world.flags.len(), FlagStats::default);
        }
        if self.roads.len() < world.roads.len() {
            let start = self.roads.len();
            self.roads
                .resize_with(world.roads.len(), RoadStats::default);
            for (ri, r) in world.roads.iter().enumerate().skip(start) {
                let steps = r.path.len().saturating_sub(1);
                self.roads[ri].last_ends = r.ends;
                self.roads[ri].last_steps = steps;
                self.roads[ri].max_load_steps = steps;
            }
        }
        if self.building_active.len() < world.buildings.len() {
            let start = self.building_active.len();
            self.building_active.resize(world.buildings.len(), false);
            for (bi, b) in world.buildings.iter().enumerate().skip(start) {
                self.building_active[bi] = b.is_active();
            }
        }
    }

    /// Observe the state of `world` after one [`World::tick`].
    pub fn observe(&mut self, world: &World) {
        self.sync_sizes(world);
        self.observed_ticks += 1;
        let now = world.tick;

        // 1. Complete goods that disappeared since the previous tick (delivered).
        let mut gone = Vec::new();
        for &gid in self.goods.keys() {
            if !world.goods.contains_key(&gid) {
                gone.push(gid);
            }
        }
        for gid in gone {
            let Some(trace) = self.goods.remove(&gid) else {
                continue;
            };
            if let Some(f) = trace.current_flag {
                let dwell = now.saturating_sub(trace.flag_since);
                self.record_dwell(f, dwell);
            }
            if let Some(start) = trace.dispatched_at {
                let elapsed = now.saturating_sub(start);
                self.completed_deliveries += 1;
                self.total_transit_ticks += elapsed;
                self.max_transit_ticks = self.max_transit_ticks.max(elapsed);
                push_sample(&mut self.transit_samples, elapsed);
                if trace.ideal_transit_ticks > 0 {
                    self.delay_ratio_sum += elapsed as f64 / trace.ideal_transit_ticks as f64;
                    self.delay_ratio_count += 1;
                }
                if let Some(dest) = trace.dest {
                    let key_ware = if FOOD.contains(&trace.ware)
                        && !self.demand_since.contains_key(&(dest, trace.ware))
                    {
                        FOOD[0]
                    } else {
                        trace.ware
                    };
                    if let Some(order_start) = self.demand_since.get(&(dest, key_ware)).copied() {
                        self.completed_orders += 1;
                        self.total_order_lead_ticks += now.saturating_sub(order_start);
                    }
                }
            }
        }

        // 2. Update active goods: dispatches/redirects, flag arrivals/departures, live maxima.
        let mut free_flow_cache = BTreeMap::new();
        for (&gid, g) in &world.goods {
            if let Some(trace) = self.goods.get_mut(&gid) {
                if trace.dest != g.dest {
                    trace.dest = g.dest;
                    if let Some(dest) = g.dest {
                        // Restart transit clock & free-flow baseline for the new destination so
                        // warehouse-to-consumer redirects don't mix legs.
                        trace.dispatched_at = Some(now);
                        trace.ideal_transit_ticks =
                            ideal_ticks_for_good(world, gid, g.flag, dest, &mut free_flow_cache);
                    } else {
                        trace.dispatched_at = None;
                        trace.ideal_transit_ticks = 0;
                    }
                }
                let mut finished_wait: Option<(u32, u64)> = None;
                let mut live_dwell: Option<(u32, u64)> = None;
                match (trace.current_flag, g.flag) {
                    (Some(prev), Some(curr)) if prev == curr => {
                        trace.current_blocked_ticks = 0;
                        live_dwell = Some((curr, now.saturating_sub(trace.flag_since)));
                    }
                    (Some(prev), Some(curr)) => {
                        let dwell = now.saturating_sub(trace.flag_since);
                        trace.total_dwell_ticks += dwell;
                        trace.current_flag = Some(curr);
                        trace.flag_since = now;
                        trace.current_blocked_ticks = 0;
                        finished_wait = Some((prev, dwell));
                    }
                    (Some(prev), None) => {
                        let dwell = now.saturating_sub(trace.flag_since);
                        trace.total_dwell_ticks += dwell;
                        trace.current_flag = None;
                        trace.current_blocked_ticks = 0;
                        finished_wait = Some((prev, dwell));
                    }
                    (None, Some(curr)) => {
                        trace.current_flag = Some(curr);
                        trace.flag_since = now;
                        trace.current_blocked_ticks = 0;
                    }
                    (None, None) => {}
                }
                let dispatched_at = trace.dispatched_at;
                if let Some((curr, dwell)) = live_dwell {
                    self.max_dwell_ticks = self.max_dwell_ticks.max(dwell);
                    let fs = &mut self.flags[curr as usize];
                    fs.max_dwell_ticks = fs.max_dwell_ticks.max(dwell);
                }
                if let Some((prev, dwell)) = finished_wait {
                    self.record_dwell(prev, dwell);
                }
                if let Some(start) = dispatched_at {
                    self.max_transit_ticks = self.max_transit_ticks.max(now.saturating_sub(start));
                }
            } else {
                let ideal = g.dest.map_or(0, |dest| {
                    ideal_ticks_for_good(world, gid, g.flag, dest, &mut free_flow_cache)
                });
                self.goods.insert(
                    gid,
                    GoodTrace {
                        ware: g.ware,
                        dest: g.dest,
                        dispatched_at: g.dest.map(|_| now),
                        ideal_transit_ticks: ideal,
                        current_flag: g.flag,
                        flag_since: now,
                        total_dwell_ticks: 0,
                        current_blocked_ticks: 0,
                    },
                );
            }
        }

        // 3. Flag occupancy and topology-aware road load.
        for (fi, f) in world.flags.iter().enumerate() {
            let fs = &mut self.flags[fi];
            fs.current_blocked_carriers = 0;
            fs.max_occupancy = fs.max_occupancy.max(f.goods.len());
            if f.goods.len() >= FLAG_CAPACITY {
                fs.ticks_at_capacity += 1;
            }
        }
        for (ri, r) in world.roads.iter().enumerate() {
            let steps = r.path.len().saturating_sub(1);
            let rs = &mut self.roads[ri];
            if rs.last_ends != r.ends || rs.last_steps != steps {
                // Road was split (shortened to a new endpoint): reset segment peak so an old
                // pre-split peak isn't paired with the new shortened segment length.
                rs.last_ends = r.ends;
                rs.last_steps = steps;
                rs.max_load = r.load;
                rs.max_load_steps = steps;
                rs.carrying_ticks = 0;
                rs.idle_ticks = 0;
                rs.blocked_ticks = 0;
            } else if r.load >= rs.max_load {
                rs.max_load = r.load;
                rs.max_load_steps = steps;
            }
        }

        // 4. Carrier utilization & blocked-at-full-flag detection.
        for c in &world.carriers {
            let rs = &mut self.roads[c.road as usize];
            match c.job {
                CarrierJob::Deliver { end } if !c.walker.is_moving() && c.carrying.is_some() => {
                    rs.blocked_ticks += 1;
                    self.blocked_carrier_ticks += 1;
                    let target_flag = world.roads[c.road as usize].ends[end] as usize;
                    self.flags[target_flag].current_blocked_carriers += 1;
                    self.flags[target_flag].blocked_ticks += 1;
                    if let Some(gid) = c.carrying {
                        if let Some(trace) = self.goods.get_mut(&gid) {
                            trace.current_blocked_ticks += 1;
                        }
                    }
                }
                CarrierJob::Deliver { .. } | CarrierJob::Fetch { .. } => {
                    rs.carrying_ticks += 1;
                    if let Some(gid) = c.carrying {
                        if let Some(trace) = self.goods.get_mut(&gid) {
                            trace.current_blocked_ticks = 0;
                        }
                    }
                }
                CarrierJob::Idle | CarrierJob::ToMiddle | CarrierJob::Joining => {
                    rs.idle_ticks += 1;
                }
            }
        }

        // 5. Building demand / starvation clocks (only relevant wares per building).
        self.update_demand_clocks(world, now);
    }

    fn record_dwell(&mut self, flag: u32, dwell: u64) {
        self.completed_dwells += 1;
        self.total_dwell_ticks += dwell;
        self.max_dwell_ticks = self.max_dwell_ticks.max(dwell);
        push_sample(&mut self.dwell_samples, dwell);
        if let Some(fs) = self.flags.get_mut(flag as usize) {
            fs.completed_waits += 1;
            fs.total_wait_ticks += dwell;
            fs.max_dwell_ticks = fs.max_dwell_ticks.max(dwell);
        }
    }

    fn update_demand_clocks(&mut self, world: &World, now: u64) {
        for (bi, b) in world.buildings.iter().enumerate() {
            let b_id = bi as u32;
            match b.state {
                BuildState::Construction { delivered, .. } => {
                    // Under-construction Storehouses need planks/stone like any other site.
                    self.building_active[bi] = false;
                    for (w, need) in b.cost().items() {
                        if delivered[w] < need {
                            self.demand_since.entry((b_id, w)).or_insert(now);
                        } else {
                            self.demand_since.remove(&(b_id, w));
                        }
                    }
                }
                BuildState::Active => {
                    if !self.building_active[bi] {
                        // Building just completed construction: clear its construction clocks once.
                        self.building_active[bi] = true;
                        for (w, _) in b.cost().items() {
                            self.demand_since.remove(&(b_id, w));
                        }
                    }
                    if b.kind.is_warehouse() {
                        continue;
                    }
                    if b.spec().tool {
                        if !b.staffed && b.stock[Ware::Tools] == 0 {
                            self.demand_since.entry((b_id, Ware::Tools)).or_insert(now);
                        } else {
                            self.demand_since.remove(&(b_id, Ware::Tools));
                        }
                    }
                    // Track active input starvation from when a slot actually runs dry (`have == 0`),
                    // not while the workshop is healthy below `slot.cap`.
                    for slot in b.kind.inputs() {
                        let key = slot.wares[0];
                        let have: u32 = slot.wares.iter().map(|&w| b.stock[w]).sum();
                        if have == 0 {
                            self.demand_since.entry((b_id, key)).or_insert(now);
                        } else {
                            self.demand_since.remove(&(b_id, key));
                        }
                    }
                }
            }
        }
    }

    /// Live diagnostic snapshot for a single flag.
    pub fn flag_snapshot(&self, world: &World, flag: u32) -> FlagSnapshot {
        let fi = flag as usize;
        let now = world.tick;
        let f = &world.flags[fi];
        let oldest = f
            .goods
            .iter()
            .filter_map(|gid| self.goods.get(gid))
            .map(|t| now.saturating_sub(t.flag_since))
            .max()
            .unwrap_or(0);
        let stats = self.flags.get(fi);
        let blocked = stats.map_or(0, |s| s.current_blocked_carriers);
        let avg = stats.filter(|s| s.completed_waits > 0).map_or(0.0, |s| {
            s.total_wait_ticks as f32 / s.completed_waits as f32
        });
        let full_and_blocked = f.goods.len() >= FLAG_CAPACITY && blocked > 0;
        FlagSnapshot {
            occupancy: f.goods.len(),
            max_occupancy: stats.map_or(f.goods.len(), |s| s.max_occupancy.max(f.goods.len())),
            oldest_dwell_ticks: oldest,
            max_dwell_ticks: stats.map_or(oldest, |s| s.max_dwell_ticks.max(oldest)),
            avg_dwell_ticks: avg,
            blocked_carriers: blocked,
            ticks_at_capacity: stats.map_or(0, |s| s.ticks_at_capacity),
            state: FlowState::from_flag_dwell(oldest, full_and_blocked),
        }
    }

    /// Diagnose unmet construction or input wares for building `bi` (the Works Office / site-board
    /// view). Returns one entry per ware (or food slot) that still needs delivery.
    pub fn diagnose_building(&self, world: &World, bi: usize) -> Vec<WareSupplyDiagnosis> {
        let b = &world.buildings[bi];
        if b.is_active() && b.kind.is_warehouse() {
            return Vec::new();
        }
        // Compute graph reachability and free-flow distances once per building instead of per ware.
        let (dist, _) = world.flag_dijkstra(b.flag);
        let reachable_warehouses: Vec<usize> = world
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, bl)| {
                bl.is_active() && bl.kind.is_warehouse() && dist[bl.flag as usize] != UNREACHABLE
            })
            .map(|(i, _)| i)
            .collect();
        let ff_steps = (!reachable_warehouses.is_empty()).then(|| free_flow_map(world, b.flag));

        let mut out = Vec::new();
        match b.state {
            BuildState::Construction { delivered, .. } => {
                for (w, need) in b.cost().items() {
                    let here = delivered[w];
                    if here >= need {
                        continue;
                    }
                    let incoming = b.incoming[w];
                    let missing = b.demand(w);
                    out.push(self.diagnose_ware(
                        world,
                        bi,
                        &[w],
                        w,
                        false,
                        here,
                        incoming,
                        missing,
                        need,
                        &dist,
                        &reachable_warehouses,
                        ff_steps.as_deref(),
                    ));
                }
            }
            BuildState::Active => {
                if !b.staffed && b.spec().tool && b.stock[Ware::Tools] == 0 {
                    out.extend(self.diagnose_tool(
                        world,
                        bi,
                        &dist,
                        &reachable_warehouses,
                        ff_steps.as_deref(),
                    ));
                }
                for slot in b.kind.inputs() {
                    let have: u32 = slot.wares.iter().map(|&w| b.stock[w]).sum();
                    let incoming: u32 = slot.wares.iter().map(|&w| b.incoming[w]).sum();
                    if have >= slot.cap {
                        continue;
                    }
                    // Only surface active input lines when empty (waiting) or delayed in transit.
                    let missing = slot.cap.saturating_sub(have + incoming);
                    let is_food_group = slot.wares == FOOD;
                    let rep = slot.wares[0];
                    let diag = self.diagnose_ware(
                        world,
                        bi,
                        slot.wares,
                        rep,
                        is_food_group,
                        have,
                        incoming,
                        missing,
                        slot.cap,
                        &dist,
                        &reachable_warehouses,
                        ff_steps.as_deref(),
                    );
                    let noteworthy = have == 0
                        || matches!(
                            diag.issue,
                            SupplyIssue::RouteDisconnected | SupplyIssue::DelayedOnRoad { .. }
                        );
                    if noteworthy {
                        out.push(diag);
                    }
                }
            }
        }
        out
    }

    /// An unstaffed tool trade's worker: on the road with its tool, or waiting because no
    /// connected warehouse has one. A tool on the road from a save made before #39 is diagnosed
    /// like any other ware.
    fn diagnose_tool(
        &self,
        world: &World,
        bi: usize,
        dist: &[u32],
        reachable_warehouses: &[usize],
        ff_steps: Option<&[u32]>,
    ) -> Option<WareSupplyDiagnosis> {
        let b = &world.buildings[bi];
        let w = Ware::Tools;
        let waiting_ticks = self
            .demand_since
            .get(&(bi as u32, w))
            .map_or(0, |&since| world.tick.saturating_sub(since));
        let line = |incoming, missing, issue| WareSupplyDiagnosis {
            ware: w,
            is_food_group: false,
            here: 0,
            incoming,
            missing,
            need: 1,
            waiting_ticks,
            issue,
        };
        if let Some(r) = world.recruit_for(bi as u32) {
            return Some(line(
                1,
                0,
                SupplyIssue::WorkerOnTheRoad {
                    eta_ticks: r.walker.ticks_left() as u64,
                },
            ));
        }
        if b.incoming[w] > 0 {
            let (incoming, need) = (b.incoming[w], 1);
            return Some(self.diagnose_ware(
                world,
                bi,
                &[w],
                w,
                false,
                0,
                incoming,
                0,
                need,
                dist,
                reachable_warehouses,
                ff_steps,
            ));
        }
        if reachable_warehouses.is_empty() {
            return Some(line(0, 1, SupplyIssue::RouteDisconnected));
        }
        // A worker leaves at the next dispatch once a connected warehouse has a tool.
        let stocked = reachable_warehouses
            .iter()
            .any(|&wh| world.buildings[wh].stock[w] > 0);
        (!stocked).then(|| line(0, 1, SupplyIssue::StockUnavailable))
    }

    #[allow(clippy::too_many_arguments)]
    fn diagnose_ware(
        &self,
        world: &World,
        bi: usize,
        wares: &[Ware],
        rep: Ware,
        is_food_group: bool,
        here: u32,
        incoming: u32,
        missing: u32,
        need: u32,
        dist: &[u32],
        reachable_warehouses: &[usize],
        ff_steps: Option<&[u32]>,
    ) -> WareSupplyDiagnosis {
        let now = world.tick;
        let waiting_ticks = self
            .demand_since
            .get(&(bi as u32, rep))
            .map_or(0, |&since| now.saturating_sub(since));

        if reachable_warehouses.is_empty() {
            return WareSupplyDiagnosis {
                ware: rep,
                is_food_group,
                here,
                incoming,
                missing,
                need,
                waiting_ticks,
                issue: SupplyIssue::RouteDisconnected,
            };
        }

        // Inspect live goods heading to this building for any ware in `wares`.
        let mut worst_delay: Option<(Ware, u32, u64, bool, bool)> = None;
        let mut best_eta: Option<(Ware, u64, u64)> = None;
        let rem_from = |flag: u32| -> u64 {
            ff_steps
                .and_then(|d| d.get(flag as usize).copied())
                .filter(|&v| v != UNREACHABLE)
                .unwrap_or(0) as u64
                * STEP_TICKS as u64
        };

        for (&gid, g) in &world.goods {
            if g.dest != Some(bi as u32) || !wares.contains(&g.ware) {
                continue;
            }
            let trace = self.goods.get(&gid);
            let elapsed = trace
                .and_then(|t| t.dispatched_at)
                .map_or(0, |s| now.saturating_sub(s));

            // Check if currently sitting on a flag.
            if let Some(f) = g.flag {
                let dwell = trace.map_or(0, |t| now.saturating_sub(t.flag_since));
                let full = world.flags[f as usize].goods.len() >= FLAG_CAPACITY;
                let blocked = self
                    .flags
                    .get(f as usize)
                    .is_some_and(|fs| fs.current_blocked_carriers > 0);
                let state = FlowState::from_flag_dwell(dwell, full && blocked);
                if state != FlowState::Flowing {
                    let better = worst_delay.is_none_or(|(_, _, d, _, _)| dwell > d);
                    if better {
                        worst_delay = Some((g.ware, f, dwell, full, blocked));
                    }
                }
                let eta = rem_from(f) + STEP_TICKS as u64;
                if best_eta.is_none_or(|(_, e, _)| eta < e) {
                    best_eta = Some((g.ware, eta, elapsed));
                }
            } else {
                // Carried by a carrier — check if that carrier is blocked at a full flag.
                if let Some(c) = world.carriers.iter().find(|c| c.carrying == Some(gid)) {
                    if let CarrierJob::Deliver { end } = c.job {
                        let target_flag = world.roads[c.road as usize].ends[end];
                        if !c.walker.is_moving() {
                            let dwell = trace.map_or(0, |t| t.current_blocked_ticks);
                            let full =
                                world.flags[target_flag as usize].goods.len() >= FLAG_CAPACITY;
                            let better =
                                worst_delay.is_none_or(|(_, _, d, _, cb)| !cb || dwell > d);
                            if better {
                                worst_delay = Some((g.ware, target_flag, dwell, full, true));
                            }
                        } else {
                            let rem_on_road = (c.walker.path.len() as u64 + 1) * STEP_TICKS as u64;
                            let eta = rem_on_road + rem_from(target_flag);
                            if best_eta.is_none_or(|(_, e, _)| eta < e) {
                                best_eta = Some((g.ware, eta, elapsed));
                            }
                        }
                    }
                }
            }
        }

        if let Some((actual_ware, flag, dwell_ticks, flag_full, carrier_blocked)) = worst_delay {
            return WareSupplyDiagnosis {
                ware: actual_ware,
                is_food_group,
                here,
                incoming,
                missing,
                need,
                waiting_ticks,
                issue: SupplyIssue::DelayedOnRoad {
                    flag,
                    dwell_ticks,
                    flag_full,
                    carrier_blocked,
                },
            };
        }

        // If goods are still missing, check whether a reachable warehouse actually holds stock.
        if missing > 0 {
            let stocked_wh = reachable_warehouses
                .iter()
                .copied()
                .filter(|&w| wares.iter().any(|&ware| world.buildings[w].stock[ware] > 0))
                .min_by_key(|&w| dist[world.buildings[w].flag as usize]);
            match stocked_wh {
                None if incoming == 0 => {
                    return WareSupplyDiagnosis {
                        ware: rep,
                        is_food_group,
                        here,
                        incoming,
                        missing,
                        need,
                        waiting_ticks,
                        issue: SupplyIssue::StockUnavailable,
                    };
                }
                Some(wh) => {
                    let wf = world.buildings[wh].flag;
                    if world.flags[wf as usize].goods.len() >= FLAG_CAPACITY {
                        let snap = self.flag_snapshot(world, wf);
                        let wh_ware = wares
                            .iter()
                            .copied()
                            .find(|&w| world.buildings[wh].stock[w] > 0)
                            .unwrap_or(rep);
                        return WareSupplyDiagnosis {
                            ware: wh_ware,
                            is_food_group,
                            here,
                            incoming,
                            missing,
                            need,
                            waiting_ticks,
                            issue: SupplyIssue::DelayedOnRoad {
                                flag: wf,
                                dwell_ticks: snap.oldest_dwell_ticks,
                                flag_full: true,
                                carrier_blocked: snap.blocked_carriers > 0,
                            },
                        };
                    }
                }
                None => {}
            }
        }

        let (actual_ware, eta_ticks, elapsed_ticks) = best_eta.unwrap_or((rep, 0, 0));
        WareSupplyDiagnosis {
            ware: actual_ware,
            is_food_group,
            here,
            incoming,
            missing,
            need,
            waiting_ticks,
            issue: SupplyIssue::OnTheRoad {
                eta_ticks,
                elapsed_ticks,
            },
        }
    }

    /// Build both the aggregate [`TransportSummary`] and the sorted [`SettlementIssue`] list in a
    /// single pass over the settlement (avoids duplicating per-building diagnostics).
    pub fn overview(&self, world: &World) -> (TransportSummary, Vec<SettlementIssue>) {
        let mut issues = Vec::new();
        let mut disconnected_sites = 0;
        let mut stock_starved_sites = 0;
        let mut delayed_sites = 0;

        for bi in 0..world.buildings.len() {
            let b = &world.buildings[bi];
            if b.is_active() && b.kind.is_warehouse() {
                continue;
            }
            let diags = self.diagnose_building(world, bi);
            if diags.is_empty() {
                continue;
            }
            if diags
                .iter()
                .any(|d| matches!(d.issue, SupplyIssue::RouteDisconnected))
            {
                disconnected_sites += 1;
                issues.push(SettlementIssue {
                    severity: IssueSeverity::High,
                    target_node: world.flags[b.flag as usize].node,
                    kind: IssueKind::DisconnectedSite {
                        building: bi as u32,
                    },
                });
                continue;
            }
            let mut has_starved = false;
            let mut has_delayed = false;
            for d in diags {
                match d.issue {
                    SupplyIssue::DelayedOnRoad {
                        flag,
                        dwell_ticks,
                        flag_full,
                        carrier_blocked,
                    } => {
                        has_delayed = true;
                        let severity = if carrier_blocked
                            || dwell_ticks >= FLAG_DWELL_STALLED_TICKS
                            || (flag_full && dwell_ticks >= FLAG_DWELL_BUSY_TICKS / 2)
                        {
                            IssueSeverity::High
                        } else {
                            IssueSeverity::Medium
                        };
                        issues.push(SettlementIssue {
                            severity,
                            target_node: world.flags[flag as usize].node,
                            kind: IssueKind::DelayedDelivery {
                                building: bi as u32,
                                ware: d.ware,
                                is_food_group: d.is_food_group,
                                here: d.here,
                                incoming: d.incoming,
                                missing: d.missing,
                                flag,
                                dwell_ticks,
                                flag_full,
                                carrier_blocked,
                            },
                        });
                    }
                    SupplyIssue::StockUnavailable => {
                        has_starved = true;
                        issues.push(SettlementIssue {
                            severity: IssueSeverity::Medium,
                            target_node: b.node,
                            kind: IssueKind::StockShortage {
                                building: bi as u32,
                                ware: d.ware,
                                is_food_group: d.is_food_group,
                                here: d.here,
                                incoming: d.incoming,
                                missing: d.missing,
                                waiting_ticks: d.waiting_ticks,
                            },
                        });
                    }
                    SupplyIssue::RouteDisconnected
                    | SupplyIssue::OnTheRoad { .. }
                    | SupplyIssue::WorkerOnTheRoad { .. } => {}
                }
            }
            if has_starved {
                stock_starved_sites += 1;
            }
            if has_delayed {
                delayed_sites += 1;
            }
        }

        for fi in 0..world.flags.len() {
            let snap = self.flag_snapshot(world, fi as u32);
            if snap.state != FlowState::Flowing || snap.blocked_carriers > 0 {
                let severity = if snap.state == FlowState::Stalled || snap.blocked_carriers > 0 {
                    IssueSeverity::High
                } else {
                    IssueSeverity::Medium
                };
                issues.push(SettlementIssue {
                    severity,
                    target_node: world.flags[fi].node,
                    kind: IssueKind::CongestedFlag {
                        flag: fi as u32,
                        occupancy: snap.occupancy,
                        oldest_dwell_ticks: snap.oldest_dwell_ticks,
                        blocked_carriers: snap.blocked_carriers,
                        state: snap.state,
                    },
                });
            }
        }

        issues.sort_by_key(|i| {
            let group = match i.kind {
                IssueKind::DisconnectedSite { .. } => 0u8,
                IssueKind::DelayedDelivery { .. } => 1,
                IssueKind::CongestedFlag { .. } => 2,
                IssueKind::StockShortage { .. } => 3,
            };
            let tie = match i.kind {
                IssueKind::DelayedDelivery { dwell_ticks, .. } => Reverse(dwell_ticks),
                IssueKind::CongestedFlag {
                    oldest_dwell_ticks, ..
                } => Reverse(oldest_dwell_ticks),
                IssueKind::StockShortage { waiting_ticks, .. } => Reverse(waiting_ticks),
                IssueKind::DisconnectedSite { building } => Reverse(building as u64),
            };
            (i.severity, group, tie, i.target_node)
        });

        let summary = self.build_summary(
            world,
            disconnected_sites,
            stock_starved_sites,
            delayed_sites,
        );
        (summary, issues)
    }

    /// Build the sorted list of live settlement issues displayed when visiting a Works office.
    pub fn settlement_issues(&self, world: &World) -> Vec<SettlementIssue> {
        self.overview(world).1
    }

    /// Compute an aggregate transport report for headless benchmarks and HUD summaries.
    pub fn summary(&self, world: &World) -> TransportSummary {
        self.overview(world).0
    }

    fn build_summary(
        &self,
        world: &World,
        disconnected_sites: usize,
        stock_starved_sites: usize,
        delayed_sites: usize,
    ) -> TransportSummary {
        let tps = TICKS_PER_SECOND as f32;
        let avg_transit_secs = if self.completed_deliveries > 0 {
            self.total_transit_ticks as f32 / self.completed_deliveries as f32 / tps
        } else {
            0.0
        };
        let avg_delay_ratio = if self.delay_ratio_count > 0 {
            (self.delay_ratio_sum / self.delay_ratio_count as f64) as f32
        } else {
            0.0
        };
        let avg_flag_dwell_secs = if self.completed_dwells > 0 {
            self.total_dwell_ticks as f32 / self.completed_dwells as f32 / tps
        } else {
            0.0
        };
        let avg_order_lead_secs = if self.completed_orders > 0 {
            self.total_order_lead_ticks as f32 / self.completed_orders as f32 / tps
        } else {
            0.0
        };

        let mut max_flag_occupancy = 0;
        let mut total_ticks_at_capacity = 0;
        let mut worst_flag: Option<(u32, f32, usize)> = None;
        for (fi, fs) in self.flags.iter().enumerate() {
            let live_occ = world.flags.get(fi).map_or(0, |f| f.goods.len());
            let occ = fs.max_occupancy.max(live_occ);
            max_flag_occupancy = max_flag_occupancy.max(occ);
            total_ticks_at_capacity += fs.ticks_at_capacity;
            let dwell_s = fs.max_dwell_ticks as f32 / tps;
            if fs.max_dwell_ticks > 0 && worst_flag.is_none_or(|(_, wd, _)| dwell_s > wd) {
                worst_flag = Some((fi as u32, dwell_s, occ));
            }
        }

        let mut max_road_load = 0;
        let mut worst_road: Option<(u32, u32, usize)> = None;
        for (ri, rs) in self.roads.iter().enumerate() {
            let live_load = world.roads.get(ri).map_or(0, |r| r.load);
            let live_steps = world
                .roads
                .get(ri)
                .map_or(0, |r| r.path.len().saturating_sub(1));
            let (load, steps) = if live_load > rs.max_load {
                (live_load, live_steps)
            } else {
                (rs.max_load, rs.max_load_steps)
            };
            max_road_load = max_road_load.max(load);
            if load > 0 && worst_road.is_none_or(|(_, wl, _)| load > wl) {
                worst_road = Some((ri as u32, load, steps));
            }
        }

        let (p50_transit, p95_transit) = percentiles_two(&self.transit_samples, 0.50, 0.95);
        let p95_dwell = percentile(&self.dwell_samples, 0.95);

        TransportSummary {
            observed_ticks: self.observed_ticks,
            completed_deliveries: self.completed_deliveries,
            in_flight_goods: world.goods.len(),
            avg_transit_secs,
            p50_transit_secs: p50_transit as f32 / tps,
            p95_transit_secs: p95_transit as f32 / tps,
            max_transit_secs: self.max_transit_ticks as f32 / tps,
            avg_delay_ratio,
            avg_flag_dwell_secs,
            p95_flag_dwell_secs: p95_dwell as f32 / tps,
            max_flag_dwell_secs: self.max_dwell_ticks as f32 / tps,
            avg_order_lead_secs,
            max_flag_occupancy,
            total_ticks_at_capacity,
            blocked_carrier_secs: self.blocked_carrier_ticks as f32 / tps,
            max_road_load,
            worst_flag,
            worst_road,
            disconnected_sites,
            stock_starved_sites,
            delayed_sites,
        }
    }
}

/// Shortest free-flow road step count from `src` to every flag (ignoring congestion penalties).
fn free_flow_map(world: &World, src: u32) -> Vec<u32> {
    let n = world.flags.len();
    let mut dist = vec![UNREACHABLE; n];
    let mut heap = BinaryHeap::new();
    dist[src as usize] = 0;
    heap.push(Reverse((0u32, src)));
    while let Some(Reverse((d, f))) = heap.pop() {
        if d > dist[f as usize] {
            continue;
        }
        for &r in &world.flags[f as usize].roads {
            let road = &world.roads[r as usize];
            let other = if road.ends[0] == f {
                road.ends[1]
            } else {
                road.ends[0]
            };
            let steps = road.path.len().saturating_sub(1) as u32;
            let nd = d.saturating_add(steps);
            if nd < dist[other as usize] {
                dist[other as usize] = nd;
                heap.push(Reverse((nd, other)));
            }
        }
    }
    dist
}

/// Free-flow walking ticks between `src` and `dst`, caching `free_flow_map` per source flag.
fn ideal_ticks_cached(
    world: &World,
    src: u32,
    dst: u32,
    cache: &mut BTreeMap<u32, Vec<u32>>,
) -> u64 {
    if src == dst {
        return 0;
    }
    let dist = cache
        .entry(src)
        .or_insert_with(|| free_flow_map(world, src));
    let d = dist[dst as usize];
    if d == UNREACHABLE {
        0
    } else {
        d as u64 * STEP_TICKS as u64
    }
}

/// Free-flow walking ticks from a good's current position (flag or carrier in transit) to `dest`.
fn ideal_ticks_for_good(
    world: &World,
    gid: u32,
    flag: Option<u32>,
    dest: u32,
    cache: &mut BTreeMap<u32, Vec<u32>>,
) -> u64 {
    let dst_flag = world.buildings[dest as usize].flag;
    if let Some(f) = flag {
        return ideal_ticks_cached(world, f, dst_flag, cache);
    }
    if let Some(c) = world.carriers.iter().find(|c| c.carrying == Some(gid)) {
        if let CarrierJob::Deliver { end } = c.job {
            let next_flag = world.roads[c.road as usize].ends[end];
            let rem_on_road = if c.walker.is_moving() {
                (c.walker.path.len() as u64 + 1) * STEP_TICKS as u64
            } else {
                0
            };
            return rem_on_road + ideal_ticks_cached(world, next_flag, dst_flag, cache);
        }
    }
    0
}

fn push_sample(buf: &mut VecDeque<u64>, v: u64) {
    if buf.len() == SAMPLE_WINDOW {
        buf.pop_front();
    }
    buf.push_back(v);
}

fn percentile(buf: &VecDeque<u64>, p: f32) -> u64 {
    if buf.is_empty() {
        return 0;
    }
    let mut sorted: Vec<u64> = buf.iter().copied().collect();
    sorted.sort_unstable();
    let idx = ((sorted.len() - 1) as f32 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn percentiles_two(buf: &VecDeque<u64>, p1: f32, p2: f32) -> (u64, u64) {
    if buf.is_empty() {
        return (0, 0);
    }
    let mut sorted: Vec<u64> = buf.iter().copied().collect();
    sorted.sort_unstable();
    let last = (sorted.len() - 1) as f32;
    let i1 = (last * p1).round() as usize;
    let i2 = (last * p2).round() as usize;
    (
        sorted[i1.min(sorted.len() - 1)],
        sorted[i2.min(sorted.len() - 1)],
    )
}

/// Format a ware label for Works Office displays (collapsing the food array to `"Food"`).
pub fn slot_ware_label(wares: &[Ware], fallback: Ware) -> &'static str {
    if wares == FOOD {
        "Food"
    } else {
        fallback.name()
    }
}
