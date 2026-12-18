//! The shared windmill: a square stone storey with steps under a tiled porch, a
//! half-timbered upper storey, and a hipped pantile roof. On the front wall the
//! modeled bearing carries the turning sails; the rear door opens onto the yard.
mod rotor;

use super::kit::{self, DOOR_H, DOOR_W, Frame, Hole, WALL};
use super::{Geo, Mat, Model, Rng};
use macroquad::prelude::*;
pub(crate) use rotor::{rotor, sailcloth};

/// The stone storey's walls, the belt course on top of it, and the timber storey above.
const STONE: f32 = 5.9;
const STONE_TOP: f32 = 10.2;
const BELT_TOP: f32 = 11.05;
const TIMBER: f32 = 5.7;
const EAVE: f32 = 18.8;
/// Wall radii and heights for the map light falling through the recessed windows.
pub(crate) const WALL_ENVELOPE: Vec4 = Vec4::new(STONE, TIMBER, BELT_TOP, EAVE);
/// How far the hood over the front door reaches out from the wall.
const PORCH: f32 = 0.8;
/// Where the sails turn (their axle along +x), far enough out to clear the eaves.
pub const HUB: Vec3 = Vec3::new(7.4, 0.0, 17.0);
const FRONT_DOOR_U: f32 = 2.9;
const FRONT_STEP_COUNT: usize = 3;
const FRONT_STEP_RUN: f32 = 0.66;
/// Center of the bottom tread, where the map path reaches the mill.
pub const FRONT_TREAD: Vec2 = Vec2::new(
    STONE + FRONT_STEP_COUNT as f32 * FRONT_STEP_RUN,
    FRONT_DOOR_U + DOOR_W * 0.5 - STONE,
);

pub fn rotor_transform(angle: f32) -> Mat4 {
    Mat4::from_translation(HUB) * Mat4::from_rotation_x(angle)
}

