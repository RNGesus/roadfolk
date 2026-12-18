//! The brewery: a plastered brewhouse on a stone plinth under a tiled roof with a stone chimney,
//! its long side to the front-left with an arched door under an awning, and a great copper
//! kettle on a fired brick hearth at its front-right corner, as in the painting it replaces.
//!
//! What it shows follows what it does (brews beer from grain and water): sacks of grain by the
//! door, the kettle steaming over its fire with its pipe into the brewhouse, casks racked in the
//! open cellar door and on their sides out front waiting to go out, a tankard on the sign and
//! hops climbing the wall.
use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, PLINTH, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

// The brewhouse, in model units around the node: the ridge runs along y, the gable faces +y.
const X0: f32 = -7.0;
const X1: f32 = 2.4;
const Y0: f32 = -7.4;
const Y1: f32 = 1.2;
const EAVE: f32 = 7.6;
/// The kettle's hearth: centre and half size.
const HEARTH: Vec2 = Vec2::new(0.8, 4.4);
const HEARTH_HALF: f32 = 2.4;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xB2E3);
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let long = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let gable = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let window = Hole {
        u: (1.2, 3.2),
        z: (3.0, 5.2),
    };
    let (door_u, door_z) = (4.8, 1.2);
    let door = kit::arched_hole(door_u, door_z, DOOR_W, DOOR_H);
    let gwin = Hole {
        u: (2.0, 3.6),
        z: (4.2, 5.6),
    };
    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 5.2), None);
    let rear_holes = kit::back_wall(deep, (3.0, 5.2), Some(0.3));
    for (f, len, holes) in [
        (&long, wide, vec![window, door]),
        (&gable, deep, vec![gwin]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, PLINTH * 0.6),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (PLINTH * 0.6, EAVE - 0.5), &holes);
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (PLINTH * 0.6, EAVE - 0.55),
            &holes,
            Mat::Limestone,
        );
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
    kit::window(
        &mut g,
        &mut rng,
        &long,
        window.u.0,
        window.z.0,
        window.u.1 - window.u.0,
        window.z.1 - window.z.0,
    );
    kit::casement(
        &mut g,
        &gable,
        gwin.u.0,
        gwin.z.0,
        gwin.u.1 - gwin.u.0,
        gwin.z.1 - gwin.z.0,
    );
    // The door stands open on the cellar: casks racked on their sides inside.
    let deep = 3.2;
    kit::arched_opening(
        &mut g,
        &mut rng,
        &long,
        door_u,
        door_z,
        DOOR_W,
        DOOR_H,
        deep,
        Mat::Limestone,
    );
    for (u, z) in [(0.62, 0.0), (1.98, 0.0), (1.3, 1.22)] {
        let at = long.at(door_u + u, door_z + 0.66 + z, -deep + 0.1);
        kit::cask(&mut g, &mut rng, at, Vec3::X, 0.66, 1.9, Mat::Endgrain);
    }
    kit::steps(
        &mut g,
        &mut rng,
        &long,
        door_u - 0.6,
        door_u + DOOR_W + 0.6,
        3,
        door_z / 3.0,
        0.7,
    );
    kit::awning(
        &mut g,
        &mut rng,
        &long,
        (door_u - 0.8, door_u + DOOR_W + 0.8),
        door_z + DOOR_H + 0.5,
        1.7,
        0.8,
    );

    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: wide * 0.5,
        half_span: deep * 0.5,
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
        vec2((X0 + X1) * 0.5, -1.8),
        ridge - 2.0,
        ridge + 2.0,
        2.1,
        Mat::Limestone,
    );

    let (fire, steam) = kettle(&mut g, &mut rng);

    // Casks of beer racked in front of the brewhouse, their ends to the road; grain sacks by the
    // door; barrels by the kettle.
    rack(&mut g, &mut rng, vec3(X1 + 1.0, Y0 + 0.2, 0.0));
    kit::sack(&mut g, &mut rng, vec3(X1 + 1.0, Y1 - 0.2, 0.0), 0.95, 1.9);
    kit::sack(&mut g, &mut rng, vec3(X1 + 2.4, Y1 - 0.9, 0.0), 0.85, 1.7);
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(HEARTH.x + 4.4, HEARTH.y + 1.6, 0.0),
        1.0,
        2.2,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(HEARTH.x + 2.4, HEARTH.y + 2.2, 0.0),
        1.0,
        2.2,
        Mat::Plank,
    );
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-4.4, Y1 + 1.4, 0.0),
        1.0,
        2.2,
        Mat::Plank,
    );
    // A tankard on the sign, and hops climbing the corner.
    let sign = kit::sign(
        &mut g,
        &mut rng,
        vec3(X1 + 0.1, Y0 + 0.4, 7.0),
        Vec3::X,
        2.2,
        1.9,
    );
    for (face, n) in [sign, kit::sign_back(sign)] {
        tankard(&mut g, face + n * 0.05, n, 0.55);
    }
    hops(&mut g, &mut rng, vec3(X1 + 0.3, Y0 + 1.1, 0.0), 6.6);
    kit::bush(&mut g, &mut rng, vec3(X0 + 0.6, Y1 + 1.2, 0.0), 1.5);

    Model {
        geo: g,
        emitters: vec![
            (Emit::Smoke, smoke),
            (Emit::Steam, steam),
            (Emit::Glow, fire),
        ],
        ..Default::default()
    }
}

