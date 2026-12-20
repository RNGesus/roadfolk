//! `--walk-lineup DIR [--kinds …]`: each live building as the walk draws it, from four sides,
//! one PNG per kind. The map shows only the front two walls; walking round a building shows
//! the rest, so this is where its back and sides are checked.
use super::models::Animal;
use super::scene::{Portrait, Scene};
use crate::Game;
use macroquad::prelude::*;
use sim::BuildingKind;

/// Where the four views look from, round the model (model space: +x is the front-left wall
/// on the map, +y the front-right), and what to call them.
const VIEWS: [(f32, &str); 4] = [
    (45., "front, as the map sees it"),
    (135., "right side (+y) and back"),
    (225., "back"),
    (315., "left side (+x) and rear"),
];

/// Keep angle zero, rotation direction and frame naming identical for every subject.
fn turntable(dir: &str, name: &str, count: u32, mut draw: impl FnMut(f32)) {
    for frame in 0..count {
        clear_background(Color::from_rgba(204, 219, 212, 255));
        draw((VIEWS[0].0 + 360. * frame as f32 / count as f32).to_radians());
        set_default_camera();
        capture_view(&format!("{dir}/{name}-{count:03}-{frame:03}.png"));
    }
}

/// The same poses the walk uses, without fences, tall grass or a pack load in the way.
pub fn animal_turntables(game: &Game, dir: &str, count: u32, sculpts: bool) {
    let mut scene = Scene::new(&game.world, &game.regions);
    let stand = crate::figures::walk_frame(false, 0.);
    let stag = Animal::Deer { stag: true };
    let doe = Animal::Deer { stag: false };
    for (name, animal, pose) in [
        ("stag", stag, stand),
        ("doe", doe, stand),
        ("grazingstag", stag, vox::nature::GRAZE),
        ("grazingdoe", doe, vox::nature::GRAZE),
        ("packdonkey", Animal::PackDonkey, stand),
        ("donkey", Animal::Donkey { young: false }, stand),
        ("foal", Animal::Donkey { young: true }, stand),
        ("pig", Animal::Pig { young: false }, stand),
        ("piglet", Animal::Pig { young: true }, stand),
    ] {
        turntable(dir, name, count, |angle| {
            scene.animal_portrait(animal, pose, angle, game.world.tick, sculpts);
        });
    }
}

pub fn lineup(game: &Game, kinds: &[BuildingKind], dir: &str, frames: Option<u32>) {
    let kinds = if kinds.is_empty() {
        &BuildingKind::ALL[..]
    } else {
        kinds
    };
    let mut scene = Scene::new(&game.world, &game.regions);
    // Preserve the reference montage lighting. Macroquad restored the last queued draw's
    // uniforms on camera switches, so the mill's sails left contact darkening off for later
    // portraits. Keep that legacy look here without carrying the uniform into the live walk.
    let mut aloft = false;
    for &kind in kinds {
        let name = format!("{kind:?}").to_lowercase();
        if let Some(count) = frames {
            if crate::live3d::DEBUG_PARTS.load(std::sync::atomic::Ordering::Relaxed) {
                scene.prepare_parts(kind);
            }
            let viewport = (0, 0, screen_width() as i32, screen_height() as i32);
            turntable(dir, &name, count, |angle| {
                scene.portrait(kind, angle, viewport, Portrait::Turntable, game);
            });
            continue;
        }
        clear_background(Color::from_rgba(204, 219, 212, 255));
        let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
        for (i, (azimuth, label)) in VIEWS.into_iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            // GL viewports count rows from the bottom.
            let viewport = (
                (col as f32 * w) as i32,
                ((1 - row) as f32 * h) as i32,
                w as i32,
                h as i32,
            );
            scene.portrait(
                kind,
                azimuth.to_radians(),
                viewport,
                Portrait::Lineup { aloft },
                game,
            );
            aloft |= kind == BuildingKind::Mill;
            set_default_camera();
            draw_text(
                label,
                col as f32 * w + 12.,
                row as f32 * h + 26.,
                24.,
                BLACK,
            );
        }
        set_default_camera();
        draw_line(w, 0., w, screen_height(), 2., WHITE);
        draw_line(0., h, screen_width(), h, 2., WHITE);
        draw_text(format!("{kind:?}"), 12., screen_height() - 14., 30., BLACK);
        let path = format!("{dir}/{name}.png");
        crate::save_screen(&path);
        println!("{path}");
    }
}

