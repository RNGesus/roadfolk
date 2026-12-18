//! The Works office: a tidy half-timbered clerk's cabin under a grey-blue slate roof, crowned by
//! an open ridge bell cupola with a gold bell, slate cap, and crimson banner pennant, plus a
//! roofed roadside slate notice board pinned with supply slips beside the front door.

use super::kit::{self, DOOR_H, DOOR_W, Frame, Gable, Hole, WALL};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

const X0: f32 = -5.6;
const X1: f32 = 4.4;
const Y0: f32 = -5.6;
const Y1: f32 = 3.8;
const EAVE: f32 = 7.8;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x50F1);
    let (deep, long) = (X1 - X0, Y1 - Y0);

    let front_r = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let front_l = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let back_l = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let back_r = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);

    let (door_u, door_z) = (1.4, 0.70);
    let door = Hole {
        u: (door_u - 0.32, door_u + DOOR_W + 0.32),
        z: (0.0, door_z + DOOR_H + 0.42),
    };
    let win_l = Hole {
        u: (2.6, 5.2),
        z: (3.0, 5.4),
    };
    let back_l_holes = kit::back_wall(long, (3.0, 5.0), None);
    let back_r_holes = kit::back_wall(deep, (3.0, 5.0), None);

    let footing = 1.4;
    for (f, len, holes) in [
        (&front_r, deep, vec![door]),
        (&front_l, long, vec![win_l]),
        (&back_l, long, back_l_holes.clone()),
        (&back_r, deep, back_r_holes.clone()),
    ] {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, footing),
            &holes,
            Mat::Limestone,
        );
        kit::plaster(&mut g, &mut rng, f, len, (footing, EAVE - 0.55), &holes);
        kit::half_timber(&mut g, &mut rng, f, len, (footing, EAVE - 0.55), &holes);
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

    kit::door(&mut g, &mut rng, &front_r, door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &front_r,
        door_u - 0.45,
        door_u + DOOR_W + 0.45,
        2,
        door_z * 0.5,
        1.0,
    );
    // The clerk serves the outdoor writing bench through an open window.
    let (u, z) = (win_l.u.0, win_l.z.0);
    let (w, h) = (win_l.u.1 - u, win_l.z.1 - z);
    kit::frame(&mut g, &front_l, u, z, w, h, false);
    kit::room(&mut g, &front_l, u, z, w, h);
    kit::shutters(&mut g, &mut rng, &front_l, u, z, w, h);
    front_l.boxed(
        &mut g,
        Mat::Plank,
        1.,
        (u - 0.3, u + w + 0.3),
        (z - 0.2, z),
        (-0.4, 0.44),
        kit::BEVEL,
    );
    g.station = Some(kit::Station {
        at: front_l.at(u + 1.28, 0.51, -0.3),
        outward: front_l.n,
    });
    kit::dress(&mut g, &mut rng, &back_l, &back_l_holes, true);
    kit::dress(&mut g, &mut rng, &back_r, &back_r_holes, true);

    // Slate gable roof — crisp civic look, ridge along Y.
    let roof = Gable {
        centre: vec2((X0 + X1) * 0.5, (Y0 + Y1) * 0.5),
        ridge: Vec3::Y,
        half_len: long * 0.5,
        half_span: deep * 0.5,
        eave: EAVE,
        tile: Mat::Slate,
    };
    roof.build(&mut g, &mut rng);
    roof.gable_end(&mut g, &mut rng, 1.0);
    roof.gable_end(&mut g, &mut rng, -1.0);

    // Ridge bell cupola (oak belfry, hanging gold bell, miniature slate cap) topped with a
    // crimson swallowtail banner pennant so the office stands out from map and street level.
    g.roof_top(|g| {
        let cx = roof.centre.x;
        let cy = roof.centre.y;
        let ridge_z = roof.ridge_z();
        // Ridge rolls reach `ridge_z + TILE_T + 0.15 + 0.78` (= ridge_z + 1.68) with radius 0.78.
        // Keep the cupola base wider than the ridge roll (`cw = 1.35`) and place the belfry sill
        // bottom (`z_sill - 0.16 = ridge_z + 1.80`) cleanly above the ridge crest without grazing.
        let cw = 1.35;
        let z_base = ridge_z - 0.90;
        let z_sill = ridge_z + 1.96;
        let z_eave = z_sill + 2.96;

        // Saddle pedestal straddling the slate ridge and oak sill ledge.
        kit::cuboid(
            g,
            Mat::Plank,
            0.9,
            vec3(cx - cw, cy - cw, z_base),
            Vec3::X * (cw * 2.0),
            Vec3::Y * (cw * 2.0),
            Vec3::Z * (z_sill - z_base - 0.12),
            kit::BEVEL,
        );
        let sill = cw + 0.16;
        kit::cuboid(
            g,
            Mat::Oak,
            0.94,
            vec3(cx - sill, cy - sill, z_sill - 0.16),
            Vec3::X * (sill * 2.0),
            Vec3::Y * (sill * 2.0),
            Vec3::Z * 0.28,
            kit::BEVEL,
        );

        // Open four-post oak belfry with top lintel beams and bell yoke beam.
        let post_off = cw - 0.18;
        let pw = 0.30;
        for sx in [-1.0f32, 1.0] {
            for sy in [-1.0f32, 1.0] {
                kit::cuboid(
                    g,
                    Mat::Oak,
                    kit::jitter(&mut rng, 0.04),
                    vec3(
                        cx + sx * post_off - pw * 0.5,
                        cy + sy * post_off - pw * 0.5,
                        z_sill,
                    ),
                    Vec3::X * pw,
                    Vec3::Y * pw,
                    Vec3::Z * (z_eave - z_sill),
                    0.03,
                );
            }
        }
        let beam_h = 0.34;
        let beam_z = z_eave - beam_h;
        for sy in [-1.0f32, 1.0] {
            kit::cuboid(
                g,
                Mat::Oak,
                0.92,
                vec3(cx - cw, cy + sy * post_off - pw * 0.55, beam_z),
                Vec3::X * (cw * 2.0),
                Vec3::Y * (pw * 1.1),
                Vec3::Z * beam_h,
                0.03,
            );
        }
        for sx in [-1.0f32, 1.0] {
            kit::cuboid(
                g,
                Mat::Oak,
                0.92,
                vec3(cx + sx * post_off - pw * 0.55, cy - cw, beam_z),
                Vec3::X * (pw * 1.1),
                Vec3::Y * (cw * 2.0),
                Vec3::Z * beam_h,
                0.03,
            );
        }
        // Yoke crossbeam holding the bell.
        let yoke_z = z_eave - 0.58;
        kit::cuboid(
            g,
            Mat::DarkWood,
            0.9,
            vec3(cx - post_off, cy - 0.16, yoke_z),
            Vec3::X * (post_off * 2.0),
            Vec3::Y * 0.32,
            Vec3::Z * 0.28,
            0.03,
        );

        // Hanging gold bell + iron clapper centered inside the open turret.
        let bell_h = 1.83;
        let bell_bot = yoke_z - bell_h + 0.04;
        kit::lathe(
            g,
            Mat::Gold,
            1.0,
            vec3(cx, cy, bell_bot),
            Vec3::Z,
            &[
                (0.0, 0.12),
                (0.83, 0.08),
                (0.96, 0.0),
                (0.84, 0.26),
                (0.60, 0.62),
                (0.5, 1.27),
                (0.27, 1.62),
                (0.0, bell_h),
            ],
            14,
        );
        kit::lathe(
            g,
            Mat::Iron,
            0.95,
            vec3(cx, cy, bell_bot - 0.18),
            Vec3::Z,
            &[
                (0.0, 0.0),
                (0.14, 0.07),
                (0.14, 0.16),
                (0.06, 0.28),
                (0.0, 0.32),
            ],
            8,
        );

        // Miniature tiled slate cupola cap and crimson swallowtail banner pennant.
        let apex = kit::cone_roof(
            g,
            &mut rng,
            Mat::Slate,
            vec3(cx, cy, z_eave),
            cw * 1.42,
            2.10,
            0.55,
        );
        kit::banner_mat(
            g,
            Mat::Red,
            apex - Vec3::Z * 0.25,
            2.25,
            vec3(-1.0, 1.0, 0.0),
            2.8,
            1.25,
        );
    });

    // Roadside slate notice board standing beside the front door (door sits at x in 0.4..3.0,
    // steps in -0.05..3.45; board sits cleanly to its left at x in -5.1..-1.3).
    let bx0 = X0 + 0.5;
    let bx1 = X0 + 4.3;
    let by = Y1 + 1.1;
    let board_h = 5.4;
    for x in [bx0, bx1] {
        kit::post(&mut g, &mut rng, vec3(x, by, 0.0), board_h, 0.45);
    }
    // Framed dark slate slab.
    let bw = bx1 - bx0;
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.92,
        vec3(bx0 - 0.18, by - 0.28, 1.7),
        Vec3::X * (bw + 0.36),
        Vec3::Y * 0.56,
        Vec3::Z * 3.1,
        kit::BEVEL,
    );
    kit::cuboid(
        &mut g,
        Mat::Slate,
        0.96,
        vec3(bx0 + 0.14, by - 0.34, 1.98),
        Vec3::X * (bw - 0.28),
        Vec3::Y * 0.68,
        Vec3::Z * 2.52,
        0.02,
    );
    // Pinned parchment/chalk notices on the front face (+y) of the slate, slightly proud of the
    // slate front (`by + 0.34`) to avoid coplanar z-fighting.
    for &(px, pz, pw, ph) in &[
        (0.4, 3.35, 0.95, 0.85),
        (1.6, 3.25, 1.15, 0.95),
        (0.55, 2.25, 1.35, 0.78),
        (2.1, 2.35, 0.9, 0.68),
    ] {
        kit::cuboid(
            &mut g,
            Mat::Sack,
            1.0,
            vec3(bx0 + px, by + 0.36, pz),
            Vec3::X * pw,
            Vec3::Y * 0.08,
            Vec3::Z * ph,
            0.01,
        );
    }
    // Flat slate rain cap shielding the notice board from rain.
    kit::cuboid(
        &mut g,
        Mat::Slate,
        0.94,
        vec3(bx0 - 0.5, by - 0.8, board_h - 0.1),
        Vec3::X * (bw + 1.0),
        Vec3::Y * 1.6,
        Vec3::Z * 0.42,
        kit::BEVEL,
    );

    // Iron-caged porch lantern on the front wall beside the door (clear of the notice board cap).
    let flame = kit::lantern(&mut g, vec3(X1 - 0.65, Y1, 6.35), Vec3::Y);

    // Clerk's writing bench along the front-left (+x) wall under the window.
    let tx = X1 + 0.2;
    let ty = Y0 + 2.4;
    kit::cuboid(
        &mut g,
        Mat::Plank,
        0.94,
        vec3(tx, ty, 1.8),
        Vec3::X * 1.5,
        Vec3::Y * 3.2,
        Vec3::Z * 0.26,
        kit::BEVEL,
    );
    for dy in [0.25, 2.7] {
        kit::cuboid(
            &mut g,
            Mat::Oak,
            0.9,
            vec3(tx + 0.2, ty + dy, 0.0),
            Vec3::X * 1.1,
            Vec3::Y * 0.24,
            Vec3::Z * 1.8,
            0.02,
        );
    }

    // A ledger left open on the writing bench with a bound spine.
    kit::block(
        &mut g,
        Mat::DarkWood,
        0.82,
        vec3(tx + 0.16, ty + 1.56, 2.06),
        vec3(tx + 1.31, ty + 1.74, 2.20),
        0.03,
    );
    for sign in [-1., 1.] {
        let page = vec3(tx + 0.22, ty + 1.65, 2.08);
        kit::cuboid(
            &mut g,
            Mat::Sack,
            1.12,
            page,
            Vec3::X * 1.04,
            vec3(0., sign * 0.85, 0.12),
            Vec3::Z * 0.13,
            0.03,
        );
    }
    kit::verge(&mut g, &mut rng, vec2(5.33, 2.85), 1.22);
    kit::verge(&mut g, &mut rng, vec2(-5.45, 5.5), 1.03);
    kit::verge(&mut g, &mut rng, vec2(5.15, -4.6), 0.96);

    Model {
        geo: g,
        emitters: vec![(Emit::Glow, flame)],
        spin: None,
        lamp: Some((flame, 0.68)),
        ..Default::default()
    }
}
