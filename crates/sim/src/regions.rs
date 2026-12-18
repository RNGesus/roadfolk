//! Named geography, derived from the permanent landscape and seed, never from live objects.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::map::landscape_noise;
use crate::rng::Rng;
use crate::{Map, NodeId, Terrain, World};

/// Stable within a map for this version of the region generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionKind {
    Seat,
    Lakeshore,
    Highland,
    Woodland,
    Meadow,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Region {
    pub id: RegionId,
    pub kind: RegionKind,
    /// A representative node, not necessarily suitable for building on.
    pub anchor: NodeId,
    /// The place name without its geographic descriptor, for landmarks in this region.
    pub root: String,
    pub name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Regions {
    places: Vec<Region>,
    by_node: Vec<RegionId>,
}

impl Regions {
    pub fn all(&self) -> &[Region] {
        &self.places
    }

    pub fn at(&self, node: NodeId) -> RegionId {
        self.by_node[node as usize]
    }

    pub fn get(&self, id: RegionId) -> &Region {
        &self.places[id.0 as usize]
    }
}

impl World {
    /// Rebuild the map's region index once for a consumer (e.g. the walk's terrain mesh).
    /// Ids and names survive save/load and changes such as forestry or construction.
    pub fn regions(&self) -> Regions {
        derive(&self.map, self.seed, self.buildings[self.hq as usize].node)
    }
}

#[derive(Clone, Copy)]
struct Landscape {
    terrain: Terrain,
    // Number of wet or rocky nodes in the seven-node neighbourhood, including this node.
    water: u32,
    rock: u32,
    woods: f32,
}

impl Landscape {
    const WOODLAND_THRESHOLD: f32 = 0.55;

    fn score(self, kind: RegionKind) -> Option<u32> {
        match (kind, self.terrain) {
            (RegionKind::Lakeshore, Terrain::Grass) if self.water > 0 => Some(self.water * 20),
            (RegionKind::Highland, Terrain::Mountain) => Some(self.rock * 12),
            (RegionKind::Woodland, Terrain::Grass) if self.woods >= Self::WOODLAND_THRESHOLD => {
                Some((self.woods * 100.) as u32)
            }
            (RegionKind::Meadow, Terrain::Grass)
                if self.water == 0 && self.woods < Self::WOODLAND_THRESHOLD =>
            {
                Some(((1. - self.woods) * 100.) as u32)
            }
            _ => None,
        }
    }

    fn kind(self) -> RegionKind {
        match self.terrain {
            Terrain::Water => RegionKind::Lakeshore,
            Terrain::Mountain => RegionKind::Highland,
            Terrain::Grass if self.water > 0 => RegionKind::Lakeshore,
            Terrain::Grass if self.woods >= Self::WOODLAND_THRESHOLD => RegionKind::Woodland,
            Terrain::Grass => RegionKind::Meadow,
        }
    }

    /// Regional fronts spread readily along the terrain they represent, more slowly across
    /// a different landscape. Water belongs to the shore if one is close enough to claim it.
    fn cost(self, kind: RegionKind) -> u32 {
        match (self.terrain, kind) {
            (Terrain::Water, RegionKind::Lakeshore) => 2,
            (Terrain::Water, _) => 10,
            (Terrain::Mountain, RegionKind::Highland) => 3,
            (Terrain::Mountain, _) => 5,
            (Terrain::Grass, _) if self.kind() == kind => 3,
            (Terrain::Grass, _) => 4,
        }
    }
}

fn derive(map: &Map, seed: u64, hq: NodeId) -> Regions {
    use RegionKind::*;

    let (_, forest) = landscape_noise(&mut Rng::new(seed), map.w, map.h);
    let land: Vec<_> = (0..map.len() as NodeId)
        .map(|n| {
            let mut here = Landscape {
                terrain: map.terrain[n as usize],
                water: 0,
                rock: 0,
                woods: 0.,
            };
            let mut count = 0;
            for m in std::iter::once(n).chain(map.neighbors(n)) {
                here.water += u32::from(map.terrain[m as usize] == Terrain::Water);
                here.rock += u32::from(map.terrain[m as usize] == Terrain::Mountain);
                here.woods += forest[m as usize];
                count += 1;
            }
            here.woods /= count as f32;
            here
        })
        .collect();
    let candidates: Vec<_> = (0..map.len() as NodeId)
        .filter(|&n| map.is_interior(n) && land[n as usize].terrain != Terrain::Water)
        .collect();

    let spacing = (map.w.min(map.h) / 6).clamp(2, 12);
    let mut sites = vec![(hq, Seat)];
    let clearance = |n, sites: &[(NodeId, RegionKind)]| {
        sites
            .iter()
            .map(|&(a, _)| map.dist(n, a))
            .min()
            .unwrap_or(0)
    };
    // Give each significant landscape a seat on dry ground, preferring recognizable local
    // terrain and then proximity to home. Well-spaced sites leave room for several steps inside.
    for kind in [Lakeshore, Highland, Woodland, Meadow] {
        if let Some((_, _, n)) = candidates
            .iter()
            .copied()
            .filter(|&n| clearance(n, &sites) >= spacing)
            .filter_map(|n| {
                land[n as usize]
                    .score(kind)
                    .map(|fit| (fit, Reverse(map.dist(n, hq)), n))
            })
            .max()
        {
            sites.push((n, kind));
        }
    }
    // Cover the hinterland with the geography actually found there, not a second fixed set
    // of biomes. Favour interior sites so an anchor doesn't sit in the corner of its region.
    while sites.len() < 6 {
        let next = candidates
            .iter()
            .copied()
            .filter_map(|n| {
                let gap = clearance(n, &sites);
                let (x, y) = map.xy(n);
                let edge = x.min(y).min(map.w - 1 - x).min(map.h - 1 - y);
                (gap >= spacing).then_some((gap * 4 + edge.min(spacing) * 2, n))
            })
            .max();
        let Some((_, n)) = next else { break };
        sites.push((n, land[n as usize].kind()));
    }

    let places = name_places(seed, &sites);
    // Grow all regions together (cost, id, node is the deterministic tie order). The first
    // front to reach a node claims it, then advances from there. Every claimed node has a
    // path back to its own anchor: no isolated slivers from independently classifying nodes.
    let mut frontier = BinaryHeap::new();
    let unclaimed = RegionId(u8::MAX);
    let mut by_node = vec![unclaimed; map.len()];
    for r in &places {
        frontier.push(Reverse((0, r.id, r.anchor)));
    }
    while let Some(Reverse((cost, id, n))) = frontier.pop() {
        if by_node[n as usize] != unclaimed {
            continue;
        }
        by_node[n as usize] = id;
        let kind = places[id.0 as usize].kind;
        for m in map
            .neighbors(n)
            .filter(|&m| by_node[m as usize] == unclaimed)
        {
            frontier.push(Reverse((cost + land[m as usize].cost(kind), id, m)));
        }
    }
    Regions { places, by_node }
}

fn name_places(seed: u64, sites: &[(NodeId, RegionKind)]) -> Vec<Region> {
    const FIRST: &[&str] = &[
        "Ar", "Bel", "Dor", "El", "Fen", "Har", "Mel", "Os", "Ran", "Tor", "Vel", "Wen",
    ];
    const MIDDLE: &[&str] = &["da", "do", "li", "ma", "ri", "ro", "ta", "tri"];
    const LAST: &[&str] = &[
        "ra", "den", "ja", "ka", "la", "mere", "mor", "na", "ren", "va",
    ];

    let mut places: Vec<Region> = Vec::with_capacity(sites.len());
    for (i, &(anchor, kind)) in sites.iter().enumerate() {
        let id = RegionId(i as u8);
        // Independent stream per index, separate from the terrain and simulation RNGs.
        let mut rng = Rng::new(name_seed(seed, i as u64));
        let words = match kind {
            RegionKind::Seat => ["Hold", "March", "Heartland"],
            RegionKind::Lakeshore => ["Lake", "Shore", "Water"],
            RegionKind::Highland => ["Mountains", "Heights", "Crags"],
            RegionKind::Woodland => ["Forest", "Woods", "Weald"],
            RegionKind::Meadow => ["Plains", "Fields", "Meadow"],
        };
        let word = pick(&mut rng, &words);
        let pattern = rng.range(4);
        let root = loop {
            let first = pick(&mut rng, FIRST);
            let middle = if rng.chance(55) {
                pick(&mut rng, MIDDLE)
            } else {
                ""
            };
            let last = pick(&mut rng, LAST);
            let root = format!("{first}{middle}{last}");
            if !places.iter().any(|r| r.root == root) {
                break root;
            }
        };
        let name = match pattern {
            0 => format!("{root} {word}"),
            1 => format!("{word} of {root}"),
            2 => format!("{root}'s {word}"),
            _ => format!("The {root} {word}"),
        };
        places.push(Region {
            id,
            kind,
            anchor,
            root,
            name,
        });
    }
    places
}

/// Mix the whole seed into each stream (SplitMix64 finalizer), so nearby numeric
/// seeds don't get the same pattern from the low bits of the RNG's first draws.
fn name_seed(seed: u64, index: u64) -> u64 {
    let x = seed.wrapping_add((index + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn pick<'a>(rng: &mut Rng, items: &[&'a str]) -> &'a str {
    items[rng.range(items.len() as u32) as usize]
}
