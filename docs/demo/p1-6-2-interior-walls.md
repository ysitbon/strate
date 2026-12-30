# P1.6.2: walls between rooms do not need to move

**Decided: `fixed-low`, at 1.8 m.** The project owner played all three policies and kept this one. It is now the default, and [ADR-0003](../adr/ADR-0003-player-visibility.md#walls-between-rooms) records the rule. `dynamic` and `fixed` stay available for comparison.

**Since then, everything that is cut shares that height**: facades, corners, buildings in front and walls beside a stair. See the [sixth review](p1-6-2-results.md#sixth-review-cuts-at-one-height). The pictures and figures of this page were made before, when only the walls between rooms had it.

A building already cuts its walls at the height of the storey, 2.35 m above the floor in the residence. The walls that hid the room in use or the next steps then dropped to 0.8 m, and rose again later. This page compares that second step with walls that never move.

| Policy | Walls between rooms |
|---|---|
| `dynamic`, the former default | Cut with the storey, and lowered to 0.8 m where they hide the place in use |
| `fixed` | Cut with the storey, wherever the figure is |
| `fixed-low`, the default | Cut 1.8 m above their own floor. A lower wall is not raised, and the cut of the storey stays the upper limit. |

## Play it

```sh
cargo run --release -- --layout scale
cargo run --release -- --layout scale --interior-walls dynamic
cargo run --release -- --layout scale --interior-wall-height 1.5
cargo run --release -- --replay <report.txt> --interior-walls fixed-low   # a reported view under this policy
```

**I** goes from one policy to the next. The line at the top of the screen names it. The height is `partition height` in the tuning panel (T), from 0.5 to 3 m. The figure, the camera and the framing stay where they are. The walls fade to their new height in 0.25 s, and the view is judged as if the figure had just been put there, so nothing of the former policy remains.

F12 saves the policy in the report. Older reports still open, as `dynamic`, which is how they looked.

## Side by side

From left to right: `dynamic`, `fixed`, `fixed-low` at 1.8 m. Positions and framing are the same.

Entering a room, behind a wall inside it, behind the wall of the corridor, at a corner:

![Rooms and corridor under the three policies](captures/p1-6-2/walls-rooms.jpg)

The places of captures 10 to 15, in this order:

![Reported places under the three policies](captures/p1-6-2/walls-reported.jpg)

| Situation | Clip |
|---|---|
| Along a wall, then right behind one | [on-both-sides-of-the-corridor](clips/p1-6-2/walls-on-both-sides-of-the-corridor.mp4) |
| Into a room, through a doorway, and out | [in-and-out-of-the-flat](clips/p1-6-2/walls-in-and-out-of-the-flat.mp4) |
| Toward a doorway, across the corridor, around a corner, to the stairs | [from-the-hall-around-the-corner](clips/p1-6-2/walls-from-the-hall-around-the-corner.mp4) |
| Onto a stair and off, several times | [hesitating-at-the-stairs](clips/p1-6-2/walls-hesitating-at-the-stairs.mp4) |
| Through the industrial hall | [in-the-works](clips/p1-6-2/walls-in-the-works.mp4) |
| Captures 10 and 11 | [up-the-second-stair](clips/p1-6-2/walls-up-the-second-stair.mp4) |
| Capture 12 | [around-the-wash-house](clips/p1-6-2/walls-around-the-wash-house.mp4) |
| Captures 13 and 14 | [from-the-hall-to-the-stairs](clips/p1-6-2/walls-from-the-hall-to-the-stairs.mp4) |
| Capture 15 | [along-the-terrace](clips/p1-6-2/walls-along-the-terrace.mp4) |

## What was measured

Every cell reads `dynamic` / `fixed` / `fixed-low`.

| Walk | Body hidden, mean | Any part hidden, share of time | More than half hidden, seconds of the walk | Next 3 m hidden | Wall moves |
|---|---|---|---|---|---|
| Along a wall | 0 / 5 / 2 % | 0 / 13 / 8 % | 0 / 0.1 / 0 of 2.1 | 0 / 1 / 0 % | 7 / 0 / 0 |
| Right behind a wall | 7 / 51 / 34 % | 52 / 58 / 58 % | 0 / 1.1 / 0.9 of 2.1 | 51 / 52 / 52 % | 4 / 0 / 0 |
| Into a room and out | 1 / 19 / 10 % | 7 / 43 / 41 % | 0 / 0.9 / 0.2 of 6.9 | 15 / 35 / 32 % | 21 / 0 / 0 |
| Across a narrow corridor | 0 / 1 / 0 % | 0 / 4 / 4 % | 0 / 0 / 0 of 3.0 | 0 / 0 / 0 % | 11 / 0 / 0 |
| Toward a doorway | 0 / 5 / 0 % | 0 / 27 / 6 % | 0 / 0 / 0 of 2.1 | 0 / 7 / 0 % | 0 / 0 / 0 |
| Around a corner | 0 / 11 / 3 % | 0 / 36 / 27 % | 0 / 0 / 0 of 5.0 | 19 / 31 / 23 % | 13 / 0 / 0 |
| Onto a stair and off | 2 / 2 / 2 % | 11 / 11 / 11 % | 0 / 0 / 0 of 2.8 | 6 / 6 / 6 % | 5 / 0 / 0 |
| Through the works | 0 / 0 / 0 % | 0 / 0 / 0 % | 0 / 0 / 0 of 5.8 | 0 / 0 / 0 % | 0 / 0 / 0 |
| Captures 10 and 11 | 4 / 4 / 4 % | 18 / 18 / 18 % | 0 / 0 / 0 of 1.5 | 7 / 7 / 7 % | 0 / 0 / 0 |
| Capture 12 | 0 / 16 / 8 % | 0 / 33 / 33 % | 0 / 0.8 / 0 of 3.9 | 1 / 39 / 39 % | 15 / 12 / 12 |
| Captures 13 and 14 | 0 / 0 / 0 % | 0 / 0 / 0 % | 0 / 0 / 0 of 3.2 | 0 / 0 / 0 % | 6 / 0 / 0 |
| Capture 15 | 0 / 0 / 0 % | 0 / 0 / 0 % | 0 / 0 / 0 of 3.7 | 0 / 0 / 0 % | 10 / 10 / 10 |

Wall moves count the changes of ordinary walls in the buildings entered. Those left under both fixed policies, captures 12 and 15, come with a change of storey or with entering the building.

From every place in the residence, one meter apart, 601 in all:

| Policy | Figure in full view | More than half hidden | Fully hidden |
|---|---|---|---|
| `dynamic` | 61 % | 4 % | 0.8 % |
| `fixed` | 52 % | 16 % | 5.5 % |
| `fixed-low`, 1.8 m | 54 % | 10 % | 0.8 % |
| `fixed-low`, 1.5 m | 56 % | 8 % | 0.8 % |
| `fixed-low`, 1.2 m | 58 % | 6 % | 0.8 % |

**Doorways.** Within 5 m of the figure, no threshold was hidden more under a fixed policy than under `dynamic`, but for capture 12: 30 / 40 / 33 % of them, around the wash house. Seen from above, a wall mostly hides the strip of floor behind it, 2.7 m deep in the direction of the view for `fixed`, 2.1 m for `fixed-low` and 0.9 m for a lowered wall.

**Continuity.** Pairs of touching walls that end more than 0.3 m apart, on average over a walk: 2.7 to 6.9 under `dynamic`, 1.0 to 2.0 under `fixed`, 2.0 under `fixed-low`, for the seven walks inside ordinary rooms. Under both fixed policies, every step left in the corridor, the hall and the gallery is where an ordinary wall meets the wall of a stair, which keeps its own height.

**Cost.** It is the same, and does not help to choose. Same walk three times per policy, in sequence, at 1280 × 800 with no other game running. `dynamic` ran again at the end to show the spread.

| | `dynamic` | `fixed` | `fixed-low` | `dynamic` again |
|---|---|---|---|---|
| Decision, 95th / 99th percentile | 1.69 / 3.15 ms | 1.68 / 3.15 ms | 1.67 / 3.14 ms | 1.67 / 3.13 ms |
| Frame, median | 4.72 to 4.75 ms | 4.68 to 4.74 ms | 4.69 to 4.70 ms | 4.71 to 4.74 ms |
| Frame, 95th percentile | 5.47 to 5.85 ms | 5.62 to 5.85 ms | 5.43 to 5.84 ms | 5.48 to 6.29 ms |
| GPU, median | 0.77 to 0.79 ms | 0.78 ms | 0.76 to 0.78 ms | 0.77 to 0.78 ms |

## What each policy gives

**`dynamic`** keeps the figure and the way in view almost everywhere. Its price is movement: walls drop and rise while walking around one storey, and touching walls end at different heights.

**`fixed`** gives the calmest and most complete rooms. No ordinary wall moves on a storey. Its price is the strip behind each wall: the figure disappears there entirely and only its silhouette tells where it is. The wall also covers half of the next steps when the walk follows it.

**`fixed-low`** is as calm, and the head stays visible behind most walls. Walls no longer end level with the stairs beside them. Lowering them further helps the figure little: from 1.8 to 1.2 m, places where it is more than half hidden go from 10 to 6 %.

The reported places look nearly alike under all three, but for the wash house of capture 12, because stairs, terraces and high halls keep their own rules. The difference shows in the rooms and corridors around them.

## What counts as an ordinary wall

[`interior`](../../apps/sandbox/src/interior.rs) reads it from the geometry, the declared spaces and the envelopes. It knows no camera, no figure and no building by name.

| A wall between | Follows the policy |
|---|---|
| Two ordinary rooms or corridors | Yes, with the lintels above its doorways |
| A room and a space higher than the storey, such as the entrance hall with its gallery | Yes |
| Anything and a stair, or two flights | Yes under `fixed-low`, [since the eighth review](p1-6-2-results.md#eighth-review-stairs-that-stay-still). Under `fixed` it gives way flight by flight. Of a long wall, only [the piece beside the stair](#a-long-wall-beside-a-stair) does. |
| Anything, on a storey higher than 3.9 m, such as the nave of the works | No |
| The inside and the outside | No |

Roofs, storeys above, buildings in front, facades, posts, slabs, bridges and railings are not concerned. A test compares all policies from places 4 m apart, for every part that is neither an ordinary wall nor held by one.

[`partitions`](../../apps/sandbox/src/partitions.rs) holds the policies. The solver asks it one question: at which elevation does this wall end, if it is settled? A space of another kind can get its own answer there. Before long walls were cut in pieces, every decision under `dynamic` on walks from 203 places in both districts was identical to the version reviewed before.

### A long wall beside a stair

Under `fixed-low`, the pieces have ended in one line [since the eighth review](p1-6-2-results.md#eighth-review-stairs-that-stay-still). This section describes the version before.

On the second to fifth floors of the residence, the north wall of the corridor is one part, up to 29 m long. It meets one stair or two, and counted as a stair wall all along. It rose and dropped with the figure even in front of the wash house.

![The wash house before and after](captures/p1-6-2/walls-corridor.jpg)

The view now judges such a wall in pieces. What stands beside a stair, and 1.6 m further on both sides, follows the stair. The rest follows the policy. With that margin, the figure is as visible as before from every flight and landing; with 1 m, the wall hid a little more of one landing.

- Only the view knows of the pieces. The part of the world, its identity, the collisions and the routes did not change.
- The rule reads the geometry. In both districts, these four walls are the only ones that it cuts.
- **Price.** The wash house is now like any other room: the figure is more than half hidden in 29 of 270 places, half a meter apart, where it was in one.
- **One line.** Under a fixed policy, the pieces beside a stair come no higher than the others. They used to end 0.55 m above them under `fixed-low`. The wall is level unless a piece is lowered for the stair or the next steps, and a step then shows at its end.
- That limit changes nothing to how visible the figure is, in the residence or on the walks above.

## Limits

- Hidden shares come from rays to 15 points of the body, not from the drawn picture. A thin rail counts like a wall.
- The walks last from 1.5 to 7 s. They show where the policies differ, not how often a player meets the case.
- Only the residence has several ordinary rooms that can be entered. The works and the P1 district barely change.
- No furniture or colors yet. Both would change how a wall in front reads.

The figures come from a test that runs on demand, in about 15 s:

```sh
cargo test --release -p strate-sandbox study_of_the_interior_walls -- --ignored --nocapture
```