pub fn model() -> Model {
    let mut g = Geo::default();
    let mut rng = Rng::new(0x3111);
    let walls = |h: f32| {
        [
            Frame::new(vec3(h, -h, 0.0), Vec3::Y, Vec3::X),
            Frame::new(vec3(h, h, 0.0), -Vec3::X, Vec3::Y),
            Frame::new(vec3(-h, h, 0.0), -Vec3::Y, -Vec3::X),
            Frame::new(vec3(-h, -h, 0.0), Vec3::X, -Vec3::Y),
        ]
    };
    let len = STONE * 2.0;
    let mid = len * 0.5;

    // The stone storey. Front (+x): the door up three steps, a small window beside it. The
    // others: a small window high up, and at the rear (-y) a door at the ground.
    let (door_u, door_z) = (FRONT_DOOR_U, 1.5);
    let door = Hole {
        u: (door_u, door_u + DOOR_W),
        z: (door_z, door_z + DOOR_H),
    };
    let small = |u0: f32| Hole {
        u: (u0, u0 + 1.7),
        z: (5.6, 7.9),
    };
    let rear_door = Hole {
        u: (mid - DOOR_W * 0.5, mid + DOOR_W * 0.5),
        z: (0.45, 0.45 + DOOR_H),
    };
    let stone = walls(STONE);
    let stone_holes = [
        vec![door, small(7.6)],
        vec![small(mid - 0.85)],
        vec![small(mid - 0.85)],
        vec![rear_door, small(mid + 2.2)],
    ];
    for (f, holes) in stone.iter().zip(&stone_holes) {
        kit::masonry(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE_TOP),
            holes,
            Mat::Limestone,
        );
        kit::quoins(
            &mut g,
            &mut rng,
            f,
            len,
            (0.0, STONE_TOP),
            holes,
            Mat::Limestone,
        );
        // A plinth course standing proud at the foot, broken by a door at the ground.
        let mut from = -0.3;
        for h in holes.iter().filter(|h| h.z.0 < 1.0) {
            f.boxed(
                &mut g,
                Mat::Limestone,
                kit::jitter(&mut rng, 0.05),
                (from, h.u.0),
                (0.0, 1.0),
                (-WALL, 0.3),
                kit::BEVEL,
            );
            from = h.u.1;
        }
        f.boxed(
            &mut g,
            Mat::Limestone,
            kit::jitter(&mut rng, 0.05),
            (from, len + 0.3),
            (0.0, 1.0),
            (-WALL, 0.3),
            kit::BEVEL,
        );
        for h in holes.iter().filter(|h| h.u.1 - h.u.0 < 2.0) {
            kit::casement(&mut g, f, h.u.0, h.z.0, h.u.1 - h.u.0, h.z.1 - h.z.0);
        }
        // The belt: a stone string course and the oak sill of the timber storey on it.
        f.boxed(
            &mut g,
            Mat::Limestone,
            0.95,
            (-0.35, len + 0.35),
            (STONE_TOP, STONE_TOP + 0.4),
            (-WALL, 0.35),
            kit::BEVEL,
        );
    }
    kit::door(&mut g, &mut rng, &stone[0], door_u, door_z, DOOR_W, DOOR_H);
    kit::steps(
        &mut g,
        &mut rng,
        &stone[0],
        door_u - 0.5,
        door_u + DOOR_W + 0.5,
        FRONT_STEP_COUNT,
        door_z / FRONT_STEP_COUNT as f32,
        FRONT_STEP_RUN,
    );
    // The hood over the door, as in the painting: shallow, as the sails sweep just in front of
    // it (`nothing_stands_where_the_sails_turn`).
    let porch = stone[0].at(door_u + DOOR_W * 0.5, door_z + DOOR_H + 1.5, 0.0);
    kit::lean_to(
        &mut g,
        &mut rng,
        Mat::Tile,
        porch,
        Vec3::Y,
        DOOR_W * 0.5 + 0.8,
        Vec3::X,
        0.62,
        PORCH,
    );
    kit::door(
        &mut g,
        &mut rng,
        &stone[3],
        rear_door.u.0,
        rear_door.z.0,
        DOOR_W,
        DOOR_H,
    );
    kit::steps(
        &mut g,
        &mut rng,
        &stone[3],
        rear_door.u.0 - 0.3,
        rear_door.u.1 + 0.3,
        1,
        0.45,
        0.8,
    );

    // The timber storey: plaster between oak posts, braces and plates, a window each side. On
    // the front the window keeps clear of the axle.
    let timber = walls(TIMBER);
    let tlen = TIMBER * 2.0;
    let window = |u0: f32| Hole {
        u: (u0, u0 + 2.2),
        z: (12.6, 15.6),
    };
    let timber_holes = [
        window(7.9),
        window(tlen * 0.5 - 1.1),
        window(tlen * 0.5 - 1.1),
        window(tlen * 0.5 - 1.1),
    ];
    for (i, (f, hole)) in timber.iter().zip(timber_holes).enumerate() {
        let holes = [hole];
        f.boxed(
            &mut g,
            Mat::Oak,
            kit::jitter(&mut rng, 0.05),
            (-0.3, tlen + 0.3),
            (STONE_TOP + 0.4, BELT_TOP),
            (-WALL, 0.42),
            kit::BEVEL,
        );
        kit::plaster_with_light_samples(&mut g, &mut rng, f, tlen, (BELT_TOP, EAVE), &holes, 1.0);
        kit::half_timber(&mut g, &mut rng, f, tlen, (BELT_TOP, EAVE), &holes);
        let (w, h) = (hole.u.1 - hole.u.0, hole.z.1 - hole.z.0);
        if i == 0 {
            kit::casement(&mut g, f, hole.u.0, hole.z.0, w, h);
        } else {
            kit::window(&mut g, &mut rng, f, hole.u.0, hole.z.0, w, h);
        }
    }
    // The bearing the axle turns in: an oak block on the front wall, its collar (part of the
    // rotor) reaching into it.
    kit::cuboid(
        &mut g,
        Mat::Oak,
        0.9,
        vec3(TIMBER - 0.1, -1.6, HUB.z - 1.7),
        Vec3::X * 0.6,
        Vec3::Y * 3.2,
        Vec3::Z * 3.4,
        kit::BEVEL,
    );
    kit::lathe(
        &mut g,
        Mat::DarkWood,
        0.9,
        vec3(TIMBER + 0.45, 0.0, HUB.z),
        Vec3::X,
        &[(0.0, 0.0), (1.35, 0.0), (1.35, 0.3), (0.0, 0.3)],
        16,
    );

    // The roof, steep, overhanging as far as the sails allow, the chimney at its point.
    let apex = kit::hip_roof(
        &mut g,
        &mut rng,
        Mat::Tile,
        Vec2::ZERO,
        TIMBER + 0.9,
        EAVE,
        0.76,
    );
    kit::chimney(
        &mut g,
        &mut rng,
        Vec2::ZERO,
        apex.z - 1.6,
        apex.z + 2.6,
        1.8,
        Mat::Limestone,
    );

    // Grain in, flour out: a barrel and a crate by the right-hand wall, sacks by the back door.
    kit::barrel(
        &mut g,
        &mut rng,
        vec3(-1.8, 7.2, 0.0),
        0.85,
        2.2,
        Mat::Plank,
    );
    kit::crate_box(&mut g, &mut rng, vec3(2.6, 7.1, 0.0), Vec3::X, 1.7);
    kit::sack(&mut g, &mut rng, vec3(-3.6, -7.0, 0.0), 0.9, 1.8);
    kit::sack(&mut g, &mut rng, vec3(-5.2, -6.8, 0.0), 0.85, 1.7);

    Model {
        geo: g,
        emitters: vec![],
        spin: None,
        lamp: None,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing but the bearing may stand in the disc the sails sweep: they turn from `HUB.x`
    /// out, 11.2 long. A porch roof that reached into it had the blades cut through it.
    #[test]
    fn nothing_stands_where_the_sails_turn() {
        let m = model();
        let hit = m.geo.vertices.iter().map(|v| v.position).find(|p| {
            let r = vec2(p.y - HUB.y, p.z - HUB.z).length();
            p.x > HUB.x - 0.15 && r < 11.6
        });
        assert!(
            hit.is_none(),
            "{hit:?} is in the sails' sweep (from x {})",
            HUB.x
        );
    }

    #[test]
    fn the_roof_clears_the_sails() {
        // The sails turn in the plane of the hub, just in front of it.
        let m = model();
        let eave = m
            .geo
            .vertices
            .iter()
            .filter(|v| v.position.z > EAVE - 1.0)
            .map(|v| v.position.x)
            .fold(f32::MIN, f32::max);
        assert!(
            eave < HUB.x - 0.1,
            "roof reaches x {eave}, the sails turn at {}",
            HUB.x
        );
    }
}
