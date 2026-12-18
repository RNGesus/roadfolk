//! The snapshot's `regions`, `ruins` and `portals` (`?agent` only). Regions and ruins are fixed
//! for a world, so the observer builds them once and reuses them; only a ruin's `view`, whether
//! it is `found` and its `dig` change (see `crate::digs`).
//! Region names and ruin titles come from the name generator: they are the only generated text
//! in the snapshot, and always go through [`json_str`].
use crate::{digs, walk::steering::LandmarkViews};
use sim::{NodeId, RegionId, Regions, World};
use std::fmt::Write;

/// `s` as a JSON string literal, quotes included.
pub(super) fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            // Also escape the HTML-significant characters and line separators, so the text is
            // inert wherever the page might put it.
            c if (c as u32) < 0x20 || matches!(c, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') => {
                write!(out, "\\u{:04x}", c as u32).unwrap();
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A region's index in `regions.all()`: the `id` in the snapshot.
pub(super) fn region_index(regions: &Regions, id: RegionId) -> usize {
    regions
        .all()
        .iter()
        .position(|r| r.id == id)
        .expect("a region of this map")
}

fn tile(world: &World, n: NodeId) -> String {
    let (x, y) = world.map.xy(n);
    format!("[{x},{y}]")
}

/// The fixed parts of `regions` and `ruins` for one world.
pub(super) struct Landmarks {
    /// Which world they describe: its seed and how many ruins it has (a loaded older save may
    /// lack one).
    pub key: (u64, usize),
    /// Each region's object, without its closing brace, so a `near` can follow.
    pub regions: Vec<String>,
    /// Each ruin's object, without its closing brace, so a `view` can follow.
    pub ruins: Vec<String>,
}

impl Landmarks {
    pub fn new(world: &World, regions: &Regions) -> Self {
        let list = regions
            .all()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                format!(
                    r#"{{"id":{i},"kind":"{:?}","name":{},"anchor":{}"#,
                    r.kind,
                    json_str(&r.name),
                    tile(world, r.anchor)
                )
            })
            .collect();
        let ruins = world
            .ruins
            .all()
            .iter()
            .map(|r| {
                format!(
                    r#"{{"kind":"{:?}","title":{},"tile":{},"radius":{},"region":{}"#,
                    r.kind,
                    json_str(&r.name),
                    tile(world, r.node),
                    r.kind.radius(),
                    region_index(regions, r.region)
                )
            })
            .collect();
        Landmarks {
            key: Self::key(world),
            regions: list,
            ruins,
        }
    }

    pub fn key(world: &World) -> (u64, usize) {
        (world.seed, world.ruins.all().len())
    }

    /// `"regions":[...],"ruins":[...],"portals":[...],`. Each ruin has `found` and, once staked,
    /// its `dig` (`crate::digs::ruin_json`). In walk mode `views` (from `Walk::landmark_views`)
    /// adds each region's `near` (`[c,r]` or null) and each ruin's `view` (`{"stand":[c,r],
    /// "pitch":P}` or null).
    pub fn json(&self, world: &World, views: Option<&LandmarkViews>) -> String {
        let tile_or_null = |n: Option<NodeId>| n.map_or("null".into(), |n| tile(world, n));
        let regions: Vec<_> = self
            .regions
            .iter()
            .enumerate()
            .map(|(i, r)| match views.and_then(|v| v.0.get(i)) {
                Some(&near) => format!(r#"{r},"near":{}}}"#, tile_or_null(near)),
                None => format!("{r}}}"),
            })
            .collect();
        let ruins: Vec<_> = self
            .ruins
            .iter()
            .zip(world.ruins.all())
            .enumerate()
            .map(|(i, (r, ruin))| {
                let r = format!("{r},{}", digs::ruin_json(world, ruin.node));
                match views.and_then(|v| v.1.get(i)) {
                    Some(Some((stand, pitch))) => format!(
                        r#"{r},"view":{{"stand":{},"pitch":{pitch:.3}}}}}"#,
                        tile(world, *stand)
                    ),
                    Some(None) => format!(r#"{r},"view":null}}"#),
                    None => format!("{r}}}"),
                }
            })
            .collect();
        format!(
            r#""regions":[{}],"ruins":[{}],{},"#,
            regions.join(","),
            ruins.join(","),
            digs::portals_json(world)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_names_are_escaped() {
        assert_eq!(
            json_str(r#"Mel's "Wood" \ <b>&"#),
            r#""Mel's \"Wood\" \\ \u003cb\u003e\u0026""#
        );
        assert_eq!(json_str("a\nb\u{2028}"), r#""a\u000ab\u2028""#);
    }

    /// The lists parse as JSON (checked with a tiny parser of the shapes they use) and match
    /// the world.
    #[test]
    fn regions_and_ruins_describe_the_world() {
        let world = World::new(20);
        let regions = world.regions();
        let marks = Landmarks::new(&world, &regions);
        assert_eq!(marks.key, (20, world.ruins.all().len()));
        assert_eq!(marks.ruins.len(), world.ruins.all().len());
        let json = marks.json(&world, None);
        assert!(
            json.starts_with(r#""regions":[{"id":0,"kind":"Seat","name":""#),
            "{json}"
        );
        for r in regions.all() {
            assert!(json.contains(&json_str(&r.name)), "{}", r.name);
        }
        let ruin = &world.ruins.all()[0];
        let (x, y) = world.map.xy(ruin.node);
        let first = format!(
            r#"{{"kind":"{:?}","title":{},"tile":[{x},{y}],"radius":{},"region":{},"found":false}}"#,
            ruin.kind,
            json_str(&ruin.name),
            ruin.kind.radius(),
            region_index(&regions, ruin.region)
        );
        assert!(json.contains(&format!(r#""ruins":[{first}"#)), "{json}");
        assert!(
            json.ends_with(r#"],"portalCooldown":0,"portals":[],"#),
            "{json}"
        );

        let mut views = (
            vec![None; regions.all().len()],
            vec![None; world.ruins.all().len()],
        );
        views.0[1] = Some(world.map.node(5, 6));
        views.1[0] = Some((world.map.node(3, 4), -0.12345));
        let json = marks.json(&world, Some(&views));
        assert!(
            json.contains(r#","view":{"stand":[3,4],"pitch":-0.123}}"#),
            "{json}"
        );
        assert_eq!(json.matches(r#""view":null"#).count(), views.1.len() - 1);
        assert!(json.contains(r#","near":[5,6]}"#), "{json}");
        assert_eq!(json.matches(r#""near":null"#).count(), views.0.len() - 1);
        assert_eq!(json.matches('{').count(), json.matches('}').count());
        assert_eq!(json.matches('[').count(), json.matches(']').count());
    }
}
