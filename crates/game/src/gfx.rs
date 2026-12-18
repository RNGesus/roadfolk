//! Rendering back-end: the smooth-shaded terrain mesh, the soft shadow layer and post-processing.
//!
//! Frame structure (all in screen coordinates, drawn into off-screen targets):
//!   scene target  <- terrain mesh, roads, hints
//!   shadow target <- white silhouettes of everything that casts a shadow (half resolution)
//!   scene target  <- blurred, tinted shadow layer, then the sprites
//!   bloom targets <- bright-pass + separable blur (quarter resolution)
//!   screen        <- scene + bloom, colour graded, vignetted
//! The HUD is drawn on top of the screen afterwards so it stays crisp and ungraded.

use crate::{
    shaders,
    sunlight::{self, Light},
};
use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Equation, PipelineParams, UniformType,
};
use macroquad::prelude::*;
use sim::{Map, NodeId, Terrain};

/// Macroquad's per-call index budget: it drops what a draw call adds past this.
const DRAW_INDICES: u32 = 5000;
/// Rows of quads per mesh chunk on the default map; wider maps take fewer, to keep each chunk's
/// draw within [`DRAW_INDICES`].
const CHUNK_ROWS: u32 = 12;

pub const BACKGROUND: Color = Color::new(0.06, 0.12, 0.22, 1.0);

struct Chunk {
    nodes: Vec<NodeId>,
    mesh: Mesh,
}

struct Targets {
    size: (u32, u32),
    scene: RenderTarget,
    shadow: RenderTarget,
    bloom_a: RenderTarget,
    bloom_b: RenderTarget,
}

/// Static map coordinates change only on map replacement or a change of view.
/// Objects (and their heights) can change on any tick, so cache positions, not sprites.
#[derive(Default)]
pub struct Projection {
    view: Option<(Vec2, Vec2, f32, Vec2)>,
    pub screen: Vec<Vec2>,
    pub visible: Vec<NodeId>,
}

impl Projection {
    fn update(&mut self, nodes: &[Vec2], cam: Vec2, center: Vec2, z: f32, size: Vec2) -> bool {
        let view = (cam, center, z, size);
        if self.view == Some(view) {
            return false;
        }
        self.view = Some(view);
        self.screen.clear();
        self.visible.clear();
        // Conservative bounds for all node passes, including a castle whose base is
        // below the viewport. Each pass still applies its own exact visibility test.
        let margin = 170.0 * z;
        for (i, &node) in nodes.iter().enumerate() {
            let p = (node - cam) * z + center;
            self.screen.push(p);
            if p.x > -margin && p.x < size.x + margin && p.y > -margin && p.y < size.y + margin {
                self.visible.push(i as NodeId);
            }
        }
        true
    }
}

pub struct Gfx {
    pub projection: Projection,
    chunks: Vec<Chunk>,
    terrain: Material,
    shadow: Material,
    pub cast: Material,
    surface: Material,
    bright: Material,
    blur: Material,
    composite: Material,
    targets: Option<Targets>,
}

fn material(
    fragment: &str,
    uniforms: &[(&str, UniformType)],
    textures: &[&str],
    blend: bool,
) -> Material {
    let pipeline_params = PipelineParams {
        color_blend: blend.then(|| {
            BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )
        }),
        ..Default::default()
    };
    load_material(
        ShaderSource::Glsl {
            vertex: shaders::PASS_VERTEX,
            fragment,
        },
        MaterialParams {
            pipeline_params,
            uniforms: uniforms
                .iter()
                .map(|(n, t)| UniformDesc::new(n, *t))
                .collect(),
            textures: textures.iter().map(|t| t.to_string()).collect(),
        },
    )
    .unwrap_or_else(|e| panic!("shader failed to compile: {e:?}"))
}

/// A camera that maps screen coordinates onto a render target (y flipped so the texture
/// comes out upright when drawn back with `draw_texture_ex`).
fn target_camera(rt: &RenderTarget) -> Camera2D {
    let (sw, sh) = (screen_width(), screen_height());
    Camera2D {
        target: vec2(sw / 2.0, sh / 2.0),
        zoom: vec2(2.0 / sw, 2.0 / sh),
        render_target: Some(rt.clone()),
        ..Default::default()
    }
}

fn full_screen(tex: &Texture2D) {
    let params = DrawTextureParams {
        dest_size: Some(vec2(screen_width(), screen_height())),
        ..Default::default()
    };
    draw_texture_ex(tex, 0.0, 0.0, WHITE, params);
}

