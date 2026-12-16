//! The sim owns unlocks and the shared timer. Approaching, aiming and landing are walk actions.
use super::{ground::point, regions, Walk, STEP};
use crate::{clock, hud, Game};
use macroquad::prelude::*;
use sim::{Command, NodeId, Object, Portal, World, TICKS_PER_SECOND};

#[derive(Clone, Copy)]
pub(crate) struct Gate {
    pub portal: Portal,
    pub arch: NodeId,
    /// The neighbouring tile the arch's opening faces. It is where a trip lands when clear.
    pub front: NodeId,
    pub landing: Option<NodeId>,
}

impl Gate {
    /// The horizontal direction the opening faces, from the arch towards `front`.
    pub fn facing(&self, map: &sim::Map) -> Vec2 {
        (point(map, self.front) - point(map, self.arch)).truncate().normalize_or_zero()
    }
}

/// A walker can land and stand here: no tree, rock, flag or building on it or in reach.
fn clear(world: &World, n: NodeId) -> bool {
    matches!(world.map.object[n as usize], Object::None) && Walk::obstruction(world, point(&world.map, n).truncate()) <= 0.
}

/// Whether a walker gets from `a`, stepping out of it, to `b` in a straight line.
fn open(world: &World, a: NodeId, b: NodeId) -> bool {
    let (a, b) = (point(&world.map, a).truncate(), point(&world.map, b).truncate());
    (1..=8).all(|i| Walk::obstruction(world, a.lerp(b, i as f32 / 8.)) <= 0.)
}

/// The arch never moves and is never in the way of a road: it stands on the tile the sim keeps
/// clear for it ([`sim::Ruins::hq_arch`], [`sim::Ruin::arch`]), which a road may pass under, and
/// faces away from the castle or the ruin. A trip lands on the tile in front, or else beside the
/// arch, front corners first, and only then behind it, on the castle's or ruin's side, whichever
/// is clear first; `landing` is `None` when none is.
pub(crate) fn gate(world: &World, portal: Portal) -> Option<Gate> {
    let map = &world.map;
    let (arch, center) = match portal {
        Portal::Headquarters(hq) => (world.ruins.hq_arch()?, hq),
        Portal::Ruin(n) => (world.ruins.at(n)?.arch?, n),
    };
    let out = (point(map, arch) - point(map, center)).truncate();
    let along = |d| map.neighbor(arch, d).map(|f| (point(map, f) - point(map, arch)).truncate().dot(out));
    let dir = (0..6).filter_map(|d| Some((d, along(d)?))).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    let front = map.neighbor(arch, dir)?;
    let landing = [0, 1, 5, 2, 4, 3].into_iter()
        .filter_map(|turn| map.neighbor(arch, (dir + turn) % 6))
        .find(|&n| clear(world, n) && open(world, arch, n));
    Some(Gate { portal, arch, front, landing })
}

pub(crate) fn gates(world: &World) -> impl Iterator<Item = Gate> + '_ {
    world.portals().into_iter().filter_map(|p| gate(world, p))
}

fn name(world: &World, portal: Portal) -> &str {
    match portal {
        Portal::Headquarters(_) => "Headquarters",
        Portal::Ruin(n) => &world.ruins.at(n).unwrap().name,
    }
}

