//! How much sky each vertex of a walk model sees, the walk's stand-in for the bake's sky
//! occlusion (`live3d::shaders::LIT_FRAGMENT`'s `sky_seen`): the same sky directions, each
//! weighted by how squarely it faces the surface, but traced once per model on the CPU through
//! a grid of the model's surface, not read from depth maps every frame. Kept in the vertex
//! alpha, where the bake keeps the part. Also the ink the bake draws round each part, as a
//! shell the walk draws behind it ([`hull`]).
use crate::live3d::{self, Geo};
use macroquad::prelude::*;
use std::collections::HashMap;

/// Grid cells along the model's longest side.
const CELLS: f32 = 64.0;
/// How many cells a ray looks along: what shades a corner is near it, and the long rays across
/// the empty sky round a model would cost the most.
const REACH: f32 = 28.0;

/// Writes into every vertex's alpha how much of the sky it sees (255: all of it), and how
/// much of the sun reaches it, from `suns` (model space; ways to the sun the vertex faces count
/// alike): as a fraction under the grain in the normal's w, down to [`SHADE`] below it in full
/// shade, which the faces' corners blend as they do the rest. A model drawn turned as on the map
/// passes the one sun; one drawn turned any way passes the sun from round about at its height,
/// so it is shaded where the sun can't reach from any side (a trunk under its crown).
pub fn bake(geo: &mut Geo, suns: &[Vec3]) {
    if let Some(mut trace) = Trace::new(geo, suns, false) {
        while !trace.step(geo) {}
    }
}

struct Corner {
    position: Vec3,
    normal: Vec3,
    visibility: Option<(u32, u32)>,
}

/// One pose in progress. Group vertices at a shared corner before tracing so
/// every face there casts rays from the same point, even across batch boundaries.
pub(super) struct Trace {
    grid: Grid,
    sky: Vec<Vec3>,
    suns: Vec<Vec3>,
    building: bool,
    corners: HashMap<IVec3, Corner>,
    triangles: usize,
    grouped: usize,
    lit: usize,
}

impl Trace {
    pub fn building(geo: &Geo) -> Self {
        Self::new(geo, &crate::sunlight::directions(), true).expect("non-empty building")
    }

    fn new(geo: &Geo, suns: &[Vec3], building: bool) -> Option<Self> {
        Some(Self {
            grid: Grid::new(geo)?,
            sky: live3d::sky_directions(),
            suns: suns.iter().map(|s| s.normalize()).collect(),
            building,
            corners: HashMap::new(),
            triangles: 0,
            grouped: 0,
            lit: 0,
        })
    }

    /// Fill a piece of the grid, accumulate face normals, or trace a short
    /// vertex batch. Keep the unoccluded GPU mesh until all vertices are ready.
    pub fn step(&mut self, geo: &mut Geo) -> bool {
        let triangles = geo.indices.as_chunks::<3>().0;
        if self.triangles < triangles.len() {
            let end = (self.triangles + 512).min(triangles.len());
            self.grid.fill(&geo.vertices, &triangles[self.triangles..end]);
            self.triangles = end;
            return false;
        }
        let key = |v: &Vertex| (v.position * 64.0).round().as_ivec3();
        if self.grouped < geo.vertices.len() {
            let end = (self.grouped + 2048).min(geo.vertices.len());
            for v in &geo.vertices[self.grouped..end] {
                let c = self.corners.entry(key(v)).or_insert(Corner { position: v.position, normal: Vec3::ZERO, visibility: None });
                c.normal += v.normal.truncate().normalize_or_zero();
            }
            self.grouped = end;
            return false;
        }
        let end = (self.lit + 256).min(geo.vertices.len());
        for v in &mut geo.vertices[self.lit..end] {
            let n = v.normal.truncate().normalize_or(Vec3::Z);
            let corner = self.corners.get_mut(&key(v)).expect("grouped corner");
            let (sky_open, sun_open) = *corner.visibility.get_or_insert_with(|| {
                let from = corner.position + corner.normal.normalize_or(Vec3::Z) * self.grid.cell * 1.8;
                let mask = |dirs: &[Vec3]| dirs.iter().enumerate().filter(|(_, &d)| self.grid.open(from, d)).fold(0u32, |m, (i, _)| m | 1 << i);
                (mask(&self.sky), mask(&self.suns))
            });
            let (mut seen, mut total) = (0.0, 0.0);
            for (i, &d) in self.sky.iter().enumerate() {
                let c = n.dot(d);
                if c > 0.02 {
                    total += c;
                    if sky_open & 1 << i != 0 {
                        seen += c;
                    }
                }
            }
            let seen = if total > 0.0 { seen / total } else { 1.0 };
            v.color[3] = (seen * 255.0).round() as u8;
            if self.building {
                // 17 direct visibility bits above the five material bits.
                debug_assert!((0. ..32.).contains(&v.normal.w));
                v.normal.w += (sun_open * 32) as f32;
                v.color[3] = 100 + (seen * 155.) as u8;
                continue;
            }
            let facing = self.suns.iter().enumerate().filter(|(_, s)| n.dot(**s) > 0.0);
            let (lit, facing) = facing.fold((0, 0), |(lit, all), (i, _)| (lit + (sun_open >> i & 1), all + 1));
            if facing > 0 {
                v.normal.w -= SHADE * (1.0 - lit as f32 / facing as f32);
            }
        }
        self.lit = end;
        end == geo.vertices.len()
    }
}

