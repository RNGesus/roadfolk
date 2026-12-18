//! The sim owns unlocks and the shared timer. Approaching, aiming and landing are walk actions.
use super::{STEP, Walk, ground::point, regions};
use crate::{Game, clock, hud, live3d::ruins::portal::PortalArt};
use macroquad::prelude::*;
use sim::{Command, NodeId, Object, Portal, TICKS_PER_SECOND, World};

#[derive(Clone, Copy)]
pub(crate) struct Gate {
    pub portal: Portal,
    /// Reserved approach tile and the actual centre of the model on the terrain.
    pub arch: NodeId,
    pub at: Vec3,
    /// Neighbour of the approach which a trip lands on when clear.
    pub front: NodeId,
    pub landing: Option<NodeId>,
}

impl Gate {
    /// The horizontal direction the opening faces, from the approach towards `front`.
    pub fn facing(&self, map: &sim::Map) -> Vec2 {
        (point(map, self.front) - point(map, self.arch))
            .truncate()
            .normalize_or_zero()
    }
}

/// A walker can land and stand here: no tree, rock, flag or building on it or in reach.
fn clear(world: &World, n: NodeId) -> bool {
    matches!(world.map.object[n as usize], Object::None)
        && Walk::obstruction(world, point(&world.map, n).truncate()) <= 0.
}

/// Whether a walker gets from `a`, stepping out of it, to `b` in a straight line.
fn open(world: &World, a: NodeId, b: NodeId) -> bool {
    let (a, b) = (
        point(&world.map, a).truncate(),
        point(&world.map, b).truncate(),
    );
    (1..=8).all(|i| Walk::obstruction(world, a.lerp(b, i as f32 / 8.)) <= 0.)
}

/// Keep the reserved tile as the approach and bring the model in towards the
/// landmark. Less than a step of inset keeps every neighbouring landing in
/// return range. Leave room for the arch feet or the corners of the seal.
fn anchor(world: &World, portal: Portal, arch: NodeId, out: Vec2) -> Vec3 {
    let map = &world.map;
    let base = point(map, arch);
    let dir = out.normalize();
    let inset = match portal {
        Portal::Headquarters(_) => {
            // Clear the enlarged castle's corners (29.6 units with the walker's
            // guard), but keep the arch in its original spot on older sites.
            let distance = if world.hq_size() == sim::Size::Castle {
                31.
            } else {
                23.
            };
            (out.length() - distance).max(0.)
        }
        Portal::Ruin(n) => {
            // First contact with any of the ruin's stones along the approach.
            let mut limit = STEP - 0.5;
            for (p, r) in super::ruins::colliders(map, world.ruins.at(n).unwrap()) {
                let delta = base.truncate() - p;
                let half_sq = (r + 5.5).powi(2) - delta.perp_dot(dir).powi(2);
                if half_sq > 0. && delta.dot(dir) > 0. {
                    limit = limit.min(delta.dot(dir) - half_sq.sqrt());
                }
            }
            // The fallen stones leave a buildable row between the ring's
            // footprint and its approach. Stay on the reserved tile when
            // something occupies the part of that row under the seal.
            let spot = base.truncate() - dir * limit;
            if map.neighbors(arch).any(|n| {
                map.object[n as usize] != Object::None
                    && point(map, n).truncate().distance(spot) < 13.
            }) {
                limit = limit.min(4.);
            }
            limit.max(0.)
        }
    };
    let p = base.truncate() - dir * inset;
    match super::ground::surface(map, p) {
        Some((_, z)) if super::ground::water(map, p).is_none() => p.extend(z),
        _ => base,
    }
}

