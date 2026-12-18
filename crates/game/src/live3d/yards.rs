//! Walk-only trade props built from the building kit. The origin is at ground
//! level, with the working side facing -Y. The walk chooses the open spots
//! around a building and turns the geometry into the building's light frame.
use super::kit;
use super::{Geo, Mat, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Ground-wear tint under a yard cluster (blended softly into the regional grass).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    /// Warm trodden village earth matching road dirt.
    Earth,
    /// Pale dusty stone quarry ground.
    StoneDust,
    /// Darker charcoal/ash earth beside a workshop forge.
    Soot,
    /// Soft garden earth verge.
    Garden,
}

impl Wear {
    pub fn rgb(self) -> Vec3 {
        match self {
            Wear::Earth => vec3(178. / 255., 150. / 255., 104. / 255.),
            Wear::StoneDust => vec3(184. / 255., 176. / 255., 154. / 255.),
            Wear::Soot => vec3(144. / 255., 126. / 255., 96. / 255.),
            Wear::Garden => vec3(156. / 255., 138. / 255., 94. / 255.),
        }
    }
}

/// Every distinct yard prop cluster across the trades.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Cluster {
    // Woodcutter
    WoodcutterFirewoodRack,
    WoodcutterSawhorse,
    WoodcutterStumps,
    // Fisher
    FisherNetFrame,
    FisherCatch,
    FisherOarsAndReeds,
    // Bakery
    BakeryGardenBed,
    BakeryOvenWoodAndBench,
    BakerySupplyBarrels,
    // Toolmaker
    ToolmakerCoalAndIron,
    ToolmakerTimberAndWheel,
    ToolmakerQuenchRack,
    // Quarry
    QuarryDressedBlocks,
    QuarryMasonTrestle,
    QuarryStoneSled,
    // Forester
    ForesterNursery,
    ForesterPottingBench,
    ForesterWaterButt,
    // Sawmill
    SawmillPlanks,
    SawmillLogs,
    SawmillBladeStand,
    // Hunter
    HunterGameRack,
    HunterDressingTable,
    HunterPacking,
    // Well
    WellTrough,
    WellPails,
    WellBarrels,
    // Farm
    FarmSheaves,
    FarmBales,
    FarmGrain,
}

impl Cluster {
    #[cfg(test)]
    pub const ALL: [Cluster; 30] = [
        Cluster::WoodcutterFirewoodRack,
        Cluster::WoodcutterSawhorse,
        Cluster::WoodcutterStumps,
        Cluster::FisherNetFrame,
        Cluster::FisherCatch,
        Cluster::FisherOarsAndReeds,
        Cluster::BakeryGardenBed,
        Cluster::BakeryOvenWoodAndBench,
        Cluster::BakerySupplyBarrels,
        Cluster::ToolmakerCoalAndIron,
        Cluster::ToolmakerTimberAndWheel,
        Cluster::ToolmakerQuenchRack,
        Cluster::QuarryDressedBlocks,
        Cluster::QuarryMasonTrestle,
        Cluster::QuarryStoneSled,
        Cluster::ForesterNursery,
        Cluster::ForesterPottingBench,
        Cluster::ForesterWaterButt,
        Cluster::SawmillPlanks,
        Cluster::SawmillLogs,
        Cluster::SawmillBladeStand,
        Cluster::HunterGameRack,
        Cluster::HunterDressingTable,
        Cluster::HunterPacking,
        Cluster::WellTrough,
        Cluster::WellPails,
        Cluster::WellBarrels,
        Cluster::FarmSheaves,
        Cluster::FarmBales,
        Cluster::FarmGrain,
    ];

    /// Horizontal bounding radius (walk/model units) used for dynamic clearance around roads,
    /// flags, buildings, water, trees, and neighbouring yard clusters.
    pub fn radius(self) -> f32 {
        match self {
            Cluster::WoodcutterFirewoodRack => 3.85,
            Cluster::WoodcutterSawhorse => 3.05,
            Cluster::WoodcutterStumps => 2.50,
            Cluster::FisherNetFrame => 4.35,
            Cluster::FisherCatch => 3.35,
            Cluster::FisherOarsAndReeds => 3.20,
            Cluster::BakeryGardenBed => 4.50,
            Cluster::BakeryOvenWoodAndBench => 2.65,
            Cluster::BakerySupplyBarrels => 2.60,
            Cluster::ToolmakerCoalAndIron => 2.85,
            Cluster::ToolmakerTimberAndWheel => 2.80,
            Cluster::ToolmakerQuenchRack => 2.50,
            Cluster::QuarryDressedBlocks => 3.85,
            Cluster::QuarryMasonTrestle => 3.50,
            Cluster::QuarryStoneSled => 3.35,
            Cluster::ForesterNursery => 3.65,
            Cluster::ForesterPottingBench => 2.95,
            Cluster::ForesterWaterButt => 2.50,
            Cluster::SawmillPlanks => 4.05,
            Cluster::SawmillLogs => 3.70,
            Cluster::SawmillBladeStand => 2.55,
            Cluster::HunterGameRack => 3.55,
            Cluster::HunterDressingTable => 2.85,
            Cluster::HunterPacking => 2.40,
            Cluster::WellTrough => 3.45,
            Cluster::WellPails => 2.85,
            Cluster::WellBarrels => 2.65,
            Cluster::FarmSheaves => 3.45,
            Cluster::FarmBales => 3.55,
            Cluster::FarmGrain => 2.80,
        }
    }

    /// Ground-wear patch style, radius, and peak blend strength under this cluster.
    pub fn wear(self) -> (Wear, f32, f32) {
        match self {
            Cluster::WoodcutterFirewoodRack => (Wear::Earth, 4.2, 0.72),
            Cluster::WoodcutterSawhorse => (Wear::Earth, 4.4, 0.85),
            Cluster::WoodcutterStumps => (Wear::Earth, 2.9, 0.62),
            Cluster::FisherNetFrame => (Wear::Earth, 4.8, 0.76),
            Cluster::FisherCatch => (Wear::Earth, 4.4, 0.84),
            Cluster::FisherOarsAndReeds => (Wear::Earth, 3.4, 0.64),
            Cluster::BakeryGardenBed => (Wear::Garden, 4.6, 0.64),
            Cluster::BakeryOvenWoodAndBench => (Wear::Earth, 3.4, 0.74),
            Cluster::BakerySupplyBarrels => (Wear::Earth, 3.3, 0.72),
            Cluster::ToolmakerCoalAndIron => (Wear::Soot, 3.6, 0.76),
            Cluster::ToolmakerTimberAndWheel => (Wear::Earth, 3.5, 0.72),
            Cluster::ToolmakerQuenchRack => (Wear::Soot, 3.0, 0.65),
            Cluster::QuarryDressedBlocks => (Wear::StoneDust, 5.2, 0.88),
            Cluster::QuarryMasonTrestle => (Wear::StoneDust, 4.4, 0.84),
            Cluster::QuarryStoneSled => (Wear::StoneDust, 4.4, 0.82),
            Cluster::ForesterNursery => (Wear::Garden, 4.40, 0.79),
            Cluster::ForesterPottingBench => (Wear::Garden, 3.70, 0.72),
            Cluster::ForesterWaterButt => (Wear::Earth, 3.25, 0.65),
            Cluster::SawmillPlanks => (Wear::Earth, 4.80, 0.80),
            Cluster::SawmillLogs => (Wear::Earth, 4.45, 0.82),
            Cluster::SawmillBladeStand => (Wear::Earth, 3.30, 0.74),
            Cluster::HunterGameRack => (Wear::Earth, 4.30, 0.82),
            Cluster::HunterDressingTable => (Wear::Earth, 3.60, 0.74),
            Cluster::HunterPacking => (Wear::Earth, 3.15, 0.68),
            Cluster::WellTrough => (Wear::Earth, 4.20, 0.78),
            Cluster::WellPails => (Wear::Earth, 3.60, 0.78),
            Cluster::WellBarrels => (Wear::Earth, 3.40, 0.71),
            Cluster::FarmSheaves => (Wear::Earth, 4.20, 0.80),
            Cluster::FarmBales => (Wear::Earth, 4.30, 0.72),
            Cluster::FarmGrain => (Wear::Earth, 3.55, 0.75),
        }
    }

    /// Build the 3D mesh for this cluster in local coordinates (centred near `(0, 0)`).
    pub fn build(self) -> Geo {
        match self {
            Cluster::WoodcutterFirewoodRack => woodcutter_firewood_rack(),
            Cluster::WoodcutterSawhorse => woodcutter_sawhorse(),
            Cluster::WoodcutterStumps => woodcutter_stumps(),
            Cluster::FisherNetFrame => fisher_net_frame(),
            Cluster::FisherCatch => fisher_catch_cluster(),
            Cluster::FisherOarsAndReeds => fisher_oars_and_reeds(),
            Cluster::BakeryGardenBed => bakery_garden_bed(),
            Cluster::BakeryOvenWoodAndBench => bakery_oven_wood_and_bench(),
            Cluster::BakerySupplyBarrels => bakery_supply_barrels(),
            Cluster::ToolmakerCoalAndIron => toolmaker_coal_and_iron(),
            Cluster::ToolmakerTimberAndWheel => toolmaker_timber_and_wheel(),
            Cluster::ToolmakerQuenchRack => toolmaker_quench_rack(),
            Cluster::QuarryDressedBlocks => quarry_dressed_blocks(),
            Cluster::QuarryMasonTrestle => quarry_mason_trestle(),
            Cluster::QuarryStoneSled => quarry_stone_sled(),
            Cluster::ForesterNursery => forester_nursery(),
            Cluster::ForesterPottingBench => forester_potting_bench(),
            Cluster::ForesterWaterButt => forester_water_butt(),
            Cluster::SawmillPlanks => sawmill_planks(),
            Cluster::SawmillLogs => sawmill_logs(),
            Cluster::SawmillBladeStand => sawmill_blade_stand(),
            Cluster::HunterGameRack => hunter_game_rack(),
            Cluster::HunterDressingTable => hunter_dressing_table(),
            Cluster::HunterPacking => hunter_packing(),
            Cluster::WellTrough => well_trough(),
            Cluster::WellPails => well_pails(),
            Cluster::WellBarrels => well_barrels(),
            Cluster::FarmSheaves => farm_sheaves(),
            Cluster::FarmBales => farm_bales(),
            Cluster::FarmGrain => farm_grain(),
        }
    }
}

