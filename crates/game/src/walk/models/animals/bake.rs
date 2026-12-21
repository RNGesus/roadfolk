//! Bake the walk atlas from the repository root, then losslessly compress it.
//!
//! ```sh
//! ANIMAL_ATLAS=/tmp/herd.png cargo test --locked -p roadfolk bake_animal_atlas -- --ignored
//! python3 -I -c 'from PIL import Image; Image.open("/tmp/herd.png").save("assets/walk-animals.png", optimize=True)'
//! ```
mod features;

use super::super::{ANIMALS, sprites::*};
use super::*;
use std::f32::consts::TAU;

type Ink = u32;
const LINE: Ink = 0x321f22;
const BLACK: Ink = 0x24151b;
const DEER: [Ink; 5] = [0x6a342b, 0x914429, 0xb85d2e, 0xdb7c3b, 0xf3a04c];
const GREY: [Ink; 5] = [0x4c3a42, 0x705255, 0x92736a, 0xb49883, 0xdbc0a0];
const PINK: [Ink; 5] = [0x8c4353, 0xb85e66, 0xe1807c, 0xf29989, 0xffbaa1];
const CREAM: [Ink; 5] = [0x9d715b, 0xba896d, 0xdcaf85, 0xffdca1, 0xffedc4];
const RED: [Ink; 5] = [0x712433, 0x9e2732, 0xc13b31, 0xe65b3b, 0xff9053];

/// Project from a little above eye level. +X points at us in row zero and
/// towards screen-right a quarter turn later.
struct Pose {
    animal: Animal,
    frame: usize,
    row: usize,
    front: Vec2,
    side: Vec2,
    size: f32,
    scale: f32,
    toes: [f32; 4],
}

impl Pose {
    fn new(model: &Sculpt, animal: Animal, frame: usize, row: usize) -> Self {
        let view = match row {
            0 => Vec2::X,
            i if i == DIRECTIONS / 4 => -Vec2::Y,
            i if i == DIRECTIONS / 2 => -Vec2::X,
            _ => Vec2::from_angle(-(row as f32) * TAU / DIRECTIONS as f32),
        };
        let size = animal.size();
        let mut pose = Self {
            animal,
            frame,
            row,
            front: view,
            side: view.perp(),
            size,
            scale: size * density(animal),
            toes: [0.; 4],
        };
        pose.spread_feet(model);
        pose
    }

    // Sort the projected hoof centres, then allow a small shift to separate
    // toes in tight clusters. In end views leave the hind pair hidden.
    fn spread_feet(&mut self, model: &Sculpt) {
        if self.side.x < 0.4 {
            return;
        }
        let mut feet = [0.; 4];
        let mut count = [0.; 4];
        for (v, &part) in model.geo.vertices.iter().zip(&model.parts) {
            if let Part::Leg { front, left } = part
                && v.position.z == 0.
            {
                let i = 2 * usize::from(front) + usize::from(left);
                feet[i] += v.position.truncate().dot(self.side) / self.size;
                count[i] += 1.;
            }
        }
        let mut order = [0, 1, 2, 3];
        for i in order {
            feet[i] /= count[i];
            if !matches!(self.frame, 0 | 2) {
                let sign = if self.front.x < 0. { -1. } else { 1. };
                self.toes[i] =
                    (if i % 2 == 0 { -0.60 } else { 0.60 }) * sign * (1. - self.front.x.abs());
            }
        }
        order.sort_by(|&a, &b| (feet[a] + self.toes[a]).total_cmp(&(feet[b] + self.toes[b])));
        let gap = if self.pig() { 0.83 } else { 1.03 };
        for _ in 0..5 {
            for pair in order.windows(2) {
                let (l, r) = (pair[0], pair[1]);
                let d = (gap + feet[l] + self.toes[l] - feet[r] - self.toes[r]).max(0.) * 0.5;
                self.toes[l] -= d;
                self.toes[r] += d;
            }
        }
    }

    fn deer(&self) -> bool {
        matches!(self.animal, Animal::Deer { .. })
    }

    fn pig(&self) -> bool {
        matches!(self.animal, Animal::Pig { .. })
    }

    fn donkey(&self) -> bool {
        !self.pig() && !self.deer()
    }

    fn hair(&self) -> [Ink; 5] {
        if self.deer() {
            DEER
        } else if self.pig() {
            PINK
        } else {
            GREY
        }
    }

