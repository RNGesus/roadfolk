//! Soft, short shadows under outdoor figures. Drawn on the walk surfaces
//! before the actors, without adding texture lookups to the scene shader.
use super::{gpu::View, ground, scene};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, gl};
use macroquad::prelude::*;
use sim::{Map, Object, Walker, World};

// The long axis is in the direction the animal faces. Both are radii, in
// walk units for people and the animal's own model units for livestock.
const BOOTS: Vec2 = vec2(2., 2.);
const HOOVES: Vec2 = vec2(3.4, 2.1);

/// One material and one pair of flushes for all the actors in view.
pub(super) struct Batch<'a> {
    world: &'a World,
    eye: Vec2,
    size: f32,
}

impl<'a> Batch<'a> {
    pub fn begin(material: &Material, view: &View, world: &'a World) -> Self {
        unsafe { get_internal_gl() }.flush();
        gl_use_material(material);
        let strength = crate::tune::get("contact.alpha") * (0.72 + 0.28 * view.light.phase.y);
        material.set_uniform("Strength", strength);
        material.set_uniform("Eye", view.eye.truncate());
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(None);
        gl.draw_mode(DrawMode::Triangles);
        Self {
            world,
            eye: view.eye.truncate(),
            size: crate::tune::get("contact.size"),
        }
    }

    pub fn walker(&self, w: &Walker, at: Vec3, yaw: f32, animal: bool) {
        let axis = Vec2::from_angle(yaw);
        let floor = Floor::under(self.world, w, at, axis);
        if animal {
            self.draw(at, axis, HOOVES * scene::ANIMAL_SCALE, floor);
        } else {
            self.draw(at, Vec2::X, BOOTS, floor);
        }
    }

    pub fn boots(&self, at: Vec3) {
        self.draw(at, Vec2::X, BOOTS, Floor::Land);
    }

    pub fn pen(&self, at: Vec2, axis: Vec2, scale: f32, floor: f32) {
        self.draw(at.extend(floor), axis, HOOVES * scale, Floor::Pen(floor));
    }

    fn draw(&self, at: Vec3, axis: Vec2, radii: Vec2, floor: Floor) {
        if at.truncate().distance_squared(self.eye) >= 125. * 125. {
            return;
        }
        let vertices = fan(&self.world.map, at, axis, radii * self.size, floor);
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.geometry(
            &vertices,
            &[0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6, 0, 6, 1],
        );
    }

    pub fn finish(self, scene: &Material) {
        // Miniquad's GL backend uses depth_write to *enable the test*. Its
        // pipeline doesn't set the GL write mask. Mask only this batch and
        // restore it before the figures or any later depth clear.
        unsafe {
            gl::glDepthMask(0);
            get_internal_gl().flush();
            gl::glDepthMask(1);
        }
        gl_use_material(scene);
    }
}

#[derive(Clone, Copy)]
enum Floor {
    Land,
    Road { across: Vec2, rise: f32 },
    Pen(f32),
}

impl Floor {
    fn under(world: &World, walker: &Walker, at: Vec3, axis: Vec2) -> Self {
        let map = &world.map;
        let nodes = [walker.pos, walker.stop_node()];
        if !nodes.iter().all(|&n| {
            map.road[n as usize].is_some() || matches!(map.object[n as usize], Object::Flag(_))
        }) {
            return Self::Land;
        }
        // Strips bridge the two faces on either side of the road. In a
        // hollow the middle of the tread stands higher than the land there.
        // Standing at a bend, follow the round patch centred on the node.
        if !walker.is_moving() {
            return Self::Road {
                across: Vec2::ZERO,
                rise: 0.,
            };
        }
        let busy = nodes
            .into_iter()
            .find_map(|n| map.road[n as usize])
            .is_some_and(|id| world.roads[id as usize].donkey.is_some());
        let half = scene::ROAD_HALF * if busy { scene::BUSY_SCALE } else { 1. };
        let side = axis.perp();
        let edge = |d| ground::surface(map, at.truncate() + side * d).map_or(at.z, |(_, z)| z);
        let rise = 0.5 * (edge(half) + edge(-half)) - at.z;
        Self::Road {
            across: side / half,
            rise,
        }
    }

    fn height(self, offset: Vec2, z: f32) -> f32 {
        match self {
            Self::Land => z,
            Self::Road { across, rise } => {
                let centre = (1. - offset.dot(across).abs()).max(0.);
                z + (scene::ROAD_TOP + rise * centre).max(0.)
            }
            Self::Pen(top) => z.max(top),
        }
    }
}

