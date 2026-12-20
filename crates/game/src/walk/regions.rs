//! The walk's regional palette, tree mix, place-name notice and found-ruin notice.
use crate::hud::{DIM, PANEL, TEXT, draw_text_px, text_width};
use macroquad::prelude::*;
use sim::{Map, NodeId, RegionId, RegionKind, Regions, World};

pub(super) struct Look {
    pub grass: Vec3,
    pub fir_share: f32,
}

/// The same palette and fir mixture for all nodes of one kind, feathered over their
/// neighbours twice. The terrain mesh then interpolates those shared colours across faces.
pub(super) fn looks(map: &Map, regions: &Regions) -> Vec<Look> {
    let profile = |n| match regions.get(regions.at(n)).kind {
        RegionKind::Seat => vec4(142., 164., 88., 0.24),
        RegionKind::Lakeshore => vec4(150., 167., 104., 0.12),
        RegionKind::Highland => vec4(125., 148., 103., 0.88),
        RegionKind::Woodland => vec4(110., 151., 81., 0.36),
        RegionKind::Meadow => vec4(161., 174., 85., 0.05),
    };
    let nodes = 0..map.len() as NodeId;
    let mut field: Vec<_> = nodes.clone().map(profile).collect();
    for _ in 0..2 {
        field = nodes
            .clone()
            .map(|n| {
                let (mut sum, mut weight) = (field[n as usize] * 2., 2.);
                for m in map.neighbors(n) {
                    sum += field[m as usize];
                    weight += 1.;
                }
                sum / weight
            })
            .collect();
    }
    field
        .into_iter()
        .map(|v| Look {
            grass: v.truncate(),
            fir_share: v.w,
        })
        .collect()
}

pub(super) struct Notice {
    current: RegionId,
    elapsed: f32,
}

impl Notice {
    pub fn new(current: RegionId) -> Self {
        Self {
            current,
            elapsed: 0.,
        }
    }

    pub fn update(&mut self, regions: &Regions, face: [(NodeId, f32); 3], dt: f32) {
        self.elapsed += dt;
        let votes = face.map(|(n, weight)| (regions.at(n), weight));
        for (id, _) in votes {
            if id == self.current {
                continue;
            }
            let share: f32 = votes
                .iter()
                .filter(|(other, _)| *other == id)
                .map(|(_, weight)| weight)
                .sum();
            // Commit well inside the new region, not at the nominal border (50%). On
            // turning back the same threshold applies; hovering at the border can't retrigger.
            if share >= 0.72 {
                *self = Self::new(id);
                break;
            }
        }
    }

    /// The region whose name is on screen, while it is.
    #[cfg(any(target_arch = "wasm32", test))]
    pub fn shown(&self) -> Option<RegionId> {
        (self.alpha() > 0.).then_some(self.current)
    }

    fn alpha(&self) -> f32 {
        fade(self.elapsed, 2.8)
    }

    pub fn draw(&self, regions: &Regions, ui: f32) {
        banner(
            &regions.get(self.current).name,
            None,
            self.alpha(),
            (crate::TOP_BAR + 18.) * ui,
            ui,
        );
    }
}

/// Fades in quickly, then out by `until` seconds.
fn fade(elapsed: f32, until: f32) -> f32 {
    (elapsed / 0.32).min((until - elapsed) / 0.75).clamp(0., 1.)
}

/// A centred name plate at height `y`, with an optional smaller line under the name.
pub(super) fn banner(text: &str, under: Option<&str>, alpha: f32, y: f32, ui: f32) {
    if alpha <= 0. {
        return;
    }
    let (size, small) = (30. * ui, 16. * ui);
    let w = under
        .map_or(0., |u| text_width(u, small))
        .max(text_width(text, size));
    let h = if under.is_some() { 64. * ui } else { 41. * ui };
    let x = (screen_width() - w) * 0.5;
    let fade = |c: Color| Color {
        a: c.a * alpha,
        ..c
    };
    draw_rectangle(x - 20. * ui, y, w + 40. * ui, h, fade(PANEL));
    draw_line(
        x - 20. * ui,
        y + h,
        x + w + 20. * ui,
        y + h,
        ui,
        fade(crate::hud::BUTTON_EDGE),
    );
    draw_text_px(
        text,
        (screen_width() - text_width(text, size)) * 0.5,
        y + 28. * ui,
        size,
        fade(TEXT),
    );
    if let Some(u) = under {
        draw_text_px(
            u,
            (screen_width() - text_width(u, small)) * 0.5,
            y + 52. * ui,
            small,
            fade(DIM),
        );
    }
}

