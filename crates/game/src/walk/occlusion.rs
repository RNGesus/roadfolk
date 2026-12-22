//! How much sky each vertex of a walk model sees, the walk's stand-in for the bake's sky
//! occlusion (`live3d::shaders::LIT_FRAGMENT`'s `sky_seen`): the same sky directions, each
//! weighted by how squarely it faces the surface, but traced once per model on the CPU through
//! a grid of the model's surface, not read from depth maps every frame. Kept in the vertex
//! alpha, where the bake keeps the part. Also the ink the bake draws round each part, as a
//! shell the walk draws behind it ([`hull`]).
use crate::live3d::{self, Geo};
use macroquad::prelude::*;
use std::collections::HashMap;

/// Minimum grid cells along the model's longest side, target voxel width for large ruins,
/// and upper cell cap so large landmarks keep the same seam precision as buildings.
const CELLS: f32 = 64.0;
const TARGET_CELL: f32 = 0.35;
const MAX_CELLS: f32 = 192.0;
/// How many base cells a ray looks along: what shades a corner is near it, and the long rays
/// across the empty sky round a model would cost the most.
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

/// One pose in progress. Group vertices sharing both position and face orientation
/// before tracing so smooth faces share rays across batch boundaries while sharp
/// 90° edges and hidden joint end-caps never pull a visible face's ray origin into
/// an adjacent block.
pub(crate) struct Trace {
    grid: Grid,
    sky: Vec<Vec3>,
    suns: Vec<Vec3>,
    building: bool,
    corners: HashMap<(IVec3, IVec3), Corner>,
    triangles: usize,
    grouped: usize,
    lit: usize,
    walls: Option<WallLight>,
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
            walls: None,
        })
    }

    /// Fill a piece of the grid, accumulate face normals, or trace a short
    /// vertex batch. Keep the unoccluded GPU mesh until all vertices are ready.
    pub fn step(&mut self, geo: &mut Geo) -> bool {
        let triangles = geo.indices.as_chunks::<3>().0;
        if self.triangles < triangles.len() {
            let end = (self.triangles + 512).min(triangles.len());
            self.grid
                .fill(&geo.vertices, &triangles[self.triangles..end]);
            self.triangles = end;
            return false;
        }
        let key = |v: &Vertex| {
            let n = v.normal.truncate().normalize_or(Vec3::Z);
            (
                (v.position * 64.0).round().as_ivec3(),
                (n * 2.0).round().as_ivec3(),
            )
        };
        if self.grouped < geo.vertices.len() {
            let end = (self.grouped + 2048).min(geo.vertices.len());
            for v in &geo.vertices[self.grouped..end] {
                let c = self.corners.entry(key(v)).or_insert(Corner {
                    position: v.position,
                    normal: Vec3::ZERO,
                    visibility: None,
                });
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
                let dir = corner.normal.normalize_or(Vec3::Z);
                // Clear the face's own rasterized voxel layer (`|nx| + |ny| + |nz|` cells
                // along `dir`) with a small margin without overshooting across narrow joints.
                let clearance = dir.abs().dot(Vec3::ONE) + 0.25;
                let from = corner.position + dir * (self.grid.cell * clearance);
                let mask = |dirs: &[Vec3]| {
                    dirs.iter()
                        .enumerate()
                        .filter(|&(_, &d)| self.grid.open(from, d))
                        .fold(0u32, |m, (i, _)| m | 1 << i)
                };
                (mask(&self.sky), mask(&self.suns))
            });
            let (mut seen, mut total) = (0.0, 0.0);
            for (i, &d) in self.sky.iter().enumerate() {
                let c = n.dot(d);
                if c > 0.0 {
                    total += c;
                    if sky_open & 1 << i != 0 {
                        seen += c;
                    }
                }
            }
            // Downward-facing undersides see few or no upper-hemisphere sky rays; blend
            // smoothly toward ground bounce (1.0) instead of snapping from 1.0 to 0.0 when
            // a single grazing ray hits an overhang or opposing arch stone.
            let under = (-n.z).max(0.0);
            let bounce = 0.75 * under * under;
            let seen = if total + bounce > 0.0 {
                (seen + bounce) / (total + bounce)
            } else {
                1.0
            };
            v.color[3] = (seen * 255.0).round() as u8;
            if self.building {
                // 17 direct visibility bits above the five material bits.
                debug_assert!((0. ..32.).contains(&v.normal.w));
                v.normal.w += (sun_open * 32) as f32;
                v.color[3] = 100 + (seen * 155.) as u8;
                continue;
            }
            let facing = self
                .suns
                .iter()
                .enumerate()
                .filter(|(_, s)| n.dot(**s) > 0.0);
            let (lit, facing) = facing.fold((0, 0), |(lit, all), (i, _)| {
                (lit + (sun_open >> i & 1), all + 1)
            });
            if facing > 0 {
                v.normal.w -= SHADE * (1.0 - lit as f32 / facing as f32);
            }
        }
        self.lit = end;
        if end != geo.vertices.len() {
            return false;
        }
        if self.building {
            let Some(walls) = &mut self.walls else {
                for course in &geo.light_courses {
                    light_course(&mut geo.vertices, course);
                }
                self.walls = Some(WallLight::default());
                return false;
            };
            if !walls.step(geo) {
                return false;
            }
            // Recesses retain the darker mortar colour. Casting rays from
            // deep in the joint would add a second, nearly black shadow.
            for &(start, [a, b]) in &geo.light_bevels {
                for (dst, src) in (start..).zip([a, b, b, a, a, b, b, a]) {
                    copy_light(&mut geo.vertices, src, dst);
                }
            }
        }
        true
    }
}

