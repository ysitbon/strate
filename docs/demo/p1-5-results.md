# P1.5 results

This page records what P1.5 changed, how it was checked, and what is still open. It covers steps V1–V6 of [ADR-0003](../adr/ADR-0003-player-visibility.md) on the unchanged P1 district. P1.6 and later slices are not started.

**The project owner has not yet judged the hybrid view in motion.** Every image and clip below comes from a scripted run.

## The hybrid view

The first version of P1.5 opened a soft hole around the figure. The review found it insufficient: the player saw the figure, but not the room. The hybrid view shows the space instead.

- **Roofs and upper floors** of the occupied space leave the view.
- **Buildings in front** leave with everything attached to them.
- **Walls on the camera side** are cut 0.8 m above the nearest floor, and follow stairs. Far walls stay whole.
- **The next room** appears when the figure comes within 3.5 m of its doorway.
- **Bridges and docks** stay. The local dissolve opens them around the figure.

Brown faces are cuts. Shadows do not change, so a room keeps the light it has under its roof.

### Same pose, dissolve and hybrid

The dissolve is on the left, the hybrid view on the right.

| Place | What the hybrid view adds |
|---|---|
| ![Nave](captures/hybrid/nave.jpg) | **Nave.** The whole floor, the rear walls, and both ways out. Three supports stand and the front one is cut. |
| ![Gallery](captures/hybrid/gallery.jpg) | **Gallery.** The passage from the terrace to the courtyard, with its openings on both sides. |
| ![Courtyard](captures/hybrid/courtyard.jpg) | **Courtyard.** All four sides, the arcade, and the stairs behind it. |
| ![Toll hall](captures/hybrid/toll-hall.jpg) | **Toll House.** The hall, its two doorways, and the stairs that follow. |
| ![Second crossing](captures/hybrid/second-crossing.jpg) | **Second crossing.** The lane on the left. The bridge and the dock still cover part of the way, see the limits. |
| ![Under the bridge](captures/hybrid/under-the-bridge.jpg) | **Under the bridge.** The lane past the wall on the right. The bridge keeps its truss. |
| ![Under the foundry](captures/hybrid/under-the-foundry.jpg) | **Under the foundry.** The full flight and both landings, instead of the wing that covers them. |
| ![Lower Plaza](captures/hybrid/plaza.jpg) | **Lower Plaza.** No change. Nothing hides it. |
| ![Closed stairs](captures/hybrid/closed-stairs.jpg) | **Closed stairs.** Both gates stay solid, and the side entrance is in plain sight. |

### In motion

Same layout, identical movement.

| Clip | Shows |
|---|---|
| [Toll House](clips/hybrid/toll-house.mp4) | From the plaza through the hall, the stairs, the courtyard, and the arcade |
| [Foundry street](clips/hybrid/foundry-street.mp4) | Under the shared wing, then into the nave |
| [In and out](clips/hybrid/in-and-out.mp4) | Entering and leaving through the porch and the gallery |
| [Hesitating at a door](clips/hybrid/hesitating-at-a-door.mp4) | Small steps back and forth across a threshold |
| [Overlapping structures](clips/hybrid/overlapping-structures.mp4) | Second crossing, then the back stairs |
| [Under the bridge](clips/hybrid/under-the-bridge.mp4) | Walking below a deck, then stopping |

## Compare by hand

Start with `cargo run --release`.

| Key | Effect |
|---|---|
| F4 | Occlusion handling on or off |
| F9 | Hybrid view, dissolve alone, or P1 section hiding |
| V | Region to keep in view, mask, protected floor, candidate sections, reasons, masses, spaces |
| C | P1 framing, raised framing, last custom framing |
| T | Tuning panel. `[` `]` select, `-` `=` adjust, R resets one value, Delete resets all. Closing it logs the values. |

Keys follow their physical position on a US keyboard.

![Reasons, masses, spaces, and the tuning panel](captures/hybrid/diagnostics.jpg)