impl Walk {
    /// Proximity and aim are separate. On arrival the player is near the arch but facing out.
    fn nearby(&self, world: &World) -> Option<Gate> {
        let distance = |g: &Gate| self.pos.distance(point(&world.map, g.arch).truncate());
        gates(world).filter(|g| distance(g) <= 2. * STEP)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    fn aiming(&self, world: &World, g: Gate) -> bool {
        let cam = self.camera(&world.map);
        let dir = (cam.target - cam.position).normalize();
        let delta = point(&world.map, g.arch) + Vec3::Z * 4. - cam.position;
        let along = delta.dot(dir);
        along > 0. && (delta - dir * along).length() <= 4.5
            && self.hit_within(world, cam.position, dir, along - 1.).is_none()
    }

    pub(crate) fn portal_json(&self, world: &World) -> String {
        let at = self.nearby(world);
        let index = at.and_then(|g| world.portals().iter().position(|&p| p == g.portal));
        let near = index.map_or("null".into(), |i| i.to_string());
        let facing = if at.is_some_and(|g| self.aiming(world, g)) { &near } else { "null" };
        format!(r#""atPortal":{near},"facingPortal":{facing},"portalMenu":{}"#, self.travel_menu())
    }

    /// Whether the travel menu is open.
    pub(crate) fn travel_menu(&self) -> bool {
        self.travel_from.is_some()
    }

    pub(super) fn open_travel(&mut self, world: &World) {
        if world.portal_cooldown == 0 {
            self.travel_from = self.nearby(world).filter(|&g| self.aiming(world, g)).map(|g| g.portal);
            self.drag = None;
        }
    }

    pub(super) fn travel(&mut self, world: &mut World, regions: &sim::Regions, to: Portal) -> Result<(), &'static str> {
        let from = self.travel_from.take().ok_or("Look at a portal first")?;
        if !self.nearby(world).is_some_and(|g| g.portal == from && self.aiming(world, g)) {
            return Err("Move closer and look at the portal");
        }
        let dest = gate(world, to).ok_or("No room for this portal")?;
        let n = dest.landing.ok_or("No clear landing")?;
        world.apply(Command::Travel { from, to })?;
        self.pos = point(&world.map, n).truncate();
        self.yaw = (self.pos - point(&world.map, dest.arch).truncate()).to_angle();
        self.pitch = 0.;
        self.region_notice = regions::Notice::new(regions.at(n));
        self.found_notice = None;
        self.arrived = Some(clock::now());
        Ok(())
    }
}

struct Menu {
    panel: Rect,
    rows: Vec<(Rect, Portal, bool)>,
    scale: f32,
}

pub(super) fn first_destination(game: &Game, from: Portal) -> Vec2 {
    Menu::new(&game.world, from, game.view.ui).rows[0].0.center()
}

impl Menu {
    fn new(world: &World, from: Portal, ui: f32) -> Self {
        let others: Vec<_> = world.portals().into_iter().filter(|&p| p != from).collect();
        let h = 84. + 36. * others.len() as f32;
        let s = ui.min(screen_width() / 380.).min(screen_height() / (h + 20.));
        let panel = Rect::new(screen_width() * 0.5 - 180. * s, (screen_height() - h * s) * 0.5, 360. * s, h * s);
        let rows = others.into_iter().enumerate().map(|(i, p)| {
            let r = Rect::new(panel.x + 16. * s, panel.y + (44. + 36. * i as f32) * s, 328. * s, 28. * s);
            (r, p, gate(world, p).and_then(|g| g.landing).is_some())
        }).collect();
        Self { panel, rows, scale: s }
    }

    fn draw(&self, world: &World) {
        let r = self.panel;
        let s = self.scale;
        draw_rectangle(0., 0., screen_width(), screen_height(), Color::new(0.03, 0.04, 0.06, 0.32));
        draw_rectangle(r.x, r.y, r.w, r.h, hud::PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2. * s, hud::BUTTON_EDGE);
        hud::draw_text_px("Travel to", r.x + 16. * s, r.y + 29. * s, 23. * s, hud::TEXT);
        for &(row, p, enabled) in &self.rows {
            let title = name(world, p);
            if enabled {
                hud::button(row, title, 18. * s, false, row.contains(mouse_position().into()), s);
            } else {
                hud::draw_text_px(&format!("{title} (blocked)"), row.x, row.y + 19. * s, 16. * s, hud::DIM);
            }
        }
        hud::draw_text_px("Esc  Cancel", r.x + 16. * s, r.bottom() - 15. * s, 16. * s, hud::DIM);
    }
}

impl Game {
    /// A modal click cannot also build or select something behind the menu.
    pub(crate) fn portal_input(&mut self, mouse: Vec2) -> bool {
        self.travel_input(is_key_pressed(KeyCode::E),
            is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right),
            is_mouse_button_pressed(MouseButton::Left).then_some(mouse))
    }