/// Both states occupy the same spot. Only an open gate needs a landing.
fn placement(world: &World, portal: Portal) -> Option<(Gate, usize)> {
    let map = &world.map;
    let (arch, center) = match portal {
        Portal::Headquarters(hq) => (world.ruins.hq_arch()?, hq),
        Portal::Ruin(n) => (world.ruins.at(n)?.arch?, n),
    };
    let out = (point(map, arch) - point(map, center)).truncate();
    let along = |d| {
        map.neighbor(arch, d)
            .map(|f| (point(map, f) - point(map, arch)).truncate().dot(out))
    };
    let dir = (0..6)
        .filter_map(|d| Some((d, along(d)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let front = map.neighbor(arch, dir)?;
    Some((
        Gate {
            portal,
            arch,
            at: anchor(world, portal, arch, out),
            front,
            landing: None,
        },
        dir,
    ))
}

/// Prefer the front neighbour of the reserved tile, then its sides and rear.
pub(crate) fn gate(world: &World, portal: Portal) -> Option<Gate> {
    let (mut g, dir) = placement(world, portal)?;
    let map = &world.map;
    let arch = g.arch;
    g.landing = [0, 1, 5, 2, 4, 3]
        .into_iter()
        .filter_map(|turn| map.neighbor(arch, (dir + turn) % 6))
        .find(|&n| clear(world, n) && open(world, arch, n));
    Some(g)
}

/// Dormant seals belong to the ruin scenery, never to the travel menu.
pub(crate) fn markers(world: &World) -> impl Iterator<Item = (Gate, PortalArt)> + '_ {
    let open = world.portals();
    let home = open
        .iter()
        .find(|p| matches!(p, Portal::Headquarters(_)))
        .and_then(|&p| placement(world, p))
        .map(|(g, _)| (g, PortalArt::Arch));
    home.into_iter()
        .chain(world.ruins.all().iter().filter_map(move |r| {
            let p = Portal::Ruin(r.node);
            let kind = if open.contains(&p) {
                PortalArt::Oval
            } else {
                PortalArt::Dormant
            };
            Some((placement(world, p)?.0, kind))
        }))
}

impl Gate {
    /// Use the same triangle and barycentric weights as the walk terrain.
    pub fn screen(&self, game: &Game) -> Vec2 {
        super::ground::face(&game.world.map, self.at.truncate()).map_or_else(
            || game.sp(self.arch),
            |tri| tri.into_iter().map(|(n, w)| game.sp(n) * w).sum(),
        )
    }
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
    /// Proximity and aim are separate. On arrival the player is near the portal but facing out.
    fn nearby(&self, world: &World) -> Option<Gate> {
        let distance = |g: &Gate| self.pos.distance(g.at.truncate());
        gates(world)
            .filter(|g| distance(g) <= 2. * STEP)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    fn aiming(&self, world: &World, g: Gate) -> bool {
        let cam = self.camera(&world.map);
        let dir = (cam.target - cam.position).normalize();
        let delta = g.at + Vec3::Z * 4. - cam.position;
        let along = delta.dot(dir);
        along > 0.
            && (delta - dir * along).length() <= 4.5
            && self
                .hit_within(world, cam.position, dir, along - 1.)
                .is_none()
    }

    pub(crate) fn portal_json(&self, world: &World) -> String {
        let at = self.nearby(world);
        let index = at.and_then(|g| world.portals().iter().position(|&p| p == g.portal));
        let near = index.map_or("null".into(), |i| i.to_string());
        let facing = if at.is_some_and(|g| self.aiming(world, g)) {
            &near
        } else {
            "null"
        };
        format!(
            r#""atPortal":{near},"facingPortal":{facing},"portalMenu":{}"#,
            self.travel_menu()
        )
    }

    /// Whether the travel menu is open.
    pub(crate) fn travel_menu(&self) -> bool {
        self.travel_from.is_some()
    }

    pub(super) fn open_travel(&mut self, world: &World) {
        if world.portal_cooldown == 0 {
            self.travel_from = self
                .nearby(world)
                .filter(|&g| self.aiming(world, g))
                .map(|g| g.portal);
            self.drag = None;
        }
    }

    pub(super) fn travel(
        &mut self,
        world: &mut World,
        regions: &sim::Regions,
        to: Portal,
    ) -> Result<(), &'static str> {
        let from = self.travel_from.take().ok_or("Look at a portal first")?;
        if !self
            .nearby(world)
            .is_some_and(|g| g.portal == from && self.aiming(world, g))
        {
            return Err("Move closer and look at the portal");
        }
        let dest = gate(world, to).ok_or("No room for this portal")?;
        let n = dest.landing.ok_or("No clear landing")?;
        world.apply(Command::Travel { from, to })?;
        self.pos = point(&world.map, n).truncate();
        self.yaw = (self.pos - dest.at.truncate()).to_angle();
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
    Menu::new(&game.world, from, game.view.ui).rows[0]
        .0
        .center()
}

impl Menu {
    fn new(world: &World, from: Portal, ui: f32) -> Self {
        let others: Vec<_> = world.portals().into_iter().filter(|&p| p != from).collect();
        let h = 84. + 36. * others.len() as f32;
        let s = ui
            .min(screen_width() / 380.)
            .min(screen_height() / (h + 20.));
        let panel = Rect::new(
            screen_width() * 0.5 - 180. * s,
            (screen_height() - h * s) * 0.5,
            360. * s,
            h * s,
        );
        let rows = others
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let r = Rect::new(
                    panel.x + 16. * s,
                    panel.y + (44. + 36. * i as f32) * s,
                    328. * s,
                    28. * s,
                );
                (r, p, gate(world, p).and_then(|g| g.landing).is_some())
            })
            .collect();
        Self {
            panel,
            rows,
            scale: s,
        }
    }

    fn draw(&self, world: &World) {
        let r = self.panel;
        let s = self.scale;
        draw_rectangle(
            0.,
            0.,
            screen_width(),
            screen_height(),
            Color::new(0.03, 0.04, 0.06, 0.32),
        );
        draw_rectangle(r.x, r.y, r.w, r.h, hud::PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2. * s, hud::BUTTON_EDGE);
        hud::draw_text_px(
            "Travel to",
            r.x + 16. * s,
            r.y + 29. * s,
            23. * s,
            hud::TEXT,
        );
        for &(row, p, enabled) in &self.rows {
            let title = name(world, p);
            if enabled {
                hud::button(
                    row,
                    title,
                    18. * s,
                    false,
                    row.contains(mouse_position().into()),
                    s,
                );
            } else {
                hud::draw_text_px(
                    &format!("{title} (blocked)"),
                    row.x,
                    row.y + 19. * s,
                    16. * s,
                    hud::DIM,
                );
            }
        }
        hud::draw_text_px(
            "Esc  Cancel",
            r.x + 16. * s,
            r.bottom() - 15. * s,
            16. * s,
            hud::DIM,
        );
    }
}

impl Game {
    /// A modal click cannot also build or select something behind the menu.
    pub(crate) fn portal_input(&mut self, mouse: Vec2) -> bool {
        self.travel_input(
            is_key_pressed(KeyCode::E),
            is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right),
            is_mouse_button_pressed(MouseButton::Left).then_some(mouse),
        )
    }

    pub(super) fn travel_input(&mut self, open: bool, cancel: bool, click: Option<Vec2>) -> bool {
        let Some(walk) = &mut self.walk else {
            return false;
        };
        if let Some(from) = walk.travel_from {
            if cancel {
                walk.travel_from = None;
            } else if let Some(mouse) = click {
                let menu = Menu::new(&self.world, from, self.view.ui);
                if let Some(&(_, to, _)) =
                    menu.rows.iter().find(|(r, _, ok)| *ok && r.contains(mouse))
                {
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
        let rows: Vec<_> = Menu::new(&self.world, from, self.view.ui)
            .rows
            .into_iter()
            .filter(|r| r.2)
            .map(|(r, p, _)| {
                let c = r.center();
                format!(
                    r#"{{"portal":{},"x":{},"y":{}}}"#,
                    portals.iter().position(|&o| o == p).unwrap(),
                    c.x,
                    c.y
                )
            })
            .collect();
        Some(format!(r#""travelTargets":[{}]"#, rows.join(",")))
    }

    pub(crate) fn draw_travel(&self) {
        let Some(walk) = &self.walk else { return };
        let s = self.view.ui;
        if let Some(from) = walk.travel_from {
            Menu::new(&self.world, from, s).draw(&self.world);
        } else if let Some(g) = walk
            .nearby(&self.world)
            .filter(|&g| walk.aiming(&self.world, g))
        {
            let secs = self.world.portal_cooldown.div_ceil(TICKS_PER_SECOND);
            let prompt = if secs == 0 {
                "E  Travel".to_owned()
            } else {
                format!("Ready in {secs}s")
            };
            regions::banner(
                &prompt,
                Some(name(&self.world, g.portal)),
                1.,
                screen_height() * 0.65,
                s,
            );
        }
        if let Some(start) = walk.arrived {
            let fade = (1. - (clock::now() - start) as f32 / 0.6).max(0.);
            if fade > 0. {
                draw_rectangle(
                    0.,
                    0.,
                    screen_width(),
                    screen_height(),
                    Color::new(0.65, 0.94, 1., fade * fade),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_headquarters_keeps_its_arch_position() {
        let saved = include_bytes!("../../../sim/tests/fixtures/walk-in-072a6c2.rfworld");
        let world = World::from_bytes(saved).unwrap();
        let hq = world.buildings[world.hq as usize].node;
        let g = gate(&world, Portal::Headquarters(hq)).unwrap();
        let distance = g.at.truncate().distance(point(&world.map, hq).truncate());
        assert!((distance - 23.).abs() < 0.001, "arch distance: {distance}");
    }

    #[test]
    fn portals_keep_the_approach_and_landing_in_reach() {
        let (mut arches, mut fronts) = (0, 0);
        for seed in (1..=60).chain([71, 116, 946]) {
            let world = World::new(seed);
            let hq = Portal::Headquarters(world.buildings[world.hq as usize].node);
            let flag = world.flags[world.hq_flag() as usize].node;
            for p in
                std::iter::once(hq).chain(world.ruins.all().iter().map(|r| Portal::Ruin(r.node)))
            {
                let g =
                    gate(&world, p).unwrap_or_else(|| panic!("no arch at {p:?} on seed {seed}"));
                let n = g
                    .landing
                    .unwrap_or_else(|| panic!("no landing at {p:?} on seed {seed}"));
                assert!(clear(&world, n), "{p:?} on seed {seed}");
                fronts += usize::from(n == g.front);
                arches += 1;
                // Nobody can build, flag or plant on the reserved approach.
                assert!(
                    world.ruins.blocks(g.arch) && world.ruins.at(g.arch).is_none(),
                    "{p:?} on seed {seed}"
                );
                assert!(!world.can_place_flag(g.arch) && world.max_size_at(g.arch).is_none());
                let base = point(&world.map, g.arch).truncate();
                let at = g.at.truncate();
                assert!(at.distance(point(&world.map, n).truncate()) <= 2. * STEP);
                assert!(at.distance(base) < STEP);
                assert!(
                    Walk::obstruction(&world, at) <= 0.,
                    "{p:?} on seed {seed}: blocked centre"
                );
                let (Portal::Ruin(node) | Portal::Headquarters(node)) = p;
                let centre = point(&world.map, node).truncate();
                assert!(
                    centre.distance(at) < centre.distance(base),
                    "{p:?} on seed {seed}"
                );
                for side in [1., -1.] {
                    let across = g.facing(&world.map).perp() * side;
                    assert!(
                        Walk::obstruction(&world, base + across * 4.) <= 0.,
                        "{p:?} on seed {seed}"
                    );
                    let foot = if p == hq { 11.45 } else { 4. };
                    assert!(
                        Walk::obstruction(&world, at + across * foot) <= 0.,
                        "{p:?} on seed {seed}: blocked foot"
                    );
                }
                match p {
                    Portal::Headquarters(_) => assert!(world.map.dist(g.arch, flag) >= 2),
                    Portal::Ruin(r) => {
                        let kind = world.ruins.at(r).unwrap().kind;
                        assert_eq!(
                            world.map.dist(g.arch, r),
                            kind.arch_ring(),
                            "{p:?} on seed {seed}: just outside the ruin"
                        );
                    }
                }
            }
        }
        // A tree grown in front sends a few trips beside or behind the arch.
        assert!(
            fronts * 100 >= arches * 98,
            "{fronts} of {arches} land in front"
        );
    }
}
