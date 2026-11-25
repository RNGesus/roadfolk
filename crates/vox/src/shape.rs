//! Models described as smooth shapes (signed distance fields) instead of voxels. The same
//! [`Scene`] can be rendered smooth ([`render`]), turned into voxels of any size ([`voxelize`]),
//! or into voxels with sloped cells ([`voxelize_sloped`]), all with the voxel baker's light,
//! palette and outlines.
//!
//! A scene is a list of shapes in order: each one paints its material over what came before, and
//! a carve removes what came before. Flat patches on the ground (fields, ponds, rails, paths) and
//! the yard around everything make up its ground layer. The parts the models are built from are in
//! [`crate::parts`], the models in [`crate::models`].

use crate::bake::{self, Baked, A, H};
use crate::{hash, kit, look, Mat, Model, Theme};

pub type V3 = [f32; 3];

#[derive(Clone, Debug)]
pub enum Sdf {
    /// A box from `lo` to `hi`, its edges rounded by `r`.
    Cube { lo: V3, hi: V3, r: f32 },
    /// A cylinder along `axis` (0 = x, 1 = y, 2 = z) through `c` (the other two coordinates, in
    /// order), from `lo` to `hi` along the axis.
    Cyl { axis: usize, c: (f32, f32), r: f32, lo: f32, hi: f32 },
    /// An upright frustum: radius `r0` at `z0` to `r1` at `z1` (a cone if `r1` is 0).
    Frustum { c: (f32, f32), z0: f32, z1: f32, r0: f32, r1: f32 },
    Ellipsoid { c: V3, r: V3 },
    /// A gable prism over `lo..hi` from `z0`, ridge along x (`along_x`) or y, rising `slope` per
    /// unit towards the ridge.
    Gable { lo: (f32, f32), hi: (f32, f32), z0: f32, along_x: bool, slope: f32 },
    /// A round rod of radius `r` from `a` to `b` (braces, handles, poles, limbs).
    Capsule { a: V3, b: V3, r: f32 },
    /// A box of half-size `half` about `c` along the unit axes `ax` (tilted plates: awnings,
    /// brackets, rafters), edges rounded by `r`.
    Obox { c: V3, ax: [V3; 3], half: V3, r: f32 },
    /// A roof `t` thick over `lo..hi` (the eaves), ridge along x (`along_x`) or y, rising `rise`
    /// from `z0` at the eaves to the ridge. See [`RoofShape`].
    Roof { lo: (f32, f32), hi: (f32, f32), z0: f32, along_x: bool, rise: f32, t: f32, shape: RoofShape },
    /// The first with the second cut away.
    Minus(Box<Sdf>, Box<Sdf>),
}

/// The profile of an [`Sdf::Roof`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofShape {
    /// Slopes on all four sides (a pyramid on a square), else gable ends.
    pub hip: bool,
    /// 0 for straight slopes; towards 1 the slope is shallow at the eaves and steep at the ridge.
    pub curve: f32,
    /// How far the corners of the eaves turn up.
    pub curl: f32,
    /// Filled down to `z0 - t` (gable ends, attics) instead of a shell.
    pub solid: bool,
}

impl RoofShape {
    pub const STRAIGHT_HIP: RoofShape = RoofShape { hip: true, curve: 0.0, curl: 0.0, solid: false };
}

/// The axes of an [`Sdf::Roof`] at `p`: (along the ridge, across it) with their ranges.
fn roof_axes(p: V3, lo: (f32, f32), hi: (f32, f32), along_x: bool) -> (f32, f32, f32, f32, f32, f32) {
    if along_x {
        (p[0], p[1], lo.0, hi.0, lo.1, hi.1)
    } else {
        (p[1], p[0], lo.1, hi.1, lo.0, hi.0)
    }
}

/// Height of the roof surface above `z0` at (along, across), and a bound on its slope.
pub(crate) fn roof_height(a: f32, c: f32, (a0, a1, c0, c1): (f32, f32, f32, f32), rise: f32, sh: RoofShape) -> (f32, f32) {
    let hd = ((c1 - c0) / 2.0).max(0.01);
    let ha = (a1 - a0) / 2.0;
    let ic = hd - (c - (c0 + c1) / 2.0).abs();
    let ia = ha - (a - (a0 + a1) / 2.0).abs();
    let inset = if sh.hip { ic.min(ia) } else { ic };
    let s = (inset / hd).clamp(0.0, 1.0);
    let prof = (1.0 - sh.curve) * s + sh.curve * s * s;
    // The corners turn up: strongest at the corner itself, fading along the eaves and up the slope.
    let reach = hd * 0.9;
    let near = if sh.hip { ic.max(ia) } else { ia };
    let w = (1.0 - near.max(0.0) / reach).clamp(0.0, 1.0);
    let lift = sh.curl * w * w * (1.0 - s) * (1.0 - s);
    let slope = rise / hd * (1.0 + sh.curve) + sh.curl * (2.0 / reach + 2.0 / hd);
    (rise * prof + lift, slope)
}

