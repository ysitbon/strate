//! Command line.

use std::path::PathBuf;

use district_demo::Layout;

use crate::dissolve::Paint;
use crate::occlusion::Masking;
use crate::partitions::{InteriorWalls, Policy};
use crate::spots::Tour;
use crate::transition::Pattern;

const USAGE: &str = "usage: strate-sandbox [--layout LAYOUT] [--occlusion off|legacy|dissolve|hybrid|removal|cone] \
                     [--transition grain|patches|frayed] \
                     [--paint mask|protected|candidates] \
                     [--interior-walls dynamic|fixed|fixed-low] [--interior-wall-height METERS] \
                     [--size WIDTHxHEIGHT] [--azimuth DEGREES] [--zoom METERS] \
                     [--replay REPORT] [--everywhere] [--share N/M] [--any-order] [--clip NAME] [--clean] \
                     [--capture DIR | --record DIR | --still DIR | --sweep DIR | --bench | --bench-walk]";

/// Heights that make sense between a parapet and a storey, in meters.
const INTERIOR_HEIGHTS: std::ops::RangeInclusive<f32> = 0.5..=3.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Run {
    #[default]
    Play,
    /// Saves the reference views as images, then exits.
    Capture(PathBuf),
    /// Saves short scripted sequences as numbered images, then exits.
    Record(PathBuf),
    /// Stands still in many places, compares consecutive images, then exits.
    Still(PathBuf),
    /// Walks slowly, stops, and turns back in the same places, compares images, then exits.
    Sweep(PathBuf),
    /// Runs the measured scenarios, prints the results, then exits.
    Bench {
        /// Only stands still and walks.
        short: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub run: Run,
    /// Which authored scene to open.
    pub layout: Layout,
    /// How obstructions give way at launch.
    pub masking: Masking,
    /// How masses disappear.
    pub pattern: Pattern,
    /// Diagnostic view drawn on top of the scene.
    pub paint: Paint,
    /// How high the walls between rooms stay. It replaces the choice of a replayed report.
    pub walls: Option<InteriorWalls>,
    /// Side of the player camera at launch, in degrees. It replaces the original one.
    pub azimuth: Option<f32>,
    /// Distance of the player camera at launch, in meters. It replaces that of the framing.
    pub zoom: Option<f32>,
    /// Exact size in pixels, whatever the scale of the display.
    pub size: Option<[u32; 2]>,
    /// Defect report to start from: a file, or the folder that holds it. It sets the layout.
    pub replay: Option<PathBuf>,
    /// Places visited by `--still` and `--sweep`.
    pub tour: Tour,
    /// Lets the GPU choose the drawing order, which then varies from one image to the next.
    /// Whatever flickers only then is made of surfaces at one depth.
    pub any_order: bool,
    /// Sequences saved by `--record`: those whose name contains this. All of them by default.
    pub clip: String,
    /// Draws no text over the picture.
    pub clean: bool,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            run: Run::Play,
            layout: Layout::default(),
            masking: Masking::Hybrid,
            pattern: Pattern::default(),
            paint: Paint::Nothing,
            walls: None,
            azimuth: None,
            zoom: None,
            size: None,
            replay: None,
            tour: Tour::default(),
            any_order: false,
            clip: String::new(),
            clean: false,
        };
        let mut layout_asked = false;
        while let Some(argument) = args.next() {
            let run = match argument.as_str() {
                "--layout" => {
                    layout_asked = true;
                    let layout = args.next().and_then(|name| Layout::named(&name));
                    options.layout = layout.ok_or_else(|| {
                        let known = Layout::ALL.map(Layout::name).join("|");
                        format!("--layout needs {known}\n{USAGE}")
                    })?;
                    continue;
                }
                "--occlusion" => {
                    options.masking = match args.next().as_deref() {
                        Some("off") => Masking::Off,
                        Some("legacy") => Masking::Legacy,
                        Some("dissolve") => Masking::Dissolve,
                        Some("hybrid") => Masking::Hybrid,
                        Some("removal") => Masking::Removal,
                        Some("cone") => Masking::Cone,
                        _ => return Err(format!("--occlusion needs a mode\n{USAGE}")),
                    };
                    continue;
                }
                "--transition" => {
                    let pattern = args.next().and_then(|name| Pattern::named(&name));
                    options.pattern =
                        pattern.ok_or(format!("--transition needs a pattern\n{USAGE}"))?;
                    continue;
                }
                "--paint" => {
                    let paint = args.next().and_then(|name| Paint::named(&name));
                    options.paint = paint.ok_or(format!("--paint needs a view\n{USAGE}"))?;
                    continue;
                }
                "--interior-walls" => {
                    let policy = args.next().and_then(|name| Policy::named(&name));
                    options.walls.get_or_insert_default().policy =
                        policy.ok_or(format!("--interior-walls needs a policy\n{USAGE}"))?;
                    continue;
                }
                "--interior-wall-height" => {
                    let height = args.next().and_then(|height| height.parse().ok());
                    let height = height.filter(|height| INTERIOR_HEIGHTS.contains(height));
                    options.walls.get_or_insert_default().low =
                        height.ok_or(format!("--interior-wall-height needs 0.5 to 3\n{USAGE}"))?;
                    continue;
                }
                "--azimuth" => {
                    let angle = args.next().and_then(|angle| angle.parse().ok());
                    let angle = angle.filter(|angle: &f32| angle.is_finite());
                    options.azimuth = Some(angle.ok_or(format!("--azimuth needs 135\n{USAGE}"))?);
                    continue;
                }
                "--zoom" => {
                    let distance = args.next().and_then(|distance| distance.parse().ok());
                    let distance = distance.filter(|d: &f32| d.is_finite() && *d > 0.0);
                    options.zoom = Some(distance.ok_or(format!("--zoom needs 12.5\n{USAGE}"))?);
                    continue;
                }
                "--size" => {
                    let size = args.next().and_then(|size| parse_size(&size));
                    options.size = Some(size.ok_or(format!("--size needs 1600x900\n{USAGE}"))?);
                    continue;
                }
                "--replay" => {
                    options.replay = Some(args.next().ok_or("--replay needs a report")?.into());
                    continue;
                }
                "--everywhere" => {
                    options.tour.everywhere = true;
                    continue;
                }
                "--any-order" => {
                    options.any_order = true;
                    continue;
                }
                "--clean" => {
                    options.clean = true;
                    continue;
                }
                "--clip" => {
                    options.clip = args.next().ok_or("--clip needs a name")?;
                    continue;
                }
                "--share" => {
                    let share = args.next().and_then(|share| parse_share(&share));
                    options.tour.share = share.ok_or(format!("--share needs 1/4\n{USAGE}"))?;
                    continue;
                }
                "--bench" => Run::Bench { short: false },
                "--bench-walk" => Run::Bench { short: true },
                "--record" => Run::Record(args.next().ok_or("--record needs a directory")?.into()),
                "--still" => Run::Still(args.next().ok_or("--still needs a directory")?.into()),
                "--sweep" => Run::Sweep(args.next().ok_or("--sweep needs a directory")?.into()),
                "--capture" => {
                    Run::Capture(args.next().ok_or("--capture needs a directory")?.into())
                }
                other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
            };
            if options.run != Run::Play {
                return Err(format!("only one scripted mode can run\n{USAGE}"));
            }
            options.run = run;
        }
        let studied = matches!(options.run, Run::Still(_) | Run::Sweep(_));
        if options.tour != Tour::default() && (!studied || options.replay.is_some()) {
            return Err(format!(
                "--everywhere and --share choose places for --still or --sweep\n{USAGE}"
            ));
        }
        if !options.clip.is_empty() && !matches!(options.run, Run::Record(_)) {
            return Err(format!("--clip chooses sequences for --record\n{USAGE}"));
        }
        let pictures = matches!(options.run, Run::Play | Run::Capture(_) | Run::Record(_));
        if options.clean && !pictures {
            return Err(format!("--clean is for playing, --capture or --record\n{USAGE}"));
        }
        // The sequences and the measures move the camera by themselves, and a report has its own.
        let moves = matches!(options.run, Run::Record(_) | Run::Bench { .. });
        let placed = options.azimuth.is_some() || options.zoom.is_some();
        if placed && (moves || options.replay.is_some()) {
            return Err(format!(
                "--azimuth and --zoom are for playing, --capture, --still or --sweep\n{USAGE}"
            ));
        }
        if options.replay.is_some() {
            if layout_asked {
                return Err(format!("a report already names its layout\n{USAGE}"));
            }
            if options.run != Run::Play && !studied {
                return Err(format!(
                    "a report is replayed alone, or by --still or --sweep\n{USAGE}"
                ));
            }
        }
        Ok(options)
    }
}

