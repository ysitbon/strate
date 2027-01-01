# P1.6 results

One section of a denser district, built at human scale in plain gray. The player starts in a lower street, enters a building, climbs through it, and leaves by another facade onto a street 17 m higher.

**Merged in [PR #7](https://github.com/ysitbon/strate/pull/7).** The project owner walked the section. The [correction review](#correction-review) records the five findings and subsequent fixes. This layout is the human-scale reference. The [playtest](#manual-playtest) explains why the camera and the shape of the district still need work. Images, clips and figures below come from scripts and tests.

```sh
cargo run --release -- --layout scale   # the new section
cargo run --release                     # the P1 district, unchanged
```

| The section | The lower street |
|---|---|
| ![District overview](captures/p1-6/01-overview.jpg) | ![Lower street](captures/p1-6/02-lower-street.jpg) |

## Architectural intent

Each part exists because of another one.

- **The viaduct came first.** Its deck became the upper street. A gatehouse now stands on it, shops fill the bays below, and the lower street ends in its shadow.
- **The works** used the viaduct. Its flank follows the line of piers, its service door opens under the deck, and its high door opens onto it.
- **The residence** was built against the viaduct, so its fifth floor meets the deck. That is why its second stair ends at a street door.
- **The infill** fills an 8 m gap and shares the walls of its neighbors.
- **The courtyard** gives light to the rear rooms, 1.7 m lower than the street.
- **The upper street turns** over the row of houses across the way, then crosses a yard on a bridge. From its end, the player sees the yard and part of the first street again.

Buildings touch, share walls, and step back at different heights. Four passages stop at a declared void instead of a wall: the arch north of the courtyard, the north and east ends of the upper street, and the quay. P1.7 and P1.8 can start from there.

```mermaid
flowchart LR
    Canal["Canal end 0 m"] --> Street["Lower street 0 m"]
    Street --> Shop["Infill shop"]
    Street --> Yard["Yard"]
    Street --> Hall["Residence hall"]
    Street --> Under["Under the viaduct"]
    Hall --> First["First stair, 0 to 10.2 m"]
    Hall --> Court["Terrace and court -1.7 m"]
    Under --> Court
    First --> Flat["Flat 3.4 m"]
    First --> Wash["Wash house 10.2 m"]
    Wash --> Second["Second stair, to 17 m"]
    Second --> Upper["Upper street 17 m"]
    Upper --> Belvedere["Belvedere 17 m"]
    Under --> Works["Works hall 0 m"]
    Works --> Gantry["Gantry 8.5 m"]
    Gantry --> Catwalk["Catwalk 17 m"]
    Catwalk --> Upper
```

Every link works both ways. The works stairs are the second way back, so both streets stay joined when the upper door of the residence is closed with F6. A test walks that detour on foot.

## Plans and sections

These drawings are computed from the solids and floors that the player walks on. The survey tool writes them, and the tables below, from the same model.

| | |
|---|---|
| [![Lower street](plans/p1-6/plan-street.svg)](plans/p1-6/plan-street.svg) Lower street, 0 m | [![First floor](plans/p1-6/plan-first.svg)](plans/p1-6/plan-first.svg) Flat, 3.4 m |
| [![Wash house](plans/p1-6/plan-wash-house.svg)](plans/p1-6/plan-wash-house.svg) Wash house, 10.2 m | [![Upper street](plans/p1-6/plan-upper-street.svg)](plans/p1-6/plan-upper-street.svg) Upper street, 17 m |

![Section through the entrance hall and the first stair](plans/p1-6/section-north-south.svg)

![Section through both stairs, the upper street and the works](plans/p1-6/section-east-west.svg)

### Dimensions

| Element | Requested | Built |
|---|---|---|
| Figure | 1.80 m, radius 0.35 m | Same body as P1 |
| Residence | 30 × 24 m | 30 × 24 m, eight storeys of 3.4 m, set back above the sixth and seventh |
| Infill | 8 × 15 m | 8 × 15 m, floors at 0, 3.9, 6.9, 9.9 and 12.9 m |
| Works | 60 × 100 m | 60 × 100 m, three naves, roofs 21 to 35 m high, bays of 10 m |
| Kiosk | 3 × 4 m | 3.2 × 4 m |
| Private door | 1.0 × 2.2 m | 1.0 × 2.2 m |
| Parapet | 1.0 m | 1.0 m |
| Public width and headroom | 2.2 m and 2.6 m | 2.20 m at the narrowest door, 2.70 m at the lowest point |
| Residential flight | 10 risers of 0.17 m, run of 2.7 m | Same, 2.30 m wide, at least 2.97 m of headroom |
| Playable relief | 15 to 25 m | 18.70 m, from −1.70 to +17.00 |
| Occupied extent | 80 to 120 m | About 87 × 63 m on foot, beyond which the works and the skyline continue |

**Deviations.** The works stairs use treads of 0.28 m and flights of 25 risers, 2.34 m wide. They are industrial stairs, 4.25 m per flight. The large hall is one volume: its intermediate levels are the gantry at 8.5 m and the catwalk at 17 m, above the 5 to 8 m asked for a workshop floor.

### Areas

Each square meter of a floor is counted once, in the first column that applies from left to right.

| Visitable building | Gross m² | Walkable | Structure | Reserved | Shafts | Voids | Unassigned |
|---|---|---|---|---|---|---|---|
| Residence, 8 floors | 4,987 | 514 | 510 | 3,551 | 187 | 74 | 150 |
| Infill, 5 floors | 626 | 63 | 61 | 483 | 0 | 0 | 20 |
| Works, ground floor | 6,000 | 526 | 288 | 4,932 | 0 | 0 | 254 |
| **All 17 buildings with measured floors** | 14,290 | 1,461 | 1,314 | 10,539 | 187 | 120 | 668 |

The residence, floor by floor:

| Floor | Gross m² | Walkable | Structure | Reserved | Shafts | Voids | Unassigned |
|---|---|---|---|---|---|---|---|
| +0.00 m | 720 | 164 | 79 | 465 | 0 | 0 | 13 |
| +3.40 m | 720 | 157 | 68 | 386 | 0 | 74 | 36 |
| +6.80 m | 720 | 34 | 69 | 598 | 0 | 0 | 19 |
| +10.20 m | 720 | 110 | 69 | 497 | 24 | 0 | 20 |
| +13.60 m | 720 | 34 | 73 | 561 | 35 | 0 | 17 |
| +17.00 m | 720 | 12 | 68 | 561 | 59 | 0 | 21 |
| +20.40 m | 436 | 0 | 57 | 329 | 35 | 0 | 15 |
| +23.80 m | 231 | 0 | 31 | 155 | 35 | 0 | 10 |

The open ground of the streets is not in these tables. All walkways together cover 2,820 m².

| Term | Meaning |
|---|---|
| Gross | Outline of the building at the level of the cut, up to the outer faces of its walls |
| Walkable | Walkways between this floor and the next one, with flights and landings |
| Structure | Walls, columns, and solid masses at the level of the cut |
| Reserved footprint | Whole outline of the reserved rooms, whatever stands in them: 10,552 m² |
| Usable reserved interior | The same without anything that rises more than 10 cm from the floor: 10,539 m² |
| Reserved, in the tables | Reserved rooms at the level of the cut, without solids and walkways |
| Shafts, voids | Declared volumes, without the walkways and solids in them |
| Unassigned | Neither used nor promised, mostly the space between a wall and the room behind it |

**Method.** Each floor is cut 1.2 m above its finished level. Shapes are clipped as polygons, so no sampling resolution is involved. What remains is rounding, less than 0.05 m² on the largest floor. Usable area and the reserved column answer different questions: a low bench counts only in the first. They agree here because nothing in a reserved room ends below the cut. The survey prints both for each building.

### What can be entered

| Category | Count | Meaning |
|---|---|---|
| Visitable buildings | 3 | Residence, infill, works |
| Accessible rooms, stairs aside | 12 | Entrance, hall, corridor, rear room, gallery, two rooms of a flat, wash house, shop, works nave, gantry, catwalk |
| Reserved interiors | 94 | 10,539 m² usable, with at least 2.60 m clear. **No walkway leads into them yet.** |
| Reserved shafts | 3 | Both stairs of the residence, and the shaft above the first one |
| Protected voids | 11 | Streets, courts, and future connections |
| Closed volumes | 101 | Upper storeys of neighbors, service blocks, and skyline. Solid, no interior promised. |

## The walk

| | |
|---|---|
| ![Kiosk and entrance](captures/p1-6/03-kiosk-and-entrance.jpg) Kiosk cut in front, residence behind the figure | ![Entrance](captures/p1-6/entrance.jpg) In front of the door, the hall opens |
| ![Hall](captures/p1-6/hall.jpg) Entrance hall, two storeys high | ![Stairs](captures/p1-6/06-stairs.jpg) First stair |
| ![Room](captures/p1-6/05-room.jpg) A flat on the first floor | ![Courtyard](captures/p1-6/07-courtyard.jpg) Courtyard |
| ![Wash house](captures/p1-6/wash-house.jpg) Wash house, between the two stairs | ![Upper street](captures/p1-6/08-upper-street.jpg) Upper street, in front of the residence |
| ![Works hall](captures/p1-6/04-works-hall.jpg) Works hall, from its floor | ![Works catwalk](captures/p1-6/works-catwalk.jpg) The same hall from the catwalk, 17 m up |
| ![View back](captures/p1-6/09-belvedere.jpg) The view back from the belvedere | ![Section](captures/p1-6/section.jpg) Cutaway of the residence and the works, colored by era |

The clips were recorded before the [corrections](#correction-review), which are barely visible in them.

| Clip | Shows |
|---|---|
| [Entering the building](clips/p1-6/entering-the-building.mp4) | From the street into the hall |
| [Climbing the stairs](clips/p1-6/climbing-the-stairs.mp4) | Two storeys, around the landings |
| [Crossing the interior](clips/p1-6/crossing-the-interior.mp4) | The wash house, from one stair to the other |
| [Reaching the upper street](clips/p1-6/reaching-the-upper-street.mp4) | Last flights and the street door |
| [Along the upper street](clips/p1-6/along-the-upper-street.mp4) | Under the gatehouse, to the belvedere |
| [Through the works](clips/p1-6/through-the-works.mp4) | The second way between the two streets |
| [Hesitating in the hall](clips/p1-6/hesitating-in-the-hall.mp4) | Turning back in dense geometry, for the hybrid view |

The shortest way from the lower street to the belvedere is 145 m. A test walks it with the real movement function, and back.

## Camera distance

Azimuth 45°, pitch 40°, and vertical field of view 28° stay fixed. The measured height runs from the projected feet to the projected head, in a frame 900 pixels high.

| Distance | Feet to head | Share of height | Expected |
|---|---|---|---|
| 30.7 m, P1 | 81.1 px | 9.0 % | 9 % |
| **40 m** | 62.3 px | 6.9 % | 6.9 % |
| 50 m | 49.8 px | 5.5 % | 5.5 % |

The seven poses give the same figures, at 16:9 and at 16:10. Each strip shows 30.7, 40, and 50 m from left to right.

| 16:9 | |
|---|---|
| Lower street | ![](captures/p1-6/distance-lower-street-16x9.jpg) |
| Doorway | ![](captures/p1-6/distance-entrance-16x9.jpg) |
| Industrial hall | ![](captures/p1-6/distance-works-hall-16x9.jpg) |
| Staircase | ![](captures/p1-6/distance-stairs-16x9.jpg) |
| Courtyard | ![](captures/p1-6/distance-courtyard-16x9.jpg) |
| Upper street | ![](captures/p1-6/distance-upper-street-16x9.jpg) |
| View back | ![](captures/p1-6/distance-belvedere-16x9.jpg) |

16:10: [lower street](captures/p1-6/distance-lower-street-16x10.jpg), [doorway](captures/p1-6/distance-entrance-16x10.jpg), [industrial hall](captures/p1-6/distance-works-hall-16x10.jpg), [staircase](captures/p1-6/distance-stairs-16x10.jpg), [courtyard](captures/p1-6/distance-courtyard-16x10.jpg), [upper street](captures/p1-6/distance-upper-street-16x10.jpg), [view back](captures/p1-6/distance-belvedere-16x10.jpg).

**Recommended default: 40 m**, and this layout opens with it. The door, the figure, and the next decision fit in one frame. At 30.7 m the hall is cropped and less of the way ahead is in frame. At 50 m the hall reads better, but the figure loses a fifth of its height and doors become hard to judge. C switches between the three without moving the player. P1 still opens at 30.7 m. No building was changed for a camera distance.

## Spatial contracts

[ADR-0002](../adr/ADR-0002-spatial-contracts.md) checks run in `strate-core::contract` and know nothing about this section. Each has fixtures that must fail.

| | Checked on this section | Result |
|---|---|---|
| S1 | Rooms and reserves fit in their envelope, do not overlap, and have their clear height. Only declared occupants stand in shafts and voids. | Pass |
| S2 | Entrances are reachable and wide enough. Windows light the room they belong to. | Pass |
| S3 | Risers, treads, landings, slab openings, and headroom of every flight | Pass, 15 flights |
| S6 | A rebuild gives the same IDs, floors, and thresholds, joined in the same way, and each door still closes the same ones | Pass |
| S4, S5 | Transformations | Planned before the first P1.7B edit |

The checks cut shapes instead of sampling points. An intrusion counts once it reaches 2 cm into a volume, the tolerance of a joint, however thin it is.

All 73 walkways can be reached. Every link is walked both ways, and every floor is pushed against from all sides without escaping or entering a solid.

## Hybrid view

The view of [P1.5](p1-5-results.md) is reused. Inside an eight-storey building, judging each mass alone left parts of other storeys in view. A building may now declare its envelope and then opens at the storey in use. [ADR-0003](../adr/ADR-0003-player-visibility.md#declared-buildings) records the rules. None of them knows a building, a district, or a landmark, and P1 declares no envelope.

- **Scripted checks.** On the sampled grid over every walkway, the checks reported no loss of footing, floating parts or buildings remaining in front of the figure. The [manual playtest](#manual-playtest) found visibility problems outside what these checks establish.
- **In motion.** Five walks are judged frame by frame at 30, 60, and 120 Hz.
- **At rest.** In 22 places at 1600 × 900, 9 pixels change in total, at most 2 in one place.
- **P1.** Its 48 captures match those of `main`, apart from isolated pixels that also change between two runs of one build, and the diagnostic views that color parts arbitrarily. In *leaving the sump*, about 700 pixels of grain differ in the soft edge of one opening, which keeps its shape.

**Two defects fixed on the way.** The view reported the figure as hidden on the first frame of a session, because the pass of the older modes also judged it. A walker turning on a landing cut the corner of the flight. The route now goes through the middle of the landing.

## Performance

One fast desktop computer, 1600 × 900, no frame limit, nothing else running. Walks differ in length and content, so compare the columns with care. "P1 on `main`" is the build before this work.

These figures come from the first version. The corrections change no system that runs during a frame, only how the area of a polygon is rounded, and remove 22 sections from the 16,503. A new run on the same computer was held at 60 Hz by the desktop, for this build and for `main` alike, so it neither confirms nor replaces them.

| | P1 on `main` | P1, this build | P1.6 section |
|---|---|---|---|
| Construction | 135 ms | 130–135 ms | 73–91 ms |
| First frame | 854 ms | 868–872 ms | 894–1,193 ms |
| Walking, median frame | 2.68–2.70 ms | 2.67–2.81 ms | 2.82–2.94 ms |
| Walking, p95 / p99 | 3.2 / 3.6 ms | 3.1–3.7 / 3.4–4.0 ms | 3.6–3.9 / 4.8–5.1 ms |
| Slowest walking frame | 6.6 ms | 6.3 ms | 9.6 ms |
| GPU, median | 0.59 ms | 0.60 ms | 0.62 ms |
| Verdicts, p95 / p99 | 0.21 / 0.49 ms | 0.29 / 0.57 ms | 1.13 / 2.54 ms |
| Local opening, median / p95 | 0.14 / 0.25 ms | 0.15 / 0.26 ms | 0.25 / 0.42 ms |
| Movement, median | 3.0 µs | 2.9–3.3 µs | 3.5 µs |
| Draw calls, walking | 15 | 15 | 15 |
| Sections, one entity each | 9,104 | 9,104 | 16,503 |
| Meshes / materials | 132 / 17 | 132 / 17 | 150 / 17 |
| Process memory, walking | 0.48 GiB | 0.48–0.52 GiB | 0.51–0.55 GiB |

The section has 4,107 logical parts, and 2,798 of them are trim. P1 takes longer to build because it replays its history. Triangle counts were not measured.

**For P1.8 and P2**

- **Verdicts are the cost to watch.** They are computed only after 0.2 m of movement, and the slowest take 2.5 ms because one building can hide more than a thousand parts. The cost follows local density. Judging a building once, instead of each of its parts, is the first thing to try.
- **The local opening scans every section.** 16,500 cost 0.25 ms. Ten times more would cost about 2.5 ms, so a larger district needs a spatial index there.
- **Draw calls do not grow.** Neither GPU time nor materials call for a change.
- No streaming was added.

## Correction review

A technical review of the first version raised five points. All five were confirmed. For A, B, C, and E, fixtures first failed on the original code. D was a missing test: the way around the closed door worked as soon as it was walked.

| Finding | Cause | Now |
|---|---|---|
| **A.** Thin intrusions passed the checks | Volumes, headroom, openings, and overhangs were sampled at points. Ten of eleven adversarial fixtures passed unseen, such as a 10 cm beam between two rows. | Shapes are clipped exactly |
| **B.** Foreign floors in shafts passed | Every walkable part and every trim was exempt | A shaft or a void names its occupants, and nothing else may cross it |
| **C.** A rebuild could rewire a door | Only the position of thresholds and the state of passages were compared. A closed door could move to another route without a report. | Joined floors, thresholds and floors of a passage, and the state of each threshold are compared too |
| **D.** The closed door was only tested on the graph | The walking test ran with all doors open. This page claimed more than that. | The detour is walked with the real movement function |
| **E.** 10,375 m² against 10,543 m² | Both figures were sampled, each on a grid of its own | Both are cut exactly, and give 10,539 m² |

**What stronger checks found in the section**

- Remnants of each storey slab stood in both stairs of the residence, under the flights and inside the wall between them. They are cut away. Five flights had 2.70 m of headroom under them, and now have at least 2.97 m.
- The last flight of the works left 2.18 m between its rail posts, where 2.20 m are required. All four flights of the works are now 4 cm wider.
- Three street voids claimed the depth of the cornices and pilasters beside them. They are now measured between these.
- The allowance for landings was 5 cm, to absorb sampling. It is now 1 mm. The 2 cm allowance on openings is gone too.

**A second look at overhangs.** The first correction could still miss one. It grew each outline by moving its edges outward, which reaches √2 times too far at a right-angle corner, and then looked at the corners of the part and at the middle of what was left. A beam between two wings, 1.56 m from the closest one at the middle of its long side, passed a limit of 1.35 m. The greatest distance is now searched with an upper bound for each piece of the part. A piece is dropped only when its bound proves that it holds nothing more. The result is within 0.1 mm, and 1 mm over the limit is still allowed as rounding. The five new scenes, which include rotated buildings, three wings, and wings at other heights, all fail on the previous code. The section itself has no such overhang.

**Thin parts.** The overhang check also skipped any part, and any stretch of a part between the limits of two tiers, up to 2 cm high. It used the joint tolerance, which is meant for volumes that touch, to decide whether a solid is there at all. Every height now counts, and so does a post too thin to have a footprint of 1 cm². The allowance of 1 mm for rounding is the same in height as in plan. A part may therefore pass the top or base of what is allowed by 1 mm, where it was 2 cm before. S1 keeps the joint tolerance between stacked tiers. Plates of 1, 10, 20, and 21 mm are tested on both sides of the limit, as is a tall wall that leaves its building over 5 mm only. The section still has no overhang, and the check takes as long as before.

**Where the 168 m² came from.** No area was lost, unowned, or counted twice. The cells of 25 cm were laid over each building, and made many of its walls of 40 cm two cells thick.

| Source, measured on the original code | m² |
|---|---|
| Grid laid over each building, against the exact area | 148.1 |
| Walls thickened by 1 cm on each face | 16.2 |
| Grid laid over each room, in the other figure | 3.3 |
| **Difference** | **167.6** |

With cells of 3 cm and a probe of 1 mm, the original code gives 10,540 m², which confirms the exact result. Tests now require that the categories of every floor add up to its gross area, that exactly one floor cuts each reserved room, and that both figures agree for every building.

**Tests.** The fixtures are in [`intrusions.rs`](../../crates/strate-core/tests/intrusions.rs) for A, [`protected.rs`](../../crates/strate-core/tests/protected.rs) for B, [`continuity.rs`](../../crates/strate-core/tests/continuity.rs) for C, and [`areas.rs`](../../crates/strate-core/tests/areas.rs) for E. The walk of D and the checks on the real section are in [`scale.rs`](../../demos/district/tests/acceptance/scale.rs).

**What remains**

- Solids are boxes and outlines are convex. A curved or concave shape has to be split first.
- The width of a threshold ignored a post whose footprint is under 1 cm², such as a rod of 5 mm. The overhang check did not. **Resolved in [P1.6.3](p1-6-3-results.md)**, which found that movement ignored it too.
- Portals have no direction, so S6 cannot compare one. One-way passages would need that first.
- S6 compares thresholds and passages. It does not report a floor that changes shape away from its thresholds.

### Cost of the checks

They run in tests and tools, never during a frame. Median of seven runs, in milliseconds.

| | Original, sampled | Now, exact |
|---|---|---|
| Building the whole district | 129 | 128 |
| S1, reserved volumes | 349 | 15 |
| S1, occupants of shafts and voids | Not measured | 0.1 |
| S2, all thresholds | 7.7 | 3.4 |
| S3, all flights | 1.5 | 0.6 |
| Free space over all walkways | 0.4 | 0.4 |
| S6, overhangs | 15 | 10 |
| S6, comparison of two maps | Not measured | Less than 0.01 |

Overhangs were corrected again after these runs. Timed in turn on one day, the previous version takes 5.8 ms and the current one 2.8 ms, or 79 and 54 ms for eight copies. No part of the section needs more than three steps of the search.

Copies of the section side by side show the growth:

| Copies | 1 | 2 | 4 | 8 |
|---|---|---|---|---|
| Parts | 4,107 | 8,214 | 16,428 | 32,856 |
| Reserved volumes | 108 | 216 | 432 | 864 |
| Solids handed to the exact test of S1 | 2,714 | 6,372 | 12,321 | 22,794 |
| Most for a single volume | 116 | 179 | 179 | 179 |
| S1, reserved volumes | 15 ms | 35 ms | 71 ms | 141 ms |
| Heap allocations of S1 | 132,000 | 302,000 | 584,000 | 1,114,000 |
| S6, overhangs | 10 ms | 26 ms | 54 ms | 179 ms |
| Index and supports of the structure | 41 ms | 85 ms | 190 ms | 383 ms |

The index hands over 0.6 % of the pairs of volume and part at one copy, and 0.08 % at eight. Three points matter for a larger district:

- **Volumes are compared in pairs**, as are volumes and walkways. Their bounds settle most pairs without an allocation, so this does not show yet. Thousands of volumes will need an index.
- **Overhangs look through all parts for each building**, and grow faster than the district.
- **The index has no levels.** Its cells are 4 m wide in plan and reach from the ground to the sky, so every query near a tall tower looks at all of its storeys.

## Checks

| Automated | Result |
|---|---|
| `cargo test --workspace` | 276 tests pass: 113 in the core, 52 in the district, 111 in the headless application |
| `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Clean |
| Scripted walk from the lower to the upper street and back, all doors open | Pass |
| Scripted walk with the upper door closed: against the door from both sides, up and back through the works, then through the residence once the door is open again | Pass |

```sh
cargo run --release -- --layout scale --size 1600x900 --capture <directory>   # images and figures.csv
cargo run --release -- --layout scale --size 1280x720 --record <directory>    # clips as images, with traces
cargo run --release -- --layout scale --size 1600x900 --still <directory>     # pixels that change at rest
cargo run --release -- --layout scale --size 1600x900 --bench                 # frame and system times
cargo run --release -p district-demo --example survey -- <directory>          # drawings, and tables on standard output
cargo run --release -p district-demo --example contract_cost                  # cost of the spatial checks
```

### Recommended walkthrough

About five minutes. W walks up the screen, which is north-west.

1. Start at the canal end and walk up the street with W and A. Pass the narrow part beside the kiosk.
2. Look into the yard on the left. Two slim posts rise out of the frame. They carry the bridge where the walk ends.
3. Enter the residence on the right with W and D. Turn around in the hall and look at the street.
4. Go through the rear door to the terrace and the courtyard, then come back.
5. Take the stairs. Stop at the first floor to see the flat, then climb to the wash house at 10.2 m.
6. Cross the wash house to the second stair and climb to the street door.
7. On the upper street, go left under the gatehouse, turn the corner, and walk to the end. Look down.
8. Return through the high door of the works, over the catwalk, and down to the service door.
9. Press C at each stage to compare distances, and F9 or F4 to compare visibility.

Keys 1 to 6 jump to the lower street, the residence door, the works hall, the courtyard, the upper street, and the belvedere.

## Manual playtest

These observations concern the first playable version. The [delivery order](plan-v5.md#delivery-order) tracks the follow-up work.

**Rendering stability** — The owner also reports patches that flicker near overlapping geometry, dating back to P1.5. The earlier [fix for flush faces](p1-5-results.md#flicker-at-rest) and the 22 scripted views above do not establish the cause of this report. [P1.6.1](p1-6-1-results.md) then found and corrected three causes of flicker. The owner tested it by hand and no longer sees the flicker.

The human scale is a useful improvement. The section does not yet feel like part of a megacity.

**Visibility and camera**, answered by [P1.6.2](p1-6-2-results.md)

- The local halo adds little in several situations.
- The view sometimes removes too much, and at other times leaves foreground elements that should go.
- Stairs are still confusing. The flight in use, the landing just left, and the next destination are hard to grasp together.
- Removing so much of the surrounding architecture weakens the sense of density and height.

**City and architecture, for later districts**

- Verticality is very insufficient.
- The architecture repeats itself, and looks deliberately arranged instead of accumulated.
- Organic construction is very limited, and there is little of a labyrinth to explore.
- The lower and upper streets are too regular and too consistently horizontal.
- The scale of a megacity is absent.

**Direction for future districts**

A district should show centuries of construction by its inhabitants. The reference is the spatial form of historic Jerusalem, its streets and its circulation, read through a futuristic industrial city. The layered rhythm of exploration in *The Ascent* is a second one. The city keeps an architectural identity of its own.

- **Ground:** irregular terrain, streets that climb and descend continuously, short stair flights within them, irregular intermediate levels, and terraced public spaces.
- **Streets:** narrow winding alleys, successive changes of direction, covered streets through existing buildings, and routes through courtyards and over rooftops.
- **Buildings:** older infrastructure absorbed by newer buildings, and entrances at different heights along a single facade.
- **Connections:** dense and sometimes chaotic, with unexpected shortcuts.
- **Circulation:** elevators, freight lifts, mechanical platforms, maintenance ladders, spiral staircases, emergency stairways, rooftop connections, service galleries, and one-way shortcuts, with another way whenever a machine is unavailable.

## Known limitations

- **The view back is partial.** The belvedere shows the yard, its entrance, and a strip of the first street of at least 10 m². The bridge itself and the roofs in front cover the rest.
- **The works lose their trusses from below.** On the hall floor, the camera is above the roof, so the structure leaves with it. The cut columns and the shadow remain. The catwalk shows the crane and the full columns. The trusses show only with F4 or in inspection.
- **Large plain floors.** Without furniture, the hall and the reserved rooms look empty.
- **Neighbors are closed.** Their ground floors and some upper floors hold reserved rooms. The rest is solid.
- **Shadows stay.** Interiors keep the shadow of a hidden roof, as in P1.5.
- **Spaces and envelopes are declared by hand.**
- **Thin parts over a walkway.** The check of the walking space ignores less than 100 cm² of overlap, as in P1. Declared rooms and flights have an exact check of their own. On flights, it leaves out 8 cm along the rails.
- **An admitted part is trusted.** If it grows inside its shaft, only the headroom of the flights can object.
- **Contacts, not loads.** Supports are checked for contact. Strength is not modeled.
- **One computer** was measured.

## Follow-up

[Plan V5](plan-v5.md#delivery-order) separates flicker, visibility and thin-solid collisions. The courtyard arch, upper street and quay remain available for the first street loop. The viaduct and a neighbor's reserved room are the starting points for the construction study.
