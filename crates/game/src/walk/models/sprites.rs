//! Eye-level animal sprites. The atlas is baked offline from the same models
//! used for inspection, with one column per pose and one row per bearing.
//! The half turn facing left mirrors the right, with opposite feet leading.
//!
//! One 1776 × 728 RGBA8 texture, 6.58 MiB with mipmaps. Loaded once with
//! the walk scene, with no bake jobs or animal mesh uploads during play.
//! Regeneration and checks live in `animals/bake.rs`.
use super::Animal;
use macroquad::prelude::*;
use sim::Ware;
use std::f32::consts::TAU;
use vox::nature::{GRAZE, WALK_FRAMES};

pub(super) const ATLAS: &[u8] = include_bytes!("../../../../../assets/walk-animals.png");
pub(super) const WIDTH: usize = 48;
pub(super) const HEIGHT: usize = 56;
pub(super) const FEET: Vec2 = vec2(20., 52.);
pub(super) const DIRECTIONS: usize = 24;
pub(super) const ROWS: usize = DIRECTIONS / 2 + 1;
pub(super) const COLS: usize = 7 * (WALK_FRAMES + 1) + 2;
pub const STAND: usize = GRAZE + 1;

// Keep enough pixels for the pig's snout, even on a piglet. The unit scale
// still comes from the pen or the walker, including the 0.6 young mesh size.
pub(super) fn density(animal: Animal) -> f32 {
    let pixels = match animal {
        Animal::Pig { young: false } => 6.,
        Animal::Donkey { young: true } => 4.,
        _ => 5.,
    };
    pixels / animal.size()
}

pub fn texture() -> Texture2D {
    let image =
        Image::from_file_with_format(ATLAS, Some(ImageFormat::Png)).expect("walk animal atlas");
    crate::art::mip_texture(image.width.into(), image.height.into(), &image.bytes, true)
}

pub fn stride(moving: bool, phase: f32) -> usize {
    if moving {
        crate::figures::walk_frame(true, phase)
    } else {
        STAND
    }
}

pub(super) fn column(animal: Animal, frame: usize) -> usize {
    let species = match animal {
        Animal::PackDonkey => 0,
        Animal::Donkey { young } => 1 + usize::from(young),
        Animal::Pig { young } => 3 + usize::from(young),
        Animal::Deer { stag } => 5 + usize::from(!stag),
    };
    // Every species gets four strides and a planted pose. The last two
    // columns are the grazing stag and doe.
    if let (Animal::Deer { stag }, GRAZE) = (animal, frame) {
        return COLS - 2 + usize::from(!stag);
    }
    species * (WALK_FRAMES + 1) + if frame == STAND { WALK_FRAMES } else { frame }
}

/// Work from the line of sight to this animal. Turning the camera on the
/// spot must not change its facing, even at the edge of a wide field of view.
pub struct Facing {
    at: Vec3,
    angle: f32,
    row: usize,
    mirror: bool,
}

impl Facing {
    pub fn new(eye: Vec3, at: Vec3, yaw: f32) -> Self {
        let toward = (eye - at).truncate();
        let angle = yaw - toward.to_angle();
        let turn = angle * (DIRECTIONS as f32 / TAU);
        let i = (turn.round() as i32).rem_euclid(DIRECTIONS as i32) as usize;
        Self {
            at,
            angle,
            row: i.min(DIRECTIONS - i),
            mirror: i > DIRECTIONS / 2,
        }
    }

    /// Keep the load behind the near ear through both profile views.
    /// It comes forward when the drawing turns away from the player.
    pub fn rack(&self, forward: Vec2, unit: f32, ware: Ware) -> Vec3 {
        let offset = if self.row <= DIRECTIONS / 4 {
            0.04
        } else {
            -0.04
        };
        // Project the rear strut (x = -0.75) with the unrounded bearing so
        // the load never hops between views. Keep within two animal pixels
        // of centre. The log's cut end and sword hilt already rest on the
        // left of the plank, even when the donkey's drawing is mirrored.
        let limit = 2. / density(Animal::PackDonkey);
        let left = match ware {
            Ware::Log | Ware::Sword => 0.,
            _ => limit,
        };
        let rear = (0.75 * self.angle.sin()).clamp(-limit, left);
        self.at + (forward * offset + forward.perp() * (rear * unit)).extend(0.)
    }

