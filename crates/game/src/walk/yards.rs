//! Place walk-through props outside finished trade buildings. Reserve the
//! footprint and approaches first, then try the work areas in priority order.
//! Nothing here becomes a sim object, collider or saved state.
use super::ground::{color_at, point, surface, water};
use super::regions::Look;
use super::ruins;
use super::scene::{MODEL_YAW, NATURE_SCALE};
use crate::hash01;
use crate::live3d;
use crate::live3d::yards::{Cluster, Wear};
use macroquad::prelude::*;
use sim::{BuildingKind, Map, Object, World};
use std::f32::consts::FRAC_PI_4;

/// A candidate spot around a building in building-local space:
/// `dir` points outward from the building centre (normalised before use),
/// `pad` is the gap outside the building's square footprint before the cluster's radius.
#[derive(Clone, Copy)]
struct Candidate {
    dir: Vec2,
    pad: f32,
}

#[derive(Clone, Copy)]
struct Slot {
    cluster: Cluster,
    yaw: f32,
    candidates: &'static [Candidate],
}

/// One placed yard cluster instance in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub cluster: Cluster,
    pub pos: Vec3,
    yaw: f32,
    pub node: sim::NodeId,
    pub seed: u32,
}

impl Placement {
    /// Orient the geometry before baking so it shares the buildings' sun path
    /// and shadow projection. Every instance of a cluster uses the same facing.
    pub fn model(self) -> live3d::Model {
        let mut geo = self.cluster.build();
        let turn = Quat::from_rotation_z(self.yaw);
        for vertex in &mut geo.vertices {
            vertex.position = turn * vertex.position;
            vertex.normal = (turn * vertex.normal.truncate()).extend(vertex.normal.w);
        }
        live3d::Model {
            geo,
            ..Default::default()
        }
    }
}

#[derive(Default)]
pub(super) struct Yards {
    layout_key: Option<u64>,
    pub placements: Vec<Placement>,
}

impl Yards {
    pub fn sync(&mut self, world: &World) {
        let key = layout_signature(world);
        if self.layout_key != Some(key) {
            self.placements = compute_placements(world);
            self.layout_key = Some(key);
        }
    }

    /// Subtle terrain-blended worn earth / dust patches beneath placed yard clusters.
    /// Call before `draw_roads` so road shoulders always layer cleanly on top.
    pub fn draw_ground(&self, map: &Map, looks: &[Look], visible: &impl Fn(Vec3) -> bool) {
        for p in &self.placements {
            if !visible(p.pos) {
                continue;
            }
            let (wear, radius, strength) = p.cluster.wear();
            wear_patch(
                map,
                looks,
                p.pos.truncate(),
                radius * 1.35,
                strength,
                wear,
                p.seed,
            );
        }
    }
}

/// Ignore ordinary clock ticks, growth and production. Only the occupied
/// space matters. The scene itself is rebuilt when the terrain changes.
fn layout_signature(world: &World) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    for b in &world.buildings {
        (b.node, b.kind, b.flag, b.is_active()).hash(&mut h);
    }
    for r in &world.roads {
        (&r.path, r.donkey.is_some()).hash(&mut h);
    }
    for f in &world.flags {
        f.node.hash(&mut h);
    }
    for (i, object) in world.map.object.iter().enumerate() {
        let extent = match object {
            Object::Tree { .. } => 256u16,
            Object::Field { .. } => 257,
            Object::Rock { amount } => u16::from(*amount),
            _ => continue,
        };
        (i, extent).hash(&mut h);
    }
    h.finish()
}

/// World-space alignment helper: `MODEL_YAW + FACE_SOUTH` yields `world_yaw = 0`, where a
/// cluster's local `+x` runs East and local `+y` runs North (broad front facing South).
const FACE_SOUTH: f32 = 3.0 * FRAC_PI_4;

const fn cand(x: f32, y: f32, pad: f32) -> Candidate {
    Candidate {
        dir: vec2(x, y),
        pad,
    }
}

