//! Command-line options shared by the native executable and the browser query.

use std::{iter::Peekable, num::NonZeroU32};

use sim::{BuildingKind, World, scenario::Scenario};

pub const HELP: &str = "Roadfolk — road-economy POC
Usage: roadfolk [OPTIONS]

Game:
  -h, --help             Show this help
  --demo [NAME]          Start with a built demo (economy, disconnected, long-road,
                         bottleneck, shortage; default: economy)
  --seed TEXT            Start on a map seeded by a number or word
  --map-size N           Start on an N×N map: 64, 96 or 128 (default: 64)
  --continue             Load the most recent save
  --menu PAGE            Open main, demos, new, load, save (in a game), or options
  --walk                 Start in first person
  --look-at forest|X,Y   Aim at the woods or a map node before entering the walk
  --look-up DEGREES      Tilt the walk's first view up (negative: down)
  --circle DEG[,STEPS]   Walk the first view round the spot it faces (180: from behind),
                         STEPS nodes away from it
  --warmup TICKS         Advance the simulation before drawing
  --palette              Open the build palette
  --stock                Open the stock panel
  --ui-scale SCALE       Set the initial display scale
  --zoom ZOOM            Set the initial zoom (also used by lineups)

Art review:
  --lineup               Show live models beside their illustrations
  --nature               Show nature in the lineup instead of buildings
  --kinds KIND,...       Filter the lineup by building kind (e.g. Bakery,Well)
  --dig-stage T,S        Put a dig beside every ruin, on tier T (1-3) at stage S
                         (1 pegs, 2 shoring, 3 find, 4 signed)
  --debug-parts          Draw model parts in flat colours
  --tune [FILE]          Re-read the art knobs from FILE (default: assets/tune.txt) as it changes

Native:
  --headless             Print a simulation report without opening a window
  --minutes N            Set report length in game minutes (default: 20)
  --size WIDTHxHEIGHT    Set the window size (default: 1280x800; min: 320x240)
  --max-fps N            Cap the frame rate
  --screenshot FILE      Write a PNG and exit
  --screenshot-frame N   Capture on frame N (default: 10; after any walk test)
  --walk-test            Run the first-person construction test and exit
  --portal-test          Finish a distant dig, then travel from HQ to its portal and back
  --dig-test             Run the dig test (find a ruin on foot, stake a dig, finish its first tier) and exit
  --walk-lineup DIR      Write four views of each building (or --nature, --ruins) and exit
  --turntable N          With --walk-lineup DIR, capture a full turn in 4 to 120 steps
                         Choose --kinds KIND,... for buildings or --animals for walk animals
  --animals              Capture the herds, pack donkey and deer in isolation with --turntable
  --sculpts              With --animals, show the 3D source even for sprite-based animals
  --ruins [NAME,...]     With --walk-lineup: each ruin beside its painting, and from four sides;
                         names (e.g. watchtower) keep only the ruins whose slug contains one
  --visible              Use a normal window instead of Xvfb for captures";

#[derive(Debug, PartialEq, Eq)]
pub enum LookAt {
    Forest,
    Node(u32, u32),
}

pub struct Args {
    pub help: bool,
    pub seed: Option<String>,
    /// `--map-size`: the side of a new game's map, one of [`World::MAP_SIZES`].
    pub map_size: Option<u32>,
    pub demo: Option<Scenario>,
    pub resume: bool,
    pub menu: Option<String>,
    pub walk: bool,
    pub walk_test: bool,
    /// With `walk_test`: run the dig scenario instead of the construction one.
    pub dig_test: bool,
    pub portal_test: bool,
    pub walk_lineup: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    pub turntable: Option<u32>,
    #[cfg(not(target_arch = "wasm32"))]
    pub animals: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub sculpts: bool,
    pub look_at: Option<LookAt>,
    pub warmup: u64,
    pub screenshot: Option<String>,
    pub screenshot_frame: u32,
    pub ui_scale: Option<f32>,
    pub zoom: Option<f32>,
    pub palette: bool,
    pub lineup: bool,
    pub nature: bool,
    pub ruins: bool,
    /// With `--ruins`: keep only ruins whose slug contains one of these (all when empty).
    pub ruin_names: Vec<String>,
    pub stock: bool,
    pub headless: bool,
    pub minutes: u32,
    pub size: (i32, i32),
    pub max_fps: Option<NonZeroU32>,
    pub visible: bool,
    pub kinds: Vec<BuildingKind>,
    pub debug_parts: bool,
    /// The tier (1..=3) and the stage (0..4) of `--dig-stage`.
    pub dig_stage: Option<(u8, usize)>,
    pub tune: Option<String>,
    pub look_up: Option<f32>,
    pub circle: Option<(f32, Option<f32>)>,
}