fn parse_size(text: &str) -> Option<[u32; 2]> {
    let (width, height) = text.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    size.iter().all(|side| (64..=8192).contains(side)).then_some(size)
}

/// The second of four shares is written 2/4.
fn parse_share(text: &str) -> Option<[usize; 2]> {
    let (number, count) = text.split_once('/')?;
    let [number, count]: [usize; 2] = [number.parse().ok()?, count.parse().ok()?];
    (1..=count).contains(&number).then(|| [number - 1, count])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        let layout = Layout::Reference;
        let options = |run, masking| {
            let (size, replay, tour) = (None, None, Tour::default());
            let (clip, pattern) = (String::new(), Pattern::default());
            Ok(Options {
                run,
                layout,
                masking,
                pattern,
                paint: Paint::Nothing,
                walls: None,
                azimuth: None,
                zoom: None,
                size,
                replay,
                tour,
                any_order: false,
                clip,
                clean: false,
            })
        };
        assert_eq!(parse(""), options(Run::Play, Masking::Hybrid));
        assert_eq!(parse("--capture out"), options(Run::Capture("out".into()), Masking::Hybrid));
        assert_eq!(
            parse("--bench --occlusion legacy"),
            options(Run::Bench { short: false }, Masking::Legacy)
        );
        assert_eq!(parse("--occlusion off"), options(Run::Play, Masking::Off));
        assert_eq!(parse("--capture out --azimuth -45.5").unwrap().azimuth, Some(-45.5));
        for wrong in ["", " north", " NaN", " 90 --bench", " 90 --record a", " 90 --replay a"] {
            assert!(parse(&format!("--azimuth{wrong}")).is_err(), "{wrong}");
        }
        assert_eq!(parse("--still out --zoom 6").unwrap().zoom, Some(6.0));
        for wrong in ["", " near", " NaN", " -3", " 0", " 9 --bench", " 9 --replay a"] {
            assert!(parse(&format!("--zoom{wrong}")).is_err(), "{wrong}");
        }
        assert_eq!(parse("--size 1600x1000").map(|o| o.size), Ok(Some([1600, 1000])));
        assert!(parse("--size 1600").is_err());
        assert!(parse("--size 0x900").is_err());
        assert!(parse("--record a --bench-walk").is_err());
        assert!(parse("--capture").is_err());
        assert!(parse("--bench 3").is_err());
        assert!(parse("--bench --capture out").is_err());
        assert!(parse("--occlusion").is_err());
        assert!(parse("--occlusion maybe").is_err());
        assert!(parse("--seed 42").is_err());
        assert_eq!(parse("--transition grain").map(|o| o.pattern), Ok(Pattern::Grain));
        assert!(parse("--transition slide").is_err());
        assert_eq!(parse("--paint mask").map(|o| o.paint), Ok(Paint::Mask));
        assert!(parse("--paint blue").is_err());
        let walls = |line: &str| parse(line).unwrap().walls.unwrap();
        assert_eq!(parse("").unwrap().walls, None);
        assert_eq!(walls("--interior-walls dynamic").policy, Policy::Dynamic);
        assert_eq!(walls("--interior-walls fixed --bench").policy, Policy::Fixed);
        let low = InteriorWalls { policy: Policy::FixedLow, low: 1.5 };
        assert_eq!(walls("--interior-walls fixed-low --interior-wall-height 1.5"), low);
        assert_eq!(walls("--interior-wall-height 1.5 --interior-walls fixed-low"), low);
        assert_eq!(walls("--interior-wall-height 1.5"), low);
        for wrong in ["--interior-walls", "--interior-walls low", "--interior-wall-height"] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        for wrong in ["0.2", "NaN", "9", "tall"] {
            assert!(parse(&format!("--interior-wall-height {wrong}")).is_err(), "{wrong}");
        }
        assert!(parse("--replay a --interior-walls fixed").is_ok());
        let replayed = parse("--replay a --still b").unwrap();
        assert_eq!((replayed.replay, replayed.run), (Some("a".into()), Run::Still("b".into())));
        assert!(parse("--replay a").is_ok_and(|o| o.run == Run::Play));
        assert!(parse("--sweep b --replay a").is_ok());
        assert_eq!(parse("--record a --clip walls").unwrap().clip, "walls");
        assert!(parse("--clip walls").is_err());
        let tour = parse("--still a --everywhere --share 2/4").unwrap().tour;
        assert_eq!(tour, Tour { everywhere: true, share: [1, 4] });
        for wrong in ["0/4", "5/4", "1", "a/b"] {
            assert!(parse(&format!("--still a --share {wrong}")).is_err(), "{wrong}");
        }
        assert!(parse("--everywhere").is_err());
        assert!(parse("--replay a --still b --everywhere").is_err());
        assert!(parse("--replay").is_err());
        assert!(parse("--replay a --bench").is_err());
        assert!(parse("--replay a --layout scale").is_err());
        assert!(parse("--layout").is_err());
        assert!(parse("--layout dense").is_err());
        for layout in Layout::ALL {
            let line = format!("--layout {} --bench", layout.name());
            assert_eq!(parse(&line).map(|o| o.layout), Ok(layout));
        }
    }
}