/// Trade yard layout definitions (ordered by priority; each cluster tries its preferred
/// directions in order and automatically skips blocked spots).
fn trade_slots(kind: BuildingKind) -> &'static [Slot] {
    use Cluster::*;

    static WOODCUTTER: &[Slot] = &[
        Slot {
            cluster: WoodcutterFirewoodRack,
            yaw: FACE_SOUTH,
            candidates: &[
                cand(-0.60, 1.0, 4.0),
                cand(-1.0, 0.88, 1.15),
                cand(-1.0, 0.08, 1.20),
                cand(0.0, -1.0, 1.20),
                cand(-1.0, -0.95, 1.30),
                cand(1.0, -0.82, 1.20),
            ],
        },
        Slot {
            cluster: WoodcutterSawhorse,
            yaw: FACE_SOUTH - 0.28,
            candidates: &[
                cand(1.0, 0.27, 1.45),
                cand(0.95, -0.78, 1.35),
                cand(-0.75, -1.0, 1.35),
                cand(-1.0, -0.25, 1.40),
                cand(1.0, -0.15, 1.45),
            ],
        },
        Slot {
            cluster: WoodcutterStumps,
            yaw: FACE_SOUTH + 0.25,
            candidates: &[
                cand(-1.0, -0.45, 1.10),
                cand(-0.25, -1.0, 1.15),
                cand(0.45, -1.0, 1.15),
                cand(-1.0, 0.35, 1.15),
                cand(1.0, 0.08, 0.75),
            ],
        },
    ];

    static FISHER: &[Slot] = &[
        Slot {
            cluster: FisherNetFrame,
            yaw: FACE_SOUTH + 0.41,
            candidates: &[
                cand(1.0, 0.235, 7.8),
                cand(1.0, -0.07, 4.5),
                cand(1.0, -0.36, 4.9),
                cand(1.0, -0.72, 3.8),
                cand(0.45, -1.0, 2.5),
                cand(-1.0, 0.78, 2.5),
                cand(1.0, 0.12, 2.3),
            ],
        },
        Slot {
            cluster: FisherCatch,
            yaw: FACE_SOUTH + 0.16,
            candidates: &[
                cand(1.0, 0.80, 3.40),
                cand(1.0, 0.55, 2.5),
                cand(1.0, 0.08, 1.15),
                cand(0.92, -0.82, 1.25),
                cand(0.15, -1.0, 1.25),
                cand(-1.0, 0.85, 1.25),
            ],
        },
        Slot {
            cluster: FisherOarsAndReeds,
            yaw: FACE_SOUTH - 0.58,
            candidates: &[
                cand(-0.64, 1.0, 3.5),
                cand(-1.0, 0.88, 2.2),
                cand(-0.68, 1.0, 1.9),
                cand(-1.0, 0.18, 1.6),
                cand(0.65, -1.0, 1.4),
            ],
        },
    ];

    static BAKERY: &[Slot] = &[
        Slot {
            cluster: BakeryGardenBed,
            yaw: FACE_SOUTH + 0.52,
            candidates: &[
                cand(-0.56, 1.0, 5.4),
                cand(-0.32, 1.0, 3.60),
                cand(-1.0, 0.96, 1.55),
                cand(-0.92, 1.0, 1.20),
                cand(-1.0, 0.35, 1.20),
                cand(-0.35, -1.0, 1.30),
                cand(1.0, -0.78, 1.50),
            ],
        },
        Slot {
            cluster: BakeryOvenWoodAndBench,
            yaw: FACE_SOUTH + 0.56,
            candidates: &[
                cand(-0.16, 1.0, 2.7),
                cand(-0.28, 1.0, 0.45),
                cand(-0.78, 1.0, 0.55),
                cand(-1.0, 0.25, 0.70),
                cand(-1.0, -0.45, 0.90),
                cand(0.25, -1.0, 0.95),
            ],
        },
        Slot {
            cluster: BakerySupplyBarrels,
            yaw: FACE_SOUTH - 0.14,
            candidates: &[
                cand(1.0, -0.95, 0.50),
                cand(0.60, -1.0, 0.65),
                cand(1.0, -0.45, 0.75),
                cand(-0.75, -1.0, 0.90),
            ],
        },
    ];

    static TOOLMAKER: &[Slot] = &[
        // Open bay faces +x (SW): anvil sits on -y (NW, left), grindstone on +y (SE, right).
        Slot {
            cluster: ToolmakerCoalAndIron,
            yaw: 2.26,
            candidates: &[
                cand(-0.187, -1.0, 0.41),
                cand(0.18, -1.0, 0.65),
                cand(-0.22, -1.0, 0.75),
                cand(0.65, -1.0, 0.75),
                cand(-1.0, -0.45, 0.90),
            ],
        },
        Slot {
            cluster: ToolmakerTimberAndWheel,
            yaw: 1.45,
            candidates: &[
                cand(1.0, 0.305, 0.46),
                cand(-0.08, 1.0, 1.65),
                cand(0.22, 1.0, 1.45),
                cand(-0.42, 1.0, 1.55),
                cand(0.55, 1.0, 0.95),
                cand(-1.0, 0.55, 0.95),
            ],
        },
        Slot {
            cluster: ToolmakerQuenchRack,
            yaw: FACE_SOUTH,
            candidates: &[
                cand(-1.0, -0.18, 1.0),
                cand(-1.0, 0.62, 1.0),
                cand(-0.45, -1.0, 1.0),
            ],
        },
    ];

    static QUARRY: &[Slot] = &[
        Slot {
            cluster: QuarryDressedBlocks,
            yaw: FACE_SOUTH + 0.08,
            candidates: &[
                cand(1.0, 0.46, 6.75),
                cand(1.0, -0.95, 2.8),
                cand(0.65, -1.0, 2.4),
                cand(-0.55, -1.0, 2.0),
                cand(1.0, -0.18, 2.0),
            ],
        },
        Slot {
            cluster: QuarryMasonTrestle,
            yaw: FACE_SOUTH + 0.43,
            candidates: &[
                cand(0.78, 1.0, 4.7),
                cand(1.0, 1.0, 2.22),
                cand(1.0, 0.62, 4.4),
                cand(1.0, 0.35, 3.0),
                cand(1.0, -0.20, 2.2),
                cand(-1.0, 0.72, 2.0),
            ],
        },
        Slot {
            cluster: QuarryStoneSled,
            yaw: FACE_SOUTH + 0.86,
            candidates: &[
                cand(1.0, 0.24, 14.55),
                cand(1.0, -0.12, 8.2),
                cand(0.75, -1.0, 5.4),
                cand(-0.55, -1.0, 2.4),
                cand(-1.0, 0.20, 2.0),
            ],
        },
    ];

    // Spread the work to either side of the entrance. Leave a second
    // choice behind the house when fields or a road fill the verge.
    const LEFT: &[Candidate] = &[
        cand(1., 0.24, 3.8),
        cand(1., -0.16, 2.2),
        cand(1., -0.65, 2.4),
        cand(0.35, -1., 2.0),
        cand(-0.45, -1., 1.8),
        cand(-1., 0.45, 1.6),
    ];
    const RIGHT: &[Candidate] = &[
        cand(-0.24, 1., 3.2),
        cand(-0.55, 1., 2.5),
        cand(-1., 0.8, 2.0),
        cand(-1., 0.16, 1.8),
        cand(-1., -0.55, 1.6),
        cand(1., -0.5, 1.5),
    ];
    const SIDE: &[Candidate] = &[
        cand(1., -0.55, 1.5),
        cand(-1., 0.75, 1.8),
        cand(-1., 0.12, 1.5),
        cand(0.5, -1., 1.5),
        cand(-0.5, -1., 1.5),
        cand(1., 0.55, 1.6),
    ];

    static FORESTER: &[Slot] = &[
        Slot {
            cluster: ForesterNursery,
            yaw: FACE_SOUTH - 0.18,
            candidates: &[
                cand(1., 0.05, 5.2),
                cand(1., 0.24, 3.8),
                cand(1., -0.65, 2.4),
                cand(-1., 0.45, 1.6),
            ],
        },
        Slot {
            cluster: ForesterPottingBench,
            yaw: FACE_SOUTH - 0.42,
            candidates: RIGHT,
        },
        Slot {
            cluster: ForesterWaterButt,
            yaw: FACE_SOUTH + 0.20,
            candidates: &[
                cand(1., -0.34, 8.5),
                cand(1., -0.55, 4.),
                cand(1., -0.55, 1.5),
                cand(-1., 0.12, 1.5),
            ],
        },
    ];

    static SAWMILL: &[Slot] = &[
        Slot {
            cluster: SawmillPlanks,
            yaw: FACE_SOUTH - 0.08,
            candidates: &[
                cand(0.35, -1., 5.2),
                cand(0.35, -1., 2.0),
                cand(1., 0.24, 3.8),
                cand(-1., 0.45, 1.6),
            ],
        },
        Slot {
            cluster: SawmillLogs,
            yaw: FACE_SOUTH + 0.60,
            candidates: RIGHT,
        },
        Slot {
            cluster: SawmillBladeStand,
            yaw: FACE_SOUTH + 2.47,
            candidates: &[
                cand(-1., -0.75, 4.0),
                cand(-1., -0.46, 3.2),
                cand(-0.5, -1., 1.5),
                cand(1., -0.5, 1.5),
            ],
        },
    ];

    static HUNTER: &[Slot] = &[
        Slot {
            cluster: HunterGameRack,
            yaw: FACE_SOUTH + 0.85,
            candidates: LEFT,
        },
        Slot {
            cluster: HunterDressingTable,
            yaw: FACE_SOUTH + 1.26,
            candidates: RIGHT,
        },
        Slot {
            cluster: HunterPacking,
            yaw: FACE_SOUTH + 0.37,
            candidates: SIDE,
        },
    ];

    static WELL: &[Slot] = &[
        Slot {
            cluster: WellTrough,
            yaw: FACE_SOUTH - 0.93,
            candidates: LEFT,
        },
        Slot {
            cluster: WellPails,
            yaw: FACE_SOUTH - 1.05,
            candidates: &[
                cand(1., -0.6, 2.8),
                cand(1., -0.5, 1.5),
                cand(-0.24, 1., 3.2),
                cand(-1., 0.8, 2.0),
            ],
        },
        Slot {
            cluster: WellBarrels,
            yaw: FACE_SOUTH - 0.52,
            candidates: SIDE,
        },
    ];

    static FARM: &[Slot] = &[
        Slot {
            cluster: FarmSheaves,
            yaw: FACE_SOUTH + 0.34,
            candidates: &[
                cand(1., 0.06, 7.8),
                cand(1., 0.24, 3.8),
                cand(1., -0.16, 2.2),
                cand(-1., 0.45, 1.6),
            ],
        },
        Slot {
            cluster: FarmBales,
            yaw: FACE_SOUTH + 0.42,
            candidates: RIGHT,
        },
        Slot {
            cluster: FarmGrain,
            yaw: FACE_SOUTH - 0.14,
            candidates: &[
                cand(1., 0.82, 6.0),
                cand(1., -0.38, 6.0),
                cand(1., -0.55, 1.5),
                cand(-1., 0.75, 1.8),
            ],
        },
    ];

    match kind {
        BuildingKind::Woodcutter => WOODCUTTER,
        BuildingKind::Fisher => FISHER,
        BuildingKind::Bakery => BAKERY,
        BuildingKind::Toolmaker => TOOLMAKER,
        BuildingKind::Quarry => QUARRY,
        BuildingKind::Forester => FORESTER,
        BuildingKind::Sawmill => SAWMILL,
        BuildingKind::Hunter => HUNTER,
        BuildingKind::Well => WELL,
        BuildingKind::Farm => FARM,
        _ => &[],
    }
}