/// `--walk-lineup DIR --nature`: the trees and stone heaps as the walk draws them, from the
/// walker's eye and from above as the map sees them, into `DIR/nature.png`, and the fields and
/// a road flag with the sun behind the eye and in front of it, into `DIR/fields.png`.
pub fn nature_lineup(game: &Game, dir: &str) {
    let mut scene = Scene::new(&game.world, &game.regions);
    // An oak and a pine close up, full size (before any text is drawn).
    clear_background(Color::from_rgba(204, 219, 212, 255));
    scene.grove(
        super::scene::Grove::Close,
        (0, 0, screen_width() as i32, screen_height() as i32),
    );
    set_default_camera();
    capture_view(&format!("{dir}/trees.png"));
    clear_background(Color::from_rgba(204, 219, 212, 255));
    let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
    let views = [
        (super::scene::Grove::Eye, "from the eye"),
        (super::scene::Grove::Map, "from above, as the map"),
        (super::scene::Grove::Trees, "trees, close"),
        (super::scene::Grove::Stones, "stones, close"),
    ];
    for (i, (view, label)) in views.into_iter().enumerate() {
        let (col, row) = (i % 2, i / 2);
        let viewport = (
            (col as f32 * w) as i32,
            ((1 - row) as f32 * h) as i32,
            w as i32,
            h as i32,
        );
        scene.grove(view, viewport);
        set_default_camera();
        draw_text(
            label,
            col as f32 * w + 12.,
            row as f32 * h + 26.,
            24.,
            BLACK,
        );
    }
    set_default_camera();
    draw_line(w, 0., w, screen_height(), 2., WHITE);
    draw_line(0., h, screen_width(), h, 2., WHITE);
    capture_view(&format!("{dir}/nature.png"));
    // The fields and a road flag with the sun behind the eye and shining through them.
    clear_background(Color::from_rgba(204, 219, 212, 255));
    let views = [
        (
            super::scene::Grove::Fields {
                against: false,
                close: false,
            },
            "fields, sun behind",
        ),
        (
            super::scene::Grove::Fields {
                against: true,
                close: false,
            },
            "fields, against the sun",
        ),
        (
            super::scene::Grove::Fields {
                against: false,
                close: true,
            },
            "close, sun behind",
        ),
        (
            super::scene::Grove::Fields {
                against: true,
                close: true,
            },
            "close, against the sun",
        ),
    ];
    for (i, (view, label)) in views.into_iter().enumerate() {
        let (col, row) = (i % 2, i / 2);
        let viewport = (
            (col as f32 * w) as i32,
            ((1 - row) as f32 * h) as i32,
            w as i32,
            h as i32,
        );
        scene.grove(view, viewport);
        set_default_camera();
        draw_text(
            label,
            col as f32 * w + 12.,
            row as f32 * h + 26.,
            24.,
            BLACK,
        );
    }
    set_default_camera();
    draw_line(w, 0., w, screen_height(), 2., WHITE);
    draw_line(0., h, screen_width(), h, 2., WHITE);
    capture_view(&format!("{dir}/fields.png"));
}

fn capture_view(path: &str) {
    crate::save_screen(path);
    // Macroquad's readback binds the screen copy directly. Reset miniquad's cached texture
    // bindings before the next panel, or untextured models can pick up the screen copy's tint.
    unsafe { get_internal_gl() }.quad_context.commit_frame();
    println!("{path}");
}