/// Bury the ends of posts and skirts a little on slopes.
const FOOT: f32 = -0.32;

// ------------------------------------------------------------------ Woodcutter

/// Stagger the courses so each log rests in the gap between two below.
fn stacked_logs(g: &mut Geo, rng: &mut Rng, base: Vec3, count: usize, radius: f32, depth: f32) {
    for row in 0..4 {
        let n = count - row % 2;
        for i in 0..n {
            let x = (2. * i as f32 + 1. - n as f32) * radius;
            let z = (1. + 1.70 * row as f32) * radius;
            let at = base + vec3(x, rng.range(-0.09, 0.09), z);
            let half = Vec3::Y * (depth * 0.5);
            let shade = rng.range(0.82, 1.);
            kit::rod(
                g,
                Mat::Bark,
                Mat::Endgrain,
                shade,
                at - half,
                at + half,
                radius,
                10,
            );
        }
    }
}

fn woodcutter_firewood_rack() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0101);
    let half_w = 2.85;
    let half_d = 0.88;
    let post_h = 3.75;

    // Two heavy bottom oak runners keeping the firewood off damp ground.
    for y in [-half_d + 0.18, half_d - 0.18] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.90,
            vec3(-half_w - 0.22, y - 0.18, FOOT),
            vec3(half_w + 0.22, y + 0.18, 0.30),
            0.06,
        );
    }
    // Paired upright oak end-posts and cross-ties on both ends.
    for x in [-half_w, half_w] {
        for y in [-half_d, half_d] {
            let s = kit::jitter(&mut rng, 0.05);
            kit::block(
                &mut g,
                Mat::Oak,
                s,
                vec3(x - 0.20, y - 0.20, FOOT),
                vec3(x + 0.20, y + 0.20, post_h),
                0.06,
            );
        }
        for z in [1.15, 2.95] {
            kit::block(
                &mut g,
                Mat::Oak,
                0.92,
                vec3(x - 0.14, -half_d - 0.12, z - 0.14),
                vec3(x + 0.14, half_d + 0.12, z + 0.14),
                0.05,
            );
        }
    }

    stacked_logs(&mut g, &mut rng, vec3(0., 0., 0.30), 6, 0.435, 1.86);

    // One cut log resting out front (-y) + grass tufts at post bases.
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.94,
        vec3(-1.55, -1.25, 0.28),
        vec3(-0.25, -1.38, 0.28),
        0.28,
        8,
    );
    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(-2.55, -0.88), vec2(2.88, 0.85), vec2(0.15, 1.15)],
    );
    g
}

fn woodcutter_sawhorse() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0102);

    for x in [-1.40, 1.40] {
        for side in [-1., 1.] {
            let foot = vec3(x, 0.45 + side * 1.14, -0.18);
            let tip = vec3(x, 0.45 - side * 0.96, 3.04);
            kit::strut(&mut g, Mat::Oak, foot, tip, Vec3::X, 0.36);
        }
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.94,
        vec3(-1.6, 0.27, 1.32),
        vec3(1.6, 0.63, 1.68),
        0.06,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.96,
        vec3(-2.52, 0.45, 3.0),
        vec3(2.52, 0.45, 3.0),
        0.62,
        10,
    );

    // Two rounds support the third.
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.94,
        vec3(0.45, -1.25, 0.42),
        vec3(1.78, -1.25, 0.42),
        0.44,
        9,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.98,
        vec3(1.38, -0.38, 0.40),
        vec3(2.58, -0.38, 0.40),
        0.41,
        9,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.92,
        vec3(0.92, -0.82, 1.04),
        vec3(2.12, -0.82, 1.04),
        0.38,
        9,
    );

    // Neat low pair of cut billets on the front-left.
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.92,
        vec3(-2.05, -1.08, 0.26),
        vec3(-0.88, -1.12, 0.26),
        0.26,
        8,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        0.96,
        vec3(-1.92, -1.56, 0.25),
        vec3(-0.82, -1.58, 0.25),
        0.25,
        8,
    );

    tuft_ring(&mut g, &mut rng, &[vec2(-2.05, 1.05), vec2(2.18, 0.65)]);
    g
}

fn woodcutter_stumps() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0103);

    stump(&mut g, &mut rng, vec2(-0.72, 0.20), 0.72, 1.18);
    stump(&mut g, &mut rng, vec2(0.82, -0.45), 0.56, 0.86);

    for i in 0..3 {
        let y = 0.28 + i as f32 * 0.42;
        kit::rod(
            &mut g,
            Mat::Bark,
            Mat::Endgrain,
            0.94,
            vec3(0.15, y, 0.22),
            vec3(1.56, y + 0.06, 0.22),
            0.22,
            8,
        );
    }
    for i in 0..2 {
        let y = 0.48 + i as f32 * 0.42;
        kit::rod(
            &mut g,
            Mat::Bark,
            Mat::Endgrain,
            0.96,
            vec3(0.24, y, 0.58),
            vec3(1.50, y + 0.04, 0.58),
            0.20,
            8,
        );
    }
    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(-1.42, -0.25), vec2(-0.45, 1.08), vec2(1.48, -0.78)],
    );
    g
}

// ------------------------------------------------------------------ Fisher

fn fisher_net_frame() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F1_5A01);
    let half_w = 3.15;
    let top_z = 6.35;

    // Two tall braced oak A-frame uprights + heavy top crossbar extending past the posts.
    for x in [-half_w, half_w] {
        kit::rod(
            &mut g,
            Mat::Oak,
            Mat::Plank,
            kit::jitter(&mut rng, 0.05),
            vec3(x, 0.0, FOOT),
            vec3(x, 0.0, top_z + 0.55),
            0.34,
            8,
        );
        kit::strut(
            &mut g,
            Mat::Oak,
            vec3(x, -1.48, -0.18),
            vec3(x, -0.08, 4.15),
            Vec3::X,
            0.40,
        );
        kit::strut(
            &mut g,
            Mat::Oak,
            vec3(x, 1.48, -0.18),
            vec3(x, 0.08, 4.15),
            Vec3::X,
            0.40,
        );
        let s = x.signum();
        kit::strut(
            &mut g,
            Mat::Oak,
            vec3(x + s * 1.05, 0.0, -0.18),
            vec3(x + s * 0.08, 0.0, 3.65),
            Vec3::Y,
            0.28,
        );
    }
    kit::rod(
        &mut g,
        Mat::Oak,
        Mat::Plank,
        0.96,
        vec3(-half_w - 0.80, 0.0, top_z),
        vec3(half_w + 0.80, 0.0, top_z),
        0.26,
        8,
    );

    // Let the middle sag and curl the lower edge back under the beam.
    let (cols, rows) = (8, 4);
    let net_w = half_w * 1.80;
    let at = |i: usize, j: usize| {
        let s = i as f32 / cols as f32;
        let t = j as f32 / rows as f32;
        let arch = (s * PI).sin();
        let x = -net_w * 0.5 + net_w * (s + (0.5 - s) * t * 0.09);
        let drop = (3.60 + 1.25 * arch + 0.40 * s) * t;
        let belly = -0.20 - 0.48 * (t * PI).sin() * (0.6 + 0.4 * arch);
        vec3(x, belly, top_z - 0.06 - drop)
    };
    for j in 0..=rows {
        for i in 0..cols {
            kit::rope(&mut g, Mat::Sack, at(i, j), at(i + 1, j), 0.12);
        }
    }
    for i in 0..=cols {
        for j in 0..rows {
            kit::rope(&mut g, Mat::Sack, at(i, j), at(i, j + 1), 0.12);
        }
    }
    // Bind the corners of the net to the beam.
    for i in [0, 1, cols - 1, cols] {
        let p = at(i, 0) + Vec3::Y * 0.20;
        kit::lathe(
            &mut g,
            Mat::Sack,
            0.92,
            p,
            Vec3::X,
            &[(0.25, -0.15), (0.36, -0.12), (0.36, 0.12), (0.25, 0.15)],
            8,
        );
    }

    tuft_ring(&mut g, &mut rng, &[vec2(-3.15, -0.95), vec2(3.10, 0.85)]);
    g
}