Top left, the reason why each mass gives way: roof (blue), cut wall (green), foreground (orange), left without support (yellow). Top right, one color for each mass that moves as one. Bottom left, the occupied space and the points that must stay in view. Bottom right, the tuning panel.

A good first session: walk the lane from the plaza to the back stairs, enter the gallery from the terrace, then climb to the nave. Then walk through the Toll House. Press F9 at each stop to compare the modes from the same pose.

## Measurements

Core i7-12700K, GeForce RTX 4080 SUPER, Vulkan, 2800 × 1575, release build, VSync off. The four modes ran one after the other on 25 December 2026, with nothing else running. Each value is the range of three passes of the same walk through the lane, porch, street, gallery, and courtyard.

| Walk | Off | Legacy | Dissolve | Hybrid |
|---|---|---|---|---|
| Frame, median ms | 2.37–2.38 | 2.42–2.46 | 2.56–2.61 | 2.44–2.47 |
| Frame, p95 ms | 2.65–2.72 | 2.72–2.83 | 3.09–3.12 | 2.85–2.90 |
| Frame, p99 ms | 2.91–3.00 | 2.98–3.06 | 3.33–3.43 | 3.13–3.16 |
| GPU, median ms | 1.24 | 1.26–1.27 | 1.78–1.79 | 1.62 |
| Draw calls, median | 15 | 19 | 15 | 15 |
| Materials | 17 | 44 | 17 | 17 |
| Memory, GiB | 0.50–0.51 | 0.52–0.55 | 0.59–0.61 | 0.51–0.53 |
| Local opening, median / p99 µs | 63 / 79 | 69 / 83 | 102 / 152 | 94 / 135 |
| Choosing masses, median / p99 µs | 0 | 0 | 0 | 2 / 431 |
| Sections opened locally, median / p99 | 0 | 0 | 97 / 108 | 50 / 78 |
| Parts that give way, median / p99 | 0 | 0 | 0 | 55 / 76 |

- **Hybrid against dissolve.** The hybrid view costs less on the GPU, because it draws fewer layers and opens half as many sections.
- **Choosing masses.** Most frames reuse the last decision. A new one typically takes 0.15 to 0.45 ms.
- **Standing still.** 2.33–2.36 ms, against 2.29–2.38 ms for the dissolve and 2.29–2.32 ms with masking off.
- **Changing stage.** Finding again what each part carries adds about 1.5 ms to an edit of 1 to 44 ms. Closing a gate adds 0.05 ms.
- **Final build.** A last fix to attached details came after this session. The hybrid mode was measured again: 2.45–2.47 ms median, 3.13–3.19 ms p99, 1.60–1.62 ms GPU.
- **Not measured.** A modest GPU, a laptop, and a larger city.

Draw calls count the indirect calls of the depth, shadow, and color passes. Bevy draws many meshes with each.

### Earlier baseline

The P1 build, measured the same day before the hybrid mode existed: 2.42–2.44 ms median, 2.71–2.95 ms p95, 3.01–3.37 ms p99, 1.13 ms GPU, 44–45 materials, 0.46–0.54 GiB. The dissolve then ran at 2.55–2.57 ms median and 1.72–1.75 ms GPU.

## Stability

Consecutive images at 30 Hz, 1600 × 900. A pixel counts as changed above 12 levels of 256. Moving the camera alone changes many pixels, so the first column is the reference.

| Largest change between two images | Off | Dissolve | Hybrid |
|---|---|---|---|
| Foundry street | 23.1 % | 23.2 % | 20.2 % |
| Gallery | 17.1 % | 18.0 % | 16.7 % |
| In and out | 23.3 % | 23.5 % | **34.3 %** |
| Overlapping structures | 32.9 % | 32.9 % | 32.9 % |
| Reversing | 18.4 % | 18.2 % | 18.9 % |
| Under the bridge | 16.8 % | 16.3 % | 21.9 % |
| Toll House | not recorded | 20.2 % | 18.3 % |
| Hesitating at a door | not recorded | 13.6 % | 8.2 % |

