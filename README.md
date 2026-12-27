# STRATE

STRATE is a Rust engine project for generating and transforming 3D worlds. The first demo explores a vertical district using Bevy for rendering and interaction. The core has no dependency on the demo, its setting, or Bevy.

## Current work

P1 is the playable reference. [Plan V5](docs/demo/plan-v5.md) defines the next experiments.

- **P1.5** makes the figure and the space around it readable: roofs and foreground buildings leave the view, and walls on the camera side are cut. The project owner accepted it for this iteration. See its [results](docs/demo/p1-5-results.md).
- **P1.6** adds a second layout at human scale. A lower street leads into a building, up its stairs, and out onto a street 17 m higher. The [merged study](https://github.com/ysitbon/strate/pull/7) is the baseline for scale and traversal. See its [results](docs/demo/p1-6-results.md).

**Next — [P1.6.1](docs/demo/plan-v5.md#render-stability).** Investigate the reported flicker across both layouts. The [delivery order](docs/demo/plan-v5.md#delivery-order) separates that investigation from camera visibility and collision checks. Then build a sloping street loop, show how the block changed over time and try alternative ways up before expanding the district.

## Explore the Docks

Open [the 3D model](docs/demo/district.html) in a browser from a local checkout. The guided tour runs without a server.

1. Select **Foundry** and compare the four stages from the same angle. Find the original street under the shared wing.
2. Select **Player**, choose **Both Crossings**, and press **Tour**. Follow the alley through the street and into the gallery.
3. Return to **District** and turn on **Route** to see where paths cross at different heights.

## Play the prototype

Install Rust with [rustup](https://rustup.rs) and the [Bevy prerequisites](https://bevy.org/learn/quick-start/getting-started/setup/) for your system. `rust-toolchain.toml` selects the compiler. The first build compiles Bevy.

```sh
cargo run --release                     # the P1 district
cargo run --release -- --layout scale   # the P1.6 section, at human scale
```

Both layouts share the engine, the controls, and the view.

| Input | Action |
|---|---|
| Physical WASD or arrows | Walk relative to the screen |
| Shift | Walk slowly |
| F1 / F2 | Player view / inspection orbit |
| Mouse drag, wheel, WASD, Q and E in inspection | Rotate, zoom, pan, lower and raise |
| F3 | Cycle through gray, structure, surfaces, and portals |
| F4 | Turn occlusion handling on or off |
| F9 | Cycle through the hybrid view, the local dissolve alone, and the P1 section hiding |
| F5 | Toggle routes and surface IDs |
| V | Cycle through diagnostic views: region to keep in view, mask, protected floor, candidate sections, targets, reasons, masses, spaces |
| C | Change the player framing: P1, raised, then the last custom one. In the scale layout: 40, 50, then 30.7 m |
| T | Open or close the tuning panel. `[` and `]` select, `-` and `=` adjust, R resets one value, Delete resets all |
| F6 | Close or reopen the upper street stairs. In the scale layout: the door to the upper street |
| F7 / F8 | Construction eras / foundry cutaway |
| 1, 2, 3, 4 | Jump to the Lower Plaza, West Dock, Upper Nave, or East Dock. In the scale layout, 1 to 6 follow the walk |
| 7, 8, 9, 0 | Foundry stages 01 through 04, in the P1 district |
| Backspace | Return to the start and restore the initial camera |

Three routes lead from the Lower Plaza to the East Dock. [Results for P0 and P1](docs/demo/p1-results.md) include captures, a five-minute walkthrough, measurements, and known limitations.

Scripted modes ignore live input, then exit. `--layout reference|scale`, `--occlusion off|legacy|dissolve|hybrid`, and `--size 1600x900` apply to any mode.

```sh
cargo run --release -- --capture <directory>  # saves the reference views as PNG files
cargo run --release -- --record <directory>   # saves scripted walks as images, with a trace of what opens
cargo run --release -- --still <directory>    # finds pixels that change at rest, under 2 min
cargo run --release -- --bench                # prints frame and system times, about 75 s
cargo run --release -- --bench-walk           # the same, standing and walking only
```

The survey draws plans and sections of the scale layout from its model, and prints its areas and clearances.

```sh
cargo run --release -p district-demo --example survey -- <directory>
```

## Test

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

`strate-core` and `district-demo` build and test without Bevy, a window, or a GPU. The sandbox tests run its systems without a window.

## Design and verification

- [ADR-0001 — STRATE architecture](docs/adr/ADR-0001-STRATE.md) defines [eleven architecture principles](docs/adr/ADR-0001-STRATE.md#architecture-principles), the initial package boundaries, and how to measure performance.
- [ADR-0002 — Building envelopes and usable space](docs/adr/ADR-0002-spatial-contracts.md) defines interior, connection and transformation checks.
- [ADR-0003 — Player visibility](docs/adr/ADR-0003-player-visibility.md) defines floor protection, removed and cut masses, the local dissolve, and visual tests.
- [V5 district study](docs/demo/plan-v5.md) sequences P1.5–P1.8 and sets the review criteria for P2.
- [V4 prototype plan — Docks of the Absent](docs/demo/plan-v4.md) records the original P0–P1 specification and regression fixtures.
- [P1.6 results](docs/demo/p1-6-results.md) give the plans, areas, clearances, camera distances, and measurements of the scale layout.
- [P1.5 results](docs/demo/p1-5-results.md) compare the P1 view, the local dissolve, and the hybrid view, in images, clips, and measurements.
- [P0 and P1 results](docs/demo/p1-results.md) record captures, measurements, and differences from the plan.
- [Architecture skill](.claude/skills/strate-architecture/SKILL.md) covers design and review. Invoke `/strate-architecture` in Claude Code.
- [Coding skill](.claude/skills/strate-coding/SKILL.md) applies those principles to Rust and Bevy changes. Invoke `/strate-coding` for implementation, debugging, and tests.

## Contributing

Use English for repository content, including code, comments, documentation, interface text, commit messages, and pull requests.

[Apache License 2.0](LICENSE)