fn fisher_catch_cluster() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F1_5A02);

    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-1.55, 0.58, -0.06),
        0.98,
        2.28,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-0.30, 1.15, -0.06),
        0.92,
        2.10,
        Mat::Water,
    );

    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(-0.62, -0.58, -0.05),
        vec3(0.95, -0.28, 0.0).normalize(),
        1.80,
    );

    creel_basket(&mut g, &mut rng, vec3(1.25, 0.55, -0.05), 0.92, 1.78);

    // Low plank duckboard pallet out front-right (-y) holding a thick coiled hemp rope.
    let pc = vec2(1.38, -1.02);
    for y in [-0.74, 0.74] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.90,
            vec3(pc.x - 1.22, pc.y + y - 0.14, FOOT),
            vec3(pc.x + 1.22, pc.y + y + 0.14, 0.22),
            0.04,
        );
    }
    for i in 0..4 {
        let y = pc.y - 0.82 + i as f32 * 0.54;
        let s = kit::jitter(&mut rng, 0.08);
        kit::block(
            &mut g,
            Mat::Plank,
            s,
            vec3(pc.x - 1.28, y - 0.22, 0.20),
            vec3(pc.x + 1.28, y + 0.22, 0.40),
            0.04,
        );
    }
    rope_coil(&mut g, vec3(pc.x, pc.y, 0.40), 0.82);

    tuft_ring(&mut g, &mut rng, &[vec2(-2.22, -0.78), vec2(2.30, 1.02)]);
    g
}

fn fisher_oars_and_reeds() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F1_5A03);

    // Rest both shafts against the rim of the mooring post.
    let post = vec3(-0.84, 0.85, 3.10);
    kit::rod(
        &mut g,
        Mat::Oak,
        Mat::Plank,
        0.92,
        post.with_z(FOOT),
        post,
        0.36,
        8,
    );
    rope_coil(&mut g, post.with_z(2.08), 0.48);
    oar(
        &mut g,
        vec3(-1.97, -1.70, 0.12),
        post + vec3(-0.49, -0.10, 0.),
        5.515,
    );
    oar(
        &mut g,
        vec3(-1.02, -2.07, 0.12),
        post + vec3(0.41, -0.28, 0.),
        5.20,
    );

    // Wide muted woven catch basket and full-scale oak barrel beside the post.
    creel_basket(&mut g, &mut rng, vec3(0.36, -0.32, -0.05), 1.02, 1.54);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(1.75, 0.12, -0.06),
        0.94,
        2.15,
        Mat::Plank,
    );

    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(2.05, -0.88), vec2(1.45, -1.12), vec2(-1.75, 0.95)],
    );
    g
}

// ------------------------------------------------------------------ Bakery

fn bakery_garden_bed() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00BA_4E01);
    let (hx, hy, wall_h) = (2.82, 2.05, 0.96);

    // Raised warm plank walls on four sides.
    kit::block(
        &mut g,
        Mat::Plank,
        0.98,
        vec3(-hx, -hy, FOOT),
        vec3(hx, -hy + 0.30, wall_h),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        0.92,
        vec3(-hx, hy - 0.30, FOOT),
        vec3(hx, hy, wall_h),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        0.90,
        vec3(-hx, -hy + 0.28, FOOT),
        vec3(-hx + 0.30, hy - 0.28, wall_h),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        0.96,
        vec3(hx - 0.30, -hy + 0.28, FOOT),
        vec3(hx, hy - 0.28, wall_h),
        0.05,
    );
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            kit::block(
                &mut g,
                Mat::Oak,
                kit::jitter(&mut rng, 0.05),
                vec3(sx * hx - 0.22, sy * hy - 0.22, FOOT),
                vec3(sx * hx + 0.22, sy * hy + 0.22, wall_h + 0.24),
                0.05,
            );
        }
    }

    // Dark tilled soil fill with three subtle raised planting ridges.
    let soil_z = wall_h - 0.12;
    kit::block(
        &mut g,
        Mat::Soil,
        0.96,
        vec3(-hx + 0.26, -hy + 0.26, 0.0),
        vec3(hx - 0.26, hy - 0.26, soil_z),
        0.08,
    );
    for row in 0..3 {
        let y = -1.18 + row as f32 * 1.18;
        kit::block(
            &mut g,
            Mat::Soil,
            0.88,
            vec3(-hx + 0.42, y - 0.32, soil_z - 0.05),
            vec3(hx - 0.42, y + 0.32, soil_z + 0.18),
            0.08,
        );
    }

    for row in 0..3 {
        let y = -1.18 + row as f32 * 1.18;
        for col in 0..4 {
            let x = -1.84 + col as f32 * 1.22 + rng.range(-0.07, 0.07);
            let at = vec3(x, y + rng.range(-0.06, 0.06), soil_z + 0.14);
            if row == 0 || (row == 1 && col % 2 == 0) {
                cabbage(&mut g, &mut rng, at, 0.67);
            } else {
                herb_tuft(&mut g, &mut rng, at, 1.16);
            }
        }
    }

    // Leave the two sides facing the bench open.
    let fx = hx + 0.44;
    let fy = hy + 0.44;
    kit::fence(
        &mut g,
        &mut rng,
        vec3(-hx - 0.05, fy, FOOT * 0.5),
        vec3(fx, fy, FOOT * 0.5),
        2.62,
    );
    kit::fence(
        &mut g,
        &mut rng,
        vec3(fx, fy, FOOT * 0.5),
        vec3(fx, -hy - 0.05, FOOT * 0.5),
        2.62,
    );
    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(-hx - 0.12, -hy - 0.16), vec2(0.0, -hy - 0.34)],
    );
    g
}

fn bakery_oven_wood_and_bench() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00BA_4E02);

    // Offset the bench to leave the cut ends visible beside the seat.
    for x in [-1.93, 1.17] {
        for y in [0.39, 1.26] {
            kit::block(
                &mut g,
                Mat::Oak,
                0.92,
                vec3(x - 0.14, y - 0.14, FOOT),
                vec3(x + 0.14, y + 0.14, 2.88),
                0.05,
            );
        }
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.88,
        vec3(-2.02, 0.28, FOOT),
        vec3(1.25, 1.34, 0.24),
        0.04,
    );
    stacked_logs(&mut g, &mut rng, vec3(-0.38, 0.80, 0.24), 4, 0.34, 1.30);
    kit::bench(
        &mut g,
        &mut rng,
        vec3(0.32, -0.97, -0.05),
        Vec3::X,
        3.42,
        1.04,
        1.45,
    );
    // Leave the left end clear so the wood rack reads behind the loaves.
    kit::block(
        &mut g,
        Mat::Plank,
        1.08,
        vec3(0.06, -1.50, 1.40),
        vec3(1.94, -0.44, 1.53),
        0.04,
    );
    for x in [0.46, 1.02, 1.58] {
        kit::loaf(
            &mut g,
            &mut rng,
            Mat::Bread,
            vec3(x, -0.97, 1.53),
            vec3(0.17, 1.0, 0.0),
            1.00,
            0.28,
        );
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.37, -0.35), vec2(1.50, 0.45)]);
    g
}

fn bakery_supply_barrels() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00BA_4E03);

    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-1.12, 0.25, -0.06),
        0.94,
        2.22,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-0.08, 1.00, -0.06),
        0.88,
        2.05,
        Mat::Water,
    );
    kit::crate_box(
        &mut g,
        &mut rng,
        vec3(0.98, -0.18, -0.05),
        vec3(0.92, 0.38, 0.0).normalize(),
        1.65,
    );
    kit::sack(&mut g, &mut rng, vec3(-0.62, -0.92, -0.04), 0.68, 1.75);
    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(-1.72, -0.62), vec2(1.65, 0.72), vec2(0.48, -1.22)],
    );
    g
}

// ------------------------------------------------------------------ Toolmaker

fn toolmaker_coal_and_iron() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0111);

    let bc = vec2(-0.82, 0.72);
    let (bx, by, bh) = (1.22, 0.98, 1.56);
    kit::block(
        &mut g,
        Mat::Plank,
        0.96,
        vec3(bc.x - bx, bc.y + by - 0.18, FOOT),
        vec3(bc.x + bx, bc.y + by, bh),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        1.00,
        vec3(bc.x - bx, bc.y - by, FOOT),
        vec3(bc.x + bx, bc.y - by + 0.18, bh * 0.90),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        0.94,
        vec3(bc.x - bx, bc.y - by + 0.16, FOOT),
        vec3(bc.x - bx + 0.18, bc.y + by - 0.16, bh),
        0.05,
    );
    kit::block(
        &mut g,
        Mat::Plank,
        0.98,
        vec3(bc.x + bx - 0.18, bc.y - by + 0.16, FOOT),
        vec3(bc.x + bx, bc.y + by - 0.16, bh),
        0.05,
    );
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            kit::block(
                &mut g,
                Mat::Oak,
                0.92,
                vec3(bc.x + sx * bx - 0.15, bc.y + sy * by - 0.15, FOOT),
                vec3(bc.x + sx * bx + 0.15, bc.y + sy * by + 0.15, bh + 0.22),
                0.05,
            );
        }
    }
    kit::block(
        &mut g,
        Mat::CoalRock,
        0.95,
        vec3(bc.x - bx + 0.16, bc.y - by + 0.16, 0.0),
        vec3(bc.x + bx - 0.16, bc.y + by - 0.16, bh - 0.12),
        0.08,
    );
    for k in 0..14 {
        let a = k as f32 * 2.39996;
        let r = (k as f32 / 14.0).sqrt() * 0.72;
        let p = vec3(
            bc.x + a.cos() * r * bx * 0.85,
            bc.y + a.sin() * r * by * 0.85,
            bh - 0.10 + (1.0 - r) * 0.68,
        );
        let sz = vec3(
            rng.range(0.40, 0.64),
            rng.range(0.36, 0.58),
            rng.range(0.34, 0.54),
        );
        let turn = rng.range(0.0, TAU);
        kit::stone(&mut g, &mut rng, Mat::CoalRock, p, sz, turn);
    }

    kit::barrel(
        &mut g,
        &mut rng,
        vec3(1.32, 0.68, -0.06),
        0.90,
        2.12,
        Mat::Water,
    );

    let tc = vec3(0.67, -1.12, -0.05);
    kit::bench(&mut g, &mut rng, tc, Vec3::X, 2.95, 1.12, 1.54);
    let top_z = 1.48;
    for layer in 0..3 {
        let count = 4 - layer;
        for i in 0..count {
            let x = tc.x - 1.18 + (i as f32 + layer as f32 * 0.5) * 0.42;
            let o = vec3(x, tc.y - 0.42, top_z + layer as f32 * 0.28);
            let mat = if (layer + i) % 2 == 0 {
                Mat::Steel
            } else {
                Mat::Iron
            };
            kit::cuboid(
                &mut g,
                mat,
                kit::jitter(&mut rng, 0.06),
                o,
                Vec3::X * 0.34,
                Vec3::Y * 0.86,
                Vec3::Z * 0.26,
                0.04,
            );
        }
    }
    kit::hammer(&mut g, tc + vec3(0.95, -0.48, 1.76), Vec3::Y, Vec3::X, 0.87);
    tuft_ring(&mut g, &mut rng, &[vec2(-1.85, -0.45), vec2(1.85, -0.55)]);
    g
}

