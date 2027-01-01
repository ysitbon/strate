# P1.7A results

Behind the courtyard of the scale layout, the ground now falls away. A loop of sloping streets goes down under a viaduct, through a covered passage, up a terraced court, over the roofs and back to where it began.

```sh
cargo run --release -- --layout relief
```

![The player crosses the lane walked a minute earlier, 7.6 m above it](captures/p1-7a/roof-crossing.png)

| | Measured |
|---|---|
| Walk, once around | 159 m |
| Walkable elevations of the loop | 10.80 m, from −7.20 to +3.60 m |
| Climbed, then descended, in one turn | 10.80 m each |
| Height of the architecture | Up to +43.5 m, 40 m over the highest walkway |
| Depth under the walk | The floor of the Sink at −27 m, 19.8 m under the lowest walkway and 30.6 m under the crossing |
| Crossing over the lane | 7.6 m from floor to floor, no portal between them |
| Shortcut | 28 m instead of 46 m from the passage to the service stair |

**Human acceptance is pending.** Scripts walked every route and cameras took every picture below. They cannot tell whether someone finds the way back, recognizes the lane from above, or believes in the place. A [list](#review-it-by-hand) is ready for that.

## Where it comes from

The P1.6 section is a good stair with flat streets at both ends. Its streets lie on one level each, its flights repeat two rises, and every walkway is a rectangle along the axes. Nobody had to adapt to anything.

Here four things came first, and the streets had to go around them.

| First | What the streets do about it |
|---|---|
| **The Sink**, a shaft down to the rock | The lane follows its rim. The passage and the court go around it. Only the crossing spans it |
| **The viaduct**, whose piers go down to the rock | The lane narrows beside a pier. The crossing leans by 7° to pass between two rows |
| **The slope** from the courtyard down to the tannery | No street is level for long. Landings fall where doors and bends needed them |
| **Old plots**: cooperage, tannery, mill | Streets turn at their corners. Later rooms bridge the alley and the passage |

![Circulation, seen from above](plans/p1-7a/relief-plan.svg)

Each bend, change of grade and narrowing has one reason:

| Place | What happens | Why |
|---|---|---|
| Street | Bends twice, narrows from 5.3 to 3.7 m, then five steps | The corner house stands askew on the older line of the street |
| Lane | 11 %, then 12 %, a sill, seven steps, 13 % | It drains the street. Its steps are where the rim drops |
| Gully | Widens by a bay over the Sink | A buttress of the rim, used as a place to stop |
| Passage | Bends by 2 m halfway, 6 % to 7 %, then eight steps | It goes around the pier of the tannery |
| Court | Two terraces, a ramp on one side and a stair on the other | The hill behind is retained in two steps |
| Mill | Three flights around two landings of different heights | The stair was added outside an older shell |
| Crossing | 3 m wide and askew | An old flume that joined the mill to the cooperage |
| Service stair | Three flights, two turns, then an alley under rooms | It takes what was left behind the cooperage |

## The walk

![Profile of the walk, with its grades and its covered stretches](plans/p1-7a/relief-profile.svg)

```mermaid
flowchart LR
    Yard["Courtyard<br>of the scale layout"] <--> Street["Street<br>−1.70 to −3.00"]
    Street <--> Bend["Street bend<br>−3.82"]
    Bend <--> Lane["Lower lane<br>−4.15 to −6.49"]
    Lane <--> Mouth["Passage mouth<br>−7.20, lowest"]
    Mouth <--> Passage["Covered passage<br>−6.90 to −5.30"]
    Passage <--> Court["Terraced court<br>−3.80 and −2.60"]
    Court <--> Mill["Mill stairs<br>−0.73, +1.65"]
    Mill <--> Roof["Roof crossing<br>+3.60, highest"]
    Roof <--> Service["Service stair<br>+1.73, −0.82, −2.35"]
    Service <--> Bend
    Mouth <-->|"gate"| Conduit["Conduit<br>−5.35, −3.70"]
    Conduit <--> Service
    Roof -. "above, no portal" .- Lane
```

| | Place | In the player's view |
|---|---|---|
| A | [Street bend](captures/p1-7a/street-bend.png) | The street opens onto the viaduct. The crossing is already overhead, with no visible way up |
| B | [Lower lane](captures/p1-7a/lower-lane.png) | Downhill between the rim and the houses, then under the viaduct |
| C | [Gully](captures/p1-7a/gully.png) | A bay over the Sink. The tannery closes the view ahead |
| D | [Covered passage](captures/p1-7a/covered-passage.png) | Low and narrow, with a bend that hides the exit |
| E | [Terraced court](captures/p1-7a/terraced-court.png) | Release: open sky, sunlight and two levels |
| F | [Upper court](captures/p1-7a/upper-court.png) | The lookout shows the Sink again, from the opposite side |
| G | [Mill stairs](captures/p1-7a/mill-stairs.png) | Three flights along the outside of the mill |
| H | [Roof crossing](captures/p1-7a/roof-crossing.png) | The lane, the bend and the court, all in one view, and the piers going down out of sight |
| I | [Service stair](captures/p1-7a/service-stair.png) | Down behind the cooperage and through an [alley](captures/p1-7a/alley.png), back to the bend |

Clips in the normal player camera: [the loop](clips/p1-7a/the-loop.mp4), [the other way around](clips/p1-7a/the-loop-backward.mp4), [turning on the crossing](clips/p1-7a/around-the-crossing.mp4), [the shortcut](clips/p1-7a/the-shortcut.mp4).

![The bend, the lane, the crossing and the stairs on one picture](captures/p1-7a/along-the-lane.png)

More views: [the whole loop from above](captures/p1-7a/overview.png), [the Sink between the streets](captures/p1-7a/into-the-sink.png), [back over the lane](captures/p1-7a/above-the-lane.png), and [the closed gate from its other side](captures/p1-7a/gate-closed-above.png).

### One street over another

![Section through the crossing, the lane and the Sink](plans/p1-7a/section-crossing.svg)

The crossing and the lane share their place in plan. Each keeps its own elevation, and the way from one to the other is more than 30 m long. The flume stands on a pier in the Sink and on two abutments of its own. It rests on neither house.

![Section along the lane](plans/p1-7a/section-lane.svg)

### What the crossing shows

Lines of sight were cast from the player camera on the crossing, through what it draws. They reach −20.8 m, which is 24 m under the feet. Places more than 8 m under the feet cover 5 % of the picture. The lane is in view as well. A test keeps all three.

### The shortcut

The conduit leads from the passage mouth up to the foot of the service stair, and skips the court, the mill and the roofs. F6 closes the gate at its upper end.

| [Open](captures/p1-7a/gate-open.png) | [Closed](captures/p1-7a/gate-closed.png) |
|---|---|
| ![The conduit with its gate open](captures/p1-7a/gate-open.png) | ![The same place with the gate closed](captures/p1-7a/gate-closed.png) |

Closed, the controller stops at the gate from both sides and the router returns a way of 46 m by the lane. The loop stays whole in both directions. Reopened, the way of 28 m returns. The gate refuses to close on someone who stands in it.

## Next to the scale layout

Both were counted by the same script.

| | Scale | Relief |
|---|---|---|
| Walkways | 73 | 124, of which the 73 of scale |
| Sloping streets | None | 11, 178 m², at eight grades from 6 to 14 % |
| Flights, and how many different rises | 15 and 2 | 14 more, with 12 rises from 0.82 to 2.55 m |
| Levels of the flat walkways | 14 | 30 |
| Walkways with an edge off the axes | None | 15 |
| Parts | 4,107 | 5,177 |

Relief contains the whole scale section. It takes back what closed it to the north, and sets the upper floors of one house back from the lane. Both changes are in `relief/` and the scale layout does not know about them. Its parts, walkways, portals, spaces, volumes and identifiers, and those of the P1 district, were printed by this branch and by `main`: 7,703 lines, identical. So are its survey sheets.

## What changed in the engine

Only what the streets needed, in `strate-core`:

- **`Surface::sloped`** makes a floor from its corners, sloping in any direction. It refuses corners out of one plane: a warped stretch of street is split in two along a diagonal. Two such floors meet by the rules that existed before. There are no fake slopes made of tiny steps.
- **`ConvexPolygon::inscribed_rect`** finds a large rectangle inside an outline, not always the largest. Its size is finite and positive, and its corners stay inside up to rounding. It returns nothing for an axis without direction, or for an outline so thin that rounding hides its inside.

Under a street, the plate and the ground stay inside its outline, down to their lowest corners. Their bounding box, or the underside of a sloping plate, would stand in whatever lies beside and lower. Joints are the exception, and a test tells them from intrusions:

| Solid | May leave its street | How far |
|---|---|---|
| Plate and ground of a street | No | Less than 1 mm |
| Curb | Past its two square ends, always under the paving: into the floor it joins, or past the next curb at a sharp corner | Up to 27 cm. Past a curb, 1 dm² at most |
| Plate of any other walkway, such as the crossing | Only into floors that it is linked to | Up to 37 cm, at the corners of the crossing |

Everything else belongs to the demo: streets in `relief/streets.rs`, elevations in `relief/levels.rs`, the ground under a street and its curbs in `ground.rs`. Movement, portals, access and contracts are unchanged.

## Checks

| Contract | Result on the whole layout |
|---|---|
| S1 volumes, shafts and voids | No fault |
| S2 clear width at thresholds | No fault |
| S3 stairs: risers, treads, landings, headroom | No fault. Least headroom over a flight: 2.70 m |
| S6 headroom over walkways | No fault, 2.60 m required. Least: 2.70 m |
| Rebuild with the gate closed | No threshold moved, and the gate stays closed |

Each of these mistakes is built on purpose, and has to be found:

| Mistake | Found by |
|---|---|
| A low slab over the lane | S6 |
| A column in the covered passage | The contracts, and the controller, which stops there |
| A floor over the last steps of the service stair | S3, too little headroom |
| A landing 5 cm off the end of its slope | The plan is refused: no shared edge |
| A link between two streets one above the other | The plan is refused |
| A street over another one, without a link | No way is found, and walking never changes level |

And these are walked by the real controller: the loop both ways, every link both ways, the loop with the gate closed, and pushes against every edge. None leaves a walkway, enters a solid or changes level without a portal.

`cargo test --workspace`, `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass: 511 tests, 33 of them new, and 3 ignored as before. The sandbox judges the new layout from its walkways, all around and at every distance: nothing floats, no shown floor gives way, and every guardrail belongs to a floor.

## The view

The camera and its rules are unchanged. Two things that did not read well were worked around in the architecture.

- **The crossing used to rest on two houses.** A mass that carries a visible walkway is never cut, so both stood in front of the lane. The flume got abutments of its own.
- **A house used to sweep across the picture in the lane.** Its upper floors now stand back by 3.2 m. This is a [workaround for P1.7D](#the-house-that-moved-for-the-camera), not an example to follow.

![The same places from three other sides, and from 6 m](captures/p1-7a/other-sides-and-close.jpg)

Rows: lane, gully, passage, court, mill stairs, crossing, service landing. Columns: seen from 135°, 225° and 315°, then from 6 m.

### Seen for P1.7D

| What | How to see it again |
|---|---|
| The figure is only an outline for 1.4 s of a 41 s walk, and for 1.1 s the other way around. It passes under its own route, and masses that carry a walkway stay | `--record <directory> --clip the-loop`, service landing and alley. Turning the camera by 90° clears it |
| The cut edge of the corner house is jagged along the sloping street. Each section is cut at the height of the ground next to it, and the ground slopes | `--capture <directory>`, `street-bend` |
| `sight defects` also counts places where the camera stands inside a tower, which is then not drawn. The figure is in plain view there | `--record <directory> --clip the-loop`, roof crossing |

All with `--layout relief`.

### The house that moved for the camera

`north-house` belongs to the scale section and stands between the lane and the courtyard. In the lane, the player camera passes through the wall of its upper floors. Relief moves that wall from z = −60.0 to −56.8 m above +12.1 m. Nothing in the history of the house explains the setback.

P1.7D takes this as a regression scenario:

1. In `demos/district/src/relief/skyline.rs`, delete the lines that withdraw `north-house/mass` and build it again. The house of the scale layout returns.
2. Run `cargo test -p strate-sandbox no_house_passes_right_in_front_of_the_camera_of_the_lane`. It walks the lane from x = −12 m westward, 0.75 m at a time, seen from the original side.
3. To see it, run `cargo run --release -- --layout relief --record <directory> --clip the-loop`.

| Position on `lane/narrow`, x | Image filled by something nearer than 8 m, former house |
|---|---|
| −13.5 m | 3 % |
| −18.0 m | 15 % |
| −20.25 m | 33 % |
| −21.0 m | 62 % |
| −21.75 m and beyond | 0 % |

The test allows 2 %. It has to pass with the former house, through the camera or its rules and with no rule for this one house. Keep both versions of the house until then, as a [controlled comparison](plan-v6.md#p17d-camera-and-rendering). The setback goes away once the former one passes. The other sides and distances have to be tried as well: the test covers one side only.

Until then, this is the only house of relief whose walls were moved for the view, and no other should follow. The abutments of the crossing were added for the view too, but a flume has its own reasons to stand on them. [Later architecture](plan-v5.md#camera-and-rendering-stability) does not depend on where the camera stands. [ADR-0004](../adr/ADR-0004-player-camera.md) compares new treatments of the view before P1.7B, and adopts none yet.

No pixel changes at rest in 24 places of the walk, seen from the original side, in any of the variants of `--still`. Other sides and distances were not scanned, and neither was the picture in motion.

## What it costs

Core i7-12700K, RTX 4080 SUPER, default window, `--bench-walk`, three passes, one layout after the other. Walks differ, the scenario does not: relief walks its loop.

| Layout | Scenario | Frame, median | p95 | GPU, median | Draw calls | Decision, median | p95 |
|---|---|---|---|---|---|---|---|
| Scale | Still | 16.6 to 16.7 ms | 17.7 to 18.1 | 2.0 to 2.1 ms | 299 | 4 µs | 6 µs |
| | Walk | 16.6 to 16.7 ms | 20.0 to 20.1 | 2.1 ms | 500 | 9 µs | 3.2 ms |
| Relief | Still | 16.7 ms | 17.9 to 18.2 | 2.1 ms | 383 | 5 µs | 7 µs |
| | Walk | 16.8 to 16.9 ms | 19.6 | 2.1 to 2.2 ms | 308 | 9 µs | 2.2 ms |

- **The display held passes 2 and 3 near 60 Hz**, so they show that relief fits, not how much room is left. Pass 1 ran free and is left out: 14.1 ms in the median on the walk in scale, 14.8 ms in relief.
- **Movement** reads 18 nearby solids in the median, against 19 in scale.
- **Building the layout** takes 126 ms, against 83 ms for scale and 150 ms for the P1 district, as the median of nine runs.

## Corrected after the code review

The review of the first version found two faults in the geometry. Each was reproduced by a failing test first.

| Fault | Measured before | Now |
|---|---|---|
| `inscribed_rect` only compared seventeen slices across the outline. A strip that leans has nothing in common between two of them | 1.00 × 0.00 m, in a strip 16 m long | A rectangle around the middle of the outline competes with the slices. Every candidate is checked against every edge |
| The underside of a sloping plate lies uphill of its top, out of the rectangle it was built on | 6.1 cm out for `lane/narrow`, 24 to 27 cm for the flights | 0. The top stops short by the same length |

378,043 random outlines, from 3 mm to 100 m, all gave a valid rectangle, except 35 threads about 0.1 mm wide, which gave none.

What the corrections changed, from a listing of every walkway, threshold and part by both versions:

- **25 plates are shorter** at their uphill end, and nothing else moved by more than 0.1 mm. No part, walkway or threshold came or went. Scale and the P1 district are identical.
- **Two views differ.** Seen from the [covered passage](captures/p1-7a/covered-passage.png) and the [upper court](captures/p1-7a/upper-court.png), one flight is now drawn that used to give way. It is the first of the conduit in the passage. The clips show the former version.
- **Two sections were drawn again.** In the one through the crossing, three blocks of ground are gone: their face lies exactly on the plane of the section, and rounding decides.

| Relief, two passes of `--bench-walk` each, in turn | Before | After |
|---|---|---|
| Frame on the walk, median | 16.6 to 16.8 ms | 16.4 to 16.8 ms |
| Frame on the walk, p95 | 19.4 to 19.8 ms | 19.3 to 19.7 ms |
| GPU on the walk, median | 3.5 to 4.5 ms | 3.1 to 4.5 ms |
| View decision, p95 | 2.20 to 2.26 ms | 2.23 to 2.26 ms |
| Movement, median | 4.4 to 4.5 µs | 4.5 to 4.6 µs |
| Building the layout | 108 to 119 ms | 109 to 124 ms |

Every range overlaps or nearly so: no cost shows. The display held 60 Hz at 2800 × 1575, so these GPU times compare with each other and not with those above.

## Review it by hand

About ten minutes, with someone who has not seen the plan. Keys 1 to 6 jump to the places, and Backspace returns to the start.

1. From the start, go through the arch and down the street. Without help, get onto the bridge overhead.
2. On the bridge, point at the lane you came along. Then point at the lowest place you can see.
3. Go back to the start without retracing your steps. Say where you felt lost, and what told you where you were again.
4. Walk the loop the other way around. Say whether it feels like another walk.
5. At the passage mouth, find the shortcut. Press F6 at its upper end and try again from both sides.
6. Turn the camera with J and L in the lane, the passage and the court. Zoom in to 6 m. Report anything that hides the way, with F12.
7. Say which place you remember best, and which looks like a box without a reason.

Then the question of this slice: in plain gray, does it feel like a fragment of a dense city, whose streets had to adapt to terrain and existing architecture over many generations?

## Limits

- **Nobody has played it yet.** Being lost and finding one's way are intentions, not results.
- **One district corner.** The loop joins the scale section at one arch only. The other sides end on facades and towers.
- **Doors and windows are blind.** Recesses give a scale to the walls. No room was added, and S4 and S5 are not applied.
- **Older and newer parts are told by position only.** How the block changed over time is the subject of P1.7B.
- **Undersides of arches are flat.** The engine has boxes and no vaults.

## Reproduce

```sh
cargo run --release -- --layout relief                                     # walk it
cargo run --release -- --layout relief --capture <directory>               # the pictures, add --azimuth 135 or --zoom 6
cargo run --release -- --layout relief --record <directory> --clip the-loop # both ways around, frame by frame
cargo run --release -- --layout relief --bench-walk                        # frame and system times
cargo run --release -p district-demo --example survey -- <directory> relief # plan, profile, sections and every grade
cargo test -p district-demo --test acceptance relief
```
