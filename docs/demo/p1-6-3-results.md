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
- Only a box that turns about the vertical and leans by nothing at all keeps its whole outline at every height. Any other is cut. The former limit allowed 4 mm over 3 m, more than some posts are wide. See [the plates that lean](#plates-that-lean-a-little).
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

Of these first 16 tests, 12 fail on `main`. The four that pass there show what was already correct: sliding along a sheet of more than 1 cm², staying behind a closed one, a screen beyond the doorway, and exact contact.

### Exact contact

A body of radius 0.35 m fits an opening of 0.70 m, from the axis or 0.2 m beside it. The controller stops correcting below 2 mm of overlap. It therefore passes 0.6985 m and not 0.6975 m, on `main` as now. S2 reports the exact width and refuses an entrance that lacks more than 1 mm, so it is the stricter of the two.

## Plates that lean a little

The review of this slice found a regression in its first version. An upright box needs no cut, and the test for it compared the lean over the thickness with 0.01 mm. A thin plate passed that test while its height changed by far more over its length.

Take a plate of 1 mm that crosses the doorway of 1.20 m and rises from 1.799 m at the west jamb to 1.805 m at the east one. Its lower face meets the head of the body, at 1.80 m, where x = −0.3. The body can pass to the east of that.

| | Expected | `main` | First version | Now |
|---|---|---|---|---|
| Outline over the height of the body, x | −0.6 to −0.3 | As expected | **−0.6 to 0.6** | As expected |
| Width found by S2 | 0.90 m | 0.90 m | **0.00 m** | 0.90 m |
| `blocks_body` at x = 0.15 | Free | Free | **Blocked** | Free |
| A body that walks at x = 0.15, from either side | Crosses | Crosses | **Stops at 0.40 m** | Crosses |

The condition is now exact: no part of the rotation tips the box. Its faces are then level or plumb, and no dimension can hide a change of height. There is no limit left to tune, and a lean of one rounding error takes the general path.

Eight tests cover it, in [`plates.rs`](../../crates/strate-core/tests/thin_solids/plates.rs). All but one fail on the first version.

- The plate above, for the outline, S2, `blocks_body` and the controller, each on its own.
- 2,016 plates: at the head and at the step, slopes of 0.2 % to 5 % both ways, thicknesses of 0.5 to 20 mm on both sides of the former limit, and a way that is wide enough or not, in all nine places. Of 16,128 checks, 4,104 failed before.
- Plates entirely over the head, under the step, and in the way.
- A canopy that rises across the threshold instead of along it. Each side of the doorway gets its own answer.
- 20,000 boxes of any proportions that lean by 0 to 0.3 about any horizontal axis. In eight directions, the outline has to end where an independent calculation in `f64` ends.

A gentle slope multiplies rounding. For this plate the tests allow 0.1 mm at the origin, 0.8 mm at 17 m of elevation and 5 mm at 120 m.

## Area polygons of boxes that lean

A correction that followed this slice. `ConvexPolygon::hull` could drop a whole corner of a slice, and with it most of its area.

Take a bar of 1.20 × 0.10 × 0.10 m that rises from 1.82 to 1.88 m, and the part of it between 0.35 and 1.80 m. It covers 0.060 m². After a quarter turn, the polygon covered 0.030 m².

**Cause.** The hull sorts its points by x, then by z. After a quarter turn, the points of a side share their x up to rounding, so rounding decides their order and the walk along that side goes back and forth. The corner at its far end then turns by 2 × 10⁻⁹, in the right direction. An allowance of 10⁻⁶ took it for a point in the middle of the side, in both halves of the hull. An outline uses no allowance, and kept the corner.

**Correction.** The allowance did two jobs. They are now separate.

- *Which points are corners* depends only on the side to which they turn.
- *Which corners are only rounding* depends on a distance. A corner goes when it lies within rounding of the side that remains without it. The distance is taken to the side and not to its line, so the end of a side stays. Rounding is bounded from the position and the size of the box, in steps of an `f32`: about 1 µm for a part of 2 m at the origin, 0.2 mm at 900 m. It is not compared with any dimension of a scene.

The points are sorted by place. `-0.0` and `0.0` are the same one, and `total_cmp` tells them apart: a point at `-0.0` in the middle of a side on an axis came before both of its ends, and a rectangle of 2.0 m² lost a corner and measured 1.5 m². Zeros are now made positive before the sort, for areas and outlines alike. No distance is involved.

The second job is needed. Without it, two corners that should be one leave an edge between them in any direction, S1 cuts the corner back along it, and reports a seam of 19 mm where four plates meet.

The least areas are the same: 1 mm² for the polygon of a box that leans, and 1 cm² for one that does not.

**A box that hardly leans is cut too.** `footprint_between` measured a box whole when it leaned by less than 1.4 mm per meter. It no longer does, for the reason given for [outlines](#plates-that-lean-a-little): over 10 m, 1.2 mm per meter moves the top by 12 mm, so a plan drawn at one height shows 5.8 m of that floor and not 10. No limit on the lean works for every length. The polygon now uses the same exact condition as the outline. `is_upright` only remains for drawing.

### What it changes

Areas are checked in [`slices.rs`](../../crates/strate-core/tests/slices.rs) against areas computed in `f64` without a hull. Seven of its eight tests fail before the correction. The eighth checks the reference itself.

- Bars with nine slopes, four thicknesses, 14 directions, four places up to 900 m away, at six heights and four depths. Each slice has to have the right area and four corners.
- 60,000 boxes of any proportions, leaning by 10⁻⁸ to 1.6 rad. Six million passed in a longer run.
- S1 accepts seams of 15 and 19 mm and reports 25 mm, between plates that lean by nothing, by rounding or by 2 mm per meter. Before, it reported 10.5 m² without a floor at a seam of 15 mm.
- S1 deducts the same area for a ramp in every direction.
- `contact_hold` holds the same halves of a flight in every direction.

Every capacity, support, contact, obstruction, storey, threshold, flight and headroom of both districts was listed before and after, at the four stages of P1 and in the scale layout. **Every difference is a correction. None reveals a defect of a district**, and no part gains or loses its anchor.

| Output | Where | Before | Now | Checked against |
|---|---|---|---|---|
| Parts that lose area in slices at sampled heights | Each stage of P1, scale layout | 103 to 112, 49 | 0, 0 | Outlines |
| Footprint of a whole part | Scale, `plate/residence/first/0/up` | 3.473 m² | 6.578 m² | Its extent |
| | Scale, `plate/residence/first/1/on` | 6.210 m² | 6.578 m² | Its extent |
| | Scale, `residence/balcony/bracket/0` | 0.021 m² | 0.261 m² | Its extent |
| | P1, `quay-works/bracket/0` | 1.040 m² | 1.225 m² | Outline |
| | P1, 20 other parts at each stage | | Up to 0.004 m² more, or the same up to rounding | Outlines |
| Support of `plate/quay/second-steps` | P1, every stage | Not held by `plate/quay/walk` | Low half held | Points of the solid in `f64` |
| Support of `edging/quay/first-steps/0/0/middle` | P1, every stage | Not held by `edging/quay/entrance/0/1/end` | Low half held | Points of the solid in `f64` |
| Hold of `plate/residence/first/0/up` | Scale, on `residence/0/core/west` | Low half | Both halves | Points of the solid in `f64` |
| | Scale, on `residence/0/slab/8` | Low half | Both halves | It bears on 34 % of the flight, and a fifth is enough |
| `measure` of the shaft `residence/second-stair` | Scale | 32.653 m² usable | 32.649 m² | Outline |

- **S1 reports the same results.** It measures interiors, and no interior of the districts met a damaged slice. The shaft above is measured by the listing only.
- **Storeys keep their areas.** Two accounts of the residence met one, under a flight that had already been counted.
- **`obstructions` reports the same parts**, although it met damaged polygons at every stage.
- The tables of the survey are identical. Its drawings lose points that stood in the middle of straight sides.
- The four half rails that are out of level by rounding, the only parts that `is_upright` accepted without being exactly upright, keep the same footprints and contacts.

Building the supports of the section takes 24 ms and its S1 check 8 ms, before and after.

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
| Area polygon of a box that leans, `ConvexPolygon::hull` | Area | **Corrected after this slice.** It [dropped corners](#area-polygons-of-boxes-that-lean) aligned within rounding. `contact_hold`, `reached_halves`, `obstructions` and the accounts of storeys all met such polygons |
| `footprint_between` | Area | **Corrected after this slice.** It cuts every box that leans, as the outline does |
| District layout: chamfers, shares of a storey | Area | Depends on the area on purpose |
| `room` in the traces of the sandbox | Diagnostic | **Limitation.** The distance written to `trace.csv` ignores a post under 1 cm². No such part exists today |
| Masses, focus and comparison in the sandbox | Rendering | Depends on the area on purpose, and outside this slice |

## The districts

Neither layout contains a part with a footprint under 10 cm², at any stage of the foundry. The defect was waiting for finer geometry, and the correction reveals no fault in what exists.

A complete listing of both districts was compared before and after: every part with its identifier, shape and supports, the width and free height of every threshold at three heights, every entrance, shaft, misfit, overhang and headroom, and 11,008 series of pushes from the middle of every floor.

- All listed facts are identical. So are the drawings and tables of the survey.
- The correction for [plates that lean](#plates-that-lean-a-little) came after this listing. It cuts four half rails of the scale layout that are out of level by a rounding error, and moves their outlines by 4 µm at most. Every other part is treated as before.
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
| Sliding along dense shelves | 3,496 | 2,498 | 21.7 | 13.71 → 0 |
| The same, of 1 mm and leaning by 4 mm | 6,759 | 6,503 | 23.7 | 31.49 |
| Scale layout, lower street to belvedere and back | 519 | 513 | 19.8 | 0.67 |

Only the walk among 5 mm posts takes longer: it now collides with them, where it went through. An upright solid no longer allocates. Posts authored as vertical beams, such as those of the rails, still do. The query is as local as before.

The correction for [plates that lean](#plates-that-lean-a-little) left every other row within 2 % of the version before it. The shelves that lean took 2,774 ns there without allocating, because they were not cut. They now cost about what they do on `main`. The two rows of shelves in contact come from a later series of five runs.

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
- The limitations of the [audit](#who-uses-a-footprint). `obstructions` has to be settled before edits of the block.

## Reproduce

```sh
cargo test -p strate-core --test thin_solids -- --nocapture --test-threads 1   # matrix, widths and traces
cargo test -p strate-core --test slices                                        # areas of slices, S1 and supports
cargo run --release -p district-demo --example walk_cost                       # walking and doorways
cargo run --release -p district-demo --example contract_cost                   # offline checks
cargo run --release -p district-demo --example survey -- <directory>           # drawings and tables of the section
```

| Check | Result |
|---|---|
| `cargo test --workspace` | 467 tests pass: 145 in the core, 52 in the district, 270 in the headless application |
| `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | Clean |

The next slice is [P1.7A](plan-v5.md#street-relief).