    fn head(&self) -> Vec3 {
        if self.deer() {
            if self.frame == GRAZE {
                vec3(2.76, 0., 1.47)
            } else {
                vec3(2.29, 0., 6.96)
            }
        } else if self.pig() {
            vec3(1.65, 0., 1.78)
        } else {
            vec3(2.22, 0., 4.88)
        }
    }

    fn project(&self, p: Vec3, part: Part) -> Vec3 {
        let mut p = p / self.size;
        // Give the head another couple of pixels for the eyes, and foals
        // the rounder skull and bigger ears of a young animal.
        let head = self.head();
        let face = matches!(
            part,
            Part::Head | Part::Muzzle | Part::Eye | Part::Nostril | Part::Ear
        );
        if face || (self.pig() && part == Part::Body && p.x >= 1.28) {
            let k = if self.pig() { 1.16 } else { 1.33 } + (1. - self.size) * 0.24;
            let stretch = vec3(1.10, k * 1.14, k);
            p = head + (p - head) * stretch;
            if self.frame == GRAZE {
                p.z += 0.50 + 0.30 * self.front.x;
            } else if matches!(self.frame, 0 | 2) {
                // A one-pixel nod on each footfall. The rack never bobs.
                p.z -= 1. / self.scale;
            }
        } else if self.pig() && part == Part::Body {
            p.z += 0.16 * (1.84 - p.z).max(0.);
            p.z += 0.21 * (1.0 - (p.x + 0.5).abs() * 0.68).max(0.) * (p.z - 1.4).max(0.);
            if p.x < -1.92 {
                p.x += 0.16 * (p.z - 1.6).abs();
            }
        } else if self.deer() {
            if part == Part::Tail {
                p.z += (-p.x - 2.35).max(0.) * 0.43;
            }
            if part == Part::Body && p.x < -2.35 {
                p.x += 0.48 * (p.z - 4.).abs();
            }
        }
        if part == Part::Ear && !self.deer() && !self.pig() {
            let tip = (p.z - 5.3).max(0.);
            p.x -= tip * if p.y < 0. { 0.32 } else { 0.04 };
        }
        let depth = p.truncate().dot(self.front);
        let mut x = p.truncate().dot(self.side);
        let mut z = p.z - 0.085 * depth;
        if let Part::Leg { front, left } = part {
            let reach = if self.pig() {
                1.3
            } else if self.deer() {
                3.65
            } else {
                2.85
            };
            let foot = (1. - p.z / reach).clamp(0., 1.);
            let step = (front == left) == (self.frame == 3);
            // A passing hoof swings clear of the road. Stagger planted feet
            // in profile, where the model's pairs would otherwise coincide.
            if matches!(self.frame, 1 | 3) && step {
                z += foot * if self.pig() { 0.22 } else { 0.48 };
            }
            let i = 2 * usize::from(front) + usize::from(left);
            x += self.toes[i] * foot.sqrt();
            z += foot * (1. / self.scale + 0.085 * (1.5 * self.front.x.abs() + 0.5 * self.side.x));
            if p.z < 0.06 {
                z = z.max(1. / self.scale);
            }
        }
        let mut screen = FEET + self.scale * vec2(x, -z);
        if part == Part::Ear {
            screen.x += p.y.signum() * self.side.x.powi(3) * if self.pig() { 1.7 } else { 1.4 };
        }
        screen.extend(depth + 0.085 * p.z)
    }

    // Markings live on the coat, not in screen space, so they turn with
    // the animal and stay still through a stride.
    fn markings(&self, ink: Ink, part: Part, p: Vec3) -> Ink {
        if part != Part::Body || p.y.abs() < 0.40 {
            return ink;
        }
        match self.animal {
            Animal::Deer { stag } => {
                if p.z < 3.49 && p.x.abs() < 1.25 {
                    return if p.z < 3.36 { CREAM[1] } else { CREAM[2] };
                }
                if !stag
                    && [(-1.9, 4.24), (-1.48, 4.56), (-1.2, 3.98), (-0.68, 4.36)]
                        .iter()
                        .any(|&(x, z)| vec2(x, z).distance_squared(vec2(p.x, p.z)) < 0.024)
                {
                    return CREAM[2];
                }
                if p.x < -1.55 && p.z > 4.7 && p.z < 4.88 {
                    return CREAM[2];
                }
            }
            Animal::Donkey { .. } | Animal::PackDonkey => {
                if p.z < 2.55 && p.x.abs() < 1.25 {
                    return CREAM[1];
                }
            }
            Animal::Pig { .. } => {
                if (p.x + 1.4).powi(2) + (p.z - 1.76).powi(2) < 0.14 {
                    return PINK[3];
                }
                if p.x > 1.2 && p.x < 1.6 && p.z < 1.62 {
                    return PINK[1];
                }
                if p.x > 1.85 && p.x < 2.32 && p.z < 1.76 {
                    return 0xdc6e70;
                }
            }
        }
        ink
    }

