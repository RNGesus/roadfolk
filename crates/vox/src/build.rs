//! Construction stages: a building as it goes up, made from its finished model.
//!
//! Every material belongs to a phase of the work: masonry and groundwork, the timber frame, the
//! walls, the roof, then the fittings (signs, tools, stock, plants). The phases follow one another,
//! and within a phase the work rises from its lowest part to its highest, so a half-timbered house
//! shows its stone plinth, then its posts and beams, then the plaster filling in, then the roof.
//! Scaffolding stands around the body of the building until it is done.
//!
//! [`stage_model`] does this to voxels (the voxel and fine styles), [`stage_scene`] to shapes (the
//! smooth style, which cuts each shape off at its phase's height).

use crate::shape::{Prim, Scene, Sdf, V3};
use crate::{Mat, Model, Theme};

/// The phases of the work, in order, and the natural rock a building stands on or against (mine
/// knolls), which is there from the start.
const PHASES: usize = 6;
const STANDING: usize = PHASES - 1;

/// Masonry up to this height (model units) is groundwork; above it, it goes up with the walls
/// (stone walls, towers, chimneys).
const PLINTH: f32 = 3.0;

/// The phase a material is built in, at height `z` (model units).
fn phase(m: Mat, z: f32) -> usize {
    use Mat::*;
    match m {
        Rock | Sandrock => STANDING,
        Stone | Sandstone | Dirt | Yard | Sand if z >= PLINTH => 2,
        Stone | Sandstone | Dirt | Yard | Sand => 0,
        Beam | PalmWood | Lacquer | Bamboo => 1,
        Plank | Plaster | Adobe | Paper | Dark => 2,
        Thatch | Tile | Shingle | DarkTile | Slate | Glaze => 3,
        _ => 4,
    }
}

/// How far each phase has got when `t` (0..1) of the whole work is done: 0 not started, 1 done.
/// Only the phases the model uses take a share of the work.
fn progress(used: [bool; PHASES], t: f32) -> [f32; PHASES] {
    let n = used[..STANDING].iter().filter(|&&u| u).count().max(1) as f32;
    let mut done = [1.0; PHASES];
    let mut rank = 0.0;
    for p in 0..STANDING {
        if used[p] {
            done[p] = (t * n - rank).clamp(0.0, 1.0);
            rank += 1.0;
        }
    }
    done
}

/// A box of scaffolding, in model units.
type Pole = (V3, V3);

/// Scaffolding around `body` (lo, hi in model units) up to `top`: poles at the corners and along
/// the back walls, and ledgers along the back walls every few units, all half a unit thick. The
/// front stays open so the work shows.
fn scaffold(body: (V3, V3), top: f32, size: V3) -> Vec<Pole> {
    let (lo, hi) = body;
    // One unit outside the walls, on cell centres, inside the model.
    let x0 = (lo[0] - 1.0).floor().max(0.0) + 0.25;
    let y0 = (lo[1] - 1.0).floor().max(0.0) + 0.25;
    let x1 = (hi[0] + 0.0).floor().min(size[0] - 1.0) + 0.25;
    let y1 = (hi[1] + 0.0).floor().min(size[1] - 1.0) + 0.25;
    let top = top.min(size[2] - 0.5).max(2.0);
    let pole = |x: f32, y: f32| ([x, y, 0.0], [x + 0.5, y + 0.5, top]);
    let mut v = vec![pole(x0, y0), pole(x1, y0), pole(x0, y1), pole(x1, y1)];
    let mid = |a: f32, b: f32| ((a + b) / 2.0).floor() + 0.25;
    if x1 - x0 > 7.0 {
        v.push(pole(mid(x0, x1), y0));
    }
    if y1 - y0 > 7.0 {
        v.push(pole(x0, mid(y0, y1)));
    }
    let mut z = 3.25;
    while z + 0.5 < top {
        v.push(([x0, y0, z], [x1 + 0.5, y0 + 0.5, z + 0.5]));
        v.push(([x0, y0, z], [x0 + 0.5, y1 + 0.5, z + 0.5]));
        z += 4.0;
    }
    v
}

/// The wood the scaffolding is lashed from in `theme`.
fn scaffold_wood(theme: Theme) -> Mat {
    match theme {
        Theme::Default => Mat::Plank,
        Theme::Desert => Mat::PalmWood,
        Theme::Asian => Mat::Bamboo,
    }
}

