# P1.6.2 results

A building now shows the storey in use like a plan with walls, and hides everything above it. The view stays steady on stairs, along the walls as well as in the middle of the flights.

**Delivered for review.** The project owner decides on the picture after [playing it](#play-it). Every figure below comes from scripts and tests. The physical world did not change: no part, collision, support, route or identifier moved.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Before, P1.6.1 | After |
|---|---|
| ![Switchback before](captures/p1-6-2/stairs-before.jpg) | ![Switchback after](captures/p1-6-2/stairs.jpg) |
| ![Half landing before](captures/p1-6-2/half-landing-before.jpg) | ![Half landing after](captures/p1-6-2/half-landing.jpg) |
| ![Street entrance before](captures/p1-6-2/entrance-before.jpg) | ![Street entrance after](captures/p1-6-2/entrance.jpg) |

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
| Walls jump from one height to another | A new cut height applied in one frame | The cut slides there in 0.25 s |
| Windows and pillars appear at once | They forgot the transition of their wall when a storey opened | They continue from where the wall stands |
| Walls come and go on a landing | A wall rose as soon as nothing asked for it | It waits 1.2 s |
| Dark bars hang across rooms | Lintels and window heads stayed above the cut | The whole storey stops 0.55 m under its ceiling |
| Front walls rise again in front of the figure | They were judged by what they hid at each step | They stay low for the whole storey |
| Buildings open while the figure is still in the street | Their rooms counted from the outside | Rooms open once the figure is inside |
| Half-erased posts and walls | The local dissolve | Left to bridges and docks. The figure shows through the rest. |

Before the last two rows of transitions were corrected, one climb of two storeys had 194 sections that jumped or came back. It now has none.

[ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives the rules.

## Two cases reported by the project owner

**The wall between two flights.** It is low while the figure climbs behind it, and stands while the figure climbs in front of it. The wall is built storey by storey, so the part of one storey ends where the flight ends. The part above continues it up to the height of a person, then drops when the figure reaches the landing.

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
- no section leaves and comes back within 0.8 s, except the wall just left behind on the last steps;
- each storey opens once, in order;
- 0.45 s after the figure passes in front of the wall between two flights, that wall stands at least 1 m above its feet.

Another test stands on each flight of both stairs of the residence, at nine places on each, and checks how much of the wall between them is drawn. A small house with two halves at different levels checks that a storey is read from its slabs. A cut that slides to another height has its own test. The older tests still run on both layouts and every foundry stage: no floor in use gives way, nothing floats, decisions settle, and the walk is the same with any view.

302 tests pass, with formatting and Clippy.

## Rest and cost

1600 × 900, release build, a walk through the whole section, alone on the machine. *Before* was measured earlier in this slice on the merged build of P1.6.1.

| Human scale | Before | After |
|---|---|---|
| Frame, median | 5.3 ms | 4.7 ms |
| Frame, 95th / 99th percentile | 6.1 / 6.7 ms | 5.7 / 6.9 ms |
| GPU, median | 0.86 ms | 0.80 ms |
| Draw calls, median | 499 | 500 |
| Meshes / materials | 150 / 17 | 151 / 17 |
| Process memory after three walks | 0.52 GiB | 0.53 GiB |

A decision is taken every 0.2 m. The frames that carry one spend 1.4 ms on it at the 95th percentile, and 2.2 ms at the 99th. For times, the After column gives the middle of three passes. The P1 district was not timed again.

**At rest**, no pixel changes: 39 reference views of both layouts, each drawn in 13 ways, 24 images each. Six runs shared the graphics card at first, and 13 views then showed up to 19 changing pixels, also with the view handling off. Played again with at most three runs at once, these 13 views show none. Four of them were played again just before the last rule for the wall between two flights, which does not change how things are drawn.

## Play it

About five minutes, with `--layout scale`.

1. Walk from the lower street to the residence door. The building should open when you step in, and not before.
2. In the hall, look for the doorway to the stairs.
3. Climb along the outer walls, then along the wall between the flights. That wall should be low when you climb behind it, and whole when you climb in front of it.
4. Turn back in the middle of a flight, twice. Nothing should jump or flicker.
5. Leave by the upper door, then come back through the works: catwalk, stairs, hall.
6. Press F9 to compare with the older techniques, and F4 to see the city without any handling.
7. Press F12 wherever the picture is wrong, and send the folder.

Then run the P1 district without `--layout`. Visit the second crossing, the gallery, the nave and the Toll House.

Questions for the review: does the change of storey come at the right moment? Are the dark tops of the cut walls clear, or too strong? Is the figure easy to follow behind posts?

## Limits

- **Not accepted in play yet.**
- **The density above is gone while inside.** This follows from the chosen view. The playtest of P1.6 had noted this loss.
- **Solid blocks show a large dark face** where they are cut, in front of the covered street and the courtyard.
- **Posts in the street still cross the figure.** Its shape shows through them.
- **The landing ahead shows alone** for a moment, just before its storey opens.
- **The P1 district declares no building.** It keeps the rules of P1.5, with the new timing, the sliding cuts and the shape of the figure.
- **The wall between two flights moves twice per storey.** On the last steps it stands 1.8 m high, then it drops by 1 m on the landing.
- **Climbs are judged frame by frame in the residence only.** The stairs of the works were checked on captures.