    fn phase(&self, frame: usize) -> usize {
        if self.mirror && frame < WALK_FRAMES {
            (frame + WALK_FRAMES / 2) % WALK_FRAMES
        } else {
            frame
        }
    }

    // Use the camera's right vector, just like the settlers. A quad turned
    // directly towards the eye would lean at the edges of the screen.
    pub fn draw(&self, tex: &Texture2D, animal: Animal, frame: usize, right: Vec3, unit: f32) {
        let frame = self.phase(frame);
        let cell = vec2(WIDTH as f32, HEIGHT as f32);
        let uv = vec2(column(animal, frame) as f32, self.row as f32);
        let right = if self.mirror { -right } else { right };
        let pixel = unit / density(animal);
        let vertex = |corner: Vec2| {
            let px = (corner * cell - FEET) * pixel;
            let pos = self.at + right * px.x - Vec3::Z * px.y;
            Vertex::new2(pos, (uv + corner) / vec2(COLS as f32, ROWS as f32), WHITE)
        };
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(Some(tex));
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(
            &[Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X].map(vertex),
            &[0, 1, 2, 0, 2, 3],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn turntable_frames_the_ink_in_narrow_and_wide_portraits() {
        use crate::walk::{models::ANIMALS, scene::Portrait};

        let atlas = Image::from_file_with_format(ATLAS, None).unwrap();
        for animal in ANIMALS {
            for width in [416, 790, 1280] {
                // All sprite planes stay parallel to the camera. Project each
                // bearing in the same plane from the outer edges of its texels.
                let cam = Portrait::animal_camera(animal, 0., (0, 0, width, 790));
                let vp =
                    Mat4::perspective_rh_gl(cam.fovy, cam.aspect.unwrap(), cam.z_near, cam.z_far)
                        * Mat4::look_at_rh(cam.position, cam.target, cam.up);
                let graze = matches!(animal, Animal::Deer { .. }).then_some(GRAZE);
                for frame in [STAND].into_iter().chain(graze) {
                    let col = column(animal, frame);
                    for y in 0..HEIGHT * ROWS {
                        for x in 0..WIDTH {
                            let i = y * atlas.width as usize + col * WIDTH + x;
                            if atlas.bytes[4 * i + 3] == 0 {
                                continue;
                            }
                            let at = vec2(x as f32, (y % HEIGHT) as f32) - FEET;
                            for edge in [at, at + Vec2::X, at + Vec2::Y, at + Vec2::ONE] {
                                let point = vec3(0., edge.x, -edge.y) / density(animal);
                                let ndc = vp.project_point3(point).truncate().abs();
                                assert!(
                                    ndc.max_element() < 0.98,
                                    "{animal:?}, pose {frame}, row {}, width {width}: {ndc}",
                                    y / HEIGHT
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn orbit_and_world_heading_cancel_and_a_mirror_swaps_the_diagonal() {
        let at = vec3(19., -8., 2.);
        let sector = TAU / DIRECTIONS as f32;
        for yaw in [-3., -0.5, 0., 1.5, 3.] {
            for i in 0..DIRECTIONS {
                for bias in [-0.49, 0., 0.49] {
                    let eye = Vec2::from_angle(yaw - (i as f32 + bias) * sector) * 13.;
                    let facing = Facing::new(at + eye.extend(4.), at, yaw);
                    assert_eq!(facing.row, i.min(DIRECTIONS - i));
                    assert_eq!(facing.mirror, i > DIRECTIONS / 2);
                    assert_eq!(facing.phase(STAND), STAND);
                    assert_eq!(facing.phase(GRAZE), GRAZE);
                    for (n, frame) in [2, 3, 0, 1].into_iter().enumerate() {
                        assert_eq!(facing.phase(n), if facing.mirror { frame } else { n });
                    }
                }
            }
        }
        assert_eq!(stride(false, 0.7), STAND);
        for frame in 0..WALK_FRAMES {
            assert_eq!(stride(true, frame as f32 / WALK_FRAMES as f32), frame);
        }
    }

    #[test]
    fn the_pack_is_behind_the_ears_when_approaching_and_in_front_when_leaving() {
        let eye = vec3(0., -13., 4.);
        let front = Facing::new(eye, Vec3::ZERO, -TAU / 4.);
        let back = Facing::new(eye, Vec3::ZERO, TAU / 4.);
        assert_eq!(front.row, 0);
        assert_eq!(back.row, DIRECTIONS / 2);
        assert!(front.rack(Vec2::Y, 1., Ware::Log).y > 0.);
        assert!(back.rack(Vec2::Y, 1., Ware::Log).y < 0.);
    }

    #[test]
    fn both_profiles_keep_the_ears_in_front_of_the_log() {
        let sector = TAU / DIRECTIONS as f32;
        for side in [-1., 1.] {
            let load_x = |step: f32| {
                let yaw = side * (TAU / 4. + step * sector);
                let facing = Facing::new(Vec3::X, Vec3::ZERO, yaw);
                facing.rack(Vec2::NEG_X, 1., Ware::Log).x
            };
            assert!(load_x(-1.) < 0.);
            assert!(load_x(0.) < 0.);
            // Cross the boundary into the first drawing facing away.
            assert!(load_x(0.49) < 0.);
            assert!(load_x(0.51) > 0.);
        }
    }

    #[test]
    fn the_load_moves_aft_without_hopping_at_bearing_changes() {
        let mut last = 0.;
        for degree in 0..=360 {
            let angle = (degree as f32).to_radians();
            let toward = Vec2::from_angle(-angle);
            let facing = Facing::new(toward.extend(4.), Vec3::ZERO, 0.);
            let at = facing.rack(-toward, 1., Ware::Water);
            let x = at.truncate().dot(toward.perp());
            assert_eq!(at.z, 0.);
            assert!((x - last).abs() < 1f32.to_radians(), "{degree}°");
            match degree {
                0 | 180 | 360 => assert!(x.abs() < 1e-5),
                30 | 90 => assert!(x < 0.),
                270 | 330 => assert!(x > 0.),
                _ => {}
            }
            last = x;
        }
    }

    #[test]
    fn every_load_keeps_a_solid_texel_over_the_plank() {
        use crate::{figures, pixfolk};
        use vox::props;

        // In model units. Even end-on the flat top extends to the bevel
        // at 0.89 - 0.063 on each side (animals::saddle).
        let texel = figures::PX_PER_WORLD / (pixfolk::MODEL_H * pixfolk::DENSITY);
        for ware in Ware::ALL {
            let image = pixfolk::render(&props::ware(ware.idx()), props::WARE_DETAIL / 2., None);
            // pack_lift seats the last visible row across the plank, so
            // the row just above it also touches the supporting plane.
            let mut rows = image
                .rgba
                .as_chunks::<4>()
                .0
                .chunks_exact(image.width)
                .rev();
            let bottom = rows.find(|r| r.iter().any(|p| p[3] >= 115)).unwrap();
            let above = rows.next().unwrap();
            for i in 0..DIRECTIONS {
                let yaw = i as f32 * TAU / DIRECTIONS as f32;
                let facing = Facing::new(Vec3::NEG_Y, Vec3::ZERO, yaw);
                let shift = facing.rack(Vec2::Y, 1., ware).x;
                let seated = (0..image.width).any(|x| {
                    let centre = shift + (x as f32 + 0.5 - image.anchor.0) * texel;
                    centre.abs() + texel * 0.5 <= 0.89 - 0.063
                        && (bottom[x][3] >= 115 || above[x][3] >= 115)
                });
                assert!(seated, "{ware:?} at bearing {i}");
            }
        }
    }
}
