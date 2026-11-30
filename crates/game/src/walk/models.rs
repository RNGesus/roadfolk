//! Reuse each nature mesh across instances, including each animal's walk poses.
use super::occlusion;
use crate::{live3d, pixfolk};
use macroquad::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Animal {
    Deer { stag: bool },
    PackDonkey,
    Donkey { young: bool },
    Pig { young: bool },
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Kind {
    Tree { pine: bool, variant: usize, young: bool },
    Stones { shape: usize, size: usize },
    Soil,
    Grain(usize),
    Animal(Animal, usize),
}

/// Each kind's meshes, and the ink round its parts (see `occlusion::hull`), if it has any.
#[derive(Default)]
pub struct Models(HashMap<Kind, (Vec<Mesh>, Vec<Mesh>)>);

impl Models {
    pub fn draw(&mut self, kind: Kind, pos: Vec3, yaw: f32, scale: f32) {
        let (meshes, _) = self.get(kind);
        draw_at(meshes, pos, yaw, scale);
    }

    /// The ink round `kind`'s parts, placed as [`Models::draw`] places it, in the ink material.
    pub fn draw_ink(&mut self, kind: Kind, pos: Vec3, yaw: f32, scale: f32) {
        let (_, ink) = self.get(kind);
        draw_at(ink, pos, yaw, scale);
    }

    fn get(&mut self, kind: Kind) -> &(Vec<Mesh>, Vec<Mesh>) {
        // Trees and stones keep how much sky each vertex sees in its alpha (see `occlusion`),
        // which the scene's material reads while it draws these models.
        self.0.entry(kind).or_insert_with(|| {
            // Stone heaps stand turned as on the map (`MODEL_YAW`), so their crags' shadows are
            // traced from the sun; trees turn every which way, so from the sun round about.
            // Stones are inked round every crag and chip, trees round their trunks and roots
            // (their leaf cubes are inked on their faces).
            let (mut geo, suns, ink) = match kind {
                Kind::Tree { pine, variant, young } => {
                    let geo = live3d::nature::walk_tree(pine, variant, young).geo;
                    let ink = occlusion::hull(&geo, 0.0, |v| v.normal.w == 1.0);
                    (geo, Some(occlusion::suns_round(8)), Some(ink))
                }
                Kind::Stones { shape, size } => {
                    let geo = live3d::nature::stone_heap(shape, size).geo;
                    let ink = occlusion::hull(&geo, 1.0, |_| true);
                    (geo, Some(vec![live3d::SUN]), Some(ink))
                }
                Kind::Soil => (live3d::nature::soil().geo, None, None),
                Kind::Grain(stage) => (live3d::nature::field_plants(stage).geo, None, None),
                Kind::Animal(species, frame) => (animal_mesh(species, frame), None, None),
            };
            match suns {
                Some(suns) => occlusion::bake(&mut geo, &suns),
                None => occlusion::clear(&mut geo),
            }
            // Blades, stalks and ears of grain let the sun through.
            if let Kind::Grain(_) = kind {
                for v in &mut geo.vertices {
                    v.normal.w = live3d::nature::WALK_THIN;
                }
            }
            (geo.meshes(), ink.map_or(Vec::new(), |g| g.meshes()))
        })
    }
}

fn draw_at(meshes: &[Mesh], pos: Vec3, yaw: f32, scale: f32) {
    if meshes.is_empty() {
        return;
    }
    let transform = Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_z(yaw), pos);
    unsafe {
        get_internal_gl().quad_gl.push_model_matrix(transform);
    }
    for mesh in meshes {
        draw_mesh(mesh);
    }
    unsafe {
        get_internal_gl().quad_gl.pop_model_matrix();
    }
}

// Sample the same posed bodies as the pixel atlas. Only the faces on their
// surface reach the mesh, with chunky cells and the atlas's material palette.
fn animal_mesh(species: Animal, frame: usize) -> live3d::Geo {
    let scene = match species {
        Animal::Deer { stag } => pixfolk::deer_all_round(frame, stag),
        Animal::PackDonkey => vox::nature::pack_donkey(frame),
        Animal::Donkey { young } => vox::nature::donkey(frame, young),
        Animal::Pig { young } => vox::nature::pig(frame, young),
    };
    const DENSITY: i32 = 3;
    let model = vox::shape::voxelize(&scene, DENSITY);
    let cell = 1. / DENSITY as f32;
    let origin = vec3(scene.w as f32 * -0.5, scene.d as f32 * -0.5, 0.);
    let mut geo = live3d::Geo::default();
    for z in 0..model.h {
        for y in 0..model.d {
            for x in 0..model.w {
                let value = model.get(x, y, z);
                let Some((mat, _)) = vox::Mat::of(value) else { continue };
                let shade = value - mat.idx(0);
                let [r, g, b] = pixfolk::shade((mat, Some(shade)), 1);
                let center = origin + (vec3(x as f32, y as f32, z as f32) + 0.5) * cell;
                for (normal, u, v) in [
                    (IVec3::X, Vec3::Y, Vec3::Z),
                    (IVec3::Y, Vec3::Z, Vec3::X),
                    (IVec3::Z, Vec3::X, Vec3::Y),
                ] {
                    for sign in [-1, 1] {
                        let offset = normal * sign;
                        if model.solid(x + offset.x, y + offset.y, z + offset.z) {
                            continue;
                        }
                        let n = offset.as_vec3();
                        let middle = center + n * cell * 0.5;
                        let base = geo.vertices.len() as u32;
                        for corner in [-u - v, u - v, u + v, -u + v] {
                            let mut vertex = Vertex::new2(middle + corner * cell * 0.5, Vec2::ZERO, Color::from_rgba(r, g, b, 255));
                            vertex.normal = n.extend(0.);
                            geo.vertices.push(vertex);
                        }
                        let indices = if sign > 0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                        geo.indices.extend(indices.map(|i| base + i));
                    }
                }
            }
        }
    }
    geo
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixel_animals_have_solid_all_sided_walk_poses() {
        for species in [
            Animal::Deer { stag: true },
            Animal::PackDonkey,
            Animal::Pig { young: true },
            Animal::Donkey { young: false },
        ] {
            let a = animal_mesh(species, 0);
            let b = animal_mesh(species, 2);
            assert_ne!(
                a.vertices.iter().map(|v| v.position).collect::<Vec<_>>(),
                b.vertices.iter().map(|v| v.position).collect::<Vec<_>>()
            );
            for n in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                assert!(a.vertices.iter().any(|v| v.normal.truncate() == n));
            }
        }
    }
}