fn toolmaker_timber_and_wheel() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0112);

    // Space the courses with thin battens to let air through the stack.
    let sc = vec2(-1.02, 0.53);
    let dir = Vec2::X;
    let across = vec2(-dir.y, dir.x);
    let len = 2.67;
    for end in [-1.05f32, 1.05] {
        let o = (sc + dir * end - across * 0.88).extend(FOOT * 0.5);
        kit::cuboid(
            &mut g,
            Mat::Oak,
            0.88,
            o,
            (across * 1.76).extend(0.0),
            (dir * 0.26).extend(0.0),
            Vec3::Z * (0.28 - FOOT * 0.5),
            0.04,
        );
    }
    for layer in 0..4 {
        let z = 0.28 + layer as f32 * 0.32;
        for b in 0..3 {
            let off = (b as f32 - 1.0) * 0.56;
            let jitter_l = rng.range(-0.14, 0.14);
            let o = (sc - dir * (len * 0.5 + jitter_l) + across * (off - 0.22)).extend(z);
            let shade = kit::jitter(&mut rng, 0.09);
            kit::cuboid(
                &mut g,
                Mat::Plank,
                shade,
                o,
                (dir * len).extend(0.0),
                (across * 0.44).extend(0.0),
                Vec3::Z * 0.20,
                0.04,
            );
        }
        if layer < 3 {
            for end in [-0.95f32, 0.95] {
                let o = (sc + dir * end - across * 0.82).extend(z + 0.20);
                kit::cuboid(
                    &mut g,
                    Mat::DarkWood,
                    0.9,
                    o,
                    (across * 1.64).extend(0.0),
                    (dir * 0.14).extend(0.0),
                    Vec3::Z * 0.12,
                    0.02,
                );
            }
        }
    }

    // Tip the upper rim against a stout post beside the crate.
    kit::block(
        &mut g,
        Mat::Oak,
        1.0,
        vec3(0.66, -0.57, FOOT),
        vec3(1.06, -0.17, 3.10),
        0.05,
    );
    kit::crate_box(&mut g, &mut rng, vec3(1.74, 0.35, -0.05), Vec3::X, 1.34);
    let wheel_axis = vec3(0., -1., 0.27).normalize();
    kit::wheel(
        &mut g,
        &mut rng,
        vec3(1.19, -1.04, 1.28),
        wheel_axis,
        1.23,
        0.32,
        8,
    );
    tuft_ring(&mut g, &mut rng, &[vec2(-1.92, 0.65), vec2(1.98, 0.15)]);
    g
}

fn toolmaker_quench_rack() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0070_0113);

    kit::trough(
        &mut g,
        &mut rng,
        vec3(-0.35, -0.15, -0.05),
        Vec3::X,
        2.55,
        1.04,
        1.12,
        Mat::Water,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(1.30, 0.40, -0.06),
        0.82,
        1.92,
        Mat::Plank,
    );
    kit::crate_box(&mut g, &mut rng, vec3(0.92, -0.92, -0.05), Vec3::X, 1.38);
    tuft_ring(&mut g, &mut rng, &[vec2(-1.62, 0.45), vec2(1.58, -0.45)]);
    g
}

// ------------------------------------------------------------------ Quarry

fn quarry_dressed_blocks() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000A_4401);

    // Heavy oak timber rollers + cross skid beams keeping the cut stone off the ground.
    for x in [-1.72, 0.0, 1.72] {
        kit::rod(
            &mut g,
            Mat::Oak,
            Mat::Plank,
            0.90,
            vec3(x, -1.55, 0.30),
            vec3(x, 1.55, 0.30),
            0.32,
            8,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.92,
        vec3(-2.25, -1.25, 0.48),
        vec3(2.25, -0.80, 0.78),
        0.06,
    );
    kit::block(
        &mut g,
        Mat::Oak,
        0.94,
        vec3(-2.25, 0.80, 0.48),
        vec3(2.25, 1.25, 0.78),
        0.06,
    );

    // Step each course in by half a block.
    let base_z = 0.76;
    for ix in -1..=1 {
        for iy in [-0.72f32, 0.72] {
            let at = vec3(ix as f32 * 1.42, iy, base_z);
            let turn = rng.range(-0.05, 0.05);
            kit::stone(
                &mut g,
                &mut rng,
                Mat::Rock,
                at,
                vec3(1.36, 1.30, 1.12),
                turn,
            );
        }
    }
    for ix in [-0.74f32, 0.74] {
        for iy in [-0.64f32, 0.64] {
            let at = vec3(ix, iy, base_z + 1.10);
            let turn = rng.range(-0.06, 0.06);
            kit::stone(
                &mut g,
                &mut rng,
                Mat::Granite,
                at,
                vec3(1.34, 1.22, 1.06),
                turn,
            );
        }
    }
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(-0.54, 0.02, base_z + 2.14),
        vec3(1.34, 1.24, 1.02),
        0.06,
    );
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Granite,
        vec3(0.80, -0.05, base_z + 2.14),
        vec3(1.18, 1.18, 0.96),
        -0.07,
    );

    for (x, y, size) in [
        (2.48, -0.80, vec3(1.50, 1.32, 1.45)),
        (1.96, -1.83, vec3(1.12, 1.02, 0.94)),
        (0.97, -2.16, vec3(0.86, 0.74, 0.63)),
    ] {
        let rock = kit::Boulder {
            at: vec3(x, y, -0.10),
            size,
            turn: rng.range(-0.5, 0.5),
            tip: vec2(0.12, -0.10),
            open: true,
        };
        rock.build(&mut g, &mut rng, Mat::Granite);
    }
    stone_chips(&mut g, &mut rng, vec2(-0.98, -2.16), 0.85);
    tuft_ring(&mut g, &mut rng, &[vec2(-2.55, 1.05), vec2(2.80, 0.58)]);
    g
}

fn quarry_mason_trestle() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000A_4402);

    let cx = -0.81;
    let cy = -0.05;
    let (hw, hd, th) = (2.22, 1.08, 2.12);
    // Four sturdy splayed oak legs anchored into the ground.
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            kit::strut(
                &mut g,
                Mat::Oak,
                vec3(cx + sx * (hw - 0.14), cy + sy * (hd + 0.12), -0.18),
                vec3(cx + sx * (hw - 0.38), cy + sy * (hd - 0.18), th - 0.14),
                Vec3::X,
                0.35,
            );
        }
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.90,
        vec3(cx - hw + 0.28, cy - 0.18, 0.68),
        vec3(cx + hw - 0.28, cy + 0.18, 0.96),
        0.05,
    );
    for i in 0..3 {
        let y = cy - hd + 0.36 + i as f32 * 0.72;
        let s = kit::jitter(&mut rng, 0.07);
        kit::block(
            &mut g,
            Mat::Plank,
            s,
            vec3(cx - hw, y - 0.34, th - 0.32),
            vec3(cx + hw, y + 0.34, th),
            0.05,
        );
    }

    kit::block(
        &mut g,
        Mat::Granite,
        1.06,
        vec3(cx - 1.55, cy - 0.71, th),
        vec3(cx + 0.90, cy + 0.71, th + 0.72),
        0.08,
    );
    // Wooden mason's mallet & steel chisel beside the slab.
    kit::rod(
        &mut g,
        Mat::Plank,
        Mat::Plank,
        0.96,
        vec3(cx + 1.02, cy - 0.50, th + 0.15),
        vec3(cx + 1.68, cy + 0.18, th + 0.15),
        0.09,
        6,
    );
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.92,
        vec3(cx + 0.90, cy - 0.20, th + 0.03),
        Vec3::X * 0.62,
        Vec3::Y * 0.38,
        Vec3::Z * 0.38,
        0.05,
    );
    kit::rod(
        &mut g,
        Mat::Steel,
        Mat::Iron,
        1.0,
        vec3(cx - 1.95, cy - 0.51, th + 0.065),
        vec3(cx - 1.77, cy + 0.48, th + 0.065),
        0.065,
        5,
    );

    kit::barrel(
        &mut g,
        &mut rng,
        vec3(2.34, 0.10, -0.06),
        0.88,
        2.32,
        Mat::Water,
    );
    stone_chips(&mut g, &mut rng, vec2(-0.58, -2.02), 0.76);
    tuft_ring(&mut g, &mut rng, &[vec2(-2.25, 0.85), vec2(2.38, 0.85)]);
    g
}

