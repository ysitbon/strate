# P1.6 results

One section of a denser district, built at human scale in plain gray. The player starts in a lower street, enters a building, climbs through it, and leaves by another facade onto a street 17 m higher.

**Status: implemented and awaiting human acceptance.** Every image, clip, and figure below comes from a script or a test. Nobody has played this section yet. [What a person has to judge](#what-a-person-has-to-judge) lists the open questions.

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

Every link works both ways. The works stairs are the second way back, so both streets stay joined when the upper door of the residence is closed with F6.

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
| Residential flight | 10 risers of 0.17 m, run of 2.7 m | Same, 2.30 m wide, at least 2.76 m of headroom |
| Playable relief | 15 to 25 m | 18.70 m, from −1.70 to +17.00 |
| Occupied extent | 80 to 120 m | About 87 × 63 m on foot, beyond which the works and the skyline continue |

**Deviations.** The works stairs use treads of 0.28 m and flights of 25 risers. They are industrial stairs, 4.25 m per flight. The large hall is one volume: its intermediate levels are the gantry at 8.5 m and the catwalk at 17 m, above the 5 to 8 m asked for a workshop floor.

### Areas

Each square meter of a floor is counted once.

| Visitable building | Gross m² | Structure | Walkable | Reserved | Shafts | Voids | Unassigned |
|---|---|---|---|---|---|---|---|
| Residence, 8 floors | 4,987 | 567 | 502 | 3,445 | 136 | 73 | 264 |
| Infill, 5 floors | 626 | 66 | 60 | 473 | 0 | 0 | 26 |
| Works, ground floor | 6,001 | 287 | 525 | 4,933 | 0 | 0 | 255 |
| **All 17 buildings with measured floors** | 14,290 | 1,551 | 1,308 | 10,375 | 136 | 119 | 801 |

"Unassigned" is mostly the space between a wall and the room behind it. The open ground of the streets is not in this table. All walkways together cover 2,820 m².

### What can be entered

| Category | Count | Meaning |
|---|---|---|
| Visitable buildings | 3 | Residence, infill, works |
| Accessible rooms, stairs aside | 12 | Entrance, hall, corridor, rear room, gallery, two rooms of a flat, wash house, shop, works nave, gantry, catwalk |
| Reserved interiors | 94 | 10,543 m² that fit, with at least 2.60 m clear. **No walkway leads into them yet.** |
| Reserved shafts | 1 | Above the first stair |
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
| S1 | Rooms and reserves fit in their envelope, do not overlap, and have their clear height | Pass |
| S2 | Entrances are reachable and wide enough. Windows light the room they belong to. | Pass |
| S3 | Risers, treads, landings, slab openings, and headroom of every flight | Pass, 15 flights |
| S6 | A rebuild gives the same IDs, floors, connections, and closed gates | Pass |
| S4, S5 | Transformations | Not started, they belong to P1.7 |

All 73 walkways can be reached. Every link is walked both ways, and every floor is pushed against from all sides without escaping or entering a solid.

## Hybrid view

The view of [P1.5](p1-5-results.md) is reused. Inside an eight-storey building, judging each mass alone left parts of other storeys in view. A building may now declare its envelope and then opens at the storey in use. [ADR-0003](../adr/ADR-0003-player-visibility.md#declared-buildings) records the rules. None of them knows a building, a district, or a landmark, and P1 declares no envelope.

- **Checked everywhere.** On a grid over every walkway: no shown floor gives way, nothing floats, no building is left in front of the figure.
- **In motion.** Five walks are judged frame by frame at 30, 60, and 120 Hz.
- **At rest.** In 22 places at 1600 × 900, 8 pixels change in total, at most 2 in one place.
- **P1.** Of 48 captures, 28 are identical to those of `main`. Most others differ by at most 54 color values. The exceptions are the diagnostic views that color parts arbitrarily, and *leaving the sump*, where 131 pixels of grain change in the soft edge of one opening.

**Two defects fixed on the way.** The view reported the figure as hidden on the first frame of a session, because the pass of the older modes also judged it. A walker turning on a landing cut the corner of the flight. The route now goes through the middle of the landing.

## Performance

One fast desktop computer, 1600 × 900, no frame limit, nothing else running. Walks differ in length and content, so compare the columns with care. "P1 on `main`" is the build before this work.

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

The section has 4,129 logical parts, and 2,798 of them are trim. P1 takes longer to build because it replays its history. Triangle counts were not measured.

**For P1.8 and P2**

- **Verdicts are the cost to watch.** They are computed only after 0.2 m of movement, and the slowest take 2.5 ms because one building can hide more than a thousand parts. The cost follows local density. Judging a building once, instead of each of its parts, is the first thing to try.
- **The local opening scans every section.** 16,500 cost 0.25 ms. Ten times more would cost about 2.5 ms, so a larger district needs a spatial index there.
- **Draw calls do not grow.** Neither GPU time nor materials call for a change.
- No streaming was added.

## Checks

| Automated | Result |
|---|---|
| `cargo test --workspace` | 215 tests pass: 57 in the core, 47 in the district, 111 in the headless application |
| `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Clean |
| Scripted walk from the lower to the upper street, and back | Pass, with the residence door open and closed |

```sh
cargo run --release -- --layout scale --size 1600x900 --capture <directory>   # images and figures.csv
cargo run --release -- --layout scale --size 1280x720 --record <directory>    # clips as images, with traces
cargo run --release -- --layout scale --size 1600x900 --still <directory>     # pixels that change at rest
cargo run --release -- --layout scale --size 1600x900 --bench                 # frame and system times
cargo run --release -p district-demo --example survey -- <directory>          # drawings, and tables on standard output
```

### What a person has to judge

1. Does the figure feel small, and still easy to read and to steer?
2. Is it clear, without instructions, where the entrance is and how to go on after the wash house?
3. Is the first street recognized from the belvedere?
4. Does the section feel like part of a larger city?
5. Is 40 m the right distance?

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

## Known limitations

- **The view back is partial.** The belvedere shows the yard, its entrance, and a strip of the first street of at least 10 m². The bridge itself and the roofs in front cover the rest.
- **The works lose their trusses from below.** On the hall floor, the camera is above the roof, so the structure leaves with it. The cut columns and the shadow remain. The catwalk shows the crane and the full columns. The trusses show only with F4 or in inspection.
- **Large plain floors.** Without furniture, the hall and the reserved rooms look empty.
- **Neighbors are closed.** Their ground floors and some upper floors hold reserved rooms. The rest is solid.
- **Shadows stay.** Interiors keep the shadow of a hidden roof, as in P1.5.
- **Spaces and envelopes are declared by hand.**
- **Contacts, not loads.** Supports are checked for contact. Strength is not modeled.
- **One computer** was measured.

## Next, for P1.7

1. Play the section and settle the camera distance.
2. Implement S4 and S5 before any transformation of these buildings.
3. Start with the viaduct: its bays, the gatehouse, and the high door of the works already tell its history.
4. Open one reserved interior in a neighbor, to test that a reserve can become a room without moving its shell.