/// Deterministic, non-overlapping world placement of all active trade yard clusters.
fn compute_placements(world: &World) -> Vec<Placement> {
    let map = &world.map;
    let turn = Vec2::from_angle(MODEL_YAW);

    let mut segments: Vec<(Vec2, Vec2, f32)> = Vec::new();
    for r in &world.roads {
        let half_w = if r.donkey.is_some() { 2.55 } else { 2.05 };
        for ab in r.path.windows(2) {
            segments.push((
                point(map, ab[0]).truncate(),
                point(map, ab[1]).truncate(),
                half_w,
            ));
        }
    }
    for b in &world.buildings {
        let bp = point(map, b.node).truncate();
        let fp = point(map, world.flags[b.flag as usize].node).truncate();
        segments.push((bp, fp, 1.85));
    }

    let flag_pos: Vec<Vec2> = world
        .flags
        .iter()
        .map(|f| point(map, f.node).truncate())
        .collect();
    let building_boxes: Vec<(Vec2, f32, bool)> = world
        .buildings
        .iter()
        .map(|b| {
            (
                point(map, b.node).truncate(),
                live3d::footprint_half(b.size_on(map)),
                b.is_active(),
            )
        })
        .collect();

    let mut placements: Vec<Placement> = Vec::new();
    let obstacles = Obstacles {
        segments,
        flags: flag_pos,
        buildings: building_boxes,
    };

    // Place primary landmark clusters across all buildings before secondary/tertiary clusters,
    // so every trade gets its signature yard feature before a neighbour's accent props claim the gap.
    let max_slots = world
        .buildings
        .iter()
        .map(|b| trade_slots(b.kind).len())
        .max()
        .unwrap_or(0);
    for si in 0..max_slots {
        for (bi, b) in world.buildings.iter().enumerate() {
            if !b.is_active() {
                continue;
            }
            let Some(slot) = trade_slots(b.kind).get(si) else {
                continue;
            };
            let centre = point(map, b.node).truncate();
            // Neighbouring cutters can share a sawhorse. Leave the other
            // cottage its own chopping block and log stack.
            if slot.cluster == Cluster::WoodcutterSawhorse
                && placements.iter().any(|p| {
                    p.cluster == slot.cluster
                        && p.pos.truncate().distance(centre) < super::ground::STEP * 1.75
                })
            {
                continue;
            }
            let half = live3d::footprint_half(b.size_on(map));
            let r = slot.cluster.radius();
            let seed = b.node.wrapping_mul(0x9E37_79B1) ^ (si as u32).wrapping_mul(0x9E37_79B9);

            for &cand in slot.candidates {
                let dir = cand.dir.normalize();
                let edge = half / dir.x.abs().max(dir.y.abs());
                let local = dir * (edge + cand.pad + r);
                let pos2 = centre + turn.rotate(local);
                let Some((node, z)) = ground_clear(map, pos2, r) else {
                    continue;
                };
                if !obstacles.clear(world, bi, pos2, r, &placements) {
                    continue;
                }
                placements.push(Placement {
                    cluster: slot.cluster,
                    pos: pos2.extend(z),
                    yaw: slot.yaw,
                    node,
                    seed,
                });
                break;
            }
        }
    }
    placements
}

