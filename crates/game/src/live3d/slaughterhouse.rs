//! The slaughterhouse: a stone butchery with a half-timbered gable under a tiled roof, its gable
//! to the front-left with a wide arched opening, a domed stone smokehouse against its long side
//! and a butcher's sign, as in the painting it replaces.
//!
//! What it shows follows what it does (turns pigs into meat): hams hanging in the opening, a
//! fire smoking more in the smokehouse, a block with a cleaver and a cut of meat out front, and
//! a barrel of brine.
use super::ashlar::{self, End::Corner};
use super::kit::{self, Frame, Gable, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The house, in model units around the node: the ridge runs along x, the gable faces +x.
const X0: f32 = -6.8;
const X1: f32 = 3.4;
const Y0: f32 = -7.2;
const Y1: f32 = 1.4;
const EAVE: f32 = 7.0;
const STONE: f32 = 3.8;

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
    for (f, len, holes) in [
        (&front, wide, vec![arch]),
        (&side, deep, vec![]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        ashlar::wall(
            &mut g,
            &mut rng,
            f,
            [Corner(0.), Corner(len)],
            &[0., arch_z, 1.8, 2.8, STONE],
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (STONE, EAVE - 0.5), &holes);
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
    roof.build(&mut g, &mut rng);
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

/// A domed stone smokehouse at `at`: a ring of blocks, a dome of rough stone, an arched fire
/// mouth to the front glowing, a flue on top. Returns the fire (for the glow) and the flue's
/// mouth (for its smoke).
fn smokehouse(g: &mut Geo, rng: &mut Rng, at: Vec3) -> (Vec3, Vec3) {
    let r = 2.5;
    // Each bed ends on the same polygon as the start of the next. The
    // top course runs under the lip of the flue.
    let beds = [
        (r, 0.),
        (r, 0.86),
        (r, 1.72),
        (2.38, 2.6),
        (2.04, 3.36),
        (1.48, 3.97),
        (0.68, 4.35),
    ];
    let dome = ashlar::Ring {
        centre: at,
        facets: 24,
        mat: Mat::Limestone,
        cut: ashlar::Cut::Rough(ashlar::DEPTH),
    };
    let front = Frame::new(at + Vec3::X * r, Vec3::Y, Vec3::X);
    let spring = 1.35;
    let outer = 1.32;
    let opening = kit::Hole {
        u: (-outer, outer),
        z: (0., spring + outer),
    };
    for (row, pair) in beds.windows(2).enumerate() {
        let first = g.vertices.len();
        dome.course(g, rng, row, [pair[0], pair[1]], (row < 2).then_some(-2..2));
        if row == 2 {
            // Cut the bed over the mouth to a curve within the arch's
            // thickness. Keep its top level and its outer face on the dome.
            let [(r0, z0), (r1, z1)] = [pair[0], pair[1]];
            for v in &mut g.vertices[first..] {
                let p = v.position - at;
                if p.x <= 0. {
                    continue;
                }
                let radial = p.truncate().normalize();
                let y = r0 * radial.y;
                let cut = spring + (1.10_f32.powi(2) - y * y).max(0.).sqrt();
                let lift = (cut - z0).max(0.) * (z1 - p.z) / (z1 - z0);
                v.position += (radial * ((r1 - r0) / (z1 - z0))).extend(1.) * lift;
            }
        }
    }
    ashlar::arch(
        g,
        rng,
        &front,
        opening,
        1.72,
        Mat::Limestone,
        ashlar::Arch::Projecting(0.95),
    );
    front.boxed(g, Mat::Void, 1., opening.u, opening.z, (-1.52, -1.5), 0.);
    for u in [(-1., -0.86), (0.86, 1.)] {
        front.boxed(g, Mat::Void, 1., u, opening.z, (-1.5, -0.63), 0.);
    }
    front.boxed(
        g,
        Mat::Void,
        1.,
        (-0.86, 0.86),
        (2.21, 2.3),
        (-1.5, -0.63),
        0.,
    );
    // A dark hearth keeps the coals behind a dressed stone threshold.
    front.boxed(
        g,
        Mat::Rock,
        0.66,
        (-0.86, 0.86),
        (0., 0.24),
        (-1.5, -0.22),
        0.04,
    );
    front.boxed(
        g,
        Mat::Limestone,
        0.92,
        (-0.86, 0.86),
        (0., 0.32),
        (-0.24, 0.23),
        0.05,
    );
    let fire = front.at(0., 0.53, -0.9);
    kit::lathe(
        g,
        Mat::Ember,
        1.0,
        fire - Vec3::Z * 0.3,
        Vec3::Z,
        &[(0.66, 0.0), (0.45, 0.28), (0.0, 0.41)],
        10,
    );
    for s in [-0.4f32, 0.4] {
        kit::rod(
            g,
            Mat::Bark,
            Mat::Endgrain,
            0.7,
            fire + vec3(-0.5, s, -0.06),
            fire + vec3(0.5, -s * 0.5, 0.02),
            0.2,
            8,
        );
    }
    // Seat a shallow collar of six capstones in the sloping crown.
    // The flue starts inside the collar and keeps its open throat.
    let top = at + Vec3::Z * 4.3;
    let collar = ashlar::Ring {
        facets: 12,
        cut: ashlar::Cut::Rough(0.32),
        ..dome
    };
    collar.coping(g, &mut kit::own_stream(top), 4.46, 1.06, 0.54);
    let profile = [
        (0.75, 0.0),
        (0.71, 0.19),
        (0.6, 0.8),
        (0.72, 0.85),
        (0.72, 1.05),
        (0.45, 1.05),
        (0.45, 0.6),
    ];
    let first = g.vertices.len();
    kit::lathe(g, Mat::Limestone, 0.95, top, Vec3::Z, &profile, 24);
    // The lathe emits a vertical strip of quads per angular segment.
    // Follow each profile edge around the flue for continuous shadows.
    let stride = 4 * (profile.len() - 1);
    for edge in 0..profile.len() - 1 {
        g.light_courses.push(super::LightCourse {
            closed: true,
            faces: (first + 4 * edge..g.vertices.len())
                .step_by(stride)
                .collect(),
        });
    }
    kit::disc(g, Mat::Void, 1.0, top + Vec3::Z * 0.7, Vec3::Z, 0.45, 24);
    (fire + Vec3::Z * 0.3, top + Vec3::Z * 1.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smokehouse_arch_has_an_open_throat_and_no_square_shoulders() {
        let mut g = Geo::default();
        smokehouse(&mut g, &mut Rng::new(1), Vec3::ZERO);
        // Clear up through the spring and into the crown, above the logs.
        for (width, height) in [(0.8, 1.32), (0.36, 1.98)] {
            assert!(kit::clears(
                &g,
                vec3(1.55, -width, 0.85),
                vec3(2.85, width, height)
            ));
        }
        // Outside the dome, the keystone stands proud and the corners
        // above the jambs are empty.
        assert!(!kit::clears(
            &g,
            vec3(2.55, -0.1, 2.4),
            vec3(2.85, 0.1, 2.72)
        ));
        for y in [-1.22, 1.22] {
            assert!(kit::clears(
                &g,
                vec3(2.51, y - 0.06, 2.28),
                vec3(2.85, y + 0.06, 2.6)
            ));
        }
    }
}
