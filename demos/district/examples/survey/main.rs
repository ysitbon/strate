//! Draws the section at human scale and accounts for its area. With `relief` after the directory,
//! draws the streets on relief and measures the walk instead.
//!
//! Everything comes from the model that the sandbox plays, so the documents cannot disagree
//! with it. `cargo run --release -p district-demo --example survey -- DIRECTORY` saves the
//! drawings there and prints the tables.

mod drawing;
mod relief;
mod report;

use std::path::PathBuf;

use district_demo::{District, Layout};

fn main() -> std::io::Result<()> {
    let Some(directory) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: survey DIRECTORY [relief]");
        std::process::exit(2);
    };
    std::fs::create_dir_all(&directory)?;
    let (sheets, report) = if std::env::args().nth(2).as_deref() == Some("relief") {
        let district = District::of(Layout::Relief);
        (relief::sheets(&district), relief::report(&district))
    } else {
        let district = District::of(Layout::Scale);
        (drawing::sheets(&district), report::write(&district))
    };
    for (name, sheet) in sheets {
        std::fs::write(directory.join(format!("{name}.svg")), sheet)?;
    }
    print!("{report}");
    Ok(())
}
