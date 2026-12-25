//! Command line.

use std::path::PathBuf;

use crate::occlusion::Masking;

const USAGE: &str =
    "usage: strate-sandbox [--occlusion off|legacy|dissolve] [--capture DIR | --bench]";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Run {
    #[default]
    Play,
    /// Saves the reference views as images, then exits.
    Capture(PathBuf),
    /// Runs the measured scenarios, prints the results, then exits.
    Bench,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub run: Run,
    /// How obstructions give way at launch.
    pub masking: Masking,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self { run: Run::Play, masking: Masking::Dissolve };
        while let Some(argument) = args.next() {
            let run = match argument.as_str() {
                "--occlusion" => {
                    options.masking = match args.next().as_deref() {
                        Some("off") => Masking::Off,
                        Some("legacy") => Masking::Legacy,
                        Some("dissolve") => Masking::Dissolve,
                        _ => return Err(format!("--occlusion needs a mode\n{USAGE}")),
                    };
                    continue;
                }
                "--bench" => Run::Bench,
                "--capture" => {
                    Run::Capture(args.next().ok_or("--capture needs a directory")?.into())
                }
                other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
            };
            if options.run != Run::Play {
                return Err(format!("only one of --capture and --bench can run\n{USAGE}"));
            }
            options.run = run;
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        let options = |run, masking| Ok(Options { run, masking });
        assert_eq!(parse(""), options(Run::Play, Masking::Dissolve));
        assert_eq!(parse("--capture out"), options(Run::Capture("out".into()), Masking::Dissolve));
        assert_eq!(parse("--bench --occlusion legacy"), options(Run::Bench, Masking::Legacy));
        assert_eq!(parse("--occlusion off"), options(Run::Play, Masking::Off));
        assert!(parse("--capture").is_err());
        assert!(parse("--bench 3").is_err());
        assert!(parse("--bench --capture out").is_err());
        assert!(parse("--occlusion").is_err());
        assert!(parse("--occlusion maybe").is_err());
        assert!(parse("--seed 42").is_err());
    }
}
