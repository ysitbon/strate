# P1.6.3 results

A post of a few millimeters now divides a doorway and stops the figure. Both the width check and the movement used to ignore it, so they agreed and were both wrong.

Every figure below comes from tests and scripts without a window. The camera, the rendering and the content of both districts are unchanged. No manual playtest was made for this slice.

| | On `main` | Now |
|---|---|---|
| Width beside a 5 mm post in a 1.20 m doorway, expected 0.5975 m | 1.2000 m | 0.5975 m |
| A body of 0.70 m walks at that post, or at either gap | Crosses, from both sides | Stops, from both sides |
| Widths wrong by more than rounding, in 20 doorways | 9 | 0 |
| Attempts to cross with the wrong outcome, of 3,816 | 852 | 0 |
| Widths, faults, routes and identifiers of both districts | | Unchanged |

[ADR-0002](../adr/ADR-0002-spatial-contracts.md#thin-solids-at-a-doorway) holds the decisions.

## Root cause

A polygon that measures an area refuses a shape without one. Its callers read that refusal as free space.

```mermaid
flowchart LR
    Near["Solids nearby<br>bounds only"] --> Height{"Within the height?"}
    Height --> Shape["Footprint<br><b>lost under 1 cm² or 1 mm²</b>"]
    Shape --> Cut["Cut to the doorway<br><b>lost under 0.1 cm²</b>"]
    Cut --> Width["Width<br><b>1 cm ignored at each jamb</b>"]
    Shape --> Push["Push the body out"]
```

| Step | Finding on `main` |
|---|---|
| Nearby solids | Correct. The index compares bounds, and a post of 1 mm is a candidate |
| Height | Correct for a footprint. `outline_between`, written for S6, left this check to its caller when a box is upright |
| Footprint | An upright box needed 1 cm², a leaning one 1 mm². The same 5 mm post was found when authored with `beam` and lost when authored with `upright`. At 10 mm, right at the limit, the rotation decided |
| Cut | The last 3 mm of the corner of a thick crate cover 9 mm². They were dropped, and the doorway stayed 1.20 m wide |
| Width | The region was shrunk by half a joint on each side, so 5 mm of lining on a jamb did not count. `entrance_fault` then forgave another 2 cm |
| Collision | The controller and `blocks_body` skipped every solid without a footprint |
| Collision resolution and portals | Correct. Once the controller sees a thin solid, the existing solver holds it |

Repairing the first footprint alone would have left the cut and the jambs wrong.

## What changed

An [`Outline`](../../crates/strate-core/src/outline.rs) is the plan of a solid for questions about what is in the way. It has no least size.

- `outline_between` checks the height itself, and returns nothing only when no part of the solid is there.
- Cutting an outline drops what reaches past the line by 0.1 mm or less, which is contact. It never looks at the area left.
- Movement, `blocks_body`, S2, the occupants of shafts and S6 share it. `ConvexPolygon` keeps its limits for operations that measure an area. The function that cuts both is the same.
- A box counts as upright when it leans by less than 0.01 mm over its height. The former limit allowed 4 mm over 3 m, more than some posts are wide.
- `entrance_fault` allows 1 mm for rounding instead of 2 cm. A joint tolerance says whether two surfaces touch, not whether a body fits.

Nothing is inflated, no limit was lowered for everyone, and no size is treated as a special case. The increments of movement, the solver and the local query are the same.

## The post of ADR-0002

```text
             north
  ███████████▌   0.5975   ▪   0.5975   ▐███████████     1.20 m between the jambs
             ▌            5 mm         ▐
             south                          the body needs 0.70 m
```

Two seconds of walking at 4.3 m/s and 60 Hz, from 2 m away. `z` is zero in the middle of the wall. A body touches the post head on at 0.3525 m.

| Aim | From | `main` ends at | Closest to a solid | Now ends at | Closest to a solid |
|---|---|---|---|---|---|
| Post | South | +3.650, crossed | 0.004 m | −0.352 | 0.350 m |
| Post | North | −3.650, crossed | 0.004 m | +0.352 | 0.350 m |
| Left gap | South | +3.650, crossed | 0.248 m | −0.225 | 0.350 m |
| Left gap | North | −3.650, crossed | 0.248 m | +0.225 | 0.350 m |
| Right gap | South | +3.650, crossed | 0.248 m | −0.225 | 0.350 m |
| Right gap | North | −3.650, crossed | 0.248 m | +0.225 | 0.350 m |

## Regression matrix

Each doorway stands in nine places: in eight directions, at positions like those of both districts, and once 900 m from the origin. The expected widths and outlines are worked out by hand in `f64`, in [`scene.rs`](../../crates/strate-core/tests/thin_solids/scene.rs) and [`cases.rs`](../../crates/strate-core/tests/thin_solids/cases.rs). Neither S2 nor the controller is used to check the other.

Each crossing is tried from both sides and with steps of 1 cm, one frame, 33 cm and 4 m. After every call, the distance to each solid, the floor and the length of the move are checked. Two widths are those of the south and north sides.

| In the doorway | Expected, m | `main` | Now | Crosses | Wrong attempts on `main` |
|---|---|---|---|---|---|
| Nothing | 1.2000 | 1.2000 | 1.2000 | Yes | 0 of 216 |
| Centered post, 1 mm | 0.5995 | **1.2000** | 0.5995 | No | **216 of 216** |
| Centered post, 5 mm | 0.5975 | **1.2000** | 0.5975 | No | **216 of 216** |
| Centered post, 10 mm | 0.5950 | **1.2000** in 4 of 9 places | 0.5950 | No | **96 of 216** |
| Centered post, 11 mm | 0.5945 | 0.5945 | 0.5945 | No | 0 of 216 |
| 5 mm post against the jamb | 1.1950 | **1.2000** | 1.1950 | Yes | 0 of 216 |
| 5 mm post, 10 cm from the jamb | 1.0975 | **1.2000** | 1.0975 | Yes, on the wide side | 0 of 144 |
| Leaning 5 mm post | 0.5325 | 0.5325 | 0.5325 | No | 0 of 216 |
| Two 5 mm posts, 0.395 m apart | 0.3975 | **1.2000** | 0.3975 | No | **216 of 216** |
| Two 5 mm posts, 0.745 m apart | 0.7450 | **1.2000** | 0.7450 | Yes, between them | **108 of 216** |
| Posts that overlap in projection | 0.5500 | 0.5500 | 0.5500 | No | 0 of 216 |
| Corner of a thick crate | 0.5970, 0.3970 | **1.2000**, 0.3970 | 0.5970, 0.3970 | No | 0 of 216 |
| Thick wall over 5 mm of the opening | 1.1950 | **1.2000** | 1.1950 | Yes | 0 of 216 |
| Curb, and thin post, below the step | 1.2000 | 1.2000 | 1.2000 | Yes | 0 of 432 |
| Bar over the head | 1.2000 | 1.2000 | 1.2000 | Yes | 0 of 216 |
| 2 mm bar at the waist | 0.0000 | 0.0000 | 0.0000 | No | 0 of 216 |
| 1 cm narrower than the body | 0.6900 | 0.6900 | 0.6900 | No | 0 of 72 |
| As wide as the body | 0.7000 | 0.7000 | 0.7000 | Yes | 0 of 72 |
| 1 cm wider than the body | 0.7100 | 0.7100 | 0.7100 | Yes | 0 of 72 |

Within 100 m of the origin, the largest error is 0.006 mm. At 900 m the tests allow 0.44 mm, which is what `f32` leaves there.

Other tests cover:

- 600 doorways with up to six turned posts at random, against a sine, a cosine and a sort;
- the same post from each constructor, and a post 3 mm out of plumb;
- a body pushed at a post from 24 directions until it rests, and one that slides along a sheet of 1 mm without losing ground;
- random walks between thin solids, and against a sheet of 1 mm that closes a room;
- a movement divided in 1 to 250 parts, which stops at the same place;
- a thin post on a flight, where the height of the body follows the floor.

Of these 16 tests, 12 fail on `main`. The four that pass there show what was already correct: sliding along a sheet of more than 1 cm², staying behind a closed one, a screen beyond the doorway, and exact contact.

### Exact contact

A body of radius 0.35 m fits an opening of 0.70 m, from the axis or 0.2 m beside it. The controller stops correcting below 2 mm of overlap. It therefore passes 0.6985 m and not 0.6975 m, on `main` as now. S2 reports the exact width and refuses an entrance that lacks more than 1 mm, so it is the stricter of the two.

## Who uses a footprint

| Consumer | Needs | Status |
|---|---|---|
| S2, `clear_opening` and `entrance_fault` | Clearance | **Corrected** |
| Controller, `walk` | Blocking geometry | **Corrected** |
| `SolidIndex::blocks_body`, also used to place rails | Blocking geometry | **Corrected** |
| `shaft_blockers` | Blocking geometry beyond the 20 mm joint | **Corrected.** It claimed that no part is too thin, and missed a rod of 5 mm |
| S6, `overhangs` | Existence | Already correct. Now shares the outline, with the same results |
| `headroom`, and the height found by S2 | Clearance | Already correct. They cut solids, not areas |
| `window_fault`, `OrientedBox::separation` | Contact | Already correct |
| `account`, usable area and floor in `measure` | Area | Depends on the area on purpose |
| Surfaces, spaces, reserved outlines, `cover` | Area | Depends on the area on purpose. S1 keeps its seams of 15 and 25 mm |
| `contact_hold`, `reached_halves` | Structural validation | Depends on the area on purpose. A post under 1 cm² counts as unsupported, which errs on the safe side |
| Clear height in `measure` | Clearance | **Limitation.** An upright post under 1 cm² makes a room 0.10 m high instead of being deducted. It reports a fault that is not there, and hides none |
| `obstructions`, used when an edit is applied | Clearance of routes | **Limitation.** It ignores an overlap under 100 cm², so an edit may add a post of 9 cm to a reserved lane. This belongs to S5, before P1.7B |
| District layout: chamfers, shares of a storey | Area | Depends on the area on purpose |
| `room` in the traces of the sandbox | Diagnostic | **Limitation.** The distance written to `trace.csv` ignores a post under 1 cm². No such part exists today |
| Masses, focus and comparison in the sandbox | Rendering | Depends on the area on purpose, and outside this slice |

## The districts

Neither layout contains a part with a footprint under 10 cm², at any stage of the foundry. The defect was waiting for finer geometry, and the correction reveals no fault in what exists.

A complete listing of both districts was compared before and after: every part with its identifier, shape and supports, the width and free height of every threshold at three heights, every entrance, shaft, misfit, overhang and headroom, and 11,008 series of pushes from the middle of every floor.

- All listed facts are identical. So are the drawings and tables of the survey.
- 56 series of pushes end up to 0.02 mm away, on the same floor, which is rounding.
- The acceptance tests pass unchanged: the walk up and back, the closed doors and the detour, the stairs, the pushes against every edge, and the rebuild.

The listing was made with a temporary program that is not in the repository. The survey and the tests are.

## Cost

Five runs of each version in alternation, on one machine. Medians.

| Walking, one frame | `main`, ns | Now, ns | Candidates | Allocations |
|---|---|---|---|---|
| Unobstructed | 114 | 115 | 4.0 | 0 |
| Between walls, no contact | 151 | 149 | 4.0 | 0 |
| Sliding along a wall | 462 | 382 | 9.4 | 1.40 → 0 |
| Aisle of 5 mm posts, no contact | 184 | 183 | 4.0 | 0 |
| Among 5 mm posts, in contact | 181 | 219 | 4.3 → 4.9 | 0.29 → 0 |
| Among 20 cm posts, in contact | 303 | 267 | 5.8 | 0.60 → 0 |
| Among leaning 5 cm posts, in contact | 468 | 470 | 5.7 | 1.39 → 1.40 |
| Dense shelves on both sides | 502 | 455 | 4.0 | 0 |
| Scale layout, lower street to belvedere and back | 519 | 513 | 19.8 | 0.67 |

Only the walk among 5 mm posts takes longer: it now collides with them, where it went through. An upright solid no longer allocates. Posts authored as vertical beams, such as those of the rails, still do. The query is as local as before.

| One doorway | `main`, µs | Now, µs | Allocations |
|---|---|---|---|
| Empty | 1.04 | 0.32 | 13 → 3 |
| One 5 mm post | 3.72 | 1.51 | 37 → 17 |
| One 5 cm post | 2.70 | 1.51 | 33 → 17 |
| One leaning 5 cm post | 4.42 | 3.29 | 43 → 28 |
| Eight 5 cm posts | 14.96 | 10.93 | 170 → 112 |

| Offline checks of the section | `main`, ms | Now, ms |
|---|---|---|
| S1, reserved volumes | 14.7 | 15.4 |
| S2, all 74 thresholds | 3.34 | 3.54 |
| S3, all flights | 0.59 | 0.62 |
| S6, overhangs | 4.85 | 4.79 |

S2 takes 6 % longer on the section, because jambs that touch the end of an opening are now examined. Its figures come from four runs of 400 samples each. The machine switches between two speeds, close to a factor of two apart, which makes the seven samples of `contract_cost` too few for a check this short. S1 and S3 did not change, and their difference shows the noise.

## What remains

- **S2 measures one doorway.** It projects the solids within 0.34 m of the line, and does not prove that a route exists. A screen further away still closes the way.
- **No solid can be declared passable.** Every one blocks unless it stays below the step or above the head. A curtain would need an explicit rule, shared by S2 and movement.
- **Sliding depends on the length of a step.** Beside two openings, a body pushed with long steps may slip around a post into the wider one, where short steps leave it in place. It never enters a solid. The solver is the same as before.
- **A body pushed exactly head on can balance** on a post for a few seconds before it slides to one side. It then rests without oscillation.
- **The height of the step has no tolerance.** A solid that rises to exactly that height may or may not block, by rounding. Author curbs at least 1 mm lower.
- **Solids under 1 mm are not tested.** Solids are boxes, and outlines are convex.
- The three limitations of the [audit](#who-uses-a-footprint). `obstructions` has to be settled before edits of the block.

## Reproduce

```sh
cargo test -p strate-core --test thin_solids -- --nocapture --test-threads 1   # matrix, widths and traces
cargo run --release -p district-demo --example walk_cost                       # walking and doorways
cargo run --release -p district-demo --example contract_cost                   # offline checks
cargo run --release -p district-demo --example survey -- <directory>           # drawings and tables of the section
```

| Check | Result |
|---|---|
| `cargo test --workspace` | 459 tests pass: 137 in the core, 52 in the district, 270 in the headless application |
| `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Clean |

The next slice is [P1.7A](plan-v5.md#street-relief).
