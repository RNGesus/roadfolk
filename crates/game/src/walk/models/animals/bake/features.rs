//! Hand-inked details painted over the projected sculpt at final resolution.
use super::*;

fn at(x: i32, y: i32) -> usize {
    assert!((0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y));
    y as usize * WIDTH + x as usize
}

pub(super) fn paint(out: &mut [Ink], image: &[Option<Hit>], pose: &Pose, model: &Sculpt) {
    if matches!(pose.animal, Animal::Deer { stag: true }) {
        antlers(out, pose);
    }
    if pose.donkey() && pose.row <= 8 {
        donkey_face(out, pose);
        return;
    }
    muzzle(out, image, pose);
    eyes(out, image, pose, model);
    if pose.pig() && pose.row >= 2 {
        curl(out, pose);
    }
}

fn muzzle(out: &mut [Ink], image: &[Option<Hit>], pose: &Pose) {
    let mut stamp = |x, y, color| out[at(x, y)] = color;
    let row = pose.row;
    let graze = pose.frame == GRAZE;
    let mut left = WIDTH as i32;
    let mut right = 0;
    let mut top = HEIGHT as i32;
    let mut bottom = 0;
    for (i, p) in image.iter().enumerate() {
        if p.is_some_and(|p| p.part == Part::Muzzle) {
            let (x, y) = ((i % WIDTH) as i32, (i / WIDTH) as i32);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
    }
    if right > left {
        if pose.deer() {
            for y in top..=bottom {
                for x in left..=right {
                    let p = at(x, y);
                    if image[p].is_some_and(|p| p.part == Part::Muzzle) {
                        let ink = if !graze && y == bottom && y > top + 1 {
                            CREAM[2]
                        } else if x == left && row <= 2 {
                            CREAM[1]
                        } else if y == top && x == left + 1 {
                            0x925c45
                        } else {
                            BLACK
                        };
                        stamp(x, y, ink);
                    }
                }
            }
        } else if pose.pig() {
            let mx = if row < 3 {
                (left + right + 1) / 2
            } else {
                right - 1
            };
            let y = bottom - 2;
            let rows = if row <= 2 {
                [
                    "  qqqqq  ",
                    " qssSSsq ",
                    ".srrrrrs.",
                    ".r!rrr!r.",
                    ".r!rrr!r.",
                    " .rrrrr. ",
                    "  .....  ",
                ]
            } else if row <= 4 {
                [
                    "  qqqq  ", " qsSSsq ", "qsrrrrr.", ".r!rr!r.", ".r!rr!r.", " .rrrr. ",
                    "  ....  ",
                ]
            } else {
                [
                    "  qq  ", " qsSs.", "qsrrr.", ".rr!r.", ".rr!r.", " .rrr.", "  ... ",
                ]
            };
            for (dy, line) in rows.iter().enumerate() {
                for (dx, c) in line.bytes().enumerate() {
                    let ink = match c {
                        b'S' => PINK[4],
                        b's' => PINK[3],
                        b'r' => 0xf18a87,
                        b'!' => 0x5d2739,
                        b'q' => 0xc14d5b,
                        b'.' => 0x75313b,
                        _ => continue,
                    };
                    stamp(
                        mx - line.len() as i32 / 2 + dx as i32,
                        y - 3 + dy as i32,
                        ink,
                    );
                }
            }
        } else {
            // On a rear three-quarter donkey only a sliver of muzzle
            // remains visible past the cheek.
            for x in left..=right {
                for j in top..=bottom {
                    if image[at(x, j)].is_some_and(|p| p.part == Part::Muzzle) {
                        let fill = if j == bottom {
                            1
                        } else if j == bottom - 1 || x == right {
                            2
                        } else if j == top || (j == top + 1 && x < left + 4) {
                            4
                        } else {
                            3
                        };
                        stamp(x, j, CREAM[fill]);
                    }
                }
            }
        }
    }
}

// Projecting eye geometry by itself leaves a muddy dot or breaks it into
// the outline at oblique angles. Keep a glint inside each visible pupil.
fn eyes(out: &mut [Ink], image: &[Option<Hit>], pose: &Pose, model: &Sculpt) {
    let hair = pose.hair();
    let mut stamp = |x, y, color| out[at(x, y)] = color;
    let row = pose.row;
    let graze = pose.frame == GRAZE;
    // Project the centre of each eye, then pull the pupil in off the contour.
    for side in [-1., 1.] {
        if row >= 10 || (side > 0. && row > 1) {
            continue;
        }
        let mut sum = Vec3::ZERO;
        let mut count = 0.;
        for (v, &part) in model.geo.vertices.iter().zip(&model.parts) {
            if part == Part::Eye && v.position.y * side > 0. {
                sum += v.position;
                count += 1.;
            }
        }
        let p = pose.project(sum / count, Part::Eye);
        let x =
            (p.x - side * 1.16 * pose.front.x - pose.side.x * if pose.pig() { 1.22 } else { 0.28 })
                .round() as i32
                - 1;
        let y = (p.y - if graze { 0.8 } else { 1.2 }).round() as i32 - 1;
        let visible = |x, y| {
            image[at(x, y)].is_some_and(|h| {
                matches!(h.part, Part::Head | Part::Body) && (h.depth - p.z).abs() < 0.8
            })
        };
        if !visible(x, y) && !visible(x + 1, y) {
            continue;
        }
        for dx in -1..=2 {
            for dy in -1..=2 {
                let (i, j) = (x + dx, y + dy);
                if visible(i, j) {
                    let ink = match (dx, dy) {
                        (0, -1) | (1, -1) => {
                            if pose.pig() {
                                PINK[4]
                            } else {
                                hair[2]
                            }
                        }
                        (0 | 1, 2) if !pose.pig() => CREAM[2],
                        (0 | 1, 2) => PINK[2],
                        _ => hair[3],
                    };
                    stamp(i, j, ink);
                }
            }
        }
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)] {
            if dy == 2 && pose.pig() {
                continue;
            }
            stamp(
                x + dx,
                y + dy,
                if dx + dy == 0 {
                    0xffeac3
                } else if dy == 2 {
                    0x45231b
                } else {
                    BLACK
                },
            );
        }
    }
}

