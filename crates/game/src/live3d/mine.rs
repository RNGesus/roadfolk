//! The mines (coal, iron, gold, granite): a broad hill of big squared rock blocks with moss in
//! its seams, a heavy timber A-frame over the adit driven into its front with a short roof
//! running back into the rock, a lantern lit inside, rails running out to a loaded cart, pit
//! props leant by the mouth and a winding wheel on a headframe over the shaft on the hilltop, as
//! in the paintings they replace.
//!
//! The four share one model and differ in what they bring out: what the cart holds and what
//! shows in the rock (seams of coal, rust-red ore, glinting gold) — the granite mine cuts blocks
//! from its face, and has no shaft to wind.
use super::kit::{self, Boulder, Gable};
use super::{Emit, Geo, Mat, Model, Rng};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deposit {
    Coal,
    Iron,
    Gold,
    Granite,
}

/// Where the adit's posts stand (its mouth), and the half width between them.
const MOUTH: f32 = 3.8;
const ADIT: f32 = 2.8;
/// How far right of the middle the adit is cut, towards the camera, so the hill to its left
/// rises beside it rather than in front of it.
const AY: f32 = 1.7;
/// Where the adit's roof runs back into the hill.
const BACK: f32 = 0.6;
/// Height of the posts.
const POST_H: f32 = 6.8;

