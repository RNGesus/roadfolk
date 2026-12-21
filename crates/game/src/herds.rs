//! Live animals in the pig farm's pens and the donkey breeder's paddock, following production:
//!
//! * a breeding pair while the building is staffed;
//! * a young one (piglet, foal) while a breeding cycle runs, growing with it;
//! * one grown animal per finished one waiting at the building (`Building::output`, when the
//!   flag is full).
//!
//! When the sim hands a finished animal to the flag, a grown one walks out of the gate to the flag
//! and disappears there. Purely for looks: nothing is saved or reaches the sim. Animals move in the
//! building model's ground coordinates (see `Sprite::ground_point`), in real time.

use crate::live3d::Pen;
use macroquad::prelude::*;

/// Walking animals at most per building on their way to the flag (the rest vanish at once, so a
/// fast game doesn't pile them up).
const MAX_LEAVING: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// The breeding pair: stays while the building is staffed.
    Pair,
    /// Being raised in the current cycle.
    Young,
    /// Grown, waiting at the building for room on the flag.
    Waiting,
    /// On its way out to the flag.
    Leaving,
}

struct Animal {
    role: Role,
    pen: usize,
    /// Model ground coordinates.
    pos: Vec2,
    /// Unit direction it faces, in model coordinates.
    heading: Vec2,
    /// Where it walks to; leaving animals follow `path` instead.
    goal: Vec2,
    path: Vec<Vec2>,
    /// Seconds left standing still.
    rest: f32,
    phase: f32,
    young: bool,
}

#[derive(Default)]
struct Herd {
    /// Donkeys (true) or pigs; `None` for a building without a herd.
    donkey: Option<bool>,
    /// The pens the animals were placed in. Switching between the map and the walk can change
    /// the layout, and the herd starts afresh in the new pens.
    pens: Vec<Pen>,
    animals: Vec<Animal>,
    /// The animals as [`View`]s, back to front; refreshed by [`Herds::update`].
    views: Vec<View>,
}

#[derive(Default)]
pub struct Herds {
    herds: Vec<Herd>,
    rng: u32,
}

/// What one building's herd should look like this frame, for [`Herds::update`].
pub struct Source<'a> {
    pub donkey: bool,
    pub pens: &'a [Pen],
    /// The building's flag in model ground coordinates.
    pub flag: Vec2,
    pub staffed: bool,
    /// How far the current breeding cycle is (0..1), if one runs.
    pub progress: Option<f32>,
    /// Grown animals waiting at the building.
    pub waiting: usize,
}

/// One animal to draw.
pub struct View {
    pub pos: Vec2,
    pub heading: Vec2,
    pub moving: bool,
    pub phase: f32,
    pub young: bool,
    pub donkey: bool,
}

/// Half its length and width (model units) and walking speed (units per second).
fn body(donkey: bool, young: bool) -> (f32, f32, f32) {
    match (donkey, young) {
        (false, false) => (2.6, 1.1, 1.4),
        (false, true) => (1.6, 0.7, 1.9),
        (true, false) => (3.3, 1.2, 1.3),
        (true, true) => (2.0, 0.8, 1.7),
    }
}

/// How far a grown pig or `donkey` can walk to and fro along pen `p`'s long axis (herd units);
/// at 0 or less it stands still.
#[cfg(test)]
pub fn walk_room(p: &Pen, donkey: bool) -> f32 {
    let (hl, _, _) = body(donkey, false);
    (p.hi[0] - p.lo[0]).max(p.hi[1] - p.lo[1]) - 2.0 * hl
}

/// The pen's long axis (0 = x, 1 = y), and the range of centres along it and across it for an
/// animal of half length `hl` and half width `hw`.
fn ranges(p: &Pen, hl: f32, hw: f32) -> (usize, (f32, f32), (f32, f32)) {
    let a = if p.hi[0] - p.lo[0] >= p.hi[1] - p.lo[1] {
        0
    } else {
        1
    };
    let c = 1 - a;
    let span = |lo: f32, hi: f32, h: f32| {
        if hi - lo > 2.0 * h {
            (lo + h, hi - h)
        } else {
            ((lo + hi) / 2.0, (lo + hi) / 2.0)
        }
    };
    (a, span(p.lo[a], p.hi[a], hl), span(p.lo[c], p.hi[c], hw))
}

