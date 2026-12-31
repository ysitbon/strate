# P1.6.2b results

The player can now turn the camera all the way around the figure. The keys follow the screen, and the city gives way for the side one looks from.

**Delivered for review.** Every figure below comes from scripts and tests on real frames or without a window. Nobody has played it by hand yet: the feel of the mouse and the picture in motion are [for the project owner to judge](#review-it-by-hand). P1.6.2 is the accepted baseline, and the first view is the same. No part, collision, route or identifier of the world changed.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Input | Action |
|---|---|
| J / L | Turn by 45°. Presses add up, and the opposite key turns back at once |
| Middle mouse button and drag sideways | Turn freely, as fast as the hand |
| K | Return to the original 45°, the shortest way |
| Backspace | Return to the start and to the original camera |

The panel (T) holds the mouse sensitivity, 0.25° per pixel, and the duration of a turn, 0.35 s. The overlay shows the angle.

![The stair of the works at +6.8 m, from four sides](captures/p1-6-2b/stairs-of-the-works.jpg)

The figure does not move between these four pictures. In the upper two, the wall between the flights stands behind it and is whole. In the lower two, the same wall would hide the flight, so it is cut along it. [The video](clips/p1-6-2b/turning-on-the-stairs-of-the-works.mp4) turns all the way around at 6.8 m, then the other way at 14.8 m.

| Place | From four sides | Full turn |
|---|---|---|
| Residence | [Hall](captures/p1-6-2b/hall-of-the-residence.jpg) | [Corridor, then first stair](clips/p1-6-2b/turning-in-the-residence.mp4) |
| Lower street | [Street](captures/p1-6-2b/lower-street.jpg) | [Street](clips/p1-6-2b/turning-in-the-street.mp4) |
| Upper street | [Closed door](captures/p1-6-2b/upper-door.jpg) | |
| P1 district | | [Gallery](clips/p1-6-2b/turning-under-the-gallery.mp4) |

## How it works

[ADR-0003](../adr/ADR-0003-player-visibility.md#any-side) holds the decisions.

- **One angle for each frame.** It is settled before the figure moves. Movement, camera and visibility read the same one, so walking stays aligned with the screen in the middle of a turn.
- **A turn asked for by a key can be changed at any time.** It goes on at the speed it has, never overshoots, and ends on the exact angle whatever the length of the frames.
- **An inspection (F2) has its own orbit.** F1 comes back to the side that was left. When the window loses the focus, the drag ends there.

*Example: walk with the forward key held, and press J. The figure curves on the ground so that it always goes to the top of the screen. Release the forward key, and it stops while the view finishes its turn.*

### What had to change in the view

The rules of P1.6.2 already compared parts with the direction of the camera, but only ever ran from 45°.

| What went wrong while turning | Cause | Now |
|---|---|---|
| Nothing was decided again when only the camera turned | A decision was made when the figure moved | Also when the camera enters another sector of 1.5° |
| After a full turn, up to 2027 part states differed from the start | Each side went on from the one before | Each side is decided from the place where the figure stopped |
| A wall kept the height it had from its other face | The memory that steadies walls did not know the side | It counts only when the same face is seen |
| Gutters, ducts and rooftop parts hung in the air from some sides | Details followed a neighbor when their own building was gone | They leave with their building |
| Buildings left and came back within a few degrees | They waited 0.1 s to return | They wait 0.4 s while the view turns |
| A detail stayed cut after its wall no longer needed it | It still read the transition of that wall | It returns on its own |

The last one was also there before, without any turn. **It changes one accepted picture**: `works-catwalk` showed the end of the walkway with its railing gone and two posts left. The railing is complete now. The decision had always asked for it.

## Checks

**From 45°, nothing else changed.** 1,414 places of both layouts were decided with this version and with P1.6.2, with steps back and forth, and all decisions are the same. The 95 reference captures were compared too. Apart from the railing above and the tuning panel, which has two more lines, what differs is a few pixels, of the same order as between two runs of P1.6.2.

| Test | What it holds |
|---|---|
| `azimuth.rs`, 9 tests | Wrapping at 0/360, eight notches each way, presses that add up, reversals at every frame, no overshoot, any frame rate, mouse over keys, a hand that trembles at the end of a sector |
| `headless.rs`, 6 new tests | Keys, drag, lost focus, F1, F2 and Backspace. Walking follows the screen from 51 angles. Walking and turning together agree in each of 160 frames of uneven length |
| `turntable.rs`, 18 places of both layouts | See below |
| `report.rs`, `trail.rs`, F12 replay | A walk with turns is recorded and played back exactly. A report without an angle is read as seen from 45° |

`turntable.rs` turns the camera around a figure in the streets, the residence, the works at +6.7 and +14.8 m, the nave, a catwalk, a bridge, a gallery and narrow passages:

- A full turn, both ways, at 60 and 144 Hz, ends with the same camera, decisions and heights to the millimeter. Each side shows one view, whichever way one came.
- The floor under the feet is intact in every frame of a turn.
- From 12 sides, once the turn stops, nothing moves any more with frames from 5 to 33 ms.
- From 25 sides of every walkway, nothing hangs in the air.
- Four walls between flights, in the residence and the works, have one height on each of their sides.
- Walls between rooms keep one height all the way around.
- The upper door, open then closed, and the closable stairs of the P1 district pass the same full turns.
- The figure is entirely hidden from no side in more than 5 % of the places.

**At rest on the GPU.** `--still` found no changing pixel in the default view from 45°, 135°, 225° and 300°, over 9 to 11 places of the scale layout for each side.

**A full turn at rest, to look at or to repeat:**

```sh
cargo run --release -- --layout scale --record target/turns --clip turning
cargo run --release -- --layout scale --capture target/from-behind --azimuth 225
cargo test -p strate-sandbox turntable
```

## What it costs

Core i7-12700K, RTX 4080 SUPER, 1600 × 900, `--bench`. A turn is 360° in 4 s, from the place where *Still* stands.

| Layout | Scenario | Frame, median | p95 | GPU, median | Decision, median | p95 |
|---|---|---|---|---|---|---|
| Scale | Still | 16.7 ms | 17.8 to 18.7 | 1.0 ms | 3 µs | 4 µs |
| Scale | Walk | 16.7 ms | 21.5 to 21.6 | 1.0 ms | 6 µs | 4.7 ms |
| Scale | **Turn** | 16.7 ms | 18.5 to 19.0 | 1.2 ms | **1.0 ms** | 4.4 ms |
| P1 | Still | 16.6 ms | 18.3 to 19.4 | 0.9 ms | 3 µs | 4 µs |
| P1 | Walk | 16.6 ms | 18.7 to 19.6 | 1.0 ms | 5 µs | 1.0 ms |
| P1 | **Turn** | 16.7 ms | 18.3 to 19.0 | 0.9 ms | **0.3 ms** | 0.6 ms |

Frames were held near 60 Hz by the display, so they show that a turn fits, not how much room is left.

A decision costs the same as in a walk. A turn makes more of them: one for each 1.5°, so one in every frame at 90° per second and 60 Hz. In the 13 places of the scale layout, that is 3 to 7 ms in the median and 9.5 ms at worst, in the corridor of the residence. The P1 district stays under 1.5 ms. `what_turning_costs` in `turntable.rs` prints this table for another machine.

## Review it by hand

About ten minutes, with `--layout scale`.

1. **First view.** It should look like P1.6.2.
2. **Keys.** In the lower street, press J eight times, then L eight times. Press J then L in the middle of a turn. Press K from several sides. The view should never jump, nor go past its end.
3. **Mouse.** Hold the middle button and drag slowly, fast, then stop with the button held. The view should follow the hand and stay where it is left. Is 0.25° per pixel right for you?
4. **Walk and turn at once**, with keys then with the mouse. Forward should stay the top of the screen.
5. **Leave the window** with the button held, release it outside, and come back. The view should not follow the mouse.
6. **Stairs of the works**, near +6.7 m and +14.8 m. Turn all the way around. The wall between the flights should be whole behind the figure and cut in front of it, with one change for each side.
7. **Residence.** The same on its first stair, then in the corridor, the flat and the hall. Walls between rooms should not move.
8. **Upper door**, from both sides, open then closed (F6).
9. **Nave, viaduct, narrow passage and catwalk.** Turn slowly. Buildings should leave and return once, whole. Nothing should float.
10. **Stop anywhere.** Nothing should move or flicker.
11. **F2**, turn the inspection, then **F1**: the player view should be on the side you left. **Backspace** returns to the first view.
12. **F12** where something looks wrong, and send the folder.

Then turn in the P1 district: plaza, second crossing, gallery and nave.

Questions for the review: is 0.35 s right for a turn of 45°? Do buildings that come in the way while turning distract you?

## Limits

- **Large buildings fade in and out as the camera passes their corners.** This is what the view needs from there. The figure shows through as a silhouette for the quarter of a second it takes.
- **The figure can be entirely hidden**, mostly by the flights of an open stair or by a wall it stands against. Over 228 places it is in 2.8 % of the views from other sides, and in 3.5 % from the original one. Its silhouette shows there.
- **A building in front that hides two grounds** may be cut above one or the other as the camera turns, such as 0.1 or 1.8 m at the court. Each side always gives the same answer.
- **Three kinds of low parts end up to 0.4 m above the wall that holds them** from some sides: two kerbs of the toll house, one of the lodge, and a duct of the west workshop. They rest on what is left and do not float.
- **Thresholds were tuned from 45°.** They hold from every side in the tests, but only playing tells whether they please.
- **A fast display gets less room.** At 144 Hz, a frame lasts 6.9 ms, which a decision can take alone in the densest places. Walking has the same peaks.