/// `--walk-lineup DIR --ruins [NAME,...]`: for each ruin (or those whose slug contains a NAME), into `DIR`:
/// - `ruin-NAME.png`: its front painting beside the model, seen as the painting sees it
///   (orthographic, 45° round, 30° up), calibrated from the painted island's width;
/// - `ruin-NAME-overlay.png`: the two outlines laid over each other (red: painting only, blue:
///   model only), scored as intersection over union, with the full-size overlay beside it as
///   `ruin-NAME-overlay-full.png`;
/// - `ruin-NAME-sides.png`: four sides at about eye height.
/// - `ruin-NAME-top.png`: from overhead, its front at the bottom.
pub fn ruin_lineup(game: &Game, names: &[String], dir: &str) {
    use crate::live3d;
    use sim::RuinKind;
    let mut scene = Scene::new(&game.world, &game.regions);
    if names.iter().any(|name| name == "portal") {
        use live3d::ruins::portal::PortalArt::*;
        for (prefix, art) in [("portal", Arch), ("oval", Oval), ("dormant", Dormant)] {
            let study = if art == Arch {
                ("painting", 66., 16.)
            } else {
                ("painting", 90., 29.)
            };
            for (name, angle, elevation) in [
                study,
                ("front", 90., 8.),
                ("right", 0., 8.),
                ("back", 270., 8.),
                ("left", 180., 8.),
                ("oblique", 45., 30.),
            ] {
                scene.portal_portrait(art, angle, elevation);
                capture_view(&format!("{dir}/{prefix}-{name}.png"));
            }
        }
    }
    let t = 2.0;
    for kind in RuinKind::ALL {
        let slug = super::ruins::slug(kind);
        if !names.is_empty() && !names.iter().any(|n| slug.contains(n.as_str())) {
            continue;
        }
        let path = format!(
            "{}/../../docs/concepts/ruins/{slug}-front.png",
            env!("CARGO_MANIFEST_DIR")
        );
        let painting = match std::fs::read(&path) {
            Ok(bytes) => Image::from_file_with_format(&bytes, Some(ImageFormat::Png))
                .expect("a PNG painting"),
            Err(e) => {
                eprintln!("{path}: {e}");
                continue;
            }
        };
        let (pw, ph) = (painting.width as usize, painting.height as usize);
        let painted = |x: usize, y: usize| painting.bytes[(y * pw + x) * 4 + 3] > 128;
        // Use the painting's widest row to calibrate the width of the reference island.
        let (y0, x0, x1) = (0..ph)
            .filter_map(|y| {
                let x0 = (0..pw).find(|&x| painted(x, y))?;
                let x1 = (0..pw).rev().find(|&x| painted(x, y))?;
                Some((y, x0, x1))
            })
            .max_by_key(|&(y, x0, x1)| (x1 - x0, y))
            .expect("a painting with an outline");
        let ppu = (x1 - x0) as f32 / (2. * live3d::ruins::painted_island_radius(kind));
        let anchor = vec2((x0 + x1) as f32 * 0.5, y0 as f32);
        // The stone ring's widest row is its front stones' and hedge's, well below the ring's
        // middle: its node is the plinth's middle, 62% of the way down.
        let anchor = if kind == RuinKind::StoneRing {
            vec2(anchor.x, ph as f32 * 0.62)
        } else {
            anchor
        };
        // The shrine's is the top of its wall ring's right end; its node is the grass island's
        // middle, 77% of the way down (docs/ruins.md).
        let anchor = if kind == RuinKind::Shrine {
            vec2(anchor.x, ph as f32 * 0.768)
        } else {
            anchor
        };

        // The model's outline at the painting's size.
        let rt = render_target_ex(
            pw as u32,
            ph as u32,
            RenderTargetParams {
                depth: true,
                sample_count: 4,
            },
        );
        scene.ruin_ortho(
            kind,
            ppu,
            anchor,
            (0, 0, pw as i32, ph as i32),
            Some(rt.clone()),
            true,
            t,
        );
        unsafe { get_internal_gl() }.flush();
        let model = rt.texture.get_texture_data();
        let modelled = |x: usize, y: usize| model.bytes[((ph - 1 - y) * pw + x) * 4 + 3] > 128;
        let mut overlay = Image::gen_image_color(pw as u16, ph as u16, WHITE);
        let (mut both, mut only_p, mut only_m) = (0usize, 0usize, 0usize);
        for y in 0..ph {
            for x in 0..pw {
                let i = (y * pw + x) * 4;
                let px = &painting.bytes[i..i + 3];
                let grey = (px[0] as f32 * 0.3 + px[1] as f32 * 0.59 + px[2] as f32 * 0.11) / 255.;
                let c = match (painted(x, y), modelled(x, y)) {
                    (true, true) => {
                        both += 1;
                        let g = 0.45 + 0.45 * grey;
                        Color::new(g, g, g, 1.)
                    }
                    (true, false) => {
                        only_p += 1;
                        Color::new(0.92, 0.25 + 0.2 * grey, 0.2 + 0.2 * grey, 1.)
                    }
                    (false, true) => {
                        only_m += 1;
                        Color::new(0.2, 0.42, 0.95, 1.)
                    }
                    (false, false) => WHITE,
                };
                overlay.set_pixel(x as u32, y as u32, c);
            }
        }
        let iou = both as f32 / (both + only_p + only_m).max(1) as f32;
        let covered = both as f32 / (both + only_p).max(1) as f32;
        let outside = only_m as f32 / (both + only_m).max(1) as f32;
        let score = format!(
            "IoU {iou:.3}   painting covered {covered:.3}   model outside {outside:.3}   ({ppu:.2} px per unit)"
        );
        println!("{slug}: {score}");
        // `export_png` writes rows bottom-up, as screen captures come.
        let mut flipped = overlay.clone();
        let row = pw * 4;
        for y in 0..ph {
            flipped.bytes[y * row..(y + 1) * row]
                .copy_from_slice(&overlay.bytes[(ph - 1 - y) * row..(ph - y) * row]);
        }
        flipped.export_png(&format!("{dir}/ruin-{slug}-overlay-full.png"));

        // Side by side, both at the painting's scale fitted to half the screen.
        let (w, h) = (screen_width() * 0.5, screen_height());
        let k = (w / pw as f32).min(h / ph as f32) * 0.96;
        let corner = vec2((w - pw as f32 * k) * 0.5, (h - ph as f32 * k) * 0.5);
        let size = vec2(pw as f32, ph as f32) * k;
        let fitted = (w as i32, 0, w as i32, h as i32);
        let fitted_anchor = corner + anchor * k;
        let paint = Texture2D::from_image(&painting);
        let laid = Texture2D::from_image(&overlay);
        for (i, (left, label)) in [
            (&paint, "painting"),
            (&laid, "outlines: red painting only, blue model only"),
        ]
        .into_iter()
        .enumerate()
        {
            set_default_camera();
            clear_background(Color::from_rgba(204, 219, 212, 255));
            draw_texture_ex(
                left,
                corner.x,
                corner.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(size),
                    ..Default::default()
                },
            );
            scene.ruin_ortho(kind, ppu * k, fitted_anchor, fitted, None, false, t);
            set_default_camera();
            draw_line(w, 0., w, h, 2., WHITE);
            draw_text(label, 12., 26., 24., BLACK);
            draw_text("model, as the painting sees it", w + 12., 26., 24., BLACK);
            draw_text(format!("{kind:?}"), 12., h - 14., 30., BLACK);
            if i == 1 {
                draw_text(&score, 12., h - 44., 22., BLACK);
            }
            capture_view(&format!(
                "{dir}/ruin-{slug}{}.png",
                if i == 0 { "" } else { "-overlay" }
            ));
        }

        clear_background(Color::from_rgba(204, 219, 212, 255));
        let (w, h) = (screen_width() * 0.5, screen_height() * 0.5);
        for (i, (azimuth, label)) in VIEWS.into_iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            let viewport = (
                (col as f32 * w) as i32,
                ((1 - row) as f32 * h) as i32,
                w as i32,
                h as i32,
            );
            scene.ruin_portrait(
                kind,
                azimuth.to_radians(),
                8f32.to_radians(),
                40.,
                viewport,
                t + i as f32 * 1.5,
            );
            set_default_camera();
            draw_text(
                label,
                col as f32 * w + 12.,
                row as f32 * h + 26.,
                24.,
                BLACK,
            );
        }
        set_default_camera();
        draw_line(w, 0., w, screen_height(), 2., WHITE);
        draw_line(0., h, screen_width(), h, 2., WHITE);
        draw_text(format!("{kind:?}"), 12., screen_height() - 14., 30., BLACK);
        capture_view(&format!("{dir}/ruin-{slug}-sides.png"));

        // From overhead, its front (the painting's side) at the bottom: the plan.
        clear_background(Color::from_rgba(204, 219, 212, 255));
        let viewport = (0, 0, screen_width() as i32, screen_height() as i32);
        scene.ruin_portrait(
            kind,
            45f32.to_radians(),
            88f32.to_radians(),
            40.,
            viewport,
            t,
        );
        set_default_camera();
        draw_text("from above, front at the bottom", 12., 26., 24., BLACK);
        draw_text(format!("{kind:?}"), 12., screen_height() - 14., 30., BLACK);
        capture_view(&format!("{dir}/ruin-{slug}-top.png"));
    }
}