fn quarry_stone_sled() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000A_4403);

    // Two heavy timber runners with upturned front tips.
    for y in [-0.86, 0.86] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.92,
            vec3(-1.88, y - 0.22, FOOT * 0.4),
            vec3(1.72, y + 0.22, 0.48),
            0.06,
        );
        kit::strut(
            &mut g,
            Mat::Oak,
            vec3(1.54, y, 0.24),
            vec3(2.22, y, 0.82),
            Vec3::Y,
            0.35,
        );
    }
    for i in 0..5 {
        let x = -1.56 + i as f32 * 0.77;
        let s = kit::jitter(&mut rng, 0.08);
        kit::block(
            &mut g,
            Mat::Plank,
            s,
            vec3(x - 0.33, -1.14, 0.46),
            vec3(x + 0.33, 1.14, 0.74),
            0.05,
        );
    }
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Iron,
        1.0,
        vec3(2.14, -0.78, 0.70),
        vec3(2.14, 0.78, 0.70),
        0.085,
        6,
    );

    // Two cool-grey quarry stone blocks loaded squarely on the sledge.
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Granite,
        vec3(-0.68, 0.04, 0.72),
        vec3(1.26, 1.22, 0.98),
        0.04,
    );
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(0.74, -0.05, 0.72),
        vec3(1.16, 1.18, 0.92),
        -0.06,
    );

    // Mossy rough boulders & chunky tufts bordering the sledge.
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Granite,
        vec3(-1.88, -1.48, -0.08),
        vec3(1.16, 1.04, 0.92),
        0.35,
    );
    kit::moss(&mut g, &mut rng, vec3(-1.88, -1.48, 0.84), Vec3::Z, 0.58);
    kit::stone(
        &mut g,
        &mut rng,
        Mat::Rock,
        vec3(0.78, 1.68, -0.06),
        vec3(0.96, 0.86, 0.76),
        -0.4,
    );
    stone_chips(&mut g, &mut rng, vec2(0.47, -1.92), 0.70);
    tuft_ring(
        &mut g,
        &mut rng,
        &[vec2(-0.72, -1.68), vec2(1.72, 1.38), vec2(-2.32, 0.62)],
    );
    g
}

// ------------------------------------------------------------------ Forester

fn forester_nursery() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F0_E501);
    // Two batches side by side, ready for planting out.
    kit::trough(
        &mut g,
        &mut rng,
        vec3(0., 0., -0.18),
        Vec3::X,
        6.46,
        2.45,
        1.15,
        Mat::Soil,
    );
    for (x, h) in [(-2.51, 3.25), (-1.53, 3.75), (-0.5, 3.42)] {
        kit::pine(&mut g, &mut rng, vec3(x, 0.1, 0.72), h, 0.65);
        kit::sapling(&mut g, &mut rng, vec3(x + 3.04, -0.12, 0.72), h * 0.54);
    }
    for x in [-2.95, 2.95] {
        for y in [-1.25, 1.25] {
            kit::block(
                &mut g,
                Mat::Oak,
                1.,
                vec3(x - 0.16, y - 0.12, FOOT),
                vec3(x + 0.16, y + 0.12, 1.13),
                0.04,
            );
        }
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-2.2, -1.6), vec2(2.66, 1.03)]);
    g
}

fn forester_potting_bench() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F0_E502);
    kit::bench(
        &mut g,
        &mut rng,
        vec3(0., 0., -0.22),
        Vec3::X,
        4.8,
        1.9,
        2.45,
    );
    for (x, h) in [(-1.45, 1.65), (0.05, 2.35), (1.5, 1.9)] {
        kit::planter(&mut g, &mut rng, vec3(x, 0., 2.23), 1.28, 0.96, h);
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.54, 0.92), vec2(1.55, -1.0)]);
    g
}

fn forester_water_butt() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00F0_E503);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-0.79, 0.27, -0.12),
        1.10,
        3.0,
        Mat::Water,
    );
    pail(&mut g, &mut rng, vec3(0.52, -0.78, -0.08));
    herb_tuft(&mut g, &mut rng, vec3(-1.47, -0.64, -0.1), 1.34);
    g
}

// ------------------------------------------------------------------ Sawmill

fn sawmill_planks() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x005A_0001);
    // Short spacers between lifts let air through the seasoning timber.
    for i in 0..3 {
        let z = i as f32 * 1.02;
        for x in [-2.18, 2.18] {
            kit::block(
                &mut g,
                Mat::Oak,
                0.9,
                vec3(x - 0.22, -1.74, if i == 0 { FOOT } else { z - 0.04 }),
                vec3(x + 0.22, 1.74, z + 0.18),
                0.06,
            );
        }
        // The freshly sawn faces are lighter than the bark and weathered skids.
        for j in 0..2 {
            for y in [-1.06, 0., 1.06] {
                let half = 3.28 - i as f32 * 0.14 + rng.range(-0.09, 0.09);
                let base = z + 0.18 + j as f32 * 0.42;
                kit::block(
                    &mut g,
                    Mat::Plank,
                    rng.range(1.22, 1.43),
                    vec3(-half, y - 0.5, base),
                    vec3(half, y + 0.5, base + 0.42),
                    0.08,
                );
            }
        }
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-2.0, -1.58), vec2(1.86, 1.62)]);
    g
}

fn sawmill_logs() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x005A_0002);
    // Full lengths on skids, chocked on either side.
    for x in [-1.85, 1.85] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.92,
            vec3(x - 0.22, -2.35, FOOT),
            vec3(x + 0.22, 2.35, 0.38),
            0.06,
        );
        for y in [-2.18, 2.18] {
            kit::rod(
                &mut g,
                Mat::Bark,
                Mat::Endgrain,
                1.,
                vec3(x, y, FOOT),
                vec3(x, y, 1.68),
                0.2,
                8,
            );
        }
    }
    for i in 0..3 {
        for j in 0..(3 - i) {
            let y = (j as f32 + 0.5 * i as f32 - 1.) * 1.32;
            let z = 1.04 + i as f32 * 1.14;
            let x = rng.range(-0.14, 0.14);
            kit::log(
                &mut g,
                &mut rng,
                vec3(x - 2.78, y, z),
                vec3(x + 2.78, y, z),
                0.66,
            );
        }
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.7, 2.18), vec2(1.55, -2.12)]);
    g
}

fn sawmill_blade_stand() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x005A_0003);
    // The spare hangs behind a post by its bore. The working saw has its own drive hub.
    let centre = vec3(0., 0., 2.62);
    kit::block(
        &mut g,
        Mat::Oak,
        1.12,
        vec3(-0.265, -0.62, FOOT),
        vec3(0.265, -0.09, 2.98),
        0.065,
    );
    kit::block(
        &mut g,
        Mat::Endgrain,
        0.80,
        vec3(-0.255, -0.61, 2.95),
        vec3(0.255, -0.10, 3.03),
        0.03,
    );
    let pin = centre - Vec3::Y * 0.92;
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Iron,
        1.,
        pin,
        centre + Vec3::Y * 0.28,
        0.12,
        8,
    );
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Steel,
        1.,
        pin + Vec3::Y * 0.06,
        pin + Vec3::Y * 0.31,
        0.22,
        8,
    );
    kit::ball(&mut g, Mat::Steel, 1.28, pin, 0.135, 0.95);

    // Short hooked teeth with a bright ground edge around both sides of the plate.
    g.one_part(|g| {
        let pitch = TAU / 16.;
        let tooth = [
            (0., 1.17),
            (0.25, 1.31),
            (0.60, 1.39),
            (0.70, 1.38),
            (0.73, 1.22),
            (0.84, 1.16),
            (1., 1.17),
        ];
        for i in 0..16 {
            let at = |(t, r): (f32, f32)| {
                let a = (i as f32 + t) * pitch;
                vec3(a.cos(), 0., a.sin()) * (0.86 * r)
            };
            for edge in tooth.windows(2) {
                let (a, b) = (at(edge[0]), at(edge[1]));
                let out = (b - a).cross(-Vec3::Y).normalize();
                let side = Vec3::Y * 0.045;
                g.face(
                    Mat::Steel,
                    0.8,
                    out,
                    &[
                        centre + a + side,
                        centre + b + side,
                        centre + b - side,
                        centre + a - side,
                    ],
                    &[Vec2::ZERO; 4],
                );
                for n in [-Vec3::Y, Vec3::Y] {
                    let (p, q) = if n.y < 0. { (a, b) } else { (b, a) };
                    let c = centre + n * 0.095;
                    let light = 1.34 + 0.095 * (2. * i as f32 * pitch).sin();
                    g.smooth(
                        Mat::Steel,
                        light,
                        &[n, (n + p * 0.30).normalize(), (n + q * 0.30).normalize()],
                        &[c, c + p * 0.94, c + q * 0.94],
                        &[Vec2::ZERO; 3],
                    );
                    let bevel = [
                        c + p * 0.94,
                        centre + p + n * 0.045,
                        centre + q + n * 0.045,
                        c + q * 0.94,
                    ];
                    g.face(
                        Mat::Steel,
                        1.42,
                        (n + out * 0.84).normalize(),
                        &bevel,
                        &[Vec2::ZERO; 4],
                    );
                }
            }
        }
    });
    tuft_ring(&mut g, &mut rng, &[vec2(-0.42, -0.38), vec2(0.32, -0.52)]);
    g
}