fn curl(out: &mut [Ink], pose: &Pose) {
    let p = pose.project(vec3(-2.04, 0., 1.98) * pose.size, Part::Tail);
    let x = (p.x - pose.side.x * 3.85).round().max(4.) as i32;
    let y = p.y.round() as i32 - 1;
    for (dy, line) in [
        ".###..", "#rrr#.", "#r..r#", "#r.#r#", ".#rr#.", "..#rrr", "...###",
    ]
    .iter()
    .enumerate()
    {
        for (dx, c) in line.bytes().enumerate() {
            let ink = match c {
                b'#' => 0x6d2d42,
                b'r' => 0xffa791,
                _ => continue,
            };
            out[at(x + dx as i32 - 2, y + dy as i32 - 5)] = ink;
        }
    }
}

// A fork needs at least one air pixel between its tines. Stroke the beams
// at sprite scale, narrowing to a single sunlit pixel at each end.
fn antlers(out: &mut [Ink], pose: &Pose) {
    let center = pose.project(pose.head() * pose.size, Part::Head).truncate();
    let mut beams = Vec::new();
    for side in [1., -1.] {
        if pose.row == DIRECTIONS / 4 && side > 0. {
            continue;
        }
        let graze = pose.frame == GRAZE;
        let across = side * pose.front.x;
        let sweep = pose.side.x;
        let joint = |x: f32, width: f32, height: f32| {
            let point = if graze {
                vec2(
                    (height * 0.55 + x * 0.76) * sweep + width * across,
                    -height * 0.76 + x * 0.55,
                )
            } else {
                let horiz = if across > 0. {
                    width * across.sqrt() + x * sweep * 0.24
                } else {
                    x * sweep + width * across
                };
                vec2(horiz, -height - side * 0.35 * sweep)
            };
            let pos = (center + point).round().as_ivec2();
            pos.clamp(ivec2(2, 2), ivec2(WIDTH as i32 - 3, HEIGHT as i32 - 3))
        };
        let root = joint(-0.2, 2., 3.);
        let first = joint(0., 3.5, 6.);
        let second = joint(-2.8, 6.8, 8.5);
        let tip = joint(-6., 10., 10.8);
        let tint = if across > 0. && sweep > 0.4 {
            0x784226
        } else {
            0xae6d37
        };
        for (a, b, ink) in [
            (root, first, 0x784226),
            (first, second, tint),
            (second, tip, tint),
            (tip, joint(-7., 11., 13.), 0xdb9252),
            (first, joint(3.7, 2.4, 9.3), tint),
            (second, joint(-1., 5.1, 12.), 0xbf793d),
        ] {
            let length = (b - a).abs().max_element().max(1);
            let mut last = a;
            for i in 0..=length {
                let p = a
                    .as_vec2()
                    .lerp(b.as_vec2(), i as f32 / length as f32)
                    .round()
                    .as_ivec2();
                if p.x != last.x && p.y != last.y {
                    beams.push((last.y as usize * WIDTH + p.x as usize, 0x7d4425));
                }
                beams.push((
                    p.y as usize * WIDTH + p.x as usize,
                    if i == length && p.y < root.y - 4 {
                        0xedad63
                    } else {
                        ink
                    },
                ));
                last = p;
            }
        }
    }
    for &(i, _) in &beams {
        for j in [i - 1, i + 1, i - WIDTH, i + WIDTH] {
            out[j] = LINE;
        }
    }
    for (i, ink) in beams {
        out[i] = ink;
    }
}

