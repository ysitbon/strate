# STRATE district study — V6

**Scope.** [V5](plan-v5.md#delivery-order) governs the studies through [P1.7A](plan-v5.md#street-relief). V6 starts with a camera study immediately after P1.7A. It splits building history into four playable studies and carries forward the later V5 checks linked below. The [relief proposal in PR #15](https://github.com/ysitbon/strate/pull/15) is the comparison for this plan. This document grants no implementation or visual acceptance.

Read the [architectural direction](architectural-direction.md) for what the player should recognize and the [architectural grammar](architectural-grammar.md) for how to build it. Apply [ADR-0001](../adr/ADR-0001-STRATE.md), [ADR-0002](../adr/ADR-0002-spatial-contracts.md) and [ADR-0003](../adr/ADR-0003-player-visibility.md). Design choices and trial dimensions belong to the demo.

## Delivery order

Keep P1 as the default. Preserve the scale study and, once integrated, the accepted relief baseline. Provide a reproducible way to compare each new study with its predecessor. Use a separate runnable PR for each slice. Keep the camera, controls and measurements comparable.

| Slice | Player question | Evidence |
|---|---|---|
| [P1.7A.1](#p17a1-camera-before-building-history) | Which treatment reveals a blocked route while keeping the city readable? | Matched A, B and hybrid walks, storey sections and owner review |
| [P1.7B.1](#p17b1-distinct-forms) | Can I distinguish neighboring buildings from another side? | Silhouettes, normal views and a walk between their entrances |
| [P1.7B.2](#p17b2-monumental-space) | Can I recognize a lower street from inside a much larger structure? | A measured section and a walk below, across and beside the same void |
| [P1.7B.3](#p17b3-building-history) | Where did the original street go? | Matched eras, actual openings, rejected edits and replay |
| [P1.7B.4](#p17b4-inhabited-edges) | How did smaller buildings take over the old frame? | Independent plot histories, working frontages and a return route |
| [P1.7C](#p17c-ways-up) | Can I still get home if the lift stops? | Ride, climb, closure and a full walking alternative |
| [P1.7D](#p17d-camera-and-rendering) | Can I read the route while moving and turning? | Replayable defects, matched clips and regression checks |
| [P1.8](#p18-vertical-district) | Can I get lost, recover and return another way? | A larger connected district and an unaided walk |
| [P2](#p2-and-beyond) | Do different seeds produce different places that still work? | Repeated generation, measured variation and failure records |

## P1.7A.1 Camera before building history

Keep the relief walk as the test scene. Resolve its geometry review independently. In a separate playable PR, test [ADR-0004](../adr/ADR-0004-player-camera.md) before changing the block. Keep orbit, adaptive zoom and full-height walls. Indoors, open the occupied section at its local storey top. Outdoors, remove distant foreground blockers. Keep nearby buildings intact for ordinary obstructions and show only the hidden part of the figure in silhouette.

When a nearby building persistently hides both the player and the immediate route, compare **A, architectural removal**, with **B, a radial reveal centered on the player**. B is preferred for testing. Restrict its opening to actual foreground blockers. Compare the sphere and projected variant on the same poses. No permanent halo.

Switch A/B with one key without moving the player or camera. Replay the same walks with the current hybrid baseline. Report proximity and obstruction thresholds, retained depth, recovery by orbit and any unresolved blockage. Record the owner's verdict before choosing a default for B.1.

## P1.7B.1 Distinct forms

Start at the viaduct. Keep the same street and figure while giving two neighbors different plans, sections and entrances. For example, put a tall split core beside a broad, battered workshop with a recessed stair. Preserve the ordinary scale of its doors. A player's route should change with the form. A step in a facade might shelter a landing and then become a public terrace.

This [mixed block](architectural-direction.md#what-a-district-does) contains one exceptional sacred complex. Keep sacred sites rare outside religious districts. Use a [cyber-religious monument](architectural-direction.md#cyber-religious-architecture) as one of the two landmarks. Make its opening recognizable from the lower approach and the opposite street. Show where that opening leads in section.

- Draw the footprint and section first. Compare silhouettes from two sides, including the side opposite the main approach.
- Walk to each entrance and point out the same neighbor after turning a corner. Test in plain gray with labels hidden. Record which shape made recognition possible.
- Keep local repetition where one frame explains it. Rework a pair that differs only in window pattern, height or decorative trim.

## P1.7B.2 Monumental space

Stay within one compact fragment. Reserve a shaft, trench or large hall and shape the surrounding supports with it. Give one support a human-scale use. Carry a crossing above a lower route, keep a view past the first deck and continue the structure beyond the immediate walk. Show its support from below and its depth from above.

Continue the monument into a playable interior. Follow the [sanctuary walk](architectural-grammar.md#sanctuary-walk) from a compressed threshold into a tall nave, around a machine altar and back by a side route. Verify the gallery and nave retain distinct ceiling boundaries. Use the ordinary player camera to connect the interior to the landmark outside.

Measure the reachable elevations, modeled top and bottom, visible depth and actual headroom separately. Identify the old lane in the ordinary player view. Walk both paths and prove there is no portal at their projected intersection. A distant background or a black cut cannot supply the evidence. Save the district-wide expansion for P1.8.

**Boundary for B.1 and B.2.** Author static alternatives against the same reference. Keep S1–S3 and S6, support checks and physical traversal. Do not apply a building transformation until S4 and S5 are implemented and tested. If an earlier slice needs a real transformation, bring those checks forward first.

## P1.7B.3 Building history

Implement and test S4 and S5 **before the first transformation**. Follow the [viaduct sequence](architectural-grammar.md#worked-sequence-around-the-viaduct) and retain the four foundry stages as comparison fixtures. Keep the same seed and viewpoints across eras.

1. Prove that retained parts reach anchors, a shared floor serves the actual opening and all affected routes clear the final solids. Include the [negative cases](architectural-grammar.md#keep-a-proposed-change-honest).
2. Convert the old deck, join two buildings, then remove a bay. Walk the lower lane and both sides of the new connection after each applicable change.
3. Open one neighboring reserved room without moving its shell or existing thresholds. Verify the previously closed shortcut stays closed through a rebuild.
4. Compare accepted edits with a full rebuild. Verify rollback of rejected edits, stable IDs for retained parts and the occupied-surface policy. Measure stage changes separately from walking.

Ask a first-time player to identify the old street, joined volume and missing bay without the era overlay. Record which clues survived the cutaway.

## P1.7B.4 Inhabited edges

Let independent builders occupy residual space around the old frame. Place a shop beneath one bay, a row of smaller dwellings on another roof and a stair along a former outside wall. Leave a neighboring stretch intact. Keep the public terrace, service clearances and an identifiable view down the shaft.

Draw on the counter and resale shop from the [market walk](architectural-grammar.md#market-walk) to contrast a shallow frontage with a deep one. Check where customers pause and where deliveries enter. A full market square can wait for P1.8.

Fit a small street shrine into a former service bay of the same sanctuary on the return. Repeat one feature of the larger sanctuary at human scale. Keep the adjoining public route usable and ask whether a first-time player recognizes the relationship without labels or lighting effects.

Demonstrate two frontages at different heights, entrances that lead somewhere, and a continuous return through an older circulation core. Walk from the cramped alley into the larger space and back on another route. Ask where the newer work begins and how the player can tell. Reject a uniform second skin of modules that leaves the walk unchanged. Keep later additions subject to S1–S6.

## P1.7C Ways up

Retain the [V5 access cases](plan-v5.md#ways-up). Add a passenger or freight lift and a maintenance ladder to the same loop. Verify boarding, dismounts, loss of service with a passenger aboard, capability filtering and a complete route on foot. Close and reopen the shortcut from both sides. Prove direction survives rebuilds before counting one-way travel.

## P1.7D Camera and rendering

Follow the [V5 diagnostic protocol](plan-v5.md#camera-and-rendering-stability) for angle-dependent cuts and rare stationary flicker. Preserve the camera decision recorded after P1.7A.1, orbit and adaptive zoom. Keep hybrid as a comparison. Record a replayable pose or walk, build, distance, angle, affected parts and expected result. Unreproduced defects stay open.

Also replay the relief alley beneath its own route, the stepped cut along the slope and the original upper floors of the courtyard house before their reported 3.2 m setback in PR #15. Keep the original and set-back versions as a controlled comparison. Test nearby angles and distances in motion, on stairs and at rest. Check that the player, footing, lower lane and load-bearing context survive. A change to a building for one camera pose does not resolve a visibility defect.

## P1.8 Vertical district

Grow the loop in playable increments after P1.7D. Retain the [V5 route network](plan-v5.md#example-route-network) and its trial ranges. Explore 180–250 m per side, 60–100 m of connected walkable relief, 8–12 major elevations and a 5–10 minute first visit. Test a skyline 150–300 m above and a drop 150–400 m below the street separately from reachable relief.

With the lift available, demonstrate three internally vertex-disjoint routes between the low street and market and at least two opportunities to switch routes. Keep a complete walk when a key ascent closes. Include unconnected overpasses, an interior shortcut, a rooftop street, an optional dead end and a quiet landmark. Test fog, clipping and depth precision as distances grow. Record which routes above and below a person can recognize from the normal view.

Follow a [gradual change of use](architectural-direction.md#what-a-district-does) in plan and section. Walk from the busiest part of the [market](architectural-grammar.md#market-walk) past the residential stair into the older workshops. Trace the activities that continue across levels. With signs hidden, ask where trade felt strongest and which other destinations remained accessible along the way.

## Review each slice

- **Compare** the same figure, seed, camera settings and inputs. Show the previous and proposed walk in gray, in both directions. Include the launch command, commit, build, machine, plan, measured section, normal player views and a movement clip. Preserve source PNG names. Separate inspection views from player evidence.
- **Verify** applicable spatial contracts, support, actual controller movement, closures, rebuilds and the [workspace checks](../../README.md#test). Compare frame time, GPU time and view decisions under matched conditions. Report stage-change peaks separately. Retain the [V5 review protocol](plan-v5.md#review-and-next-phases).
- **Ask before explaining.** Record the unaided player's observations and what they could identify. Report architectural diversity, accumulated construction and perceived metropolitan scale independently against the [review questions](architectural-direction.md#what-would-convince-us). Mark missing observations pending. Keep the owner's decision separate from automated results.

## P2 and beyond

Begin procedural variants after the authored study has passed the combined player review of scale, traversal, recognizable history, visibility in motion and performance. Keep the authored layouts for comparisons. Apply [V4](plan-v4.md) repeatability checks to seeds 0–99 under the V5 and V6 constraints. Compare route graphs, height profiles, recurring facades and intervention histories. Keep reduced failures and count any fallback separately.

Compare how strongly activities cluster across seeds. Check that mixed streets are common and some districts have a much stronger focus. Trace shops, homes and workshops back to usable entrances, passing traffic or retained buildings. Flag identical mixes repeated on every block and abrupt changes caused solely by crossing a district boundary. Compare layouts with similar uses for differences in access, section and frontage. Vary the use on a shared frame and check that the routes or interiors change. Compare sacred sites inside and outside religious districts separately. Check for long ordinary walks without a shrine and for concentrations of sacred sites within religious districts. Avoid fixed quotas per seed or stratum.

Carry forward [P3–P5](plan-v5.md#review-and-next-phases) for streaming, on-demand interiors and inhabitants. Preserve border identity, future access and reserved space now. Leave the implementation of those phases to their own studies.
