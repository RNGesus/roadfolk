//! The quarry: a mossy hill of square-cut rock rising to the back, a slate-roofed lean-to shed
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

const CRANE_BACK: Vec3 = vec3(-2.4, 5.1, 0.0);
const CRANE_HEIGHT: f32 = 9.4;

fn crag(g: &mut Geo, rng: &mut Rng) {
    // The high back splits across the end of the shed. Drop a course at a time
    // towards the crane, leaving a recess for its rear post and a low spur by the pick.
    let (x, y) = (Vec3::X, Vec3::Y);
    let blocks = kit::outcrop(
        &mut Rng::new(0x51A8),
        &[
            // Rear scarp. Its lower end curls round the back of the gantry.
            ([-6.4, -3.8], [-6.1, 6.4], [0.0, 2.9], &[None; 5]),
            ([-6.0, -3.7], [-6.1, 0.8], [2.0, 4.7], &[None; 3]),
            (
                [-6.1, -3.6],
                [-0.3, 6.0],
                [2.2, 4.8],
                &[None, None, Some(y)],
            ),
            ([-6.3, -3.5], [-6.1, 1.4], [3.9, 6.4], &[None; 3]),
            ([-6.2, -3.5], [0.5, 5.5], [4.1, 6.7], &[None, Some(-x)]),
            (
                [-5.7, -3.0],
                [-5.2, 2.3],
                [5.7, 7.8],
                &[Some(-y), None, None],
            ),
            // The worked wall runs into the shed, below the slate coping.
            ([-4.5, FACE], [-4.6, 3.5], [0.0, 3.9], &[None; 2]),
            ([-4.4, FACE], [-4.3, 3.5], [3.1, 6.6], &[None; 3]),
            ([-4.0, FACE], [-4.0, 2.4], [5.8, 7.4], &[None, Some(y)]),
            // A two-step shelf running out along the open side.
            ([-4.6, 5.6], [-6.2, -4.35], [0.0, 2.0], &[None; 5]),
            (
                [-4.6, 2.8],
                [-6.2, -4.1],
                [1.4, 3.8],
                &[None, None, Some(x)],
            ),
            ([-4.6, -0.3], [-5.9, -3.8], [3.1, 5.6], &[None, Some(-y)]),
        ],
    );
    for (b, moss) in blocks {
        b.build_ledge(g, rng, Mat::Rock, None, moss);
    }
}

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x0A44);
    crag(&mut g, &mut rng);

    // The shed: a slate lean-to against the face on two posts, cut blocks stacked under it.
    let (y0, y1) = (-3.6, 3.0);
    let top = vec3(FACE, (y0 + y1) * 0.5, 7.0);
    let reach = 3.8;
    let pitch = 0.45;
    kit::lean_to(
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
    // The dark worked face behind, and the cut stone stacked under the roof.
    kit::block(
        &mut g,
        Mat::Void,
        0.8,
        vec3(FACE - 0.05, y0 + 0.3, 0.0),
        vec3(FACE + 0.1, y1 - 0.3, top.z - 0.6),
        0.0,
    );
    for y in [y0 + 0.34, y1 - 0.34] {
        kit::block(
            &mut g,
            Mat::Oak,
            0.78,
            vec3(FACE - 0.2, y - 0.21, 0.0),
            vec3(FACE + 0.36, y + 0.21, top.z - 0.65),
            0.08,
        );
    }
    for (x, y, z, s) in [
        (FACE + 1.3, -1.9, 0.0, 1.5),
        (FACE + 1.3, -0.2, 0.0, 1.5),
        (FACE + 1.3, 1.4, 0.0, 1.5),
        (FACE + 1.2, -1.1, 1.5 * 0.85, 1.4),
        (FACE + 1.4, 0.55, 1.5 * 0.85, 1.45),
    ] {
        cut_block(&mut g, &mut rng, vec3(x, y, z), s);
    }

    // The crane: a timber gantry on the right, two stout posts and a beam running back to the
    // crag, braced at both heads, a winding drum on the front post and a cut block hanging from
    // the pulley on its chain.
    let (cy, top) = (CRANE_BACK.y, CRANE_HEIGHT);
    let (front, back) = (4.58, CRANE_BACK.x);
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
            vec3(x + s * 0.4, cy + 0.3, top - 2.6),
            vec3(x + s * 2.4, cy + 0.3, top + 0.1),
            Vec3::Y,
            0.5,
        );
    }
    // The winch's shaft passes through the front post. The guide rope comes off
    // the drum between the post and the hand wheel.
    let winch = vec3(front, cy, 3.4);
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Steel,
        0.81,
        winch - Vec3::Y * 0.62,
        winch + Vec3::Y * 1.53,
        0.17,
        8,
    );
    kit::rod(
        &mut g,
        Mat::DarkWood,
        Mat::Oak,
        1.0,
        winch + Vec3::Y * 0.52,
        winch + Vec3::Y * 0.91,
        0.48,
        10,
    );
    kit::wheel(
        &mut g,
        &mut rng,
        winch + Vec3::Y * 1.1,
        Vec3::Y,
        1.28,
        0.4,
        6,
    );
    let pulley = vec3(1.13, cy, top - 0.78);
    for side in [-1.0, 1.0] {
        let o = pulley + Vec3::Y * (side * 0.33);
        kit::block(
            &mut g,
            Mat::Iron,
            1.1,
            o - vec3(0.16, 0.08, 0.13),
            o + vec3(0.16, 0.08, 0.88),
            0.03,
        );
    }
    kit::wheel(&mut g, &mut rng, pulley, Vec3::Y, 0.66, 0.3, 5);
    kit::rod(
        &mut g,
        Mat::Iron,
        Mat::Steel,
        0.9,
        pulley - Vec3::Y * 0.49,
        pulley + Vec3::Y * 0.49,
        0.12,
        8,
    );
    kit::rope(
        &mut g,
        Mat::Iron,
        pulley + vec3(0.67, 0.0, 0.26),
        winch + vec3(-0.45, 0.7, -0.15),
        0.075,
    );

    // Linked rings down the free side of the pulley. A continuous iron sling
    // cradles the block, cut square where the straps bear on it.
    let start = pulley - Vec3::X * 0.7;
    let hook = start - Vec3::Z * 3.72;
    for k in 0..10 {
        kit::lathe(
            &mut g,
            Mat::Iron,
            1.22,
            start.lerp(hook, k as f32 / 9.0),
            if k % 2 == 0 { Vec3::X } else { Vec3::Y },
            &[(0.145, -0.06), (0.28, 0.0), (0.145, 0.06), (0.145, -0.06)],
            8,
        );
    }
    let bottom = hook - Vec3::Z * 2.64;
    let half = vec3(0.96, 0.87, 0.0);
    kit::block(
        &mut g,
        Mat::Rock,
        1.12,
        bottom - half,
        bottom + half + Vec3::Z * 1.65,
        0.14,
    );
    for side in [-1.0, 1.0] {
        let foot = bottom + Vec3::X * (side * 0.99) - Vec3::Z * 0.04;
        let shoulder = foot + Vec3::Z * 1.63;
        kit::rope(&mut g, Mat::Iron, hook, shoulder, 0.1);
        kit::rope(&mut g, Mat::Iron, shoulder, foot, 0.1);
    }
    kit::rope(
        &mut g,
        Mat::Iron,
        bottom - vec3(1.0, 0.0, 0.04),
        bottom + vec3(1.0, 0.0, -0.04),
        0.1,
    );

    // Blocks waiting at the crag's foot, the pick leaning on one.
    cut_block(&mut g, &mut rng, vec3(3.43, -1.5, 0.0), 1.55);
    cut_block(&mut g, &mut rng, vec3(5.2, -1.6, 0.0), 1.6);
    cut_block(&mut g, &mut rng, vec3(5.0, 1.0, 0.0), 1.4);
    pick(&mut g, vec3(5.0, -0.1, 0.15), vec3(5.1, -1.0, 1.52));
    kit::moss(&mut g, &mut rng, vec3(5.89, 4.12, 0.0), Vec3::ZERO, 0.86);
    kit::moss(&mut g, &mut rng, vec3(5.51, -5.27, 0.0), Vec3::ZERO, 1.14);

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
    kit::cut_stone(g, rng, at, vec3(s, s * 0.95, s * 0.85));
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

#[test]
fn the_crag_leaves_room_for_the_crane_post_and_its_footing() {
    let mut rng = Rng::new(0x0A44);
    let mut cliff = Geo::default();
    crag(&mut cliff, &mut rng);
    let mut post = Geo::default();
    kit::post(&mut post, &mut rng, CRANE_BACK, CRANE_HEIGHT, 1.0);
    let (lo, hi) = post.bounds();
    assert!(kit::clears(&cliff, lo, hi));
}