fn axis(a: usize) -> Vec2 {
    if a == 0 { Vec2::X } else { Vec2::Y }
}

impl Herds {
    pub fn clear(&mut self) {
        self.herds.clear();
    }

    fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn spawn(&mut self, src: &Source, role: Role, pen: usize, young: bool) -> Animal {
        let p = &src.pens[pen];
        let (hl, hw, _) = body(src.donkey, young);
        let (a, along, across) = ranges(p, hl, hw);
        let (r1, r2, r3, r4) = (self.rand(), self.rand(), self.rand(), self.rand());
        let mut pos = Vec2::ZERO;
        pos[a] = along.0 + (along.1 - along.0) * r1;
        pos[1 - a] = across.0 + (across.1 - across.0) * r2;
        let heading = axis(a) * if r3 < 0.5 { 1.0 } else { -1.0 };
        Animal {
            role,
            pen,
            pos,
            heading,
            goal: pos,
            path: Vec::new(),
            rest: 0.5 + 3.0 * r4,
            phase: r1,
            young,
        }
    }

    /// The pen young and waiting animals live in: the one with the gate to the flag.
    fn front(pens: &[Pen]) -> usize {
        pens.iter().position(|p| p.gate.is_some()).unwrap_or(0)
    }

    /// Advances every herd by `dt` seconds (0 while paused). `source(b)` describes building `b`;
    /// buildings without a herd (or not drawn modelled) give `None`.
    pub fn update<'a>(
        &mut self,
        n: usize,
        dt: f32,
        mut source: impl FnMut(usize) -> Option<Source<'a>>,
    ) {
        self.herds.resize_with(n, Herd::default);
        for b in 0..n {
            let mut herd = std::mem::take(&mut self.herds[b]);
            match source(b) {
                Some(src) if !src.pens.is_empty() => {
                    if herd.donkey != Some(src.donkey) || herd.pens != src.pens {
                        herd = Herd {
                            donkey: Some(src.donkey),
                            pens: src.pens.to_vec(),
                            animals: Vec::new(),
                            views: Vec::new(),
                        };
                    }
                    self.reconcile(&mut herd, &src);
                    self.walk(&mut herd, &src, dt);
                    herd.refresh_views();
                }
                _ => {
                    herd.views.clear();
                    herd = Herd::default();
                }
            }
            self.herds[b] = herd;
        }
    }

    /// Adds, grows and sends off animals so the herd matches the building.
    fn reconcile(&mut self, herd: &mut Herd, src: &Source) {
        let animals = &mut herd.animals;
        let front = Self::front(src.pens);
        // The breeding pair, one in each pen, the back pen first.
        let pair = if src.staffed { 2 } else { 0 };
        let count = |a: &[Animal], r: Role| a.iter().filter(|x| x.role == r).count();
        while count(animals, Role::Pair) > pair {
            let i = animals
                .iter()
                .position(|x| x.role == Role::Pair)
                .expect("counted");
            animals.remove(i);
        }
        while count(animals, Role::Pair) < pair {
            let k = count(animals, Role::Pair);
            let pen = (front + 1 + k) % src.pens.len();
            let a = self.spawn(src, Role::Pair, pen, false);
            animals.push(a);
        }
        // The young one grows through the cycle, and is grown and waiting when it ends.
        match src.progress {
            Some(p) => {
                if let Some(y) = animals.iter_mut().find(|x| x.role == Role::Young) {
                    y.young = p < 0.6;
                } else {
                    let a = self.spawn(src, Role::Young, front, p < 0.6);
                    animals.push(a);
                }
            }
            None => {
                if let Some(y) = animals.iter_mut().find(|x| x.role == Role::Young) {
                    y.role = Role::Waiting;
                    y.young = false;
                }
            }
        }
        // As many grown ones as wait at the building; the rest walk out to the flag.
        while count(animals, Role::Waiting) < src.waiting {
            let a = self.spawn(src, Role::Waiting, front, false);
            animals.push(a);
        }
        while count(animals, Role::Waiting) > src.waiting {
            let i = animals
                .iter()
                .position(|x| x.role == Role::Waiting)
                .expect("counted");
            let a = &mut animals[i];
            let pen = &src.pens[a.pen];
            let (hl, hw, _) = body(src.donkey, false);
            let (ax, along, _) = ranges(pen, hl, hw);
            a.role = Role::Leaving;
            a.rest = 0.0;
            a.path.clear();
            if let Some(gate) = pen.gate.map(Vec2::from) {
                // Along the pen to the gate's end, then out through it.
                let mut lined_up = a.pos;
                lined_up[ax] = gate[ax].clamp(along.0, along.1);
                let mut inside = lined_up;
                inside[1 - ax] = gate[1 - ax].clamp(pen.lo[1 - ax] + hw, pen.hi[1 - ax] - hw);
                // Out of the gap, away from the pen, before heading for the flag.
                let lo: Vec2 = pen.lo.into();
                let hi: Vec2 = pen.hi.into();
                let sides = [
                    (gate.x - lo.x).abs(),
                    (gate.x - hi.x).abs(),
                    (gate.y - lo.y).abs(),
                    (gate.y - hi.y).abs(),
                ];
                let side = (0..4)
                    .min_by(|&i, &j| sides[i].total_cmp(&sides[j]))
                    .expect("four sides");
                let out = [-Vec2::X, Vec2::X, -Vec2::Y, Vec2::Y][side];
                a.path.extend([lined_up, inside, gate, gate + out * 1.5]);
            }
            a.path.push(src.flag);
        }
        while count(animals, Role::Leaving) > MAX_LEAVING {
            let i = animals
                .iter()
                .position(|x| x.role == Role::Leaving)
                .expect("counted");
            animals.remove(i);
        }
    }

    fn walk(&mut self, herd: &mut Herd, src: &Source, dt: f32) {
        let mut animals = std::mem::take(&mut herd.animals);
        for a in &mut animals {
            let (hl, hw, speed) = body(src.donkey, a.young);
            if a.role == Role::Leaving {
                let Some(&next) = a.path.first() else {
                    continue;
                };
                let to = next - a.pos;
                let step = speed * 1.3 * dt;
                if to.length() <= step {
                    a.pos = next;
                    a.path.remove(0);
                } else {
                    a.heading = to.normalize();
                    a.pos += a.heading * step;
                }
                a.phase += dt * speed * 0.9;
                continue;
            }
            if a.rest > 0.0 {
                a.rest -= dt;
                if a.rest <= 0.0 {
                    // Off to somewhere else along the pen, keeping more or less to its lane.
                    let (ax, along, across) = ranges(&src.pens[a.pen], hl, hw);
                    let (r1, r2) = (self.rand(), self.rand());
                    a.goal[ax] = along.0 + (along.1 - along.0) * r1;
                    a.goal[1 - ax] = (a.pos[1 - ax] + (r2 - 0.5) * 1.2).clamp(across.0, across.1);
                    if a.goal[ax] == a.pos[ax] {
                        a.rest = 1.0;
                    }
                }
                continue;
            }
            let to = a.goal - a.pos;
            let step = speed * dt;
            if to.length() <= step {
                a.pos = a.goal;
                let (r1, r2) = (self.rand(), self.rand());
                a.rest = 1.5 + 4.5 * r1;
                if r2 < 0.25 {
                    a.heading = -a.heading;
                }
            } else {
                // Face along the pen (the way it mostly goes), so it never stands across it.
                let (ax, ..) = ranges(&src.pens[a.pen], hl, hw);
                if to[ax].abs() > 1e-3 {
                    a.heading = axis(ax) * to[ax].signum();
                }
                a.pos += to.normalize() * step;
                a.phase += dt * speed * 0.9;
            }
        }
        // Gone once at the flag.
        animals.retain(|a| a.role != Role::Leaving || !a.path.is_empty());
        herd.animals = animals;
    }

    /// The walk's contact pass only needs the feet, heading and size. Their
    /// shadows multiply in any order, so skip the sprite list and its sort.
    pub fn footprints(&self, b: usize) -> impl Iterator<Item = (Vec2, Vec2, bool)> {
        self.herds
            .get(b)
            .into_iter()
            .filter(|herd| herd.donkey.is_some())
            .flat_map(|herd| &herd.animals)
            .map(|a| (a.pos, a.heading, a.young))
    }

    /// Building `b`'s animals, back to front.
    pub fn views(&self, b: usize) -> &[View] {
        let Some(herd) = self.herds.get(b) else {
            return &[];
        };
        if herd.donkey.is_none() {
            return &[];
        }
        &herd.views
    }
}