pub fn model(deposit: Deposit) -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(match deposit {
        Deposit::Coal => 0xC0A1,
        Deposit::Iron => 0x1205,
        Deposit::Gold => 0x601D,
        Deposit::Granite => 0x6A41,
    });
    let half = 7.95;

    // The hill: a broad dome of blocks, highest behind the adit, two courses at its front corners,
    // with a cut where the adit goes in and a low step on the right for the pit props.
    let blocks = kit::outcrop(
        &mut rng,
        vec2(-half, -half),
        vec2(half, half),
        3.1,
        2.35,
        |p| {
            if (p.y - AY).abs() < ADIT + 1.2 && p.x > BACK {
                return 0.0;
            }
            let d = vec2((p.x + 2.5) * 1.25, p.y).length();
            let h = 11.6 - d * 0.55;
            // Lower right of the mouth, where the pit props lean.
            if p.x > 1.0 && p.y > AY {
                h.min(if p.x > MOUTH + 0.4 { 2.0 } else { 4.2 })
            } else {
                h
            }
        },
    );
    let front = |b: &Boulder, dir: Vec2| {
        // Whether the face of `b` towards `dir` shows (no block of its course in front of it).
        !blocks.iter().any(|o| {
            (o.at.z - b.at.z).abs() < 0.8
                && (o.at.truncate() - (b.at.truncate() + dir * 3.1)).length() < 1.9
        })
    };
    for b in &blocks {
        // The iron mine's rock runs rust-red in places; the coal mine's is dark with coal all
        // through (a pale block among the dark ones, its seam of coal across it, read as a face).
        let pick = rng.range(0.0, 1.0);
        let mat = match deposit {
            Deposit::Iron if pick < 0.22 => Mat::RustRock,
            Deposit::Coal => Mat::CoalRock,
            _ => Mat::Rock,
        };
        b.build(&mut g, &mut rng, mat);
    }

    // What the rock shows, on the faces the player sees, kept off the footprint's edge (the gold
    // crystals stick out the furthest).
    let edge = if deposit == Deposit::Gold { 2.1 } else { 1.0 };
    for (i, b) in blocks.iter().enumerate() {
        for dir in [Vec2::X, Vec2::Y] {
            if !front(b, dir) || b.at.x + b.at.y < -6.0 || (i % 3 == 2 && deposit != Deposit::Coal)
            {
                continue;
            }
            let (s, h) = (rng.range(-0.5, 0.5), rng.range(0.35, 0.7));
            let (p, n) = b.face(dir.extend(0.0), h, s);
            if p.x.abs().max(p.y.abs()) > half - edge {
                continue;
            }
            match deposit {
                Deposit::Gold => crystals(&mut g, &mut rng, p, n),
                Deposit::Iron if i % 2 == 0 => seam(&mut g, &mut rng, Mat::Ore, b, dir, h),
                Deposit::Coal => seam(&mut g, &mut rng, Mat::Coal, b, dir, h),
                _ => {}
            }
        }
    }
    // And on the faces round the back, which the walk sees: from their own random stream, so the
    // front the map shows stays as it was.
    let mut back = Rng::new(
        0x5EA3
            + i32::from(deposit == Deposit::Coal) as u64
            + 2 * i32::from(deposit == Deposit::Gold) as u64,
    );
    for (i, b) in blocks.iter().enumerate() {
        for dir in [-Vec2::X, -Vec2::Y] {
            if !front(b, dir) || b.at.x + b.at.y > 6.0 || (i % 3 == 2 && deposit != Deposit::Coal) {
                continue;
            }
            let (s, h) = (back.range(-0.5, 0.5), back.range(0.35, 0.7));
            let (p, n) = b.face(dir.extend(0.0), h, s);
            if p.x.abs().max(p.y.abs()) > half - edge {
                continue;
            }
            match deposit {
                Deposit::Gold => crystals(&mut g, &mut back, p, n),
                Deposit::Iron if i % 2 == 0 => seam(&mut g, &mut back, Mat::Ore, b, dir, h),
                Deposit::Coal => seam(&mut g, &mut back, Mat::Coal, b, dir, h),
                _ => {}
            }
        }
    }
    // Moss on the open tops at the hill's sides and green at its foot, as painted.
    for (i, b) in blocks.iter().enumerate() {
        if b.open && i % 3 == 0 && (b.at.y.abs() > 3.5 || b.at.x < -4.0) {
            let r = rng.range(1.1, 1.5);
            let (t, n) = b.face(
                if b.at.y > 0.0 { Vec3::Y } else { Vec3::X },
                1.0,
                rng.range(-0.5, 0.5),
            );
            let t = t - n * r * 0.5;
            // Clear of the footprint's edge, with the pads it hangs over the block's side.
            if t.x.abs().max(t.y.abs()) < half - r * 1.45 {
                kit::moss(&mut g, &mut rng, t - Vec3::Z * 0.08, n, r);
            }
        }
    }
    for (x, y, r) in [
        (6.6, -6.5, 1.3),
        (-6.3, 6.4, 1.4),
        (6.7, 6.7, 1.1),
        (4.2, -6.9, 1.1),
        (7.0, -3.4, 0.9),
    ] {
        kit::moss(&mut g, &mut rng, vec3(x, y, 0.0), Vec3::ZERO, r * 1.2);
    }

    // The adit and all in front of it are built down the middle, then moved over to the cut.
    let start = g.vertices.len();
    // The adit: a dark tunnel into the hill, a timber set inside it, the floor trodden earth.
    kit::block(
        &mut g,
        Mat::Void,
        1.0,
        vec3(BACK - 1.0, -ADIT - 0.6, 0.0),
        vec3(MOUTH - 0.3, ADIT + 0.6, POST_H + 2.0),
        0.0,
    );
    kit::block(
        &mut g,
        Mat::Mud,
        0.6,
        vec3(BACK, -ADIT - 0.6, 0.0),
        vec3(MOUTH + 0.4, ADIT + 0.6, 0.08),
        0.0,
    );
    let set = MOUTH - 2.4;
    for y in [-ADIT + 0.1, ADIT - 0.1] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.55,
            vec3(set - 0.3, y - 0.3, 0.0),
            vec3(set + 0.3, y + 0.3, POST_H - 0.6),
            0.08,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.5,
        vec3(set - 0.35, -ADIT - 0.3, POST_H - 0.8),
        vec3(set + 0.35, ADIT + 0.3, POST_H - 0.2),
        0.08,
    );

    // The A-frame over the mouth: two stout posts and a lintel with corner braces, two heavy
    // rafters crossing over the apex, a collar and a king post, as painted.
    let roof_mat = Mat::Slate;
    let roof = Gable {
        centre: vec2((BACK + MOUTH) * 0.5, 0.0),
        ridge: Vec3::X,
        half_len: (MOUTH - BACK) * 0.5,
        half_span: ADIT + 0.9,
        eave: POST_H + 0.6,
        tile: roof_mat,
    };
    roof.build(&mut g, &mut rng);
    let apex = roof.ridge_z() + 0.9;
    let fx = MOUTH + 0.9;
    for y in [-ADIT - 0.45, ADIT + 0.45] {
        kit::block(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.05),
            vec3(MOUTH - 0.5, y - 0.5, 0.0),
            vec3(MOUTH + 0.5, y + 0.5, POST_H),
            kit::BEVEL,
        );
        let inward = -y.signum();
        beam(
            &mut g,
            Mat::Oak,
            vec3(MOUTH + 0.3, y + inward * 0.45, POST_H - 1.6),
            vec3(MOUTH + 0.3, y + inward * 1.7, POST_H - 0.1),
            0.42,
        );
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(MOUTH - 0.45, -ADIT - 1.2, POST_H),
        vec3(MOUTH + 0.65, ADIT + 1.2, POST_H + 0.75),
        kit::BEVEL,
    );
    for s in [-1.0f32, 1.0] {
        let foot = vec3(fx, s * (ADIT + 1.6), POST_H + 0.3);
        let top = vec3(fx, 0.0, apex);
        let d = (top - foot).normalize();
        beam(&mut g, Mat::Oak, foot, top + d * 1.1, 0.85);
    }
    let collar = POST_H + 0.75 + (apex - POST_H - 0.75) * 0.45;
    let cw = (ADIT + 1.6) * (1.0 - (collar - POST_H - 0.3) / (apex - POST_H - 0.3));
    kit::block(
        &mut g,
        Mat::Oak,
        0.92,
        vec3(fx - 0.2, -cw, collar - 0.25),
        vec3(fx + 0.35, cw, collar + 0.3),
        kit::BEVEL,
    );
    kit::block(
        &mut g,
        Mat::Oak,
        0.9,
        vec3(fx - 0.25, -0.3, POST_H + 0.75),
        vec3(fx + 0.3, 0.3, apex - 0.4),
        kit::BEVEL,
    );
    kit::rod(
        &mut g,
        Mat::Bark,
        Mat::Endgrain,
        1.0,
        vec3(MOUTH - 0.6, 0.0, apex - 0.5),
        vec3(fx + 0.6, 0.0, apex - 0.5),
        0.45,
        12,
    );
    let flame = kit::lantern(
        &mut g,
        vec3(MOUTH - 0.4, -ADIT + 0.1, POST_H - 0.7),
        Vec3::Y,
    );

    // Rails out of the adit to the front edge, on sleepers.
    let (r0, r1) = (BACK + 0.6, half + 0.2);
    let gauge = 0.85;
    let n = ((r1 - r0) / 1.1) as usize;
    for i in 0..n {
        let x = r0 + 0.5 + i as f32 * 1.1;
        kit::block(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.08),
            vec3(x - 0.3, -gauge - 0.55, 0.0),
            vec3(x + 0.3, gauge + 0.55, 0.22),
            0.06,
        );
    }
    for y in [-gauge, gauge] {
        kit::block(
            &mut g,
            Mat::Iron,
            1.0,
            vec3(r0, y - 0.12, 0.22),
            vec3(r1, y + 0.12, 0.42),
            0.03,
        );
    }

    // The cart, loaded, coming out of the mouth.
    mine_cart(&mut g, &mut rng, vec3(5.5, 0.0, 0.0), gauge, deposit);

    // What the mine brings out, heaped beside the rails to the left of the mouth.
    heap(&mut g, &mut rng, vec3(6.6, -1.15, 0.0), deposit);

    // Pit props leant against the low step right of the mouth.
    for k in 0..3 {
        let y = ADIT + 1.4 + k as f32 * 0.75;
        let foot = vec3(7.6 - k as f32 * 0.2, y, 0.0);
        kit::cuboid(
            &mut g,
            Mat::Plank,
            kit::jitter(&mut rng, 0.08),
            foot,
            vec3(-2.0, 0.0, 4.6),
            Vec3::Y * 0.6,
            Vec3::X * 0.3,
            0.06,
        );
    }

    for v in &mut g.vertices[start..] {
        v.position.y += AY;
    }
    let flame = flame + Vec3::Y * AY;

    // A winding wheel on a headframe over the shaft on the hilltop (not for the granite mine,
    // which quarries its face).
    if deposit != Deposit::Granite {
        let (hx, top) = (-3.4, 15.8);
        for y in [-1.5, 1.5] {
            kit::block(
                &mut g,
                Mat::Oak,
                kit::jitter(&mut rng, 0.05),
                vec3(hx - 0.4, y - 0.4, 8.0),
                vec3(hx + 0.4, y + 0.4, top),
                kit::BEVEL,
            );
            beam(
                &mut g,
                Mat::Oak,
                vec3(hx + 3.0, y, 8.6),
                vec3(hx + 0.3, y, top - 1.2),
                0.5,
            );
        }
        kit::block(
            &mut g,
            Mat::Oak,
            0.95,
            vec3(hx - 0.5, -2.2, top - 0.1),
            vec3(hx + 0.5, 2.2, top + 0.6),
            kit::BEVEL,
        );
        kit::block(
            &mut g,
            Mat::Oak,
            0.9,
            vec3(hx - 0.45, -1.9, top - 5.2),
            vec3(hx + 0.45, 1.9, top - 4.6),
            kit::BEVEL,
        );
        let hub = vec3(hx, 0.0, top - 2.3);
        kit::wheel(&mut g, &mut rng, hub, Vec3::Y, 2.05, 0.45, 8);
        kit::rod(
            &mut g,
            Mat::Iron,
            Mat::Iron,
            1.0,
            hub - Vec3::Y * 1.6,
            hub + Vec3::Y * 1.6,
            0.13,
            6,
        );
        kit::rope(
            &mut g,
            Mat::Iron,
            hub + vec3(2.0, 0.0, 0.0),
            vec3(hx + 2.0, 0.0, 8.0),
            0.08,
        );
    }

    Model {
        geo: g,
        emitters: vec![(Emit::Glow, flame)],
        spin: None,
        lamp: Some((flame + vec3(0.6, 0.6, 0.0), 1.3)),
        ..Default::default()
    }
}

