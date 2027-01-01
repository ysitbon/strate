# ADR-0004 — Compare foreground removal and a local radial reveal

**Status** — Proposed for [P1.7A.1](../demo/plan-v6.md#p17a1-camera-before-building-history). **Mode B is the owner's preferred candidate for the playtest.** Compare A and B in one playable build before choosing a default. Keep the existing [ADR-0003 hybrid view](ADR-0003-player-visibility.md#v7-one-storey-at-a-time) as a separate baseline. Both are [playable and measured](../demo/p1-7a-1-results.md). The hybrid view stays the one at launch until the owner's playtest.

## Context

A low wall can hide the figure while leaving the alley and its exits readable. A silhouette and manual orbit are enough there. A tall building next to the player can obscure the entire junction from several sides. A silhouette alone then shows where the player stands but gives no indication of where to walk.

On an elevated street, removing an entire tower can also erase the lower city that gives the crossing its sense of height. Test whether a local opening preserves enough of that context while revealing the next step.

## Decision

Use the same controller, orbit, adaptive zoom, framing, indoor section and ordinary exterior rules in both modes. **Only a severe exterior obstruction by a nearby building selects a different treatment.** No automatic camera motion. No permanent halo.

| Situation | Both modes |
|---|---|
| A separate distant building blocks the figure | Remove the coherent foreground building and its attached details. Restore it when clear. |
| A nearby facade obscures only the figure and the route remains readable | Keep the building whole. Show a discreet silhouette on the occluded part of the figure only. Leave the wall opaque. |
| A nearby building persistently hides both the player and the immediate route | Apply the selected [A or B treatment](#two-treatments-for-the-same-obstruction) to the confirmed blockers. |
| A building lies behind the player, beside the sightline or only overlaps the screen bounds | Keep it unchanged, including when another obstacle is in front. |
| The player walks on an open stair, on a roof, under a bridge or through a covered public lane | Stay outside until the player enters a declared interior. Protect the active footing, landings, rails, crossings and their supports. |
| The player enters a building | Open only the occupied interior section at its [local storey top](#cut-at-the-local-storey-top). Disable the exterior exception. Neighboring interiors remain closed. |
| The player changes storeys | Resolve the served storey from the active space and traversal. Switch coherently at the landing. Retain the flight, separating wall and arrival surface. |

Keep walls at their built height up to the indoor section boundary. Preserve authored low parapets. Neither mode uses fixed 1.8 m caps, ceiling offsets, individual wall deletion or a black foreground mask.

## Recognize severe obstruction

1. **Find neighbors.** Measure from the player to the nearest relevant solid at player height. Include buildings bounding the current space. Use world-space entry and release bands so a change in zoom cannot reclassify a neighbor on its own. A building origin or a storey count is a poor proxy for proximity.
2. **Test actual blockers.** Cast bounded sightlines from the camera to the figure, its footing and the next reachable stretch of route. Stop each test at its target. Exclude unrelated floors that overlap in plan. Resolve distant blockers first and evaluate the remaining view, including stacked occluders.
3. **Measure the loss.** Track body occlusion separately from the share of the immediate route hidden by nearby buildings. Include the next landing or junction where relevant. Require sustained loss of both before invoking the exception. A brief post crossing the torso or a large tower clear of the route must never trigger it.
4. **Stabilize the decision.** Use the same thresholds and dwell times for A and B, with separate entry and release conditions. Measure against the unmodified candidate geometry so a successful reveal cannot turn itself off on the next frame. Report the thresholds, targets and blocker IDs. Clear stale state after a reset, teleport, interior transition or mode switch.

Keep the decision in the sandbox with a single visibility writer. Protect the current floor on the first frame. Preserve physical geometry, collisions, permissions, support relationships, route choice and shadow casting. Never send camera preferences into the generator.

## Two treatments for the same obstruction

### A — Architectural removal

Remove the obstructing building as a coherent group, with its attached details. At an elevated crossing, retain any independently separable lower volumes that do not obstruct the view. Use existing architectural boundaries. Never shorten an exterior wall to the player's height. If removing a group would delete a protected surface or leave an unsupported detail visible, keep it and report the unresolved obstruction.

### B — Radial reveal

Keep the building in place. Open a single region around the player's torso **only while the severe obstruction condition holds**. Start with a world-space sphere. Keep the opening centered on the player through movement and orbit. Do not shift it toward the camera or a projected route.

| Trial parameter | Initial value |
|---|---|
| Fully clear inner radius | 4 m |
| Outer radius, fully opaque beyond it | 7 m |
| Time to open | 200 ms |
| Time to close | 350 ms |
| Edge | Smooth radial falloff with subtle, stable noise confined to the transition band |

These are tunable starting values. Apply the radial weight only to eligible fragments. A fragment must belong to a confirmed blocking group and lie between the camera and the protected target region. Cap the effect at the player's depth and at any nearer protected surface. The sphere alone never grants permission to dissolve geometry. Exclude the figure, footing, stairs, railings, lower streets, shared supports and background walls. Reject ineligible fragments immediately, even during the closing fade. Keep color and depth coverage consistent.

**Sphere versus projection.** A facade can block the view while lying entirely beyond the sphere. Record this miss. For the same B test, also try a projected radial opening centered on the torso with the same apparent radii at player depth. Retain the same blocker and depth restrictions. Label the variants separately in captures. Never silently expand the sphere or switch to removal during a B run.

## Cut at the local storey top

Resolve the interior from the occupied space and its actual floor and ceiling boundaries. Use a consistent convention at shared slab faces. Hide the ceiling slab over the occupied section so the room is visible from above. Preserve the walls through their full clear height, including returns, lintels and stair dividers. Clip a continuous multi-storey wall only where it crosses that local upper boundary. Keep short walls unchanged. Never use a building-wide roof height or an assumed storey spacing.

**Example.** A wing has a floor at +6.0 m and the underside of its ceiling at +9.4 m. A continuous wall rises to +22 m. In that room the visible wall ends at +9.4 m. An existing parapet ending at +7.1 m stays at +7.1 m. A neighboring tall hall uses its own boundary when entered. Walking outside restores the whole wing. Orbiting or zooming while standing in the room cannot change the cut height.

## How to decide whether it works

Ship A and B in the same experimental PR. Provide one documented key to switch instantly at the same player position, camera pose, zoom and world state. Allow the same input trace to run under A, B and the unchanged hybrid baseline. Record the active mode, radial variant, thresholds, cut elevation and visibility reasons separately from clean gameplay captures.

| Test | What to verify |
|---|---|
| Low wall, then an alley between towers | A small obstruction gives only a silhouette. Repeat with 3, 4, 10 and 20 storeys. Only actual loss of the route triggers A or B. |
| Two foreground blockers, a rear wall within 4 m and a facade outside 7 m | Check exact affected groups, unchanged background pixels and the sphere miss against projection. Repeat while walking and stopping. |
| Relief bend, covered passage, mill gate, service alley and exterior stair | Walk both ways, pause near thresholds and verify that the mode settles. Check the first frame after reset. |
| Roof crossing and the lane below | Identify the previously walked lane and judge the drop. Compare how much lower architecture each treatment preserves. |
| Scale residence, split wings and a tall hall | Enter, climb, reverse on a landing and exit upstairs. Check local ceiling heights and absence of radial effects indoors. |
| Full orbit at rest and in motion, close, default and distant zoom | Include a camera inside a foreground building. Look for flicker, residual grain, abrupt changes, lost footing and detached pieces. |

Compare time with the route obscured, number of manual camera corrections, retained architectural context, transition stability and frame cost. Check movement and access traces against the baseline. Ask the owner to walk unaided and identify the next turn and the street below. An obstruction that neither treatment nor orbit can resolve remains a failure.

Record the owner's verdict and selected settings here before adopting a default. Update affected ADR-0003 rules only after acceptance. [P1.7D](../demo/plan-v6.md#p17d-camera-and-rendering) still tests rendering stability against later architecture and traversal.

## Trial implementation

The comparison is in [`apps/sandbox/src/study`](../../apps/sandbox/src/study/mod.rs). **B**, **N** and **H** switch treatment, variant and baseline. These are trial values, not a decision.

| Value | Enter | Leave |
|---|---|---|
| Distance of a neighbor, in the world | 6 m | 8 m |
| Share of the figure, or of the ground, hidden by one building further away | 34 %, for 0.1 s | 10 %, for 1.5 s |
| Share of the figure **and** of the ground hidden by neighbors together | 60 % and 60 %, for 0.25 s | Either under 35 % and 40 %, for 1.5 s |

First findings, before any playtest:

- **The sphere misses the blocker** during 56 % of the relief loop. The projected variant leaves the figure and its route hidden during 9 %, and removal during 8 %.
- **The severe case holds for 83 % of that loop.** It is not an exception in streets this narrow with walls at full height.
- **Full indoor walls** hide the figure and the floor in 23 % of the indoor views examined. No treatment applies there.

**Verdict of the owner** — pending.
