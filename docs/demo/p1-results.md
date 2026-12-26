# P0 and P1 results

This page records what was built, measured, and checked for phases P0 and P1 of the [prototype plan](plan-v4.md). P2 and P3 are not started.

## Captures

`cargo run --release -- --capture <directory>` reproduces these views.

| | |
|---|---|
| ![Lower Plaza with its three exits](captures/plaza.jpg) Lower Plaza and its three exits | ![Lane under the Great Bridge](captures/under-the-bridge.jpg) First crossing, from the lane |
| ![Gallery between the street and the house](captures/gallery.jpg) T3 gallery | ![Courtyard of the Toll House](captures/courtyard.jpg) Toll House courtyard |
| ![Lane under the nave ramp](captures/second-crossing.jpg) Second crossing | ![Street under the shared wing](captures/under-the-foundry.jpg) Street under the foundry |
| ![Stairs closed by gates](captures/closed-stairs.jpg) Upper stairs closed with F6 | ![Whole district](captures/overview.jpg) Overview |

| Stage 01 | Stage 02 | Stage 03 | Stage 04 | Section with eras |
|---|---|---|---|---|
| ![Origins](captures/foundry-1.jpg) | ![Merger](captures/foundry-2.jpg) | ![Demolition](captures/foundry-3.jpg) | ![Rebuilding](captures/foundry-4.jpg) | ![Section](captures/foundry-section.jpg) |

## Five-minute walkthrough

Start with `cargo run --release`. Leave the overlays off.

1. **0–1 min.** On the Lower Plaza, find three exits: broad steps, a recessed doorway to the right, and an angled ramp. Take the ramp down to −2 m.
2. **1–2 min.** Stop under the Great Bridge, turn around, and come back. The readout must stay at −2.0 m.
3. **2–3 min.** Follow the lane through the pump room, under the nave ramp, and up the back stairs to the East Dock. Cross the bridge to the West Dock and look for the lane below.
4. **3–4 min.** Climb the street under the foundry to the nave. Return to the East Dock by the ramp.
5. **4–5 min.** Go down the street to the terrace, enter the gallery, and find the courtyard. Return to the plaza, press F6, and find another way up. Press F2, then 7, 8, 9, and 0 to compare the foundry stages.

## Measurements

One run of `--bench` on 25 December 2026, three passes in the same process. Release build, Bevy 0.20.1, Rust 1.97.1, Windows 11 Pro, Core i7-12700K, 96 GB of memory, GeForce RTX 4080 SUPER with driver 610.88, Vulkan, 2800 × 1575, VSync off, SSAO and SMAA on. The district was built in 117 ms and the first frame appeared after 759 ms. File system caches were warm, so this is not a true cold start.

| Scenario | Pass | Frames | Median ms | p95 | p99 | Max | GPU median ms | Visible / all sections | Meshes | Materials | Memory GiB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Still | 1 | 830 | 2.30 | 3.03 | 3.27 | 3.74 | 1.13 | 6459 / 9104 | 132 | 17 | 0.461 |
| Orbit | 1 | 1166 | 2.49 | 3.09 | 3.76 | 26.85 | 1.16 | 9104 / 9104 | 132 | 17 | 0.494 |
| Walk | 1 | 5659 | 2.42 | 2.79 | 3.12 | 5.67 | 1.13 | 8474 / 9104 | 132 | 44 | 0.501 |
| Closure | 1 | 530 | 2.32 | 2.62 | 2.92 | 3.38 | 1.13 | 6459 / 9104 | 132 | 45 | 0.501 |
| Stages | 1 | 821 | 2.46 | 2.85 | 4.12 | 45.72 | 1.20 | 9104 / 9104 | 132 | 45 | 0.512 |
| Still | 2 | 846 | 2.31 | 2.77 | 3.29 | 3.89 | 1.13 | 6459 / 9104 | 132 | 45 | 0.512 |
| Orbit | 2 | 1187 | 2.48 | 2.80 | 3.08 | 16.33 | 1.17 | 9104 / 9104 | 132 | 45 | 0.514 |
| Walk | 2 | 5610 | 2.44 | 2.83 | 3.16 | 4.72 | 1.13 | 8474 / 9104 | 132 | 45 | 0.514 |
| Closure | 2 | 532 | 2.32 | 2.59 | 2.84 | 3.54 | 1.13 | 6459 / 9104 | 132 | 45 | 0.514 |
| Stages | 2 | 813 | 2.47 | 3.02 | 3.81 | 46.39 | 1.20 | 9104 / 9104 | 132 | 45 | 0.517 |
| Still | 3 | 862 | 2.29 | 2.57 | 2.88 | 3.92 | 1.13 | 6459 / 9104 | 132 | 45 | 0.516 |
| Orbit | 3 | 1176 | 2.48 | 2.93 | 3.61 | 15.68 | 1.17 | 9104 / 9104 | 132 | 45 | 0.517 |
| Walk | 3 | 5569 | 2.44 | 2.95 | 3.35 | 5.81 | 1.13 | 8474 / 9104 | 132 | 45 | 0.517 |
| Closure | 3 | 514 | 2.36 | 2.98 | 3.28 | 3.70 | 1.13 | 6459 / 9104 | 132 | 45 | 0.517 |
| Stages | 3 | 820 | 2.47 | 2.86 | 4.24 | 46.35 | 1.20 | 9104 / 9104 | 132 | 45 | 0.519 |