fn copy_light(vertices: &mut [Vertex], from: usize, to: usize) {
    let light = vertices[from];
    let v = &mut vertices[to];
    v.color[3] = light.color[3];
    v.normal.w = light.normal.w;
    v.uv = light.uv;
}

/// A weighted sum of the traced light of several vertices. The sun then falls in sevenths on a
/// vertex, not all or nothing.
#[derive(Default)]
struct Blend {
    weight: u32,
    sky: u32,
    sun: [u32; crate::sunlight::SAMPLES],
}

impl Blend {
    fn add(&mut self, w: u32, (sky, sun): (u32, u32)) {
        if w == 0 {
            return;
        }
        self.weight += w;
        self.sky += w * sky;
        for (bit, value) in self.sun.iter_mut().enumerate() {
            *value += w * ((sun >> bit) & 1);
        }
    }

    /// The material keeps its five bits, and its texture coordinates give way to the light.
    fn write(&self, v: &mut Vertex) {
        let planes = sun_planes(self.sun, self.weight);
        v.color[3] = ((self.sky + self.weight / 2) / self.weight) as u8;
        v.normal.w = ((1 << 22) | (planes[0] << 5) | (v.normal.w as u32 & 31)) as f32;
        v.uv = vec2(planes[1] as f32, planes[2] as f32);
    }
}

/// The sky and the sun that were traced for a vertex.
fn traced(v: &Vertex) -> (u32, u32) {
    (v.color[3] as u32, v.normal.w as u32 >> 5)
}

/// How far flat stone and plaster blend their light, along a course and up the wall. Less than
/// half a course up, so that the shade under a ledge stays there.
const WALL_BLEND: Vec2 = vec2(1.1, 0.42);

/// A place on a plane of stone or plaster, the light traced there and the vertices that lie there.
struct Place {
    at: Vec2,
    light: (u32, u32),
    vertices: Vec<usize>,
}

/// Blends the light of fitted blocks and plaster over the joints with what lies beside them in
/// the same plane. The sun reaches a corner or it doesn't, so between two corners that differ a
/// shadow would run over a stone as a dark wedge that stops at the joint. A few at a time, as
/// the walk bakes a building between frames.
#[derive(Default)]
struct WallLight {
    grouped: usize,
    /// By plane, the places on it that have light.
    planes: HashMap<IVec4, HashMap<IVec2, Place>>,
    /// The same, each plane sorted along the wall.
    rows: Vec<Vec<Place>>,
    /// The next plane, and the next place on it.
    blended: (usize, usize),
    bevelled: usize,
}