fn dir_turned(v: V3) -> V3 {
    [-v[1], v[0], v[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn len2(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

/// A quarter turn about the vertical axis on a footprint `d` deep: (x, y) -> (d - y, x), the same
/// turn as [`Model::rotated`].
fn turn_xy(d: f32, (x, y): (f32, f32)) -> (f32, f32) {
    (d - y, x)
}

impl Sdf {
    /// Signed distance (negative inside); exact or a slight underestimate.
    pub fn d(&self, p: V3) -> f32 {
        match *self {
            Sdf::Cube { lo, hi, r } => {
                let q: [f32; 3] = [0, 1, 2].map(|i| (p[i] - (lo[i] + hi[i]) / 2.0).abs() - ((hi[i] - lo[i]) / 2.0 - r));
                let out = [q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)];
                (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - r
            }
            Sdf::Cyl { axis, c, r, lo, hi } => {
                let (o1, o2) = match axis {
                    0 => (1, 2),
                    1 => (0, 2),
                    _ => (0, 1),
                };
                let radial = len2(p[o1] - c.0, p[o2] - c.1) - r;
                let along = (lo - p[axis]).max(p[axis] - hi);
                len2(radial.max(0.0), along.max(0.0)) + radial.max(along).min(0.0)
            }
            Sdf::Frustum { c, z0, z1, r0, r1 } => {
                let h = z1 - z0;
                let t = ((p[2] - z0) / h).clamp(0.0, 1.0);
                let radial = len2(p[0] - c.0, p[1] - c.1) - (r0 + (r1 - r0) * t);
                (radial * h / len2(h, r0 - r1)).max(z0 - p[2]).max(p[2] - z1)
            }
            Sdf::Ellipsoid { c, r } => {
                let k = [0, 1, 2].map(|i| (p[i] - c[i]) / r[i]);
                ((k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt() - 1.0) * r[0].min(r[1]).min(r[2])
            }
            Sdf::Gable { lo, hi, z0, along_x, slope } => {
                let (a, c, a0, a1, c0, c1) = if along_x { (p[0], p[1], lo.0, hi.0, lo.1, hi.1) } else { (p[1], p[0], lo.1, hi.1, lo.0, hi.0) };
                let half = (c1 - c0) / 2.0;
                let roof = ((p[2] - z0) + slope * ((c - (c0 + c1) / 2.0).abs() - half)) / len2(1.0, slope);
                roof.max(z0 - p[2]).max(a0 - a).max(a - a1)
            }
            Sdf::Capsule { a, b, r } => {
                let (pa, ba) = ([0, 1, 2].map(|i| p[i] - a[i]), [0, 1, 2].map(|i| b[i] - a[i]));
                let h = (bake::dotf(pa, ba) / bake::dotf(ba, ba).max(1e-6)).clamp(0.0, 1.0);
                let q = [0, 1, 2].map(|i| pa[i] - ba[i] * h);
                bake::dotf(q, q).sqrt() - r
            }
            Sdf::Obox { c, ax, half, r } => {
                let q: [f32; 3] = [0, 1, 2].map(|i| bake::dotf([p[0] - c[0], p[1] - c[1], p[2] - c[2]], ax[i]).abs() - (half[i] - r));
                let out = [q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)];
                (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - r
            }
            Sdf::Roof { lo, hi, z0, along_x, rise, t, shape } => {
                let (a, c, a0, a1, c0, c1) = roof_axes(p, lo, hi, along_x);
                let (h, slope) = roof_height(a, c, (a0, a1, c0, c1), rise, shape);
                let l = len2(1.0, slope);
                let top = (p[2] - z0 - h) / l;
                let bottom = if shape.solid { z0 - t - p[2] } else { (z0 + h - t - p[2]) / l };
                top.max(bottom).max(a0 - a).max(a - a1).max(c0 - c).max(c - c1)
            }
            Sdf::Minus(ref a, ref b) => a.d(p).max(-b.d(p)),
        }
    }

    /// Bounding box.
    pub fn aabb(&self) -> (V3, V3) {
        match *self {
            Sdf::Cube { lo, hi, .. } => (lo, hi),
            Sdf::Cyl { axis, c, r, lo, hi } => {
                let mut a = [0.0; 3];
                let mut b = [0.0; 3];
                let others: Vec<usize> = (0..3).filter(|&i| i != axis).collect();
                a[axis] = lo;
                b[axis] = hi;
                a[others[0]] = c.0 - r;
                b[others[0]] = c.0 + r;
                a[others[1]] = c.1 - r;
                b[others[1]] = c.1 + r;
                (a, b)
            }
            Sdf::Frustum { c, z0, z1, r0, r1 } => {
                let r = r0.max(r1);
                ([c.0 - r, c.1 - r, z0], [c.0 + r, c.1 + r, z1])
            }
            Sdf::Ellipsoid { c, r } => ([c[0] - r[0], c[1] - r[1], c[2] - r[2]], [c[0] + r[0], c[1] + r[1], c[2] + r[2]]),
            Sdf::Gable { lo, hi, z0, along_x, slope } => {
                let half = if along_x { hi.1 - lo.1 } else { hi.0 - lo.0 } / 2.0;
                ([lo.0, lo.1, z0], [hi.0, hi.1, z0 + half * slope])
            }
            Sdf::Capsule { a, b, r } => ([0, 1, 2].map(|i| a[i].min(b[i]) - r), [0, 1, 2].map(|i| a[i].max(b[i]) + r)),
            Sdf::Obox { c, ax, half, .. } => {
                let e = [0, 1, 2].map(|k| (0..3).map(|i| ax[i][k].abs() * half[i]).sum::<f32>());
                ([0, 1, 2].map(|k| c[k] - e[k]), [0, 1, 2].map(|k| c[k] + e[k]))
            }
            Sdf::Roof { lo, hi, z0, rise, t, shape, .. } => ([lo.0, lo.1, z0 - t], [hi.0, hi.1, z0 + rise + shape.curl]),
            Sdf::Minus(ref a, _) => a.aabb(),
        }
    }

    /// The shape turned a quarter about the vertical axis on a footprint `d` deep.
    pub fn turned(&self, d: f32) -> Sdf {
        let t = |p: (f32, f32)| turn_xy(d, p);
        match *self {
            Sdf::Cube { lo, hi, r } => Sdf::Cube { lo: [d - hi[1], lo[0], lo[2]], hi: [d - lo[1], hi[0], hi[2]], r },
            Sdf::Cyl { axis: 2, c, r, lo, hi } => Sdf::Cyl { axis: 2, c: t(c), r, lo, hi },
            // Along x becomes along y and the other way round.
            Sdf::Cyl { axis: 0, c, r, lo, hi } => Sdf::Cyl { axis: 1, c: (d - c.0, c.1), r, lo, hi },
            Sdf::Cyl { c, r, lo, hi, .. } => Sdf::Cyl { axis: 0, c, r, lo: d - hi, hi: d - lo },
            Sdf::Frustum { c, z0, z1, r0, r1 } => Sdf::Frustum { c: t(c), z0, z1, r0, r1 },
            Sdf::Ellipsoid { c, r } => {
                let (x, y) = t((c[0], c[1]));
                Sdf::Ellipsoid { c: [x, y, c[2]], r: [r[1], r[0], r[2]] }
            }
            Sdf::Gable { lo, hi, z0, along_x, slope } => Sdf::Gable { lo: (d - hi.1, lo.0), hi: (d - lo.1, hi.0), z0, along_x: !along_x, slope },
            Sdf::Capsule { a, b, r } => {
                let (ax, ay) = t((a[0], a[1]));
                let (bx, by) = t((b[0], b[1]));
                Sdf::Capsule { a: [ax, ay, a[2]], b: [bx, by, b[2]], r }
            }
            Sdf::Obox { c, ax, half, r } => {
                let (x, y) = t((c[0], c[1]));
                Sdf::Obox { c: [x, y, c[2]], ax: ax.map(dir_turned), half, r }
            }
            Sdf::Roof { lo, hi, z0, along_x, rise, t: th, shape } => Sdf::Roof { lo: (d - hi.1, lo.0), hi: (d - lo.1, hi.0), z0, along_x: !along_x, rise, t: th, shape },
            Sdf::Minus(ref a, ref b) => Sdf::Minus(Box::new(a.turned(d)), Box::new(b.turned(d))),
        }
    }
}

#[derive(Clone)]
pub struct Prim {
    pub sdf: Sdf,
    /// `None` carves away what came before.
    pub mat: Option<Mat>,
    /// One fixed shade of the material's ramp instead of its pattern (sills, rims, hoops).
    pub tone: Option<u8>,
}

/// A material, with a fixed shade or none (patterned).
pub type Paint = (Mat, Option<u8>);

/// A flat patch of the ground layer.
#[derive(Clone, Copy, Debug)]
pub enum Patch {
    /// A rectangle, its edges ragged if `soft`.
    Rect { lo: (f32, f32), hi: (f32, f32), soft: bool },
    /// A disc with a ragged rim (ponds).
    Disc { c: (f32, f32), r: f32 },
}

impl Patch {
    fn contains(&self, x: f32, y: f32) -> bool {
        match *self {
            Patch::Rect { lo, hi, soft } => {
                let e = if soft { ragged(x, y) * 0.6 } else { 0.0 };
                x >= lo.0 + e && x < hi.0 - e && y >= lo.1 + e && y < hi.1 - e
            }
            Patch::Disc { c, r } => len2(x - c.0, y - c.1) + ragged(x, y) * 0.8 <= r,
        }
    }

    fn turned(&self, d: f32) -> Patch {
        match *self {
            Patch::Rect { lo, hi, soft } => Patch::Rect { lo: (d - hi.1, lo.0), hi: (d - lo.1, hi.0), soft },
            Patch::Disc { c, r } => Patch::Disc { c: turn_xy(d, c), r },
        }
    }
}

/// 0..1, changing every 2/3 unit: for ragged rims.
fn ragged(x: f32, y: f32) -> f32 {
    (hash((x * 1.5).floor() as i32, (y * 1.5).floor() as i32, 0, 7) % 100) as f32 / 100.0
}

/// A patch of ground: `mat` at ramp position `shade` (see [`look::ramp_at`]).
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub patch: Patch,
    pub mat: Mat,
    pub shade: f32,
}

/// A model as shapes, on a footprint of `w` × `d` model units (one unit = one voxel of the normal
/// grid), `h` high. Builder coordinates are shifted by `margin` in x and y, which is open yard.
#[derive(Clone)]
pub struct Scene {
    pub w: i32,
    pub d: i32,
    pub h: i32,
    pub margin: f32,
    pub prims: Vec<Prim>,
    pub ground: Vec<Ground>,
    /// Corner rounding of the yard that fills the footprint, if there is one.
    pub yard: Option<f32>,
    /// The building tradition the parts are drawn in; it also swaps some materials (see
    /// [`Theme::swap`]) as shapes are added.
    pub theme: Theme,
    /// Where the model gives off smoke, steam, sparks or glow while it works (see [`Scene::emit`]).
    pub emitters: Vec<Emitter>,
    /// Fenced ground where the game keeps live animals (see [`Scene::pen`]).
    pub pens: Vec<Pen>,
}

/// A fenced pen the game keeps animals in (a pig farm's pigs, a breeder's donkeys), in scene
/// coordinates like [`Emitter::at`]. Not baked: the game draws the animals walking about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pen {
    /// The open ground inside the fence (x, y).
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    /// A gap in the fence where animals leave for the flag, if they leave from this pen.
    pub gate: Option<[f32; 2]>,
}

/// What a building gives off while it works. Not baked: the game draws these over the sprite.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Emit {
    /// Grey wood smoke rising from a chimney or flue.
    Smoke,
    /// Thick dark smoke (a furnace).
    Soot,
    /// White steam that thins out quickly (a brewing kettle).
    Steam,
    /// Short-lived bright sparks thrown up and falling (a forge, a grindstone, a furnace top).
    Sparks,
    /// A flickering glow over a fire.
    Glow,
    /// Pale dust or chips puffing low (a saw).
    Dust,
}

/// One place a model emits from, in scene coordinates (the yard margin included).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Emitter {
    pub kind: Emit,
    pub at: V3,
}

impl Scene {
    pub fn new(w: i32, d: i32, h: i32, margin: i32) -> Scene {
        Scene {
            w: w + 2 * margin,
            d: d + 2 * margin,
            h,
            margin: margin as f32,
            prims: Vec::new(),
            ground: Vec::new(),
            yard: None,
            theme: Theme::Default,
            emitters: Vec::new(),
            pens: Vec::new(),
        }
    }

    /// The scene drawn in `theme`.
    pub fn themed(mut self, theme: Theme) -> Scene {
        self.theme = theme;
        self
    }

    /// Fills the footprint with a yard (under any other ground patches).
    pub fn with_yard(mut self) -> Scene {
        self.yard = Some(self.w.min(self.d) as f32 * 0.3);
        self
    }

    /// Marks `at` (builder coordinates) as giving off `kind` while the building works.
    pub fn emit(&mut self, kind: Emit, at: V3) -> &mut Scene {
        let at = self.o(at);
        self.emitters.push(Emitter { kind, at });
        self
    }

    /// A pen for live animals: open ground from `lo` to `hi` inside a fence, and the `gate` they
    /// leave by, if any.
    pub fn pen(&mut self, lo: [f32; 2], hi: [f32; 2], gate: Option<[f32; 2]>) -> &mut Scene {
        let m = self.margin;
        let at = |p: [f32; 2]| [p[0] + m, p[1] + m];
        self.pens.push(Pen { lo: at(lo), hi: at(hi), gate: gate.map(at) });
        self
    }

    pub(crate) fn o(&self, p: V3) -> V3 {
        [p[0] + self.margin, p[1] + self.margin, p[2]]
    }

    pub(crate) fn o2(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 + self.margin, p.1 + self.margin)
    }

    pub fn add(&mut self, mat: Mat, sdf: Sdf) -> &mut Scene {
        let mat = self.theme.swap(mat);
        self.prims.push(Prim { sdf, mat: Some(mat), tone: None });
        self
    }

    /// A box of half-size `half` about `c`, its first axis along `u` and its second horizontal
    /// (unless `u` is upright), rounded by `r`.
    pub fn obox(&mut self, mat: Mat, c: V3, u: V3, half: V3, r: f32) -> &mut Scene {
        let c = self.o(c);
        let ul = bake::dotf(u, u).sqrt().max(1e-6);
        let u = u.map(|v| v / ul);
        let side = if u[0].abs() < 1e-4 && u[1].abs() < 1e-4 { [0.0, 1.0, 0.0] } else { cross([0.0, 0.0, 1.0], u) };
        let sl = bake::dotf(side, side).sqrt();
        let v = side.map(|k| k / sl);
        let w = cross(u, v);
        self.add(mat, Sdf::Obox { c, ax: [u, v, w], half, r })
    }

    /// A flat bar from `a` to `b`, `w` wide (level across) and `t` thick: rafters, brackets,
    /// awnings.
    pub fn bar(&mut self, mat: Mat, a: V3, b: V3, w: f32, t: f32) -> &mut Scene {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = bake::dotf(u, u).sqrt();
        let c = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
        self.obox(mat, c, u, [len / 2.0, w / 2.0, t / 2.0], 0.0)
    }

    /// A roof shell of `mat` (see [`Sdf::Roof`]) over the eaves `lo..hi`.
    #[allow(clippy::too_many_arguments)]
    pub fn shaped_roof(&mut self, mat: Mat, lo: (f32, f32), hi: (f32, f32), z0: f32, along_x: bool, rise: f32, t: f32, shape: RoofShape) -> &mut Scene {
        let (lo, hi) = (self.o2(lo), self.o2(hi));
        self.add(mat, Sdf::Roof { lo, hi, z0, along_x, rise, t, shape })
    }

    /// Gives the shape added last one fixed shade of its ramp.
    pub fn tone(&mut self, t: u8) -> &mut Scene {
        if let Some(p) = self.prims.last_mut() {
            p.tone = Some(t);
        }
        self
    }

    /// A rod from `a` to `b`.
    pub fn rod(&mut self, mat: Mat, a: V3, b: V3, r: f32) -> &mut Scene {
        let (a, b) = (self.o(a), self.o(b));
        self.add(mat, Sdf::Capsule { a, b, r })
    }

    pub fn cube(&mut self, mat: Mat, lo: V3, hi: V3) -> &mut Scene {
        self.rounded(mat, lo, hi, 0.0)
    }

    pub fn rounded(&mut self, mat: Mat, lo: V3, hi: V3, r: f32) -> &mut Scene {
        let (lo, hi) = (self.o(lo), self.o(hi));
        self.add(mat, Sdf::Cube { lo, hi, r })
    }

    pub fn carve(&mut self, lo: V3, hi: V3) -> &mut Scene {
        let (lo, hi) = (self.o(lo), self.o(hi));
        self.prims.push(Prim { sdf: Sdf::Cube { lo, hi, r: 0.0 }, mat: None, tone: None });
        self
    }

    /// Removes an upright cylinder of what came before (wells, hollow stacks).
    pub fn carve_cyl(&mut self, c: (f32, f32), r: f32, z0: f32, z1: f32) -> &mut Scene {
        let c = self.o2(c);
        self.prims.push(Prim { sdf: Sdf::Cyl { axis: 2, c, r, lo: z0, hi: z1 }, mat: None, tone: None });
        self
    }

    /// Carves a cylinder along `axis` (as [`Scene::cyl`]) out of what is there so far.
    pub fn carve_along(&mut self, axis: usize, c: (f32, f32), r: f32, lo: f32, hi: f32) -> &mut Scene {
        self.cyl(Mat::Dark, axis, c, r, lo, hi);
        self.prims.last_mut().unwrap().mat = None;
        self
    }

    /// A cylinder along `axis`; `c` are the other two coordinates, `lo..hi` the extent along it.
    pub fn cyl(&mut self, mat: Mat, axis: usize, c: (f32, f32), r: f32, lo: f32, hi: f32) -> &mut Scene {
        let m = self.margin;
        let (c, lo, hi) = match axis {
            0 | 1 => ((c.0 + m, c.1), lo + m, hi + m),
            _ => ((c.0 + m, c.1 + m), lo, hi),
        };
        self.add(mat, Sdf::Cyl { axis, c, r, lo, hi })
    }

    pub fn frustum(&mut self, mat: Mat, c: (f32, f32), z0: f32, z1: f32, r0: f32, r1: f32) -> &mut Scene {
        let c = self.o2(c);
        self.add(mat, Sdf::Frustum { c, z0, z1, r0, r1 })
    }

    pub fn ellipsoid(&mut self, mat: Mat, c: V3, r: V3) -> &mut Scene {
        let c = self.o(c);
        self.add(mat, Sdf::Ellipsoid { c, r })
    }

    /// A gable roof of `mat` one unit thick over the walls `lo..hi` from `z0`, overhanging by `oh`,
    /// its ends filled with `gable`, at 45° like [`kit::gable_roof`].
    #[allow(clippy::too_many_arguments)]
    pub fn roof(&mut self, mat: Mat, gable: Mat, lo: (f32, f32), hi: (f32, f32), z0: f32, along_x: bool, oh: f32) -> &mut Scene {
        let (lo, hi) = (self.o2(lo), self.o2(hi));
        self.add(gable, Sdf::Gable { lo, hi, z0, along_x, slope: 1.0 });
        let (olo, ohi) = ((lo.0 - oh, lo.1 - oh), (hi.0 + oh, hi.1 + oh));
        let outer = Sdf::Gable { lo: olo, hi: ohi, z0, along_x, slope: 1.0 };
        // The same prism one unit lower and longer, so the cut runs out through both ends.
        let (ilo, ihi) = if along_x { ((olo.0 - 1.0, olo.1), (ohi.0 + 1.0, ohi.1)) } else { ((olo.0, olo.1 - 1.0), (ohi.0, ohi.1 + 1.0)) };
        let inner = Sdf::Gable { lo: ilo, hi: ihi, z0: z0 - 1.0, along_x, slope: 1.0 };
        self.add(mat, Sdf::Minus(Box::new(outer), Box::new(inner)))
    }

    /// A rectangle of `mat` on the ground layer, ragged at the edges if `soft`.
    pub fn ground_rect(&mut self, mat: Mat, shade: f32, lo: (f32, f32), hi: (f32, f32), soft: bool) -> &mut Scene {
        let (lo, hi, mat) = (self.o2(lo), self.o2(hi), self.theme.swap(mat));
        self.ground.push(Ground { patch: Patch::Rect { lo, hi, soft }, mat, shade });
        self
    }

    /// A ragged disc of `mat` on the ground layer.
    pub fn ground_disc(&mut self, mat: Mat, shade: f32, c: (f32, f32), r: f32) -> &mut Scene {
        let (c, mat) = (self.o2(c), self.theme.swap(mat));
        self.ground.push(Ground { patch: Patch::Disc { c, r }, mat, shade });
        self
    }

    /// The scene turned by `quarters` × 90° about the vertical axis, like [`Model::rotated`].
    pub fn turned(&self, quarters: u32) -> Scene {
        let mut s = Scene {
            w: self.w,
            d: self.d,
            h: self.h,
            margin: self.margin,
            prims: self.prims.iter().map(|p| Prim { sdf: p.sdf.clone(), ..*p }).collect(),
            ground: self.ground.clone(),
            yard: self.yard,
            theme: self.theme,
            emitters: self.emitters.clone(),
            pens: self.pens.clone(),
        };
        for _ in 0..quarters % 4 {
            let d = s.d as f32;
            s.prims = s.prims.iter().map(|p| Prim { sdf: p.sdf.turned(d), ..*p }).collect();
            s.ground = s.ground.iter().map(|g| Ground { patch: g.patch.turned(d), ..*g }).collect();
            for e in &mut s.emitters {
                let (x, y) = turn_xy(d, (e.at[0], e.at[1]));
                e.at = [x, y, e.at[2]];
            }
            for p in &mut s.pens {
                let (a, b) = (turn_xy(d, (p.lo[0], p.lo[1])), turn_xy(d, (p.hi[0], p.hi[1])));
                (p.lo, p.hi) = ([a.0.min(b.0), a.1.min(b.1)], [a.0.max(b.0), a.1.max(b.1)]);
                p.gate = p.gate.map(|g| turn_xy(d, (g[0], g[1]))).map(|(x, y)| [x, y]);
            }
            (s.w, s.d) = (s.d, s.w);
        }
        s
    }

    /// The ground layer at (x, y): the last patch covering it, else the yard; nothing outside the
    /// footprint. Gives the material and a ramp position.
    pub fn ground_at(&self, x: f32, y: f32) -> Option<(Mat, f32)> {
        if x < 0.0 || y < 0.0 || x >= self.w as f32 || y >= self.d as f32 {
            return None;
        }
        if let Some(g) = self.ground.iter().rev().find(|g| g.patch.contains(x, y)) {
            return Some((g.mat, g.shade));
        }
        let round = self.yard?;
        let (hx, hy) = (self.w as f32 / 2.0 - round, self.d as f32 / 2.0 - round);
        let dx = ((x - self.w as f32 / 2.0).abs() - hx).max(0.0);
        let dy = ((y - self.d as f32 / 2.0).abs() - hy).max(0.0);
        (len2(dx, dy) - round + ragged(x, y) * 0.8 <= 0.0).then_some((self.theme.swap(Mat::Yard), 2.0))
    }
}

