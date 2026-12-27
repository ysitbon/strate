//! Draws the section at human scale and accounts for its area.
//!
//! Everything comes from the model that the sandbox plays, so the documents cannot disagree
//! with it. `cargo run --release -p district-demo --example survey -- DIRECTORY` saves the
//! drawings there and prints the tables.

mod drawing;
mod report;

use std::path::PathBuf;

use district_demo::{District, Layout};

fn main() -> std::io::Result<()> {
    let Some(directory) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: survey DIRECTORY");
        std::process::exit(2);
    };
    let district = District::of(Layout::Scale);
    std::fs::create_dir_all(&directory)?;
    for (name, sheet) in drawing::sheets(&district) {
        std::fs::write(directory.join(format!("{name}.svg")), sheet)?;
    }
    print!("{}", report::write(&district));
    Ok(())
}
