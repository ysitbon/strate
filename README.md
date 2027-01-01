# STRATE

STRATE is a Rust engine project for generating and transforming 3D worlds. The first demo explores a vertical district using Bevy for rendering and interaction. The core has no dependency on the demo, its setting, or Bevy.

## Current work

P1 is the playable reference. [Plan V5](docs/demo/plan-v5.md) covers the studies through P1.7A. [Plan V6](docs/demo/plan-v6.md) starts with [P1.7A.1](docs/demo/plan-v6.md#p17a1-camera-before-building-history), a separate player camera study before P1.7B.

- **P1.5** makes the figure and the space around it readable: roofs and foreground buildings leave the view, and walls on the camera side are cut. The project owner accepted it for this iteration. See its [results](docs/demo/p1-5-results.md).
- **P1.6** adds a second layout at human scale. A lower street leads into a building, up its stairs, and out onto a street 17 m higher. The [merged study](https://github.com/ysitbon/strate/pull/7) is the baseline for scale and traversal. See its [results](docs/demo/p1-6-results.md).

- **P1.6.1** looks for the flicker reported during play. It corrects three causes found by experiment, and lets a player [report a defect with F12](#report-a-defect). The project owner tested it by hand and no longer saw the flicker they had reported. Rare flicker at specific places [remains open](docs/demo/p1-6-2c-results.md#open-issues). See its [results](docs/demo/p1-6-1-results.md).
- **P1.6.2** makes the view steady on stairs. A building shows the storey in use like a plan with walls, and hides what is above. Rooms, landings and terraces keep their boundaries. The project owner accepted the picture. See its [results](docs/demo/p1-6-2-results.md).
- **P1.6.2b** lets the player turn the camera all the way around the figure. The controls follow the screen, and the city is judged from the side one looks from. The project owner accepted the picture and the feel. See its [results](docs/demo/p1-6-2b-results.md).
- **P1.6.2c** lets the wheel bring the camera from 55 m down to 6 m, and lowers its angle on the way. Up close, walls and ceilings stand again and the city surrounds the figure. The project owner played it and accepted it visually, with known limitations. Two older issues [remain open](docs/demo/p1-6-2c-results.md#open-issues): walls cut inconsistently from certain angles, and rare flicker at specific places. See its [results](docs/demo/p1-6-2c-results.md).
- **P1.6.3** makes measured widths and movement agree with the geometry at a doorway. A post of a few millimeters now divides an opening and stops the figure, where both used to ignore it. Both districts keep their routes, widths and identifiers. See its [results](docs/demo/p1-6-3-results.md).

- **P1.7A** adds a third layout. Behind the courtyard, sloping streets go down under a viaduct, through a covered passage, up a terraced court and over the roofs, back to where they began. No two flights and no two landings are alike. It waits for a playtest by hand. See its [results](docs/demo/p1-7a-results.md).

- **P1.7A.1** makes two [proposed treatments of the camera](docs/adr/ADR-0004-player-camera.md) playable next to the current view: remove the building that hides the figure and its route, or open it around the figure. [B, N and H](#play-the-prototype) switch on the spot. The hybrid view stays the one at launch, and nothing is chosen yet. It waits for a comparison by hand. See its [results](docs/demo/p1-7a-1-results.md).

**Next — the owner's playtest of P1.7A.1.** [P1.7B](docs/demo/plan-v6.md#delivery-order) then shows how the block changed over time, in four playable studies, and [P1.7C](docs/demo/plan-v6.md#p17c-ways-up) adds other ways up. [P1.7D](docs/demo/plan-v6.md#p17d-camera-and-rendering) takes up the open camera and rendering issues on that richer geometry, before the district expands.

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
cargo run --release -- --layout relief  # the P1.7A streets on relief, behind the same courtyard
```

All layouts share the engine, the controls, and the view. A label at the bottom left names the treatment in use, what it acts on, and what it cannot resolve.

| Input | Action |
|---|---|
| Physical WASD or arrows | Walk relative to the screen, from whichever side one looks |
| J / L | Turn the player camera by 45°, one way or the other. Presses add up, and the opposite key turns back |
| Right mouse button and drag sideways | Turn the player camera freely |
| Wheel | Bring the player camera closer and lower, or further and higher |
| Middle click | Return smoothly to the distance and angle of the framing, on the same side |
| K | Return smoothly to the original side, the shortest way, at the same distance |
| Shift | Walk slowly |
| F1 / F2 | Player view, from the side and distance it was left at / inspection orbit, which moves on its own |
| Mouse drag, wheel, WASD, Q and E in inspection | Rotate, zoom, pan, lower and raise |
| F3 | Cycle through gray, structure, surfaces, and portals |
| F4 | Turn occlusion handling on or off |
| F9 | Cycle through the hybrid view, the local dissolve alone, and the P1 section hiding |
| B | Switch between the two treatments of [ADR-0004](docs/adr/ADR-0004-player-camera.md): A removes the buildings in the way, B opens them around the figure. From the hybrid view, go to the last one used |
| N | Switch between the two variants of B: a sphere in the world, or the same opening projected along the sight |
| H | Go to the hybrid view, the baseline, and back |
| F5 | Toggle routes and surface IDs |
| V | Cycle through diagnostic views: region to keep in view, mask, protected floor, candidate sections, targets, reasons, masses, spaces |
| I | Cycle through three policies for the walls between rooms. They start [fixed and low](docs/demo/p1-6-2-interior-walls.md), then come dynamic and fixed |
| C | Change the player framing, which is also where a middle click returns: P1, raised, then the last custom one. In the scale and relief layouts: 40, 50, then 30.7 m |
| T | Open or close the tuning panel, with the mouse sensitivity, the step and the range of the zoom among others. `[` and `]` select, `-` and `=` adjust, R resets one value, Delete resets all |
| F6 | Close or reopen the upper street stairs. In the scale layout: the door to the upper street. In the relief layout: the gate of the conduit |
| F7 / F8 | Construction eras / foundry cutaway |
| 1, 2, 3, 4 | Jump to the Lower Plaza, West Dock, Upper Nave, or East Dock. In the scale and relief layouts, 1 to 6 follow the walk |
| 7, 8, 9, 0 | Foundry stages 01 through 04, in the P1 district |
| Backspace | Return to the start and restore the initial camera |
| F12 | Save a [defect report](#report-a-defect) of the current view |

Three routes lead from the Lower Plaza to the East Dock. [Results for P0 and P1](docs/demo/p1-results.md) include captures, a five-minute walkthrough, measurements, and known limitations.

Scripted modes ignore live input, then exit. `--layout reference|scale|relief`, `--occlusion off|legacy|dissolve|hybrid|removal|sphere|projection`, `--transition grain|patches|frayed`, `--interior-walls dynamic|fixed|fixed-low`, `--interior-wall-height 1.8`, and `--size 1600x900` apply to any mode. `--clean` draws no text, in play and with `--capture` and `--record`. `--azimuth 135` starts from another side and `--zoom 6` from another distance, in play and with `--capture`, `--still` and `--sweep`.

```sh
cargo run --release -- --capture <directory>  # saves the reference views as PNG files
cargo run --release -- --record <directory>   # saves scripted walks as images, with a trace of what opens and the reasons of the treatments
cargo run --release -- --layout scale --record <directory> --clip walls   # only the walks whose name contains this
cargo run --release -- --layout scale --record <directory> --clip turning # full turns around a figure that stands still
cargo run --release -- --capture <directory> --azimuth 225                # the reference views from the opposite side
cargo run --release -- --layout scale --capture <directory> --zoom 6      # the reference views from 6 m
cargo run --release -- --layout scale --record <directory> --clip zooming # zooms at rest, on foot, on stairs and through doors
cargo run --release -- --still <directory>    # finds pixels that change at rest, under 3 min
cargo run --release -- --sweep <directory>    # finds pixels that shimmer while walking, stopping and turning back
cargo run --release -- --bench                # prints frame and system times, about 90 s
cargo run --release -- --bench-walk           # the same, standing and walking only
```

`--still` and `--sweep` visit the reference views. Add `--everywhere` to stand on every walkway instead, and `--share 2/3` to visit one third of the places. `--any-order` brings back the drawing order that varies from one image to the next, for comparison.

### Report a defect

1. Stop where the picture looks wrong, or keep walking if it only shows in motion. Press **F12**.
2. The game saves `captures/defects/defect-001/`, then the next number. The overlays disappear for about a second meanwhile. F12 does nothing until they return.
3. Send the whole folder.

| File | Content |
|---|---|
| `report.txt` | Everything needed to come back: layout, stage, closed passages, camera, masking, tuning, window size, graphics card and driver, build, and the last 12 seconds of the walk, the turns and the zoom frame by frame. The camera is given as asked for and as applied |
| `view.png` | The view, as rendered |
| `heat.png` | Pixels that changed over the next 60 images, on a dimmed view |
| `changed.png` | The image that differs the most from the first one |
| `summary.md` | How much changed, where, and which parts stand there |
| `visibility.csv` | Why each part stands, ends lower, or is gone: its role, building, host and contacts, what every rule asked for, and the final decision |

```sh
cargo run --release -- --replay captures/defects/defect-001                      # walks there again, then hands over the controls
cargo run --release -- --replay captures/defects/defect-001 --still <directory>  # looks for what changes at rest, one renderer feature removed at a time
cargo run --release -- --replay captures/defects/defect-001 --sweep <directory>  # compares the end of the walk with itself
```

A replay plays the recorded frames with their exact durations. It then says whether the world, the walk, the camera and the masses that give way are those of the report. Reports made before the camera could turn are read as seen from 45°, and those made before it could zoom as seen from the framing.

The survey draws plans and sections of the scale layout from its model, and prints its areas and clearances. For the relief layout, it draws the circulation, the profile of the walk and two sections, and prints every grade, width and headroom.

```sh
cargo run --release -p district-demo --example survey -- <directory>
cargo run --release -p district-demo --example survey -- <directory> relief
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
- [ADR-0004 — Proposed player camera](docs/adr/ADR-0004-player-camera.md) compares architectural removal (A) with a local radial reveal (B) for severe outdoor obstruction. Both open interiors at the top of the occupied storey. Keep hybrid as a baseline.
- [V6 district study](docs/demo/plan-v6.md) splits P1.7B into four playable studies and carries the work through procedural generation.
- [Architectural direction](docs/demo/architectural-direction.md) describes the forms and changes of scale to recognize on foot.
- [Architectural grammar](docs/demo/architectural-grammar.md) shows how a viaduct can become an inhabited street while preserving the lane below.
- [V5 district study](docs/demo/plan-v5.md) defines P1.5 through P1.7A and the later checks inherited by V6.
- [V4 prototype plan — Docks of the Absent](docs/demo/plan-v4.md) records the original P0–P1 specification and regression fixtures.
- [P1.6.1 results](docs/demo/p1-6-1-results.md) explain what flickered, how each cause was isolated, and what remains open.
- [P1.6.2 results](docs/demo/p1-6-2-results.md) show the view of a storey, the stairs climbed along their walls, and the proposal that was rejected.
- [P1.6.2b results](docs/demo/p1-6-2b-results.md) show the view from other sides, with its checks, its cost and a list to review it by hand.
- [P1.6.2c results](docs/demo/p1-6-2c-results.md) show the same places from 6 to 40 m, what a close camera changes, and a list to review it by hand.
- [Walls between rooms](docs/demo/p1-6-2-interior-walls.md) compares three policies for them, side by side, and records the choice: fixed, 1.8 m high.
- [P1.7A results](docs/demo/p1-7a-results.md) show the streets on relief in plan, profile and section, what was checked on foot, and a list to review them by hand.
- [P1.7A.1 results](docs/demo/p1-7a-1-results.md) compare the two treatments of the camera with the hybrid view, and give the steps of the playtest.
- [P1.6.3 results](docs/demo/p1-6-3-results.md) show how thin solids were lost at a doorway, what was corrected, and which checks still need an area.
- [P1.6 results](docs/demo/p1-6-results.md) give the plans, areas, clearances, camera distances, and measurements of the scale layout.
- [P1.5 results](docs/demo/p1-5-results.md) compare the P1 view, the local dissolve, and the hybrid view, in images, clips, and measurements.
- [P0 and P1 results](docs/demo/p1-results.md) record captures, measurements, and differences from the plan.
- [Architecture skill](.claude/skills/strate-architecture/SKILL.md) covers design and review. Invoke `/strate-architecture` in Claude Code.
- [Coding skill](.claude/skills/strate-coding/SKILL.md) applies those principles to Rust and Bevy changes. Invoke `/strate-coding` for implementation, debugging, and tests.
- [Urban design skill](.claude/skills/strate-urban-design/SKILL.md) guides district composition and graybox playtests. Invoke `/strate-urban-design` in Claude Code.

## Contributing

Use English for repository content, including code, comments, documentation, interface text, commit messages, and pull requests.

[Apache License 2.0](LICENSE)
