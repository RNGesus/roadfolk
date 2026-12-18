//! A small top-down map of a world, for the new-game page (what a seed generates) and the save
//! slots (what a save holds). Terrain, forests and stone are painted into a texture once; roads,
//! buildings and the headquarters are drawn over it as shapes, so they stay crisp at any size.

use macroquad::prelude::*;
use sim::{Map, NodeId, Object, TREE_MATURE, Terrain, World};

/// Rows of the node lattice are this far apart, in node spacings (equilateral triangles).
const ROW: f32 = 0.866;
/// Texture pixels per node spacing.
const PX: f32 = 6.0;

pub struct Preview {
    tex: Texture2D,
    /// Map extent in node spacings.
    extent: Vec2,
    hq: Vec2,
    roads: Vec<Vec<Vec2>>,
    buildings: Vec<(Vec2, bool)>,
    /// One line about the land: how much water, forest and mountain, and what is near the start.
    pub summary: String,
}

/// Where node `n` lies on the flat map, in node spacings.
fn spot(map: &Map, n: NodeId) -> Vec2 {
    let (x, y) = map.xy(n);
    vec2(
        x as f32 + if y % 2 == 1 { 0.5 } else { 0.0 },
        y as f32 * ROW,
    )
}

fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    vec3(r, g, b)
}

impl Preview {
    pub fn of(world: &World) -> Preview {
        let map = &world.map;
        let n = map.len();
        let fields = node_fields(map);
        let extent = vec2(map.w as f32 - 0.5, (map.h - 1) as f32 * ROW);
        let (iw, ih) = (
            (extent.x * PX).ceil() as usize,
            (extent.y * PX).ceil() as usize,
        );
        let mut rgba = vec![0u8; iw * ih * 4];
        for py in 0..ih {
            for px in 0..iw {
                let p = vec2((px as f32 + 0.5) / PX, (py as f32 + 0.5) / PX);
                // A soft (Gaussian) blend of the nodes' fields around the pixel, then each field cut
                // at its middle: crisp, curved coastlines and forest edges, no hexagon pattern.
                let row = (p.y / ROW).floor() as i32;
                let (mut sum, mut total) = (Fields::default(), 0.0);
                for y in row - 1..=row + 2 {
                    if y < 0 || y >= map.h as i32 {
                        continue;
                    }
                    let shift = if y % 2 == 1 { 0.5 } else { 0.0 };
                    let col = (p.x - shift).floor() as i32;
                    for x in col - 1..=col + 2 {
                        if x < 0 || x >= map.w as i32 {
                            continue;
                        }
                        let node = map.node(x as u32, y as u32);
                        let d = spot(map, node).distance(p);
                        let w = (-(d / 0.6) * (d / 0.6)).exp();
                        sum.add(&fields[node as usize], w);
                        total += w;
                    }
                }
                sum.scale(1.0 / total.max(1e-6));
                let c = sum.color();
                let i = (py * iw + px) * 4;
                rgba[i..i + 4].copy_from_slice(&[to_byte(c.x), to_byte(c.y), to_byte(c.z), 255]);
            }
        }
        let tex = Texture2D::from_rgba8(iw as u16, ih as u16, &rgba);
        tex.set_filter(FilterMode::Linear);

        let roads = world
            .roads
            .iter()
            .map(|r| r.path.iter().map(|&n| spot(map, n)).collect())
            .collect();
        let buildings = world
            .buildings
            .iter()
            .map(|b| (spot(map, b.node), b.is_active()))
            .collect();
        let hq_node = world.buildings[world.hq as usize].node;

        // Shares of the land, and what the start offers.
        let count = |f: &dyn Fn(usize) -> bool| (0..n).filter(|&i| f(i)).count();
        let pct = |k: usize| (k * 100 + n / 2) / n;
        let water = pct(count(&|i| map.terrain[i] == Terrain::Water));
        let forest = pct(count(&|i| matches!(map.object[i], Object::Tree { .. })));
        let mountain = pct(count(&|i| map.terrain[i] == Terrain::Mountain));
        let near = |i: usize| map.dist(i as NodeId, hq_node) <= 10;
        let trees = count(&|i| near(i) && matches!(map.object[i], Object::Tree { .. }));
        let stones = count(&|i| near(i) && matches!(map.object[i], Object::Rock { .. }));
        let summary = format!(
            "Water {water}%  ·  forest {forest}%  ·  mountains {mountain}%  ·  near the start: {trees} trees, {stones} stone piles"
        );
        Preview {
            tex,
            extent,
            hq: spot(map, hq_node),
            roads,
            buildings,
            summary,
        }
    }

