//! Command line.

use std::path::PathBuf;

const USAGE: &str = "usage: strate-sandbox [--capture DIR | --bench]";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Options {
    #[default]
    Play,
    /// Saves the reference views as images, then exits.
    Capture(PathBuf),
    /// Runs the measured scenarios, prints the results, then exits.
    Bench,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let options = match args.next().as_deref() {
            None => Self::Play,
            Some("--bench") => Self::Bench,
            Some("--capture") => {
                let path = args.next().ok_or("--capture needs a directory")?;
                Self::Capture(path.into())
            }
            Some(other) => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        };
        match args.next() {
            Some(extra) => Err(format!("unexpected argument `{extra}`\n{USAGE}")),
            None => Ok(options),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        assert_eq!(parse(""), Ok(Options::Play));
        assert_eq!(parse("--capture out"), Ok(Options::Capture("out".into())));
        assert!(parse("--capture").is_err());
        assert!(parse("--bench 3").is_err());
        assert!(parse("--seed 42").is_err());
    }
}
