//! The bakery: a plastered cottage on a stone plinth, with dressed stone corners, under a
//! tiled gable roof with a stone chimney, and a domed bread oven built against its
//! front-right wall, as in the painting it replaces.
//!
//! What it shows follows what it does (flour and water in, bread out): flour sacks by the
//! window, a water barrel by the steps, loaves baking in the glowing mouth of the oven and a
//! basket of finished loaves in front of it. The door is shut; no bread lies about anywhere a
//! baker would not put it.
use super::kit::{self, DOOR_H, DOOR_W, EAVE, Frame, Gable, Hole, PLINTH, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

// The house, in model units around the node.
const X0: f32 = -5.0;
const X1: f32 = 5.8;
const Y0: f32 = -7.7;
const Y1: f32 = 1.6;
/// The oven's centre and radius, and the height of its hearth.
const OVEN: Vec2 = Vec2::new(-0.6, 4.62);
const OVEN_R: f32 = 3.15;
const HEARTH: f32 = 2.5;

const SACKS: usize = 4;

pub fn phase(flour: u32) -> f32 {
    (flour.min(SACKS as u32) as f32 + 0.5) / (SACKS + 1) as f32
}

pub fn model() -> Model {
    // The map shares sun and sky maps across poses, and both views share a
    // ground shadow. Only the permanent rack can cast into those maps.
    let mut m = build(0);
    m.poses = (0..=SACKS).map(|n| build(n).geo).collect();
    m
}

fn build(flour: usize) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xBA4E);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let (wide, deep) = (Y1 - Y0, X1 - X0);

    // The front: a serving hatch, then the arched door up two steps beside the oven.
    let window = Hole {
        u: (1.28, 4.04),
        z: (2.86, 5.64),
    };
    let (door_u, door_z) = (5.3, 1.65);
    let door = kit::arched_hole(door_u, door_z, DOOR_W, DOOR_H);

    // The back two walls, which the map never shows: the walk goes round.
    let back_holes = kit::back_wall(wide, (3.0, 5.5), None);
    let rear_holes = kit::back_wall(deep, (3.0, 5.5), Some(0.3));
    for (f, len, holes) in [
        (&front, wide, vec![window, door]),
        (&side, deep, vec![]),
        (&back, wide, back_holes.clone()),
        (&rear, deep, rear_holes.clone()),
    ] {
        // A stone plinth, cream plaster above, dressed stone up the corners.
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, PLINTH * 0.7),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (PLINTH * 0.7, EAVE - 0.5), &holes);
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (PLINTH * 0.7, EAVE - 0.55),
            &holes,
            Mat::Limestone,
        );
        // Oak wall plate under the eaves.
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
    // An open serving hatch, with the baker behind the cooling shelf.
    let (u, z) = (window.u.0, window.z.0);
    let (w, h) = (window.u.1 - u, window.z.1 - z);
    kit::frame(&mut g, &front, u, z, w, h, false);
    kit::room(&mut g, &front, u, z, w, h);
    g.station = Some(kit::Station {
        at: front.at(u + 1.34, z - 2.32, -0.30),
        outward: front.n,
    });
    let mut bread = Rng::new(0xB0A7);
    front.boxed(
        &mut g,
        Mat::Plank,
        1.,
        (u - 0.08, u + w + 0.08),
        (z - 0.12, z + 0.1),
        (-1.1, 0.32),
        0.04,
    );
    for centre in [u + 0.58, u + 1.38, u + 2.18] {
        kit::loaf(
            &mut g,
            &mut bread,
            Mat::Bread,
            front.at(centre, z + 0.12, -0.08),
            Vec3::X,
            0.93,
            0.37,
        );
    }
    kit::arched_door(&mut g, &mut rng, &front, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &front,
        door_u - 0.6,
        door_u + DOOR_W + 0.6,
        3,
        door_z / 3.0,
        0.72,
    );
    kit::awning(
        &mut g,
        &mut rng,
        &front,
        (door_u - 0.8, door_u + DOOR_W + 0.8),
        door_z + DOOR_H + 0.5,
        1.7,
        0.8,
    );

    // Roof: ridge along y, so the long slope faces the front-left; the chimney near the
    // right-hand end of the ridge.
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
        vec2((X0 + X1) * 0.5, -1.0),
        ridge - 2.0,
        ridge + 2.2,
        2.1,
        Mat::Limestone,
    );

    let mouth = oven(&mut g, &mut rng);

    // Flour by the window, water by the steps, bread out by the oven.
    // A stepped rack keeps the flour off damp ground. Use a separate stream so
    // delivering a sack never rearranges the loaves, barrel staves or garden.
    let mut cloth = Rng::new(0xF10A);
    for (x, h) in [(5.86, 0.88), (6.95, 0.33)] {
        for y in [-7.36, -4.58] {
            kit::block(
                &mut g,
                Mat::Oak,
                0.85,
                vec3(x, y, 0.),
                vec3(x + 1.08, y + 0.27, h - 0.18),
                0.04,
            );
        }
        kit::block(
            &mut g,
            Mat::Plank,
            1.,
            vec3(x, -7.55, h - 0.18),
            vec3(x + 1.09, -4.08, h),
            0.05,
        );
    }
    let slots = [
        (6.42, -6.84, 0.88),
        (6.42, -5.23, 0.88),
        (7.47, -6.48, 0.33),
        (7.47, -4.84, 0.33),
    ];
    for (x, y, z) in slots.into_iter().take(flour) {
        kit::sack(&mut g, &mut cloth, vec3(x, y, z), 0.57, 1.65);
    }
    kit::barrel(&mut g, &mut rng, vec3(7.1, 3.4, 0.0), 0.95, 2.4, Mat::Water);
    kit::bread_basket(&mut g, &mut rng, vec3(5.4, 5.8, 0.0), 1.6);

    kit::verge(&mut g, &mut rng, vec2(-4.4, 3.2), 1.53);
    kit::verge(&mut g, &mut rng, vec2(-4.45, 5.0), 0.88);
    kit::verge(&mut g, &mut rng, vec2(3.2, 2.3), 0.91);
    kit::verge(&mut g, &mut rng, vec2(-5.9, -6.3), 1.35);

    Model {
        geo: g,
        emitters: vec![(Emit::Smoke, smoke), (Emit::Glow, mouth)],
        spin: None,
        lamp: Some((mouth + Vec3::Z * 0.25, 0.58)),
        ..Default::default()
    }
}