    /// The rectangle the map takes when fitted into `r` (centred, proportions kept).
    pub fn fit(&self, r: Rect) -> Rect {
        let k = (r.w / self.extent.x).min(r.h / self.extent.y);
        let (w, h) = (self.extent.x * k, self.extent.y * k);
        Rect::new(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h)
    }

    /// Draw fitted into `r`; `t` (seconds) pulses the headquarters marker.
    pub fn draw(&self, r: Rect, t: f32) {
        let m = self.fit(r);
        let k = m.w / self.extent.x;
        let at = |p: Vec2| vec2(m.x, m.y) + p * k;
        let edge = 2.0f32.max(k * 0.15);
        draw_rectangle(
            m.x - edge,
            m.y - edge,
            m.w + 2.0 * edge,
            m.h + 2.0 * edge,
            Color::from_rgba(28, 22, 16, 255),
        );
        draw_texture_ex(
            &self.tex,
            m.x,
            m.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(m.w, m.h)),
                ..Default::default()
            },
        );

        let road = Color::from_rgba(214, 188, 140, 255);
        for path in &self.roads {
            for &[start, end] in path.array_windows() {
                let (a, b) = (at(start), at(end));
                draw_line(a.x, a.y, b.x, b.y, (k * 0.35).max(1.0), road);
            }
        }
        let size = (k * 0.75).max(3.0);
        for &(p, done) in &self.buildings {
            let c = at(p);
            draw_rectangle(
                c.x - size / 2.0 - 1.0,
                c.y - size / 2.0 - 1.0,
                size + 2.0,
                size + 2.0,
                Color::from_rgba(40, 28, 18, 255),
            );
            let fill = if done {
                Color::from_rgba(236, 222, 190, 255)
            } else {
                Color::from_rgba(170, 150, 120, 255)
            };
            draw_rectangle(c.x - size / 2.0, c.y - size / 2.0, size, size, fill);
        }

        // The headquarters: a banner on a pole and a slowly pulsing ring, so the start is easy to find.
        let c = at(self.hq);
        let ring = (k * 2.6).max(9.0) * (1.0 + 0.12 * (t * 2.4).sin());
        draw_circle_lines(
            c.x,
            c.y,
            ring,
            (k * 0.3).max(1.5),
            Color::new(1.0, 0.86, 0.4, 0.9),
        );
        let pole = (k * 2.2).max(10.0);
        draw_line(
            c.x,
            c.y,
            c.x,
            c.y - pole,
            (k * 0.25).max(1.5),
            Color::from_rgba(50, 36, 24, 255),
        );
        draw_triangle(
            vec2(c.x, c.y - pole),
            vec2(c.x, c.y - pole * 0.55),
            vec2(c.x + pole * 0.6, c.y - pole * 0.78),
            Color::from_rgba(200, 60, 40, 255),
        );
    }
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// What the land is like at a node (or, blended, between nodes): each kind of ground and cover
/// as a 0..1 share, with height, water depth and light.
#[derive(Clone, Copy, Default)]
struct Fields {
    water: f32,
    /// 0 at the shore, 1 four or more steps out.
    depth: f32,
    mountain: f32,
    snow: f32,
    forest: f32,
    stone: f32,
    field: f32,
    /// Grass from lowland (0) to upland (1).
    upland: f32,
    /// Slope light: above 1 facing the sun (north-west), below 1 facing away.
    light: f32,
}

impl Fields {
    fn add(&mut self, o: &Fields, w: f32) {
        self.water += o.water * w;
        self.depth += o.depth * w;
        self.mountain += o.mountain * w;
        self.snow += o.snow * w;
        self.forest += o.forest * w;
        self.stone += o.stone * w;
        self.field += o.field * w;
        self.upland += o.upland * w;
        self.light += o.light * w;
    }

