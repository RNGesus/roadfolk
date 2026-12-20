//! Signed distance fields for the pixel atlas and the walk's animal meshes.
//!
//! A scene is an ordered list of shapes that paint their material over what came before,
//! or carve away parts of earlier shapes.

use crate::{Mat, Model, hash};

pub type V3 = [f32; 3];

#[derive(Clone, Debug)]
pub enum Sdf {
    /// A box from `lo` to `hi`, its edges rounded by `r`.
    Cube {
        lo: V3,
        hi: V3,
        r: f32,
    },
    /// A cylinder along `axis` (0 = x, 1 = y, 2 = z) through `c` (the other two coordinates, in
    /// order), from `lo` to `hi` along the axis.
    Cyl {
        axis: usize,
        c: (f32, f32),
        r: f32,
        lo: f32,
        hi: f32,
    },
    /// An upright frustum: radius `r0` at `z0` to `r1` at `z1` (a cone if `r1` is 0).
    Frustum {
        c: (f32, f32),
        z0: f32,
        z1: f32,
        r0: f32,
        r1: f32,
    },
    Ellipsoid {
        c: V3,
        r: V3,
    },
    /// A round rod of radius `r` from `a` to `b` (braces, handles, poles, limbs).
    Capsule {
        a: V3,
        b: V3,
        r: f32,
    },
    /// A box of half-size `half` about `c` along the unit axes `ax` (tilted plates: awnings,
    /// brackets, rafters), edges rounded by `r`.
    Obox {
        c: V3,
        ax: [V3; 3],
        half: V3,
        r: f32,
    },
}

