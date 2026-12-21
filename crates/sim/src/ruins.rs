//! Landmark ruins: one per region outside the seat, left by whoever lived here before the settlers.
//!
//! Like regions, ruins are derived from the permanent landscape, the seed and the headquarters,
//! never stored: old saves gain them on load and the save format stays the same. A ruin is fixed
//! scenery. Only the ruin's own excavation and shrine delivery flag may occupy its footprint.
use crate::economy::{Job, Task};
use crate::regions::{RegionId, RegionKind, Regions};
use crate::{Deposit, Map, NodeId, Object, Resource, Terrain, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuinKind {
    /// Highland: a tapered tower with a broken crown hovering above it.
    Watchtower,
    /// Lakeshore: two pillars under a broken ring, standing half in the water.
    HarbourLight,
    /// Woodland: a split arch over a sealed round door.
    Shrine,
    /// Meadow: six uprights and two fallen stones in a ring, two capstones floating above them.
    StoneRing,
}

impl RuinKind {
    pub const ALL: [RuinKind; 4] = [
        RuinKind::Watchtower,
        RuinKind::HarbourLight,
        RuinKind::Shrine,
        RuinKind::StoneRing,
    ];

    /// The ruin a region of this kind gets, if any (the seat has the headquarters).
    pub fn of(region: RegionKind) -> Option<RuinKind> {
        match region {
            RegionKind::Seat => None,
            RegionKind::Highland => Some(RuinKind::Watchtower),
            RegionKind::Lakeshore => Some(RuinKind::HarbourLight),
            RegionKind::Woodland => Some(RuinKind::Shrine),
            RegionKind::Meadow => Some(RuinKind::StoneRing),
        }
    }

    /// Siting radius. A shrine occupies only part of its outer ring.
    pub fn radius(self) -> u32 {
        match self {
            // The shrine includes the whole yard, with a rear wall over 45 walk units
            // from the centre (more than two 18-unit steps).
            RuinKind::Shrine => 3,
            RuinKind::StoneRing => 2,
            _ => 1,
        }
    }

    /// Steps from the centre node to the ring the portal arch stands on ([`Ruin::arch`]): just
    /// outside the footprint, or a step further out at the stone ring, whose fallen stones lie
    /// past its footprint (up to 48 walk units from the centre).
    pub fn arch_ring(self) -> u32 {
        match self {
            RuinKind::StoneRing => self.radius() + 2,
            _ => self.radius() + 1,
        }
    }

    /// The landmark's title, for a region root such as "Randoja".
    pub fn title(self, root: &str) -> String {
        match self {
            RuinKind::Watchtower => format!("the Tower of {root}"),
            RuinKind::HarbourLight => format!("the Beacon of {root}"),
            RuinKind::Shrine => format!("the Shrine of {root}"),
            RuinKind::StoneRing => format!("the Stones of {root}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruin {
    pub kind: RuinKind,
    pub region: RegionId,
    /// The centre of the footprint, where the model stands.
    pub node: NodeId,
    /// Occupied ground, centre first.
    pub footprint: Vec<NodeId>,
    pub name: String,
    /// How many ruins of the same kind the map has before this one (0 for the first). Each
    /// repeat of a kind gets its own accent colour, so no two landmarks look alike.
    pub variant: u8,
    /// The tile kept clear for the ruin's portal arch (#18): just outside the footprint
    /// ([`RuinKind::arch_ring`]), on the side nearest the headquarters. As at
    /// [`Ruins::hq_arch`], nothing may be built, flagged or planted there, and a road may pass
    /// under. `None` if no tile round the ruin fits.
    pub arch: Option<NodeId>,
}

impl Ruin {
    /// The shrine entrance is two rows in front of its centre, inside the reserved yard.
    pub fn shrine_entry(&self, map: &Map) -> Option<NodeId> {
        (self.kind == RuinKind::Shrine).then(|| self.node + 2 * map.w)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ruins {
    list: Vec<Ruin>,
    /// Index into `list` per node, for the nodes a ruin covers.
    by_node: Vec<Option<u8>>,
    /// Keep the original discs for portal siting and wildlife. Changing animal paths
    /// would shift the random sequence shared with the economy.
    siting: Vec<Option<u8>>,
    /// The tile beside the headquarters kept clear for its portal's arch (#18).
    hq_arch: Option<NodeId>,
    /// Per node, whether it is the headquarters' or a ruin's arch tile.
    arches: Vec<bool>,
}

impl Ruins {
    pub fn all(&self) -> &[Ruin] {
        &self.list
    }

    /// The ruin covering `n`, if any.
    pub fn at(&self, n: NodeId) -> Option<&Ruin> {
        self.by_node
            .get(n as usize)
            .copied()
            .flatten()
            .map(|i| &self.list[i as usize])
    }

    /// Block ordinary building, flag and planting commands on the landmark and portal tiles.
    pub fn blocks(&self, n: NodeId) -> bool {
        self.blocks_road(n) || self.arches.get(n as usize).copied().unwrap_or(false)
    }

    /// No road may run here: a ruin's footprint. A road may pass under a portal's arch, so an
    /// arch is never in the way of one.
    pub fn blocks_road(&self, n: NodeId) -> bool {
        self.by_node.get(n as usize).is_some_and(Option::is_some)
    }

    /// Where the headquarters' portal arch stands: two steps west or east of the headquarters, on
    /// the side away from its flag and never beside the flag. Kept clear of buildings, flags and
    /// trees from the start so the arch never moves; roads may pass under it. Derived like the
    /// ruins: from the generated landscape, so a world keeps the same tile across saves. In an
    /// older save that has built, flagged or planted there, the next candidate still clear;
    /// `None` if none is.
    pub fn hq_arch(&self) -> Option<NodeId> {
        self.hq_arch
    }

    pub(crate) fn animal_blocked(&self, n: NodeId) -> bool {
        self.siting.get(n as usize).is_some_and(Option::is_some)
            || self.arches.get(n as usize).copied().unwrap_or(false)
    }

    /// Animals grazing inside a siting disc when the ruin appears may walk outwards.
    pub fn can_step(&self, map: &Map, from: NodeId, to: NodeId) -> bool {
        let Some(&Some(i)) = self.siting.get(to as usize) else {
            return true;
        };
        let centre = self.list[i as usize].node;
        map.dist(to, centre) > map.dist(from, centre)
    }

    /// The ruins of a newly generated world, from its untouched objects (before the headquarters)
    /// and deposits.
    pub(crate) fn of_new(world: &World, pristine: &[Object]) -> Ruins {
        Self::derive(world, pristine, &world.map.resource)
    }

    /// The ruins of a loaded world. The untouched objects and deposits come from regenerating its
    /// map, so neither what was built nor what was mined before saving moves a ruin (#100). A ruin
    /// whose footprint an older save has occupied or reserved for planting is left out.
    pub(crate) fn of_loaded(world: &World) -> Ruins {
        let map = &world.map;
        let fresh = Map::generate(map.w, map.h, world.seed);
        let (pristine, deposits): (&[Object], &[Resource]) =
            if fresh.terrain == map.terrain && fresh.height == map.height {
                (&fresh.object, &fresh.resource)
            } else {
                (&map.object, &map.resource)
            };
        Self::derive(world, pristine, deposits)
    }

    /// `pristine` and `deposits` are the objects and resources the map was generated with.
    fn derive(world: &World, pristine: &[Object], deposits: &[Resource]) -> Ruins {
        let map = &world.map;
        let hq = world.buildings[world.hq as usize].node;
        let regions = world.regions();
        let planting = planting_sites(world);
        let mut list: Vec<Ruin> = Vec::new();
        // Every site chosen so far, kept even when its ruin is left out below, so that what an
        // older save put on one ruin never moves another.
        let mut taken: Vec<(NodeId, RuinKind)> = Vec::new();
        for region in regions.all() {
            let Some(kind) = RuinKind::of(region.kind) else {
                continue;
            };
            let site = Site {
                map,
                pristine,
                deposits,
                regions: &regions,
                hq,
                seed: world.seed,
                region: region.id,
                kind,
            };
            let Some(node) = site.best(&taken) else {
                continue;
            };
            let variant = taken
                .iter()
                .filter(|&&(_, k)| k == kind)
                .count()
                .min(u8::MAX as usize) as u8;
            taken.push((node, kind));
            let mut footprint = disc(map, node, kind.radius());
            if kind == RuinKind::Shrine {
                // Keep the rear wall and left shoulder, freeing the unused approach.
                let (cx, cy) = map.xy(node);
                footprint.retain(|&n| {
                    let (x, y) = map.xy(n);
                    map.dist(node, n) <= 2 || y + 3 == cy || (y + 2 == cy && x < cx)
                });
            }
            let ruin = Ruin {
                kind,
                region: region.id,
                node,
                footprint,
                name: kind.title(&region.root),
                variant,
                arch: None,
            };
            // Earlier saves can have unrelated occupants here, or a forester or farmer on the way
            // to plant. Only this ruin's own excavation and its entrance flag belong inside the
            // yard. A hunt in the yard leaves nothing behind, so it doesn't count (#113).
            let dig = world.dig_site(node);
            let clear = ruin.footprint.iter().all(|&n| {
                let i = n as usize;
                if planting[i] || map.road[i].is_some() {
                    return false;
                }
                match map.object[i] {
                    Object::None => true,
                    Object::Building(b) => Some(b) == dig,
                    Object::Flag(f) => {
                        Some(n) == ruin.shrine_entry(map)
                            && dig.is_some_and(|b| world.buildings[b as usize].flag == f)
                    }
                    _ => false,
                }
            });
            if clear {
                list.push(ruin);
            }
        }
        let mut by_node = vec![None; map.len()];
        let mut siting = vec![None; map.len()];
        for (i, r) in list.iter().enumerate() {
            for &n in &r.footprint {
                by_node[n as usize] = Some(i as u8);
            }
            for n in disc(map, r.node, r.kind.radius()) {
                siting[n as usize] = Some(i as u8);
            }
        }
        let mut arches = vec![false; map.len()];
        let hq_arch = hq_arch(world, pristine, &siting, &planting);
        if let Some(n) = hq_arch {
            arches[n as usize] = true;
        }
        for r in &mut list {
            r.arch = ruin_arch(world, pristine, &siting, &arches, &planting, r, hq);
            if let Some(n) = r.arch {
                arches[n as usize] = true;
            }
        }
        Ruins {
            list,
            by_node,
            siting,
            hq_arch,
            arches,
        }
    }
}

/// Per node, whether a worker is out to leave something there: a forester's sapling or a farmer's
/// field. Only these work sites keep a ruin or an arch off a tile in a loaded save. Other workers
/// reserve their target too, but take from it or leave it as it was: a hunter reserves the tile
/// its prey waits on for the whole hunt, and animals may wait on an arch (#113).
fn planting_sites(world: &World) -> Vec<bool> {
    let mut sites = vec![false; world.map.len()];
    for w in &world.workers {
        let Job::Field {
            task: Task::PlantTree | Task::Farm,
            ..
        } = w.kind.spec().job
        else {
            continue;
        };
        if let Some(t) = w.target
            && world.reserved.get(t as usize) == Some(&true)
        {
            sites[t as usize] = true;
        }
    }
    sites
}

/// See [`Ruins::hq_arch`]. Candidates come from the landscape and the headquarters alone, in a
/// fixed order; only an older save's buildings, flags, plantings or planting sites can rule one
/// out.
fn hq_arch(
    world: &World,
    pristine: &[Object],
    by_node: &[Option<u8>],
    planting: &[bool],
) -> Option<NodeId> {
    let map = &world.map;
    let hq = world.buildings[world.hq as usize].node;
    let flag = world.flags[world.hq_flag() as usize].node;
    let (_, hy) = map.xy(hq);
    let mut spots: Vec<NodeId> = disc(map, hq, 2)
        .into_iter()
        .filter(|&n| {
            let i = n as usize;
            map.dist(n, hq) == 2
                && map.dist(n, flag) >= 2
                && map.is_interior(n)
                && map.terrain[i] == Terrain::Grass
                && pristine[i] == Object::None
                && by_node[i].is_none()
        })
        .collect();
    spots.sort_by_key(|&n| {
        (
            map.xy(n).1.abs_diff(hy),
            std::cmp::Reverse(map.dist(n, flag)),
            n,
        )
    });
    spots.into_iter().find(|&n| {
        let i = n as usize;
        map.object[i] == Object::None && !planting[i]
    })
}

/// See [`Ruin::arch`]. As for [`hq_arch`], candidates come from the landscape alone, in a fixed
/// order: dry ground (grass, or a watchtower's mountainside) whose neighbours are dry too, so the
/// arch and its landing stand clear of the water, outside every footprint and on no other arch's
/// tile. Spots with no tree or rock just outside them come first, then the nearest the
/// headquarters.
fn ruin_arch(
    world: &World,
    pristine: &[Object],
    by_node: &[Option<u8>],
    arches: &[bool],
    planting: &[bool],
    ruin: &Ruin,
    hq: NodeId,
) -> Option<NodeId> {
    let map = &world.map;
    let ring = ruin.kind.arch_ring();
    let mut spots: Vec<NodeId> = disc(map, ruin.node, ring)
        .into_iter()
        .filter(|&n| {
            let i = n as usize;
            map.dist(n, ruin.node) == ring
                && map.is_interior(n)
                && map.terrain[i] != Terrain::Water
                && map
                    .neighbors(n)
                    .all(|o| map.terrain[o as usize] != Terrain::Water)
                && pristine[i] == Object::None
                && by_node[i].is_none()
                && !arches[i]
        })
        .collect();
    // Rather a spot whose outer neighbours, where the opening faces and a trip lands, are clear.
    let open = |n: NodeId| {
        map.neighbors(n)
            .filter(|&o| map.dist(o, ruin.node) > ring)
            .all(|o| pristine[o as usize] == Object::None && by_node[o as usize].is_none())
    };
    spots.sort_by_key(|&n| (!open(n), map.dist(n, hq), n));
    spots.into_iter().find(|&n| {
        let i = n as usize;
        map.object[i] == Object::None && !planting[i]
    })
}

/// `n` and every node within `r` steps, centre first and then in node order.
fn disc(map: &Map, n: NodeId, r: u32) -> Vec<NodeId> {
    let (x, y) = map.xy(n);
    let mut out = vec![n];
    for yy in y.saturating_sub(r)..(y + r + 1).min(map.h) {
        for xx in x.saturating_sub(r + 1)..(x + r + 2).min(map.w) {
            let o = map.node(xx, yy);
            if o != n && map.dist(o, n) <= r {
                out.push(o);
            }
        }
    }
    out
}

struct Site<'a> {
    map: &'a Map,
    pristine: &'a [Object],
    /// Untouched deposits, so a mine that has used one up doesn't move the ruin (#100).
    deposits: &'a [Resource],
    regions: &'a Regions,
    hq: NodeId,
    seed: u64,
    region: RegionId,
    kind: RuinKind,
}

impl Site<'_> {
    /// Rules from strict to lenient: the first that leaves any spot wins.
    const PASSES: [Rules; 3] = [
        Rules {
            from_hq: 10,
            spacing: 10,
            spread: 2,
            in_region: true,
        },
        Rules {
            from_hq: 9,
            spacing: 8,
            spread: 3,
            in_region: true,
        },
        Rules {
            from_hq: 8,
            spacing: 6,
            spread: 4,
            in_region: false,
        },
    ];

    // Across the shrine's wider yard the outer ground can vary more than the slab's footing.
    const SHRINE_FALLBACK: Rules = Rules {
        from_hq: 8,
        spacing: 6,
        spread: 8,
        in_region: false,
    };

    fn best(&self, taken: &[(NodeId, RuinKind)]) -> Option<NodeId> {
        let fallback = (self.kind == RuinKind::Shrine).then_some(&Self::SHRINE_FALLBACK);
        Self::PASSES.iter().chain(fallback).find_map(|rules| {
            (0..self.map.len() as NodeId)
                .filter(|&n| self.fits(n, rules, taken))
                .max_by_key(|&n| (self.score(n), n))
        })
    }

    fn fits(&self, n: NodeId, rules: &Rules, taken: &[(NodeId, RuinKind)]) -> bool {
        let map = self.map;
        let r = self.kind.radius();
        let (x, y) = map.xy(n);
        // The whole footprint plus a ring around it stays off the map border.
        if x <= r + 1 || y <= r + 1 || x + r + 2 >= map.w || y + r + 2 >= map.h {
            return false;
        }
        if map.dist(n, self.hq) < rules.from_hq
            || taken
                .iter()
                .any(|&(t, kind)| map.dist(n, t) < rules.spacing.max(r + kind.radius() + 1))
        {
            return false;
        }
        if rules.in_region && self.regions.at(n) != self.region {
            return false;
        }
        let terrain = map.terrain[n as usize];
        if terrain == Terrain::Water {
            return false;
        }
        let feet = disc(map, n, r);
        let dry = |m: &NodeId| map.terrain[*m as usize] != Terrain::Water;
        if feet
            .iter()
            .filter(|m| dry(m))
            .any(|&m| self.pristine[m as usize] != Object::None)
        {
            return false;
        }
        let heights = feet
            .iter()
            .filter(|m| dry(m))
            .map(|&m| map.height[m as usize]);
        let (lo, hi) = heights.fold((i32::MAX, i32::MIN), |(lo, hi), h| (lo.min(h), hi.max(h)));
        let spread = if terrain == Terrain::Mountain {
            rules.spread + 2
        } else {
            rules.spread
        };
        if hi - lo > spread as i32 {
            return false;
        }
        // Even in the shrine's last pass the slab itself needs reasonably level ground.
        if self.kind == RuinKind::Shrine && rules.spread > 4 {
            let h = map.height[n as usize];
            let (lo, hi) = map.neighbors(n).fold((h, h), |(lo, hi), m| {
                let height = map.height[m as usize];
                (lo.min(height), hi.max(height))
            });
            if hi - lo > 4 {
                return false;
            }
        }
        let wet = map
            .neighbors(n)
            .filter(|&m| map.terrain[m as usize] == Terrain::Water)
            .count();
        match self.kind {
            // Half in the water: open water on one side, a firm bank on the other.
            RuinKind::HarbourLight => terrain == Terrain::Grass && (2..=4).contains(&wet),
            RuinKind::Watchtower => terrain != Terrain::Water && wet == 0 && feet.iter().all(dry),
            RuinKind::Shrine | RuinKind::StoneRing => {
                terrain == Terrain::Grass && feet.iter().all(dry)
            }
        }
    }

    /// High and conspicuous, but not on the best building land or the ore.
    fn score(&self, n: NodeId) -> i64 {
        let map = self.map;
        let feet = disc(map, n, self.kind.radius());
        let mut score = map.height[n as usize] as i64 * 4;
        for &m in &feet {
            let i = m as usize;
            let flat = map
                .neighbors(m)
                .all(|o| (map.height[o as usize] - map.height[i]).abs() <= 1);
            if map.terrain[i] == Terrain::Grass && flat {
                score -= 5;
            }
            score -= match self.deposits[i].kind {
                Deposit::Coal | Deposit::Iron | Deposit::Gold => 30,
                Deposit::Granite => 4,
                _ => 0,
            };
        }
        // Out where the settlers will find it, not on the doorstep.
        score += map.dist(n, self.hq).min(22) as i64;
        if self.kind == RuinKind::HarbourLight {
            let wet = map
                .neighbors(n)
                .filter(|&m| map.terrain[m as usize] == Terrain::Water)
                .count();
            score += 6 * wet.min(3) as i64;
        }
        // A seeded tiebreak, so equal spots don't always resolve towards one corner.
        score * 16 + (mix(self.seed ^ u64::from(n)) % 16) as i64
    }
}

struct Rules {
    from_hq: u32,
    spacing: u32,
    spread: u32,
    in_region: bool,
}

fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