// Six spokes follow the hex edges, so at a node each wedge lies on one
// terrain face. Turn the falloff in UV space only, never the land samples.
fn fan(map: &Map, at: Vec3, axis: Vec2, radii: Vec2, floor: Floor) -> [Vertex; 7] {
    const X: f32 = ground::STEP * 0.5 / ground::ROW;
    let inverse = vec2(axis.x, -axis.y);
    [
        Vec2::ZERO,
        vec2(2. * X, 0.),
        vec2(X, 1.),
        vec2(-X, 1.),
        vec2(-2. * X, 0.),
        vec2(-X, -1.),
        vec2(X, -1.),
    ]
    .map(|q| {
        let offset = radii.x * q;
        let xy = at.truncate() + offset;
        let z = ground::surface(map, xy).map_or(at.z, |(_, z)| z);
        let uv = inverse.rotate(offset) / radii;
        Vertex::new2(xy.extend(floor.height(offset, z)), uv, WHITE)
    })
}

pub(super) fn material() -> Material {
    let vertex = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
uniform mat4 Projection, Model;
uniform vec2 Eye;
varying highp vec2 uv;
varying lowp float fade;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    // A small depth bias, leaving the projected soles exactly where they are.
    gl_Position.z -= 0.003;
    uv = texcoord;
    fade = 1.0 - smoothstep(55.0, 115.0, distance(position.xy, Eye));
}"#;
    let fragment = r#"#version 100
precision highp float;
uniform float Strength;
varying highp vec2 uv;
varying lowp float fade;
void main() {
    float a = max(0.0, 1.0 - dot(uv, uv));
    float shade = Strength * fade * a * a * (0.6 + 0.4 * a);
    // Multiply the ground colour, so even the darkest pen cannot get lighter.
    gl_FragColor = vec4(vec3(0.94, 1.0, 0.88) * shade, 0.0);
}"#;
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("Strength", UniformType::Float1),
                UniformDesc::new("Eye", UniformType::Float2),
            ],
            pipeline_params: PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true, // GL test switch. Batch::finish masks writes.
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Zero,
                    BlendFactor::OneMinusValue(BlendValue::SourceColor),
                )),
                color_write: (true, true, true, false),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("walk contact shade")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_follows_each_face_of_a_crest_even_as_the_animal_turns() {
        let mut map = Map::generate(32, 32, 7);
        let node = map.node(16, 16);
        map.height[node as usize] += 4;
        let at = ground::point(&map, node);
        let across = fan(&map, at, Vec2::X, HOOVES, Floor::Land);
        let along = fan(&map, at, Vec2::Y, HOOVES, Floor::Land);
        assert!(across[0].position.distance(at) < 0.001);
        assert_eq!(across[0].uv, Vec2::ZERO);
        assert!(across[1].uv.length() < along[1].uv.length());
        for i in 1..=6 {
            assert_eq!(across[i].position, along[i].position);
            let j = i % 6 + 1;
            let p = (at + across[i].position + across[j].position) / 3.;
            let (_, z) = ground::surface(&map, p.truncate()).unwrap();
            assert!((p.z - z).abs() < 0.001);
            // The fan surrounds the entire fade, including between its spokes.
            let uv = (across[i].uv + across[j].uv) / 2.;
            assert!(uv.length() >= 0.999);
        }
    }

    #[test]
    fn in_a_hollow_contact_reaches_the_tread_between_the_two_road_edges() {
        let mut world = World::new(7);
        sim::scenario::build_demo_economy(&mut world);
        let path = &world.roads[0].path;
        let mut w = Walker::new(path[1]);
        w.next = Some(path[0]);
        let map = &mut world.map;
        map.height.fill(8);
        map.height[w.pos as usize] = 7;
        map.height[w.stop_node() as usize] = 7;
        let a = ground::point(map, w.pos);
        let b = ground::point(map, w.stop_node());
        let axis = (b - a).truncate().normalize();
        let at = a.lerp(b, 0.5);
        for busy in [false, true] {
            world.roads[0].donkey = busy.then_some(0);
            let half = scene::ROAD_HALF * if busy { scene::BUSY_SCALE } else { 1. };
            let floor = Floor::under(&world, &w, at, axis);
            let vertices = fan(&world.map, at, Vec2::X, BOOTS, floor);
            let top = at.z + scene::ROAD_TOP + 1.3 * half / ground::ROW;
            assert!((vertices[0].position.z - top).abs() < 0.001);
        }
        let standing = Floor::under(&world, &Walker::new(w.pos), a, Vec2::X);
        assert_eq!(standing.height(Vec2::ZERO, a.z), a.z + scene::ROAD_TOP);
    }

    #[test]
    fn pen_contact_stays_on_the_yard_until_the_verge_rises_above_it() {
        let floor = Floor::Pen(8.09);
        assert_eq!(floor.height(Vec2::ZERO, 6.), 8.09);
        assert_eq!(floor.height(Vec2::X, 9.), 9.);
    }
}