// ------------------------------------------------------------------ Hunter

/// A shank cut lengthwise. The rind runs round the full pear-shaped cut on both faces.
fn haunch(g: &mut Geo, top: Vec3, lean: f32, shade: f32) {
    let turn = Quat::from_rotation_z(lean) * Quat::from_rotation_y(lean * 0.56);
    let at = |x, y, z| top + turn * vec3(x, y, z);
    kit::rod(
        g,
        Mat::Bone,
        Mat::Bone,
        1.,
        top,
        at(0., 0., -0.61),
        0.115,
        7,
    );
    for x in [-0.125, 0.125] {
        kit::ball(g, Mat::Bone, 1., at(x, 0., -0.05), 0.15, 1.1);
    }
    kit::lathe(
        g,
        Mat::Bark,
        0.84,
        top,
        -Vec3::Z,
        &[(0.145, 0.15), (0.17, 0.23), (0.145, 0.29)],
        8,
    );
    let outline = [
        (-0.17, 1.13),
        (-0.29, 0.99),
        (-0.39, 0.63),
        (-0.64, 0.06),
        (-0.68, -0.25),
        (-0.59, -0.51),
        (-0.38, -0.68),
        (-0.05, -0.73),
        (0.29, -0.68),
        (0.53, -0.52),
        (0.63, -0.28),
        (0.62, 0.04),
        (0.41, 0.48),
        (0.26, 0.95),
        (0.18, 1.13),
    ];
    let c = at(0., 0., -1.54);
    for sign in [-1., 1.] {
        let n = turn * Vec3::Y * sign;
        let face = c + n * 0.32;
        let point = |i: usize| {
            let (x, z) = outline[i % outline.len()];
            turn * vec3(x, 0., z)
        };
        for i in 0..outline.len() {
            let (p, q) = if sign < 0. {
                (point(i), point(i + 1))
            } else {
                (point(i + 1), point(i))
            };
            let out = (q - p).cross(n).normalize();
            let flank = [c + p, c + q, face + q * 0.91, face + p * 0.91];
            g.face(
                Mat::Meat,
                shade * 0.82,
                (out + 0.22 * n).normalize(),
                &flank,
                &[Vec2::ZERO; 4],
            );
            let rim = [
                face + p * 0.75,
                face + p * 0.91,
                face + q * 0.91,
                face + q * 0.75,
            ];
            g.face(Mat::Bone, 1.15, n, &rim, &[Vec2::ZERO; 4]);
            g.face(
                Mat::Meat,
                shade,
                n,
                &[face, face + p * 0.75, face + q * 0.75],
                &[Vec2::ZERO; 3],
            );
        }
        // Tapered seams of fat separating the muscles, with no central ring.
        for (x, z, dx, dz, w) in [
            (-0.35, -0.31, 0.23, 0.32, 0.072),
            (-0.15, -0.03, 0.13, 0.41, 0.045),
            (-0.13, 0.01, 0.25, -0.13, 0.064),
            (0.11, -0.10, 0.14, -0.28, 0.06),
            (-0.06, -0.42, 0.10, 0.10, 0.058),
            (0.20, 0.10, 0.08, -0.12, 0.04),
        ] {
            let a = face + n * 0.012 + turn * vec3(x, 0., z);
            let d = turn * vec3(dx, 0., dz);
            let side = d.cross(n).normalize() * w;
            g.face(
                Mat::Pig,
                1.23,
                n,
                &[a, a + d * 0.46 + side, a + d, a + d * 0.52 - side],
                &[Vec2::ZERO; 4],
            );
        }
    }
}

fn hunter_game_rack() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00B0_7001);
    for x in [-2.42, 2.42] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.92,
            vec3(x - 0.21, -1.32, 0.25),
            vec3(x + 0.21, 1.32, 0.70),
            0.06,
        );
        for y in [-1.2, 1.2] {
            kit::strut(
                &mut g,
                Mat::Oak,
                vec3(x, y, -0.22),
                vec3(x, -y * 0.15, 5.85),
                Vec3::X * 1.6,
                0.54,
            );
        }
    }
    kit::log(
        &mut g,
        &mut rng,
        vec3(-2.95, 0., 5.3),
        vec3(2.95, 0., 5.3),
        0.28,
    );
    for (x, z, lean, shade) in [
        (-1.5, 4.25, -0.13, 1.04),
        (0., 4.09, 0.07, 0.95),
        (1.5, 4.31, 0.20, 1.09),
    ] {
        let top = vec3(x, 0., z);
        for y in [-0.27, 0.27] {
            kit::rope(
                &mut g,
                Mat::Wicker,
                vec3(x, y, 5.36),
                top - Vec3::Z * 0.23,
                0.075,
            );
        }
        kit::lathe(
            &mut g,
            Mat::Wicker,
            0.94,
            vec3(x, 0., 5.3),
            Vec3::X,
            &[(0.28, -0.10), (0.35, 0.), (0.28, 0.10)],
            10,
        );
        haunch(&mut g, top, lean, shade);
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-2.4, -1.15), vec2(2.45, 1.22)]);
    g
}

/// An uneven slice, cut on the bias so the marbling shows from the path.
/// The thicker edge is at the back. Smaller offcuts fill the basket.
fn steak(g: &mut Geo, base: Vec3, size: Vec3, yaw: f32) {
    let turn = Quat::from_rotation_z(yaw);
    let at = |x, y, z| base + turn * (vec3(x, y, z) * size);
    let cut = |x, y| at(x, y, 1. + 0.41 * y);
    let n = turn * vec3(0., -0.41 * size.z, size.y).normalize();
    let outline = [
        (-0.96, -0.38),
        (-0.74, -0.80),
        (-0.25, -0.98),
        (0.12, -0.85),
        (0.61, -0.79),
        (0.95, -0.46),
        (0.98, 0.04),
        (0.73, 0.36),
        (0.56, 0.77),
        (0.07, 0.98),
        (-0.47, 0.87),
        (-0.86, 0.54),
        (-1., 0.13),
    ];
    let edge = |j: usize| {
        let (x, y) = outline[j];
        let inset = if j < 4 { 0.75 } else { 0.82 };
        [
            at(x * 0.87, y * 0.87, 0.),
            at(x, y, 0.22),
            at(x, y, 0.84 + y * 0.41),
            cut(x * 0.93, y * 0.93),
            cut(x * inset, y * inset),
        ]
    };
    g.next_part();
    for i in 0..outline.len() {
        let (a, b) = (edge(i), edge((i + 1) % outline.len()));
        let out = (b[1] - a[1]).cross(Vec3::Z).normalize();
        for (k, mat, shade, normal) in [
            (0, Mat::Meat, 0.83, out - Vec3::Z * 0.5),
            (1, Mat::Meat, 1.04, out),
            (2, Mat::Bone, 0.96, out + n),
            (3, Mat::Bone, 1., n),
        ] {
            g.face(
                mat,
                shade,
                normal.normalize(),
                &[a[k], b[k], b[k + 1], a[k + 1]],
                &[Vec2::ZERO; 4],
            );
        }
        g.face(
            Mat::Meat,
            1.08,
            n,
            &[cut(0., 0.), a[4], b[4]],
            &[Vec2::ZERO; 3],
        );
    }
    let vein = |x, y| cut(x, y) + n * 0.008;
    for (x, y, u, v) in [
        (-0.49, -0.46, 0.05, 0.12),
        (0.01, 0.05, -0.19, 0.65),
        (0., 0.1, 0.58, -0.30),
    ] {
        let mid = vein((x + u) * 0.5, (y + v) * 0.5);
        let side = (vein(u, v) - vein(x, y)).cross(n) * 0.14;
        g.face(
            Mat::Pig,
            1.27,
            n,
            &[vein(x, y), mid + side, vein(u, v), mid - side],
            &[Vec2::ZERO; 4],
        );
    }
}

fn hunter_dressing_table() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00B0_7002);
    kit::bench(
        &mut g,
        &mut rng,
        vec3(0., 0., -0.2),
        Vec3::X,
        4.92,
        2.12,
        2.08,
    );
    for y in [-0.86, 0.86] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.9,
            vec3(-2.12, y - 0.16, 1.06),
            vec3(2.12, y + 0.16, 1.51),
            0.05,
        );
    }
    steak(
        &mut g,
        vec3(-1.51, -0.08, 1.88),
        vec3(0.76, 0.73, 0.44),
        -0.23,
    );
    steak(
        &mut g,
        vec3(-0.18, 0.08, 1.88),
        vec3(0.51, 0.65, 0.38),
        0.31,
    );
    let basket = vec3(1.28, 0., 1.88);
    harvest_basket(&mut g, basket, 0.85, 0.95);
    for (x, y, z, yaw, width) in [
        (-0.34, -0.22, 0.86, 0.4, 0.34),
        (0.25, -0.30, 0.89, -0.85, 0.29),
        (-0.29, 0.30, 0.88, 1.1, 0.31),
        (0.25, 0.28, 0.90, -1.2, 0.33),
        (-0.19, 0.01, 1.06, -0.52, 0.22),
        (0.25, 0.04, 1.08, 0.92, 0.18),
    ] {
        steak(&mut g, basket + vec3(x, y, z), vec3(width, 0.29, 0.21), yaw);
    }
    let handle = |a: f32| basket + vec3(0.82 * a.cos(), 0.17 * a.sin(), 0.91 + 0.72 * a.sin());
    for i in 0..10 {
        kit::rope(
            &mut g,
            Mat::Oak,
            handle(i as f32 * PI / 10.),
            handle((i + 1) as f32 * PI / 10.),
            0.072,
        );
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.52, 0.95), vec2(1.42, -1.12)]);
    g
}