/// How far around a cell the index looks for shapes: a cell's list holds every shape within this
/// distance, so with none listed the surface is at least `PAD` minus the cell's half-diagonal away.
const PAD: f32 = 1.5;
const FREE: f32 = PAD - 0.87;

/// A scene indexed on a grid of unit cells for fast distance and material queries.
pub struct Field<'a> {
    sc: &'a Scene,
    cells: Vec<Vec<u16>>,
}

impl<'a> Field<'a> {
    pub fn new(sc: &'a Scene) -> Field<'a> {
        let (w, d, h) = (sc.w as usize, sc.d as usize, sc.h as usize);
        let mut cells = vec![Vec::new(); w * d * h];
        for (i, p) in sc.prims.iter().enumerate() {
            let (lo, hi) = p.sdf.aabb();
            let range = |a: f32, b: f32, n: usize| ((a - PAD).floor().max(0.0) as usize, ((b + PAD).ceil().max(0.0) as usize).min(n));
            let (x0, x1) = range(lo[0], hi[0], w);
            let (y0, y1) = range(lo[1], hi[1], d);
            let (z0, z1) = range(lo[2], hi[2], h);
            for z in z0..z1 {
                for y in y0..y1 {
                    for x in x0..x1 {
                        cells[(z * d + y) * w + x].push(i as u16);
                    }
                }
            }
        }
        Field { sc, cells }
    }

    fn list(&self, p: V3) -> Option<&[u16]> {
        let (x, y, z) = (p[0].floor(), p[1].floor(), p[2].floor());
        if x < 0.0 || y < 0.0 || z < 0.0 || x >= self.sc.w as f32 || y >= self.sc.d as f32 || z >= self.sc.h as f32 {
            return None;
        }
        let (w, d) = (self.sc.w as usize, self.sc.d as usize);
        Some(&self.cells[(z as usize * d + y as usize) * w + x as usize])
    }

    /// Distance to the scene's surface (a safe underestimate away from it).
    pub fn dist(&self, p: V3) -> f32 {
        let Some(list) = self.list(p) else {
            // Outside the grid: at least as far as the grid's box.
            let size = [self.sc.w as f32, self.sc.d as f32, self.sc.h as f32];
            let out = [0, 1, 2].map(|i| (-p[i]).max(p[i] - size[i]).max(0.0));
            return len2(len2(out[0], out[1]), out[2]).max(0.05);
        };
        let mut d = FREE;
        for &i in list {
            let prim = &self.sc.prims[i as usize];
            let s = prim.sdf.d(p);
            d = if prim.mat.is_some() { d.min(s) } else { d.max(-s) };
        }
        d
    }

    /// The paint at a point inside the scene (the last shape covering it).
    pub fn mat_at(&self, p: V3) -> Option<Paint> {
        let mut at = None;
        for &i in self.list(p)? {
            let prim = &self.sc.prims[i as usize];
            if prim.sdf.d(p) <= 0.0 {
                at = prim.mat.map(|m| (m, prim.tone));
            }
        }
        at
    }

    /// The paint at `p` if the shape covering it last is a thin one (a roof shell or a plate),
    /// which a coarse grid could miss between cell centres.
    fn thin_at(&self, p: V3) -> Option<Paint> {
        let mut at = None;
        for &i in self.list(p)? {
            let prim = &self.sc.prims[i as usize];
            if prim.sdf.d(p) <= 0.0 {
                at = match (prim.mat, &prim.sdf) {
                    (Some(m), Sdf::Roof { .. } | Sdf::Obox { .. }) => Some((m, prim.tone)),
                    _ => None,
                };
            }
        }
        at
    }

    pub fn normal(&self, p: V3) -> V3 {
        let e = 0.01;
        let g = [0, 1, 2].map(|i| {
            let (mut a, mut b) = (p, p);
            a[i] += e;
            b[i] -= e;
            self.dist(a) - self.dist(b)
        });
        let l = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-6);
        g.map(|v| v / l)
    }