/// The notice that the walker has just found a ruin, under the region's name.
pub(super) struct Found {
    /// The ruin's centre node.
    ruin: NodeId,
    pub elapsed: f32,
}

impl Found {
    /// Seconds the notice stays.
    const SHOWN: f32 = 5.;

    pub fn new(ruin: NodeId) -> Self {
        Self { ruin, elapsed: 0. }
    }

    pub fn shown(&self) -> Option<NodeId> {
        (fade(self.elapsed, Self::SHOWN) > 0.).then_some(self.ruin)
    }

    pub fn draw(&self, world: &World, ui: f32) {
        let Some(ruin) = world.ruins.at(self.ruin) else {
            return;
        };
        let text = format!("Found {}", ruin.name);
        let under = if world.dig_spot(self.ruin).is_some() {
            "Press B, choose Dig site and select the ruin"
        } else {
            "Clear room beside the ruin for a dig and its delivery flag"
        };
        banner(
            &text,
            Some(under),
            fade(self.elapsed, Self::SHOWN),
            (crate::TOP_BAR + 66.) * ui,
            ui,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_looks_blend_across_a_border() {
        let world = sim::World::new(7);
        let map = &world.map;
        let regions = world.regions();
        let looks = looks(map, &regions);
        let kind = |n| regions.get(regions.at(n)).kind;
        let core = |k| &looks[regions.all().iter().find(|r| r.kind == k).unwrap().anchor as usize];
        let home = core(RegionKind::Seat);
        let shore = core(RegionKind::Lakeshore);
        assert!(core(RegionKind::Highland).fir_share > core(RegionKind::Woodland).fir_share);
        assert!(core(RegionKind::Woodland).fir_share > core(RegionKind::Meadow).fir_share);
        let delta = home.grass.distance(shore.grass);
        assert!(delta > 10.);
        let at_border = (0..map.len() as NodeId)
            .filter(|&n| kind(n) == RegionKind::Seat)
            .any(|n| {
                map.neighbors(n)
                    .filter(|&m| kind(m) == RegionKind::Lakeshore)
                    .any(|m| {
                        let (a, b) = (&looks[n as usize], &looks[m as usize]);
                        a.grass.distance(b.grass) < delta * 0.7
                            && a.fir_share < home.fir_share
                            && b.fir_share > shore.fir_share
                    })
            });
        assert!(at_border, "shore and seat should taper into one another");
    }

    #[test]
    fn notice_requires_committing_to_a_region_then_fades_without_retriggering() {
        let world = sim::World::new(7);
        let regions = world.regions();
        let [a, b, c] = std::array::from_fn(|i| regions.all()[i].anchor);
        let b2 = world
            .map
            .neighbors(b)
            .find(|&n| regions.at(n) == regions.at(b))
            .unwrap();
        let mut notice = Notice::new(regions.at(a));
        notice.update(&regions, [(a, 0.51), (b, 0.49), (c, 0.)], 0.5);
        assert_eq!(notice.alpha(), 1.);
        notice.update(&regions, [(a, 0.3), (b, 0.7), (c, 0.)], 3.);
        assert_eq!(notice.current, regions.at(a));
        assert_eq!(notice.alpha(), 0.);

        // The two corners on the same side both count toward the new region.
        notice.update(&regions, [(a, 0.18), (b, 0.42), (b2, 0.4)], 0.1);
        assert_eq!(notice.current, regions.at(b));
        assert_eq!(notice.alpha(), 0.);
        notice.update(&regions, [(a, 0.62), (b, 0.38), (c, 0.)], 0.16);
        assert_eq!(notice.current, regions.at(b));
        assert_eq!(notice.alpha(), 0.5);
        notice.update(&regions, [(a, 0.79), (b, 0.21), (c, 0.)], 0.2);
        assert_eq!(notice.current, regions.at(a));
        assert_eq!(notice.alpha(), 0.);
        notice.update(&regions, [(a, 1.), (b, 0.), (c, 0.)], 2.5);
        assert!((0.39..0.41).contains(&notice.alpha()));
        assert_eq!(notice.shown(), Some(regions.at(a)));
        notice.update(&regions, [(a, 1.), (b, 0.), (c, 0.)], 0.5);
        assert_eq!(notice.shown(), None);
    }
}
