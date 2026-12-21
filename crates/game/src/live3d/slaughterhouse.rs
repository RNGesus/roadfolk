//! The slaughterhouse: a stone butchery with a half-timbered gable under a tiled roof, its gable
//! to the front-left with a wide arched opening, a domed stone smokehouse against its long side
//! and a butcher's sign, as in the painting it replaces.
//!
//! What it shows follows what it does (turns pigs into meat): hams hanging in the opening, a
//! fire smoking more in the smokehouse, a block with a cleaver and a cut of meat out front, and
//! a barrel of brine.
use super::kit::{self, Frame, Gable, WALL};
use super::{Emit, Geo, Mat, Model, Rng, stonework};
use macroquad::prelude::*;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.8;
const X1: f32 = 3.4;
const Y0: f32 = -7.2;
const Y1: f32 = 1.4;
const EAVE: f32 = 7.0;
const STONE: f32 = 3.8;
/// The size of the roof tiles against the usual ones: about those of the headquarters' turrets,
/// small enough for these short slopes to show their courses.
const TILES: f32 = 0.72;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x51A6);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (arch_u, arch_z, arch_w, arch_h) = (2.2, 0.8, 4.2, 4.6);
    let arch = kit::arched_hole(arch_u, arch_z, arch_w, arch_h);
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (4.2, 6.0), None);
    let rear_holes = kit::back_wall(deep, (4.2, 6.0), Some(0.3));
    let walls = [
        (&front, wide, vec![arch]),
        (&side, deep, vec![]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ];
    kit::masonry(&mut g, &mut rng, &walls, (0.0, STONE), Mat::Limestone);
    for (f, len, holes) in walls {
        // Lit in between its shaded corners too, or it breaks off darker than over the arch.
        let band = (STONE, EAVE - 0.5);
        kit::plaster_with_light_samples(&mut g, &mut rng, f, len, band, &holes, 0.6);
        kit::half_timber(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.04),
            (-0.05, len + 0.05),
            (EAVE - 0.55, EAVE),
            (-WALL, 0.14),
            kit::BEVEL,
        );
    }
    kit::dress(&mut g, &mut rng, &back, &back_holes, true);
    kit::dress(&mut g, &mut rng, &rear, &rear_holes, true);
    kit::arched_opening(
        &mut g,
        &mut rng,
        &front,
        arch_u,
        arch_z,
        arch_w,
        arch_h,
        2.6,
        Mat::Limestone,
        STONE,
    );
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        arch_u - 0.6,
        arch_u + arch_w + 0.6,
        2,
        arch_z * 0.5,
        0.75,
    );
    // Hams hanging from a rail across the opening.
    let rail_z = arch_z + arch_h - 1.5;
    front.boxed(
        &mut g,
        Mat::Oak,
        0.9,
        (arch_u + 0.1, arch_u + arch_w - 0.1),
        (rail_z, rail_z + 0.3),
        (-0.75, -0.45),
        0.05,
    );
    for k in 0..3 {
        let u = arch_u + 0.95 + k as f32 * 1.15;
        let hook = front.at(u, rail_z, -0.6);
        kit::rope(&mut g, Mat::Iron, hook, hook - Vec3::Z * 0.5, 0.05);
        ham(
            &mut g,
            &mut rng,
            hook - Vec3::Z * 0.45,
            2.0 + 0.2 * (k % 2) as f32,
        );
    }

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::X,
        half_len: deep * 0.5,
        half_span: wide * 0.5,
        eave: EAVE,
        tile: Mat::Tile,
    };
    roof.build_finer(&mut g, &mut rng, TILES);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);
    let ridge = roof.ridge_z();
    let smoke = kit::chimney(
        &mut g,
        &mut rng,
        vec2(X0 + 2.6, Y1 - 2.0),
        ridge - 2.6,
        ridge + 1.4,
        2.1,
        Mat::Limestone,
    );

    // The smokehouse against the long wall, its fire mouth to the front.
    let (fire, puff) = smokehouse(&mut g, &mut rng, vec3(0.4, Y1 + 3.3, 0.0));

    // The butcher's sign off the long wall by the corner, as painted, where it leaves the hams
    // in view: a cleaver on its board.
    let sign = kit::sign(
        &mut g,
        &mut rng,
        vec3(X1 - 0.5, Y1 + 0.1, 6.6),
        Vec3::Y,
        2.6,
        1.7,
    );
    for (face, n) in [sign, kit::sign_back(sign)] {
        let along = Vec3::Z.cross(n).normalize();
        // A deep blade with a bellied edge and a nicked top corner, its handle to the right.
        let blade = [
            (-0.95, -0.28),
            (-0.6, -0.5),
            (-0.1, -0.56),
            (0.2, -0.46),
            (0.2, 0.36),
            (-0.72, 0.42),
            (-0.95, 0.2),
        ];
        let at = face - n * 0.02;
        kit::plate(&mut g, Mat::Steel, 1.0, at, (along, Vec3::Z), &blade, 0.1);
        // The ground edge, brighter than the flat.
        let edge = [
            (-0.95, -0.28),
            (-0.6, -0.5),
            (-0.1, -0.56),
            (0.2, -0.46),
            (0.2, -0.28),
            (-0.1, -0.36),
            (-0.6, -0.3),
        ];
        kit::plate(
            &mut g,
            Mat::Steel,
            1.35,
            at - Vec3::Z * 0.4,
            (along, Vec3::Z),
            &edge.map(|(a, b)| (a, b + 0.4)),
            0.12,
        );
        kit::cuboid(
            &mut g,
            Mat::Endgrain,
            1.0,
            face + along * 0.2 + Vec3::Z * 0.04,
            along * 0.78,
            Vec3::Z * 0.27,
            n * 0.14,
            0.04,
        );
    }

    // The block with a cleaver and a cut of meat, a barrel of brine beside it.
    let block = vec3(X1 + 2.4, Y0 + 1.8, 0.0);
    kit::bench(&mut g, &mut rng, block, Vec3::Y, 2.8, 1.8, 1.9);
    kit::cuboid(
        &mut g,
        Mat::Meat,
        1.0,
        block + vec3(-0.4, -0.9, 1.9),
        Vec3::Y * 1.0,
        Vec3::X * 0.8,
        Vec3::Z * 0.35,
        0.12,
    );
    kit::cuboid(
        &mut g,
        Mat::Bone,
        1.0,
        block + vec3(-0.35, -0.95, 2.0),
        Vec3::Y * 0.12,
        Vec3::X * 0.7,
        Vec3::Z * 0.22,
        0.04,
    );
    kit::cuboid(
        &mut g,
        Mat::Steel,
        1.0,
        block + vec3(-0.2, 0.3, 1.9),
        Vec3::Y * 0.9,
        Vec3::X * 0.6,
        Vec3::Z * 0.06,
        0.02,
    );
    kit::rod(
        &mut g,
        Mat::DarkWood,
        Mat::DarkWood,
        1.0,
        block + vec3(0.1, 1.2, 1.98),
        block + vec3(0.1, 2.0, 1.98),
        0.1,
        5,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(X1 + 2.0, Y0 + 4.6, 0.0),
        0.9,
        2.1,
        Mat::Water,
    );
    kit::shrub(&mut g, &mut rng, vec3(X0 + 0.8, Y1 + 1.3, 0.0), 1.4);
    kit::shrub(&mut g, &mut rng, vec3(X1 + 0.6, Y0 + 0.5, 0.0), 1.0);

    Model {
        geo: g,
        emitters: vec![
            (Emit::Smoke, smoke),
            (Emit::Smoke, puff),
            (Emit::Glow, fire),
        ],
        ..Default::default()
    }
}