/// The kettle: a square hearth of coursed stone with an arched fire hole to the front, a copper
/// kettle sitting in it with a domed lid and a swan-neck pipe into the brewhouse. Returns the
/// fire (for the glow) and the top of the lid (for the steam).
fn kettle(g: &mut Geo, rng: &mut Rng) -> (Vec3, Vec3) {
    let h = 2.6;
    let (c, s) = (HEARTH, HEARTH_HALF);
    let faces = [
        Frame::new(vec3(c.x + s, c.y - s, 0.0), Vec3::Y, Vec3::X),
        Frame::new(vec3(c.x + s, c.y + s, 0.0), -Vec3::X, Vec3::Y),
        Frame::new(vec3(c.x - s, c.y + s, 0.0), -Vec3::Y, -Vec3::X),
        Frame::new(vec3(c.x - s, c.y - s, 0.0), Vec3::X, -Vec3::Y),
    ];
    let hole = kit::arched_hole(1.2, 0.2, 2.2, 1.9);
    for (i, f) in faces.iter().enumerate() {
        let holes = if i == 0 { vec![hole] } else { vec![] };
        kit::masonry(g, rng, f, 2.0 * s, (0.0, h), &holes, Mat::Limestone);
        kit::quoins(g, rng, f, 2.0 * s, (0.0, h), &holes, Mat::Limestone);
    }
    // The fire hole: an arch of stone, a dark firebox and the fire in it.
    kit::arched_opening(g, rng, &faces[0], 1.2, 0.2, 2.2, 1.9, 1.6, Mat::Limestone);
    let fire = faces[0].at(2.3, 0.5, -0.9);
    kit::lathe(
        g,
        Mat::Ember,
        1.0,
        fire - Vec3::Z * 0.25,
        Vec3::Z,
        &[(0.8, 0.0), (0.45, 0.35), (0.0, 0.5)],
        10,
    );
    // The hearth top, and the copper kettle sitting in it: a fat pot, a rolled rim, a domed lid.
    kit::block(
        g,
        Mat::Limestone,
        0.95,
        vec3(c.x - s - 0.2, c.y - s - 0.2, h),
        vec3(c.x + s + 0.2, c.y + s + 0.2, h + 0.35),
        kit::BEVEL,
    );
    let base = c.extend(h + 0.3);
    let r = s * 0.88;
    kit::lathe(
        g,
        Mat::Copper,
        1.0,
        base,
        Vec3::Z,
        &[
            (r * 0.7, 0.0),
            (r * 0.95, 0.5),
            (r, 1.2),
            (r * 0.92, 2.0),
            (r * 0.8, 2.3),
            (r * 0.84, 2.45),
            (r * 0.78, 2.5),
        ],
        28,
    );
    kit::lathe(
        g,
        Mat::Copper,
        0.85,
        base + Vec3::Z * 2.45,
        Vec3::Z,
        &[
            (r * 0.78, 0.0),
            (r * 0.7, 0.5),
            (r * 0.45, 1.0),
            (0.3, 1.25),
            (0.3, 1.5),
            (0.0, 1.55),
        ],
        24,
    );
    for t in [0.9, 1.85] {
        kit::lathe(
            g,
            Mat::Iron,
            1.0,
            base,
            Vec3::Z,
            &[
                (r * if t < 1.0 { 0.99 } else { 0.95 } + 0.05, t - 0.1),
                (r * if t < 1.0 { 1.0 } else { 0.95 } + 0.06, t + 0.1),
            ],
            28,
        );
    }
    // The swan neck: up from the lid, over and down into the brewhouse wall.
    let pts = [
        base + Vec3::Z * 3.8,
        base + vec3(-0.25, -0.35, 4.6),
        base + vec3(-0.7, -1.2, 5.0),
        base + vec3(-0.9, -2.2, 4.9),
        vec3(c.x - 0.9, Y1 - 0.1, base.z + 4.5),
    ];
    for w in pts.windows(2) {
        kit::rod(g, Mat::Copper, Mat::Copper, 0.95, w[0], w[1], 0.26, 8);
    }
    (fire + Vec3::Z * 0.3, base + Vec3::Z * 4.1)
}