/// The sun at its height from `n` ways round, for models drawn turned any way.
pub fn suns_round(n: usize) -> Vec<Vec3> {
    let sun = live3d::SUN.normalize();
    let across = sun.truncate().length();
    (0..n).map(|i| (Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU) * across).extend(sun.z)).collect()
}

/// How far under its grain a vertex's normal w goes in full sun shadow (see [`bake`]).
pub const SHADE: f32 = 0.45;

/// The ink round each part of `geo` (before [`bake`], while the alpha still holds the part),
/// for the triangles whose corners all pass `keep`, of parts at least `least` across (a line
/// round a pebble would only blot it out): those triangles again, each corner carrying
/// its part's smoothed normal and the grain [`INK`], for the walk's vertex shader to push out
/// along it a line's width. Drawn with front faces culled, only the far side of the shell shows:
/// a line round the part wherever something else, or nothing, lies behind it, as the bake inks
/// a part against the next.
/// The shell carries its stroke width in texcoord.x. A width of 1 is the usual two-pixel line.
pub fn hull(geo: &Geo, least: f32, width: f32, keep: impl Fn(&Vertex) -> bool) -> Geo {
    let key = |v: &Vertex| (v.color[3], (v.position * 64.0).round().as_ivec3());
    let mut smooth: HashMap<(u8, IVec3), Vec3> = HashMap::new();
    let mut bounds: HashMap<u8, (Vec3, Vec3)> = HashMap::new();
    for v in &geo.vertices {
        *smooth.entry(key(v)).or_default() += v.normal.truncate();
        let b = bounds.entry(v.color[3]).or_insert((v.position, v.position));
        *b = (b.0.min(v.position), b.1.max(v.position));
    }
    let big = |v: &Vertex| {
        let (lo, hi) = bounds[&v.color[3]];
        (hi - lo).max_element() >= least
    };
    let mut out = Geo::default();
    for tri in geo.indices.chunks(3) {
        let corners = [0, 1, 2].map(|k| &geo.vertices[tri[k] as usize]);
        if !corners.iter().all(|v| keep(v) && big(v)) {
            continue;
        }
        let base = out.vertices.len() as u32;
        for v in corners {
            let n = smooth[&key(v)].normalize_or_zero();
            out.vertices.push(Vertex { position: v.position, uv: vec2(width, 0.0), color: [52, 30, 20, 255], normal: n.extend(INK) });
        }
        out.indices.extend([base, base + 1, base + 2]);
    }
    out
}

/// The grain (normal's w) of [`hull`]'s ink.
pub const INK: f32 = 11.0;

/// Sees all the sky: for models the walk draws without occlusion.
pub fn clear(geo: &mut Geo) {
    for v in &mut geo.vertices {
        v.color[3] = 255;
    }
}

/// The cells a model's faces pass through.
struct Grid {
    lo: Vec3,
    cell: f32,
    size: [usize; 3],
    solid: Vec<bool>,
}