impl WallLight {
    fn step(&mut self, geo: &mut Geo) -> bool {
        // Single faces, then the six faces of each block.
        let (faces, blocks) = (&geo.light_faces, &geo.light_blocks);
        let quads = faces.len() + blocks.len() * 6;
        if self.grouped < quads {
            let end = (self.grouped + 768).min(quads);
            for quad in self.grouped..end {
                let first = match quad.checked_sub(faces.len()) {
                    None => faces[quad],
                    Some(k) => blocks[k / 6] + k % 6 * 4,
                };
                for (k, v) in geo.vertices[first..first + 4].iter().enumerate() {
                    self.group(v, first + k);
                }
            }
            self.grouped = end;
            return false;
        }
        if !self.planes.is_empty() {
            self.rows = std::mem::take(&mut self.planes)
                .into_values()
                .map(|places| {
                    let mut row: Vec<_> = places.into_values().collect();
                    row.sort_unstable_by(|a, b| a.at.x.total_cmp(&b.at.x));
                    row
                })
                .collect();
            return false;
        }
        let mut left = 512;
        while left > 0 && self.blended.0 < self.rows.len() {
            let (plane, k) = self.blended;
            let row = &self.rows[plane];
            let end = (k + left).min(row.len());
            for place in &row[k..end] {
                let blend = blend_at(row, place.at);
                for &i in &place.vertices {
                    blend.write(&mut geo.vertices[i]);
                }
            }
            left -= end - k;
            self.blended = if end == row.len() {
                (plane + 1, 0)
            } else {
                (plane, end)
            };
        }
        if left == 0 {
            return false;
        }
        // A bevel takes the light of the faces it lies between.
        let end = (self.bevelled + 256).min(geo.light_blocks.len());
        for &block in &geo.light_blocks[self.bevelled..end] {
            for (k, &face) in live3d::kit::bevel_corners().iter().enumerate() {
                copy_light(&mut geo.vertices, block + face, block + 24 + k);
            }
        }
        self.bevelled = end;
        end == geo.light_blocks.len()
    }

    fn group(&mut self, v: &Vertex, i: usize) {
        let n = v.normal.truncate();
        let across = Vec3::Z.cross(n).normalize_or(Vec3::X);
        let at = vec2(v.position.dot(across), v.position.dot(n.cross(across)));
        let plane = (n * 64.0).extend(v.position.dot(n) * 64.0).round();
        self.planes
            .entry(plane.as_ivec4())
            .or_default()
            .entry((at * 64.0).round().as_ivec2())
            .or_insert_with(|| Place {
                at,
                light: traced(v),
                vertices: Vec::new(),
            })
            .vertices
            .push(i);
    }
}

/// The light at `at` on a plane from the places round it, the nearest counting most.
fn blend_at(row: &[Place], at: Vec2) -> Blend {
    let mut blend = Blend::default();
    let from = row.partition_point(|p| p.at.x < at.x - WALL_BLEND.x);
    for p in &row[from..] {
        if p.at.x > at.x + WALL_BLEND.x {
            break;
        }
        let far = ((p.at - at) / WALL_BLEND).length();
        blend.add(((1.0 - far).max(0.0) * 64.0) as u32, p.light);
    }
    blend
}

/// Blur along each bed, across joints but never across the mouth of an
/// oven. Both copies of an edge receive the same light. Stone colour,
/// bevels and the shadows at the top and bottom stay independent.
fn light_course(vertices: &mut [Vertex], course: &live3d::LightCourse) {
    let count = course.faces.len();
    let radius = (count as isize / 8).clamp(3, 6);
    let mut samples = Vec::with_capacity(count);
    for row in [0, 2] {
        let edge = |i: usize, end: bool| course.faces[i] + row + usize::from((row == 2) != end);
        samples.clear();
        samples
            .extend((0..count).map(|i| [false, true].map(|end| traced(&vertices[edge(i, end)]))));
        for i in 0..count + usize::from(!course.closed) {
            let mut blend = Blend::default();
            // Use a similar angular width on the well, the dome and the collar.
            for offset in -radius..radius {
                let j = i as isize + offset;
                if !course.closed && !(0..count as isize).contains(&j) {
                    continue;
                }
                let w = (radius - offset.max(-offset - 1)) as u32;
                for light in samples[j.rem_euclid(count as isize) as usize] {
                    blend.add(w, light);
                }
            }
            if i < count {
                blend.write(&mut vertices[edge(i, false)]);
            }
            if i > 0 || course.closed {
                blend.write(&mut vertices[edge((i + count - 1) % count, true)]);
            }
        }
    }
}