/// Whether a part in `phase` reaching up to `z` (model units) belongs to the body of the building,
/// which the scaffolding stands around: the frame, walls and roof, not the yard's low fences.
fn body_part(phase: usize, z: f32) -> bool {
    (1..=3).contains(&phase) && z >= 3.0
}

/// `m` (built from `scale` voxels per model unit) with `t` (0..1) of its construction done,
/// scaffolding around it unless it is finished.
pub fn stage_model(m: &Model, t: f32, scale: i32, theme: Theme) -> Model {
    let k = scale as f32;
    let phase_of = |v: u8, z: i32| Mat::of(v).map(|(mat, _)| phase(mat, (z as f32 + 0.5) / k));
    // The lowest and highest cell of each phase, and the body's box.
    let mut zr = [(i32::MAX, i32::MIN); PHASES];
    let mut used = [false; PHASES];
    let mut body = ([f32::MAX; 3], [f32::MIN; 3]);
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let Some(p) = phase_of(m.get(x, y, z), z) else { continue };
                used[p] = true;
                zr[p] = (zr[p].0.min(z), zr[p].1.max(z));
                if body_part(p, z as f32 / k) {
                    let c = [x as f32 / k, y as f32 / k, z as f32 / k];
                    body.0 = [0, 1, 2].map(|i| body.0[i].min(c[i]));
                    body.1 = [0, 1, 2].map(|i| body.1[i].max(c[i] + 1.0 / k));
                }
            }
        }
    }
    let done = progress(used, t);
    // A phase stands up to this cell height (exclusive).
    let reach = |p: usize| {
        let (lo, hi) = zr[p];
        lo + ((hi - lo + 1) as f32 * done[p]).round() as i32
    };
    let mut out = m.clone();
    let mut top = 0;
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let Some(p) = phase_of(m.get(x, y, z), z) else { continue };
                if z >= reach(p) {
                    out.set(x, y, z, 0);
                } else if body_part(p, z as f32 / k) {
                    top = top.max(z + 1);
                }
            }
        }
    }
    if t < 1.0 && body.0[0] < body.1[0] {
        let wood = scaffold_wood(theme).idx(1);
        let size = [m.w as f32 / k, m.d as f32 / k, m.h as f32 / k];
        for (lo, hi) in scaffold(body, top as f32 / k + 2.0, size) {
            fill(&mut out, lo, hi, k, wood);
        }
    }
    out
}

/// Sets the empty cells whose centres lie in the box `lo..hi` (model units) to `v`.
fn fill(m: &mut Model, lo: V3, hi: V3, k: f32, v: u8) {
    let cells = |a: f32, b: f32| (a * k - 0.5).ceil().max(0.0) as i32..=((b * k - 0.5).floor() as i32);
    for z in cells(lo[2], hi[2]) {
        for y in cells(lo[1], hi[1]) {
            for x in cells(lo[0], hi[0]) {
                if !m.solid(x, y, z) {
                    m.set(x, y, z, v);
                }
            }
        }
    }
}

/// The phases a shape of `mat` from `lo` to `hi` (heights) is built in, with the part of its height
/// in each: masonry that rises above the plinth is split there.
fn segments(mat: Mat, lo: f32, hi: f32) -> Vec<(usize, f32, f32)> {
    let (below, above) = (phase(mat, 0.0), phase(mat, PLINTH));
    if below == above || hi <= PLINTH {
        vec![(phase(mat, lo), lo, hi)]
    } else if lo >= PLINTH {
        vec![(above, lo, hi)]
    } else {
        vec![(below, lo, PLINTH), (above, PLINTH, hi)]
    }
}

