//! Worker poses and their tools, sampled by the game's pixel settler renderer.

use crate::Mat::*;
use crate::shape::{Scene, V3};

/// What a worker does out of doors, each shown in [`POSE_FRAMES`] frames by [`worker`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pose {
    /// Swinging an axe at a tree.
    Chop,
    /// Swinging a pick at stone.
    Pick,
    /// Digging with a spade (planting a tree).
    Dig,
    /// Holding a rod over the water.
    Fish,
    /// Mowing grain with a scythe.
    Reap,
    /// Scattering seed from a bag.
    Sow,
    /// Drawing a bow.
    Shoot,
}

impl Pose {
    pub const ALL: [Pose; 7] = [
        Pose::Chop,
        Pose::Pick,
        Pose::Dig,
        Pose::Fish,
        Pose::Reap,
        Pose::Sow,
        Pose::Shoot,
    ];
}

/// Frames of each [`Pose`].
pub const POSE_FRAMES: usize = 3;

/// The offset of a centered 4 × 4 settler in the 10 × 10 tool scene.
pub const WORKER_OFFSET: f32 = 3.0;

/// The tools for this pose, along with the right and left grips and the stance in settler coordinates.
/// The pixel renderer places its figure over the tools, facing +x.
pub fn worker(pose: Pose, frame: usize) -> (Scene, [V3; 2], f32) {
    let mut s = Scene::new(10, 10, 11);
    let o = |p: V3| [p[0] + WORKER_OFFSET, p[1] + WORKER_OFFSET, p[2]];
    let f = frame % POSE_FRAMES;
    let lerp = |a: V3, b: V3, k: f32| {
        [
            a[0] + (b[0] - a[0]) * k,
            a[1] + (b[1] - a[1]) * k,
            a[2] + (b[2] - a[2]) * k,
        ]
    };
    let dir = |a: V3, b: V3| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        d.map(|v| v / l)
    };
    // Hands (far = right, near = left), the feet's stride, and the tool.
    let (hands, stride): ([V3; 2], f32) = match pose {
        Pose::Chop | Pose::Pick => {
            // Keep the grips in front of the face even on the backswing.
            // Swing the blade overhead, then forward and down to strike.
            let (h, u) = [
                ([3.68, 2.0, 7.10], [-0.6, 0.0, 0.8]),
                ([3.72, 2.0, 6.48], [0.5, 0.0, 0.87]),
                ([3.64, 2.0, 3.58], [0.82, 0.0, -0.57]),
            ][f];
            let head = [h[0] + u[0] * 2.4, h[1], h[2] + u[2] * 2.4];
            s.rod(
                Beam,
                o([h[0] - u[0] * 0.92, h[1], h[2] - u[2] * 0.92]),
                o(head),
                0.22,
            )
            .tone(2);
            // The cutting edge leads the swing: perpendicular to the haft, ahead of it.
            let e = [u[2], 0.0, -u[0]];
            if pose == Pose::Chop {
                s.obox(
                    Iron,
                    o([head[0] + e[0] * 0.3, head[1], head[2] + e[2] * 0.3]),
                    u,
                    [0.42, 0.13, 0.66],
                    0.0,
                )
                .tone(2);
            } else {
                for k in [1.0, -1.0] {
                    let tip = [
                        head[0] + e[0] * 1.15 * k - u[0] * 0.3,
                        head[1],
                        head[2] + e[2] * 1.15 * k - u[2] * 0.3,
                    ];
                    s.rod(Iron, o(head), o(tip), 0.19).tone(1);
                }
            }
            (
                [
                    [h[0], 1.85, h[2]],
                    [h[0] - u[0] * 0.65, 2.15, h[2] - u[2] * 0.65],
                ],
                0.18,
            )
        }
        Pose::Dig => {
            // The blade in the ground, levering, lifting a clod.
            let (top, blade) = [
                ([3.76, 2.1, 5.34], [4.4, 2.0, 0.7]),
                ([3.40, 2.1, 4.98], [4.8, 2.0, 0.9]),
                ([3.55, 2.0, 4.0], [5.5, 2.0, 2.4]),
            ][f];
            let u = dir(top, blade);
            s.rod(Beam, o(top), o(blade), 0.2).tone(2);
            s.rod(
                Beam,
                o(lerp(top, blade, -0.08)),
                o([top[0], top[1] + 0.001, top[2] + 0.05]),
                0.28,
            )
            .tone(1);
            s.obox(
                Iron,
                o([blade[0] + u[0] * 0.45, blade[1], blade[2] + u[2] * 0.45]),
                u,
                [0.62, 0.52, 0.1],
                0.0,
            )
            .tone(2);
            if f > 0 {
                s.ellipsoid(
                    Dirt,
                    o([blade[0] + u[0] * 0.5, blade[1], blade[2] + u[2] * 0.5 + 0.3]),
                    [0.4, 0.38, 0.28],
                )
                .tone(0);
            }
            ([lerp(top, blade, 0.05), lerp(top, blade, 0.4)], 0.4)
        }
        Pose::Fish => {
            let butt = [2.3, 2.1, 3.3];
            let tip = [[6.2, 2.2, 7.4], [6.3, 2.2, 6.9], [6.1, 2.2, 7.7]][f];
            s.rod(Beam, o(butt), o(tip), 0.15).tone(1);
            s.rod(Plaster, o(tip), o([tip[0] + 0.4, 2.2, 0.05]), 0.1)
                .tone(2);
            ([lerp(butt, tip, 0.12), lerp(butt, tip, 0.3)], 0.25)
        }
        Pose::Reap => {
            // The scythe swung about the body from the right to the left.
            let a = [-0.75, 0.0, 0.75][f];
            let turn = |p: V3| {
                let (sn, c) = (a as f32).sin_cos();
                let (dx, dy) = (p[0] - 2.0, p[1] - 2.0);
                [2.0 + dx * c - dy * sn, 2.0 + dx * sn + dy * c, p[2]]
            };
            let (top, foot) = ([2.4, 1.4, 4.8], [4.4, 2.5, 0.7]);
            s.rod(Beam, o(turn(top)), o(turn(foot)), 0.19).tone(2);
            s.rod(
                Beam,
                o(turn(lerp(top, foot, 0.45))),
                o(turn([3.4, 2.6, 3.3])),
                0.15,
            )
            .tone(1);
            // The blade runs off to the left of the snath, along the ground, curving back.
            let tip = turn([3.6, 5.75, 0.48]);
            let mid = turn([4.5, 3.95, 0.55]);
            s.bar(Iron, o(turn(foot)), o(mid), 0.45, 0.1).tone(3);
            s.bar(Iron, o(mid), o(tip), 0.32, 0.1).tone(3);
            ([turn(lerp(top, foot, 0.1)), turn([3.4, 2.6, 3.3])], 0.22)
        }
        Pose::Sow => {
            // The seed bag on the right hip; the left hand casts in an arc.
            s.ellipsoid(Canvas, o([2.3, 0.55, 3.0]), [0.6, 0.45, 0.7])
                .tone(1);
            s.rod(Bark, o([2.3, 0.7, 3.6]), o([2.0, 3.0, 5.0]), 0.06)
                .tone(0);
            let hand = [[1.2, 3.6, 3.1], [3.0, 3.7, 3.9], [3.6, 4.2, 5.0]][f];
            if f == 2 {
                for k in 0..7 {
                    let (dx, dy, dz) = (
                        (k % 3) as f32 * 0.55,
                        (k / 3) as f32 * 0.5,
                        -(k % 4) as f32 * 0.45,
                    );
                    s.ellipsoid(Grain, o([4.2 + dx, 4.0 + dy, 4.6 + dz]), [0.17, 0.17, 0.17])
                        .tone(2);
                }
            }
            ([[2.3, 0.9, 3.4], hand], if f == 1 { 0.6 } else { -0.3 })
        }
        Pose::Shoot => {
            // Bow held out in the left hand, the right drawing the string to the chin.
            let grip = [4.95, 2.1, 5.0];
            let (upper, lower) = ([4.12, 2.1, 7.5], [4.12, 2.1, 2.5]);
            for (mid, end) in [([4.8, 2.1, 6.3], upper), ([4.8, 2.1, 3.7], lower)] {
                s.rod(Bark, o(grip), o(mid), 0.17).tone(1);
                s.rod(Bark, o(mid), o(end), 0.14).tone(1);
            }
            let draw = [[3.65, 2.1, 5.0], [2.75, 2.1, 5.1], [4.08, 2.1, 5.0]][f];
            s.rod(Plaster, o(upper), o(draw), 0.06).tone(2);
            s.rod(Plaster, o(draw), o(lower), 0.06).tone(2);
            if f < 2 {
                s.rod(Beam, o(draw), o([5.84, 2.1, 5.0]), 0.12).tone(2);
                s.ellipsoid(Iron, o([5.95, 2.1, 5.0]), [0.26, 0.13, 0.13])
                    .tone(2);
            }
            let back = if f == 2 { [2.2, 2.3, 5.3] } else { draw };
            ([back, grip], 0.22)
        }
    };
    (s, hands, stride)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_tools_fit_their_scenes() {
        for pose in Pose::ALL {
            for f in 0..POSE_FRAMES {
                let (sc, hands, stride) = worker(pose, f);
                let margin = 0.3;
                let [w, d, h] = [sc.w, sc.d, sc.h].map(|n| n as f32 + margin);
                // Tools can dip below ground (e.g. the spade).
                let fits = |lo: V3, hi: V3| {
                    lo[0] >= -margin && lo[1] >= -margin && hi[0] <= w && hi[1] <= d && hi[2] <= h
                };
                assert!(!sc.prims.is_empty(), "{pose:?} {f} has no tool");
                for p in &sc.prims {
                    let (lo, hi) = p.sdf.aabb();
                    assert!(fits(lo, hi), "{pose:?} {f}: {:?} leaves the box", p.sdf);
                }
                for (i, [x, y, z]) in hands.into_iter().enumerate() {
                    let hand = [x + WORKER_OFFSET, y + WORKER_OFFSET, z];
                    assert!(
                        fits(hand, hand) && z >= -margin,
                        "{pose:?} {f} hand {i} leaves the box: {hand:?}"
                    );
                    let distance = sc
                        .prims
                        .iter()
                        .map(|p| p.sdf.d(hand))
                        .fold(f32::INFINITY, f32::min);
                    // The free sowing hand reaches about 2.053 units from the nearest prim.
                    assert!(
                        distance <= 2.1,
                        "{pose:?} {f} hand {i} is {distance} units from the tool"
                    );
                }
                // Keep the stance within the pixel settler's normal walk stride, in either direction.
                assert!(
                    (-1.0..=1.0).contains(&stride),
                    "{pose:?} {f} has invalid stride {stride}"
                );
            }
        }
    }
}