impl Herd {
    /// Rebuilds the cached views in place, reusing their heap capacity.
    fn refresh_views(&mut self) {
        let Some(donkey) = self.donkey else {
            self.views.clear();
            return;
        };
        let Herd { animals, views, .. } = self;
        views.clear();
        views.extend(animals.iter().map(|a| View {
            pos: a.pos,
            heading: a.heading,
            moving: a.rest <= 0.0 && (a.role == Role::Leaving || a.pos != a.goal),
            phase: a.phase,
            young: a.young,
            donkey,
        }));
        views.sort_by(|a, b| (a.pos.x + a.pos.y).total_cmp(&(b.pos.x + b.pos.y)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The donkey breeder's paddock (with the gate) and the pen behind, as in `models`.
    fn pens() -> Vec<Pen> {
        let m = |p: [f32; 2]| [p[0] + 2.0, p[1] + 2.0];
        vec![
            Pen {
                lo: m([2.0, 11.0]),
                hi: m([13.0, 16.0]),
                gate: Some(m([10.0, 16.5])),
            },
            Pen {
                lo: m([12.0, 2.0]),
                hi: m([16.0, 10.0]),
                gate: None,
            },
        ]
    }

    fn step(
        h: &mut Herds,
        pens: &[Pen],
        staffed: bool,
        progress: Option<f32>,
        waiting: usize,
        dt: f32,
    ) {
        h.update(1, dt, |_| {
            Some(Source {
                donkey: true,
                pens,
                flag: vec2(30.0, 19.0),
                staffed,
                progress,
                waiting,
            })
        });
    }

    fn roles(h: &Herds) -> Vec<Role> {
        let mut r: Vec<Role> = h.herds[0].animals.iter().map(|a| a.role).collect();
        r.sort_by_key(|r| *r as u8);
        r
    }

    #[test]
    fn views_are_empty_before_the_first_update_and_sorted_back_to_front() {
        let pens = pens();
        let mut h = Herds::default();
        assert!(h.views(0).is_empty());
        step(&mut h, &pens, true, None, 2, 0.1);
        let views = h.views(0);
        assert_eq!(views.len(), h.herds[0].animals.len());
        assert!(views.len() >= 2);
        for pair in views.windows(2) {
            assert!(
                (pair[0].pos.x + pair[0].pos.y).total_cmp(&(pair[1].pos.x + pair[1].pos.y))
                    != std::cmp::Ordering::Greater
            );
        }
        assert!(h.views(1).is_empty());
        h.clear();
        assert!(h.views(0).is_empty());
    }

    #[test]
    fn contact_anchors_follow_the_same_animals_as_the_sprites() {
        let mut h = Herds::default();
        assert_eq!(h.footprints(0).count(), 0);
        let pens = pens();
        for progress in [Some(0.1), Some(0.8), None] {
            step(&mut h, &pens, true, progress, 0, 0.1);
            let mut footprints: Vec<_> = h.footprints(0).collect();
            for a in h.views(0) {
                let i = footprints
                    .iter()
                    .position(|&p| p == (a.pos, a.heading, a.young))
                    .unwrap();
                footprints.swap_remove(i);
            }
            assert!(footprints.is_empty());
        }
    }

    #[test]
    fn a_young_one_grows_through_the_cycle_and_walks_out_to_the_flag() {
        let pens = pens();
        let mut h = Herds::default();
        step(&mut h, &pens, true, None, 0, 0.1);
        assert_eq!(roles(&h), [Role::Pair, Role::Pair]);
        // A foal while the cycle runs, grown in its last part.
        step(&mut h, &pens, true, Some(0.1), 0, 0.1);
        let young = |h: &Herds| {
            h.herds[0]
                .animals
                .iter()
                .find(|a| a.role == Role::Young)
                .map(|a| a.young)
        };
        assert_eq!(young(&h), Some(true));
        step(&mut h, &pens, true, Some(0.8), 0, 0.1);
        assert_eq!(young(&h), Some(false));
        // Done and waiting while the flag is full.
        step(&mut h, &pens, true, None, 1, 0.1);
        assert_eq!(roles(&h), [Role::Pair, Role::Pair, Role::Waiting]);
        // Handed to the flag: it walks out through the gate and is gone at the flag.
        step(&mut h, &pens, true, None, 0, 0.1);
        assert_eq!(roles(&h), [Role::Pair, Role::Pair, Role::Leaving]);
        let leaving = h.herds[0]
            .animals
            .iter()
            .find(|a| a.role == Role::Leaving)
            .expect("leaving");
        assert_eq!(*leaving.path.last().expect("a path"), vec2(30.0, 19.0));
        assert!(
            leaving.path.contains(&vec2(12.0, 18.5)),
            "not through the gate: {:?}",
            leaving.path
        );
        for _ in 0..400 {
            step(&mut h, &pens, true, None, 0, 0.1);
        }
        assert_eq!(roles(&h), [Role::Pair, Role::Pair]);
    }

    #[test]
    fn animals_stay_in_their_pens_and_the_pair_goes_with_the_keeper() {
        let pens = pens();
        let mut h = Herds::default();
        for i in 0..2000 {
            step(&mut h, &pens, true, Some((i % 100) as f32 / 100.0), 2, 0.05);
            for a in &h.herds[0].animals {
                let p = &pens[a.pen];
                let inside = a.pos.x >= p.lo[0]
                    && a.pos.x <= p.hi[0]
                    && a.pos.y >= p.lo[1]
                    && a.pos.y <= p.hi[1];
                assert!(inside, "{:?} out of its pen at {}", a.role, a.pos);
            }
        }
        step(&mut h, &pens, false, None, 0, 0.1);
        assert!(
            roles(&h).iter().all(|r| *r == Role::Leaving),
            "{:?}",
            roles(&h)
        );
    }

    /// The breeding pair in the live donkey breeder's own pens walks about, the pen behind
    /// included (it once was too short for a grown donkey, which stood at its spawn).
    #[test]
    fn the_pair_walks_in_the_live_breeders_pens() {
        let u = crate::live3d::animals::HERD_UNIT;
        let pens: Vec<Pen> = crate::live3d::donkeys::model()
            .pens
            .iter()
            .map(|p| Pen {
                lo: p.lo.map(|c| c / u),
                hi: p.hi.map(|c| c / u),
                gate: p.gate.map(|g| g.map(|c| c / u)),
            })
            .collect();
        let mut h = Herds::default();
        step(&mut h, &pens, true, None, 0, 0.1);
        let start: Vec<Vec2> = h.herds[0].animals.iter().map(|a| a.pos).collect();
        let mut moved = vec![0.0f32; start.len()];
        for _ in 0..1200 {
            step(&mut h, &pens, true, None, 0, 0.1);
            for (m, (a, s)) in moved.iter_mut().zip(h.herds[0].animals.iter().zip(&start)) {
                *m = m.max(a.pos.distance(*s));
            }
        }
        for (a, m) in h.herds[0].animals.iter().zip(&moved) {
            assert!(
                *m > 0.5,
                "the donkey in pen {} moved only {m} in 120 s",
                a.pen
            );
        }
    }

    #[test]
    fn another_pen_layout_starts_the_herd_afresh_inside_it() {
        let mut h = Herds::default();
        step(&mut h, &pens(), true, None, 1, 0.1);
        // A different layout, with pens elsewhere and the gate on the other side.
        let moved: Vec<Pen> = pens()
            .iter()
            .rev()
            .map(|p| Pen {
                lo: [p.lo[0] - 9.0, p.lo[1] - 9.0],
                hi: [p.hi[0] - 9.0, p.hi[1] - 9.0],
                gate: if p.gate.is_some() {
                    None
                } else {
                    Some([p.hi[0] - 11.0, p.hi[1] - 8.5])
                },
            })
            .collect();
        step(&mut h, &moved, true, None, 1, 0.1);
        assert_eq!(roles(&h), [Role::Pair, Role::Pair, Role::Waiting]);
        for a in &h.herds[0].animals {
            let p = &moved[a.pen];
            let inside = a.pos.x >= p.lo[0]
                && a.pos.x <= p.hi[0]
                && a.pos.y >= p.lo[1]
                && a.pos.y <= p.hi[1];
            assert!(inside, "{:?} outside the new pens at {}", a.role, a.pos);
        }
    }
}