/// A square timber `w` thick from `a` to `b`, its faces square to the vertical plane through it.
fn beam(g: &mut Geo, mat: Mat, a: Vec3, b: Vec3, w: f32) {
    let d = b - a;
    let side = Vec3::Z.cross(d).normalize_or(Vec3::Y) * w;
    let up = d.cross(side).normalize() * w;
    kit::cuboid(
        g,
        mat,
        0.95,
        a - side * 0.5 - up * 0.5,
        d,
        side,
        up,
        kit::BEVEL,
    );
}

/// A seam of coal or ore across the face of `b` towards `dir`, at `h` (0..1) up it: a row of
/// lumps set into the face.
fn seam(g: &mut Geo, rng: &mut Rng, mat: Mat, b: &Boulder, dir: Vec2, h: f32) {
    // Lumps close enough to run together into a band, wandering a little up and down, so the
    // seam reads as one vein across the face rather than a few dots (which read as eyes).
    let k = rng.range(6.0, 8.0) as usize;
    let mut drift = rng.range(-0.06, 0.06);
    for j in 0..k {
        let s = -0.8 + 1.6 * (j as f32 + rng.range(0.35, 0.65)) / k as f32;
        drift = (drift + rng.range(-0.04, 0.04)).clamp(-0.12, 0.12);
        let (p, n) = b.face(dir.extend(0.0), h + drift, s);
        let size = rng.range(0.42, 0.6);
        if p.x.abs().max(p.y.abs()) > 7.4 {
            continue;
        }
        nugget(g, rng, mat, p - n * size * 0.3 - Vec3::Z * size * 0.4, size);
    }
}