impl Gfx {
    /// `tw` is the horizontal node spacing in world pixels.
    pub fn new(map: &Map, tw: f32) -> Gfx {
        Gfx {
            projection: Projection::default(),
            chunks: terrain_chunks(map, tw),
            terrain: material(
                &shaders::terrain_fragment(),
                &[("Time", UniformType::Float1), ("Zoom", UniformType::Float1), ("Light", UniformType::Float3)],
                &[],
                false,
            ),
            surface: material(&shaders::surface_fragment(), &[("Day", UniformType::Float4), ("Condition", UniformType::Float4)], &[], true),
            cast: material(&["#version 100\nprecision highp float;\nvarying highp vec2 uv;\n", sunlight::SAMPLE,
                "void main() { gl_FragColor = vec4(1., 1., 1., max(castShade(uv), 0.6 * layer(uv, 17.0))); }"].concat(),
                &[("Day", UniformType::Float4)], &[], true),
            shadow: material(shaders::SHADOW_FRAGMENT, &[("Texel", UniformType::Float2), ("Tint", UniformType::Float4)], &[], true),
            bright: material(shaders::BRIGHT_FRAGMENT, &[("Texel", UniformType::Float2)], &[], false),
            blur: material(shaders::BLUR_FRAGMENT, &[("Dir", UniformType::Float2)], &[], false),
            composite: material(shaders::COMPOSITE_FRAGMENT, &[("Aspect", UniformType::Float2), ("Day", UniformType::Float4)], &["Bloom"], false),
            targets: None,
        }
    }

    /// Show another map (a new or loaded game), keeping the shaders and render targets.
    pub fn set_map(&mut self, map: &Map, tw: f32) {
        self.chunks = terrain_chunks(map, tw);
        self.projection.view = None;
    }

    pub fn update(&mut self, node_pos: &[Vec2], view: &crate::View) {
        let screen = vec2(screen_width(), screen_height());
        if self
            .projection
            .update(node_pos, view.cam, view.center(), view.z(), screen)
        {
            for c in &mut self.chunks {
                for (v, &n) in c.mesh.vertices.iter_mut().zip(&c.nodes) {
                    v.position = self.projection.screen[n as usize].extend(0.0);
                }
            }
        }
        let dpi = screen_dpi_scale();
        let size = (
            (screen_width() * dpi).max(1.0) as u32,
            (screen_height() * dpi).max(1.0) as u32,
        );
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let small = |div: u32| {
                let rt = render_target((size.0 / div).max(1), (size.1 / div).max(1));
                rt.texture.set_filter(FilterMode::Linear);
                rt
            };
            let scene = render_target_msaa(size.0, size.1);
            scene.texture.set_filter(FilterMode::Linear);
            self.targets = Some(Targets {
                size,
                scene,
                shadow: small(2),
                bloom_a: small(4),
                bloom_b: small(4),
            });
        }
    }

    fn targets(&self) -> &Targets {
        self.targets
            .as_ref()
            .expect("Gfx::update must run before drawing")
    }

    /// Start the frame: render into the scene target.
    pub fn begin_scene(&self) {
        set_camera(&target_camera(&self.targets().scene));
        clear_background(BACKGROUND);
    }

    pub fn draw_terrain(&self, time: f32, zoom: f32, light: Light) {
        let s = light.shadow();
        self.terrain
            .set_uniform("Light", vec3(-s.x, -s.y * 2., 1.).normalize());
        gl_use_material(&self.terrain);
        self.terrain.set_uniform("Time", time);
        self.terrain.set_uniform("Zoom", zoom);
        for c in &self.chunks {
            draw_mesh(&c.mesh);
        }
        gl_use_default_material();
    }

    /// Switch to the shadow layer: draw silhouettes in any opaque colour.
    pub fn begin_shadows(&self, light: Light) {
        self.cast.set_uniform("Day", light.phase);
        self.surface.set_uniform("Day", light.phase);
        set_camera(&target_camera(&self.targets().shadow));
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    }

    /// Back to the scene, laying the soft shadow layer over the ground.
    pub fn end_shadows(&self, light: Light) {
        let t = self.targets();
        set_camera(&target_camera(&t.scene));
        let tex = &t.shadow.texture;
        gl_use_material(&self.shadow);
        self.shadow
            .set_uniform("Texel", vec2(1.0 / tex.width(), 1.0 / tex.height()));
        self.shadow
            .set_uniform("Tint", vec4(0.04, 0.07, 0.18, 0.15 + 0.27 * light.phase.y));
        full_screen(tex);
        gl_use_default_material();
    }

    /// Overlay the current light and age on the matching pose, without
    /// rebaking every combination of stock, lighting and age.
    pub fn building(
        &self,
        sprite: &crate::art::Sprite,
        at: crate::art::Placement,
        condition: Vec4,
    ) {
        sprite.draw(at, WHITE);
        if let Some(surface) = &sprite.surface {
            gl_use_material(&self.surface);
            self.surface.set_uniform("Condition", condition);
            draw_texture_ex(
                surface,
                at.pos.x,
                at.pos.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(at.size),
                    ..Default::default()
                },
            );
            gl_use_default_material();
        }
    }

    /// Bloom + grade the scene onto the screen. The HUD is drawn after this.
    pub fn finish(&self, light: Light) {
        self.composite.set_uniform("Day", light.phase);
        let t = self.targets();
        let scene = &t.scene.texture;

        set_camera(&target_camera(&t.bloom_a));
        gl_use_material(&self.bright);
        self.bright
            .set_uniform("Texel", vec2(1.0 / scene.width(), 1.0 / scene.height()));
        full_screen(scene);

        let (bw, bh) = (t.bloom_a.texture.width(), t.bloom_a.texture.height());
        gl_use_material(&self.blur);
        for _ in 0..2 {
            set_camera(&target_camera(&t.bloom_b));
            self.blur.set_uniform("Dir", vec2(1.5 / bw, 0.0));
            full_screen(&t.bloom_a.texture);
            set_camera(&target_camera(&t.bloom_a));
            self.blur.set_uniform("Dir", vec2(0.0, 1.5 / bh));
            full_screen(&t.bloom_b.texture);
        }

        set_default_camera();
        gl_use_material(&self.composite);
        self.composite
            .set_texture("Bloom", t.bloom_a.texture.clone());
        self.composite
            .set_uniform("Aspect", vec2(screen_width() / screen_height(), 1.0));
        full_screen(scene);
        gl_use_default_material();
    }
}