// Inked cels for the donkey's long, pale muzzle. The foal keeps the same
// eyes and forelock on a rounder head. The ears and neck are still posed
// by the sculpt. Each pattern is pinned at the head joint.
fn donkey_face(out: &mut [Ink], pose: &Pose) {
    let (left, top, rows): (i32, i32, &[&str]) = match pose.row {
        0 => (
            6,
            6,
            &[
                "   #####",
                "  #cmmmd##",
                " #ddcmcddb#",
                "#cdeedcdecb#",
                "#de*xde*xed#",
                "#cdxxccxxdc#",
                "#bcdeccedcb#",
                " #bc23332c#",
                " #23444432#",
                " #3x3333x2#",
                " #22222221#",
                "  #100001#",
                "   ######",
            ],
        ),
        1 => (
            6,
            6,
            &[
                "    #####",
                "  ##dmmmc#",
                " #ddedmccb#",
                " #cdeedcded#",
                " #cde*xde*x#",
                " #bcdxxccxx#",
                " #bccddccdd#",
                "  #abc23332#",
                "   #23444432#",
                "   #23x333x2#",
                "   #12222221#",
                "    #110001#",
                "     ######",
            ],
        ),
        2 | 3 => (
            5,
            6,
            &[
                "    #####",
                "  ##cmmmc#",
                " #cdddmccb#",
                "#bcddeeddcb#",
                "#bcdde*xdcd#",
                "#bbccdxxdcc2#",
                " #bcceddc2443#",
                " #abcccc344432#",
                "  #abbb23133x2#",
                "   #aa023x3321#",
                "    ###102221#",
                "       #1001#",
                "        ####",
            ],
        ),
        4..=6 => (
            5,
            6,
            &[
                "   #####",
                "  #cmmdc#",
                " #cdddcdcb#",
                " #ddeeeddcb#",
                " bcde*xedccb#",
                " bccdxxdccc23#",
                " abccdeccb3443#",
                "  abccccb2344x#",
                "   #abbb032332#",
                "    ####10222#",
                "        #101#",
                "         ###",
            ],
        ),
        _ => (
            5,
            6,
            &[
                "    ####",
                "   #mmcc#",
                "  #bccddcb#",
                "  #ccdddec#",
                "  #bccde*xd#",
                "  #bcccdxxc2#",
                "  #bbccdcb343#",
                "   #abbcb234x#",
                "    #aab02332#",
                "     ###1021#",
                "        ####",
            ],
        ),
    };
    let p = pose
        .project(pose.head() * pose.size, Part::Head)
        .round()
        .as_ivec3();
    for (dy, line) in rows.iter().enumerate() {
        for (dx, c) in line.bytes().enumerate() {
            let ink = match c {
                b' ' => continue,
                b'a'..=b'e' => GREY[(c - b'a') as usize],
                b'0'..=b'4' => CREAM[(c - b'0') as usize],
                b'#' => LINE,
                b'm' => 0x452a29,
                b'*' => 0xfff0d7,
                b'x' => BLACK,
                _ => unreachable!(),
            };
            let x = (p.x - left) as usize + dx;
            let y = (p.y - top) as usize + dy;
            out[y * WIDTH + x] = ink;
        }
    }
}
