//! The headquarters as a spired castle (`hq=castle`): the bright fairy-tale stronghold of the
//! early settlement games, built in this game's own way. The walls are pale dressed stone, and
//! slender round turrets carry tall red cones.
//!
//! A square curtain block has a turret on every corner and battlements between them. A gatehouse
//! under its own red roof stands out from the front wall. A taller keep rises from the middle,
//! and on it a last turret with the highest spire and the owner's banner.
use super::headquarters::{gate, shield};
use super::kit::{self, Frame, Gable, Hole, Slot, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
use vox::shape::Emit;

const STONE: Mat = Mat::Ashlar;
// The curtain block.
const X0: f32 = -6.6;
const X1: f32 = 5.8;
const Y0: f32 = -6.6;
const Y1: f32 = 5.8;
const CURTAIN: f32 = 7.8;
// The corner turrets.
const TURRET_R: f32 = 1.65;
const TURRET_TOP: f32 = 11.6;
// The keep in the middle, and the turret on it.
const K0: f32 = -4.0;
const K1: f32 = 2.2;
const KEEP_TOP: f32 = 11.2;
const SPIRE_R: f32 = 1.75;
const SPIRE_TOP: f32 = 13.6;
// The gatehouse before the front wall.
const GX: f32 = 8.4;
const GY0: f32 = -2.9;
const GY1: f32 = 2.1;
const GATE_EAVE: f32 = 9.2;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0xCA57);

    // The curtain: plain coursed walls under battlements.
    let (deep, wide) = (X1 - X0, Y1 - Y0);
    let front = Frame::new(vec3(X1, Y0, 0.0), Vec3::Y, Vec3::X);
    let side = Frame::new(vec3(X1, Y1, 0.0), -Vec3::X, Vec3::Y);
    let back = Frame::new(vec3(X0, Y1, 0.0), -Vec3::Y, -Vec3::X);
    let rear = Frame::new(vec3(X0, Y0, 0.0), Vec3::X, -Vec3::Y);
    let slits = [Hole { u: (3.4, 3.9), z: (3.0, 5.2) }, Hole { u: (7.8, 8.3), z: (3.0, 5.2) }];
    for (f, len, holes) in [(&front, wide, vec![]), (&side, deep, slits.to_vec()), (&back, wide, vec![]), (&rear, deep, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, CURTAIN), &holes, STONE);
        let keep: Vec<Hole> = holes.iter().map(|h| Hole { u: (h.u.0 - 0.3, h.u.1 + 0.3), z: (h.z.0, h.z.1 + 0.4) }).collect();
        kit::battlements(&mut g, &mut rng, f, len, CURTAIN, 0.35, 0.8, &keep, STONE);
    }
    for s in slits {
        side.boxed(&mut g, Mat::Void, 1.0, s.u, s.z, (-0.45, -0.35), 0.0);
        side.boxed(&mut g, STONE, 1.0, (s.u.0 - 0.3, s.u.1 + 0.3), (s.z.1, s.z.1 + 0.4), (-0.2, 0.18), kit::BEVEL);
    }
    kit::block(&mut g, STONE, 0.88, vec3(X0 + 0.1, Y0 + 0.1, CURTAIN - 0.2), vec3(X1 - 0.1, Y1 - 0.1, CURTAIN), 0.0);

    // The keep: taller, with arched windows high on the two faces that show.
    let kl = K1 - K0;
    let kf = Frame::new(vec3(K1, K0, 0.0), Vec3::Y, Vec3::X);
    let ks = Frame::new(vec3(K1, K1, 0.0), -Vec3::X, Vec3::Y);
    let kb = Frame::new(vec3(K0, K1, 0.0), -Vec3::Y, -Vec3::X);
    let kr = Frame::new(vec3(K0, K0, 0.0), Vec3::X, -Vec3::Y);
    let (ww, wz, wh) = (1.2, 8.3, 1.9);
    let kw = [kit::arched_hole(1.4, wz, ww, wh), kit::arched_hole(kl - 1.4 - ww, wz, ww, wh)];
    for (f, holes) in [(&kf, kw.to_vec()), (&ks, kw.to_vec()), (&kb, vec![]), (&kr, vec![])] {
        kit::masonry(&mut g, &mut rng, f, kl, (CURTAIN - 0.2, KEEP_TOP), &holes, STONE);
        kit::quoins(&mut g, &mut rng, f, kl, (CURTAIN - 0.2, KEEP_TOP), &holes, STONE);
        let keep: Vec<Hole> = holes.iter().map(|h| Hole { u: (h.u.0 - 0.6, h.u.1 + 0.6), z: (h.z.0 - 0.35, h.z.1) }).collect();
        kit::battlements(&mut g, &mut rng, f, kl, KEEP_TOP, 0.35, 0.8, &keep, STONE);
    }
    for f in [&kf, &ks] {
        for h in &kw {
            arched_window(&mut g, &mut rng, f, h.u.0 + 0.55, wz, ww, wh);
        }
    }
    kit::block(&mut g, STONE, 0.88, vec3(K0 + 0.1, K0 + 0.1, KEEP_TOP - 0.2), vec3(K1 - 0.1, K1 - 0.1, KEEP_TOP), 0.0);
    let smoke = kit::chimney(&mut g, &mut rng, vec2(K0 + 1.5, K1 - 1.5), KEEP_TOP - 0.2, KEEP_TOP + 2.4, 1.3, STONE);

    // The tallest spire, on the keep.
    let kc = vec3((K0 + K1) * 0.5 - 0.3, (K0 + K1) * 0.5 - 0.3, 0.0);
    let spire_slots = [Slot { a: 0.785, w: 0.7, z: (KEEP_TOP + 0.6, KEEP_TOP + 1.9) }];
    turret(&mut g, &mut rng, kc, SPIRE_R, (KEEP_TOP - 0.2, SPIRE_TOP), 6.4, &spire_slots, Some(1.4));

    // Corner turrets: the left and right ones fly banners.
    for (c, flag) in [(vec3(X1, Y0, 0.0), true), (vec3(X0, Y1, 0.0), true), (vec3(X1, Y1, 0.0), false), (vec3(X0, Y0, 0.0), false)] {
        let a = (c.y - (Y0 + Y1) * 0.5).atan2(c.x - (X0 + X1) * 0.5);
        let slots = [Slot { a, w: 0.45, z: (3.6, 5.4) }, Slot { a: a + 0.5, w: 0.45, z: (8.8, 10.4) }];
        turret(&mut g, &mut rng, c, TURRET_R, (0.0, TURRET_TOP), 6.3, &slots, flag.then_some(1.9));
    }

    // The gatehouse: walls round three sides, the gate in its front, a red gable over it.
    let gd = GX - X1;
    let gw = GY1 - GY0;
    let gf = Frame::new(vec3(GX, GY0, 0.0), Vec3::Y, Vec3::X);
    let gs = Frame::new(vec3(GX, GY1, 0.0), -Vec3::X, Vec3::Y);
    let gr = Frame::new(vec3(X1, GY0, 0.0), Vec3::X, -Vec3::Y);
    let (gate_u, gate_z, gate_w, gate_h) = (0.9, 0.7, 3.2, 5.0);
    let gh = kit::arched_hole(gate_u, gate_z, gate_w, gate_h);
    let gwin = Hole { u: (0.8, 1.6), z: (5.4, 6.8) };
    for (f, len, holes) in [(&gf, gw, vec![gh]), (&gs, gd, vec![gwin]), (&gr, gd, vec![])] {
        kit::masonry(&mut g, &mut rng, f, len, (0.0, GATE_EAVE - 0.5), &holes, STONE);
        kit::quoins(&mut g, &mut rng, f, len, (0.0, GATE_EAVE - 0.5), &holes, STONE);
        f.boxed(&mut g, STONE, 1.04, (-0.15, len + 0.15), (GATE_EAVE - 0.55, GATE_EAVE), (-WALL, 0.3), kit::BEVEL);
    }
    gs.boxed(&mut g, Mat::Void, 1.0, gwin.u, gwin.z, (-0.45, -0.35), 0.0);
    gs.boxed(&mut g, STONE, 1.0, (gwin.u.0 - 0.3, gwin.u.1 + 0.3), (gwin.z.1, gwin.z.1 + 0.4), (-0.2, 0.18), kit::BEVEL);
    gate(&mut g, &mut rng, &gf, gate_u, gate_z, gate_w, gate_h);
    kit::steps(&mut g, &mut rng, &gf, gate_u - 0.6, gate_u + gate_w + 0.6, 2, gate_z * 0.5, 0.8);
    shield(&mut g, gf.at(gate_u + gate_w * 0.5, gate_z + gate_h + 1.3, 0.2), Vec3::X);
    let roof = Gable {
        centre: vec2(X1 + gd * 0.5 - 0.3, (GY0 + GY1) * 0.5),
        ridge: Vec3::X,
        half_len: gd * 0.5 + 0.3,
        half_span: gw * 0.5,
        eave: GATE_EAVE,
        tile: Mat::Tile,
    };
    roof.build(&mut g, &mut rng);
    let base = vec3(roof.centre.x + roof.half_len, roof.centre.y, roof.eave);
    kit::stepped_gable(&mut g, STONE, base, Vec3::Y, Vec3::X, roof.half_span, roof.rise(), 0.6);

    kit::bush(&mut g, &mut rng, vec3(GX + 0.6, GY1 + 1.6, 0.0), 1.0);
    kit::bush(&mut g, &mut rng, vec3(X1 + 1.4, Y0 + 3.4, 0.0), 0.9);

    Model { geo: g, emitters: vec![(Emit::Smoke, smoke)], ..Default::default() }
}