The peak of "In and out" is the large roof in front of the gallery, which sinks in 0.35 s as the figure climbs the street. At rest, at most 0.35 % of the pixels change between images. That is close to the 0.26 % seen with masking off, so nothing flickers.

## Checks

- 148 automated tests pass, 80 of them in the sandbox. Formatting and Clippy are clean.
- **Floor in use.** Every portal is crossed both ways with the far side hidden beforehand, in the three modes. The floor is whole on the first frame.
- **Nothing floats.** At every foundry stage and from the center of every walkway, no shown floor gives way and every part left standing still has a support. Walkways and their rails are the exception: they stay drawn even if the terrain below them is removed.
- **Stable decisions.** Hesitating anywhere settles. The order of the parts does not matter. Turning back reverses a transition from where it stands.
- **Same world.** One walk replayed in all four modes gives identical positions, floors, passages, parts, and revision.
- **Tests that can fail.** Ten rules were removed one at a time. Two removals went unnoticed at first, and tests were added for them. Each removal now makes a test fail.
- **Rendering.** The nine places were examined at 16:9, and six of them at 16:10. With and without bindless resources, 38 images were compared. At most 627 pixels of 1.44 million differ by more than 8 levels.

## Known limitations

- **Second crossing.** The bridge and the East Dock still cover much of the lane. Removing them would hide the route above, so only the local opening helps.
- **Leftover opening.** Under the bridge, a soft patch remains on a block beside the cut wall.
- **Return of attached beams.** An entrance beam can fade back in while the pylons below it are still rising.
- **Quick changes.** A large roof leaving the view is noticeable, as the table above shows. The durations can be tuned.
- **Spaces are declared by hand.** A room without a declared space is treated as open ground and keeps its roof unless that roof hides the surroundings.
- **Dark interiors.** The nave keeps the shadow of its roof.
- **Hardware.** One fast desktop computer.

## Next

1. The project owner walks the district and compares the modes with F9.
2. Remove the older modes once the hybrid view is accepted.
3. P1.6 follows [plan V5](plan-v5.md). It should keep these view settings and declare a space for each room.

## First version: the local dissolve

Kept for reference. These parts still apply: V1 protects the floor, V2 looks ahead, and V3 opens what the hybrid view leaves in place.

### Why P1 lost the floor and the route

| Player feedback | Cause in P1 |
|---|---|
| The floor stepped onto stays transparent | The active floor was protected from new hiding only. A deck already hidden still waited 250 ms, then faded in for 200 ms: close to 2 m of walking. |
| The destination, stairs, or next turn cannot be read | The test used three points of the body and one point 1.5 m ahead, at the height of the feet. It missed landings, turns, and slopes. |
| Occluders vanish abruptly, in whole pieces | Hiding applied to sections of about 5 m, in 100 ms, over a few opacity steps. |
| Too much disappears, or too little | A section that met one sight line left entirely. A roof just above that line stayed entirely. |

### What changed

1. **V1, active floor.** The floor under the feet is drawn in full on the first frame, whatever its state before. Near an open joint, so is the contact patch on the other side.
2. **V2, way ahead.** The real movement function walks up to 4.5 m along the current heading, over open passages only. The result bends around landings and stops at gates, walls, and drops. Up to four nearby thresholds also get a small opening.
3. **V3, local dissolve.** The shader removes only the pixels between the camera and that region. Buildings keep their outline and their shadows.
4. **V4, tuning.** Every parameter changes while playing, next to the P1 mode and the P1 framing.

### Before and after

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

![Mask, protected floor, and candidates](captures/p1-5/diagnostics.jpg)

**GPU cost of the dissolve.** It adds about 0.5 ms at 2800 × 1575, because overlapping fragments each evaluate the opening. Skipping fragments outside a bounding sphere saved only 0.03 ms and was dropped.
