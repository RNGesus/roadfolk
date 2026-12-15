//! The walk's regional palette, tree mix and place-name notice.
use crate::hud::{draw_text_px, text_width, PANEL, TEXT};
use macroquad::prelude::*;
use sim::{Map, NodeId, RegionId, RegionKind, Regions};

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
    field.into_iter().map(|v| Look { grass: v.truncate(), fir_share: v.w }).collect()
}

pub(super) struct Notice {
    current: RegionId,
    elapsed: f32,
}

impl Notice {
    pub fn new(current: RegionId) -> Self {
        Self { current, elapsed: 0. }
    }

    pub fn update(&mut self, regions: &Regions, face: [(NodeId, f32); 3], dt: f32) {
        self.elapsed += dt;
        let votes = face.map(|(n, weight)| (regions.at(n), weight));
        for (id, _) in votes {
            if id == self.current {
                continue;
            }
            let share: f32 = votes.iter().filter(|(other, _)| *other == id).map(|(_, weight)| weight).sum();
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
        (self.elapsed / 0.32).min((2.8 - self.elapsed) / 0.75).clamp(0., 1.)
    }

    pub fn draw(&self, regions: &Regions, ui: f32) {
        let alpha = self.alpha();
        if alpha <= 0. {
            return;
        }
        let name = &regions.get(self.current).name;
        let size = 30. * ui;
        let w = text_width(name, size);
        let x = (screen_width() - w) * 0.5;
        let y = (crate::TOP_BAR + 18.) * ui;
        let fade = |c: Color| Color { a: c.a * alpha, ..c };
        draw_rectangle(x - 20. * ui, y, w + 40. * ui, 41. * ui, fade(PANEL));
        draw_line(x - 20. * ui, y + 41. * ui, x + w + 20. * ui, y + 41. * ui, ui, fade(crate::hud::BUTTON_EDGE));
        draw_text_px(name, x, y + 28. * ui, size, fade(TEXT));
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
        let at_border = (0..map.len() as NodeId).filter(|&n| kind(n) == RegionKind::Seat).any(|n| {
            map.neighbors(n).filter(|&m| kind(m) == RegionKind::Lakeshore).any(|m| {
                let (a, b) = (&looks[n as usize], &looks[m as usize]);
                a.grass.distance(b.grass) < delta * 0.7 && a.fir_share < home.fir_share && b.fir_share > shore.fir_share
            })
        });
        assert!(at_border, "shore and seat should taper into one another");
    }

    #[test]
    fn notice_requires_committing_to_a_region_then_fades_without_retriggering() {
        let world = sim::World::new(7);
        let regions = world.regions();
        let [a, b, c] = std::array::from_fn(|i| regions.all()[i].anchor);
        let b2 = world.map.neighbors(b).find(|&n| regions.at(n) == regions.at(b)).unwrap();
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
