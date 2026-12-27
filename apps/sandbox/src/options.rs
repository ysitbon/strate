//! Command line.

use std::path::PathBuf;

use district_demo::Layout;

use crate::occlusion::Masking;
use crate::spots::Tour;

const USAGE: &str = "usage: strate-sandbox [--layout LAYOUT] [--occlusion off|legacy|dissolve|hybrid|cuts|sightlines] \
                     [--size WIDTHxHEIGHT] \
                     [--replay REPORT] [--everywhere] [--share N/M] [--any-order] \
                     [--capture DIR | --record DIR | --still DIR | --sweep DIR | --bench | --bench-walk]";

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
    /// Exact size in pixels, whatever the scale of the display.
    pub size: Option<[u32; 2]>,
    /// Defect report to start from: a file, or the folder that holds it. It sets the layout.
    pub replay: Option<PathBuf>,
    /// Places visited by `--still` and `--sweep`.
    pub tour: Tour,
    /// Lets the GPU choose the drawing order, which then varies from one image to the next.
    /// Whatever flickers only then is made of surfaces at one depth.
    pub any_order: bool,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            run: Run::Play,
            layout: Layout::default(),
            masking: Masking::Sightlines,
            size: None,
            replay: None,
            tour: Tour::default(),
            any_order: false,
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
                        Some("cuts") => Masking::Cuts,
                        Some("sightlines") => Masking::Sightlines,
                        _ => return Err(format!("--occlusion needs a mode\n{USAGE}")),
                    };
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
            Ok(Options { run, layout, masking, size, replay, tour, any_order: false })
        };
        assert_eq!(parse(""), options(Run::Play, Masking::Sightlines));
        assert_eq!(
            parse("--capture out"),
            options(Run::Capture("out".into()), Masking::Sightlines)
        );
        assert_eq!(parse("--occlusion cuts"), options(Run::Play, Masking::Cuts));
        assert_eq!(
            parse("--bench --occlusion legacy"),
            options(Run::Bench { short: false }, Masking::Legacy)
        );
        assert_eq!(parse("--occlusion off"), options(Run::Play, Masking::Off));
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
        let replayed = parse("--replay a --still b").unwrap();
        assert_eq!((replayed.replay, replayed.run), (Some("a".into()), Run::Still("b".into())));
        assert!(parse("--replay a").is_ok_and(|o| o.run == Run::Play));
        assert!(parse("--sweep b --replay a").is_ok());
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
