# P1.5 results

This page records what P1.5 changed, how it was checked, and what is still open. It covers steps V1–V4 of [ADR-0003](../adr/ADR-0003-player-visibility.md) on the unchanged P1 district. P1.6 and later slices are not started.

**A person has not yet judged the result in motion.** Every image and clip below comes from a scripted run.

## Why P1 lost the floor and the route

| Player feedback | Cause in P1 |
|---|---|
| The floor stepped onto stays transparent | The active floor was protected from new hiding only. A deck already hidden still waited 250 ms, then faded in for 200 ms: close to 2 m of walking. |
| The destination, stairs, or next turn cannot be read | The test used three points of the body and one point 1.5 m ahead, at the height of the feet. It missed landings, turns, and slopes. |
| Occluders vanish abruptly, in whole pieces | Hiding applied to sections of about 5 m, in 100 ms, over a few opacity steps. |
| Too much disappears, or too little | A section that met one sight line left entirely. A roof just above that line stayed entirely. |

## What changed

1. **V1, active floor.** The floor under the feet is drawn in full on the first frame, whatever its state before. Near an open joint, so is the contact patch on the other side.
2. **V2, way ahead.** The real movement function walks up to 4.5 m along the current heading, over open passages only. The result bends around landings and stops at gates, walls, and drops. Up to four nearby thresholds also get a small opening.
3. **V3, local dissolve.** The shader removes only the pixels between the camera and that region. Buildings keep their outline and their shadows.
4. **V4, tuning.** Every parameter changes while playing, next to the P1 mode and the P1 framing.

`strate-core` and the district are untouched. A test replays the same walk with masking off, legacy, and dissolve: positions, floors, passages, parts, and revision are identical.

## Before and after

P1 on the left, P1.5 on the right, from the same poses and the P1 camera.

| | |
|---|---|
| ![Second crossing](captures/p1-5/second-crossing.jpg) Second crossing | ![Gallery](captures/p1-5/gallery.jpg) Gallery |
| ![Closed stairs](captures/p1-5/closed-stairs.jpg) Closed stairs | ![Under the foundry](captures/p1-5/under-the-foundry.jpg) Under the foundry |
| ![Under the bridge](captures/p1-5/under-the-bridge.jpg) Under the bridge | ![Nave](captures/p1-5/nave.jpg) Nave |

These clips show the legacy mode on the left and the dissolve on the right, with identical movement. The legacy side already includes the V1 fix.

| Clip | Shows |
|---|---|
| [Under the bridge](clips/under-the-bridge.mp4) | Walking below a deck, then stopping |
| [Onto a hidden deck](clips/onto-a-hidden-deck.mp4) | Standing on the deck that was just in the way |
| [In and out](clips/in-and-out.mp4) | Entering and leaving through the porch and the gallery |
| [Gallery](clips/gallery.mp4) | From the terrace to the courtyard |
| [Overlapping structures](clips/overlapping-structures.mp4) | Second crossing, then the back stairs |
| [Reversing](clips/reversing.mp4) | Quick reversals and diagonals |
| [Still at a boundary](clips/still-at-a-boundary.mp4) | Standing next to the gallery roof, with two small steps |
| [Foundry street](clips/foundry-street.mp4) | Under the shared wing, then into the nave |

## Compare by hand

Start with `cargo run --release`.

| Key | Effect |
|---|---|
| F4 | Occlusion handling on or off |
| F9 | Dissolve or P1 section hiding |
| V | Region to keep in view, mask, protected floor, candidate sections |
| C | P1 framing, raised framing, last custom framing |
| T | Tuning panel. `[` `]` select, `-` `=` adjust, R resets one value, Delete resets all. Closing it logs the values. |

Keys follow their physical position on a US keyboard.

![Mask, protected floor, and candidates](captures/p1-5/diagnostics.jpg)

![Tuning panel](captures/p1-5/tuning.jpg)

A good first session: walk the lane from the plaza to the back stairs, enter the gallery from the terrace, then climb to the nave. Press F9 at each stop.

## Measurements

