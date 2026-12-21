//! Nature meshes, the animal sculpts and their eye-level sprites.
use super::{gpu::MeshBuffer, occlusion};
use crate::live3d;
use animals::animal_mesh;
use std::collections::HashMap;

mod animals;
pub(super) mod sprites;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Animal {
    Deer { stag: bool },
    PackDonkey,
    Donkey { young: bool },
    Pig { young: bool },
}

impl Animal {
    fn size(self) -> f32 {
        match self {
            Self::Pig { young: true } | Self::Donkey { young: true } => 0.6,
            _ => 1.,
        }
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Kind {
    Tree {
        pine: bool,
        variant: usize,
        young: bool,
    },
    Stones {
        shape: usize,
        size: usize,
    },
    Soil,
    Grain(usize),
    // The standalone model inspector uses the source sculpt. Ordinary walk
    // and pen views draw the offline sprites without uploading these meshes.
    #[cfg_attr(not(test), allow(dead_code))]
    Animal(Animal, usize),
}

impl Kind {
    // Both passing frames use the planted pose, including when standing still.
    fn cache_key(self) -> Self {
        match self {
            Self::Animal(species, 3) => Self::Animal(species, 1),
            _ => self,
        }
    }
}

struct Model {
    mesh: Option<MeshBuffer>,
    /// The ink round its parts (see `occlusion::hull`).
    ink: Option<MeshBuffer>,
}

#[derive(Default)]
pub struct Models(HashMap<Kind, Model>);

impl Models {
    pub fn mesh(&mut self, kind: Kind) -> Option<&MeshBuffer> {
        self.get(kind.cache_key()).mesh.as_ref()
    }

    /// Only requested after the corresponding model has been drawn (and cached).
    pub fn ink(&self, kind: Kind) -> Option<&MeshBuffer> {
        self.0[&kind.cache_key()].ink.as_ref()
    }

    fn get(&mut self, kind: Kind) -> &Model {
        // Trees and stones keep how much sky each vertex sees in its alpha (see `occlusion`),
        // which the scene's material reads while it draws these models.
        self.0.entry(kind).or_insert_with(|| {
            // Stone heaps stand turned as on the map (`MODEL_YAW`), so their crags' shadows are
            // traced from the sun; trees turn every which way, so from the sun round about.
            // Stones are inked round every crag and chip, trees round their trunks and roots
            // (their leaf cubes are inked on their faces).
            let (mut geo, suns, ink) = match kind {
                Kind::Tree {
                    pine,
                    variant,
                    young,
                } => {
                    let geo = live3d::nature::walk_tree(pine, variant, young).geo;
                    let ink = occlusion::hull(&geo, 0.0, 1.0, |v| v.normal.w == 1.0);
                    (geo, Some(occlusion::suns_round(8)), Some(ink))
                }
                Kind::Stones { shape, size } => {
                    let geo = live3d::nature::stone_heap(shape, size).geo;
                    let ink = occlusion::hull(&geo, 1.0, 1.0, |_| true);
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
            let upload = |g: &live3d::Geo| (!g.indices.is_empty()).then(|| MeshBuffer::from_geo(g));
            Model {
                mesh: upload(&geo),
                ink: ink.as_ref().and_then(upload),
            }
        })
    }
}

#[cfg(test)]
const ANIMALS: [Animal; 7] = [
    Animal::Deer { stag: true },
    Animal::Deer { stag: false },
    Animal::PackDonkey,
    Animal::Donkey { young: false },
    Animal::Donkey { young: true },
    Animal::Pig { young: false },
    Animal::Pig { young: true },
];

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::*;
    use std::{collections::HashSet, mem::size_of_val};
    use vox::nature::{DONKEY_LOAD_Z, GRAZE, WALK_FRAMES};

    #[test]
    fn all_walk_animals_are_solid_grounded_and_fit_the_mesh_cache() {
        let mut keys = HashSet::new();
        let (mut vertices, mut triangles, mut bytes) = (0, 0, 0);
        for animal in ANIMALS {
            let count = WALK_FRAMES + usize::from(matches!(animal, Animal::Deer { .. }));
            for frame in 0..count {
                let mesh = animal_mesh(animal, frame);
                assert!(mesh.vertices.iter().all(|v| v.position.is_finite()
                    && v.position.z >= 0.
                    && v.normal.is_finite()
                    && v.normal.truncate().is_normalized()));
                let (lo, hi) = mesh.bounds();
                assert_eq!(lo.z, 0.);
                assert!(lo.x >= -3.4 && hi.x <= 4.9 && lo.y >= -1.9 && hi.y <= 1.9 && hi.z < 10.);
                for n in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                    assert!(
                        mesh.vertices
                            .iter()
                            .any(|v| v.normal.truncate().dot(n) > 0.88)
                    );
                }
                let (faces, rest) = mesh.indices.as_chunks::<3>();
                assert!(rest.is_empty());
                for face in faces {
                    let [a, b, c] = face.map(|i| mesh.vertices[i as usize].position);
                    assert!((b - a).cross(c - a).length_squared() > 1e-12);
                }
                if keys.insert(Kind::Animal(animal, frame).cache_key()) {
                    vertices += mesh.vertices.len();
                    triangles += mesh.indices.len() / 3;
                    bytes += size_of_val(mesh.vertices.as_slice())
                        + size_of_val(mesh.indices.as_slice());
                }
            }
        }
        eprintln!(
            "{} walk poses, {vertices} vertices, {triangles} triangles, {bytes} bytes",
            keys.len()
        );
        // Previously 30 separately uploaded poses took 3,595,360 bytes.
        assert_eq!(keys.len(), 23);
        assert!(bytes < 2 * 1024 * 1024);
    }

    #[test]
    fn hooves_keep_the_diagonal_stride_and_idle_is_the_passing_pose() {
        let idle = crate::figures::walk_frame(false, 0.);
        for animal in ANIMALS {
            let reach = match animal {
                Animal::Pig { young: true } => 0.27,
                Animal::Pig { young: false } => 0.45,
                Animal::Deer { .. } => 0.9,
                Animal::Donkey { young: true } => 0.48,
                _ => 0.8,
            };
            let rest = animal_mesh(animal, idle);
            let span = |g: &live3d::Geo, s: f32| {
                g.vertices
                    .iter()
                    .map(|v| v.position)
                    .filter(|p| p.z == 0. && p.y * s > 0.)
                    .fold(vec2(f32::INFINITY, f32::NEG_INFINITY), |r, p| {
                        vec2(r.x.min(p.x), r.y.max(p.x))
                    })
            };
            for (frame, phase) in [1., 0., -1., 0.].into_iter().enumerate() {
                let pose = animal_mesh(animal, frame);
                if phase == 0. {
                    assert!(
                        pose.vertices
                            .iter()
                            .map(|v| v.position)
                            .eq(rest.vertices.iter().map(|v| v.position))
                    );
                }
                for s in [-1., 1.] {
                    let feet = span(&rest, s);
                    assert!(feet.x < 0. && feet.y > 0.);
                    let shift = span(&pose, s) - feet;
                    assert!(shift.abs_diff_eq(vec2(-1., 1.) * s * reach * phase, 1e-5));
                }
            }
        }
    }

    #[test]
    fn the_young_are_scaled_from_the_hooves() {
        for frame in 0..WALK_FRAMES {
            for pair in [
                [false, true].map(|young| Animal::Pig { young }),
                [false, true].map(|young| Animal::Donkey { young }),
            ] {
                let [adult, young] = pair.map(|a| animal_mesh(a, frame));
                assert_eq!(adult.indices, young.indices);
                assert!(
                    adult
                        .vertices
                        .iter()
                        .zip(&young.vertices)
                        .all(|(a, b)| b.position == a.position * 0.6)
                );
            }
        }
    }

    #[test]
    fn the_pack_has_a_level_platform_centered_under_the_ware() {
        for frame in 0..WALK_FRAMES {
            let pack = animal_mesh(Animal::PackDonkey, frame);
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    assert!(pack.vertices.iter().any(|v| v.normal.truncate() == Vec3::Z
                        && v.position.z == DONKEY_LOAD_Z
                        && v.position.x * x > 0.8
                        && v.position.y * y > 0.7));
                }
            }
        }
    }

    #[test]
    fn grazing_lowers_the_nose_to_the_grass_but_keeps_the_hooves_planted() {
        for stag in [false, true] {
            let deer = Animal::Deer { stag };
            let up = animal_mesh(deer, 1);
            let down = animal_mesh(deer, GRAZE);
            let feet = |g: &live3d::Geo| {
                g.vertices
                    .iter()
                    .map(|v| v.position)
                    .filter(|p| p.z == 0.)
                    .collect::<Vec<_>>()
            };
            assert_eq!(feet(&up), feet(&down));
            assert!(up.bounds().1.z > if stag { 9. } else { 8. });
            assert!(down.bounds().1.z < 5.4);
            assert!(
                down.vertices
                    .iter()
                    .any(|v| v.position.x > 3.1 && v.position.z < 0.20)
            );
        }
    }
}