fn dir_turned(v: V3) -> V3 {
    [-v[1], v[0], v[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn len2(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

/// A quarter turn about the vertical axis on a footprint `d` deep: (x, y) -> (d - y, x).
fn turn_xy(d: f32, (x, y): (f32, f32)) -> (f32, f32) {
    (d - y, x)
}

impl Sdf {
    /// Signed distance (negative inside); exact or a slight underestimate.
    pub fn d(&self, p: V3) -> f32 {
        match *self {
            Sdf::Cube { lo, hi, r } => {
                let q: [f32; 3] = [0, 1, 2]
                    .map(|i| (p[i] - (lo[i] + hi[i]) / 2.0).abs() - ((hi[i] - lo[i]) / 2.0 - r));
                let out = [q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)];
                (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt()
                    + q[0].max(q[1]).max(q[2]).min(0.0)
                    - r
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
                (radial * h / len2(h, r0 - r1))
                    .max(z0 - p[2])
                    .max(p[2] - z1)
            }
            Sdf::Ellipsoid { c, r } => {
                let k = [0, 1, 2].map(|i| (p[i] - c[i]) / r[i]);
                ((k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt() - 1.0) * r[0].min(r[1]).min(r[2])
            }
            Sdf::Capsule { a, b, r } => {
                let (pa, ba) = (
                    [0, 1, 2].map(|i| p[i] - a[i]),
                    [0, 1, 2].map(|i| b[i] - a[i]),
                );
                let h = (dot(pa, ba) / dot(ba, ba).max(1e-6)).clamp(0.0, 1.0);
                let q = [0, 1, 2].map(|i| pa[i] - ba[i] * h);
                dot(q, q).sqrt() - r
            }
            Sdf::Obox { c, ax, half, r } => {
                let q: [f32; 3] = [0, 1, 2].map(|i| {
                    dot([p[0] - c[0], p[1] - c[1], p[2] - c[2]], ax[i]).abs() - (half[i] - r)
                });
                let out = [q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)];
                (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt()
                    + q[0].max(q[1]).max(q[2]).min(0.0)
                    - r
            }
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
            Sdf::Ellipsoid { c, r } => (
                [c[0] - r[0], c[1] - r[1], c[2] - r[2]],
                [c[0] + r[0], c[1] + r[1], c[2] + r[2]],
            ),
            Sdf::Capsule { a, b, r } => (
                [0, 1, 2].map(|i| a[i].min(b[i]) - r),
                [0, 1, 2].map(|i| a[i].max(b[i]) + r),
            ),
            Sdf::Obox { c, ax, half, .. } => {
                let e = [0, 1, 2].map(|k| (0..3).map(|i| ax[i][k].abs() * half[i]).sum::<f32>());
                (
                    [0, 1, 2].map(|k| c[k] - e[k]),
                    [0, 1, 2].map(|k| c[k] + e[k]),
                )
            }
        }
    }

    /// The shape turned a quarter about the vertical axis on a footprint `d` deep.
    fn turned(&self, d: f32) -> Sdf {
        let t = |p: (f32, f32)| turn_xy(d, p);
        match *self {
            Sdf::Cube { lo, hi, r } => Sdf::Cube {
                lo: [d - hi[1], lo[0], lo[2]],
                hi: [d - lo[1], hi[0], hi[2]],
                r,
            },
            Sdf::Cyl {
                axis: 2,
                c,
                r,
                lo,
                hi,
            } => Sdf::Cyl {
                axis: 2,
                c: t(c),
                r,
                lo,
                hi,
            },
            // Along x becomes along y and the other way round.
            Sdf::Cyl {
                axis: 0,
                c,
                r,
                lo,
                hi,
            } => Sdf::Cyl {
                axis: 1,
                c: (d - c.0, c.1),
                r,
                lo,
                hi,
            },
            Sdf::Cyl { c, r, lo, hi, .. } => Sdf::Cyl {
                axis: 0,
                c,
                r,
                lo: d - hi,
                hi: d - lo,
            },
            Sdf::Frustum { c, z0, z1, r0, r1 } => Sdf::Frustum {
                c: t(c),
                z0,
                z1,
                r0,
                r1,
            },
            Sdf::Ellipsoid { c, r } => {
                let (x, y) = t((c[0], c[1]));
                Sdf::Ellipsoid {
                    c: [x, y, c[2]],
                    r: [r[1], r[0], r[2]],
                }
            }
            Sdf::Capsule { a, b, r } => {
                let (ax, ay) = t((a[0], a[1]));
                let (bx, by) = t((b[0], b[1]));
                Sdf::Capsule {
                    a: [ax, ay, a[2]],
                    b: [bx, by, b[2]],
                    r,
                }
            }
            Sdf::Obox { c, ax, half, r } => {
                let (x, y) = t((c[0], c[1]));
                Sdf::Obox {
                    c: [x, y, c[2]],
                    ax: ax.map(dir_turned),
                    half,
                    r,
                }
            }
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

/// A material, with an optional fixed shade.
pub type Paint = (Mat, Option<u8>);

/// A model as shapes, on a footprint of `w` × `d` units, `h` high.
#[derive(Clone)]
pub struct Scene {
    pub w: i32,
    pub d: i32,
    pub h: i32,
    pub prims: Vec<Prim>,
}

impl Scene {
    pub fn new(w: i32, d: i32, h: i32) -> Scene {
        Scene {
            w,
            d,
            h,
            prims: Vec::new(),
        }
    }

    fn add(&mut self, mat: Mat, sdf: Sdf) -> &mut Scene {
        self.prims.push(Prim {
            sdf,
            mat: Some(mat),
            tone: None,
        });
        self
    }

    /// A box of half-size `half` about `c`, its first axis along `u` and its second horizontal
    /// (unless `u` is upright), rounded by `r`.
    pub(crate) fn obox(&mut self, mat: Mat, c: V3, u: V3, half: V3, r: f32) -> &mut Scene {
        let ul = dot(u, u).sqrt().max(1e-6);
        let u = u.map(|v| v / ul);
        let side = if u[0].abs() < 1e-4 && u[1].abs() < 1e-4 {
            [0.0, 1.0, 0.0]
        } else {
            cross([0.0, 0.0, 1.0], u)
        };
        let sl = dot(side, side).sqrt();
        let v = side.map(|k| k / sl);
        let w = cross(u, v);
        self.add(
            mat,
            Sdf::Obox {
                c,
                ax: [u, v, w],
                half,
                r,
            },
        )
    }

    /// A flat bar from `a` to `b`, `w` wide (level across) and `t` thick.
    pub(crate) fn bar(&mut self, mat: Mat, a: V3, b: V3, w: f32, t: f32) -> &mut Scene {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = dot(u, u).sqrt();
        let c = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
        self.obox(mat, c, u, [len / 2.0, w / 2.0, t / 2.0], 0.0)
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
        self.add(mat, Sdf::Capsule { a, b, r })
    }

    pub fn cube(&mut self, mat: Mat, lo: V3, hi: V3) -> &mut Scene {
        self.rounded(mat, lo, hi, 0.0)
    }

    pub fn rounded(&mut self, mat: Mat, lo: V3, hi: V3, r: f32) -> &mut Scene {
        self.add(mat, Sdf::Cube { lo, hi, r })
    }

    /// Removes an upright cylinder of what came before, for hollow containers.
    pub(crate) fn carve_cyl(&mut self, c: (f32, f32), r: f32, z0: f32, z1: f32) -> &mut Scene {
        self.prims.push(Prim {
            sdf: Sdf::Cyl {
                axis: 2,
                c,
                r,
                lo: z0,
                hi: z1,
            },
            mat: None,
            tone: None,
        });
        self
    }

    /// A cylinder along `axis`; `c` are the other two coordinates, `lo..hi` the extent along it.
    pub(crate) fn cyl(
        &mut self,
        mat: Mat,
        axis: usize,
        c: (f32, f32),
        r: f32,
        lo: f32,
        hi: f32,
    ) -> &mut Scene {
        self.add(mat, Sdf::Cyl { axis, c, r, lo, hi })
    }

    /// An upright taper from radius `r0` at the base to `r1` at the top.
    pub fn frustum(
        &mut self,
        mat: Mat,
        c: (f32, f32),
        z0: f32,
        z1: f32,
        r0: f32,
        r1: f32,
    ) -> &mut Scene {
        self.add(mat, Sdf::Frustum { c, z0, z1, r0, r1 })
    }

    pub fn ellipsoid(&mut self, mat: Mat, c: V3, r: V3) -> &mut Scene {
        self.add(mat, Sdf::Ellipsoid { c, r })
    }

    /// The scene turned by `quarters` × 90° about the vertical axis.
    pub fn turned(&self, quarters: u32) -> Scene {
        let mut s = self.clone();
        for _ in 0..quarters % 4 {
            let d = s.d as f32;
            for p in &mut s.prims {
                p.sdf = p.sdf.turned(d);
            }
            (s.w, s.d) = (s.d, s.w);
        }
        s
    }
}

/// Default search margin around a cell. Empty cells return the margin
/// less the cell's half-diagonal as their safe distance.
const PAD: f32 = 1.5;
const FREE: f32 = PAD - 0.87;

/// A scene indexed on a grid of unit cells for fast distance and material queries.
pub struct Field<'a> {
    sc: &'a Scene,
    cells: Vec<Vec<u16>>,
}

impl<'a> Field<'a> {
    pub fn new(sc: &'a Scene) -> Field<'a> {
        Self::index(sc, false)
    }

    /// A tighter index for the many short rays through a small sprite.
    /// A carve can raise the distance above FREE, so keep its full neighbourhood.
    pub fn for_sprites(sc: &'a Scene) -> Field<'a> {
        Self::index(sc, sc.prims.iter().all(|p| p.mat.is_some()))
    }

    fn index(sc: &'a Scene, solid: bool) -> Field<'a> {
        let (w, d, h) = (sc.w as usize, sc.d as usize, sc.h as usize);
        let mut cells = vec![Vec::new(); w * d * h];
        for (i, p) in sc.prims.iter().enumerate() {
            let (lo, hi) = p.sdf.aabb();
            // In a union, dist starts at FREE and only decreases. A limb
            // or garment farther away than that cannot affect the result.
            // Keep the wider padding for approximate distance functions.
            let pad = match p.sdf {
                Sdf::Cube { .. } | Sdf::Capsule { .. } | Sdf::Cyl { .. } if solid => FREE + 0.01,
                _ => PAD,
            };
            let range = |a: f32, b: f32, n: usize| {
                (
                    (a - pad).floor().max(0.0) as usize,
                    ((b + pad).ceil().max(0.0) as usize).min(n),
                )
            };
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
        if x < 0.0
            || y < 0.0
            || z < 0.0
            || x >= self.sc.w as f32
            || y >= self.sc.d as f32
            || z >= self.sc.h as f32
        {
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
            d = if prim.mat.is_some() {
                d.min(s)
            } else {
                d.max(-s)
            };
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
}

/// The scene as cubes, `s` voxels per model unit, shaded per voxel.
pub fn voxelize(sc: &Scene, s: i32) -> Model {
    let f = Field::new(sc);
    let mut m = Model::new(sc.w * s, sc.d * s, sc.h * s);
    let k = s as f32;
    for z in 0..m.h {
        for y in 0..m.d {
            for x in 0..m.w {
                let c = [
                    (x as f32 + 0.5) / k,
                    (y as f32 + 0.5) / k,
                    (z as f32 + 0.5) / k,
                ];
                if let Some((mat, tone)) = f.mat_at(c) {
                    let shade = tone.map_or_else(
                        || hash(x, y, z, mat.seed()) as usize % mat.ramp().len(),
                        usize::from,
                    );
                    m.set(x, y, z, mat.idx(shade));
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_index_skips_distant_solids_without_changing_samples() {
        let mut s = Scene::new(6, 6, 6);
        s.rounded(Mat::Shirt, [1.2, 1.1, 1.0], [3.4, 3.2, 3.7], 0.3);
        s.rod(Mat::Skin, [2.4, 3.0, 3.5], [3.9, 3.8, 2.4], 0.4);
        s.cyl(Mat::Bark, 2, (4.0, 3.9), 0.2, 0.0, 5.0);
        s.ellipsoid(Mat::Skin, [2.4, 2.2, 4.1], [1.1, 1.2, 1.4]);
        let full = Field::new(&s);
        let sprite = Field::for_sprites(&s);
        let entries = |f: &Field| f.cells.iter().map(Vec::len).sum::<usize>();
        assert!(entries(&sprite) < entries(&full));
        const N: usize = 6 * 4;
        for i in 0..N.pow(3) {
            let p = [i % N, i / N % N, i / (N * N)].map(|v| v as f32 * 0.25);
            assert_eq!(sprite.dist(p), full.dist(p));
            assert_eq!(sprite.mat_at(p), full.mat_at(p));
            assert_eq!(sprite.normal(p), full.normal(p));
        }
        s.carve_cyl((2.0, 2.0), 1.0, 0.0, 3.0);
        assert_eq!(Field::for_sprites(&s).cells, Field::new(&s).cells);
    }

    #[test]
    fn turning_four_times_is_identity() {
        let mut s = Scene::new(6, 4, 3);
        s.cube(Mat::Stone, [1.0, 2.0, 0.0], [3.0, 3.5, 1.0]);
        s.cyl(Mat::Bark, 0, (2.0, 0.5), 0.5, 1.0, 4.0);
        s.bar(Mat::Canvas, [1.5, 1.3, 2.0], [4.0, 3.0, 1.2], 0.8, 0.2);
        // Turn and turn back (passing 4 directly takes the no-op path).
        let t = s.turned(1).turned(3);
        let f = Field::new(&s);
        let g = Field::new(&t);
        for p in [
            [1.0, 2.0, 0.5],
            [3.3, 1.7, 1.6],
            [0.5, 4.0, 2.2],
            [2.5, 2.0, 2.1],
            [4.6, 1.1, 2.0],
        ] {
            assert!((f.dist(p) - g.dist(p)).abs() < 1e-4);
        }
        let q = s.turned(1);
        assert_eq!((q.w, q.d), (s.d, s.w));
        // A point inside the box, turned: (x, y) -> (d - y, x).
        let fq = Field::new(&q);
        assert_eq!(
            fq.mat_at([s.d as f32 - 2.75, 2.0, 0.5]),
            Some((Mat::Stone, None))
        );
    }
}
