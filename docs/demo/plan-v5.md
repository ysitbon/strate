# STRATE district study — V5

**After the [P1.6 playtest](p1-6-results.md#manual-playtest)** — The 17 m climb works at human scale. The player still loses the route on stairs and sees two mostly level streets. Keep both layouts for comparisons. First stabilize the view and check collisions. Then build one loop where the street itself climbs, bends, disappears into buildings and comes back into view from above.

[ADR-0001](../adr/ADR-0001-STRATE.md) governs engine design. [ADR-0002](../adr/ADR-0002-spatial-contracts.md) defines spatial checks S1–S6. [ADR-0003](../adr/ADR-0003-player-visibility.md) defines player visibility V1–V7. [V4](plan-v4.md) remains the reference for the existing district, controls and route tests. V5 supersedes its proposed sequence after P1. The [P1 report](p1-results.md) and its images are historical measurements. The HTML tour illustrates the original design.

## Delivery order

After street relief, start with the [V6 camera study](plan-v6.md#p17a1-camera-before-building-history) before building history. The sequence below records the earlier plan.

| Slice | Playable result | Evidence for review |
|---|---|---|
| P1.5 | Walk P1 without losing the floor, the next turn, or the shape of the room | First-frame regression, before/after motion clips, timing comparison |
| P1.6 | Enter one building, climb inside and exit onto an upper street at human scale | Measured floor plan, section, route and camera comparison |
| [P1.6.1](#render-stability) | Identify where and why the picture flickers | Replayable pose or walk, heat maps and controlled comparisons |
| [P1.6.2](#camera-and-visibility) | Read the flight, landing and exit without losing the surrounding city | Matched clips, missed blockers and unnecessary cuts |
| [P1.6.2b](#player-camera-orbit) | Look at the figure from any side without losing what P1.6.2 shows | Full turns at rest and in motion, in both layouts, that end with the view they began with |
| [P1.6.2c](#adaptive-camera-zoom) | Go from the plan of the city to the height of a person in one movement | Matched views from 6 to 40 m, share of the figure in sight, zooms at rest and on foot in both layouts |
| [P1.6.3](#thin-solids) | Trust the space available at a doorway | Measured clear width and real controller attempts on the same fixtures |
| [P1.7A](#street-relief) | Climb through a winding street and return along another route | Route profile, crossing section and unaided walk |
| [P1.7B](#building-history) | Recognize the original street after additions, mergers and demolition | Matched views, support paths, rejected edits and replay checks |
| [P1.7C](#ways-up) | Take a shortcut and still get home when a lift stops | Physical traversal, access states and a walkable detour |
| [P1.7D](#camera-and-rendering-stability) | Walk and look around the finished loop without flicker at rest or walls cut inconsistently | F12 reports that replay each defect, before/after captures, a regression test for each defect reproduced |
| P1.8 | Navigate a second district with loops at several heights | Controller traces, closures, first-time player walkthrough |
| P2 | Generate varied routes and histories with the same checks | Reproducible seeds, distinct topology and honest fallback counts |

P1.5 and P1.6 are the baselines. P1.6.1 is [delivered](p1-6-1-results.md): the project owner tested it by hand and no longer saw the flicker they had reported. P1.6.2 is [accepted](p1-6-2-results.md) for its picture. P1.6.2b is [accepted](p1-6-2b-results.md) for its picture and its feel. P1.6.2c is [visually accepted with known limitations](p1-6-2c-results.md). Two issues older than the zoom [remain open](p1-6-2c-results.md#open-issues) and wait for P1.7D. P1.6.3 is [implemented](p1-6-3-results.md): a doorway is measured with everything that stands in it, and a body stops at it. P1.7A is [implemented](p1-7a-results.md) as a third layout, `--layout relief`, and waits for a playtest by hand. [P1.7A.1](plan-v6.md#p17a1-camera-before-building-history) comes next, before P1.7B. Deliver each subsequent slice in a separate runnable PR. Keep P1 as the default, and `--layout scale` and `--layout relief` reproducible. Preserve the reference tests, controls and scripted comparisons. Keep the study in plain gray so geometry and circulation carry the design. District examples and dimensions belong to the demo. They impose no names, floor grid or size limits on the engine.

## P1.5 — See where the next step lands

**Accepted.** The project owner reviewed it by hand and accepted it for this iteration. The hybrid view is the reference implementation. Its known limitations stay listed in the [results](p1-5-results.md).

The P1 study used a 45° azimuth, 40° pitch, 28° vertical field of view and 30.7 m distance. Keep the 1.80 m walker and its 0.35 m movement radius.

1. **Restore the floor.** Commit V1 and its regression test independently. Walk and jump from a lower route to a deck that was just occluding the camera. Include normal transitions across stairs and landings. Verify the very first frame after the surface change.
2. **Reveal the route.** Implement V2. Make the next reachable landing, doorway and turn readable. Test both directions under the bridge, the gallery exit, the nave and the closed upper stair. A closed gate must stay legible. Never reveal a shortcut through a wall.
3. **Dissolve locally.** Compare legacy hiding with V3 at the same camera pose. Show the mask, depth rejection and protected surface in diagnostics. Smooth the contour in space and time. Keep distant city silhouettes and supporting edges outside the opening.
4. **Review in motion.** Use V4. Record a stop, a reversal and a transition beneath two structures. Compare the same input trace with the effect off, legacy and new. Preserve F4 as an off switch. Document the comparison control and repeat the P1 measurements.

5. **Show the space.** The first review found the local dissolve insufficient: a room seen through a hole is not understood. V5 describes the rooms and what each part carries. V6 removes roofs and foreground masses, and cuts the walls on the camera side. The dissolve only handles what remains.

The nave is the main acceptance view. Its floor, its four supports, its rear walls, and both ways out must be readable, without any rule written for the nave.

| Reference frame | What the next build must show |
|---|---|
| [Second crossing](captures/second-crossing.jpg) | The route beyond the orange figure stays readable under the foreground deck. |
| [Gallery](captures/gallery.jpg) | The side opening and next steps remain visible while entering and leaving. |
| [Closed stairs](captures/closed-stairs.jpg) | The gate stays solid and visible. The side entrance can be discovered without F5. |
| [Under the foundry](captures/under-the-foundry.jpg) | Keep enough of the beams and shadow to understand the mass overhead. |

Accept only after checking real motion. A visible center pixel, a passing ray test or a single still cannot show whether a floor flashed or the next turn disappeared. Record remaining failures by route, camera mode and surface ID. Do not lower foreground buildings to solve occlusion.

## P1.6 — Prove scale with one inhabited section

**Merged and played by hand.** See the [results](p1-6-results.md). Launch it with `cargo run --release -- --layout scale`.

### Diagnose the existing proportions

The P1 plaza and the high route are separated by 12 m. The low lane adds 2 m below the plaza. The resulting 14 m playable range is much smaller than the apparent skyline. [The massing code](../../demos/district/src/massing.rs) also keeps south and east roofs low for the camera. Preserve that historical layout for comparison only.

For example, the small southern lodge has a 4.4 × 3.4 m footprint. Its upper addition spans about 3.26 × 2.45 m and just 2.2 m vertically before finishes. It might serve as storage. A facade band alone cannot make it a habitable floor. A kiosk can remain small if the use fits.

### Build a full-scale test bay

Author one section of the future block first. Include a kiosk, an entrance beside a residential core, a switchback stair, a through-room, a courtyard and an upper exit. Walk from the street into the building, look back through a real opening and leave by another facade. Keep coordinates, body size and continuous camera tracking across thresholds.

Use the following trial dimensions for this demo. Adjust them from measured playtests and the intended use. Keep the engine independent of these values.

| Element | Starting dimensions or check |
|---|---|
| Human cues | 1.80 m figure, a 1.0 × 2.2 m clear room door and a 1.0 m parapet for comparison |
| Public through-route | Retain at least 2.2 m clear width and 2.6 m headroom in the reference study. A private room door has a separate clearance profile. |
| Residential floor | 3.4 m floor to floor. Show slab depth and the minimum clear height under services. |
| Workshop or hall | Try 5–8 m floor to floor with an identifiable service entrance and a structure spanning the room. |
| Stair example | Rise 3.4 m in 20 risers of 0.17 m. Two flights of 10 risers, each with nine 0.30 m treads to its landing. Reserve 2.7 m run per flight plus landings, turns and the opening overhead. |
| Contrasting envelopes | Test a 3 × 4 m kiosk, an 8 × 15 m narrow house, a 30 × 24 m residential plate and a 60 × 100 m industrial hall. |

Validate S1–S3 and S6 on the test bay. Supply a dimensioned plan and section with gross, usable and reserved area, floor elevations, clearances and any unassigned space. Detail one representative room and route in gray geometry. Reserve credible volumes for later interiors. Count visitable buildings, reserved interiors and inaccessible structural volumes separately.

### Separate lens choice from physical scale

Compare identical views at 30.7, 40 and 50 m with pitch and field of view fixed. An upright 1.80 m segment centered on the target should span roughly 9%, 6.9% and 5.5% of the viewport height. Measure projected feet and head in each capture. Then vary one parameter at a time if necessary. Test both 16:9 and 16:10. Choose the closest view that lets the player recognize the next decision and judge a doorway. Recheck V1–V6 with the chosen framing. Declare a space for each new room.

## Render stability

**Delivered.** The project owner tested the [result](p1-6-1-results.md) by hand, and the reported flicker was no longer visible. Rare flicker at specific places was reported again during the P1.6.2c playtest. Whether it has the same cause is not known. [P1.7D](#camera-and-rendering-stability) takes it up.

**P1.6.1** investigates the [reported flicker](p1-6-results.md#manual-playtest). Start from the existing [stability probe](../../apps/sandbox/src/still.rs) and [P1.5 measurements](p1-5-results.md#flicker-at-rest).

```sh
cargo run --release -- --size 1600x900 --still target/still-p1
cargo run --release -- --layout scale --size 1600x900 --still target/still-scale
```

These commands visit preset views. Extend the probe to save and replay an arbitrary player pose, including footing, heading, camera, layout, stage, access state, masking and viewport. Retain the approach trace if the change depends on motion. Compare standing still after settling, a slow approach, a stop and a reversal. Include overlapping floors, flush trim, crossing beams and cut faces.

Use the [diagnostic protocol](../adr/ADR-0003-player-visibility.md#isolating-flicker). For each reproduced patch, record the affected region, candidate part IDs, a heat map and a matched before/after sequence. Preserve the existing views and measure frame cost. A fix should remove the recurring patch without moving the physical world or creating shimmer on approach. If the report cannot be reproduced, publish the replay tools and tested conditions, keep the report open and label the result diagnostic only.

## Camera and visibility

**Accepted.** The project owner accepted the picture. The [results](p1-6-2-results.md) show one storey at a time, after a first proposal that was played and rejected. The questions to an unaided player below are still open.

**P1.6.2** revisits the hybrid view with the scene, lens and input held constant. Use the [visibility review](../adr/ADR-0003-player-visibility.md#reading-a-stair-in-motion) on the residence switchback, the works, the upper door and the P1 crossing.

- Compare the current hybrid view with a version that keeps the same cuts but disables only the local dissolve, then with the proposed behavior. Keep F4 and F9 as controls. Measure what the halo actually reveals before retaining, narrowing or removing it.
- Show a foreground obstruction that should fully disappear and a nearby mass that should stay. Keep the rear wall solid and the active floor visible on the first frame. Preserve the skyline, the view down and the supports that help the player judge height.
- Record ascent, descent, a pause and a reversal at 30, 60 and 120 Hz. Watch both sides of the transition. Ask a player with overlays off to identify the next landing, the way back and the detour when the upper door is closed. Record any hesitation and compare timings with the baseline.

## Player camera orbit

**Accepted.** The project owner played it and accepted it. The [results](p1-6-2b-results.md) hold the checks.

**P1.6.2b** lets the player turn the camera around the figure, and changes nothing else about it: same pivot, pitch, lens and distances. The first view is the accepted one.

- Turn freely with the mouse, by 45° with two keys, and return to the original side with a third. Movement follows the screen at every instant of a turn. Turning alone moves nothing in the world.
- Judge what gives way from the side one looks from. Keep the [rules of P1.6.2](../adr/ADR-0003-player-visibility.md#any-side): one height for the walls between rooms, whole walls behind a flight, nothing in the air, nothing that moves at rest.
- Compare the start and the end of a full turn, both ways, at several speeds. Look at the wall between two flights from both sides.

The orbit stays in the sandbox. It adds no zoom, no pitch, and no rule to the district.

## Adaptive camera zoom

**Visually accepted, with known limitations.** The project owner played it and accepted the zoom and the overall camera experience for this prototype iteration. The [results](p1-6-2c-results.md) hold the comparisons, the checks and the [two issues that remain open](p1-6-2c-results.md#open-issues).

**P1.6.2c** lets the wheel bring the camera closer to the figure or away from it, and ties its pitch to its distance. Far away, the city reads like a model. Up close, it surrounds the figure.

- Go through the framing of each layout without changing it: 30.7 m and 40° in P1, 40 m and 40° in the scale layout. A middle click returns there. The other framings each keep their own.
- Move distance, pitch and the place of the figure on screen together, at the pace of the hand, while walking and turning.
- Judge what gives way from the distance too. From the framing outward, keep what P1.6.2b shows. Closer, let walls, storeys and ceilings stand again one after the other, and remove what still hides the figure. Use [three states](../adr/ADR-0003-player-visibility.md#up-close) and no moving height.
- Measure how much of the figure is really in sight, apart from its silhouette.

The zoom stays in the sandbox. It adds no manual pitch, no panning, no zoom that follows the speed of the walk, and no rule to the district.

## Thin solids

**Implemented.** See the [results](p1-6-3-results.md).

**P1.6.3** checks agreement between S2 and movement. Use the [thin-post example](../adr/ADR-0002-spatial-contracts.md#thin-solids-at-a-doorway) to reproduce the width error and independently test collision. Audit users of the footprint operation for the same failure. Record which decisions require an area, a contact or a blocking solid.

Compare upright and inclined posts, a clear opening and an obstacle outside the body's height range. Report the measured gap and controller trace in both directions. Preserve the S1 seam and S6 thin-plate regressions. Time the walking path separately from offline checks.

## Street relief

**P1.7A** builds one continuous loop around the test bay before expanding its footprint. Take the spatial cues from the [playtest](p1-6-results.md#manual-playtest). Let the slope of the ground, property boundaries and old infrastructure explain why a street turns or changes grade. Combine narrow bends and short flights with a terraced court and a view into a much deeper space. Vary setbacks, spans and cover gradually across heights. Avoid a uniform stack of horizontal districts.

### Example walk

Follow a drainage lane downhill beneath a viaduct. Turn through a covered passage, climb two short flights separated by a bend into a court and enter the same building higher up its facade. Cross a roof over the lane seen earlier. A service stair returns to the start. The crossing has no portal between the two paths.

```mermaid
flowchart TD
    Start["Street bend"] <--> Lane["Lower lane"]
    Lane <--> Passage["Covered passage"]
    Passage <--> Court["Terraced court"]
    Court <--> Roof["Roof crossing"]
    Roof <--> Stair["Service stair"]
    Stair <--> Start
    Passage <--> Stair
```

The example shows connections. The service stair has an intermediate landing at the passage. Show actual grades, landings, headroom and the unconnected crossing in a longitudinal profile and a section. Keep all routes continuous on foot. Verify S1–S3 and S6. Walk the loop both ways, close the shortcut and ask a first-time player to find the return and point out the lower lane from above. Record where a landmark disappears and becomes recognizable again. Keep edits to existing structures for P1.7B.

**Implemented, playtest pending.** The [result](p1-7a-results.md) follows this graph. The walk is 159 m long between −7.20 and +3.60 m, and the crossing passes more than 7 m over the lane without a portal. S1, S2, S3 and S6 hold, and both directions, every link and the closed shortcut were walked by the controller. Whether a first-time player finds the return and recognizes the lane from above is not known yet.

## Building history

**After P1.7A, follow [Plan V6](plan-v6.md#delivery-order).** It first tests the [proposed camera](../adr/ADR-0004-player-camera.md), then splits building history into four playable slices and identifies the access, camera, district and procedural checks retained from the sections below. V5 remains the reference through P1.7A.

**P1.7B** starts with the viaduct. Implement and test S4 and S5 before transforming the block. Turn one reserved room in a neighboring building into a reachable interior without moving its shell or existing thresholds. Verify the old connections and access states after rebuilding.

Retain the foundry's four stages as a comparison. Give the new block several independent histories. Start from retained infrastructure and protected access, then let later uses occupy real residual space. Avoid applying one roof recipe and one floor rhythm to every building.

| Intervention | Relationship to preserve | Evidence from the walking camera |
|---|---|---|
| Build a rail viaduct and a workshop | Piers, spans, workshop bays and clear service lane | See the same pier from the lane and upper hall. |
| Convert the viaduct to a public street | Keep the old track alignment and access to workshop stairs | The stair enters an old bay and exits through a former loading door. |
| Join two buildings above the lane | Share a real floor and open both sides while preserving the lane | Cross indoors, then walk under the same occupied span. |
| Remove one bay and reuse the exposed core | Keep an anchored remnant, a light well and a second way out | Recognize a former exterior wall inside the new passage. |
| Build homes on part of the old roof | Reuse the core, reserve services and leave a public terrace | Walk from the old street to the inhabited roof without a scene change. |

Tie irregularity to plot lines, existing supports, demolition cuts and access. Mix intact masses with altered ones. Combine narrow accretions, large unbroken walls, offset bridges and open courts. Blend bay spacing, cover and setback gradually with height, exposure and neighborhood. A single core can cross several architectural layers.

Include the blocked cut fragment, false wall opening, unrelated slab and unsupported cycle cases. Compare edits against a full rebuild. Retain the same camera and seed across eras. In plain gray without the era overlay, another player should be able to identify the original street, the merged volume and the missing bay.

## Ways up

**P1.7C** adds alternative access to the same loop. Start with a working passenger or freight lift and a maintenance ladder. Other candidates include mechanical platforms, spiral or emergency stairs, rooftop links, service galleries and one-way shortcuts. Place them where the building's use explains them.

Keep endpoints, permission, direction, required capability and current availability explicit. Today's portals are bidirectional. Add direction and test it across rebuilds before claiming one-way travel. Keep presentation separate from route decisions. Count a link only after the player can use it end to end.

| Situation | Evidence |
|---|---|
| Lift operating | Board, ride and leave at both stops. Verify continuous footing and no step into an empty shaft. |
| Lift unavailable | Reject boarding, recompute the route and walk home by the ordinary stairs. Test loss of service with a passenger aboard and document the safe exit. |
| Ladder optional | Climb and dismount in both directions. A traveler without climbing capability can still finish the loop. |
| Shortcut closed | Show the closure from both approaches. Reopen it and verify that the shorter path returns. |

## Camera and rendering stability

**P1.7D — Camera & Rendering Stability** follows P1.7C and precedes any further expansion of the district. It takes up the [two issues left open](p1-6-2c-results.md#open-issues) by the P1.6.2c playtest: walls cut inconsistently from certain angles, and rare flicker at specific places, even at rest. Their causes are not confirmed. Waiting until then lets the work cover the slopes, altered buildings and lifts of P1.7A to P1.7C.

- **Reproduce first.** Collect an [F12 report](../../README.md#report-a-defect) for each outstanding defect and replay it. Record the place, side, distance and build.
- **Investigate instability at rest.** Use the [diagnostic protocol](../adr/ADR-0003-player-visibility.md#isolating-flicker) on the reported poses, beyond the preset places that `--still` visits.
- **Make architectural cutaways consistent.** Compare the same walls from neighboring sides and distances, and explain each difference with the Reasons view before changing a rule. Write no rule for one place.
- **Test visibility on the new geometry** of P1.7A, P1.7B and P1.7C: slopes and bends, each building era, lifts and ladders.
- **Give `north-house` its walls back.** P1.7A moved them by 3.2 m to clear the camera of the lane. The [regression scenario](p1-7a-results.md#the-house-that-moved-for-the-camera) has to pass with the former house. [V6](plan-v6.md#p17d-camera-and-rendering) replays both versions of the house side by side.
- **Keep the accepted controls.** Preserve orbit and zoom. Follow the [V6 camera review](plan-v6.md#p17a1-camera-before-building-history) for the visibility policy.
- **Leave a regression test** for every defect reproduced, which fails before its fix.

**Architecture does not know where the camera is.** The player turns the view and changes its distance, so no side is privileged. From P1.7B on, a building, placed by hand or generated, takes its shape from its site, its structure, its use and its history. A view that fails is a defect of the camera or of its rules, and is recorded here.

A defect that cannot be reproduced stays open, with the conditions that were tried.

## P1.8 — A vertical maze with a readable return

Start once P1.7D is delivered. Expand from the P1.7 loop in playable increments. Frame inhabited heights above and below the player through gaps between buildings. At street level, show where the routes continue beyond the block. Record what the player can recognize from the normal camera. These are exploratory targets for one dense district. They are separate from engine limits and from the size of the full city.

| Measure | Trial range | How to count |
|---|---|---|
| Plan extent | 180–250 m per side | Occupied district footprint, excluding background silhouettes |
| Walkable relief | 60–100 m | Highest minus lowest reachable footing in one connected component |
| Circulation | 8–12 major elevations | Count places with route choices, excluding stair treads and incidental landings |
| Skyline / drop | 150–300 m above / 150–400 m below the reference street | Report visible scale separately from walkable relief |
| Exploration | 5–10 minutes | Time a first visit with choices and detours. Report direct traversal separately. |

Grow first to a connected intermediate loop. Do not fill the whole footprint until the smaller loop works. Check far clipping, fog and depth precision as the views expand. Preserve distant landmarks through openings. Show the drop from the player camera.

### Example route network

The arrows show bidirectional connections. Collapse each link into one edge for this sketch. Give every large elevation change a real route with measured rise, run, landings and clearances.

```mermaid
flowchart TD
    Street["Street 0 m"] <--> Works["Workshop +6 m"]
    Sump["Pumps -12 m"] <--> Street
    Street <--> Arcade["Arcade +12 m"]
    Sump <--> Works
    Works <--> Court["Court +18 m"]
    Arcade <--> Court
    Sump <--> Lift["Lift lobby +24 m"]
    Court <--> Lift
    Court <--> Roof["Old roof +36 m"]
    Roof <--> Market["Market +48 m"]
    Lift <--> Market
    Arcade <--> Market
```

In this sketch only the pump-to-lobby edge requires a lift. Remove it and the entire 60 m range must remain reachable on foot. The market-to-arcade return can wrap around a reused core and pass above the original street. At a 0.17 m rise per step, 36 m needs about 212 risers. Budget the actual distance or redistribute the ascent across the block.

- With the lift available, preserve three internally vertex-disjoint routes between the low street and market. Test each family alone. Add at least two links that allow switching families without returning to the start.
- Include two overpasses with no vertical portal, an interior shortcut, a rooftop street, one optional dead end and a quiet landmark view. Some routes should share buildings while remaining spatially distinct.
- Keep a complete walking route. Lifts, ladders or one-way shortcuts may add options. Filter by capability and availability before claiming connectivity. Never count a diagnostic jump.
- Walk both directions without route overlays. Close a key ascent and find a detour. Ask the player to point out the street they crossed earlier from above and return by a different path. Record where they got lost and which landmark helped them recover.

## Review and next phases

For each slice record the commit, build, machine, camera settings, inputs, before/after captures, tests, timings, unresolved defects and a short player observation. Run the existing [workspace checks](../../README.md#test). Compare with the [P1 report](p1-results.md) under matched conditions. Investigate the reported 46 ms stage-change peak separately from ordinary movement. Check affected support subgraphs against the full reference before increasing edit volume.

**P2 entry decision.** Review scale, occlusion in motion, physical traversal, recognizable history and performance together. Keep the reference and the authored second layout. Start procedural variants after the player review has accepted the spatial results. Do not treat a reference fallback as successful generation.

- **P2** — Apply the V4 seed, topology and repeatability tests to V5 constraints. Compare seeds 0–99 for graph structure, height profiles, recurring facades and intervention histories. Keep reduced failures.
- **P3** — Stream neighboring sectors in both load orders. Check border ownership, access, cross-sector buildings, occlusion and ID continuity.
- **P4** — Expand reserved interiors on demand. Check floor plans against committed shells and entrances. Track remaining unreachable buildings until the whole city is visitable.
- **P5** — Populate valid homes and workplaces. Simulate travel over the same access graph and account for closures. Choose simulation detail independently from rendering.