/// `sc` with `t` (0..1) of its construction done, as [`stage_model`]: each shape is cut off at its
/// phase's height, scaffolding added unless it is finished.
pub fn stage_scene(sc: &Scene, t: f32) -> Scene {
    let mut zr = [(f32::MAX, f32::MIN); PHASES];
    let mut used = [false; PHASES];
    let mut body = ([f32::MAX; 3], [f32::MIN; 3]);
    let clamp = |(lo, hi): (V3, V3)| (lo.map(|v| v.max(0.0)), [hi[0].min(sc.w as f32), hi[1].min(sc.d as f32), hi[2].min(sc.h as f32)]);
    for p in &sc.prims {
        let Some(mat) = p.mat else { continue };
        let (lo, hi) = clamp(p.sdf.aabb());
        for (ph, z0, z1) in segments(mat, lo[2], hi[2]) {
            used[ph] = true;
            zr[ph] = (zr[ph].0.min(z0), zr[ph].1.max(z1));
            if body_part(ph, z1) {
                body.0 = [0, 1, 2].map(|i| body.0[i].min(lo[i]));
                body.1 = [0, 1, 2].map(|i| body.1[i].max(hi[i]));
            }
        }
    }
    let done = progress(used, t);
    let reach = |ph: usize| zr[ph].0 + (zr[ph].1 - zr[ph].0) * done[ph];
    let mut out = Scene { prims: Vec::with_capacity(sc.prims.len()), ..sc.clone() };
    let mut top: f32 = 0.0;
    let big = (sc.w + sc.d + sc.h) as f32;
    for p in &sc.prims {
        let Some(mat) = p.mat else {
            out.prims.push(p.clone());
            continue;
        };
        let (lo, hi) = clamp(p.sdf.aabb());
        let segs = segments(mat, lo[2], hi[2]);
        if segs.iter().all(|&(ph, _, z1)| done[ph] >= 1.0 || z1 <= reach(ph)) {
            out.prims.push(p.clone());
            if let Some(&(ph, _, z1)) = segs.last().filter(|&&(ph, _, z1)| body_part(ph, z1)) {
                top = top.max(z1.min(reach(ph)));
            }
            continue;
        }
        // Each segment up to its phase's height: the shape less what is above that height and
        // below the segment.
        for (ph, z0, z1) in segs {
            let cut = reach(ph);
            if done[ph] <= 0.0 || z0 >= cut {
                continue;
            }
            if body_part(ph, z1) {
                top = top.max(cut.min(z1));
            }
            let mut sdf = p.sdf.clone();
            let cut = cut.min(z1);
            if cut < hi[2] {
                sdf = Sdf::Minus(Box::new(sdf), Box::new(Sdf::Cube { lo: [-big, -big, cut], hi: [big, big, big], r: 0.0 }));
            }
            if z0 > lo[2] {
                sdf = Sdf::Minus(Box::new(sdf), Box::new(Sdf::Cube { lo: [-big, -big, -big], hi: [big, big, z0], r: 0.0 }));
            }
            out.prims.push(Prim { sdf, ..p.clone() });
        }
    }
    if t < 1.0 && body.0[0] < body.1[0] {
        let mat = Some(scaffold_wood(sc.theme));
        for (lo, hi) in scaffold(body, top + 2.0, [sc.w as f32, sc.d as f32, sc.h as f32]) {
            out.prims.push(Prim { sdf: Sdf::Cube { lo, hi, r: 0.05 }, mat, tone: Some(1) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_share_the_work() {
        let used = [true, false, true, true, false, true];
        assert_eq!(progress(used, 0.0), [0.0, 1.0, 0.0, 0.0, 1.0, 1.0]);
        assert_eq!(progress(used, 0.5), [1.0, 1.0, 0.5, 0.0, 1.0, 1.0]);
        assert_eq!(progress(used, 1.0), [1.0; PHASES]);
    }

    #[test]
    fn a_wall_rises_after_its_plinth() {
        let mut m = Model::new(12, 12, 10);
        for x in 2..10 {
            for y in 2..10 {
                m.set(x, y, 0, Mat::Stone.idx(0));
                for z in 1..8 {
                    m.set(x, y, z, Mat::Plaster.idx(0));
                }
            }
        }
        let early = stage_model(&m, 0.25, 1, Theme::Default);
        assert!(early.solid(5, 5, 0) && !early.solid(5, 5, 1), "only the plinth at a quarter");
        let late = stage_model(&m, 0.75, 1, Theme::Default);
        assert!(late.solid(5, 5, 3) && !late.solid(5, 5, 7), "the wall half up at three quarters");
        let done = stage_model(&m, 1.0, 1, Theme::Default);
        assert!((0..m.h).all(|z| done.get(5, 5, z) == m.get(5, 5, z)));
        // Scaffolding stands outside the wall until the end.
        assert!(late.solid(1, 1, 1) && !done.solid(1, 1, 1));
    }
}