    pub(super) fn travel_input(&mut self, open: bool, cancel: bool, click: Option<Vec2>) -> bool {
        let Some(walk) = &mut self.walk else { return false };
        if let Some(from) = walk.travel_from {
            if cancel {
                walk.travel_from = None;
            } else if let Some(mouse) = click {
                let menu = Menu::new(&self.world, from, self.view.ui);
                if let Some(&(_, to, _)) = menu.rows.iter().find(|(r, _, ok)| *ok && r.contains(mouse)) {
                    if let Err(reason) = walk.travel(&mut self.world, &self.regions, to) {
                        self.say(reason);
                    }
                }
            }
            return true;
        }
        if open {
            walk.open_travel(&self.world);
            if walk.travel_from.is_some() {
                self.hover = None;
                self.run(crate::Action::Tool(crate::Tool::Inspect));
                self.stock_open = false;
                self.palette_open = false;
                self.office_open = None;
                self.site_open = None;
                return true;
            }
        }
        false
    }

    /// While the travel menu is open: `"travelTargets":[{"portal":i,"x":X,"y":Y},...]`, the centre
    /// of each destination row that can be clicked, by its index in `portals`, in screen pixels.
    pub(crate) fn travel_targets_json(&self) -> Option<String> {
        let from = self.walk.as_ref()?.travel_from?;
        let portals = self.world.portals();
        let rows: Vec<_> = Menu::new(&self.world, from, self.view.ui).rows.into_iter().filter(|r| r.2).map(|(r, p, _)| {
            let c = r.center();
            format!(r#"{{"portal":{},"x":{},"y":{}}}"#, portals.iter().position(|&o| o == p).unwrap(), c.x, c.y)
        }).collect();
        Some(format!(r#""travelTargets":[{}]"#, rows.join(",")))
    }

    pub(crate) fn draw_travel(&self) {
        let Some(walk) = &self.walk else { return };
        let s = self.view.ui;
        if let Some(from) = walk.travel_from {
            Menu::new(&self.world, from, s).draw(&self.world);
        } else if let Some(g) = walk.nearby(&self.world).filter(|&g| walk.aiming(&self.world, g)) {
            let secs = self.world.portal_cooldown.div_ceil(TICKS_PER_SECOND);
            let prompt = if secs == 0 { "E  Travel".to_owned() } else { format!("Ready in {secs}s") };
            regions::banner(&prompt, Some(name(&self.world, g.portal)), 1., screen_height() * 0.65, s);
        }
        if let Some(start) = walk.arrived {
            let fade = (1. - (clock::now() - start) as f32 / 0.6).max(0.);
            if fade > 0. {
                draw_rectangle(0., 0., screen_width(), screen_height(), Color::new(0.65, 0.94, 1., fade * fade));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arches_stand_on_kept_ground_with_a_landing() {
        let (mut arches, mut fronts) = (0, 0);
        for seed in 1..=60 {
            let world = World::new(seed);
            let hq = Portal::Headquarters(world.buildings[world.hq as usize].node);
            let flag = world.flags[world.hq_flag() as usize].node;
            for p in std::iter::once(hq).chain(world.ruins.all().iter().map(|r| Portal::Ruin(r.node))) {
                let g = gate(&world, p).unwrap_or_else(|| panic!("no arch at {p:?} on seed {seed}"));
                let n = g.landing.unwrap_or_else(|| panic!("no landing at {p:?} on seed {seed}"));
                assert!(clear(&world, n), "{p:?} on seed {seed}");
                fronts += usize::from(n == g.front);
                arches += 1;
                // Nobody can build, flag or plant on the arch's tile, and its uprights stand free.
                assert!(world.ruins.blocks(g.arch) && world.ruins.at(g.arch).is_none(), "{p:?} on seed {seed}");
                assert!(!world.can_place_flag(g.arch) && world.max_size_at(g.arch).is_none());
                let base = point(&world.map, g.arch).truncate();
                for side in [1., -1.] {
                    assert!(Walk::obstruction(&world, base + g.facing(&world.map).perp() * 4. * side) <= 0., "{p:?} on seed {seed}");
                }
                match p {
                    Portal::Headquarters(_) => assert!(world.map.dist(g.arch, flag) >= 2),
                    Portal::Ruin(r) => {
                        let kind = world.ruins.at(r).unwrap().kind;
                        assert_eq!(world.map.dist(g.arch, r), kind.arch_ring(), "{p:?} on seed {seed}: just outside the ruin");
                    }
                }
            }
        }
        // A tree grown in front sends a few trips beside or behind the arch.
        assert!(fronts * 100 >= arches * 98, "{fronts} of {arches} land in front");
    }
}