fn hunter_packing() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00B0_7003);
    kit::crate_box(&mut g, &mut rng, vec3(-0.76, 0.2, -0.11), Vec3::X, 1.96);
    rope_coil(&mut g, vec3(-0.76, 0.2, 1.85), 0.69);
    creel_basket(&mut g, &mut rng, vec3(1.28, -0.22, -0.12), 0.93, 1.65);
    tuft_ring(&mut g, &mut rng, &[vec2(0.35, 1.25)]);
    g
}

// ------------------------------------------------------------------ Well

fn pail(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    // A flared stave wall with two narrow bands and a recessed water surface.
    let pitch = TAU / 10.;
    let profile = [(0.39, 0.), (0.51, 0.85), (0.45, 0.85), (0.44, 0.76)];
    for i in 0..10 {
        let a = i as f32 * pitch;
        kit::lathe_arc(
            g,
            Mat::Plank,
            kit::jitter(rng, 0.10) * 0.81,
            at,
            Vec3::Z,
            &profile,
            2,
            a,
            a + pitch - 0.04,
        );
        kit::lathe_arc(
            g,
            Mat::Bark,
            0.9,
            at,
            Vec3::Z,
            &profile,
            1,
            a + pitch - 0.04,
            a + pitch,
        );
    }
    kit::disc(g, Mat::Water, 1.4, at + Vec3::Z * 0.77, Vec3::Z, 0.45, 20);
    for (r, z) in [(0.41, 0.1), (0.49, 0.72)] {
        kit::lathe(
            g,
            Mat::Iron,
            1.18,
            at + Vec3::Z * z,
            Vec3::Z,
            &[
                (r - 0.03, -0.06),
                (r + 0.02, -0.05),
                (r + 0.04, 0.05),
                (r, 0.065),
            ],
            20,
        );
    }
    let bail = |angle: f32| at + vec3(0.52 * angle.cos(), 0., 0.74 + 0.66 * angle.sin());
    for i in 0..10 {
        kit::rod(
            g,
            Mat::Iron,
            Mat::Iron,
            1.2,
            bail(i as f32 * PI / 10.),
            bail((i + 1) as f32 * PI / 10.),
            0.045,
            6,
        );
    }
}

fn well_trough() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000E_1101);
    for x in [-1.94, 1.94] {
        kit::block(
            &mut g,
            Mat::Rock,
            1.1,
            vec3(x - 0.57, -1.52, FOOT),
            vec3(x + 0.57, 1.52, 0.72),
            0.15,
        );
    }
    // A broad water surface between two courses of boards, just below the rim.
    for z in [0.72, 1.32] {
        for y in [-1.19, 1.19] {
            kit::block(
                &mut g,
                Mat::Plank,
                kit::jitter(&mut rng, 0.09),
                vec3(-2.95, y - 0.12, z),
                vec3(2.95, y + 0.12, z + 0.60),
                0.05,
            );
        }
        for x in [-2.83, 2.83] {
            kit::block(
                &mut g,
                Mat::Oak,
                1.,
                vec3(x - 0.12, -1.07, z),
                vec3(x + 0.12, 1.07, z + 0.60),
                0.05,
            );
        }
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.88,
        vec3(-2.72, -1.08, 0.72),
        vec3(2.72, 1.08, 0.94),
        0.04,
    );
    // Light is sampled at vertices. Keep samples in the sun, away from the shaded corners.
    g.next_part();
    for x in [-2.72, -2.35, 2.35, 2.72].windows(2) {
        for y in [-1.08, -0.8, 0.8, 1.08].windows(2) {
            let uv = [
                vec2(x[0], y[0]),
                vec2(x[1], y[0]),
                vec2(x[1], y[1]),
                vec2(x[0], y[1]),
            ];
            g.face(Mat::Water, 1.65, Vec3::Z, &uv.map(|p| p.extend(1.90)), &uv);
        }
    }
    for x in [-2.16, 2.16] {
        for y in [-1.31, 1.31] {
            kit::block(
                &mut g,
                Mat::Iron,
                1.,
                vec3(x - 0.13, y - 0.06, 0.72),
                vec3(x + 0.13, y + 0.06, 1.92),
                0.03,
            );
            for z in [0.96, 1.66] {
                kit::ball(&mut g, Mat::Steel, 1., vec3(x, y * 1.04, z), 0.09, 1.);
            }
        }
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.41, -1.36), vec2(1.38, 1.36)]);
    g
}

fn well_pails() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000E_1102);
    kit::bench(
        &mut g,
        &mut rng,
        vec3(0., 0., -0.22),
        Vec3::X,
        4.65,
        1.85,
        1.72,
    );
    for x in [-1.51, -0.16] {
        pail(&mut g, &mut rng, vec3(x, 0., 1.50));
    }
    rope_coil(&mut g, vec3(1.40, 0., 1.50), 0.73);
    g
}

fn well_barrels() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x000E_1103);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-1.03, 0.38, -0.15),
        1.12,
        3.0,
        Mat::Water,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(1.03, -0.35, -0.12),
        0.98,
        2.56,
        Mat::Water,
    );
    herb_tuft(&mut g, &mut rng, vec3(-1.78, -0.61, -0.05), 1.04);
    g
}

// ------------------------------------------------------------------ Farm

/// A fan of bound stalks. The alternating ridges and valleys carry through the tie.
fn sheaf(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    let turn = rng.range(0., TAU);
    let folds = 12;
    let profile = [
        (0.88, 0.),
        (0.84, 0.1),
        (0.49, 0.45),
        (0.49, 0.53),
        (0.76, 0.75),
    ];
    for i in 0..folds {
        let shade = kit::jitter(rng, 0.065) * 1.22;
        for half in 0..2 {
            let ray = |j| {
                kit::round(turn + TAU * j as f32 / (2 * folds) as f32)
                    * if j % 2 == 0 { 0.95 } else { 1. }
            };
            let (a, b) = (ray(2 * i + half), ray(2 * i + half + 1));
            for pair in profile.windows(2) {
                let p = |d: Vec3, (r, z): (f32, f32)| at + d * r + Vec3::Z * (z * h);
                let face = [p(a, pair[0]), p(b, pair[0]), p(b, pair[1]), p(a, pair[1])];
                let normal = (face[1] - face[0]).cross(face[3] - face[0]).normalize();
                g.face(Mat::Hay, shade, normal, &face, &[Vec2::ZERO; 4]);
            }
        }
    }
    let waist = at + Vec3::Z * (0.49 * h);
    for dz in [-0.12, 0.12] {
        kit::lathe(
            g,
            Mat::Wicker,
            1.32,
            waist + Vec3::Z * dz,
            Vec3::Z,
            &[
                (0.45, -0.13),
                (0.56, -0.10),
                (0.61, 0.),
                (0.56, 0.10),
                (0.45, 0.13),
            ],
            12,
        );
    }
    // Two staggered rings of ears. Pairs of kernels splay to either side of the stem.
    for i in 0..12 {
        let inner = i >= 8;
        let dir = kit::round(turn + TAU * i as f32 / if inner { 4. } else { 8. });
        let axis = (Vec3::Z + dir * if inner { 0.10 } else { 0.245 }).normalize();
        let base = at
            + dir * if inner { 0.12 } else { 0.48 }
            + Vec3::Z * (h * if inner { 0.70 } else { 0.63 });
        let len = h * rng.range(0.29, 0.35);
        let shade = kit::jitter(rng, 0.055);
        kit::lathe(
            g,
            Mat::Hay,
            shade * 0.92,
            base,
            axis,
            &[
                (0.14, 0.),
                (0.21, len * 0.44),
                (0.14, len * 0.83),
                (0., len),
            ],
            5,
        );
        let across = axis.cross(dir).normalize();
        for j in 0..6 {
            let side = if j % 2 == 0 { across } else { -across };
            let foot = base + axis * (len * (0.14 + 0.10 * j as f32)) + dir * 0.105;
            let peak = foot + axis * 0.34 + side * 0.24;
            let mid = foot.lerp(peak, 0.5);
            let edge = (peak - foot).cross(dir).normalize() * 0.123;
            let face = [foot, mid + edge, peak, mid - edge];
            let crest = mid + dir * 0.11;
            for k in 0..4 {
                let (a, b) = (face[k], face[(k + 1) % 4]);
                let normal =
                    ((b - a).cross(crest - a).normalize() + dir * 1.6 + Vec3::Z * 0.45).normalize();
                g.face(
                    Mat::Hay,
                    shade * 1.2,
                    normal,
                    &[a, b, crest],
                    &[Vec2::ZERO; 3],
                );
            }
        }
    }
}

fn farm_sheaves() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00FA_4001);
    for (x, y, h) in [
        (-2.34, 0.21, 4.25),
        (-0.78, -0.12, 4.55),
        (0.78, 0.2, 4.43),
        (2.34, -0.12, 4.15),
    ] {
        sheaf(&mut g, &mut rng, vec3(x, y, -0.15), h);
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.52, -0.86), vec2(2.1, -0.55)]);
    g
}

