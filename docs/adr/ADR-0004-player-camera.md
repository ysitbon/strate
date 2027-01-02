# ADR-0004 — Compare foreground removal and a cone of sight

**Status** — Proposed for [P1.7A.1](../demo/plan-v6.md#p17a1-camera-before-building-history). **The owner rejected the first cone of mode B in play. Its revision awaits a new verdict.** Compare A and B in one playable build before choosing a default. Keep the existing [ADR-0003 hybrid view](ADR-0003-player-visibility.md#v7-one-storey-at-a-time) as a separate baseline. Both are [playable and measured](../demo/p1-7a-1-results.md). The hybrid view stays the one at launch until the owner's playtest.

## Context

A low wall can hide the figure while leaving the alley and its exits readable. A silhouette and manual orbit are enough there. A tall building next to the player can obscure the entire junction from several sides. A silhouette alone then shows where the player stands but gives no indication of where to walk.

On an elevated street, removing an entire tower can also erase the lower city that gives the crossing its sense of height. Test whether a local opening preserves enough of that context while revealing the next step.

## Decision

Use the same controller, orbit, adaptive zoom, framing and indoor section in both modes. No automatic camera motion.

**Mode B is a [cone from the camera to the figure](#b--cone-of-sight).** It has changed twice, each time after the owner tried it. A radial reveal limited to severe obstruction came first. A cone through everything in its path replaced it, and dissolved too much of the surroundings. Sightlines now choose what may open, and the cone chooses where. The exterior rules below are those of mode A.

| Situation | Mode A |
|---|---|
| A separate distant building blocks the figure | Remove the coherent foreground building and its attached details. Restore it when clear. |
| A nearby facade obscures only the figure and the route remains readable | Keep the building whole. Show a discreet silhouette on the occluded part of the figure only. Leave the wall opaque. |
| A nearby building persistently hides both the player and the immediate route | Apply the [removal](#a--architectural-removal) to the confirmed blockers. |
| A building lies behind the player, beside the sightline or only overlaps the screen bounds | Keep it unchanged, including when another obstacle is in front. |
| The player walks on an open stair, on a roof, under a bridge or through a covered public lane | Stay outside until the player enters a declared interior. Protect the active footing, landings, rails, crossings and their supports. |
| The player enters a building | Open only the occupied interior section at its [local storey top](#cut-at-the-local-storey-top), in both modes. Disable the exterior exception. Neighboring interiors remain closed. |
| The player changes storeys | Resolve the served storey from the active space and traversal. Switch coherently at the landing. Retain the flight, separating wall and arrival surface. |

Keep walls at their built height up to the indoor section boundary. Preserve authored low parapets. Neither mode uses fixed 1.8 m caps, ceiling offsets, individual wall deletion or a black foreground mask.

## Recognize severe obstruction

This is for mode A. Mode B has its own [evidence](#b--cone-of-sight), part by part, and never asks whether an obstruction is severe.

1. **Find neighbors.** Measure from the player to the nearest relevant solid at player height. Include buildings bounding the current space. Use world-space entry and release bands so a change in zoom cannot reclassify a neighbor on its own. A building origin or a storey count is a poor proxy for proximity.
2. **Test actual blockers.** Cast bounded sightlines from the camera to the figure, its footing and the next reachable stretch of route. Stop each test at its target. Exclude unrelated floors that overlap in plan. Resolve distant blockers first and evaluate the remaining view, including stacked occluders.
3. **Measure the loss.** Track body occlusion separately from the share of the immediate route hidden by nearby buildings. Include the next landing or junction where relevant. Require sustained loss of both before invoking the exception. A brief post crossing the torso or a large tower clear of the route must never trigger it.
4. **Stabilize the decision.** Use separate entry and release conditions. Measure against the unmodified candidate geometry so a successful removal cannot turn itself off on the next frame. Report the thresholds, targets and blocker IDs. Clear stale state after a reset, teleport, interior transition or mode switch.

Keep the decision in the sandbox with a single visibility writer. Protect the current floor on the first frame. Preserve physical geometry, collisions, permissions, support relationships, route choice and shadow casting. Never send camera preferences into the generator.

## Two treatments for the same obstruction

### A — Architectural removal

Remove the obstructing building as a coherent group, with its attached details. At an elevated crossing, retain any independently separable lower volumes that do not obstruct the view. Use existing architectural boundaries. Never shorten an exterior wall to the player's height. If removing a group would delete a protected surface or leave an unsupported detail visible, keep it and report the unresolved obstruction.

### B — Cone of sight

Keep every building in place. A cone goes from the camera to the torso of the figure. **Sightlines decide what may open. The cone decides where on that obstacle to open.** Lying inside the cone is no reason to open.

| Trial parameter | Initial value |
|---|---|
| Fully clear radius at the depth of the figure | 4 m |
| Outer radius, untouched beyond it | 7 m |
| Edge | Smooth falloff with subtle, stable noise confined to the transition band |

- **Evidence.** Bounded lines go to the figure, its footing and its next steps: every floor within 3 m on foot, and the way ahead for 7 m with its treads, turns and landings. Each line stops at its target and crosses the built geometry, never what is drawn. An opening cannot cancel its own reason.
- **A part opens** when it stands on such a line where the cone can clear it, and the figure or the next steps are really hidden. Every blocker in a row opens. Its ledges, pilasters and panes go with it.
- **It stops at the figure.** Nothing at its depth or behind it opens, nor anything below its feet.

What belongs to the route gives way less, so that its shape stays readable:

| Surface | Opening |
|---|---|
| Floor in use, its rails and low parapets | Never, from the first frame |
| Another floor nearby, its rails, the wall or core between two flights of one stair | Only when it hides the figure, over 30 % of both radii |
| Posts, foundations and walls that carry or edge the route | When in the way, over 65 % of both radii |
| Anything else in the way | The full cone |

## Cut at the local storey top

Resolve the interior from the occupied space and its actual floor and ceiling boundaries. Use a consistent convention at shared slab faces. Hide the ceiling slab over the occupied section so the room is visible from above. Preserve the walls through their full clear height, including returns, lintels and stair dividers. Clip a continuous multi-storey wall only where it crosses that local upper boundary. Keep short walls unchanged. Never use a building-wide roof height or an assumed storey spacing.

**Example.** A wing has a floor at +6.0 m and the underside of its ceiling at +9.4 m. A continuous wall rises to +22 m. In that room the visible wall ends at +9.4 m. An existing parapet ending at +7.1 m stays at +7.1 m. A neighboring tall hall uses its own boundary when entered. Walking outside restores the whole wing. Orbiting or zooming while standing in the room cannot change the cut height.

## How to decide whether it works

Ship A and B in the same experimental PR. Provide one documented key to switch instantly at the same player position, camera pose, zoom and world state. Allow the same input trace to run under A, B and the unchanged hybrid baseline. Record the active mode, thresholds, cut elevation and visibility reasons separately from clean gameplay captures.

| Test | What to verify |
|---|---|
| Low wall, then an alley between towers | Under A, a small obstruction gives only a silhouette and only actual loss of the route removes a building. Under B, the figure is always in sight. Repeat with 3, 4, 10 and 20 storeys. |
| Two foreground blockers, a rear wall within 4 m and a facade outside 7 m | Check exact affected groups and unchanged background pixels. Repeat while walking and stopping. |
| Relief bend, covered passage, mill gate, service alley and exterior stair | Walk both ways, pause near thresholds and verify that the mode settles. Check the first frame after reset. |
| Roof crossing and the lane below | Identify the previously walked lane and judge the drop. Compare how much lower architecture each treatment preserves. |
| Scale residence, split wings and a tall hall | Enter, climb, reverse on a landing and exit upstairs. Check local ceiling heights, and that the cone shows the figure behind full walls. |
| Full orbit at rest and in motion, close, default and distant zoom | Include a camera inside a foreground building. Look for flicker, residual grain, abrupt changes, lost footing and detached pieces. |

Compare time with the route obscured, number of manual camera corrections, retained architectural context, transition stability and frame cost. Check movement and access traces against the baseline. Ask the owner to walk unaided and identify the next turn and the street below. An obstruction that neither treatment nor orbit can resolve remains a failure.

Record the owner's verdict and selected settings here before adopting a default. Update affected ADR-0003 rules only after acceptance. [P1.7D](../demo/plan-v6.md#p17d-camera-and-rendering) still tests rendering stability against later architecture and traversal.

## Trial implementation

The comparison is in [`apps/sandbox/src/study`](../../apps/sandbox/src/study/mod.rs). **B** switches between A and B, **H** goes back to the baseline. These are trial values, not a decision. The first three belong to A, the last two to B.

| Value | Enter | Leave |
|---|---|---|
| Distance of a neighbor, in the world | 6 m | 8 m |
| Share of the figure, or of the ground, hidden by one building further away | 34 %, for 0.1 s | 10 %, for 1.5 s |
| Share of the figure **and** of the ground hidden by neighbors together | 60 % and 60 %, for 0.25 s | Either under 35 % and 40 %, for 1.5 s |
| Share of the figure hidden, before the cone opens what hides it | 20 %, at once | 1 %, for 0.5 s |
| Share of the next steps hidden, and by one part among them | 25 % and 8 %, for 0.1 s | 10 % and 1 %, for 0.5 s |

Findings so far:

- **The first version of B is dropped.** As a sphere it missed the blocker during 56 % of the loop.
- **The cone through everything is rejected.** The owner saw the figure on the mill stairs, and could not tell which steps lead to the landing. It dissolved the core between the flights and walls that hid nothing.
- **The revised cone opens about half as much for nothing** on the stairs, and nothing at all on the roof crossing. The floor in use and its rails never open. In exchange, more of the next steps stays hidden.
- **The figure shows in every view examined**, on every floor from eight sides. Removal leaves the figure and its route hidden during 8 % of the relief loop.
- **The cone shows less of the way.** It opens 7 m around the figure, while removal uncovers the whole street.
- **The severe case of A holds for 83 % of that loop.** It is not an exception in streets this narrow with walls at full height.
- **Full indoor walls** hide the figure and the floor in 30 % of the indoor views examined under A. The cone goes through them.

**Verdict of the owner** — negative on the cone through everything. Pending on the revised cone, and on A.