/// Checks terrain bounds, water avoidance, and gentle-slope grounding for a cluster at `p` of
/// radius `r`. Keep the nearest node for projecting shadows onto the surrounding faces.
fn ground_clear(map: &Map, p: Vec2, r: f32) -> Option<(sim::NodeId, f32)> {
    let (node, center_z) = surface(map, p)?;
    if water(map, p).is_some() {
        return None;
    }
    let (mut min_z, mut max_z) = (center_z, center_z);
    for i in 0..8 {
        let a = i as f32 * FRAC_PI_4;
        let dir = Vec2::from_angle(a);
        if water(map, p + dir * (r + 1.0)).is_some() {
            return None;
        }
        let (_, z) = surface(map, p + dir * r)?;
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    if max_z - min_z > 1.45 {
        return None;
    }
    Some((node, center_z.min(min_z + 0.16) - 0.02))
}

/// World-space road widths and building footprints, shared across all candidates.
struct Obstacles {
    segments: Vec<(Vec2, Vec2, f32)>,
    flags: Vec<Vec2>,
    buildings: Vec<(Vec2, f32, bool)>,
}

impl Obstacles {
    fn clear(&self, world: &World, owner: usize, p: Vec2, r: f32, placed: &[Placement]) -> bool {
        let map = &world.map;

        for &(a, b, half_w) in &self.segments {
            if seg_dist(p, a, b) < half_w + r + 0.55 {
                return false;
            }
        }

        for &fp in &self.flags {
            if p.distance(fp) < 3.3 + r {
                return false;
            }
        }

        let inv_turn = Vec2::from_angle(-MODEL_YAW);
        for (i, &(bp, half, active)) in self.buildings.iter().enumerate() {
            let margin = if i == owner {
                0.30 + r
            } else if active {
                1.0 + r
            } else {
                3.2 + r
            };
            let bound = half + margin;
            if p.distance_squared(bp) < 2.0 * bound * bound {
                let local = inv_turn.rotate(p - bp);
                if local.x.abs() < bound && local.y.abs() < bound {
                    return false;
                }
            }
        }

        for ruin in world.ruins.all() {
            let rp = point(map, ruin.node).truncate();
            if p.distance(rp) < ruins::reach(ruin.kind) + r + 1.8 {
                return false;
            }
        }

        if let Some((center_node, _)) = surface(map, p) {
            let (cx, cy) = map.xy(center_node);
            let x0 = cx.saturating_sub(2);
            let x1 = (cx + 2).min(map.w - 1);
            let y0 = cy.saturating_sub(2);
            let y1 = (cy + 2).min(map.h - 1);
            let field_r =
                live3d::nature::FIELD_HALF * NATURE_SCALE * std::f32::consts::SQRT_2 + 0.9;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let n = map.node(x, y);
                    let clear = match map.object[n as usize] {
                        Object::Tree { .. } => 2.6 + r,
                        Object::Rock { amount } => super::rock_extent(amount).0 + 1.2 + r,
                        Object::Field { .. } => field_r + r,
                        _ => continue,
                    };
                    if p.distance(point(map, n).truncate()) < clear {
                        return false;
                    }
                }
            }
        }

        placed
            .iter()
            .all(|other| p.distance(other.pos.truncate()) >= r + other.cluster.radius() + 0.45)
    }
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Soft, ragged terrain-conforming ground wear patch fading smoothly into the local regional grass
/// (same blending technique as `scene::apron`, so there is never a hard polygon edge).
fn wear_patch(
    map: &Map,
    looks: &[Look],
    centre: Vec2,
    radius: f32,
    wear: f32,
    style: Wear,
    seed: u32,
) {
    const SEGMENTS: usize = 20;
    let earth = style.rgb();
    let phase = hash01(seed) * std::f32::consts::TAU;
    let rag = |a: f32| 1.0 + 0.11 * (a * 3.0 + phase).sin() + 0.07 * (a * 7.0 - phase).cos();
    let rings = [(0.70, 0.96), (1.0, 0.0)];

    let vertex = |j: usize, (f, w): (f32, f32)| {
        let a = j as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let p = centre + Vec2::from_angle(a) * (radius * f * if f > 0.1 { rag(a) } else { 1.0 });
        let (grass, normal) = color_at(map, looks, p).unwrap_or((earth, Vec3::ZERO));
        let k = (w
            * wear
            * (0.92
                + 0.16
                    * hash01(
                        seed.wrapping_mul(31)
                            .wrapping_add(j as u32 * 5 + (f * 10.0) as u32),
                    )))
        .min(1.0);
        let c = grass.lerp(earth, k);
        let z = surface(map, p).map_or(0.0, |(_, z)| z) + 0.08;
        let mut v = Vertex::new2(p.extend(z), Vec2::ZERO, Color::new(c.x, c.y, c.z, 1.0));
        // Inner dirt rings use a zero normal (matching `scene::ground_vertex` at fade = 0 for
        // roads) so the worn earth reads clearly, while the outer rim keeps the terrain normal
        // so the patch blends invisibly into the grass.
        v.normal = (if w > 0.1 { Vec3::ZERO } else { normal }).extend(-1.0);
        v
    };

    // Share the centre and ring vertices. Reuse the first pair at the seam.
    let vertices: [Vertex; 1 + SEGMENTS * 2] = std::array::from_fn(|i| {
        if i == 0 {
            vertex(0, (0., 1.))
        } else {
            vertex((i - 1) / 2, rings[(i - 1) % 2])
        }
    });
    let indices: [u16; 9 * SEGMENTS] = std::array::from_fn(|i| {
        let a = 1 + 2 * (i / 9) as u16;
        let b = 1 + 2 * ((i / 9 + 1) % SEGMENTS) as u16;
        [0, a, b, a, a + 1, b, b, a + 1, b + 1][i % 9]
    });
    let gl = unsafe { get_internal_gl().quad_gl };
    gl.texture(None);
    gl.draw_mode(DrawMode::Triangles);
    gl.geometry(&vertices, &indices);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo() -> World {
        let mut world = World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        for _ in 0..9600 {
            world.tick();
        }
        world
    }

    #[test]
    fn trades_place_yards_in_demo_without_touching_roads_flags_or_water() {
        let world = demo();
        let before = world.checksum();
        let placements = compute_placements(&world);
        assert_eq!(
            world.checksum(),
            before,
            "yard placement must never alter sim state"
        );
        assert!(
            !placements.is_empty(),
            "trades in demo should place yard clusters"
        );

        assert_eq!(placements, compute_placements(&world));
        for (i, p) in placements.iter().enumerate() {
            let r = p.cluster.radius();
            for other in &placements[..i] {
                assert!(
                    p.pos.truncate().distance(other.pos.truncate()) >= r + other.cluster.radius()
                );
            }
            assert!(
                water(&world.map, p.pos.truncate()).is_none(),
                "{:?} placed on water",
                p.cluster
            );
            for f in &world.flags {
                let fp = point(&world.map, f.node).truncate();
                assert!(
                    p.pos.truncate().distance(fp) >= 3.3 + r - 1e-3,
                    "{:?} encroached on flag",
                    p.cluster
                );
            }
            for b in &world.buildings {
                let centre = point(&world.map, b.node).truncate();
                let flag = point(&world.map, world.flags[b.flag as usize].node).truncate();
                let local = Vec2::from_angle(-MODEL_YAW).rotate(p.pos.truncate() - centre);
                let half = live3d::footprint_half(b.kind.size());
                assert!(
                    local.abs().max_element() >= half + r + 0.30 - 1e-3,
                    "{:?} encroached on {:?}",
                    p.cluster,
                    b.kind
                );
                assert!(
                    seg_dist(p.pos.truncate(), centre, flag) >= r + 2.40 - 1e-3,
                    "{:?} encroached on flag path",
                    p.cluster
                );
            }
            for road in &world.roads {
                let hw = if road.donkey.is_some() { 2.55 } else { 2.05 };
                for ab in road.path.windows(2) {
                    let d = seg_dist(
                        p.pos.truncate(),
                        point(&world.map, ab[0]).truncate(),
                        point(&world.map, ab[1]).truncate(),
                    );
                    assert!(
                        d >= hw + r + 0.55 - 1e-3,
                        "{:?} encroached on road: {d}",
                        p.cluster
                    );
                }
            }
        }
        for cluster in Cluster::ALL {
            assert!(
                placements.iter().any(|p| p.cluster == cluster),
                "missing {cluster:?}"
            );
        }
    }

    #[test]
    fn yard_needs_dry_gently_sloping_ground() {
        let mut world = World::new(7);
        let map = &mut world.map;
        let n = map.node(10, 10);
        let at = point(map, n).truncate();
        let neighbours: Vec<_> = map.neighbors(n).collect();
        for &i in neighbours.iter().chain([&n]) {
            map.height[i as usize] = 4;
            map.terrain[i as usize] = sim::Terrain::Grass;
        }
        assert!(ground_clear(map, at, 4.).is_some());
        assert!(ground_clear(map, Vec2::ZERO, 4.).is_none());
        let next = neighbours[0] as usize;
        map.height[next] = 12;
        assert!(ground_clear(map, at, 4.).is_none());
        map.height[next] = 4;
        map.terrain[next] = sim::Terrain::Water;
        assert!(water(map, at).is_none());
        assert!(ground_clear(map, at, 4.).is_none());
    }

    #[test]
    fn unfinished_buildings_get_no_yards() {
        let mut world = World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        let placements = compute_placements(&world);
        assert!(
            placements.is_empty(),
            "construction sites must not receive yard props, got {}",
            placements.len()
        );
    }

    #[test]
    fn placing_a_flag_or_building_over_props_clears_the_yard_while_paused() {
        for site in [false, true] {
            // A level clearing with room to build on either side of the quarry.
            let mut world = World::new(7);
            for y in 6..=14 {
                for x in 6..=14 {
                    let i = world.map.node(x, y) as usize;
                    world.map.terrain[i] = sim::Terrain::Grass;
                    world.map.height[i] = 4;
                    world.map.object[i] = Object::None;
                }
            }
            world
                .apply(sim::Command::PlaceBuilding(
                    BuildingKind::Quarry,
                    world.map.node(10, 10),
                ))
                .unwrap();
            world.buildings.last_mut().unwrap().state = sim::BuildState::Active;
            if !site {
                // A tree on the near side forces the stones to the west.
                let sw = world.map.node(9, 11);
                world.map.object[sw as usize] = Object::Tree { age: 400 };
            }
            let mut yards = Yards::default();
            yards.sync(&world);
            let kind = BuildingKind::Bakery;
            let (node, cluster) = if site {
                (world.map.node(10, 12), Cluster::QuarryMasonTrestle)
            } else {
                (world.map.node(9, 10), Cluster::QuarryDressedBlocks)
            };
            let prop = *yards
                .placements
                .iter()
                .find(|p| p.cluster == cluster)
                .unwrap();
            let cmd = if site {
                sim::Command::PlaceBuilding(kind, node)
            } else {
                sim::Command::PlaceFlag(node)
            };
            world.apply(cmd).unwrap();
            yards.sync(&world);
            assert!(!yards.placements.contains(&prop));
            let at = point(&world.map, node).truncate();
            for q in &yards.placements {
                let delta = q.pos.truncate() - at;
                if site {
                    let local = Vec2::from_angle(-MODEL_YAW).rotate(delta);
                    assert!(
                        local.abs().max_element()
                            >= live3d::footprint_half(kind.size()) + 3.2 + q.cluster.radius()
                    );
                } else {
                    assert!(delta.length() >= 3.3 + q.cluster.radius());
                }
            }
        }
    }

    #[test]
    fn layout_tracks_obstructions_and_ignores_the_clock() {
        let mut world = demo();
        let mut yards = Yards::default();
        yards.sync(&world);
        let initial = yards.placements.clone();
        let key = yards.layout_key;
        world.tick += 100;
        assert_eq!(Some(layout_signature(&world)), key);
        let p = initial
            .iter()
            .find(|p| {
                world.map.object[p.node as usize] == Object::None
                    && p.pos
                        .truncate()
                        .distance(point(&world.map, p.node).truncate())
                        < p.cluster.radius() + 2.6
            })
            .unwrap();
        world.map.object[p.node as usize] = Object::Tree { age: 0 };
        yards.sync(&world);
        assert!(!yards.placements.contains(p));
        world.map.object[p.node as usize] = Object::None;
        yards.sync(&world);
        assert_eq!(yards.placements, initial);

        // A reroute can leave the endpoints and path length unchanged.
        let road = world.roads.iter_mut().find(|r| r.path.len() > 2).unwrap();
        road.path[1] = p.node;
        yards.sync(&world);
        assert!(!yards.placements.contains(p));
    }
}