fn sun_planes(sun: [u32; crate::sunlight::SAMPLES], weight: u32) -> [u32; 3] {
    const {
        assert!(crate::sunlight::SAMPLES == 17);
    }
    let mut planes = [0; 3];
    for (bit, value) in sun.into_iter().enumerate() {
        let level = (value * 7 + weight / 2) / weight;
        for (k, plane) in planes.iter_mut().enumerate() {
            *plane |= ((level >> k) & 1) << bit;
        }
    }
    planes
}

/// The sun at its height from `n` ways round, for models drawn turned any way.
pub fn suns_round(n: usize) -> Vec<Vec3> {
    let sun = live3d::SUN.normalize();
    let across = sun.truncate().length();
    (0..n)
        .map(|i| {
            (Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU) * across).extend(sun.z)
        })
        .collect()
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
            out.vertices.push(Vertex {
                position: v.position,
                uv: vec2(width, 0.0),
                color: [52, 30, 20, 255],
                normal: n.extend(INK),
            });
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

/// The cells a model's faces pass through, stored as a compact bitset.
struct Grid {
    lo: Vec3,
    cell: f32,
    reach: f32,
    size: [usize; 3],
    solid: Vec<u64>,
}

impl Grid {
    fn new(geo: &Geo) -> Option<Grid> {
        let (lo, hi) = geo.vertices.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(lo, hi), v| (lo.min(v.position), hi.max(v.position)),
        );
        let extent = (hi - lo).max_element();
        if extent.is_nan() || extent <= 1e-4 {
            return None;
        }
        let cells = (extent / TARGET_CELL).ceil().clamp(CELLS, MAX_CELLS);
        let cell = extent / cells;
        let reach = REACH * (cells / CELLS);
        let lo = lo - Vec3::splat(cell * 2.0);
        let span = ((hi - lo) / cell).ceil() + 3.0;
        let size = [span.x as usize, span.y as usize, span.z as usize];
        let bits = size[0] * size[1] * size[2];
        Some(Grid {
            lo,
            cell,
            reach,
            size,
            solid: vec![0u64; bits.div_ceil(64)],
        })
    }

    #[inline]
    fn set(&mut self, k: usize) {
        self.solid[k >> 6] |= 1u64 << (k & 63);
    }

    #[inline]
    fn get(&self, k: usize) -> bool {
        (self.solid[k >> 6] >> (k & 63)) & 1 != 0
    }

    fn fill(&mut self, vertices: &[Vertex], triangles: &[[u32; 3]]) {
        // Every face sampled finer than a cell, so its cells join up.
        for tri in triangles {
            let [a, b, c] = tri.map(|k| vertices[k as usize].position);
            let longest = (b - a).length().max((c - a).length()).max((c - b).length());
            let steps = (longest / (self.cell * 0.5)).ceil().max(1.0) as usize;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let p = a
                        + (b - a) * (i as f32 / steps as f32)
                        + (c - a) * (j as f32 / steps as f32);
                    if let Some(k) = self.index(p) {
                        self.set(k);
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
        (x < self.size[0] && y < self.size[1] && z < self.size[2])
            .then(|| (z * self.size[1] + y) * self.size[0] + x)
    }

    /// Whether the ray from `p` along `d` leaves the grid, or goes `self.reach` cells, without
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
            if self.get(((at[2] * size[1] + at[1]) * size[0] + at[0]) as usize) {
                return false;
            }
            let i = if next[0] < next[1] {
                if next[0] < next[2] { 0 } else { 2 }
            } else if next[1] < next[2] {
                1
            } else {
                2
            };
            if next[i] > self.reach {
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

    #[test]
    fn stone_sun_visibility_decodes_at_both_ends_of_the_day() {
        for level in 0..=7 {
            let mut sun = [0; crate::sunlight::SAMPLES];
            sun[0] = level;
            sun[16] = 7 - level;
            let [lo, mid, hi] = sun_planes(sun, 7);
            let normal_w = ((1 << 22) | (lo << 5) | 2) as f32;
            let decode = |index: i32| {
                let bit = |mask: f32| (mask / 2f32.powi(index)).floor() % 2.;
                bit((normal_w / 32.).floor()) + 2. * bit(mid as f32) + 4. * bit(hi as f32)
            };
            assert_eq!(decode(0), level as f32);
            assert_eq!(decode(8), 0.);
            assert_eq!(decode(16), (7 - level) as f32);
        }
    }

    #[test]
    fn ring_shadows_cross_joints_without_changing_the_stone() {
        for mut geo in [
            live3d::well::model().geo,
            live3d::slaughterhouse::model().geo,
        ] {
            assert!(!geo.light_courses.is_empty());
            let before = geo.vertices.clone();
            let mut trace = Trace::building(&geo);
            while !trace.step(&mut geo) {}
            let mut partial = false;
            for course in &geo.light_courses {
                let count = course.faces.len();
                for i in 0..count {
                    let next = (i + 1) % count;
                    if next == 0 && !course.closed {
                        continue;
                    }
                    let start = course.faces[i];
                    let end = course.faces[next];
                    for (a, b) in [(1, 0), (2, 3)] {
                        let left = &geo.vertices[start + a];
                        let right = &geo.vertices[end + b];
                        assert_eq!(left.color[3], right.color[3]);
                        assert_eq!(left.normal.w, right.normal.w);
                        assert_eq!(left.uv, right.uv);
                        assert_eq!(&left.color[..3], &before[start + a].color[..3]);
                        assert_eq!(left.normal.w as u32 & 31, before[start + a].normal.w as u32);
                        partial |= left.uv.x != left.uv.y;
                    }
                }
            }
            assert!(partial, "only binary shadows on the entire model");
            assert!(!geo.light_bevels.is_empty());
            for (start, [a, b]) in geo.light_bevels {
                for (dst, src) in (start..).zip([a, b, b, a, a, b, b, a]) {
                    let v = &geo.vertices[dst];
                    assert_eq!(v.normal.w, geo.vertices[src].normal.w);
                    assert_eq!(v.uv, geo.vertices[src].uv);
                    assert_eq!(&v.color[..3], &before[dst].color[..3]);
                }
            }
        }
    }

    /// The light of a wall runs on over its joints and into the bevels, and leaves the grain and
    /// the colour of the stone alone.
    #[test]
    fn wall_shadows_cross_joints_without_changing_the_stone() {
        for mut geo in [
            live3d::armory::model().geo,
            live3d::mint::model().geo,
            live3d::smelter::model().geo,
        ] {
            let before = geo.vertices.clone();
            let mut trace = Trace::building(&geo);
            while !trace.step(&mut geo) {}
            assert!(!geo.light_blocks.is_empty());
            let light = |v: &Vertex| (v.color[3], v.normal.w, v.uv);
            for &block in &geo.light_blocks {
                let faces = &geo.vertices[block..block + 24];
                for bevel in &geo.vertices[block + 24..block + 96] {
                    let same = faces
                        .iter()
                        .filter(|v| v.position.distance(bevel.position) < 1e-4);
                    assert!(same.clone().count() > 0, "a bevel off its block");
                    assert!(same.into_iter().any(|v| light(v) == light(bevel)));
                }
            }
            let mut soft = 0;
            for (v, old) in geo.vertices.iter().zip(&before) {
                assert_eq!(&v.color[..3], &old.color[..3]);
                let grain = old.normal.w as u32 & 31;
                assert_eq!(v.normal.w as u32 & 31, grain);
                // Only stone (2) and plaster (4) can do without their texture coordinates.
                assert!(v.uv == old.uv || [2, 4].contains(&grain), "grain {grain}");
                soft += usize::from(v.normal.w >= 4_194_304.0 && v.uv.x != v.uv.y);
            }
            assert!(soft > 100, "only hard shadows on the walls: {soft}");
        }
    }

    /// Every shader that draws a traced building unpacks its light alike. The map's mill once
    /// read the lowest of the three bits alone.
    #[test]
    fn every_shader_of_a_traced_building_unpacks_soft_light() {
        let decoder = live3d::open_sun!();
        assert!(decoder.contains(&format!("if (code < {}.0) return low;", 1 << 22)));
        for shader in [super::super::scene::VERTEX, crate::mill3d::TOWER_VERTEX] {
            assert!(shader.contains(decoder) && shader.contains("open_sun(normal.w, Day.x, uv)"));
        }
    }

    /// Under a tree's crown its trunk sees less sky than the top of the crown does, and the sun,
    /// from wherever round about, reaches the top of the crown but not the top of the trunk.
    #[test]
    fn the_crown_shades_the_trunk() {
        let mut geo = live3d::nature::walk_tree(false, 0, false).geo;
        // The trunk's top ring, under the crown (wood grain, before the bake marks it).
        let top_of_trunk: Vec<usize> = (0..geo.vertices.len())
            .filter(|&i| {
                geo.vertices[i].normal.w == 1.0
                    && geo.vertices[i].position.z > 5.0
                    && geo.vertices[i].position.truncate().length() < 1.5
            })
            .collect();
        assert!(!top_of_trunk.is_empty());
        bake(&mut geo, &suns_round(8));
        let top = geo
            .vertices
            .iter()
            .max_by(|a, b| a.position.z.total_cmp(&b.position.z))
            .unwrap();
        let mean = top_of_trunk
            .iter()
            .map(|&i| geo.vertices[i].color[3] as f32)
            .sum::<f32>()
            / top_of_trunk.len() as f32;
        assert!(
            top.color[3] > 200,
            "the crown's top sees the sky: {}",
            top.color[3]
        );
        assert!(
            mean < top.color[3] as f32 * 0.7,
            "the trunk is shaded: {mean} vs {}",
            top.color[3]
        );
        assert!(
            top.normal.w.fract() == 0.0,
            "the sun reaches the crown's top: {}",
            top.normal.w
        );
        assert!(
            top_of_trunk
                .iter()
                .all(|&i| geo.vertices[i].normal.w < 1.0 - SHADE * 0.5),
            "the sun doesn't reach under the crown"
        );
    }

    /// Every crag of a heap is inked, the chips at its foot are not, and the ink keeps the
    /// winding of the faces it follows (it is drawn with their near side culled).
    #[test]
    fn heaps_are_inked_round_their_crags() {
        let geo = live3d::nature::stone_heap(0, live3d::nature::STONE_SIZES - 1).geo;
        let ink = hull(&geo, 1.0, 1.0, |_| true);
        assert!(!ink.indices.is_empty() && ink.indices.len() < geo.indices.len());
        assert!(
            ink.vertices
                .iter()
                .all(|v| v.normal.w == INK && v.normal.truncate().length() > 0.5)
        );
        let tri = |g: &Geo, t: &[u32]| {
            let [a, b, c] = [0, 1, 2].map(|k| g.vertices[t[k] as usize].position);
            (b - a).cross(c - a)
        };
        let first = ink.indices.chunks(3).next().unwrap();
        let same = geo
            .indices
            .chunks(3)
            .find(|t| {
                (0..3).all(|k| {
                    geo.vertices[t[k] as usize].position == ink.vertices[first[k] as usize].position
                })
            })
            .unwrap();
        assert!(tri(&ink, first).dot(tri(&geo, same)) > 0.0);
    }

    /// Sharp masonry joints must not let a hidden joint end-cap pull a visible face's
    /// ray origin into the neighbouring stone, and curved arch undersides must not snap
    /// dark across a single grazing sky ray.
    #[test]
    fn harbour_crown_joints_and_underside_stay_smoothly_lit() {
        let mut geo = live3d::ruins::model(sim::RuinKind::HarbourLight, 0).geo;
        bake(&mut geo, &suns_round(8));
        // Visible inner underside of the upper crown arch (`z > 48.0`, pointing down
        // into the open ring, excluding hidden vertical/tilted joint end-caps).
        let underside: Vec<u8> = geo
            .vertices
            .iter()
            .filter(|v| v.position.z > 48.0 && v.normal.z < -0.75)
            .map(|v| v.color[3])
            .collect();
        assert!(!underside.is_empty());
        let min_seen = *underside.iter().min().unwrap();
        assert!(
            min_seen >= 140,
            "arch underside snapped dark at a joint or grazing ray: min seen = {min_seen}"
        );
    }

    /// Two adjacent blocks separated by a narrow masonry gap must keep their visible
    /// outward faces bright right up to the seam, while the hidden joint faces stay shaded.
    #[test]
    fn masonry_joint_end_caps_do_not_contaminate_visible_faces() {
        let mut geo = Geo::default();
        let add_box = |g: &mut Geo, x0: f32, x1: f32| {
            let (y0, y1, z0, z1) = (-2.0, 2.0, 0.0, 4.0);
            let faces = [
                (
                    Vec3::X,
                    [
                        vec3(x1, y0, z0),
                        vec3(x1, y1, z0),
                        vec3(x1, y1, z1),
                        vec3(x1, y0, z1),
                    ],
                ),
                (
                    -Vec3::X,
                    [
                        vec3(x0, y1, z0),
                        vec3(x0, y0, z0),
                        vec3(x0, y0, z1),
                        vec3(x0, y1, z1),
                    ],
                ),
                (
                    Vec3::Y,
                    [
                        vec3(x1, y1, z0),
                        vec3(x0, y1, z0),
                        vec3(x0, y1, z1),
                        vec3(x1, y1, z1),
                    ],
                ),
                (
                    -Vec3::Y,
                    [
                        vec3(x0, y0, z0),
                        vec3(x1, y0, z0),
                        vec3(x1, y0, z1),
                        vec3(x0, y0, z1),
                    ],
                ),
                (
                    Vec3::Z,
                    [
                        vec3(x0, y0, z1),
                        vec3(x1, y0, z1),
                        vec3(x1, y1, z1),
                        vec3(x0, y1, z1),
                    ],
                ),
                (
                    -Vec3::Z,
                    [
                        vec3(x0, y1, z0),
                        vec3(x1, y1, z0),
                        vec3(x1, y0, z0),
                        vec3(x0, y0, z0),
                    ],
                ),
            ];
            for (n, q) in faces {
                g.face(live3d::Mat::Sandstone, 1.0, n, &q, &[Vec2::ZERO; 4]);
            }
        };
        add_box(&mut geo, -4.0, -0.05);
        add_box(&mut geo, 0.05, 4.0);
        bake(&mut geo, &[live3d::SUN]);
        let visible_front_at_seam: Vec<u8> = geo
            .vertices
            .iter()
            .filter(|v| v.position.x.abs() < 0.1 && v.normal.y > 0.9)
            .map(|v| v.color[3])
            .collect();
        let hidden_joint_cap: Vec<u8> = geo
            .vertices
            .iter()
            .filter(|v| v.position.x.abs() < 0.1 && v.normal.x.abs() > 0.9)
            .map(|v| v.color[3])
            .collect();
        assert!(!visible_front_at_seam.is_empty() && !hidden_joint_cap.is_empty());
        assert!(
            visible_front_at_seam.iter().all(|&s| s >= 220),
            "visible face darkened at seam: {visible_front_at_seam:?}"
        );
        assert!(
            hidden_joint_cap.iter().all(|&s| s < 120),
            "hidden joint cap should remain occluded: {hidden_joint_cap:?}"
        );
    }
}