Same computer and settings as the [P1 report](p1-results.md#measurements): Core i7-12700K, GeForce RTX 4080 SUPER, Vulkan, 2800 × 1575, release build, VSync off. The P1 build and the new one ran one after the other on 25 December 2026. Each value is the range of three passes of the same walk through the lane, porch, street, gallery, and courtyard.

| Walk | P1 build | Off | Legacy | Dissolve |
|---|---|---|---|---|
| Frame, median ms | 2.42–2.44 | 2.40–2.42 | 2.47–2.49 | 2.55–2.57 |
| Frame, p95 ms | 2.71–2.95 | 2.71–2.76 | 2.81–2.93 | 3.04–3.08 |
| Frame, p99 ms | 3.01–3.37 | 2.99–3.01 | 3.08–3.19 | 3.27–3.34 |
| GPU, median ms | 1.13 | 1.21 | 1.23 | 1.72–1.75 |
| Draw calls, median | not recorded | 15 | 19 | 15 |
| Materials | 44–45 | 17 | 44 | 17 |
| Occlusion, median / p99 µs | 65 / 78 | 64 / 77 | 69 / 85 | 99 / 129 |
| Preview, median / p99 µs | none | 19 / 38 | 19 / 39 | 20 / 39 |
| Sections given to the shader, median / p99 | none | 0 | 0 | 97 / 108 |

- **GPU.** The dissolve adds about 0.5 ms at this resolution. The depth prepass goes from 0.07 to 0.37 ms and the color pass from 0.29 to 0.45 ms, because overlapping fragments each evaluate the opening. Skipping fragments outside a bounding sphere saved only 0.03 ms and was dropped. A modest GPU may feel this cost and has not been tested.
- **CPU.** Looking ahead and choosing sections add about 55 µs per frame.
- **Standing still.** 2.35–2.38 ms with the dissolve, against 2.23–2.29 ms for the P1 build.
- **Stage changes.** The hitch of up to 47 ms is the same as in P1. It comes from the logical edit.
- **Memory.** 0.48 to 0.58 GiB over the run, against 0.46 to 0.54 GiB for P1.
- **Start.** Shader compilation happens during the 2.5 s of warm-up, which is not measured.

Draw calls count the indirect calls of the depth, shadow, and color passes. Bevy draws many meshes with each.

## Stability

Consecutive images at 30 Hz, 1600 × 900. A pixel counts as changed above 12 levels of 256.

| Largest change between two images | Off | Legacy | Dissolve |
|---|---|---|---|
| Under the bridge | 16.8 % | 20.3 % | 16.3 % |
| Reversing | 18.4 % | 18.2 % | 18.2 % |

With masking off, all of the change comes from the moving camera. The dissolve adds none under the bridge, while the legacy mode pops. At rest near the gallery roof, at most 61 pixels of 360,000 move by more than 4 levels, so the grain does not sparkle.

## Checks

- 111 automated tests pass, 54 of them in the headless application. Formatting and Clippy are clean.
- **Floor.** The five V1 tests fail on the P1 code. Every portal is crossed both ways with the far side hidden beforehand, in both modes.
- **Seams.** Every section is ready before the opening reaches it, at 30, 60, and 120 Hz and with slow fades. A section that was still easing in would show its outline.
- **Body.** From the center of every walkway, whatever crosses the sight line is fully open there. Rails, at most 0.2 m thick, are the exception.
- **Tests that can fail.** Removing the floor protection, the early margin, or the rule for slender parts makes tests fail.
- **Rendering.** Every player view was examined at 16:9, and four of them at 16:10. Inspection, the foundry cutaway, and the route overlay still work. The shader draws the same images with and without bindless resources.

## Known limitations

- **Large interiors.** In the nave, the opening shows the figure and the next steps but little of the room. The legacy mode shows more of it by removing the roof. A wider radius helps, at the expense of the building.
- **Isolated openings.** The opening over a nearby threshold can look like a separate hole in a roof, for instance over the courtyard door.
- **Foreground.** Buildings between the camera and an empty part of the street still cover it. Only the route is cleared. The raised framing covers less with walls and more with roofs, so P1 remains the default.
- **Rails and beams.** Thin parts can cross the figure or the route.
- **Diagnostic views.** Protected floors and candidates are shown in the dissolve mode only.
- **Hardware.** One fast desktop computer. No laptop, integrated GPU, or other system.

## Next

1. A person walks the district, compares with F9 and C, and settles the radii and the framing.
2. Remove the legacy mode once the dissolve is accepted.
3. P1.6 follows [plan V5](plan-v5.md). It should keep these view settings.