/// The domed oven on a ring of stone blocks, its arched brick mouth turned to the front with
/// loaves baking inside, and a clay flue on top. Returns the mouth (for the glow).
fn oven(g: &mut Geo, rng: &mut Rng) -> Vec3 {
    let c = OVEN.extend(0.0);
    // Base: two courses of big blocks round a ring, then the hearth slab.
    let n = 13;
    let courses = 3;
    let ch = (HEARTH - 0.12) / courses as f32;
    for k in 0..courses {
        for i in 0..n {
            let a = (i as f32 + if k % 2 == 0 { 0.0 } else { 0.5 }) / n as f32 * TAU;
            let radial = vec3(a.cos(), a.sin(), 0.0);
            let tangent = vec3(-a.sin(), a.cos(), 0.0);
            let len = TAU * (OVEN_R + 0.1) / n as f32 - 0.08;
            let o = c + radial * (OVEN_R - 0.6) - tangent * (len * 0.5)
                + Vec3::Z * (k as f32 * ch + 0.02);
            kit::cuboid(
                g,
                Mat::Limestone,
                kit::jitter(rng, 0.07),
                o,
                tangent * len,
                radial * 0.8,
                Vec3::Z * (ch - 0.05),
                kit::BEVEL,
            );
        }
    }
    kit::lathe(
        g,
        Mat::Limestone,
        0.95,
        c,
        Vec3::Z,
        &[
            (OVEN_R + 0.1, HEARTH - 0.14),
            (OVEN_R + 0.1, HEARTH),
            (0.0, HEARTH),
        ],
        32,
    );

    // The dome, a little taller than round, with a lip at its foot, and the mouth cut out of
    // its lower part (turned towards the front).
    let r = OVEN_R - 0.2;
    let h = 3.8;
    let foot = HEARTH + 0.25;
    let m = vec3(1.0, 0.55, 0.0).normalize();
    let t = vec3(-m.y, m.x, 0.0);
    let arch_r = 1.5;
    let ring = 0.72;
    let dome = |s: f32| {
        (
            r * s.cos().max(0.0).powf(0.9),
            foot + h * s.sin().max(0.0).powf(1.1),
        )
    };
    let s_cut = ((arch_r + 0.05) / h).powf(1.0 / 1.1).asin();
    let mut lower = vec![(r + 0.1, HEARTH), (r + 0.1, foot - 0.03), (r, foot)];
    lower.extend((1..=4).map(|i| dome(s_cut * i as f32 / 4.0)));
    let upper: Vec<_> = (0..=10)
        .map(|i| dome(s_cut + (PI * 0.5 - s_cut) * i as f32 / 10.0))
        .collect();
    let (facing, gap) = (m.y.atan2(m.x), ((arch_r + 0.05) / r).asin());
    g.one_part(|g| {
        kit::lathe_arc(
            g,
            Mat::Clay,
            1.0,
            c,
            Vec3::Z,
            &lower,
            30,
            facing + gap,
            facing - gap + TAU,
        );
        kit::lathe(g, Mat::Clay, 1.0, c, Vec3::Z, &upper, 36);
    });
    // The chamber inside, dark, with the fire at the back and loaves on the hearth.
    let inner = r - 0.35;
    // The hearth floor glows with the heat.
    kit::disc(g, Mat::Ember, 0.62, c + Vec3::Z * foot, Vec3::Z, inner, 24);
    // Open towards the mouth as well, or its front face would hide what is inside.
    let inner_gap = ((arch_r + 0.05) / inner).min(1.0).asin();
    let chamber = [
        (inner, HEARTH + 0.01),
        (inner, foot + 1.0),
        (inner * 0.6, foot + 2.5),
        (0.0, foot + 2.9),
    ];
    kit::lathe_arc(
        g,
        Mat::Void,
        1.0,
        c,
        Vec3::Z,
        &chamber,
        24,
        facing + inner_gap,
        facing - inner_gap + TAU,
    );
    kit::cuboid(
        g,
        Mat::Ember,
        1.0,
        c - m * 0.6 - t * 1.1 + Vec3::Z * foot,
        m * 1.0,
        t * 2.2,
        Vec3::Z * 0.3,
        0.08,
    );
    for (i, s) in [-0.75f32, 0.05, 0.8].into_iter().enumerate() {
        let dir = (t * (0.9 + 0.1 * i as f32) + m * 0.3).normalize();
        kit::loaf(
            g,
            rng,
            Mat::HotBread,
            c + m * (r - 0.95 - 0.3 * (i % 2) as f32) + t * s + Vec3::Z * foot,
            dir,
            0.9,
            0.36,
        );
    }

    // Mouth: a stone arch round the opening, standing proud of the dome.
    let base = c + m * (r - 0.5) + Vec3::Z * foot;
    let pieces = 9;
    for i in 0..pieces {
        let (a0, a1) = (
            i as f32 / pieces as f32 * PI,
            (i + 1) as f32 / pieces as f32 * PI,
        );
        let mid = (a0 + a1) * 0.5;
        let radial = t * mid.cos() + Vec3::Z * mid.sin();
        let tangent = -t * mid.sin() + Vec3::Z * mid.cos();
        let len = (a1 - a0) * (arch_r + ring * 0.5) - 0.07;
        let o = base - m * 0.4 + radial * arch_r - tangent * (len * 0.5);
        kit::cuboid(
            g,
            Mat::Limestone,
            kit::jitter(rng, 0.06),
            o,
            m * 1.05,
            tangent * len,
            radial * ring,
            0.08,
        );
    }
    // A stone ledge under the mouth to draw the loaves out onto.
    let ledge = base + m * 0.55 - t * 1.6 - Vec3::Z * 0.4;
    kit::cuboid(
        g,
        Mat::Limestone,
        1.0,
        ledge,
        m * 0.75,
        t * 3.2,
        Vec3::Z * 0.4,
        kit::BEVEL,
    );

    // Flue: a clay pot on the crown of the dome.
    let top = c + Vec3::Z * (HEARTH + 0.25 + h - 0.15);
    kit::lathe(
        g,
        Mat::Clay,
        0.95,
        top,
        Vec3::Z,
        &[
            (0.7, 0.0),
            (0.62, 0.7),
            (0.72, 0.75),
            (0.72, 0.95),
            (0.45, 0.95),
            (0.45, 0.5),
        ],
        16,
    );
    kit::disc(g, Mat::Void, 1.0, top + Vec3::Z * 0.6, Vec3::Z, 0.45, 12);
    base + m * 0.2 + Vec3::Z * 0.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_visible_sack_for_each_unit_of_delivered_flour() {
        let building = model();
        let cap = sim::BuildingKind::Bakery
            .inputs()
            .iter()
            .find(|i| i.wares.contains(&sim::Ware::Flour))
            .unwrap()
            .cap;
        let n = building.poses.len();
        assert_eq!(n, cap as usize + 1);
        let empty = building.poses[0].vertices.len();
        assert_eq!(
            building.geo.vertices.len(),
            empty,
            "shared shadow caster must exclude flour"
        );
        let (view, _) = super::super::fit(&building.geo, super::super::VIEW, 1.5);
        let sack = building.poses[1].vertices.len() - empty;
        assert!(sack > 0);
        for count in 0..=cap {
            let frame = (phase(count) * n as f32) as usize;
            let pose = &building.poses[frame];
            assert_eq!(pose.vertices.len(), empty + count as usize * sack);
            assert!(
                pose.vertices
                    .iter()
                    .all(|v| view.project_point3(v.position).abs().max_element() < 1.),
                "sacks clipped by shared view"
            );
        }
        assert_eq!(phase(cap + 1), phase(cap));
    }

    #[test]
    fn smoke_comes_from_the_chimney_top() {
        let m = model();
        let (_, hi) = m.geo.bounds();
        let (_, smoke) = m.emitters.iter().find(|(k, _)| *k == Emit::Smoke).unwrap();
        assert!(smoke.z > EAVE && smoke.z < hi.z + 0.5, "{smoke}");
    }
}