/// A slender round turret at `c` from `z.0` to `z.1`: coursed pale stone with slit windows, a
/// corbelled course, a tall red cone `cone` high and maybe a banner on a pole `flag` long.
fn turret(g: &mut Geo, rng: &mut Rng, c: Vec3, r: f32, z: (f32, f32), cone: f32, slots: &[Slot], flag: Option<f32>) {
    kit::round_wall(g, rng, c + Vec3::Z * 0.0, r, z, slots, STONE);
    for &s in slots {
        kit::round_window(g, rng, c, r, s, STONE, true);
    }
    kit::corbel_ring(g, rng, c, r, z.1, 0.35, 0.45, STONE);
    let point = kit::cone_roof(g, rng, Mat::Tile, c + Vec3::Z * (z.1 + 0.5), r + 0.85, cone, 0.55);
    if let Some(h) = flag {
        kit::banner(g, point - Vec3::Z * 0.2, h, vec3(-1.0, 1.0, 0.0), 2.3, 1.2);
    }
}

/// A tall round-headed window: dark glass, a mullion, a stone arch and sill.
fn arched_window(g: &mut Geo, rng: &mut Rng, f: &Frame, u0: f32, z0: f32, w: f32, h: f32) {
    let r = w * 0.5;
    let spring = z0 + h - r;
    f.boxed(g, Mat::Void, 1.0, (u0, u0 + w), (z0, spring + r), (-0.5, -0.4), 0.0);
    f.boxed(g, Mat::DarkWood, 1.0, (u0 + r - 0.07, u0 + r + 0.07), (z0, spring + r - 0.05), (-0.42, -0.34), 0.0);
    kit::arch_ring(g, rng, f, u0, z0, w, h, STONE);
    f.boxed(g, STONE, 1.05, (u0 - 0.6, u0 + w + 0.6), (z0 - 0.35, z0), (-0.1, 0.35), kit::BEVEL);
}