    /// The material just inside the surface `out` units behind `p`, facing `n`.
    fn surface_mat(&self, p: V3, n: V3, out: f32) -> Paint {
        [0.02, 0.15, 0.4, 0.8]
            .iter()
            .find_map(|&k| self.mat_at([p[0] - n[0] * (out + k), p[1] - n[1] * (out + k), p[2] - n[2] * (out + k)]))
            .or_else(|| self.nearest_mat(p))
            .unwrap_or((Mat::Stone, None))
    }

    /// The material of the listed shape nearest to `p`.
    fn nearest_mat(&self, p: V3) -> Option<Paint> {
        let list = self.list(p)?;
        list.iter()
            .map(|&i| &self.sc.prims[i as usize])
            .filter(|q| q.mat.is_some())
            .min_by(|a, b| a.sdf.d(p).total_cmp(&b.sdf.d(p)))
            .and_then(|q| q.mat.map(|m| (m, q.tone)))
    }
}

/// The palette index of a voxel of `paint` at (x, y, z): its fixed shade, or the one `kit::put`
/// would give it.
fn shade_idx((mat, tone): Paint, x: i32, y: i32, z: i32, c: V3) -> u8 {
    match tone {
        Some(t) => mat.idx(t as usize),
        // Rock gets the same stones as the smooth render: one shade per stone, the crack darkest.
        None if matches!(mat, Mat::Rock | Mat::Sandrock) => {
            let (v, gap) = look::rock_cell(c);
            let n = mat.ramp().len();
            if gap < 0.12 { mat.idx(0) } else { mat.idx(1 + ((v + 0.5) * (n - 1) as f32).min((n - 2) as f32) as usize) }
        }
        None => mat.idx(kit::shade(mat, kit::pat_for(mat), x, y, z, mat as u32)),
    }
}