impl Grid {
    fn new(geo: &Geo) -> Option<Grid> {
        let (lo, hi) = geo.vertices.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
            (lo.min(v.position), hi.max(v.position))
        });
        let cell = (hi - lo).max_element() / CELLS;
        if cell.is_nan() || cell <= 1e-4 {
            return None;
        }
        let lo = lo - Vec3::splat(cell * 2.0);
        let span = ((hi - lo) / cell).ceil() + 3.0;
        let size = [span.x as usize, span.y as usize, span.z as usize];
        Some(Grid { lo, cell, size, solid: vec![false; size[0] * size[1] * size[2]] })
    }

    fn fill(&mut self, vertices: &[Vertex], triangles: &[[u32; 3]]) {
        // Every face sampled finer than a cell, so its cells join up.
        for tri in triangles {
            let [a, b, c] = tri.map(|k| vertices[k as usize].position);
            let longest = (b - a).length().max((c - a).length()).max((c - b).length());
            let steps = (longest / (self.cell * 0.5)).ceil().max(1.0) as usize;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let p = a + (b - a) * (i as f32 / steps as f32) + (c - a) * (j as f32 / steps as f32);
                    if let Some(k) = self.index(p) {
                        self.solid[k] = true;
                    }
                }
            }
        }
    }

    fn index(&self, p: Vec3) -> Option<usize> {
        let q = (p - self.lo) / self.cell;
        if q.min_element() < 0.0 {
            return None;
        }
        let [x, y, z] = [q.x as usize, q.y as usize, q.z as usize];
        (x < self.size[0] && y < self.size[1] && z < self.size[2]).then(|| (z * self.size[1] + y) * self.size[0] + x)
    }

    /// Whether the ray from `p` along `d` leaves the grid, or goes [`REACH`] cells, without
    /// meeting a face: cell by cell (Amanatides and Woo), every cell it passes through.
    fn open(&self, p: Vec3, d: Vec3) -> bool {
        let q = (p - self.lo) / self.cell;
        let size = self.size.map(|s| s as i32);
        let mut at = q.floor().as_ivec3().to_array();
        let (q, d) = (q.to_array(), d.to_array());
        let mut step = [0i32; 3];
        let mut next = [f32::INFINITY; 3];
        let mut delta = [f32::INFINITY; 3];
        for i in 0..3 {
            if d[i] > 0.0 {
                step[i] = 1;
                next[i] = (at[i] as f32 + 1.0 - q[i]) / d[i];
                delta[i] = 1.0 / d[i];
            } else if d[i] < 0.0 {
                step[i] = -1;
                next[i] = (q[i] - at[i] as f32) / -d[i];
                delta[i] = -1.0 / d[i];
            }
        }
        loop {
            if (0..3).any(|i| at[i] < 0 || at[i] >= size[i]) {
                return true;
            }
            if self.solid[((at[2] * size[1] + at[1]) * size[0] + at[0]) as usize] {
                return false;
            }
            let i = if next[0] < next[1] { if next[0] < next[2] { 0 } else { 2 } } else if next[1] < next[2] { 1 } else { 2 };
            if next[i] > REACH {
                return true;
            }
            at[i] += step[i];
            next[i] += delta[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under a tree's crown its trunk sees less sky than the top of the crown does, and the sun,
    /// from wherever round about, reaches the top of the crown but not the top of the trunk.
    #[test]
    fn the_crown_shades_the_trunk() {
        let mut geo = live3d::nature::walk_tree(false, 0, false).geo;
        // The trunk's top ring, under the crown (wood grain, before the bake marks it).
        let top_of_trunk: Vec<usize> = (0..geo.vertices.len())
            .filter(|&i| geo.vertices[i].normal.w == 1.0 && geo.vertices[i].position.z > 5.0 && geo.vertices[i].position.truncate().length() < 1.5)
            .collect();
        assert!(!top_of_trunk.is_empty());
        bake(&mut geo, &suns_round(8));
        let top = geo.vertices.iter().max_by(|a, b| a.position.z.total_cmp(&b.position.z)).unwrap();
        let mean = top_of_trunk.iter().map(|&i| geo.vertices[i].color[3] as f32).sum::<f32>() / top_of_trunk.len() as f32;
        assert!(top.color[3] > 200, "the crown's top sees the sky: {}", top.color[3]);
        assert!(mean < top.color[3] as f32 * 0.7, "the trunk is shaded: {mean} vs {}", top.color[3]);
        assert!(top.normal.w.fract() == 0.0, "the sun reaches the crown's top: {}", top.normal.w);
        assert!(top_of_trunk.iter().all(|&i| geo.vertices[i].normal.w < 1.0 - SHADE * 0.5), "the sun doesn't reach under the crown");
    }

    /// Every crag of a heap is inked, the chips at its foot are not, and the ink keeps the
    /// winding of the faces it follows (it is drawn with their near side culled).
    #[test]
    fn heaps_are_inked_round_their_crags() {
        let geo = live3d::nature::stone_heap(0, live3d::nature::STONE_SIZES - 1).geo;
        let ink = hull(&geo, 1.0, 1.0, |_| true);
        assert!(!ink.indices.is_empty() && ink.indices.len() < geo.indices.len());
        assert!(ink.vertices.iter().all(|v| v.normal.w == INK && v.normal.truncate().length() > 0.5));
        let tri = |g: &Geo, t: &[u32]| {
            let [a, b, c] = [0, 1, 2].map(|k| g.vertices[t[k] as usize].position);
            (b - a).cross(c - a)
        };
        let first = ink.indices.chunks(3).next().unwrap();
        let same = geo.indices.chunks(3).find(|t| (0..3).all(|k| geo.vertices[t[k] as usize].position == ink.vertices[first[k] as usize].position)).unwrap();
        assert!(tri(&ink, first).dot(tri(&geo, same)) > 0.0);
    }
}