/// A cluster of gold crystals bursting out of a rock face at `at` with normal `n`.
fn crystals(g: &mut Geo, rng: &mut Rng, at: Vec3, n: Vec3) {
    let side = Vec3::Z.cross(n).normalize();
    for k in 0..5 {
        let a = k as f32 * 1.26 + rng.range(-0.3, 0.3);
        let r = if k == 0 { 0.0 } else { rng.range(0.55, 0.95) };
        let mut base = at + side * (a.cos() * r) + Vec3::Z * (a.sin() * r) - n * 0.15;
        base.z = base.z.max(0.6);
        let dir = (n + side * a.cos() * 0.6 + Vec3::Z * (a.sin() * 0.6 + 0.3)).normalize();
        let (w, l) = if k == 0 {
            (0.6, 1.8)
        } else {
            (rng.range(0.36, 0.5), rng.range(1.0, 1.45))
        };
        kit::lathe(
            g,
            Mat::Gold,
            kit::jitter(rng, 0.06),
            base,
            dir,
            &[(w, 0.0), (w, l * 0.65), (0.0, l)],
            6,
        );
    }
}

/// A mine cart at `at` on rails `gauge` either side of the middle, heaped with `deposit`.
fn mine_cart(g: &mut Geo, rng: &mut Rng, at: Vec3, gauge: f32, deposit: Deposit) {
    let (l, w, h, z0) = (5.2, 3.5, 2.3, 1.15);
    let lo = at + vec3(-l * 0.5, -w * 0.5, z0);
    // Plank sides with iron corner bands.
    for (o, a, b) in [
        (lo, Vec3::X * l, Vec3::Y * 0.26),
        (lo + Vec3::Y * (w - 0.26), Vec3::X * l, Vec3::Y * 0.26),
        (lo + Vec3::Y * 0.26, Vec3::Y * (w - 0.52), Vec3::X * 0.26),
        (
            lo + vec3(l - 0.26, 0.26, 0.0),
            Vec3::Y * (w - 0.52),
            Vec3::X * 0.26,
        ),
    ] {
        kit::cuboid(
            g,
            Mat::Plank,
            kit::jitter(rng, 0.07),
            o,
            a,
            b,
            Vec3::Z * h,
            0.06,
        );
    }
    kit::block(
        g,
        Mat::DarkWood,
        0.8,
        lo + vec3(0.2, 0.2, 0.0),
        lo + vec3(l - 0.2, w - 0.2, 0.3),
        0.0,
    );
    for x in [0.0, l - 0.3] {
        for y in [-0.05, w - 0.25] {
            kit::block(
                g,
                Mat::Iron,
                1.0,
                lo + vec3(x, y, -0.05),
                lo + vec3(x + 0.3, y + 0.3, h + 0.05),
                0.03,
            );
        }
    }
    kit::block(
        g,
        Mat::Iron,
        1.0,
        lo + vec3(-0.05, -0.05, h - 0.2),
        lo + vec3(l + 0.05, w + 0.05, h + 0.02),
        0.03,
    );
    for x in [-l * 0.3, l * 0.3] {
        for y in [-gauge, gauge] {
            let c = at + vec3(x, y + y.signum() * 0.05, 0.85);
            kit::lathe(
                g,
                Mat::Iron,
                0.9,
                c - Vec3::Y * 0.15,
                Vec3::Y,
                &[(0.0, 0.0), (0.8, 0.0), (0.8, 0.3), (0.0, 0.3)],
                12,
            );
        }
    }
    // The load, heaped well over the rim.
    let rim = lo.z + h;
    match deposit {
        Deposit::Granite => {
            for (x, y, z, s) in [
                (-1.3, -0.7, 0.0, 1.3),
                (0.1, -0.7, 0.0, 1.3),
                (1.4, -0.6, 0.0, 1.2),
                (-1.3, 0.7, 0.0, 1.3),
                (0.1, 0.7, 0.0, 1.25),
                (1.4, 0.7, 0.0, 1.2),
                (-0.6, 0.0, 1.05, 1.3),
                (0.8, 0.0, 1.0, 1.2),
            ] {
                let turn = rng.range(-0.2, 0.2);
                kit::stone(
                    g,
                    rng,
                    Mat::Rock,
                    at + vec3(x, y, rim - 0.5 + z),
                    vec3(s, s * 0.95, s * 0.85),
                    turn,
                );
            }
        }
        _ => {
            let mat = match deposit {
                Deposit::Coal => Mat::Coal,
                Deposit::Iron => Mat::Ore,
                _ => Mat::Gold,
            };
            // Lumps scattered evenly over the cart's mouth (not a spiral, which reads as a coil),
            // bigger in the middle where the heap rises.
            for i in 0..30 {
                let r = ((i as f32 + 0.5) / 30.0).sqrt() * rng.range(0.85, 1.05);
                let a = rng.range(0.0, std::f32::consts::TAU);
                let p = at
                    + vec3(
                        a.cos() * r * 2.0,
                        a.sin() * r * 1.25,
                        rim - 0.35 + (1.0 - r * r) * 1.0,
                    );
                let s = rng.range(0.62, 0.9) * (1.15 - r * 0.3);
                nugget(g, rng, mat, p, s);
            }
        }
    }
}