/// The ground layer cell (x, y) of a model `s` voxels per unit, mottled per cell.
fn ground_cell(sc: &Scene, s: f32, x: i32, y: i32) -> u8 {
    match sc.ground_at((x as f32 + 0.5) / s, (y as f32 + 0.5) / s) {
        Some((mat, shade)) => {
            let n = (hash(x, y, 0, 13) % 100) as f32 / 100.0 - 0.5;
            mat.idx((shade + n * 1.4).round().max(0.0) as usize)
        }
        None => 0,
    }
}

/// The scene as cubes, `s` voxels per model unit, shaded per voxel like the catalog models.
pub fn voxelize(sc: &Scene, s: i32) -> Model {
    let f = Field::new(sc);
    let mut m = Model::new(sc.w * s, sc.d * s, sc.h * s);
    let k = s as f32;
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let c = [(x as f32 + 0.5) / k, (y as f32 + 0.5) / k, (z as f32 + 0.5) / k];
                // On the normal grid a thin roof or plate can slip between cell centres: a cell
                // also takes one that passes a little above or below its centre.
                let thin = || [-0.3, 0.3].into_iter().find_map(|dz| f.thin_at([c[0], c[1], c[2] + dz]));
                if let Some(paint) = f.mat_at(c).or_else(|| if s == 1 { thin() } else { None }) {
                    m.set(x, y, z, shade_idx(paint, x, y, z, c));
                }
            }
        }
    }
    for y in 0..m.d {
        for x in 0..m.w {
            m.set_ground(x, y, ground_cell(sc, k, x, y));
        }
    }
    m
}

