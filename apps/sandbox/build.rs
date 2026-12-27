//! Names the revision being built, so that a defect report says which code it was seen on.

use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn main() {
    // The sources decide whether the build differs from the commit.
    for path in ["src", "build.rs", "../../crates", "../../demos", "../../Cargo.lock"] {
        println!("cargo::rerun-if-changed={path}");
    }
    for name in ["HEAD", "index"] {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", name]) {
            println!("cargo::rerun-if-changed={path}");
        }
    }
    let revision = git(&["describe", "--always", "--dirty", "--abbrev=12"]);
    println!("cargo::rustc-env=STRATE_REVISION={}", revision.as_deref().unwrap_or("unknown"));
}