    fn scale(&mut self, k: f32) {
        let o = *self;
        *self = Fields::default();
        self.add(&o, k);
    }

    /// The colour of the blended fields: ground, then cover, then water, each cut at its middle
    /// with a soft edge a fraction of a node wide.
    fn color(&self) -> Vec3 {
        let cut = |v: f32, at: f32| smoothstep(at - 0.06, at + 0.06, v);
        let grass = rgb(0.30, 0.52, 0.18).lerp(rgb(0.45, 0.62, 0.24), self.upland);
        let rock = rgb(0.50, 0.47, 0.43).lerp(rgb(0.62, 0.58, 0.53), self.upland);
        let mut c = grass.lerp(rock, cut(self.mountain, 0.5));
        c = c.lerp(rgb(0.93, 0.95, 0.99), cut(self.snow, 0.5));
        c = c.lerp(rgb(0.84, 0.73, 0.36), cut(self.field, 0.45));
        // Forests: solid where trees stand close, a light shade where they are few.
        c = c.lerp(
            rgb(0.10, 0.29, 0.11),
            cut(self.forest, 0.45) * 0.85 + self.forest.min(0.45) * 0.3,
        );
        c = c.lerp(rgb(0.74, 0.72, 0.68), cut(self.stone, 0.4));
        c *= self.light.clamp(0.72, 1.25);
        // Sandy shores, then water from shallow to deep.
        c = c.lerp(rgb(0.80, 0.73, 0.52), cut(self.water, 0.3));
        let water = rgb(0.24, 0.62, 0.66).lerp(rgb(0.10, 0.27, 0.50), self.depth.powf(0.7));
        c.lerp(water, cut(self.water, 0.48))
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The fields of each node.
fn node_fields(map: &Map) -> Vec<Fields> {
    let n = map.len();
    let water = |i: usize| map.terrain[i] == Terrain::Water;
    // Steps from the nearest land, for the colour of deep water.
    let mut depth = vec![u32::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    for (i, d) in depth.iter_mut().enumerate() {
        if !water(i) {
            *d = 0;
            queue.push_back(i as NodeId);
        }
    }
    while let Some(v) = queue.pop_front() {
        for m in map.neighbors(v) {
            if depth[m as usize] == u32::MAX {
                depth[m as usize] = depth[v as usize] + 1;
                queue.push_back(m);
            }
        }
    }
    let height = |n: Option<NodeId>, own: i32| n.map_or(own, |n| map.height[n as usize]);
    (0..n)
        .map(|i| {
            let v = i as NodeId;
            let h = map.height[i];
            let mountain = map.terrain[i] == Terrain::Mountain;
            // Sun from the north-west: slopes facing it are lighter.
            let lit = height(map.neighbor(v, sim::SE), h) - height(map.neighbor(v, sim::NW), h)
                + (height(map.neighbor(v, sim::E), h) - height(map.neighbor(v, sim::W), h)) / 2;
            let (forest, stone, field) = match map.object[i] {
                Object::Tree { age } => (
                    0.4 + 0.6 * age.min(TREE_MATURE) as f32 / TREE_MATURE as f32,
                    0.0,
                    0.0,
                ),
                // Stone piles on mountains don't stand out from the rock around them.
                Object::Rock { .. } if !mountain => (0.0, 1.0, 0.0),
                Object::Field { .. } => (0.0, 0.0, 1.0),
                _ => (0.0, 0.0, 0.0),
            };
            Fields {
                water: water(i) as u8 as f32,
                depth: depth[i].min(4) as f32 / 4.0,
                mountain: mountain as u8 as f32,
                snow: if mountain {
                    ((h - 17) as f32 / 5.0 + 0.5).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                forest,
                stone,
                field,
                upland: if mountain {
                    ((h - 12) as f32 / 8.0).clamp(0.0, 1.0)
                } else {
                    ((h - 4) as f32 / 10.0).clamp(0.0, 1.0)
                },
                light: 1.0 + 0.045 * lit as f32,
            }
        })
        .collect()
}