/// The scene as voxels of the normal size, but where a surface runs at a slant through a cell
/// the cell is cut along it: roofs, cones and crowns become slopes instead of steps.
pub fn voxelize_sloped(sc: &Scene) -> Model {
    let f = Field::new(sc);
    let mut m = Model::new(sc.w, sc.d, sc.h);
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let c = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                let dc = f.dist(c);
                if dc > 0.9 {
                    continue;
                }
                let n = f.normal(c);
                let straight = n.iter().any(|v| v.abs() > 0.97);
                let d = bake::dotf(n, c) - dc;
                let corners = (0..8)
                    .filter(|i| {
                        let q = [x as f32 + (i & 1) as f32, y as f32 + ((i >> 1) & 1) as f32, z as f32 + ((i >> 2) & 1) as f32];
                        bake::dotf(n, q) <= d - 0.02
                    })
                    .count();
                // A cell whose centre is outside only counts if a slope runs through it; a sliver
                // of a flat face poking into it does not.
                if dc > 0.0 && (corners == 0 || straight) {
                    continue;
                }
                let mat = f.surface_mat(c, n, dc.max(0.0));
                m.set(x, y, z, shade_idx(mat, x, y, z, c));
                if !(straight || corners == 8) {
                    m.set_cut(x, y, z, n, d);
                }
            }
        }
    }
    for y in 0..m.d {
        for x in 0..m.w {
            m.set_ground(x, y, ground_cell(sc, 1.0, x, y));
        }
    }
    m
}