    // Quantise the soft light from high screen-left into coat colours.
    // The source material distinguishes hooves, ear lining, the white
    // deer tail and the gold details on the pack from their neighbours.
    fn shade(&self, part: Part, v: &Vertex) -> Ink {
        let n = v.normal.truncate();
        let normal = n.truncate();
        let light = 0.44 * normal.dot(self.front) - 0.36 * normal.dot(self.side) + 0.78 * n.z;
        let band = [0.02, 0.29, 0.58, 0.83].partition_point(|&b| b < light);
        let [r, g, b, _] = v.color;
        let p = v.position / self.size;
        let hair = self.hair();
        match part {
            Part::Leg { left, front } => {
                if r < 50 {
                    return LINE;
                }
                let near = if self.side.x > 0.15 {
                    !left
                } else {
                    front == (self.front.x > 0.)
                };
                if near {
                    hair[band.clamp(1, 3)]
                } else {
                    hair[band.saturating_sub(2).min(1)]
                }
            }
            Part::Body | Part::Head if self.deer() && r > 190 => CREAM[band],
            Part::Body if self.deer() && self.frame != GRAZE && p.z > 4.7 && n.x > 0.65 => {
                CREAM[(band + 1).min(3)]
            }
            Part::Head if self.deer() && (n.z < -0.65 || (n.z < -0.20 && p.x > 2.5)) => {
                CREAM[band.max(1)]
            }
            Part::Body if !self.pig() && n.z < -0.65 && p.x < 1.2 => CREAM[band.min(2)],
            Part::Body if self.pig() && n.z < -0.2 => PINK[band.max(1)],
            Part::Body | Part::Head => hair[band],
            Part::Muzzle if self.deer() => {
                if band > 2 {
                    0x543029
                } else {
                    BLACK
                }
            }
            Part::Muzzle if self.pig() => [0x91364c, 0xb64c5d, 0xda646a, 0xff857e, 0xffab8b][band],
            Part::Muzzle => CREAM[band],
            Part::Tail if self.deer() => {
                if r > 190 {
                    CREAM[band.max(2)]
                } else {
                    DEER[band]
                }
            }
            Part::Mane | Part::Tail => {
                if band > 2 {
                    0x513039
                } else {
                    LINE
                }
            }
            Part::Eye | Part::Nostril | Part::Antler => unreachable!("painted in the feature pass"),
            Part::Ear => {
                if self.deer() {
                    if r > 180 {
                        CREAM[band.max(2)]
                    } else {
                        hair[band.saturating_sub(1)]
                    }
                } else if self.pig() {
                    if g < 121 {
                        PINK[band.min(2)]
                    } else {
                        PINK[band.clamp(2, 4)]
                    }
                } else if r.saturating_sub(g) > 35 {
                    PINK[(band + 1).min(3)]
                } else {
                    hair[band.saturating_sub(1)]
                }
            }
            Part::Blanket => {
                if g > 110 {
                    0xe9a33b
                } else {
                    RED[band.saturating_sub(1)]
                }
            }
            Part::Tack => {
                if r > 180 && b < 90 {
                    0xffc530
                } else if p.z < 4.4 {
                    0x673223
                } else {
                    [0x482325, 0x66341f, 0x965324, 0xb97a39, 0xd89252][band]
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Hit {
    depth: f32,
    ink: Ink,
    part: Part,
}

const SS: usize = 3;
const W: usize = WIDTH * SS;
const H: usize = HEIGHT * SS;

// Rasterise the sculpt in orthographic view. At the final resolution only
// the most central covered sample supplies colour. Never blend across a rim.
fn raster(model: &Sculpt, pose: &Pose) -> Vec<Option<Hit>> {
    let mut buffer: Vec<Option<Hit>> = vec![None; W * H];
    let projected: Vec<_> = model
        .geo
        .vertices
        .iter()
        .zip(&model.parts)
        .map(|(v, &part)| pose.project(v.position, part) * vec3(SS as f32, SS as f32, 1.))
        .collect();
    for triangle in model.geo.indices.as_chunks::<3>().0 {
        let [i, j, k] = triangle.map(|index| index as usize);
        let (a, b, c) = (projected[i], projected[j], projected[k]);
        let (u, v) = (b - a, c - a);
        let area = u.truncate().perp_dot(v.truncate());
        if area.abs() < 1e-5 {
            continue;
        }
        let part = model.parts[i];
        if matches!(part, Part::Eye | Part::Nostril | Part::Antler)
            || (pose.pig() && part == Part::Tail)
            || (pose.donkey() && pose.row <= 8 && matches!(part, Part::Head | Part::Muzzle))
        {
            continue;
        }
        let ink = pose.shade(part, &model.geo.vertices[i]);
        let lo = a.min(b).min(c).floor().as_ivec3();
        let hi = a.max(b).max(c).ceil().as_ivec3();
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let t = vec2(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let s = t.perp_dot(v.truncate()) / area;
                let r = u.truncate().perp_dot(t) / area;
                if s < 0. || r < 0. || s + r > 1.00001 {
                    continue;
                }
                let depth = a.z + s * u.z + r * v.z;
                assert!((0..W as i32).contains(&x) && (0..H as i32).contains(&y));
                let p = &mut buffer[y as usize * W + x as usize];
                if p.is_none_or(|old| depth > old.depth) {
                    let pos = |index: usize| model.geo.vertices[index].position;
                    let local = (pos(i) * (1. - s - r) + pos(j) * s + pos(k) * r) / pose.size;
                    *p = Some(Hit {
                        depth,
                        ink: pose.markings(ink, part, local),
                        part,
                    });
                }
            }
        }
    }
    let mut image = vec![None; WIDTH * HEIGHT];
    for (i, pixel) in image.iter_mut().enumerate() {
        let samples = (i / WIDTH * W + i % WIDTH) * SS;
        let mut count = 0;
        for offset in [W + 1, 1, W, W + 2, 2 * W + 1, 0, 2, 2 * W, 2 * W + 2] {
            if let Some(hit) = buffer[samples + offset] {
                count += 1;
                pixel.get_or_insert(hit);
            }
        }
        if count < 4
            && !pixel.is_some_and(|p| matches!(p.part, Part::Tail | Part::Ear | Part::Tack))
        {
            *pixel = None;
        }
    }
    image
}

fn paint_cell(model: &Sculpt, pose: &Pose) -> Vec<Ink> {
    let image = raster(model, pose);
    let mut out = vec![0; WIDTH * HEIGHT];
    for i in WIDTH..out.len() - WIDTH {
        let adjacent = [i - 1, i + 1, i - WIDTH, i + WIDTH].map(|j| image[j]);
        if let Some(hit) = image[i] {
            let seam = adjacent
                .iter()
                .flatten()
                .any(|other| other.depth - hit.depth > 0.80 && hit.part != other.part);
            out[i] = if hit.part == Part::Blanket
                && adjacent[3].is_none_or(|p| p.part != Part::Blanket)
            {
                0xf6af3c
            } else if hit.part == Part::Blanket
                && adjacent[0].is_none_or(|p| p.part != Part::Blanket)
            {
                RED[0]
            } else if seam {
                LINE
            } else {
                hit.ink
            };
        } else if adjacent.iter().any(Option::is_some) {
            // Preserve a slit of air even where two one-pixel contours
            // would meet between crossing legs.
            let leg = |j| {
                matches!(
                    image[j],
                    Some(Hit {
                        part: Part::Leg { .. },
                        ..
                    })
                )
            };
            if !((leg(i - 1) && (leg(i + 1) || leg(i + 2))) || (leg(i - 2) && leg(i + 1))) {
                out[i] = LINE;
            }
        }
    }
    features::paint(&mut out, &image, pose, model);
    out
}

fn each_cell(mut visit: impl FnMut(Animal, usize, usize, &[Ink])) {
    for animal in ANIMALS {
        let grazing = matches!(animal, Animal::Deer { .. }).then_some(GRAZE);
        for frame in (0..WALK_FRAMES).chain([STAND]).chain(grazing) {
            let model = sculpt(animal, frame);
            assert_eq!(model.geo.vertices.len(), model.parts.len());
            for row in 0..ROWS {
                let pose = Pose::new(&model, animal, frame, row);
                visit(animal, frame, row, &paint_cell(&model, &pose));
            }
        }
    }
}

fn rgba(ink: Ink) -> [u8; 4] {
    let [_, r, g, b] = ink.to_be_bytes();
    [r, g, b, if ink == 0 { 0 } else { 255 }]
}

#[test]
#[ignore]
fn bake_animal_atlas() {
    let path = std::env::var("ANIMAL_ATLAS").expect("output path");
    let (width, height) = (COLS * WIDTH, ROWS * HEIGHT);
    let mut atlas = Image::gen_image_color(width as u16, height as u16, BLANK);
    each_cell(|animal, frame, row, cell| {
        let left = column(animal, frame) * WIDTH;
        for (i, &ink) in cell.iter().enumerate() {
            let x = left + i % WIDTH;
            let y = row * HEIGHT + i / WIDTH;
            // Macroquad's export_png reads bottom up.
            let dst = ((height - 1 - y) * width + x) * 4;
            atlas.bytes[dst..dst + 4].copy_from_slice(&rgba(ink));
        }
    });
    atlas.export_png(&path);
}

#[test]
fn atlas_matches_all_bearings_and_preserves_hoof_and_pack_anchors() {
    let atlas = Image::from_file_with_format(ATLAS, None).unwrap();
    let (width, height) = (COLS * WIDTH, ROWS * HEIGHT);
    assert_eq!(
        (atlas.width as usize, atlas.height as usize),
        (width, height)
    );
    assert!(width.max(height) <= 2048);
    let mut seen = [[false; COLS]; ROWS];
    each_cell(|animal, frame, row, cell| {
        let col = column(animal, frame);
        assert!(!seen[row][col]);
        seen[row][col] = true;
        for (i, &ink) in cell.iter().enumerate() {
            let (x, y) = (i % WIDTH, i / WIDTH);
            let dst = ((row * HEIGHT + y) * width + col * WIDTH + x) * 4;
            assert_eq!(
                &atlas.bytes[dst..dst + 4],
                &rgba(ink),
                "rebake {animal:?} frame {frame}, bearing {row}, pixel {x},{y}"
            );
            if ink != 0 {
                assert!((2..WIDTH - 2).contains(&x) && (2..HEIGHT - 2).contains(&y));
            }
        }
        let sole = cell.iter().rposition(|&p| p != 0).unwrap() / WIDTH;
        assert_eq!(
            sole + 1,
            FEET.y as usize,
            "{animal:?} frame {frame}, bearing {row}"
        );
        // Each visible eye has exactly one glint. Both are visible in
        // the front two bearings, one in profile, neither from the rear.
        let glints = cell
            .iter()
            .filter(|&&p| matches!(p, 0xffeac3 | 0xfff0d7))
            .count();
        assert_eq!(
            glints,
            match row {
                0 | 1 => 2,
                2..=9 => 1,
                _ => 0,
            },
            "{animal:?} frame {frame}, bearing {row}"
        );
        if animal == Animal::PackDonkey {
            let y = (FEET.y - DONKEY_LOAD_Z * density(animal)).floor() as usize;
            let middle = y * WIDTH + FEET.x as usize;
            assert!(cell[middle - 1..=middle + 1].iter().all(|&p| p != 0));
        }
    });
    assert!(seen.into_iter().flatten().all(|b| b));
}

#[test]
fn profiles_have_distinct_strides_and_air_between_the_legs() {
    for animal in ANIMALS {
        let mut frames = std::collections::HashSet::new();
        for frame in (0..WALK_FRAMES).chain([STAND]) {
            let model = sculpt(animal, frame);
            let pose = Pose::new(&model, animal, frame, DIRECTIONS / 4);
            let cell = paint_cell(&model, &pose);
            let floor = FEET.y as usize;
            let leg_rows = &cell.as_chunks::<WIDTH>().0[floor - 6..floor];
            assert!(
                leg_rows.iter().any(|row| row
                    .windows(2)
                    .filter(|w| w[0] == 0 && w[1] != 0)
                    .count()
                    >= 4),
                "{animal:?}, profile frame {frame}"
            );
            assert!(frames.insert(cell));
        }
    }
}