/// Casks of beer on their sides in a timber rack at `at` (its back corner, against the wall), ends
/// out along +x: three below and two laid in the hollows over them.
fn rack(g: &mut Geo, rng: &mut Rng, at: Vec3) {
    let (r, len) = (0.95, 2.3);
    for x in [0.35, len - 0.55] {
        kit::block(
            g,
            Mat::Oak,
            kit::jitter(rng, 0.05),
            at + vec3(x, 0.0, 0.0),
            at + vec3(x + 0.45, 5.9, 0.42),
            kit::BEVEL,
        );
    }
    let lay = |g: &mut Geo, rng: &mut Rng, y: f32, z: f32| {
        kit::cask(g, rng, at + vec3(0.0, y, z), Vec3::X, r, len, Mat::Plank);
    };
    for k in 0..3 {
        lay(g, rng, 1.0 + k as f32 * 1.95, 0.42 + r);
    }
    for k in 0..2 {
        lay(g, rng, 1.97 + k as f32 * 1.95, 0.42 + r + 1.65);
    }
}

/// A tankard with a head of foam on a sign's face at `at`, facing `n`, `s` across its body.
fn tankard(g: &mut Geo, at: Vec3, n: Vec3, s: f32) {
    let side = Vec3::Z.cross(n).normalize();
    let base = at - Vec3::Z * s * 1.1 - side * s * 0.2;
    kit::cuboid(
        g,
        Mat::Ochre,
        1.0,
        base - side * s,
        side * s * 2.0,
        n * 0.2,
        Vec3::Z * s * 1.9,
        0.05,
    );
    for z in [0.25, 1.45] {
        kit::cuboid(
            g,
            Mat::Iron,
            1.0,
            base - side * (s + 0.05) + Vec3::Z * s * z + n * 0.02,
            side * (s * 2.0 + 0.1),
            n * 0.22,
            Vec3::Z * 0.14,
            0.0,
        );
    }
    // The foam, heaped over the rim.
    for (u, r) in [(-0.6f32, 0.42f32), (0.0, 0.5), (0.6, 0.42)] {
        kit::lathe(
            g,
            Mat::Plaster,
            1.05,
            base + Vec3::Z * s * 1.9 + side * (s * u) + n * 0.12,
            n,
            &[(r, 0.0), (r * 0.7, 0.14), (0.0, 0.18)],
            10,
        );
    }
    // The handle.
    let h0 = base + side * s + Vec3::Z * s * 0.5 + n * 0.1;
    let h1 = base + side * s + Vec3::Z * s * 1.5 + n * 0.1;
    let o = side * s * 0.6;
    for (a, b) in [(h0, h0 + o), (h0 + o, h1 + o), (h1 + o, h1)] {
        kit::rod(g, Mat::Ochre, Mat::Ochre, 0.9, a, b, 0.1, 5);
    }
}

/// A hop vine climbing from `at` up a wall corner to `h`: a twisting stem with clumps of leaves
/// and pale green cones hanging from it.
fn hops(g: &mut Geo, rng: &mut Rng, at: Vec3, h: f32) {
    let n = 7;
    let mut prev = at;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let p = at + vec3(0.25 * (t * 9.0).sin(), 0.25 * (t * 7.0).cos(), h * t);
        kit::rod(g, Mat::Bark, Mat::Bark, 1.0, prev, p, 0.08, 4);
        let r = 0.55 + 0.25 * rng.range(0.0, 1.0);
        kit::ball(
            g,
            Mat::Leaf,
            kit::jitter(rng, 0.1) * 0.85,
            p + vec3(0.2, if i % 2 == 0 { 0.35 } else { -0.35 }, 0.0),
            r,
            0.8,
        );
        if i % 2 == 1 {
            let cone = p + vec3(0.6, 0.0, -0.4);
            kit::lathe(
                g,
                Mat::Hay,
                1.1,
                cone - Vec3::Z * 0.35,
                Vec3::Z,
                &[(0.0, 0.0), (0.22, 0.15), (0.24, 0.4), (0.0, 0.62)],
                6,
            );
        }
        prev = p;
    }
}