fn farm_bales() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00FA_4002);
    for (x, z) in [(-1.46, -0.16), (1.46, -0.16), (0.28, 1.44)] {
        kit::hay_bale(
            &mut g,
            &mut rng,
            vec3(x, 0., z),
            Vec3::X,
            vec3(2.86, 2.25, 1.6),
        );
        // Uneven straw ends protrude from either side of the bindings.
        for side in [-1., 1.] {
            for i in 0..5 {
                let centre = vec3(x + side * 1.36, 0., z + 0.27 + i as f32 * 0.26);
                let half = vec3(rng.range(0.1, 0.18), rng.range(0.75, 1.), 0.15);
                kit::block(
                    &mut g,
                    Mat::Hay,
                    kit::jitter(&mut rng, 0.16),
                    centre - half,
                    centre + half,
                    0.09,
                );
            }
        }
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.72, 1.14), vec2(1.63, -1.12)]);
    g
}

fn farm_grain() -> Geo {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x00FA_4003);
    kit::sack(&mut g, &mut rng, vec3(-1.76, 0.14, -0.1), 0.84, 2.62);
    kit::sack(&mut g, &mut rng, vec3(-0.10, 0.2, -0.1), 0.8, 2.31);
    let at = vec3(1.59, -0.18, -0.1);
    harvest_basket(&mut g, at, 0.97, 1.4);
    kit::ball(&mut g, Mat::Wheat, 1., at + Vec3::Z * 1.22, 0.79, 0.58);
    for i in 0..43 {
        let d = 0.73 * (i as f32 / 43.).sqrt();
        let kernel = at + kit::round(i as f32 * 2.4) * d + Vec3::Z * (1.67 - 0.52 * d * d);
        kit::lathe(
            &mut g,
            Mat::Hay,
            kit::jitter(&mut rng, 0.18),
            kernel,
            Vec3::Z,
            &[(0.08, -0.10), (0.096, 0.), (0.055, 0.075), (0., 0.09)],
            5,
        );
    }
    tuft_ring(&mut g, &mut rng, &[vec2(-1.32, -0.86)]);
    g
}

// ------------------------------------------------------------------ Shared prop helpers

fn stump(g: &mut Geo, rng: &mut Rng, at: Vec2, r: f32, h: f32) {
    let base = at.extend(FOOT);
    kit::rod(
        g,
        Mat::Bark,
        Mat::Endgrain,
        kit::jitter(rng, 0.06),
        base,
        at.extend(h),
        r,
        9,
    );
    for k in 0..4 {
        let a = k as f32 * (TAU * 0.25) + rng.range(-0.3, 0.3);
        let dir = vec2(a.cos(), a.sin());
        kit::strut(
            g,
            Mat::Bark,
            (at + dir * (r * 1.28)).extend(-0.18),
            (at + dir * (r * 0.55)).extend(h * 0.42),
            Vec3::Z,
            r * 0.36,
        );
    }
}

/// Alternating willow courses around a dark wicker core, with a bound lip.
fn harvest_basket(g: &mut Geo, at: Vec3, r: f32, h: f32) {
    let radius = |t: f32| r * (0.72 + 0.27 * t + 0.08 * (PI * t).sin());
    kit::lathe(
        g,
        Mat::Bark,
        0.82,
        at,
        Vec3::Z,
        &[
            (r * 0.72, 0.),
            (r * 0.93, h * 0.6),
            (r * 0.96, h),
            (0., h * 0.86),
        ],
        16,
    );
    for row in 0..5 {
        let t = row as f32 * 0.18;
        let band = [
            (radius(t), t * h),
            (radius(t + 0.09) + 0.04, (t + 0.09) * h),
            (radius(t + 0.17), (t + 0.17) * h),
        ];
        for i in 0..16 {
            let a = TAU * (i as f32 + 0.5 * (row % 2) as f32) / 16.;
            let shade = if (i + row) % 2 == 0 { 0.76 } else { 1.04 };
            kit::lathe_arc(
                g,
                Mat::Wicker,
                shade,
                at,
                Vec3::Z,
                &band,
                1,
                a,
                a + TAU / 16.,
            );
        }
    }
    kit::lathe(
        g,
        Mat::Wicker,
        0.97,
        at + Vec3::Z * h,
        Vec3::Z,
        &[
            (r * 0.96, -0.14),
            (r * 1.06, -0.06),
            (r, 0.02),
            (r * 0.90, 0.),
        ],
        16,
    );
}

fn creel_basket(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32, h: f32) {
    let profile = [
        (r * 0.78, 0.0),
        (r * 0.96, h * 0.28),
        (r * 1.02, h * 0.68),
        (r * 0.92, h * 0.96),
        (r * 0.80, h),
        (r * 0.70, h * 0.86),
        (0.0, h * 0.82),
    ];
    kit::lathe(
        g,
        Mat::Sack,
        kit::jitter(rng, 0.06) * 0.92,
        at,
        Vec3::Z,
        &profile,
        10,
    );
    for f in [0.22, 0.58, 0.95] {
        let rr = r * if f > 0.8 { 0.96 } else { 1.04 };
        kit::lathe(
            g,
            Mat::Oak,
            0.92,
            at + Vec3::Z * (h * f),
            Vec3::Z,
            &[(rr, -0.055), (rr + 0.065, 0.0), (rr, 0.055)],
            10,
        );
    }
}

fn rope_coil(g: &mut Geo, at: Vec3, r: f32) {
    for (layer, scale) in [(0, 1.0f32), (1, 0.84), (2, 0.66)] {
        let rr = r * scale;
        let z = at.z + layer as f32 * 0.15 + 0.09;
        let n = 12;
        for i in 0..n {
            let a0 = i as f32 / n as f32 * TAU;
            let a1 = (i + 1) as f32 / n as f32 * TAU;
            let p0 = vec3(at.x + a0.cos() * rr, at.y + a0.sin() * rr, z);
            let p1 = vec3(at.x + a1.cos() * rr, at.y + a1.sin() * rr, z);
            kit::rope(g, Mat::Sack, p0, p1, 0.095);
        }
    }
}

fn oar(g: &mut Geo, foot: Vec3, support: Vec3, length: f32) {
    let dir = (support - foot).normalize();
    let top = foot + dir * length;
    let side = Vec3::Y.cross(dir).normalize();
    let face = dir.cross(side).normalize_or_zero();
    let neck = foot + dir * 1.92;
    kit::rod(g, Mat::Plank, Mat::Plank, 0.98, neck, top, 0.14, 6);
    kit::cuboid(
        g,
        Mat::Plank,
        1.0,
        foot - side * 0.42 - face * 0.09,
        dir * 2.05,
        side * 0.84,
        face * 0.18,
        0.04,
    );
}

fn cabbage(g: &mut Geo, rng: &mut Rng, at: Vec3, r: f32) {
    kit::ball(
        g,
        Mat::Shoot,
        kit::jitter(rng, 0.06),
        at + Vec3::Z * (r * 0.65),
        r * 0.78,
        0.85,
    );
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + rng.range(-0.2, 0.2);
        let dir = vec3(a.cos() * 0.78, a.sin() * 0.78, 0.62);
        kit::leaf_in(
            g,
            Mat::Leaf,
            kit::jitter(rng, 0.08),
            at + Vec3::Z * 0.06,
            dir,
            r * 1.50,
            r * 0.90,
        );
    }
}

fn herb_tuft(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + rng.range(-0.25, 0.25);
        let dir = vec3(a.cos() * 0.55, a.sin() * 0.55, 0.95);
        let mat = if i % 2 == 0 { Mat::Foliage } else { Mat::Leaf };
        kit::leaf_in(
            g,
            mat,
            kit::jitter(rng, 0.08),
            at,
            dir,
            h * rng.range(0.78, 1.12),
            0.32,
        );
    }
}

fn stone_chips(g: &mut Geo, rng: &mut Rng, centre: Vec2, r: f32) {
    for _ in 0..14 {
        let a = rng.range(0.0, TAU);
        let d = rng.range(0.18, r);
        let p = vec3(centre.x + a.cos() * d, centre.y + a.sin() * d, 0.0);
        let mat = if rng.range(0.0, 1.0) > 0.45 {
            Mat::Granite
        } else {
            Mat::Rock
        };
        let s = rng.range(0.28, 0.53);
        let turn = rng.range(0.0, TAU);
        kit::stone(g, rng, mat, p, vec3(s * 1.25, s, s * 0.55), turn);
    }
}

fn tuft_ring(g: &mut Geo, rng: &mut Rng, spots: &[Vec2]) {
    for &p in spots {
        let h = rng.range(0.68, 0.95);
        kit::tuft(g, rng, p.extend(0.0), h, 99.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_yard_cluster_is_finite_grounded_and_within_radius() {
        for cluster in Cluster::ALL {
            let geo = cluster.build();
            assert!(!geo.vertices.is_empty(), "{cluster:?} has no vertices");
            assert!(!geo.indices.is_empty(), "{cluster:?} has no indices");
            assert!(
                geo.vertices.len() < 12_000,
                "{cluster:?} too heavy: {} verts",
                geo.vertices.len()
            );
            let max_r = cluster.radius();
            for v in &geo.vertices {
                assert!(
                    v.position.is_finite(),
                    "{cluster:?} has non-finite vertex {:?}",
                    v.position
                );
                assert!(
                    v.position.z >= FOOT - 0.25,
                    "{cluster:?} dips too far underground: {}",
                    v.position.z
                );
                assert!(
                    v.position.z <= 7.2,
                    "{cluster:?} unexpectedly tall: {}",
                    v.position.z
                );
                let dist = v.position.truncate().length();
                assert!(
                    dist <= max_r,
                    "{cluster:?} exceeds declared radius {max_r:.2}: {dist:.2} at {:?}",
                    v.position
                );
            }
        }
    }
}