/// A lump of coal, ore or gold at `at` about `s` across: a chunky, faceted stone.
fn nugget(g: &mut Geo, rng: &mut Rng, mat: Mat, at: Vec3, s: f32) {
    let a = rng.range(0.0, std::f32::consts::TAU);
    let tip = vec3(rng.range(-0.3, 0.3), rng.range(-0.3, 0.3), 1.0).normalize();
    let u = vec3(a.cos(), a.sin(), 0.0);
    let u = (u - tip * u.dot(tip)).normalize();
    let v = tip.cross(u);
    let size = vec3(
        s * rng.range(0.9, 1.3),
        s * rng.range(0.8, 1.1),
        s * rng.range(0.7, 0.95),
    );
    kit::cuboid(
        g,
        mat,
        kit::jitter(rng, 0.1),
        at - u * size.x * 0.5 - v * size.y * 0.5,
        u * size.x,
        v * size.y,
        tip * size.z,
        size.min_element() * 0.3,
    );
}

/// A heap of what the mine brings out at `at` (its middle, on the ground): coal, ore or gold in a
/// mound of lumps, or the granite mine's cut blocks stacked two high.
fn heap(g: &mut Geo, rng: &mut Rng, at: Vec3, deposit: Deposit) {
    let mat = match deposit {
        Deposit::Coal => Mat::Coal,
        Deposit::Iron => Mat::Ore,
        Deposit::Gold => Mat::Gold,
        Deposit::Granite => {
            for (x, y, z) in [
                (-0.7, -0.7, 0.0),
                (0.7, -0.7, 0.0),
                (-0.7, 0.7, 0.0),
                (0.7, 0.7, 0.0),
                (0.0, 0.0, 1.2),
            ] {
                let turn = rng.range(-0.2, 0.2);
                kit::stone(
                    g,
                    rng,
                    Mat::Rock,
                    at + vec3(x, y, z),
                    vec3(1.3, 1.25, 1.15),
                    turn,
                );
            }
            return;
        }
    };
    let r = if deposit == Deposit::Gold { 1.0 } else { 1.3 };
    kit::lathe(
        g,
        mat,
        0.85,
        at,
        Vec3::Z,
        &[
            (r, 0.0),
            (r * 0.85, r * 0.35),
            (r * 0.5, r * 0.7),
            (0.0, r * 0.8),
        ],
        12,
    );
    for i in 0..16 {
        let a = i as f32 * 2.4;
        let d = r * (0.2 + 0.8 * ((i % 5) as f32 / 4.0));
        let p = at + vec3(a.cos() * d, a.sin() * d, (r * 0.8 - d * 0.75).max(0.05));
        let s = rng.range(0.45, 0.7);
        nugget(g, rng, mat, p, s);
    }
}
