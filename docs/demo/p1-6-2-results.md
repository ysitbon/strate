# P1.6.2 results

A building now shows the storey in use like a plan with walls, and hides everything above it. The view stays steady on stairs, along the walls as well as in the middle of the flights.

**Delivered for a fourth review.** The project owner played the three versions before this one. The third had the right transitions, and [left architecture that did not hold together](#third-review-architecture-that-holds-together). This one corrects it and keeps those transitions. The owner decides after [playing it](#play-it). Every figure below comes from scripts and tests. The physical world did not change: no part, collision, support, route or identifier moved.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Before, P1.6.1 | After |
|---|---|
| ![Switchback before](captures/p1-6-2/stairs-before.jpg) | ![Switchback after](captures/p1-6-2/stairs.jpg) |
| ![Half landing before](captures/p1-6-2/half-landing-before.jpg) | ![Half landing after](captures/p1-6-2/half-landing.jpg) |
| ![Street entrance before](captures/p1-6-2/entrance-before.jpg) | ![Street entrance after](captures/p1-6-2/entrance.jpg) |

## Third review: architecture that holds together

The transitions were accepted as the baseline. The defects were in what remained once the decisions were made. In every picture and clip below, the reviewed version, commit `8601ca2`, is on the left and the new one on the right.

**In the works.** A panel stood above a cut wall, and a beam crossed the picture with nothing below it.

![In the works, before and after](captures/p1-6-2/works-coherence.jpg)

**Under the viaduct.** The booth behind the figure lost its corner, and the buildings in front vanished down to the ground. The same beam is there.

![Under the viaduct, before and after](captures/p1-6-2/viaduct-coherence.jpg)

**One place in the street, reached two ways.** From the viaduct at the top, along the street at the bottom. The two pictures on the left differ. Those on the right are the same.

![The same place reached from two sides, before and after](captures/p1-6-2/one-place-two-ways.jpg)

| Walk | Before and after, side by side |
|---|---|
| Works, viaduct, passage, viaduct, street, and across again | [under-the-viaduct](clips/p1-6-2/coherence-under-the-viaduct.mp4) |
| Into the works and across the hall | [in-the-works](clips/p1-6-2/coherence-in-the-works.mp4) |
| To the same place along the street | [from-the-street](clips/p1-6-2/coherence-from-the-street.mp4) |

### What each part was asked

The number of parts that give way matches the screenshots of the review: 228 and 218 for the two pictures of the street, 1633 in the passage.

| Defect | Part, role, building | Fixed to, touches | Asked for before | Before | Now |
|---|---|---|---|---|---|
| Panel above a cut wall | `works/door/leaf`, trim, works | `works/bench/east/1`; the bench and `works/door/rail` | Detail: cut at 4.50, from the rail above it, which is gone | Whole, 4.5 m | Cut at 1.10, the top of its bench |
| Beam in the air | `south-row/west/cornice`, trim, south row | `south-row/west/mass`; also a parapet of `high/crossing` | Building in front: gone. Then detail: cut at 16.50, as a railing of the crossing | Whole, 16 m up | Gone with its wall |
| Corner behind the figure | `viaduct/booth/wall/4`, wall, viaduct | Itself; front and floor of the booth | Cut of the storey: 2.35. Then in front of the room: 0.80 | 0.80 | 2.35 |
| Shutter beside it | `viaduct/booth/shutter/3`, trim, viaduct | `viaduct/booth/front`; that wall | Detail: 0.80, from that wall | 0.80 | 2.35 |
| No foot in front | `south-row/west` and `east`, `residence` | Themselves | Building in front, seen from further away: all gone, and kept so | Gone | Cut at 0.80 |
| Tall panes over a low front | `south-row/*/street/front/*/pane`, trim, south row | `front/head`, a beam; sill and piers | Building in front: 0.80. Then detail: 2.70, from the beam above, which is gone | Whole, 2.7 m | Cut at 0.80 |

### Causes

| Cause | Correction |
|---|---|
| A building kept the manner in which it had left. Gone from a distance, it stayed gone where a low cut was enough. The first area judged also chose for the others. | The cut comes from all the places that the building hides now. Nothing about it is remembered. |
| Seen from more than a meter away, a building in front could only vanish | It is cut like any other, and only its wings in the way are |
| A detail took the height of the mass above it, even when that mass was gone | It ends where something in view still holds it |
| Any detail that touched a guardrail was taken for a part of it | Only when both have the same owner |
| A sample of the room fell inside the wall of the next one, and others lay against the foot of a wall. Those walls seemed to hide the room. | Such a sample is left out, and lines of sight start 0.1 m off the ground |
| The slack that prevents hesitation reached 5.5 m of walk and 0.5 m around each wall, everywhere | 2 m and 0.2 m. Stairs keep the wider values: the climbs flicker without them. |

No place or building is named in these rules. [ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives them.

### How far the way there still matters

Each place was reached from eight sides, by walks of up to 6 m, and compared with a figure placed there directly. A difference counts when no place within 1.6 m gives the same result.

| | Before | Now |
|---|---|---|
| Walks that end with another picture, human scale | 157 of 1240 | 31 of 1240 |
| The same, P1 district | 78 of 679 | 32 of 679 |
| Straight walks of up to 12 m where a part changes three times or more | 35 of 788 | 35 of 788 |

Most of the walks that remain are on stairs, where walls wait longer on purpose. The narrower slack did not bring flicker back, as the last line shows.

### See why a part gives way

F12 now also writes `visibility.csv`. Each line is a part that a rule named: its role, its building, what it is fixed to and touches, what every rule asked for in order, and the final decision with its reason.

## Second review: five defects

The project owner played the storey view and reported five defects. Two things were wrong: what decided that a wall gives way, and how the wall left. They are corrected in separate commits.

- **A** is the version that was played, commit `6e97771`.
- **B** has the same decisions as C, with walls that still slide. It is commit `7d302d2`, with the last correction to the decisions added.
- **C** has the new decisions and walls that fade in place. It is the version delivered.

The three were filmed on the same walks, with the same camera and the same frames.

| Walk | A, B and C side by side |
|---|---|
| A building in front leaves | [passing-the-houses](clips/p1-6-2/abc-passing-the-houses.mp4) |
| At the door of the shop | [at-the-shop-door](clips/p1-6-2/abc-at-the-shop-door.mp4) |
| Small moves at the foot of a stair | [hesitating-at-the-stairs](clips/p1-6-2/abc-hesitating-at-the-stairs.mp4) |
| Crossing, stopping and turning on a landing | [stopping-at-the-turn](clips/p1-6-2/abc-stopping-at-the-turn.mp4) |
| On the second flight | [on-the-upper-flight](clips/p1-6-2/abc-on-the-upper-flight.mp4) |

A building in front leaves, every 0.07 s:

![A building in front leaves: A, B, C from top to bottom](captures/p1-6-2/abc-building.jpg)

Crossing the landing, stopping, and turning back, every 1.6 s:

![The landing: A, B, C from top to bottom](captures/p1-6-2/abc-landing.jpg)

### What caused them

| Defect | Cause | Correction |
|---|---|---|
| A building in front leaves in pieces, with dark bands and large dark faces | Its parts were judged one by one, so some left while others were cut. They returned after 0.1 s or 1.2 s. The sliding cut also drew its dark top at every height. | The building is judged as a whole and leaves in one manner. The cut no longer moves. |
| A hole opens in the roof of the kiosk, for no reason | The local opening also served places the figure could walk to | It serves only the body, and only parts that belong to no building |
| The wall and railing beside a stair rise and drop at its entrance | The decision depended on the exact surface under the feet. One step from the corridor to the landing changed it. | Places are measured by the walk between them. Railings stay with their floor. |
| The wall between two flights comes back too late on the landing | The same cause. It came back only on the first step of the next flight, after 1.2 s. | It depends on what it hides from where the figure stands. It comes back near the middle of the landing, also when the figure stops there. |
| On the second flight, the flight below shows and the back wall is gone | Walls of the stairwell were cut 0.8 m above the floor of the storey, whatever flight was in use | They are cut above the lowest floor that matters at that level. The back wall hides none, so it stays. |

The last review of the captures found one more, made by the first version of these corrections. In the works, the footbridge above the stair came back during the climb and hid it. Everything in the building counted as a wall of the stair. Only what stands beside the stair, and starts no higher than its last step, counts now. A test climbs there too.

No place, stair or building is named in these rules. [ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives them.

### How walls leave

![Four looks on the same frames: sliding, grain, patches, patches with grain](captures/p1-6-2/transitions.jpg)

From top to bottom: the sliding cut, the even grain, the patches, the patches with a border of grain.

**The even grain between two fixed cuts was chosen.** The lower part of the wall stays solid and the rest becomes lighter everywhere at once. The patches are closest to Baldur's Gate, where they work on painted walls. On these plain gray volumes they look like camouflage.

The amount of edges in the picture shows it. Each frame was slightly blurred, as the eye does with a fine grain, then its edges were summed while a building leaves:

| Look | Before | Highest on the way | After |
|---|---|---|---|
| Sliding cut | 42.7 | 44.4 | 42.1 |
| **Even grain** | 42.7 | **43.2** | 42.1 |
| Patches | 42.7 | 46.8 | 42.1 |
| Patches with grain | 42.7 | 46.8 | 42.1 |

While a storey changes, the sliding cut and the even grain are equal on this measure, at 41.8. The patches reach 45.3 and 47.1.

`--transition patches` and `--transition frayed` show the two others in play.

The figure stays readable during a fade. Its shape used to come from the depth pass, which leaves out the grain, so it was lost for up to 0.2 s behind a wall on its way. It now also shows on the grain.

### The delay of 1.2 s is gone

It hid decisions that changed their mind. Every wall now returns after 0.1 s and fades in 0.25 s. What prevents hesitation is slack in meters inside the decision: a wall drops at one place and rises at another.

## A first proposal, rejected

This slice first went another way. Masses opened only along the lines of sight to the places needed, and every storey stayed in the picture. It changed three times less of the picture than the hybrid view, and an independent judge found the route in sight almost as often.

**The project owner played it and rejected it.** The openings were very confusing, and stairs showed many different glitches. The owner preferred the previous hybrid view, despite its bugs, and named the reference: Baldur's Gate, Diablo, and other games with this kind of view.

So the hybrid view is back, and this slice corrects it. The rejected version stays in the history of the branch, at commit `9282161`.

## What was wrong on stairs

The defects were found by filming climbs along the walls of the stairwell, as the owner asked, then by a test that reads every frame.

| Seen in play | Cause | Correction |
|---|---|---|
| The next landing and its flights float above the figure | Any floor within reach counted as a place to show | Floors of other storeys are left out, except the landing that the flight leads to |
| The storey changes late, or twice | It depended on the room under the feet | It opens when the feet are 0.5 m below its floor, with 0.3 m of slack on the way down |
| Walls jump from one height to another | A new cut height applied in one frame | The change takes 0.25 s. It was a slide, and is now [a fade in place](#how-walls-leave). |
| Windows and pillars appear at once | They forgot the transition of their wall when a storey opened | They continue from where the wall stands |
| Walls come and go on a landing | A wall rose as soon as nothing asked for it | It waited 1.2 s, and now [depends on the place](#what-caused-them) |
| Dark bars hang across rooms | Lintels and window heads stayed above the cut | The whole storey stops 0.55 m under its ceiling |
| Front walls rise again in front of the figure | They were judged by what they hid at each step | They stay low for the whole storey |
| Buildings open while the figure is still in the street | Their rooms counted from the outside | Rooms open once the figure is inside |
| Half-erased posts and walls | The local dissolve | Left to what belongs to no building, such as bridges and docks. The figure shows through the rest. |

Before the last two rows of transitions were corrected, one climb of two storeys had 194 sections that jumped or came back. It now has none.

[ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives the rules.

## Two cases reported by the project owner

**The wall between two flights.** It is low while the figure climbs behind it, and stands while the figure climbs in front of it. The wall is built storey by storey, so the part of one storey ends where the flight ends. The part above continues it, at the height it keeps once the figure reaches the landing.

| Behind the wall | In front of it |
|---|---|
| ![The wall is low](captures/p1-6-2/behind-the-wall.jpg) | ![The wall stands behind the figure](captures/p1-6-2/before-the-wall.jpg) |

The works follow the same rule:

![In front of the wall in the works](captures/p1-6-2/works-before-the-wall.jpg)

**The way out of the hall.** The gallery above the hall is hidden, so the doorway to the stairs shows.

![The hall, the doorway and the stairs](captures/p1-6-2/hall-to-the-stairs.jpg)

## In motion

- [Up two storeys, against the outer walls](clips/p1-6-2/climbing-along-the-walls.mp4)
- [Up two storeys, against the wall between the flights](clips/p1-6-2/climbing-along-the-spine.mp4)
- [Down two storeys, against the walls](clips/p1-6-2/coming-down-along-the-walls.mp4)
- [From the street into the residence](clips/p1-6-2/entering-the-building.mp4)

## What the tests check

`climb.rs` walks two storeys up and down, against the outer walls and against the wall between the flights, at 30, 60 and 120 Hz. It reads what is drawn from the table sent to the shader, not from the decision. At every frame:

- the floor under the feet is whole;
- the figure is never out of sight for more than 0.1 s;
- no section gains or loses height faster than a transition allows;
- no section leaves and comes back within 0.8 s;
- each storey opens once, in order;
- 0.45 s after the figure passes in front of the wall between two flights, that wall stands at least 1 m above its feet. On the last half meter of the flight, 0.79 m is enough.

Two of these checks changed in this review. The exception for the wall just left behind is gone. The last one was refined: near the top of a flight, the wall of the next storey now has its final height of 0.8 m above the coming floor, where it used to stand higher and then drop. The first 0.25 m climbed on a flight is also left out when the figure leaves it, since the wall may still be fading.

`steady.rs` walks through the places of the five defects, at the same three rates, and reads the same table:

- crossing the entrance of a stair again and again changes nothing;
- crossing a landing moves the wall once, also when the figure hesitates in the middle of it;
- turning back while the wall is on its way takes it back, without a jump;
- railings stay as long as their floor;
- the back wall of a stair stays, and flights left behind stay enclosed;
- the footbridge above the stair of the works stays away for the whole climb;
- nothing opens around a figure in plain sight;
- a building in front leaves as one, in one manner;
- no cut travels: between two frames, a section is on one fade or at one of its ends, and all of a part fades together;
- nothing changes once the figure has stopped, and no grain is left.

`coherence.rs` reads what is left once every decision is made:

- from every walkway of both layouts, every 4 m, nothing hangs in the air, no detail outlasts its owner, and none stands above what holds it. The same check finds the cornice and the panel when they are put back;
- four places give exactly the same picture placed there or reached from two to four sides;
- all over the human scale layout, the way there only matters near a limit, but for 4 % of the walks at most;
- from the works to the street and back under the viaduct, at three rates and on every frame, the shops keep their foot, the booth its corner, and the cornice never outlasts its wall;
- six crossings between the street and the viaduct show the same two pictures;
- the table of a report names every part that gives way.

A small angled building checks that the tall wing in front is cut, its cornice goes, and the low wing stays with its plinth.

Two older tests changed. A mass in front of a room is now expected to keep its foot, where it used to vanish. The figure may step back 2 m from a doorway before the next room closes, where it was 4 m. The others pass as they were.

Another test in `climb.rs` stands on each flight of both stairs of the residence, at nine places on each, and checks how much of the wall between them is drawn. A small house with two halves at different levels checks that a storey is read from its slabs. The passage from one state to another has its own tests. The older tests still run on both layouts and every foundry stage: no floor in use gives way, nothing floats, decisions settle, and the walk is the same with any view.

329 tests pass, with formatting and Clippy.

## Rest and cost

**This review.** 1600 × 900, release build, three passes through each layout, one version after the other. Another program was running at first, so the first pair of runs on the human scale layout is left out. All passes below ran at the same pace.

| | Before | Now |
|---|---|---|
| **Decision**, 95th / 99th percentile, human scale | 1.65 / 2.83 ms | 1.81 / 3.21 ms |
| Decision, 95th / 99th percentile, P1 district | 0.30 / 0.59 ms | 0.33 / 0.62 ms |
| Frame, 95th / 99th percentile, human scale | 6.1 to 6.2 / 6.6 to 6.7 ms | 6.1 to 6.2 / 6.6 to 6.9 ms |
| GPU, median, human scale | 1.24 to 1.29 ms | 1.26 to 1.27 ms |
| Draw calls, meshes, materials, human scale | 500, 151, 17 | 500, 151, 17 |

A decision costs about a tenth more, and frames take the same time. Cut parts need a row each in the table of the shader: 287 at most, of 511. No pixel changes at rest: the reference views of both layouts, each drawn in the same ways as before.

**The review before.** 1600 × 900, release build, walks through a whole layout, three passes each. **Another program was using the graphics card**, so frame times are longer than in the earlier version of this page and vary from one run to the next. Only runs made in the same conditions are compared.

| | A | C |
|---|---|---|
| **Decision**, 95th percentile, human scale | 2.4 to 2.7 ms | 3.3 to 3.5 ms |
| Decision, 99th percentile, human scale | 3.4 to 3.6 ms | 4.8 to 4.9 ms |
| Decision, 95th / 99th percentile, P1 district | 0.7 / 1.0 ms | 0.5 / 1.0 ms |
| Frame, 95th percentile, human scale, slow passes | 20.6 ms | 20.7 to 21.4 ms |
| Frame, 99th percentile, human scale, slow passes | 22.2 to 22.4 ms | 22.2 to 23.3 ms |
| **GPU**, median, human scale, fast / slow passes | 0.55 to 0.58 / 0.67 to 0.69 ms | 0.57 / 0.63 to 0.65 ms |
| GPU, median, P1 district, fast passes | 0.55 ms | 0.56 ms |
| GPU, depth pass alone, human scale | 0.05 ms | 0.06 ms |
| Draw calls, median, human scale / P1 district | 500 / 399 | 500 / 399 |
| Meshes / materials, human scale | 151 / 17 | 151 / 17 |

The two versions ran in turn, twice each on the human scale layout. The display changed its pace during the runs, with either version: some passes ran at about 9.4 ms per frame, others at 16.7 ms. Only passes at the same pace are compared. C had a single fast pass on the human scale layout, and its 95th percentile was 11.5 ms, against 10.5 to 10.7 ms for A.

- **CPU.** Decisions cost about a third more on the human scale layout, close to 1 ms at the 95th percentile. Every wall near a stair is now compared with the floors it may hide. A decision is taken every 0.2 m of walk, not on every frame. Frames lose up to 0.8 ms at the 95th percentile. The P1 district declares no building and pays nothing.
- **GPU.** Fades add about 0.01 ms, in the depth pass. No pass, material or draw call was added. The table sent to the shader has two rows for each mass instead of one: 16 KiB on each frame.
- The version before this review took 1.4 ms per decision and 4.7 ms per frame when alone on the machine. **The new one was not measured alone.**

**At rest**, no pixel changes: 39 reference views of both layouts, each drawn in 13 ways, 24 images each, with three runs at once.

## Play it

About five minutes, with `--layout scale`.

1. Walk from the lower street to the residence door. The building should open when you step in, and not before.
2. In the hall, look for the doorway to the stairs.
3. At the foot of the stairs, go back and forth between the corridor and the first steps. Nothing should change.
4. Climb along the outer walls, then along the wall between the flights. That wall should be low when you climb behind it, and whole when you climb in front of it. Stop on a landing, on each side of its middle.
5. Turn back in the middle of a flight, then while a wall is fading. Nothing should jump or flicker.
6. Walk along the low street, past the kiosks. Each building should leave and return as one.
7. Leave by the upper door, then come back through the works: catwalk, stairs, hall. Nothing should float or stand above a cut wall.
8. Go out under the viaduct, into the passage, then to the street. The buildings in front should keep a low outline all the way. Come back to one spot of the street from both sides: it should look the same.
9. Press F9 to compare with the older techniques, and F4 to see the city without any handling.
10. Press F12 wherever the picture is wrong, and send the folder.

Then run the P1 district without `--layout`. Visit the second crossing, the gallery, the nave and the Toll House.

Questions for the review: does a wall that fades distract you less than one that slides? Does the change of storey come at the right moment? Are the dark tops of the cut walls clear, or too strong? Is the figure easy to follow behind posts?

## Limits

- **Not accepted in play yet.**
- **The density above is gone while inside.** This follows from the chosen view. The playtest of P1.6 had noted this loss.
- **Solid blocks show a large dark face** where they are cut, in front of the covered street and the courtyard. Buildings in front now keep their foot, so this shows more often, as at the bottom of the pictures of the street.
- **Posts in the street still cross the figure.** Its shape shows through them.
- **The landing ahead shows alone** for a moment, just before its storey opens.
- **The P1 district declares no building.** It keeps the rules of P1.5, with the new timing, the fades and the shape of the figure.
- **The wall between two flights stands only 0.8 m high on the last steps.** It has the height of the next storey, so that it does not move again on the landing.
- **The kiosk facing the shop is cut while the figure is at the door.** It hides the street the figure walks out to. It used to stay whole, with a hole in its roof.
- **The grain shows for a quarter of a second** on bright roofs, on a large screen with one pixel per cell. It is fixed on the screen, not on the wall.
- **The residence changes as a whole at the edge of the viaduct.** It hides the passage from below, and stands behind the figure from the street. On one diagonal of the street it closes, then gives way again 2 m further.
- **While coming down, the landing of the storey just left** stays in view for about 4 m of walk.
- **Climbs are judged frame by frame in the residence only.** In the works, tests check the railings and the footbridge, and captures the rest.
- **The measures of time were not made alone on the machine.** They compare versions, and are not reference values.
