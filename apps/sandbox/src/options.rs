//! Command line.

use std::path::PathBuf;

use district_demo::Layout;

use crate::occlusion::Masking;

const USAGE: &str = "usage: strate-sandbox [--layout LAYOUT] [--occlusion off|legacy|dissolve|hybrid] \
                     [--size WIDTHxHEIGHT] \
                     [--capture DIR | --record DIR | --still DIR | --bench | --bench-walk]";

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
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            run: Run::Play,
            layout: Layout::default(),
            masking: Masking::Hybrid,
            size: None,
        };
        while let Some(argument) = args.next() {
            let run = match argument.as_str() {
                "--layout" => {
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
                        _ => return Err(format!("--occlusion needs a mode\n{USAGE}")),
                    };
                    continue;
                }
                "--size" => {
                    let size = args.next().and_then(|size| parse_size(&size));
                    options.size = Some(size.ok_or(format!("--size needs 1600x900\n{USAGE}"))?);
                    continue;
                }
                "--bench" => Run::Bench { short: false },
                "--bench-walk" => Run::Bench { short: true },
                "--record" => Run::Record(args.next().ok_or("--record needs a directory")?.into()),
                "--still" => Run::Still(args.next().ok_or("--still needs a directory")?.into()),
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
        Ok(options)
    }
}

fn parse_size(text: &str) -> Option<[u32; 2]> {
    let (width, height) = text.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    size.iter().all(|side| (64..=8192).contains(side)).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        let layout = Layout::Reference;
        let options = |run, masking| Ok(Options { run, layout, masking, size: None });
        assert_eq!(parse(""), options(Run::Play, Masking::Hybrid));
        assert_eq!(parse("--capture out"), options(Run::Capture("out".into()), Masking::Hybrid));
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
        assert!(parse("--layout").is_err());
        assert!(parse("--layout dense").is_err());
        for layout in Layout::ALL {
            let line = format!("--layout {} --bench", layout.name());
            assert_eq!(parse(&line).map(|o| o.layout), Ok(layout));
        }
    }
}