/// A ham hanging from `at`: a plump pear of meat with a pale knuckle bone and a tie of cord.
fn ham(g: &mut Geo, rng: &mut Rng, at: Vec3, len: f32) {
    let shade = kit::jitter(rng, 0.06);
    kit::lathe(
        g,
        Mat::Meat,
        shade,
        at - Vec3::Z * len,
        Vec3::Z,
        &[
            (0.0, 0.0),
            (0.5, 0.15),
            (0.62, len * 0.35),
            (0.45, len * 0.7),
            (0.2, len * 0.88),
            (0.0, len * 0.9),
        ],
        10,
    );
    kit::rod(
        g,
        Mat::Bone,
        Mat::Bone,
        1.0,
        at - Vec3::Z * (len * 0.92),
        at,
        0.14,
        6,
    );
    kit::lathe(
        g,
        Mat::Sack,
        1.0,
        at - Vec3::Z * (len * 0.86),
        Vec3::Z,
        &[(0.24, 0.0), (0.24, 0.16)],
        8,
    );
}

/// A domed stone smokehouse at `at`: fitted rings of whole stones closing in from the ground to
/// a flue, an arched fire mouth of cut stone standing out to the front. Returns the fire (for
/// the glow) and the flue's mouth (for its smoke).
fn smokehouse(g: &mut Geo, rng: &mut Rng, at: Vec3) -> (Vec3, Vec3) {
    let (r, base, rise) = (2.45, 1.7, 2.75);
    // The mouth: half its width, its springing line, the breadth of its stones and how far out
    // its face stands.
    let (half, spring, ring, face) = (1.0, 1.35, 0.6, r + 0.2);
    let dome = |s: f32| (r * s.cos(), base + rise * s.sin());
    let beds = [
        (r, 0.0),
        (r, base * 0.5),
        dome(0.0),
        dome(0.33),
        dome(0.66),
        dome(0.97),
        dome(1.24),
    ];
    // The rings are cut to the middle of the arch stones, which stand over their ends.
    let behind = half + ring * 0.5;
    // The ring that starts above the opening needs no cut: it closes over the crown.
    let gap = |z: f32| {
        if z >= spring + half {
            return 0.0;
        }
        let over = (z - spring).max(0.0);
        (behind * behind - over * over).max(0.0).sqrt()
    };
    let counts = [11, 11, 11, 10, 9, 7];
    let stone = (Mat::Limestone, 1.0);
    stonework::rings(g, rng, stone, at, &beds, &counts, 0.6, base, gap);

    // The arch stands before a second one that runs back into the dome, which closes round it.
    let f = Frame::new(at + Vec3::X * face, Vec3::Y, Vec3::X);
    let mouth = (-half, 0.0, 2.0 * half, spring + half);
    stonework::arch(g, rng, &f, mouth, ring, Mat::Limestone, 0.6, None);
    let behind = Frame::new(f.at(0.0, 0.0, -0.6), f.u, f.n);
    stonework::arch(
        g,
        rng,
        &behind,
        mouth,
        ring - 0.12,
        Mat::Limestone,
        1.0,
        None,
    );
    // Dark inside, and a hearth stone across the foot of the mouth.
    let inside = [(r - 0.62, 0.0), (r - 0.62, base), (0.0, base + 1.6)];
    kit::lathe(g, Mat::Void, 1.0, at, Vec3::Z, &inside, 16);
    let sill = (-half + 0.03, half - 0.03);
    f.boxed(
        g,
        Mat::Limestone,
        0.86,
        sill,
        (0.0, 0.34),
        (-1.3, 0.12),
        kit::BEVEL,
    );

    // Glowing embers and logs in the mouth.
    let fire = f.at(0.0, 0.34, -0.55);
    let embers = [(0.75, 0.0), (0.45, 0.32), (0.0, 0.45)];
    kit::lathe(g, Mat::Ember, 1.0, fire, Vec3::Z, &embers, 10);
    for s in [-0.4f32, 0.4] {
        let (a, b) = (vec3(-0.4, s, 0.34), vec3(0.45, -s * 0.5, 0.4));
        kit::rod(
            g,
            Mat::Bark,
            Mat::Endgrain,
            0.7,
            fire + a,
            fire + b,
            0.18,
            8,
        );
    }

    // The flue: a stone collar on the last ring, and its pot.
    let top = at + Vec3::Z * dome(1.2).1;
    let collar = [(0.98, -0.1), (0.98, 0.3)];
    stonework::rings(g, rng, stone, top, &collar, &[7], 0.5, 9.0, |_| 0.0);
    kit::lathe(
        g,
        Mat::Limestone,
        0.95,
        top,
        Vec3::Z,
        &[
            (0.7, 0.2),
            (0.56, 0.95),
            (0.7, 1.0),
            (0.7, 1.22),
            (0.44, 1.22),
            (0.44, 0.7),
        ],
        12,
    );
    kit::disc(g, Mat::Void, 1.0, top + Vec3::Z * 0.85, Vec3::Z, 0.45, 12);
    (fire + Vec3::Z * 0.2, top + Vec3::Z * 1.25)
}