/// The scene rendered smooth: rays marched to the true surfaces, flat colours with pixel-scale
/// patterns, the same light, shadow and outlines as the voxel baker. The ground layer is drawn
/// per pixel with a soft rim. With `tint`, the pixels of that material also come separately.
pub fn render(sc: &Scene, tint: Option<Mat>) -> Baked {
    render_at(sc, tint, 1.0)
}

/// Like [`render`], for a scene modelled `scale` units to one unit of the normal grid (small
/// things built in finer detail, such as wares): the image has the normal grid's pixel density,
/// and patterns and creases keep their normal size.
pub fn render_at(sc: &Scene, tint: Option<Mat>, scale: f32) -> Baked {
    let f = Field::new(sc);
    let probe = Model::new(sc.w, sc.d, sc.h);
    let (a, hh) = (A / scale, H / scale);
    let (w, h) = bake::size_px(&probe, a, hh);
    let k = H / A;
    let dir = [-k, -k, -1.0];
    let dl = (2.0 * k * k + 1.0).sqrt();
    let dn = dir.map(|v| v / dl);
    let sun = bake::normalize(bake::SUN);
    let size = [sc.w as f32, sc.d as f32, sc.h as f32];
    let origin_of = |px: usize, py: usize| {
        let sx = px as f32 + 0.5 - sc.d as f32 * a;
        let sy = py as f32 + 0.5 - sc.h as f32 * hh;
        let sum = 2.0 * (sy + size[2] * hh) / a;
        let diff = sx / a;
        [(sum + diff) / 2.0, (sum - diff) / 2.0, size[2]]
    };
    let march = |o: V3, d: V3| -> Option<f32> {
        let mut t = 0.0;
        for _ in 0..400 {
            let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
            // Gone below the ground, or out of the box and moving away from it.
            if p[2] < -0.01 || (0..3).any(|i| (p[i] < -1.0 && d[i] <= 0.0) || (p[i] > size[i] + 1.0 && d[i] >= 0.0)) {
                return None;
            }
            let s = f.dist(p);
            if s < 0.003 {
                return Some(t);
            }
            t += (s * 0.85).max(0.003);
        }
        None
    };
    let occlusion = |p: V3, n: V3| {
        let mut occ = 0.0;
        for i in 1..=5 {
            let hgt = 0.3 * i as f32;
            let q = [p[0] + n[0] * hgt, p[1] + n[1] * hgt, p[2] + n[2] * hgt];
            occ += (hgt - f.dist(q).min(hgt)).max(0.0) * 0.5f32.powi(i);
        }
        (1.0 - 1.6 * occ).clamp(0.0, 1.0)
    };
    let mut color = vec![[0f32; 3]; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    let mut tinted = vec![false; w * h];
    for py in 0..h {
        for px in 0..w {
            let o = origin_of(px, py);
            let Some(t) = march(o, dn) else { continue };
            let p = [o[0] + dn[0] * t, o[1] + dn[1] * t, o[2] + dn[2] * t];
            let n = f.normal(p);
            let (mat, tone) = f.surface_mat(p, n, 0.0);
            let col = match tone {
                Some(t) => look::ramp_at(mat, t as f32),
                None => look::flat_color(mat, look::ramp_at(mat, (mat.ramp().len() - 1) as f32 * 0.6).map(|c| c as u8), p.map(|v| v / scale), n),
            };
            let start = [p[0] + n[0] * 0.02, p[1] + n[1] * 0.02, p[2] + n[2] * 0.02];
            let lit = if bake::dotf(n, sun) > 0.0 && march(start, sun).is_some() { 0.72 } else { 1.0 };
            let s = look::face_light(n) * (0.76 + 0.24 * occlusion(p, n)) * lit;
            let i = py * w + px;
            color[i] = col.map(|c| c * s);
            depth[i] = t / dl / scale;
            tinted[i] = Some(mat) == tint;
        }
    }
    let (rgba, tint_rgba) = bake::lines(w, h, &color, &depth, tint.map(|_| tinted.as_slice()), 0.86);
    let anchor = bake::project_px(&probe, [size[0] / 2.0, size[1] / 2.0, 0.0], a, hh);
    let on_ground = |px: usize, py: usize| -> Option<(V3, Mat, f32)> {
        let o = origin_of(px, py);
        let p = [o[0] + dir[0] * size[2], o[1] + dir[1] * size[2], 0.0];
        sc.ground_at(p[0], p[1]).map(|(m, s)| (p, m, s))
    };
    let has_ground = sc.yard.is_some() || !sc.ground.is_empty();
    let ground = has_ground.then(|| {
        let mut out = vec![0u8; w * h * 4];
        let up = [0.0, 0.0, 1.0];
        for py in 0..h {
            for px in 0..w {
                let Some((p, mat, shade)) = on_ground(px, py) else { continue };
                let rgb = look::ramp_at(mat, shade).map(|c| c as u8);
                let col = match mat {
                    Mat::Yard | Mat::Dirt | Mat::Sand => look::flat_color(mat, rgb, p, up).map(|c| c * look::ramp_at(mat, shade)[0] / look::ramp_at(mat, 1.8)[0]),
                    _ => rgb.map(|c| c as f32),
                };
                let s = 0.7 + 0.3 * occlusion(p, up);
                let rim = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
                    let (x, y) = (px as i32 + dx, py as i32 + dy);
                    x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || on_ground(x as usize, y as usize).is_none()
                });
                let i = (py * w + px) * 4;
                out[i..i + 3].copy_from_slice(&col.map(|c| (c * s).min(255.0) as u8));
                out[i + 3] = if rim { 150 } else { 255 };
            }
        }
        out
    });
    Baked { width: w, height: h, rgba, tint: tint_rgba, ground, anchor }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_four_times_is_identity() {
        let mut s = Scene::new(6, 4, 3, 1);
        s.cube(Mat::Stone, [0.0, 1.0, 0.0], [2.0, 2.5, 1.0]).cyl(Mat::Bark, 0, (1.0, 0.5), 0.5, 0.0, 3.0).roof(Mat::Tile, Mat::Plank, (0.0, 0.0), (4.0, 2.0), 1.0, true, 0.5);
        s.bar(Mat::Canvas, [0.5, 0.5, 2.0], [3.0, 2.0, 1.2], 0.8, 0.2);
        let sh = RoofShape { hip: true, curve: 0.5, curl: 0.6, solid: false };
        s.shaped_roof(Mat::DarkTile, (0.2, 0.3), (5.0, 3.5), 1.5, true, 1.2, 0.4, sh);
        let t = s.turned(4);
        let f = Field::new(&s);
        let g = Field::new(&t);
        for p in [[1.0, 2.0, 0.5], [3.3, 1.7, 1.6], [0.5, 4.0, 2.2], [2.5, 2.0, 2.1], [4.6, 1.1, 2.0]] {
            assert!((f.dist(p) - g.dist(p)).abs() < 1e-4);
        }
        let q = s.turned(1);
        assert_eq!((q.w, q.d), (s.d, s.w));
        // A point inside the box, turned: (x, y) -> (d - y, x).
        let fq = Field::new(&q);
        assert_eq!(fq.mat_at([s.d as f32 - 2.75, 2.0, 0.5]), Some((Mat::Stone, None)));
    }
}