/// The terrain mesh in row chunks, with smooth normals and per-vertex material fields.
fn terrain_chunks(map: &Map, tw: f32) -> Vec<Chunk> {
    let n = map.len();
    let ground = |n: NodeId| {
        let (x, y) = map.xy(n);
        vec2(
            x as f32 * tw + if y % 2 == 1 { tw * 0.5 } else { 0.0 },
            y as f32 * tw * 0.866,
        )
    };
    let p3 = |n: NodeId| ground(n).extend(map.height[n as usize] as f32 * 7.0);
    let is_water = |n: NodeId| map.terrain[n as usize] == Terrain::Water;

    // Triangles, same split as the node lattice.
    let mut tris = Vec::new();
    for y in 0..map.h - 1 {
        for x in 0..map.w - 1 {
            let (a, b, c, d) = (
                map.node(x, y),
                map.node(x + 1, y),
                map.node(x, y + 1),
                map.node(x + 1, y + 1),
            );
            let pair = if y % 2 == 0 {
                [[a, b, c], [b, d, c]]
            } else {
                [[a, d, c], [a, b, d]]
            };
            tris.extend(pair);
        }
    }

    // Smooth vertex normals: area-weighted sum of the adjacent face normals.
    let mut normals = vec![Vec3::ZERO; n];
    for t in &tris {
        let mut f = (p3(t[1]) - p3(t[0])).cross(p3(t[2]) - p3(t[0]));
        if f.z < 0.0 {
            f = -f;
        }
        for &v in t {
            normals[v as usize] += f;
        }
    }

    // Water depth: steps from the nearest land node (BFS), 0 on land.
    let mut depth = vec![u32::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    for v in 0..n as NodeId {
        if !is_water(v) {
            depth[v as usize] = 0;
            queue.push_back(v);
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

    // Height above the level of the nearest water (BFS from the water, carrying its level), so the
    // shader keeps the water and its beach off banks that rise from it: water is flat.
    let mut above = vec![f32::INFINITY; n];
    let mut level = vec![0i32; n];
    let mut queue = std::collections::VecDeque::new();
    for v in 0..n as NodeId {
        if is_water(v) {
            above[v as usize] = 0.0;
            level[v as usize] = map.height[v as usize];
            queue.push_back(v);
        }
    }
    while let Some(v) = queue.pop_front() {
        for m in map.neighbors(v) {
            if above[m as usize].is_infinite() {
                level[m as usize] = level[v as usize];
                above[m as usize] = (map.height[m as usize] - level[v as usize]).max(0) as f32;
                queue.push_back(m);
            }
        }
    }

    // Per-node material fields (sand, rock, snow, water), softened by neighbour averaging so the
    // 0.5 contours the shader thresholds on curve between nodes instead of zig-zagging along
    // triangle edges.
    let mut fields: Vec<Vec4> = (0..n as NodeId)
        .map(|v| {
            let i = v as usize;
            let water = is_water(v);
            let sand = !water && map.neighbors(v).any(is_water);
            let mountain = map.terrain[i] == Terrain::Mountain;
            let snow = if mountain {
                ((map.height[i] as f32 - 17.0) / 5.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            vec4(
                sand as u8 as f32,
                mountain as u8 as f32,
                snow,
                water as u8 as f32,
            )
        })
        .collect();
    for _ in 0..2 {
        fields = (0..n as NodeId)
            .map(|v| {
                let (sum, cnt) = map.neighbors(v).fold((Vec4::ZERO, 0.0), |(s, c), m| {
                    (s + fields[m as usize], c + 1.0)
                });
                let own = fields[v as usize];
                if cnt > 0.0 {
                    own * 0.5 + sum / cnt * 0.5
                } else {
                    own
                }
            })
            .collect();
    }

    let vertex = |v: NodeId| {
        let i = v as usize;
        let f = fields[i];
        let d = (depth[i].min(5) as f32 / 5.0).min(1.0);
        let byte = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
        Vertex {
            position: Vec3::ZERO,
            uv: ground(v),
            color: [byte(f.x), byte(f.y), byte(f.z), byte(d)],
            // The normal points up, so the shader rebuilds its z; that slot carries the height
            // above the water (capped: far from water it no longer matters).
            normal: normals[i]
                .try_normalize()
                .unwrap_or(Vec3::Z)
                .truncate()
                .extend(above[i].min(64.0))
                .extend(f.w),
        }
    };

    let mut chunks = Vec::new();
    let mut y0 = 0;
    // Two triangles per quad, `w - 1` quads a row.
    let rows = (DRAW_INDICES / ((map.w - 1) * 6)).clamp(1, CHUNK_ROWS);
    while y0 < map.h - 1 {
        let y1 = (y0 + rows).min(map.h - 1);
        let nodes: Vec<NodeId> = (y0..=y1)
            .flat_map(|y| (0..map.w).map(move |x| (x, y)))
            .map(|(x, y)| map.node(x, y))
            .collect();
        let local = |v: NodeId| {
            let (x, y) = map.xy(v);
            ((y - y0) * map.w + x) as u16
        };
        let indices = tris
            .iter()
            .filter(|t| {
                t.iter()
                    .map(|&v| map.xy(v).1)
                    .min()
                    .is_some_and(|y| y >= y0 && y < y1)
            })
            .flat_map(|t| t.map(local))
            .collect();
        let vertices = nodes.iter().map(|&v| vertex(v)).collect();
        chunks.push(Chunk {
            nodes,
            mesh: Mesh {
                vertices,
                indices,
                texture: None,
            },
        });
        y0 = y1;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_reuses_stationary_views_and_keeps_tall_sprites_in_order() {
        let mut projection = Projection::default();
        let nodes = [vec2(0., 0.), vec2(600., 0.), vec2(0., 169.)];
        let origin = Vec2::ZERO;
        let size = vec2(100., 100.);
        let center = size * 0.5;
        assert!(projection.update(&nodes, origin, center, 1., size));
        assert_eq!(projection.visible, [0, 2]);
        assert!(!projection.update(&nodes, origin, center, 1., size));
        assert!(projection.update(&nodes, origin, center, 2., size));
        assert_eq!(projection.screen[2], vec2(50., 388.));
        assert!(projection.update(&nodes, origin, origin, 2., size));
        assert!(projection.update(&nodes, nodes[1], origin, 2., size));
        assert_eq!(projection.visible, [1]);
        assert!(projection.update(&nodes, nodes[1], origin, 2., size * 2.));
    }

    #[test]
    fn terrain_chunks_draw_whole_on_every_map_size() {
        for size in sim::World::MAP_SIZES {
            let map = Map::generate(size, size, 7);
            let chunks = terrain_chunks(&map, 10.0);
            let triangles: usize = chunks.iter().map(|c| c.mesh.indices.len() / 3).sum();
            assert_eq!(
                triangles,
                ((size - 1) * (size - 1) * 2) as usize,
                "size {size}: every triangle once"
            );
            for c in &chunks {
                assert!(
                    c.mesh.indices.len() <= DRAW_INDICES as usize,
                    "size {size}: {} indices",
                    c.mesh.indices.len()
                );
                assert!(c.mesh.vertices.len() <= u16::MAX as usize);
            }
        }
    }
}
