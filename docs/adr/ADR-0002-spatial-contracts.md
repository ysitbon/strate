# ADR-0002 — Building envelopes and usable space

**Status** — Proposed after the P1 walkthrough. S1, S2, S3 and S6 are implemented in [`strate-core::contract`](../../crates/strate-core/src/contract/mod.rs) and checked on the [P1.6 section](../demo/p1-6-results.md). S4 and S5 precede the first transformation in P1.7B. P1.6.3 corrected S2 and movement for [thin solids](#thin-solids-at-a-doorway). Applies to buildings intended for entry. Extends A02, A03, A06, A09 and A10 of [ADR-0001](ADR-0001-STRATE.md). The [district plan](../demo/plan-v5.md) supplies example dimensions and milestones.

## Decision

A building that can eventually be entered must reserve usable space before its exterior is accepted. A distant representation may omit geometry. Its footprint, elevations, public connections and stable IDs must still agree with the detailed model. Camera position never decides whether a room fits.

Use the same world coordinates and metric scale across thresholds. A roof can serve as the street of another building. Several buildings can share a stair, a wall or a structural core. Represent shared features with stable references and a single owner so a rebuild cannot duplicate or move them.

## Two ways to design a building

```mermaid
flowchart TD
    Use["Requested use and capacity"] --> Fit["Fit floors, cores and openings"]
    Site["Existing parcel and neighbors"] --> Fit
    Fit --> Check{"Fits and connects?"}
    Check -->|No| Revise["Revise capacity or geometry"]
    Revise --> Fit
    Check -->|Yes| Plan["Accepted spatial plan"]
    Plan --> Shell["Distant shell"]
    Plan --> Interior["Detailed interior"]
    Plan --> Routes["Portals and circulation"]
```

For new construction, start with the use and estimate the required envelope. For infill, subtract existing solids, access corridors and protected voids first, then choose a use that fits. Bound retries. If no proposal fits, preserve the previous revision or leave the space open. Never shrink the walker to make a plan pass.

## Ownership and minimum information

| Owner | Information | First useful check |
|---|---|---|
| World or demo | Uses, target capacity, local dimensions, eras, allowed changes | Can this parcel support the requested use? |
| Reusable Rust logic | Footprints, floor elevations, clear volumes, protected voids, contacts, openings and their IDs | Does the proposed arrangement fit and connect? |
| Host and renderer | Residency, detail level, meshes, visual cutaways | Do thresholds stay fixed across rebuilds and camera changes? |

Start with the three existing packages. Implement only the data the current fixture needs. A world may distinguish habitable space, circulation, services, structural solids and voids. A tower must not become a permanent solid prop just because its rooms are unloaded. Until interiors are ready, mark unavailable access explicitly. Keep at least one real entrance for every building designated visitable in a playable slice.

## Worked example — why area alone fails

A 30 × 24 m floor has 720 m² gross. A candidate program allocates 480 m² to eight units, 85 to circulation, 40 to stairs, 25 to lifts, 20 to services and 70 to walls and structure. The sum balances. It still fails if a stair ends under an uncut slab, a shaft crosses a room or a unit has no route to the corridor.

Count each region once per level using a documented boundary convention. Subtract openings, shafts and walls from usable area. Measure the actual clipped polygon after a setback or cut. A bounding rectangle can include space that belongs to a street. Derive clear height from finished floor to the lowest intrusion, including beams. These are game geometry checks, not building certification.

## Acceptance checks

| ID | Check | Negative fixture |
|---|---|---|
| S1 | Interior volumes fit inside the shell and have the required clear height. Reserved uses do not overlap except at declared interfaces. | A room spans a missing corner of an L-shaped floor. |
| S2 | Each usable entrance, landing and bridge aligns with a connected surface and a traversable opening. Windows align with an intended interior bay. | A door opens into a column or a window crosses a slab. |
| S3 | Vertical circulation has enough rise, run, landings, openings and headroom. Shafts continue through served levels. | A stair fits in plan but the next slab blocks the last steps. |
| S4 | Every retained structural part reaches an anchor. A merger has a supported shared floor and an actual opening connecting both sides. | A removed wall ID is replaced by solid fragments or the declared shared slab sits on an unrelated building. |
| S5 | A change validates the final solids against affected routes, including cut fragments and previously existing solids beside newly opened routes. | Add a column in a lane and cut off its top in the same edit. The remaining column still blocks the lane. |
| S6 | Regenerating a shell, entering a room or switching detail preserves world-space connections, access and IDs within the declared tolerances. | Loading a stair moves its upper threshold or reopens a closed gate. |

### How the checks decide

- **Validation is exact.** A pass or a failure comes from clipped shapes, or from bounds that prove the answer within a stated precision, never from sample points, because anything thinner than a grid slips through. The joint tolerance decides whether there is a fault. It does not change the areas and heights that are reported. It applies to contact, and never decides whether a solid exists.
- **A protected volume names its occupants.** A shaft or a void lists the walkways and parts that belong in it. Everything else that crosses it is a fault, whatever its role, and even if it can be walked on. A void may cover a walkway along its foot.
- **S6 applies to a world that nobody meant to change.** It compares what each threshold joins and which passage closes it, not only its shape. Additions pass. An edit that means to change a connection expects exactly that report.

Use the controller on real passages as well as graph checks. A reserved future room only promises fit. Report it separately from rooms already reachable on foot.

### Thin solids at a doorway

A shape can be too small for a polygon operation and still block a body. Keep five decisions separate.

| Question | Who decides | Example |
|---|---|---|
| Does the solid intersect the height interval? | Geometry | A thin plate still exists across a tier boundary. |
| How accurate is the result? | Numerical method | What reaches past a cut by 0.1 mm or less only touches it. |
| Do two built surfaces count as touching? | Construction contract | S1 accepts a 15 mm seam and reports a 25 mm gap under the 20 mm joint tolerance. |
| Is this body clear of what surrounds it? | Clearance and movement rules | A post divides a doorway. The controller accepts an overlap under 2 mm. |
| May this body pass through something solid? | An explicit rule of the world | None exists yet. Every solid blocks, trim included. |

**Resolved in P1.6.3.** Until then, S2 and the [walking controller](../../crates/strate-core/src/walk.rs) both read a missing footprint as free space, so they agreed and were both wrong. The [results](../demo/p1-6-3-results.md) keep the reproduction.

- **Ask for an outline to know what is in the way, and for a polygon to measure an area.** An [`Outline`](../../crates/strate-core/src/outline.rs) has no least size. `outline_between` returns nothing only when no part of the solid lies between the two elevations. A `ConvexPolygon` still refuses a shape without an area, and its absence proves nothing.
- **Skip a cut only when it cannot matter.** A box keeps its whole outline at every height when it turns about the vertical and nothing else. Do not compare its lean with a limit: over the length of a thin plate, heights change by more than its thickness, and decide which part of it is in the way.
- **An area follows the same rule.** A polygon is cut whenever its box leans, and a corner is dropped only when its distance to the side left without it is within rounding. How little a corner turns proves nothing: the far end of a side aligned with an axis turns by next to nothing. The [correction](../demo/p1-6-3-results.md#area-polygons-of-boxes-that-lean) lists what this changed for S1 and for supports.
- **Cuts follow the same rule.** Clipping an outline drops what only touches the line, and never looks at the area that is left. A thick crate may reach into a doorway by a corner of a few square millimeters, and that corner splits it.
- **A clear width has no construction tolerance.** S2 reports what remains between solids within 0.34 m of the line of the portal. A lining of 5 mm on a jamb takes 5 mm. An entrance is refused when it lacks more than 1 mm, which is rounding.
- **A width is not a route.** It describes one doorway. A screen behind it can still close the way, and a body may wind between solids that overlap in projection. Connectivity comes from the map, and passage from the controller.

**Contact.** A body of radius 0.35 m fits an opening of 0.70 m. The controller stops correcting when less than 2 mm of overlap remains, so it may also pass an opening narrower by up to that much. S2 reports the exact width, and it is the stricter of the two.

**Precision.** Positions are `f32`. Within 100 m of the origin, widths are within 0.1 mm of the calculation. At 900 m the tests allow 0.5 mm. Where a height cuts a face that is almost level, the error of the height is divided by the slope: about 1 mm at 17 m of elevation for a slope of 0.5 %. Solids down to 1 mm are covered by tests in both places.

**Worked example.** Put a solid 5 × 5 mm post at the center of a 1.20 m opening from floor to lintel. Its plan area is 25 mm². The clear width on either side is (1.20 − 0.005) / 2 = 0.5975 m. A body of radius 0.35 m needs at least 0.70 m. Even if both systems silently drop the post and agree, both are wrong. Test each against this calculation, never against the other.

## Transformations and cost

Stage an edit against the affected floors, routes and support contacts. Revalidate outgoing dependencies, including neighboring owners. Commit structure, access and collision consistently. A rejected edit leaves all three, the revision and the event history unchanged. If an occupied surface disappears, apply the world's relocation or rejection rule before publication.

In P1, review `apply` and `check_merger` in [building.rs](../../crates/strate-core/src/building.rs). Filtering blockers to IDs from `Change::Add` misses new fragment IDs. Checking that a wall ID disappeared and a slab has the right role cannot prove an opening or a shared floor. Exercise S4 and S5 before reusing these checks in a generator.

Keep the full local rebuild as a reference. Compare incremental and full results after the same operations, including reversed processing order. Optimize the measured cost of stage changes separately from walking. Defer room furnishing, exhaustive interiors, population, save formats and a general-purpose constraint solver.
