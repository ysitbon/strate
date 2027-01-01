# ADR-0004 — Preserve nearby buildings and cut at the storey top

**Status** — Proposed for [P1.7A.1](../demo/plan-v6.md#p17a1-camera-before-building-history). The owner requested this behavior after trying the relief walk. The current [ADR-0003 hybrid view](ADR-0003-player-visibility.md#v7-one-storey-at-a-time) remains the comparison until a playable implementation is reviewed. This decision describes a target. It changes no runtime defaults in the documentation PR.

## Context

The player can orbit the figure and change distance and pitch. A wall close to the figure helps locate an alley, even when it briefly blocks the view. Removing large regions in front of the route can erase the drop below a bridge and the next stair. On a slope, lowering neighboring walls to match the ground produces a stepped edge that shifts as the figure moves.

Use orbit to look around close obstructions. Keep spatial context at every zoom. Limit automatic exterior removal to a separate foreground building that actually obstructs the player. Reserve horizontal section cuts for an occupied interior.

## Decision

Apply one decision per coherent building or occupied interior section in the sandbox. Preserve the accepted controls, first-frame footing protection, stable transitions and diagnostics. Keep physical geometry, collisions, permissions, support relationships, route choice and shadow policy independent of a visibility decision. Do not feed camera rules into the core or the generator.

| Situation | Expected picture |
|---|---|
| Outside in an alley, court, on a roof or on an open stair | Walls keep their built height. No neighborhood slice follows the figure. |
| A nearby building bounds the player's space, even directly between the camera and the figure | Keep it whole. Let the player turn the camera. |
| A separate, non-near building between the camera and the figure blocks the view | Remove the coherent foreground building from the view. Restore it when clear. |
| A building is behind the figure, off the sightline or merely overlaps the image bounds | Keep it. The depth test ends at the target. |
| The player walks under a bridge or through a covered public lane | Remain outside unless the player actually enters a declared interior. Preserve the crossing, supporting context and route beneath. |
| Inside a building | Open only the occupied interior section at the local top of its current storey. Remove its overhead closure and volumes above. Keep the walls below that boundary at their authored height. Neighboring interiors remain closed. |
| At a split level or on an indoor stair | Resolve the served storey from the active space and traversal. Switch coherently at the landing. Retain the flight, separating wall and arrival surface. |

At every distance disable the player-centered halo, local dissolve, lowered walls, fixed 1.8 m caps, ceiling offsets and individual wall deletion. Keep authored low parapets low. Never carve a hole around the character, lower a wall to reveal a route, or fill the foreground with a black mask. Where a close obstruction wins, record how much orbit restores the view. Treat an inescapable obstruction as a failed playtest.

## Decide what is near

Treat “near” as proximity to the **player**, not proximity to the camera. The following is a starting point for the prototype. Tune it with paired walks and report the resulting definition.

1. Protect the active footing, landings, rails, the occupied building and buildings directly bounding the current space. Use actual nearby geometry and vertical overlap at player height. A high bridge overlapping the street in plan alone does not make the street an interior.
2. For other buildings, measure distance from the figure to the nearest relevant solid. Use a documented entry and release band in world units to stabilize the near set. Do not measure distance to an origin or let zoom change which neighbors are protected.
3. For each unprotected building, test actual geometry between the camera and the figure using a small set of bounded sightlines to the body. A broad-phase screen overlap alone is insufficient. Check for additional blockers behind the first one, up to the figure. Avoid removing extra buildings when a protected neighbor already prevents any gain.
4. Remove only eligible obstructing buildings with their attached details. Protect shared decks, supports and active routes. If removing a group would strand a detail or delete a protected part, keep it and report the conflict. Require stable evidence before restoring a group. Keep a single visibility writer and clear stale masks on mode changes.

**Example.** Down an alley, the camera sees an unrelated tower, then a workshop beside the player, then a wall across the street behind the figure. Orbit until the tower covers the torso while the workshop frames the figure. Only the tower may disappear. Continue until the workshop itself blocks the torso. It stays. The far wall stays throughout. Repeat with the tower offset so it no longer blocks anything.

## Cut at the local storey top

Resolve the interior from the occupied space and its actual floor and ceiling boundaries. Use a consistent convention at shared slab faces. Hide the ceiling slab over the occupied section so the room is visible from above. Preserve the walls through their full clear height, including returns, lintels and stair dividers. Clip a continuous multi-storey wall only where it crosses that local upper boundary. Keep short walls unchanged. Never use a building-wide roof height or an assumed storey spacing.

**Example.** A wing has a floor at +6.0 m and the underside of its ceiling at +9.4 m. A continuous wall rises to +22 m. In that room the visible wall ends at +9.4 m. An existing parapet ending at +7.1 m stays at +7.1 m. A neighboring tall hall uses its own boundary when entered. Walking outside restores the whole wing. Orbiting or zooming while standing in the room cannot change the cut height.

## How to decide whether it works

Compare the existing hybrid view and the candidate on the same poses, inputs and builds. Start with headless decisions and a real controller walk. Capture the normal picture and the diagnostic reasons separately. Record the protected neighbors, actual blockers, selected section, cut elevation and visibility changes.

- Walk the relief bend, covered passage, court, mill gate, roof crossing and service alley in both directions. From the bridge, identify the lower lane and see past the first deck.
- Use the scale residence to enter, climb, stop on a landing, reverse direction, exit upstairs and return. Include a tall hall, a continuous wall across unequal storeys and two adjacent wings. Verify the cut respects the local ceiling and leaves unrelated buildings intact.
- Orbit 360° at rest and in motion. Compare close, default and distant zoom. Pause at a doorway and at the near boundary. Check for popping, repeated toggles, residual grain, detached pieces and flicker. Test the first frame after a jump or reset.
- Include a nearby blocker, two distant blockers, a background wall, a false screen overlap and a shared support. Assert the exact groups retained and removed. Compare movement, route and access traces with the reference.
- Report where the player loses sight of the figure, whether orbit recovers it, and how the player finds the next step. Keep visual acceptance pending until the owner tries the trade-off.

Retain the hybrid view for A/B comparison. If the candidate is accepted, record the implementation and verdict here, update the affected ADR-0003 rules and document the selected default. [P1.7D](../demo/plan-v6.md#p17d-camera-and-rendering) still tests rendering stability against later architecture and traversal.
