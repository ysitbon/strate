# P1.6.2 results

The city stays in the picture. A mass now opens only where it stands between the camera and a place that the player needs, instead of leaving the view as a whole. The local halo is gone from the default view.

**Delivered for review.** The project owner decides on the picture after [playing it](#play-it). Every figure below comes from scripts and tests. The physical world did not change: no part, collision, support, route or identifier moved.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Before | After |
|---|---|
| ![Switchback before](captures/p1-6-2/stairs-a.jpg) | ![Switchback after](captures/p1-6-2/stairs-d.jpg) |
| ![Landing before](captures/p1-6-2/half-landing-a.jpg) | ![Landing after](captures/p1-6-2/half-landing-d.jpg) |

Same pose, same camera, same geometry. On the left, one flight of stairs costs 1,054 parts of the city.

## What was wrong

The hybrid view of P1.5 and P1.6 answers one question for each mass: does it leave? The audit followed that answer through the whole pipeline.

| Step | Responsibility before | Finding |
|---|---|---|
| Spaces, `focus` | Room in use, next rooms near a doorway, open ground | A landing is a space of its own, so each turn of a stair changes the question |
| Envelopes, `verdict` | A building opens at the storey in use | **Too broad.** Everything above goes, over the whole footprint. A 5 m flight removes a plate of 30 × 24 m. |
| Foreground, `verdict` | An owner that hides 6 % of an area leaves | **Too broad.** One small part in the way condemns every part of the building on the camera side |
| Dependencies, `verdict` | Hide what would float | Removes more, for a good local reason |
| Cut planes, `reveal` | Walls stop 0.8 m above the nearest floor | **Abrupt on stairs.** The level jumps by one storey at each landing |
| Decks, trusses, columns | Never removed, left to the halo | **Too narrow.** The bridge stays in front of the lane, and the halo eats a hole in it |
| Halo, `region`, `evidence` | Opens around the body and the way ahead | Often needless, see [below](#what-the-halo-was-worth) |
| Transitions, `reveal` | Rows of a table, eased both ways | Sound. Kept. |
| Floor in use, `veil` | Whole on the first frame | Sound. Kept. |
| Depth, shadows, draw order | P1.6.1 | Sound. Kept. |

Most complaints from the playtest have one origin: the unit of decision was the building or the storey, while the need is a few square meters of floor.

## What changed

A **place** is the room above one floor. Places are found by walking 5 m from the feet through open doors. A mass opens along the lines of sight to these places, and nowhere else. [ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-open-along-the-lines-of-sight) explains the rules, the alternatives and the limits.

- **Stairs.** A flight, its landing and the next flight are three places that follow each other. Nothing depends on a storey, so no landing changes the whole picture.
- **The wall between two flights** stays whole while the figure climbs in front of it, and opens while the figure climbs behind it. A flight takes 0.7 s, so the wall starts to close just before the figure passes in front of it. The project owner reported this case during the work.
- **Ways out.** A mass also opens when it hides half of a doorway that leads out of a room in view. The project owner found this case while playing: in the residence hall, the parapet of the gallery hid the way to the stairs. The first rule only measured the ground, and the parapet hides none of it.
- **Before it is needed.** An opening starts while the figure is still 1.1 m away, so nobody walks out of sight behind a post.
- **Closed doors.** The walk stops there, so nothing opens behind them.
- **Shape of the cut.** It follows the room exactly, with a thin dark edge. There is no grain and no soft rim.
- **Reasons.** View V colors each mass by the reason for its state. Captures and defect reports write the same reasons to `reasons.csv`, with the share of each place that each mass hides.

| Behind the wall | In front of it |
|---|---|
| ![Behind the wall](captures/p1-6-2/behind-the-wall.jpg) | ![In front of the wall](captures/p1-6-2/before-the-wall.jpg) |

| The gallery hides the way to the stairs | Corrected |
|---|---|
| ![The parapet of the gallery hangs before the doorway](captures/p1-6-2/way-out-hidden.jpg) | ![The doorway to the stairs shows](captures/p1-6-2/way-out-shown.jpg) |

## Comparison

Four versions on identical poses:

- **A** the hybrid view of P1.6.1;
- **B** the same cuts and removals, without the halo;
- **C** no visibility handling;
- **D** this proposal.

The figures come from an [independent judge](#who-checks-what).

| Place | Route in sight: A | B | C | D | Picture changed: A | D | Of it, unrelated to the route: A | D | Parts gone: A | D |
|---|---|---|---|---|---|---|---|---|---|---|
| Second crossing | 78 % | 35 % | 10 % | 87 % | 27 % | 11 % | 18 % | 2 % | 20 | 6 |
| Gallery | 90 % | 90 % | 1 % | 78 % | 29 % | 19 % | 22 % | 14 % | 13 | 3 |
| Nave | 100 % | 100 % | 0 % | 100 % | 93 % | 39 % | 78 % | 29 % | 16 | 0 |
| Toll House | 100 % | 100 % | 0 % | 100 % | 70 % | 27 % | 32 % | 2 % | 25 | 0 |
| Residence entrance | 100 % | 100 % | 73 % | 73 % | 35 % | 20 % | 27 % | 14 % | 48 | 17 |
| Residence switchback | 90 % | 89 % | 0 % | 89 % | 77 % | 12 % | 65 % | 2 % | 97 | 1 |
| Intermediate landing | 90 % | 90 % | 0 % | 73 % | 77 % | 7 % | 67 % | 0 % | 101 | 1 |
| Covered passage | 98 % | 97 % | 14 % | 90 % | 55 % | 12 % | 42 % | 2 % | 91 | 24 |
| Works hall | 100 % | 100 % | 0 % | 100 % | 100 % | 60 % | 83 % | 44 % | 1 | 0 |
| Works stairs | 79 % | 79 % | 0 % | 76 % | 86 % | 11 % | 79 % | 4 % | 19 | 0 |
| Upper street | 99 % | 99 % | 0 % | 100 % | 66 % | 10 % | 54 % | 3 % | 68 | 9 |
| Belvedere | 90 % | 80 % | 80 % | 80 % | 0 % | 0 % | 0 % | 0 % | 0 | 0 |

*Route in sight* counts the ground within a few steps. *Unrelated to the route* counts changed pixels that neither show that ground nor the room around it. *Parts gone* had been visible in C.

Over all 39 reference poses:

| Average | A | B | C | D |
|---|---|---|---|---|
| Figure in sight | 100 % | 98 % | 31 % | 100 % |
| Ground at the feet | 98 % | 97 % | 29 % | 98 % |
| Route in sight | 95 % | 92 % | 25 % | 91 % |
| Picture changed | 53 % | 53 % | 0 % | 15 % |
| Of it, unrelated to the route | 43 % | 43 % | 0 % | 7 % |

**Where D shows less of the route.** Residence entrance, 73 % instead of 100 %: a pillar of the viaduct stays whole in front of the street. Intermediate landing, 73 % instead of 90 %: the next flight passes in front of the one just climbed. Gallery, 78 % instead of 90 %: the feet of the near walls stay. In each case the figure and the ground at its feet are in sight.

### Full removal or partial cut

A removes masses completely, D cuts them. On the same poses:

| Residence entrance, A | D |
|---|---|
| ![Entrance, full removal](captures/p1-6-2/entrance-a.jpg) | ![Entrance, cut](captures/p1-6-2/entrance-d.jpg) |

| Covered passage, A | D |
|---|---|
| ![Passage, full removal](captures/p1-6-2/covered-passage-a.jpg) | ![Passage, cut](captures/p1-6-2/covered-passage-d.jpg) |

| Nave, A | D |
|---|---|
| ![Nave, full removal](captures/p1-6-2/nave-a.jpg) | ![Nave, cut](captures/p1-6-2/nave-d.jpg) |

Full removal shows more floor. It also turns the residence into a plan at ground level and removes the block above the passage. The works hall is the limit of a cut: the hall fills most of the view, so D changes 60 % of the picture where A changes all of it.

Cutting every kind of part did not work either. A lone column cut at the edge of a place falls into pieces that stand on nothing. Columns therefore stay whole, unless they hide the figure or a fifth of the ground underfoot. Beams go with the building they belong to.

### What the halo was worth

A minus B, with every other decision identical:

| Pose | What the halo adds |
|---|---|
| Second crossing | The figure, from 7 to 100 %, and the route, from 35 to 78 %. The deck above is a bridge, which A never cuts. |
| Kiosk, pump room, lower street, belvedere, roof street, upper street north | 6 to 24 points of route |
| The 32 other poses | Nothing measurable |

| Second crossing, A | B | D |
|---|---|---|
| ![A](captures/p1-6-2/second-crossing-a.jpg) | ![B](captures/p1-6-2/second-crossing-b.jpg) | ![D](captures/p1-6-2/second-crossing-d.jpg) |

So the halo repaired one gap in the rules: decks. D opens decks like any other mass, and shows 87 % of the route there. The halo also ate the parapet of the belvedere, which hides nothing, and left grain over the bridge. It is **removed from the default view** and stays under F9 and `--occlusion` for comparison.

### All the poses

From left to right: A, B, C, D.

| Human scale | P1 |
|---|---|
| ![Works hall, works stairs, covered passage, upper street, belvedere, entrance](captures/p1-6-2/all-scale.jpg) | ![Second crossing, gallery, nave, Toll House](captures/p1-6-2/all-p1.jpg) |

[The stairs at 16:10](captures/p1-6-2/stairs-16x10.jpg) read the same.

## Who checks what

The implementation does not grade itself. The judge in `witness.rs` reads only what the shader receives: the tag of each section and the table. It finds the ground ahead with a search of its own, casts its own rays, and never sees a decision.

| Question | Check |
|---|---|
| Missed obstruction, footing, route | Every reference pose of both layouts, with a minimum for each |
| Unnecessary removal, background | The same poses against the whole city, and against A's cuts |
| Every frame of a walk | 18 walks at 30, 60 and 120 Hz and at uneven rates: floor in use whole, figure never out of sight for more than 0.1 s, no jump, no mass that closes and opens again within 0.8 s, except a wall that the figure walks in front of, everything settled at the end |
| Whole route | The route of the benchmark, across both layouts: no single frame with the figure covered |
| Ways out of a room | Every doorway in a far wall, from 1,396 positions in the rooms of both layouts: 40 % of it in sight, unless a lone column stands before it |
| Wall between two flights | Both stairs of the residence and those of the works, climbed and descended without a stop: whole for at least 85 % of the way in front of it, open for at least 85 % of the way behind it |
| Restoration | After a walk out of the hall, what is still open, compared with a fresh start |
| Shapes that the districts lack | Twelve small worlds: towers of 20 to 400 m, a gallery above a doorway, a building over a street, a sloping street, four stacked flights under a deck, two flights around a wall, a bridge, a closed gate, beams and lone columns, hesitation, order of parts, a city of 500 towers |
| Shader and core agree | The rule in `strate-core` against the rule of the shader, on every pose |
| First frame, rebuild, stage change, every doorway | The tests of P1.5, extended to the new view |
| World untouched | The same walk in every view: same positions, same revision, same parts |

These walks found defects that no still image shows. Flights that flickered on a landing, and columns that opened one step after they were needed, were corrected this way.

## In motion

Each clip plays the same walk twice, A on the left and D on the right.

- [Climbing the residence](clips/p1-6-2/climbing-the-stairs.mp4)
- [Down, a pause on the landing, back up](clips/p1-6-2/down-and-back-up.mp4)
- [Out onto the upper street](clips/p1-6-2/reaching-the-upper-street.mp4)
- [Through the works](clips/p1-6-2/through-the-works.mp4)

The wall between two flights during one climb, from the half landing to the next storey, one image every 0.13 s:

![The wall closes before the figure walks in front of it and opens on the next landing](captures/p1-6-2/wall-in-motion.jpg)

### Steadiness on screen

**At rest**, `--still` finds no changing pixel: 39 reference views of both layouts, each drawn in 15 ways, 24 images each. The result of P1.6.1 holds, for the previous view and for the new one. The run came before the rule for ways out, which changes what opens and not how it is drawn.

**In motion**, `--sweep` played the residence entrance twice. Both passes give the same images. Edges and shadow borders still shimmer while the camera creeps, as [described in P1.6.1](p1-6-1-results.md):

| Shimmering pixels while creeping, 1600 × 900 | Total | Largest patch |
|---|---|---|
| D | 1,542 | 266 |
| A | 955 | 224 |
| C | 1,133 | 259 |

D keeps more of the city in the picture than A, so more edges can shimmer. The dark line around an opening adds some of its own. Only this place was measured in motion.

## Performance

1600 × 900, release build, a walk through the whole section. *Before* is the merged build of P1.6.1.

| On a quiet machine, human scale | Before | After |
|---|---|---|
| Frame, median | 5.3 ms | 5.2 ms |
| Frame, 95th / 99th percentile | 6.1 / 6.7 ms | 6.0 / 7.2 ms |
| GPU, median | 0.86 ms | 1.14 ms |
| GPU at rest, median | 0.80 ms | 0.92 ms |
| Draw calls, median / 99th percentile | 499 / 549 | 498 / 549 |
| Meshes / materials | 150 / 17 | 150 / 17 |
| Process memory after three walks | 0.52 GiB | 0.53 GiB |

The *After* column was measured before the last two changes: judging each part once, which divided the cost of a decision by four, and the wall between two flights. **The final build has no frame times from a quiet machine**, because a game was using the graphics card. Under that same load, the time spent on decisions still compares. This build has the wall rule, but neither the last correction to its timing nor the rule for ways out:

| Decisions, with the machine shared | Before, 95th / 99th percentile | After |
|---|---|---|
| Human scale | 2.7 / 3.6 ms | 1.3 / 1.7 ms |
| P1 | 0.5 / 0.8 ms | 0.6 / 0.7 ms |

- **A decision** happens every 0.2 m. On the section it judges 270 to 450 parts, out of 700 to 1,200 near the lines of sight. On a quiet machine, just before the wall rule was added, one took 0.6 ms at the median and at most 1.2 ms.
- **The GPU** pays for the exact cut: about 0.3 ms more per frame on the section, split between the depth prepass and the main pass. A first version took 1 ms more, because each pixel copied the whole shape of a place.
- **Draw calls** do not change. The fixed drawing order of P1.6.1 is untouched.
- **Memory** does not grow with the walk. The table has a fixed size, and its rows are given back when an opening closes.

To measure the final build on a quiet machine:

```powershell
cargo run --release -- --layout scale --size 1600x900 --bench-walk
```

## Play it

About five minutes, with `--layout scale`.

1. Start in the lower street and walk to the residence door. The buildings in front should stay, with a clean opening around the street.
2. Enter the hall and walk toward the stairs. Their doorway should show before you reach the corridor. Then climb. The wall between the flights should be open when you climb behind it, and solid when you climb in front of it. Stop on each landing. Look for three things: where you came from, where the next flight starts, and the building around you.
3. Turn back in the middle of a flight, twice. Nothing should flicker.
4. Leave by the upper door, go back in, press F6 to close it, and face it. Nothing should open behind the door.
5. Walk through the covered passage. The block above it should stay.
6. Return through the works: catwalk, stairs, hall.
7. Press F9 once for the previous view and compare. Four more presses return to the new one. F4 shows the city without any handling.
8. Press V until *reasons* appears to see why a mass opened or stayed. Press F12 wherever the picture is wrong, and send the folder.

Then run the P1 district without `--layout`. Visit the second crossing, the gallery, the nave and the Toll House.

Questions for the review: is the next landing clear without stopping? Does the dark edge read as a cut, or does it distract? Are the pillars in the street acceptable?

## Limits

- **Not accepted in play yet.** The judge measures what is in sight, not what is understood.
- **Pillars can hide part of the street** for a few steps. See the residence entrance. A lone column can also stand before a doorway, such as the foot of the stairs in the works.
- **A column can end in the open** where the beam above it opened with its bridge.
- **The wall between two flights changes on every storey**, open behind it and whole in front of it. At a run up several storeys, this is the most visible movement left in the picture.
- **Overlapping flights hide each other.** On a landing, about a quarter of the ground nearby stays hidden, mostly the flight just climbed.
- **Large halls stay large openings.** The works hall and the nave still change much of the picture.
- **Places are declared.** A room without a declared space is treated as open ground, 2.4 m high.
- **Irregular stairs, lifts, ladders and moving platforms** are only allowed for in the design. None exists to test it.
- **One machine, one graphics card** were measured.