impl Args {
    /// Keep valid options even if another option fails, so a browser URL can still open the game.
    pub fn parse(input: impl IntoIterator<Item = String>) -> (Self, Vec<String>) {
        let mut args = Self {
            help: false,
            seed: None,
            map_size: None,
            demo: None,
            resume: false,
            menu: None,
            walk: false,
            walk_test: false,
            dig_test: false,
            portal_test: false,
            walk_lineup: None,
            #[cfg(not(target_arch = "wasm32"))]
            turntable: None,
            #[cfg(not(target_arch = "wasm32"))]
            animals: false,
            #[cfg(not(target_arch = "wasm32"))]
            sculpts: false,
            look_at: None,
            warmup: 0,
            screenshot: None,
            screenshot_frame: 10,
            ui_scale: None,
            zoom: None,
            palette: false,
            lineup: false,
            nature: false,
            ruins: false,
            ruin_names: Vec::new(),
            stock: false,
            headless: false,
            minutes: 20,
            size: (1280, 800),
            max_fps: None,
            visible: false,
            kinds: Vec::new(),
            debug_parts: false,
            dig_stage: None,
            tune: None,
            look_up: None,
            circle: None,
        };
        let mut errors = Vec::new();
        let mut it = input.into_iter().peekable();
        while let Some(flag) = it.next() {
            if let Err(e) = args.apply(&flag, &mut it) {
                errors.push(e);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if args.sculpts && !args.animals {
            errors.push("--sculpts requires --animals".into());
        } else if args.animals
            && (args.turntable.is_none() || args.debug_parts || !args.kinds.is_empty())
        {
            errors.push("--animals needs --turntable without --kinds or --debug-parts".into());
        } else if args.turntable.is_some()
            && (args.walk_lineup.is_none()
                || (!args.animals && args.kinds.is_empty())
                || args.nature
                || args.ruins
                || args.lineup
                || args.headless
                || args.screenshot.is_some())
        {
            errors.push("--turntable requires --walk-lineup DIR with --kinds or --animals and no other capture modes".into());
        }
        if args.walk_test {
            if args.headless || args.lineup || args.walk_lineup.is_some() {
                errors.push(
                    "--walk-test, --dig-test and --portal-test cannot run with --headless, --lineup or --walk-lineup".into(),
                );
            }
            args.seed.get_or_insert_with(|| "7".into());
        }
        if args.menu.as_deref() == Some("save")
            && !(args.resume
                || args.walk
                || args.demo.is_some()
                || args.seed.is_some()
                || args.warmup > 0)
        {
            errors.push("--menu save requires a game (e.g. --demo, --seed or --continue)".into());
            args.menu = None;
        }
        if args.resume && args.map_size.take().is_some() {
            errors.push("--map-size starts a new game; --continue keeps the save's map".into());
        }
        if let Some(LookAt::Node(x, y)) = args.look_at {
            let size = args.map_size.unwrap_or(World::DEFAULT_MAP_SIZE);
            if !args.resume && x.max(y) >= size {
                errors.push(format!("--look-at: X,Y must be on the {size}x{size} map"));
                args.look_at = None;
            }
        }
        (args, errors)
    }

    fn apply(
        &mut self,
        flag: &str,
        it: &mut Peekable<impl Iterator<Item = String>>,
    ) -> Result<(), String> {
        let mut value = || {
            it.next_if(|v| !v.starts_with("--") && v != "-h")
                .filter(|v| !v.trim().is_empty())
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        let bad = |expected| format!("{flag} wants {expected}");
        let positive_finite = |text: String| {
            text.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        match flag {
            "-h" | "--help" => self.help = true,
            "--seed" => self.seed = Some(value()?),
            "--map-size" => {
                let size = value()?
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n| World::MAP_SIZES.contains(n));
                self.map_size = Some(size.ok_or_else(|| bad("one of: 64, 96, 128"))?);
            }
            "--walk" => self.walk = true,
            "--look-at" => {
                self.look_at = Some(match value()?.as_str() {
                    "forest" => LookAt::Forest,
                    xy => {
                        let (x, y) = xy
                            .split_once(',')
                            .and_then(|(x, y)| {
                                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
                            })
                            .ok_or_else(|| bad("forest or X,Y on the map"))?;
                        LookAt::Node(x, y)
                    }
                });
            }
            "--demo" => {
                self.demo = Some(match it.next_if(|v| !v.starts_with("--") && v != "-h") {
                    Some(name) => Scenario::parse(&name).ok_or_else(|| {
                        bad("one of: economy, disconnected, long-road, bottleneck, shortage")
                    })?,
                    None => Scenario::Economy,
                });
            }
            "--continue" => self.resume = true,
            "--menu" => {
                let page = value()?;
                if !matches!(
                    page.as_str(),
                    "main" | "demos" | "new" | "load" | "save" | "options"
                ) {
                    return Err(bad("one of: main, demos, new, load, save, options"));
                }
                self.menu = Some(page);
            }
            "--warmup" => {
                self.warmup = value()?.parse().map_err(|_| bad("a nonnegative integer"))?
            }
            "--ui-scale" => {
                self.ui_scale =
                    Some(positive_finite(value()?).ok_or_else(|| bad("a finite positive number"))?)
            }
            "--zoom" => {
                self.zoom =
                    Some(positive_finite(value()?).ok_or_else(|| bad("a finite positive number"))?)
            }
            "--palette" => self.palette = true,
            "--lineup" => self.lineup = true,
            "--nature" => self.nature = true,
            "--ruins" => {
                self.ruins = true;
                if let Some(names) = it.next_if(|v| !v.starts_with("--") && v != "-h") {
                    self.ruin_names.extend(
                        names
                            .split(',')
                            .map(|n| n.trim().to_lowercase())
                            .filter(|n| !n.is_empty()),
                    );
                }
            }
            "--debug-parts" => self.debug_parts = true,
            "--dig-stage" => {
                self.dig_stage = Some(
                    value()?
                        .split_once(',')
                        .and_then(|(t, s)| Some((t.trim().parse().ok()?, s.trim().parse().ok()?)))
                        .filter(|(t, s)| (1..=3).contains(t) && (1..=4).contains(s))
                        .map(|(t, s): (u8, usize)| (t, s - 1))
                        .ok_or_else(|| bad("a tier from 1 to 3 and a stage from 1 to 4"))?,
                );
            }
            // In the browser the page does the watching (`?tune`), so the value is only native's.
            "--tune" => {
                self.tune = Some(
                    it.next_if(|v| !v.starts_with("--") && v != "-h")
                        .unwrap_or_else(|| "assets/tune.txt".into()),
                )
            }
            "--look-up" => {
                self.look_up = Some(
                    value()?
                        .trim()
                        .parse::<f32>()
                        .ok()
                        .filter(|v| v.is_finite() && v.abs() <= 80.0)
                        .ok_or_else(|| bad("degrees from -80 to 80"))?,
                )
            }
            "--circle" => {
                let v = value()?;
                let (deg, steps) = v
                    .split_once(',')
                    .map_or((v.as_str(), None), |(d, s)| (d, Some(s)));
                let deg = deg
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && v.abs() <= 360.0);
                let steps = steps.map(|s| {
                    s.trim()
                        .parse::<f32>()
                        .ok()
                        .filter(|v| (0.5..=30.0).contains(v))
                });
                match (deg, steps) {
                    (Some(deg), None) => self.circle = Some((deg, None)),
                    (Some(deg), Some(Some(steps))) => self.circle = Some((deg, Some(steps))),
                    _ => {
                        return Err(bad(
                            "degrees from -360 to 360, then optionally ,steps from 0.5 to 30",
                        ));
                    }
                }
            }
            "--stock" => self.stock = true,
            #[cfg(not(target_arch = "wasm32"))]
            "--size" => {
                let size = value()?;
                self.size = size
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|&(w, h)| w >= 320 && h >= 240)
                    .ok_or_else(|| bad("WIDTHxHEIGHT, at least 320x240"))?;
            }
            "--kinds" => {
                let kinds = value()?
                    .split(',')
                    .map(|name| {
                        BuildingKind::ALL
                            .into_iter()
                            .find(|k| format!("{k:?}").eq_ignore_ascii_case(name.trim()))
                            .ok_or_else(|| format!("--kinds: no building kind {name:?}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                self.kinds.extend(kinds);
            }
            // File output, smoke test and text report are only useful on native builds.
            #[cfg(not(target_arch = "wasm32"))]
            "--walk-lineup" => {
                self.walk_lineup = Some(value()?);
                self.walk = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--animals" => self.animals = true,
            #[cfg(not(target_arch = "wasm32"))]
            "--sculpts" => self.sculpts = true,
            #[cfg(not(target_arch = "wasm32"))]
            "--turntable" => {
                self.turntable = Some(
                    value()?
                        .parse()
                        .ok()
                        .filter(|v| (4..=120).contains(v))
                        .ok_or_else(|| bad("a frame count from 4 to 120"))?,
                );
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--walk-test" => {
                self.walk_test = true;
                self.walk = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--dig-test" | "--portal-test" => {
                self.portal_test = flag == "--portal-test";
                self.walk_test = true;
                self.dig_test = true;
                self.walk = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--screenshot" => self.screenshot = Some(value()?),
            #[cfg(not(target_arch = "wasm32"))]
            "--screenshot-frame" => {
                self.screenshot_frame = value()?
                    .parse::<NonZeroU32>()
                    .map_err(|_| bad("a positive integer"))?
                    .get();
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--headless" => self.headless = true,
            #[cfg(not(target_arch = "wasm32"))]
            "--minutes" => {
                self.minutes = value()?.parse().map_err(|_| bad("a nonnegative integer"))?
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--max-fps" => {
                self.max_fps = Some(value()?.parse().map_err(|_| bad("a positive integer"))?)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "--visible" => self.visible = true,
            _ => return Err(format!("unknown argument {flag:?}")),
        }
        Ok(())
    }
}

/// Natively, report argument errors before returning to the shell. In the browser, warn and
/// continue: stderr has no visible destination on wasm32-unknown-unknown.
pub fn report_errors(errors: &[String]) {
    if errors.is_empty() {
        return;
    }
    for e in errors {
        #[cfg(not(target_arch = "wasm32"))]
        eprintln!("{e}");
        #[cfg(target_arch = "wasm32")]
        macroquad::logging::warn!("{e}");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        eprintln!("Try --help for usage.");
        std::process::exit(2);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn parse(flags: &str) -> (Args, Vec<String>) {
        Args::parse(flags.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn accepts_help_and_valid_options() {
        let (args, errors) = parse(
            "--help --seed meadow --demo --menu save --look-at 63,0 --size 1600x1000 --kinds mill,Well --zoom 6 --ruins Watchtower,ring --lineup --circle 180,8",
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert!(args.help && args.demo == Some(Scenario::Economy));
        assert_eq!(args.look_at, Some(LookAt::Node(63, 0)));
        assert_eq!(args.size, (1600, 1000));
        assert_eq!(args.kinds, [BuildingKind::Mill, BuildingKind::Well]);
        assert_eq!(args.zoom, Some(6.0));
        assert!(args.ruins && args.lineup);
        assert_eq!(args.ruin_names, ["watchtower", "ring"]);
        assert_eq!(args.circle, Some((180.0, Some(8.0))));
        assert_eq!(args.map_size, None);

        let (args, errors) = parse("--map-size 128 --look-at 100,127");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            (args.map_size, args.look_at),
            (Some(128), Some(LookAt::Node(100, 127)))
        );

        let (args, errors) = parse("--dig-stage 3,1 --walk");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(args.dig_stage, Some((3, 0)));

        let (args, errors) = parse("--demo bottleneck --walk --menu demos");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(args.demo, Some(Scenario::Bottleneck));
        assert!(args.walk);
        assert_eq!(args.menu.as_deref(), Some("demos"));
    }

    #[test]
    fn reports_bad_values_and_keeps_later_flags() {
        for (flag, value) in [
            ("--minuets", ""),
            ("--minutes", "no"),
            ("--warmup", "-1"),
            ("--screenshot-frame", "0"),
            ("--max-fps", "0"),
            ("--size", "319x240"),
            ("--ui-scale", "inf"),
            ("--zoom", "NaN"),
            ("--circle", "400"),
            ("--circle", "90,0"),
            ("--menu", "foo"),
            ("--menu", "save"),
            ("--demo", "unknown"),
            ("--dig-stage", "4,1"),
            ("--dig-stage", "1,0"),
            ("--kinds", "Mill,Wrong"),
            ("--look-at", "bad"),
            ("--look-at", "64,0"),
            ("--map-size", "100"),
            ("--map-size", "big"),
            ("--map-size", ""),
            ("--seed", ""),
            ("--screenshot", ""),
            ("--walk-lineup", ""),
        ] {
            let (args, errors) = parse(&format!("{flag} {value} --stock"));
            assert_eq!(errors.len(), 1, "{flag} {value}: {errors:?}");
            assert!(errors[0].contains(flag), "{errors:?}");
            assert!(args.stock);
            assert!(args.kinds.is_empty());
        }
    }

    #[test]
    fn map_size_is_for_new_games_and_bounds_look_at() {
        let (args, errors) = parse("--map-size 96 --look-at 96,0 --stock");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("--look-at") && args.look_at.is_none() && args.stock);
        let (args, errors) = parse("--continue --map-size 96");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("--map-size") && args.map_size.is_none() && args.resume);
    }

    #[test]
    fn turntable_is_a_bounded_model_capture() {
        let flags = "--walk-lineup frames --kinds Well,Mill";
        for n in [4, 24, 120] {
            let (args, errors) = parse(&format!("--turntable {n} {flags}"));
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(args.turntable, Some(n));
        }
        for suffix in [
            "3",
            "121",
            "NaN",
            "4 --nature",
            "5 --ruins",
            "6 --lineup",
            "8 --headless",
            "8 --screenshot foo.png",
        ] {
            let (_, errors) = parse(&format!("{flags} --turntable {suffix}"));
            assert_eq!(errors.len(), 1);
            assert!(errors[0].contains("--turntable"));
        }
        for missing in ["--walk-lineup dir", "--kinds Well", ""] {
            assert_eq!(parse(&format!("--turntable 8 {missing}")).1.len(), 1);
        }
        let animals = "--walk-lineup dir --animals --turntable 8";
        let (args, errors) = parse(animals);
        assert!(args.animals && !args.sculpts && errors.is_empty());
        let (source, errors) = parse(&format!("{animals} --sculpts"));
        assert!(source.animals && source.sculpts && errors.is_empty());
        for command in [
            "--sculpts",
            "--sculpts --turntable 8 --walk-lineup dir --kinds Well",
        ] {
            let (_, errors) = parse(command);
            assert_eq!(errors, ["--sculpts requires --animals"]);
        }
        for conflict in ["--kinds Well", "--ruins", "--debug-parts", "--nature"] {
            assert_eq!(parse(&format!("{animals} {conflict}")).1.len(), 1);
        }
        assert_eq!(parse("--walk-lineup dir --animals").1.len(), 1);
    }

    #[test]
    fn walk_test_cannot_be_bypassed_by_another_mode() {
        for mode in ["--headless", "--lineup", "--walk-lineup dir"] {
            assert_eq!(parse(&format!("--walk-test {mode}")).1.len(), 1);
            assert_eq!(parse(&format!("--dig-test {mode}")).1.len(), 1);
        }
        let (args, errors) = parse("--dig-test");
        assert!(errors.is_empty() && args.walk_test && args.dig_test && args.walk);
        assert_eq!(args.seed.as_deref(), Some("7"));
    }
}