GPU time is the sum of the passes that Bevy reports with timestamps. "Visible" counts the sections kept by culling in any view, shadow cascades included.

| Walk through the lane, porch, street, gallery, and courtyard | Median | p95 | p99 |
|---|---|---|---|
| Movement | 2.9 µs | 4.8 µs | 5.9 µs |
| Occlusion | 64 µs | 70 µs | 98 µs |
| Barriers and solids examined | 17 | 23 | 23 |

- **Walking.** Movement does not need further indexing. The slowest frames of the walk, up to 5.8 ms, fall mostly at its starting point, right after the scenario changes. Occlusion scans all 9,104 sections and still costs under 0.1 ms.
- **Closing the stairs.** 5 to 9 µs of logical work, then 0.36 to 0.68 ms to compare every part with its entities. No part is rebuilt.
- **Changing stage.** About 1, 16, 29, and 43 ms for stages 01 to 04, plus 0.3 to 0.6 ms of projection. Each stage replays every earlier intervention, and each intervention revalidates the supports of the whole district. This causes a visible hitch of up to 46 ms.
- **Resources.** Mesh and section counts return to the same values after each cycle. Materials settle at 45. Process memory grows from 0.46 to 0.52 GiB, mostly during the first pass. Six cycles are too few to rule out a slow leak.

These figures describe one fast desktop computer. Laptops, integrated GPUs, and other systems were not tested.

## Checks

- 73 automated tests pass: 29 in the core, 28 in the district, and 16 in the headless application.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` are clean.
- Every link is walked both ways by the real movement function. Each surface is also pushed against from 16 directions with steps of 1.7 m.
- The figure stays visible at the center and near the corners of every walkway, according to the same geometric test that hides sections.
- The captures were examined one by one. The keyboard paths were driven by scripts. **A person has not yet completed the walkthrough**, and nobody has done the observer test of section 5.2.

Fallback walked from one end of each closed edge to the other, within the isolated block:

| Closed edge | Route walked |
|---|---|
| A–V0 | A → R0 → V0 |
| V0–D | V0 → R0 → R3 → D |
| A–R0 | A → V0 → R0 |
| R0–R3 | R0 → A → H3 → R3 |
| R3–D | R3 → H3 → D |
| A–H3 | A → R0 → R3 → H3 |
| H3–D | H3 → R3 → D |
| V0–R0 | V0 → A → R0 |
| R3–H3 | R3 → R0 → A → H3 |

## Differences from the plan

- **Toolchain.** Bevy 0.20 needs a recent compiler, so `rust-toolchain.toml` pins Rust 1.97.1.
- **Diagonals.** Plazas have a cut corner where a diagonal route leaves. This replaces the triangulated wedges with one shared edge.
- **V0.** The forecourt measures 4.5 m instead of 3 m, so that the ramp, the lane, and the porch each get a full opening.
- **Pump room.** The lane crosses it between the two bridges, at the elevation given by the plan.
- **Foundry.** The west workshop has a loading bay that closes in stage 03 and partly reopens in stage 04. It makes a walkable surface actually disappear.
- **Stage keys.** 7, 8, 9, and 0 also work in the player view.
- **Extra controls.** F7 shows eras and F8 the cutaway. The plan asks for both without naming a key.

## Known limitations

- Hiding works on whole sections. A roof edge or a balustrade can stay in view around an opened roof.
- Roof parts above the sight line can still cover much of the foreground, especially in the nave and beside the lane.
- Contacts establish plausible support. They do not model loads or strength.
- The contacts of chamfered plazas use their bounding rectangle. Movement and visible geometry use the exact outline.
- The explorer cannot fall. This is deliberate for this study.

## Before P2

1. Walk the district by hand and settle the camera and roof heights first. Everything generated later depends on them.
2. Validate supports only around an intervention, with the current full check as the reference. Generation will apply many more operations than the three used here.
3. Move building recipes out of `massing.rs` only when a second layout needs them.
4. Repeat the measurements on a modest GPU before increasing density.
