# STRATE

STRATE is a Rust engine project for generating and transforming 3D worlds. The first demo explores a vertical district using Bevy for rendering and interaction. The core has no dependency on the demo, its setting, or Bevy.

## Explore the Docks

Open [the 3D model](docs/demo/district.html) in a browser from a local checkout. The guided tour runs without a server.

1. Select **Foundry** and compare the four stages from the same angle. Find the original street under the shared wing.
2. Select **Player**, choose **Both Crossings**, and press **Tour**. Follow the alley through the street and into the gallery.
3. Return to **District** and turn on **Route** to see where paths cross at different heights.

## Play the prototype

Install Rust with [rustup](https://rustup.rs) and the [Bevy prerequisites](https://bevy.org/learn/quick-start/getting-started/setup/) for your system. `rust-toolchain.toml` selects the compiler. The first build compiles Bevy.

```sh
cargo run
```

| Input | Action |
|---|---|
| Physical WASD or arrows | Walk relative to the screen |
| Shift | Walk slowly |
| F1 / F2 | Player view / inspection orbit |
| Mouse drag, wheel, WASD, Q and E in inspection | Rotate, zoom, pan, lower and raise |
| F3 | Cycle through gray, structure, surfaces, and portals |
| F4 | Toggle occluder hiding |
| F5 | Toggle the route overlay |
| 1, 2, 4 | Jump to the Lower Plaza, West Dock, or East Dock |
| Backspace | Return to the Lower Plaza |

`cargo run -- --capture <directory>` saves the reference views as PNG files and exits.

## Test

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

`strate-core` and `district-demo` build and test without Bevy, a window, or a GPU.

## Design and verification

- [ADR-0001 — STRATE architecture](docs/adr/ADR-0001-STRATE.md) defines [eleven architecture principles](docs/adr/ADR-0001-STRATE.md#architecture-principles), the initial package boundaries, and how to measure performance.
- [V4 prototype plan — Docks of the Absent](docs/demo/plan-v4.md) covers routes, camera behavior, building transformations, and acceptance tests.
- [Architecture skill](.claude/skills/strate-architecture/SKILL.md) covers design and review. Invoke `/strate-architecture` in Claude Code.
- [Coding skill](.claude/skills/strate-coding/SKILL.md) applies those principles to Rust and Bevy changes. Invoke `/strate-coding` for implementation, debugging, and tests.

## Contributing

Use English for repository content, including code, comments, documentation, interface text, commit messages, and pull requests.

[Apache License 2.0](LICENSE)
