//! The quarry: a mossy crag of big squared rock blocks rising to the back, a slate-roofed lean-to shed
//! built against its face, and a timber crane lifting a cut block, as in the painting it
//! replaces.
//!
//! What it shows follows what it does (cuts stone out of the rock): the worked face, cut blocks
//! stacked in the shed and waiting at its foot, one swinging on the crane's chain, and a pick
//! left leaning on a block.
use super::kit;
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;

/// The crag's face, where the shed stands against it.
const FACE: f32 = -1.4;

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0A44);
    let half = 6.5;

    // The crag: big squared blocks highest at the back corner, falling away to the front and the
    // right, with a low spur running out along the left-hand side, moss on its ledges.
    let blocks = kit::outcrop(
        &mut rng,
        vec2(-half, -half),
        vec2(half, half),
        2.35,
        1.9,
        |p| {
            if p.x < FACE {
                9.0 - 0.42 * (p.x + half) - 0.26 * (p.y + half)
            } else if p.y < -3.9 {
                4.8 - 0.55 * (p.x - FACE)
            } else {
                0.0
            }
        },
    );
    for b in &blocks {
        b.build(&mut g, &mut rng, Mat::Rock);
    }
    for (i, b) in blocks.iter().enumerate() {
        if b.open && i % 2 == 0 && (b.at.y < -2.5 || b.at.x < -4.0) {
            let (t, n) = b.face(Vec3::X, 1.0, rng.range(-0.5, 0.5));
            let r = rng.range(0.8, 1.1);
            let t = t - n * r * 0.5;
            if t.x.abs().max(t.y.abs()) < half - r * 1.3 * 1.45 {
                kit::moss(&mut g, &mut rng, t - Vec3::Z * 0.08, n, r * 1.3);
            }
        }
    }

    // The shed: a slate lean-to against the face on two posts, cut blocks stacked under it.
    let (y0, y1) = (-3.6, 3.0);
    let top = vec3(FACE, (y0 + y1) * 0.5, 7.0);
    let reach = 3.8;
    let pitch = 0.45;
    let eave = kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Slate,
        top,
        Vec3::Y,
        (y1 - y0) * 0.5,
        Vec3::X,
        pitch,
        reach,
    );
    let px = FACE + reach - 0.6;
    let under = top.z - (px - FACE) * pitch.tan() - 0.25;
    for y in [y0 + 0.5, y1 - 0.5] {
        kit::post(&mut g, &mut rng, vec3(px, y, 0.0), under - 0.5, 0.8);
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(px - 0.45, y0, under - 0.6),
        vec3(px + 0.45, y1, under),
        kit::BEVEL,
    );
    let _ = eave;
    // The dark worked face behind, and the cut stone stacked under the roof.
    kit::block(
        &mut g,
        Mat::Void,
        0.8,
        vec3(FACE - 0.05, y0 + 0.3, 0.0),
        vec3(FACE + 0.1, y1 - 0.3, 6.0),
        0.0,
    );
    for (x, y, z, s) in [
        (FACE + 1.3, -1.9, 0.0, 1.5),
        (FACE + 1.3, -0.2, 0.0, 1.5),
        (FACE + 1.3, 1.4, 0.0, 1.4),
        (FACE + 1.2, -1.1, 1.5, 1.4),
    ] {
        cut_block(&mut g, &mut rng, vec3(x, y, z), s);
    }

    // The crane: a timber gantry on the right, two stout posts and a beam running back to the
    // crag, braced at both heads, a winding drum on the front post and a cut block hanging from
    // the pulley on its chain.
    let (cy, top) = (4.9, 9.4);
    let (front, back) = (3.4, -2.6);
    for x in [front, back] {
        kit::post(&mut g, &mut rng, vec3(x, cy, 0.0), top, 1.0);
    }
    kit::block(
        &mut g,
        Mat::Oak,
        0.95,
        vec3(back - 0.8, cy - 0.5, top),
        vec3(front + 0.9, cy + 0.5, top + 0.85),
        kit::BEVEL,
    );
    for (x, s) in [(front, -1.0f32), (back, 1.0)] {
        kit::strut(
            &mut g,
            Mat::Oak,
            vec3(x + s * 0.5, cy + 0.3, top - 2.6),
            vec3(x + s * 2.4, cy + 0.3, top - 0.05),
            Vec3::Y,
            0.5,
        );
    }
    kit::wheel(
        &mut g,
        &mut rng,
        vec3(front, cy + 0.95, 3.4),
        Vec3::Y,
        1.2,
        0.4,
        6,
    );
    let pulley = vec3(0.9, cy, top - 0.6);
    kit::wheel(&mut g, &mut rng, pulley, Vec3::Y, 0.55, 0.3, 4);
    kit::rope(
        &mut g,
        Mat::Iron,
        pulley + vec3(0.5, 0.0, 0.0),
        vec3(front - 0.5, cy, 3.6),
        0.06,
    );
    let hook = vec3(0.9, cy, 4.4);
    for k in 0..6 {
        let a = pulley + (hook - pulley) * (k as f32 / 6.0) - Vec3::Z * 0.5;
        kit::lathe(
            &mut g,
            Mat::Iron,
            1.0,
            a,
            if k % 2 == 0 { Vec3::X } else { Vec3::Y },
            &[(0.22, -0.06), (0.32, 0.0), (0.22, 0.06)],
            6,
        );
    }
    kit::rope(&mut g, Mat::Iron, pulley - Vec3::Z * 0.5, hook, 0.07);
    for s in [-1.0f32, 1.0] {
        kit::rope(
            &mut g,
            Mat::Iron,
            hook,
            hook + vec3(s * 0.65, 0.0, -1.0),
            0.06,
        );
    }
    cut_block(&mut g, &mut rng, hook - Vec3::Z * 2.5, 1.6);

    // Blocks waiting at the crag's foot, the pick leaning on one.
    cut_block(&mut g, &mut rng, vec3(5.2, -1.6, 0.0), 1.6);
    cut_block(&mut g, &mut rng, vec3(5.0, 1.0, 0.0), 1.4);
    pick(&mut g, vec3(5.0, -0.1, 0.15), vec3(5.1, -1.0, 1.6));
    kit::moss(&mut g, &mut rng, vec3(5.4, 5.3, 0.0), Vec3::ZERO, 1.4);
    kit::moss(&mut g, &mut rng, vec3(5.3, -5.3, 0.0), Vec3::ZERO, 1.5);

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}

/// A squared block of dressed stone, `s` on a side, standing at `at` (bottom centre).
fn cut_block(g: &mut Geo, rng: &mut Rng, at: Vec3, s: f32) {
    let turn = rng.range(-0.15, 0.15);
    kit::stone(g, rng, Mat::Rock, at, vec3(s, s * 0.95, s * 0.85), turn);
}

/// A pick lying against something: its handle from `foot` (on the ground) up to `top`, the iron
/// head across the top.
pub fn pick(g: &mut Geo, foot: Vec3, top: Vec3) {
    let d = (top - foot).normalize();
    kit::rod(g, Mat::Plank, Mat::Plank, 0.95, foot, top, 0.13, 6);
    let side = d.cross(Vec3::Z).normalize_or_zero();
    let across = d.cross(side).normalize();
    let mid = top - d * 0.1;
    kit::lathe(
        g,
        Mat::Iron,
        1.0,
        mid,
        across,
        &[(0.2, 0.0), (0.12, 0.9), (0.0, 1.05)],
        6,
    );
    kit::lathe(
        g,
        Mat::Iron,
        1.0,
        mid,
        -across,
        &[(0.2, 0.0), (0.12, 0.9), (0.0, 1.05)],
        6,
    );
}
