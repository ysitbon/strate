# P1.6.2c results

The wheel brings the camera from the plan of the city down to the height of a person. Up close, walls and ceilings stand again, and the city surrounds the figure.

**Visually accepted, with known limitations.** The project owner played it by hand and accepted the zoom and the overall camera experience for this prototype iteration. Two older issues [remain open](#open-issues). Apart from that [manual playtest](#manual-playtest), every figure below comes from scripts and tests on real frames or without a window. P1.6.2b is the accepted baseline, and the first view is the same. No part, collision, route or identifier of the world changed.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Input | Action |
|---|---|
| Wheel, or two fingers on a pad | Closer and lower, or further and higher. Turning back answers at once |
| Middle click | Return smoothly to the distance and angle of the framing. The side stays |
| K | Return to the original side. The distance stays |
| C | Choose another framing, which is the new place to return to |
| F2, then F1 | Inspect freely, then come back to the side and distance that were left |
| Backspace | Return to the start and to the original camera |

![The same places from 6, 10, 18, 30.7 and 40 m](captures/p1-6-2c/walls-around-the-figure.jpg)

*From left to right: 6, 10, 18, 30.7 and 40 m. From top to bottom: behind a wall, beside a wall, in a corridor, in the corner of a room. The figure and the side of the camera are the same along a row.*

| Situation | From 6 to 40 m | In motion |
|---|---|---|
| Behind a wall, beside a wall, corridor, corner of a room | [Above](captures/p1-6-2c/walls-around-the-figure.jpg) | [Into the residence and out](clips/p1-6-2c/zooming-into-the-residence.mp4) |
| Doorway, stair of the works at +4.2, +12.8 and +14.8 m, alley | [Pictures](captures/p1-6-2c/doorway-stairs-and-alley.jpg) | [Climbing while zooming](clips/p1-6-2c/zooming-on-the-stairs-of-the-works.mp4) |
| Streets, covered passage, viaduct, catwalk | [Pictures](captures/p1-6-2c/streets-and-overhead.jpg) | [In the street](clips/p1-6-2c/zooming-in-the-street.mp4), [on the catwalk](clips/p1-6-2c/zooming-on-the-catwalk.mp4) |
| P1 district: plaza, bridge, gallery, hall, nave, porch | [Pictures](captures/p1-6-2c/p1-district.jpg) | [Plaza](clips/p1-6-2c/zooming-on-the-plaza.mp4), [under the gallery](clips/p1-6-2c/zooming-under-the-gallery.mp4), [through the toll house](clips/p1-6-2c/zooming-through-the-toll-house.mp4) |
| Full turn at the closest distance | | [Street, corridor, works](clips/p1-6-2c/zooming-then-turning.mp4) |
| Walking, turning and zooming at once | | [Street](clips/p1-6-2c/zooming-while-walking-and-turning.mp4) |
| Rapid reversals | | [Back and forth](clips/p1-6-2c/zooming-back-and-forth.mp4) |

## How the camera moves

[ADR-0003](../adr/ADR-0003-player-visibility.md#any-distance) holds the decisions.

**One number.** The zoom is the logarithm of the distance over the one of the framing. Equal steps then look alike at any distance: a notch is always 11 % closer, or 13 % further. One curve turns this number into a distance, a pitch and a place on screen.

| Distance | 6 m | 10 m | 18 m | 30.7 m | 40 m | 55 m |
|---|---|---|---|---|---|---|
| Pitch in P1 | 12° | 20° | 30° | **40°** | 47° | 55° |
| Pitch in the scale layout | 12° | 18.4° | 26.4° | 34.4° | **40°** | 48° |

- **The framing is on the curve, to the last digit.** The curve bends to go through it, so the scale layout and every other framing keep theirs, and the first notch tilts nothing abruptly.
- **It only goes one way.** Its slopes follow the rule of Fritsch and Butland, which never overshoots between two points.
- **The field of view stays at 28°.** The figure stands in the middle at the framing, and 10 % of the height below it at 6 m, which leaves room for what is above. It remains on the axis of the turn.
- **The motion is a critically damped spring, solved exactly.** It gives the same path at 30 and at 144 Hz, never goes past its goal, and stops on it. Each notch moves the goal, so notches add up.

The panel (T) holds the size of a notch, the duration, both limits, and how low the figure stands.

### What stays in the way

The camera never comes closer to avoid something. What gives way is decided first. When something that has to stay is in between, such as the flight above, the camera looks over it from higher up, never higher than the framing. The distance asked for is kept, and the pitch comes back half a second after the way is clear. The decision never reads this correction, so the two cannot chase one another.

## What changes up close

The first version kept the visibility of P1.6.2b at every distance. The project owner found that at close range it still looked like a model that had been cut open. The rules took three things for granted that only hold from above:

- **A wall cut at 1.8 m hides little.** It hides 2 m of ground from 40°, and 8 m from 12°. The legs of the figure disappeared behind walls cut to show them.
- **What is above the storey in use hides it.** A ceiling above the camera hides nothing, and was removed all the same.
- **Posts and low walls are thin.** From 6 m, a post covers the figure.

Now each wall, storey and building stands **whole**, is **cut** as before, or is **gone** when even its cut part hides the figure. Heights never slide, no hole follows the figure, and nothing is half transparent at rest.

- **What has to stay in view shrinks with the distance**, from the whole room to the figure and the ground at its feet. So walls stand again one after the other, the furthest first. Over 58 places, the busiest step of the zoom holds less than a quarter of the changes on average.
- **A wall leaves from one end to the other**, with its posts, sills, beams and details.
- **Floors, flights and railings keep what they had.** So do all decisions from the framing outward.

### Is the figure really in sight?

The silhouette is left out here. This counts how much of the figure walls hide in what is drawn, over 65 places in streets and 87 in rooms or on stairs, from eight sides each.

| Hidden by walls, on average | Rules of P1.6.2b | Now |
|---|---|---|
| P1, rooms and stairs, 6 m | 27.5 % | **0.3 %** |
| 10 m | 23.5 % | **0.6 %** |
| 18 m | 19.8 % | **8.0 %** |
| 30.7 m, the framing | 14.3 % | 14.3 % |
| 40 m | 10.0 % | 10.0 % |
| Scale, rooms and stairs, 6 m | 10.7 % | **0.2 %** |
| 10 m | 11.0 % | **0.5 %** |
| 18 m | 9.8 % | **3.3 %** |
| 30.7 m | 7.2 % | **6.0 %** |
| 40 m, the framing | 5.5 % | 5.5 % |
| Scale, streets, 6 m | 8.6 % | **0.2 %** |
| P1, streets, 6 m | 5.7 % | **1.0 %** |

- **Nothing more is opened for it in the rooms**: 76 % of the walls around the figure stand at 6 m in the rooms of the scale layout, against 73 % with the former rules, and 81 % against 80 % in P1. In the streets of the scale layout it is 82 % against 90 %, because buildings in front leave to their foot.
- **The camera has to look over something** in 2 to 8 % of the views from 6 m, against 20 to 63 %.
- **On foot from 6 m**, along seven walks through streets, doors, rooms and stairs, a wall covers a third of the figure in 0 to 8 % of the frames, and for 11 frames in a row at most. That is the time it takes to leave.

`cargo test --release -p strate-sandbox what_each_distance_shows -- --ignored --nocapture` prints the table. With `CUTAWAY=1`, it uses the former rules.

## Checks

**From the framing, nothing else changed.** 1,245 views of both layouts were decided with this version and with P1.6.2b, and all decisions are the same. The 95 reference captures were compared at 1600 × 900. What differs is the text of the overlay, the panel, which has five more lines, and a few pixels of grain and of debug lines.

**At rest from 6 m, no pixel of the default view changes**, at 32 places of both layouts with `--still`. The captures of the scale layout were also looked at in 16:10 from 6 m. Everything else was seen in 16:9.

The workspace passes 439 tests, with fmt and Clippy clean.

| Test | What it holds |
|---|---|
| `zoom.rs`, `glide.rs` | The framing is exact for every preset. Distance and pitch only go one way. Limits, notches that add up, reversals, no overshoot, any frame rate |
| `clearance.rs` | It rises, waits, and comes back. It never rocks along a colonnade, and does not depend on the frame rate |
| `dolly.rs`, 12 tests | Wheel, pad, middle click, K, C, F1, F2 and Backspace. Walking, turning and zooming agree in every frame. A zoom ends where it began, each step has one view, and a view that stopped stands still |
| `exposure.rs`, 5 tests | The figure is in sight and rooms stay closed. Three states only, one wall after the other. No stair moves. A full turn up close ends where it began, with less than 1 % of moves that go back at once |
| `foresight.rs`, `transition.rs` | What a turn needs gone in a moment stays gone, then comes back without delay |
| `report.rs`, `trail.rs`, F12 replay | A walk with zooms is recorded and played back exactly. A report without a zoom is read as seen from the framing |

Two defects of P1.6.2b came to light and are corrected. A wall split beside a stair could come back whole when one of its pieces should have left. A wall that left, was cut and left again within a moment could reappear for one frame. Neither showed in the reference captures.

## What it costs

Core i7-12700K, RTX 4080 SUPER, 1600 × 900, `--bench`, three passes of each build one after the other. *Zoom* goes from one end of the range to the other and back without a pause, from the place where *Still* stands. *Close* stands there at 6 m. *Everything* takes the walk of *Walk* while turning and zooming without a pause.

| Layout | Scenario | Build | Frame, median | p95 | GPU, median | Decision, median | p95 |
|---|---|---|---|---|---|---|---|
| Scale | Still | P1.6.2b | 16.6 ms | 18.7 to 19.0 | 1.0 ms | 3 µs | 5 µs |
| | | P1.6.2c | 16.7 ms | 18.7 to 18.8 | 0.8 ms | 7 µs | 8 µs |
| | Walk | P1.6.2b | 16.7 ms | 21.4 to 21.9 | 1.1 ms | 7 µs | 4.6 ms |
| | | P1.6.2c | 16.7 ms | 22.3 to 22.9 | 0.8 ms | 13 µs | 4.5 ms |
| | Turn | P1.6.2b | 16.6 ms | 19.1 to 19.2 | 1.3 ms | 1.1 ms | 4.4 ms |
| | | P1.6.2c | 16.7 ms | 19.0 to 19.2 | 1.0 ms | 1.0 ms | 3.9 ms |
| | **Zoom** | P1.6.2c | 16.6 ms | 19.1 to 19.5 | 0.8 ms | 7 µs | 1.2 ms |
| | **Close** | P1.6.2c | 16.6 ms | 18.7 to 19.1 | 0.7 ms | 7 µs | 8 µs |
| | **Everything** | P1.6.2c | 16.6 ms | 19.5 to 20.6 | 0.9 ms | 2.9 ms | 5.2 ms |
| P1 | Walk | P1.6.2b | 16.7 ms | 18.9 to 19.2 | 1.1 ms | 5 µs | 1.1 ms |
| | | P1.6.2c | 16.7 ms | 19.0 | 0.8 ms | 7 µs | 0.8 ms |
| | Turn | P1.6.2b | 16.6 ms | 18.7 to 19.0 | 1.0 ms | 0.3 ms | 0.6 ms |
| | | P1.6.2c | 16.6 ms | 18.2 to 18.4 | 0.8 ms | 0.2 ms | 0.6 ms |
| | **Zoom** | P1.6.2c | 16.6 ms | 18.5 to 18.7 | 0.8 ms | 5 µs | 0.5 ms |
| | **Everything** | P1.6.2c | 16.7 ms | 18.2 | 0.8 ms | 0.4 ms | 1.0 ms |

- **Frames were held near 60 Hz by the display**, so they show that all of this fits, not how much room is left. A few passes ran free, mostly in P1, at 6 to 7.3 ms a frame: those are left out of the frame times. The clock of the graphics card follows the load, so GPU times of two runs do not compare finely.
- **Looking over an obstacle** costs 15 µs at 6 m, and 50 µs at p95 when everything moves.
- **Decisions by steps.** The whole range of the zoom holds about 55 steps. A zoom across it in three seconds decides in one frame out of three, where a decision for every frame would cost up to 5 ms each in the residence. A step is worth 4 % of the distance, and each one is judged from the place where the figure stands, so nothing depends on the frame that happened to be drawn.
- **Foresight reuses what it finds.** A close turn of 90° per second costs one decision for each frame, as at the framing: 0.8 to 5.4 ms in the median over 13 places of the scale layout, against 2.3 to 5.6 ms. While it starts, it takes two. The longest frame of decisions is 11.2 ms, in the corridor of the residence, against 7.7 ms at the framing. On foot it only uses frames that decide nothing else. Without that limit, *Everything* took 8.6 ms at p95.
- **At 144 Hz**, a frame lasts 6.9 ms. A decision in the densest places can take most of it, as before.

`what_turning_costs` in `turntable.rs` prints the cost of a turn for another machine.

## Manual playtest

These are observations by the project owner, made by hand. They are not results of the tests above, and change none of them.

**Accepted** for this prototype iteration: the behavior of the zoom and the overall camera experience.

<a id="open-issues"></a>**Two issues remain open.** Both were seen before the adaptive zoom existed.

| Observed in play | What the automated checks say, and do not say |
|---|---|
| **Walls are cut inconsistently** from certain camera angles | Decisions from the framing match P1.6.2b in all 1,245 views compared. This shows that the zoom did not change them, not that every cut is consistent. |
| **Rare but persistent flicker** at specific places, even when standing still | `--still` found no changing pixel at 32 preset places from 6 m. It says nothing about other places, sides or distances. |

Their root causes are not confirmed. This page holds no exact location and no F12 report for either. [P1.7D](plan-v5.md#camera-and-rendering-stability) will reproduce them first, then look for causes. Until then, pressing F12 where one shows saves what is needed to replay it.

## Review it by hand

This list stays for later comparisons. About ten minutes, with `--layout scale`.

1. **First view.** It should look like P1.6.2b.
2. **Wheel.** One notch in, then one out. Then all the way in and out, slowly and fast. Reverse in the middle. Is the pace right? Does it tilt too much or too little?
3. **Middle click** from both ends, after a turn. The side should stay.
4. **Lower street, closest view.** Turn all the way around. Does it feel like a street?
5. **Residence.** Walk in from the street at 6 m, cross the hall and the corridor, enter the flat upstairs, stand in a corner. Are rooms closed enough? Is there a wall you miss, or one in the way?
6. **Zoom in slowly in the corridor.** Walls should stand again one after the other, whole. None should slide.
7. **Stairs of the works** at 6 m, up to +14.8 m and back, then turn on the landing. Railings stay in front of the figure and its silhouette shows through them.
8. **Under the viaduct, in the covered passage and on the catwalk**, from close and from far.
9. **Walk, turn and zoom at once.**
10. **C**, zoom, middle click. **F2**, move, **F1**. **Backspace**.
11. **Stop anywhere.** Nothing should move or flicker.
12. **F12** where something looks wrong, and send the folder.

Then the P1 district: plaza, bridge, gallery, toll house and nave.

The acceptance covers the whole, and does not answer these questions one by one: is 6 m close enough, or too close? Do walls come back at the right distance between 18 and 10 m? Does the camera that looks over a flight disturb you?

## Limits

These come from the design and the measures. The [issues seen in play](#open-issues) come on top.

- **Railings and flights in front of the figure stay.** This is the accepted behavior of stairs. Up close they cover more of it, and the silhouette shows through.
- **Two solids of the P1 undercroft hide the figure entirely from some sides**, the core of the east dock and the frame of the ramp to the nave. They carry the ground above, so they stay. This is 0.7 % of the views from the streets of P1 at 6 m.
- **At 18 m, P1 rooms still hide 8 % of the figure.** The plan of the room counts more than the figure there, by design.
- **A building in front leaves by whole wings.** From 6 m a street may lose the side the camera is on.
- **Storeys above come back as one block**, once none of them is in the way.
- **A few buildings change for a single step of the zoom** near a threshold, in the works and in the lane of P1. The rules of the framing already did.
- **A fast flick of the mouse** can reach a side before a wall has left. It takes an eighth of a second.
- **The front of the works comes back, then is cut**, a few steps before its door is reached on foot.
- **Thresholds were tuned on pictures and measures.** The playtest accepted the result as a whole, not each value.
