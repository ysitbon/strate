# ADR-0003 — Player visibility in layered spaces

**Status** — Accepted. V1–V6 were implemented in P1.5. The project owner reviewed them by hand and accepted them for this iteration, so the hybrid view is the reference. Its known limits remain. P1.6 added [declared buildings](#declared-buildings), now part of the merged scale layout. P1.6.2 added [V7](#v7-one-storey-at-a-time), which makes that view steady on stairs. The project owner accepted [its picture](../demo/p1-6-2-results.md). P1.6.2b shows the same view [from any side](#any-side), and was [accepted](../demo/p1-6-2b-results.md) too. P1.6.2c adds a view [from any distance](#any-distance), [visually accepted with known limitations](../demo/p1-6-2c-results.md). Inconsistent wall cuts and rare flicker [remain open](../demo/p1-6-2c-results.md#open-issues) for P1.7D. The [follow-up studies](../demo/plan-v5.md#delivery-order) separate rendering stability from route visibility. See [Outcome](#outcome), the [P1.5 results](../demo/p1-5-results.md), and the [P1.6 results](../demo/p1-6-results.md). Extends A02, A04, A05 and A10 of [ADR-0001](ADR-0001-STRATE.md). Applies to the player camera in the sandbox. Inspection and explicit diagnostic cutaways have their own controls.

[ADR-0004](ADR-0004-player-camera.md) proposes a comparison before P1.7B. The hybrid rules below remain the baseline until the owner reviews that study.

## Problem observed in P1

A floor can remain transparent just as the player steps onto it. Large roofs sometimes fill the foreground even when the figure is visible. Whole sections pop out instead of revealing a local opening. See the [second crossing](../demo/captures/second-crossing.jpg) and [gallery](../demo/captures/gallery.jpg).

- In [occlusion.rs](../../apps/sandbox/src/occlusion.rs), `own_floor` prevents new hiding. A previously hidden section still passes through `fade` with a 250 ms hold and a 200 ms return. At 4.3 m/s the player can travel almost two meters before full recovery.
- Three body samples and one point 1.5 m ahead can miss the next landing. That fourth point uses the current foot elevation, even on stairs.
- [display.rs](../../apps/sandbox/src/display.rs) quantizes a 100 ms fade-out to a handful of material states. [projection.rs](../../apps/sandbox/src/projection.rs) splits geometry into sections with a 5 m target. Hiding an entire section can remove a large part of the street.

## Decision

Movement owns the active surface. The renderer protects it immediately. It then shows the **space** around the figure: the room it stands in, the rooms it is about to enter, and the ground nearby. Whole masses that hide this space leave the view or are cut. A local dissolve opens what remains.

**Revised after the first review.** V3 favored a local dissolve everywhere. It kept the figure in sight, but a player saw a room through a hole in its roof and could not read its shape, its exits, or its size. A wider hole has the same flaw. The dissolve is now the last resort, for bridges, docks, beams, and edges.

### Priorities

Each rule outranks the ones below it.

| | Rule | Applied by |
|---|---|---|
| 1 | The floor in use is drawn in full, at once | `veil`, which ignores every other decision for that floor |
| 2 | Closed gates stay visible, and count among the points to reveal | `focus`, `verdict` |
| 3 | The occupied space is shown whole, and the next one near its doorway | `focus` |
| 4 | Masses that hide it are removed or cut | `verdict`, `reveal` |
| 5 | What still hides the body, and belongs to no building, opens locally | `region`, `evidence`, `veil` |
| 6 | Everything else stays | default |

```mermaid
flowchart LR
    Feet["Feet"] --> Focus["Focus: areas to show"]
    Spaces["Spaces"] --> Focus
    Focus --> Verdict["Verdict: what gives way"]
    Assembly["Supports and hosts"] --> Verdict
    Eye["Camera"] --> Verdict
    Verdict --> Reveal["Reveal: transitions"]
    Path["Way ahead"] --> Region["Region: local opening"]
    Region --> Evidence["Evidence: what is in the way"]
    Eye --> Evidence
    Evidence --> Veil
    Reveal --> Veil["Veil: one tag per section"]
    Region --> Veil
    Floor["Floor in use"] --> Veil
    Veil --> Shader["Shader"]
```

`veil` is the only writer of the tag that the shader reads, so two systems cannot overwrite each other.

The steps below follow the order in which they were built.

```mermaid
flowchart TD
    Pose["Pose and footing"] --> Path["Next steps"]
    Pose --> Protect["Floor IDs"]
    Path --> Mask["Screen mask"]
    Camera["Camera"] --> Mask
    Mask --> Test{"In front?"}
    Test -->|No| Keep["Keep visible"]
    Test -->|Yes| Guard{"Protected?"}
    Protect --> Guard
    Guard -->|Yes| Keep
    Guard -->|No| Fade["Fade locally"]
```

### V1. Restore footing on the first frame

After resolving movement, match **all** rendered sections of the new active surface by stable ID. Give this branch priority over lingering, fading, and any previous shadow-only state. Set full opacity, clear occlusion history, and restore the camera layer in the same frame. Preserve unrelated layer settings. Skip further fading for those sections. Apply the same rule after teleports, stage changes and projection recreation.

Check the final material and visibility after deferred ECS commands and before render extraction. A flag that only describes the desired state is insufficient. While the body straddles a joint, protect the contact patch on the adjacent reachable surface. Never protect unrelated decks just because they overlap in plan view.

### V2. Preview the actual route

Start from the resolved footing. Follow intended movement over open portals with a small bounded distance. Sample the resulting heights along slopes, landings and turns. Stop at a closed gate, a wall or a drop. At a fork, give the near thresholds some room without revealing the solution. Decay the forward extension at rest and smooth changes in heading independently of camera tracking.

Project a body envelope and several short path segments using the final camera. Their union can look like an elongated ellipse on a straight street and bend around a landing. Derive screen radii from local world distances and projection. Clip near-plane cases. A path across a bridge must never jump to the alley underneath. Keep closed gates and collision boundaries legible.

### V3. Compare a local dissolve with the current renderer

Use the existing section bounds for conservative candidate selection. Base coverage on the projected extent of the mask, including its forward reach. Rejecting candidates against only the original sight line can discard an entire roof before the shader sees it.

For each eligible fragment, compare **linear camera-space depth** with the corresponding protected body or path sample at that pixel, with a small bias for contact. Retain the nearest valid target depth where regions overlap. Outside the mask, behind the target or on a protected surface, preserve the original material. A scene depth buffer alone cannot locate a player already hidden behind a roof.

Prototype a shared WGSL material or equivalent view pass. A possible coverage rule for an eligible foreground fragment uses normalized elliptical distance `r` and a time-smoothed strength in [0, 1].

```text
coverage = 1 - smoothstep(inner_radius, outer_radius, r)
removal = clamp(strength * coverage, 0, 1)
discard when noise(pixel) < removal
```

Use stable thresholds in [0, 1), with a shared screen-space pattern across overlapping layers. A fully open center clears every intervening layer. Keep the transition band fine and quiet. Compare stationary blue noise or a small ordered pattern with plain smooth coverage. Avoid frame-random sparkle, section seams and a visible circular stencil. Do not allocate a unique material for each section.

Keep camera depth and color coverage consistent, including any depth prepass used by ambient occlusion. Preserve shadow casting for the light view. Check outlines, SSAO halos, aliasing and overlapping roofs at native resolution. Leave collision, navigation, world history and persistent entity identity unchanged.

### V4. Tune and compare

These are starting experiments. Keep the baseline available for the same pose and route.

| Parameter | Trial |
|---|---|
| Fully clear radius / outer radius | 1.5 m / 3.5 m at target depth |
| Extra reach while walking | 3–5 m along reachable ground |
| Fade out / fade in | 180–250 ms / 300–450 ms |
| Return delay | 150 ms for ordinary obstructions, zero for active ground |
| Camera | Keep 45° azimuth and 40° pitch initially. Compare framing only after V1–V3. Since P1.6.2b, 45° is where the view starts and returns to. Since P1.6.2c, 40° is the pitch of the framing only. |

If a wall sweeps across the player faster than it fades, anticipate its entry or accelerate the small inner opening. Keep peripheral changes gradual. Never delay restoration of active ground to smooth the image.

### V5. Describe spaces and supports

Two generic relations live in `strate-core`. Neither knows about a camera.

- **Space.** A named set of floors, an outline in plan, and a clear height. Openings come from the portals. This is the smallest description that answers "what is this room". It is also the volume that a later interior generator would fill. The district declares its spaces in [spaces.rs](../../demos/district/src/spaces.rs). A large or bent place is several spaces side by side.
- **Assembly.** Which parts rest on which, and which mass each rail, pilaster, or bracket belongs to. It is derived from the structure and answers one question for the view: what would be left in the air?

Both serve other uses, such as finding the room under a point or listing what a demolition affects.

### V6. Remove and cut masses

**What to show.** The occupied space counts whole. The space behind an open doorway joins it from 3.5 m away and leaves at 9 m. Open ground counts up to 8 m along connected floors. Each area becomes at most 64 points: its floor, its walls, the stout columns around it, its doorways, and its closed gates.

**What gives way.** Each mass is tested against those points.

| Situation | Treatment | Example |
|---|---|---|
| Roof or upper floor over the space | Hidden | Roof of the nave |
| Beside the space, on the camera side | Cut 0.8 m above the nearest floor | Front wall of the toll hall |
| Further in front | Hidden with what stands on it | Building between the camera and the street |
| Same, but its foot is more than 12 m below | Cut at the level of the ground shown | Tower that rises from the harbor |
| Would float without the others | Hidden | Mast on a removed roof |
| Bridge, dock, or its truss | Kept, opens locally | Footbridge over the lane |

A mass gives way when its owner hides at least 6 % of an area. Beside a room, a single part does so from 1.5 %, because a pillar hides little on its own. Far walls hide nothing from the camera, so they stay.

**Groups.** The decision uses the owner to judge, the part to act, and the assembly to stay coherent. A tall building can lose the one volume in front and keep the rest. A detail ends where its wall ends. A truss goes or stays as one piece. A walkway in view keeps whatever carries it.

**Cut plane.** Every cut follows the nearest floor that is shown. On a stair, the cut climbs with the steps. Two levels side by side get two cuts. The vertex stage lowers the top of each box to that plane. The mesh stays closed, so there is no hollow section, no extra geometry, and no work on the CPU. Cut faces have their own plain color.

**Over time.** One row in a shared table describes one mass. All its sections read the same row, so a building moves as one. A mass comes back only when it hides less than half of the threshold. Transitions run both ways from wherever they stand: 0.25 s to leave and 0.25 s to return, after the delays of [V7](#v7-one-storey-at-a-time).

**Cost.** Decisions are taken again only after the eye or the feet move by 0.2 m, or when the world or a setting changes. The assembly is rebuilt only when parts change.

### Declared buildings

Added in P1.6. V6 judges each mass by what it hides. That is enough around low buildings, but not inside an eight-storey one: it left slabs, walls, and stairs of other storeys in view, each for a good local reason.

A building may now declare its **envelope**, the solid outline used by the contracts of [ADR-0002](ADR-0002-spatial-contracts.md). The view uses the same data. No rule knows a name, a district, or a landmark, and a world that declares nothing keeps the decisions of V6.

| Situation | Rule |
|---|---|
| The figure is inside | The building opens at the storey in use. Everything above its ceiling is hidden, and the camera side is cut as in V6. |
| The building stands in front | It leaves whole, instead of in slices |
| Floors of the building | They behave like slabs. An upper floor of a building that opens keeps nothing in view. |
| Buildings that touch | Neither holds the other up in the picture. Opening one does not bring back its neighbor. |
| A doorway more than 2.5 m above or below the feet | It belongs to another storey and reveals nothing yet |
| The camera is farther away | Open ground counts farther too, in proportion to the distance. At 30.7 m it is the 8 m of V6. |

Masses of a declared building that leave together share one row of the table. If one of them has to return first, it gets a row of its own and continues from the same height.

### V7. One storey at a time

Added in P1.6.2. The project owner wants the view of games such as Baldur's Gate and Diablo: the storey in use reads like a plan with walls, and everything above it is gone. V6 and declared buildings already aimed at this picture. In play, it broke on stairs: the next storey floated above the figure, walls jumped from one height to another, and the picture changed at each step. V7 keeps the picture and settles when and how it changes. It applies to declared buildings. A world that declares none keeps the decisions of V6, with the timing below.

```text
   hidden    ____________________     next storey: walls and floor
             ====================     its slab
             - - - - - - - - - - -    cut, 0.55 m under the ceiling
             |                  |
   shown     |        o         |_    walls and facade on the camera side, 1.8 m
             |________|_________|_|
             ====================     floor in use            eye -->
```

**Which storey.** The wide slabs of a building give its levels. Balconies and landings are too small to count. Two halves of a building may have different levels, and nothing assumes a regular height. The next storey opens when the feet are 0.5 m below its floor. On the way down it stays until they are 0.8 m below, so that hesitating there changes nothing.

**What is drawn.**

| Part of the building in use | Rule |
|---|---|
| Above the ceiling | Hidden |
| Crosses the top of the storey | Cut at one height, 0.55 m under the ceiling. Lintels and window heads go: they would hang across the rooms like bars. |
| Outer wall on the camera side, with its returns, corners and door sides | [1.8 m above the floor](#one-height) from the moment the figure is inside, wherever it goes on that storey |
| Outer wall on the far side | Whole, with its lintels and posts, as long as it hides nothing. Once a part of it is in the way, the whole facade ends at 1.8 m. |
| Wall that ends beside a stair at the cut of the storey | 1.8 m, like the walls that meet it |
| Posts and beams of a hall, up to 0.35 m thick | Whole. They hide a piece of the figure at most. |
| Wall between two ordinary rooms or corridors | [1.8 m above its own floor](#walls-between-rooms), wherever the figure is |
| Wall of a stair, on the storey in use | 1.8 m above its own floor, [wherever the figure is](#stable-stairs) |
| Wall between two flights, behind the one in use | Whole, up to the next storey |
| Other inner wall that hides a sixth of the place in use | 1.8 m |
| Other inner wall that hides a room next door | Cut with the storey, like the others |
| Wall along the far side of the floor in use, with no way through that side | Whole |
| Floors of other storeys | Out of the decision, except the landing that the flight in use leads to. It shows from that flight and from the landing at its foot. |
| Rooms of a building that the figure has not entered | Closed. A street does not open the houses along it. |

**Who may lower a wall.** Every area in view has a rank. When two of them want different things from one wall, the higher rank decides.

1. **The figure, the ground within 1 m of its feet, and the flights in use.** They may lower any wall.
2. **The place in use.** It may lower a wall that hides about a sixth of it. A lower wall costs the boundary of the place, so a corner is not enough. In a high hall, the walls stand far above the figure and 1.5 % is enough.
3. **The surroundings**: rooms next door, connected streets, other flights. They show over the walls and through the doors. They may remove a ceiling or a building in front, and never lower a wall of the storey in use.

A place becomes surroundings 0.25 m after the figure left it. Outdoors, the ground under the feet is the place in use.

<a id="walls-between-rooms"></a>**Walls between rooms do not move.** They used to drop to 0.8 m when they hid the place in use, and rise again later. The project owner played that version against two others and chose one fixed height, 1.8 m above the floor of the wall. The cut of the storey stays the upper limit, and a lower wall is not raised. The walls of stairs [have joined them](#stable-stairs) since.

- **Why.** Rooms keep their shape while the figure walks around, and its head stays visible behind most walls. Walls cut with the storey were as calm, but hid the figure entirely in 5.5 % of the places of the residence, against 0.8 %.
- **Price.** With the walls between rooms alone, the figure is more than half hidden in 10 % of these places, against 4 % when walls follow it. Its silhouette shows there. 
- **Scope.** The rule holds between ordinary rooms, corridors, and a hall that rises through a gallery. Walls of storeys higher than 3.9 m, but for those between two flights, and facades keep the ranks above. What a wall separates comes from the geometry and the declared spaces, with no building named.
- **Long walls.** A wall that runs along a stair for a part of its length is judged in pieces: the one beside the stair, with 1.6 m on both sides, and the rest. At a common height, both end in one line. Under `fixed`, the first gives way for the stair and comes no higher than the rest. The pieces exist in the view only.

The two other policies stay available for comparison. See [the experiment](../demo/p1-6-2-interior-walls.md).

<a id="one-height"></a>**Everything that is cut shares that height.** Facades and buildings in front used to end at 0.8 m, walls beside a stair at 2.35 or 3.0 m, and the walls between rooms at 1.8 m. A corner or a doorway then showed three heights. `InteriorWalls::common_height` now gives one height to all of them, measured from their own floor. For each part, the first of these that keeps the place readable applies:

1. **Whole**, when it is not in the way.
2. **1.8 m.** Parts on one line, the two sides of a door, and all of a facade take the same decision. A part that is physically lower is not raised.
3. **Gone**, when it starts above that cut. The silhouette shows what a post or a wall between rooms still covers.

<a id="stable-cuts"></a>**A cut keeps its height.** Whether a part is in the way depends on the place of the figure. How high it is cut does not. It follows from the floor in use, the storey, the stair and the direction of the camera.

- **What was wrong.** A cut used to go down to 0.8 m while it hid half of the figure, and back up below 30 %. The project owner filmed a whole row of shops that sank and rose with each step toward it. The city seemed to react to the player. A wider slack or a longer fade would only have moved that change, so the rule is gone.
- **Now the figure alone never lowers a wall.** It may stand behind one up to its shoulders. Its silhouette shows there.
- **A stair does not either.** It could, down to 0.8 m, until [the next review](#stable-stairs).

| Rule for the cuts, human scale | Figure more than half hidden | The same, residence | Parts whose cut changes height on one floor |
|---|---|---|---|
| 1.8 m, and 0.8 m where it hid the figure | 5.0 % | 11.0 % | 564 |
| 1.8 m, and 0.8 m for the stair in use only | 8.0 % | 21.0 % | 7 |
| **1.8 m everywhere** | **8.9 %** | see [stairs](#stable-stairs) | **4** |

The shares come from 1330 places of the walkways, 1.5 m apart. A slender post counts like a wall in them, although its silhouette or a local opening shows the figure. The last column counts each part once for each floor, from places 1 m apart. The 4 that are left are posts of two buildings whose edge the figure stands on. Their own storey takes over there from the view of the street.

- **What stays different, on purpose.** A far facade is whole while the near one is cut. A high hall keeps its volume: its cut stays below its roof, and its frames stand. Benches and sills keep the height they were built with.
- **Halls.** A post or a beam up to 0.35 m thick only gives way with the wall that it is set in. The floor above the start of a stair stays when it is clear of the steps.
- **The two other policies** keep a height for each kind of part.

<a id="stable-stairs"></a>**A stair does not follow whoever uses it.** The rule above still let a flight or a landing lower its walls, and a wall changed when the figure reached a landing, climbed 0.6 m, or came within 3.5 m of the door. The stair seemed to react to each step. In `fixed-low`, its walls now end 1.8 m above the floor they stand on, like the walls of the rooms. Approaching, climbing, stopping and turning back move none of them, but for the wall between two flights.

- **What sets the height** is the geometry: the floor of the wall, and the storey in use. The place of the figure on that storey is not read. `beside_climbs` and `continue_walls`, which lower walls flight by flight, only run for the two other policies.
- **A storey still opens and closes.** It opens 0.5 m below its floor on the way up, and closes 0.3 m lower still on the way down. The walls of the storey above are gone until then, and those below are whole, so lower flights stay enclosed.
- **The wall between two flights is whole behind the flight in use**, up to the next storey. This holds for every wall with a flight on both sides, in any building. It hides the flight on its other side, and [no single height](../demo/p1-6-2-results.md#ninth-review-the-wall-behind-the-second-flight) serves both. So it is cut like the other walls while the figure is on the flight it hides or on a landing, and whole while the figure is on the flight in front. `Scene::parts_from` reads the side from the outlines and the direction of the camera, whatever that direction is. The wall moves once for each turn, 0.3 m of climb into the flight in front, and back when the figure leaves that flight.
- **In a hall that no floor divides, landings stand for storeys.** The stair of the works climbs 17 m inside one storey. The wall between its flights follows the landings, with the same two distances. Its cut is measured from the foot of the flight it hides. Only a wall with a flight on both sides counts. The wall behind the stair closes the hall and follows the hall.
- **The landing ahead** shows from the whole flight that leads to it and from the landing at its foot. It used to wait until it was clear of the figure.
- **The building in use is looked at along one direction.** The camera follows the figure, so the ray from the eye to a fixed post changes with each step. What stands in front of a room is now judged as if the figure stood at each point of that room. The answer belongs to the room.
- **Flights and landings of the stair in use never give way**, and a beam leaves with the last floor that rests on it.
- **No stair needs a lower cut.** A cut that is lower for good, taken from the geometry, was the fallback. Flights of the residence hide the figure less than ordinary rooms do, and its landings as much as those that were already at 1.8 m. [Figures](../demo/p1-6-2-results.md#what-a-stair-shows-at-18-m)

**No side of the world is special.** Every rule above compares parts with the direction from the feet to the eye, never with an axis of the world. Since P1.6.2b the camera turns around the figure, so this is now used and no longer only tested. See [the view from any side](#any-side).

**No wall ends under its own floor.** The height of a cut comes from the floor it uncovers. A wall that stands on a higher floor also says where that floor ends, so it is cut above that one. On the way up to that floor, the figure is still below, and such a wall gives way like any other.

**Walls beside a stair, when walls follow the figure.** This holds for `dynamic`, and for `fixed` beside stairs. By default these walls [do not move](#stable-stairs), and only the rule on guardrails applies. A stair, its landings and the corridor that leads to it are one place. The decision measures the walk from the feet, across surfaces and through open doors, so the edge of a step changes nothing. For each flight and landing in view, it samples the floor and counts what each wall hides from the camera.

- A wall drops when it hides a sixth of a floor that is at the level of the feet or above, or any ground within 1 m of them. It rises again when it hides less than 14 % and nothing within 1.5 m.
- It is cut 0.8 m above the lowest floor it hides at that level. Flights left behind and below stay enclosed.
- The wall between two flights gives way for the flight behind it only. The flight in front of it, and what lies below, never lower it.
- A wall that hides none of them stays whole. This holds for the back wall of a stair, from 0.6 m up the first flight, and for the wall between two flights once the figure climbs in front of it.
- Where the wall of a storey ends at the top of a flight, the wall of the next storey continues it. It is drawn at the height it will have once its own storey opens, so it moves once.
- Guardrails and other parts up to 1.3 m high say where a floor ends. They stay with their floor and leave with it. A rail belongs to the floor it runs along, found from its position and not from what its ends touch. Two floors share the post at a corner.
- A wall that dropped for a landing stays low until the figure is 0.9 m above or below it. Going around the end of a stair takes less time than a wall needs to leave and come back unnoticed.
- Only what stands beside the stair, and starts no higher than its last step, counts as its wall. A footbridge above it is judged like anything else in front of the figure.

These facts come from the outlines, the slopes and the portals of floors. Nothing in them knows what a stair is, or names a building.

**A building in front keeps its foot.** The aim is to remove as little as the view needs. For each part, the first of these that keeps the place readable applies:

1. The part stays whole.
2. It is cut 1.8 m above the ground that it hides and stands beside, so its outline, its street front and its low walls stay.
3. It goes, when it starts above that cut.

- **Wings.** A building in front is judged as a whole, then only the wings in the way give way, each at one height. Tiers of an envelope that overlap in plan are one wing. Tiers that only touch are two. A setback therefore goes with the wing below it, and the low arm of an angled building stays.
- **Beside the place in use.** When the building hides that place, only its floors count. A terrace then keeps its edge although a court further away lies lower.
- **No memory of how it left.** The cut comes from the places hidden now, in no particular order. The view before only decides whether a wall is still in the way, with the slack below. An earlier rule kept the manner in which a building had left, and one place then had two pictures.
- **The ground at the foot of a wall is not hidden by that wall.** Lines of sight start 0.1 m off the ground they come from. A sample that falls inside a wall belongs to the next room and is left out.

**What remains holds together.** The steps below run last, on what is still in view, and each has the last word on the parts it changes.

- A part that rests on nothing in view goes. Bridges and floors in use never do.
- A detail ends with the mass that it is fixed to. When that mass is gone, it ends where the rest of its own wing still holds it. A pane ends with its shop front, and a gate leaf with its bench.
- A detail follows a guardrail only when both have the same owner. A cornice that touches the parapet of a bridge belongs to its house.
- A partition that meets a facade with its end says nothing about the height of the facade, nor of the details on it.

**Slack.** The way there may change the picture near a limit only. A wall counts as 0.2 m larger once it gave way, and comes back below half of the threshold. A room in view stays until its doorway is 5.5 m away, and it shows from 3.5 m. On a stair, where each flight turns the figure around, these are 0.5 m and 9 m.

**When it changes.**

- A decision names one of three states: whole, cut at a plane, or gone. What two states share stays solid. The band in between fades in 0.25 s where it stands, and no cut ever travels. See [the comparison](#how-a-wall-leaves).
- Turning back runs the same fade in reverse from where it stands. A third state waits for the end of the first fade, so one band at most is open.
- Every wall comes back after 0.1 s, or 0.4 s [while the view turns](#any-side). An earlier version waited 1.2 s to hide decisions that changed their mind, and walls then came back too late. The slack is now in the decision, in meters.
- Windows and pillars continue from where their wall stands. They used to appear in one frame when a storey opened.
- From a flight, the rooms around the landing ahead open together with the storey, not one step later.

**The figure.** Its shape shows through whatever still hides it, such as a post in a street or a low wall beside a stair. One mesh and one transparent material compare its depth with the depth drawn before the main pass. It also shows on the grain of a wall that is fading, which that earlier pass leaves out. In the building in use, and for lone columns, this replaces the local dissolve, which left half-erased posts and walls. Only what belongs to no building still opens locally, such as a bridge or a dock, and only when it hides the body. It used to open for the way ahead as well, and left holes in roofs that hid nothing useful.

<a id="any-side"></a>
#### The view from any side

P1.6.2b lets the player turn the camera all the way around the figure. The pivot, the pitch, the lens and the distance stay those of P1.6.2, and the first view is the same. See the [results](../demo/p1-6-2b-results.md).

**One angle for each frame.** `azimuth` owns the side of the camera. It is settled once, before the figure moves. The movement keys, the camera, the decision and the shader then all read it, even halfway through a turn.

```mermaid
flowchart LR
    Input["J, L, K, right drag"] --> Steer["azimuth<br/>applied angle"]
    Steer --> Move["explorer<br/>direction on screen"]
    Move --> Camera["camera<br/>pose around the figure"]
    Steer --> Camera
    Steer -->|"judged angle"| Reveal["reveal<br/>what gives way"]
    Camera --> Reveal
    Reveal --> Veil["veil<br/>only writer of visibility"]
```

**Masses are judged from sectors of 1.5°.** The camera moves by any amount, and a decision for each hundredth of a degree would cost a lot and tremble with the hand. The judged angle follows the camera sector by sector, at most 1.13° behind. A sector holds a quarter of its width past its ends. Every multiple of 45° is the middle of a sector, so the views that the keys lead to are judged from exactly where the camera stands.

**A side has one view.** The slack that keeps walls still while the figure walks makes a decision depend on the one before. Along a turn that would leave traces: after a full circle, hundreds of parts differed. Now the place where the figure stopped keeps its own decision, the *seat*. Each side is decided from the seat, never from the side before it.

```mermaid
flowchart TD
    Walk["The figure moves, or the world changes"] --> Full["Decide from what is shown"]
    Full --> Seat["Seat: place, side, decision"]
    Turn["Only the camera turns"] --> Same{"Side of the seat?"}
    Same -->|yes| Back["Decision of the seat, unchanged"]
    Same -->|no| Judge["Decide this side from the seat"]
    Seat -.-> Same
    Seat -.-> Judge
```

So a turn back, or all the way around, ends with the very same view, whatever the speed, the way and the frame rate. *Example: the figure stands on the second flight of a stair. The wall behind it is whole. From the other side, the same wall hides that flight and is cut 1.8 m above its foot. Back on the first side it is whole again, at the same height.*

**What was seen from another side says nothing.** A wall that was whole behind a flight is no reason to keep it once it stands in front. A former decision counts for a wall only when the camera sees the same face of it, and for a building in front only within 10° of the side it was decided from.

**What comes back while the view turns waits 0.4 s**, instead of 0.1 s. A building that covers the figure for a few degrees only would otherwise leave, return and leave again within half a second. It never delays what has to leave.

**Details end with what holds them, from any side.** Some sides cut buildings that the original one leaves whole. A part whose supports are all gone goes too, even if it was itself to be cut. A detail does not outlast the mass that owns it because a neighbor on another ground still touches it.

**A detail that shared the transition of its wall leaves it when only the wall stays cut.** It used to keep reading the row of that wall until the wall came back.

These parts still depend on the side, on purpose:

- **Which facades are near, and which buildings are in front.** They change as the camera passes the corner of a building. Each one fades where it stands, and no cut travels.
- **The wall between two flights**, once for each side of the wall. When the camera looks along it, both flights lie open.

**Tests.** `cuts.rs` and `stairwell.rs` put the camera on eight sides of every place. `turntable.rs` turns it all the way around, at rest and frame by frame.

**Kept out of the core.** `strate-core` and the districts know nothing of the angle. The decision receives two points and two directions.

<a id="any-distance"></a>
#### The view from any distance

P1.6.2c lets the player go from 55 m to 6 m. See the [results](../demo/p1-6-2c-results.md).

**One number for the whole view.** `zoom` owns the *offset*: the logarithm of the distance over the one of the framing. A single curve gives the distance, the pitch and the place of the figure on screen, so they cannot drift apart. At zero it returns the framing itself, to the last digit.

**What is asked for and what is applied are kept apart.** `zoom` holds what the hand wants. `clearance` may look over an obstacle from higher up, never closer nor higher than the framing. `camera` applies the sum. Decisions about masses read the view that was asked for, never the correction, so the two cannot push one another back and forth.

```mermaid
flowchart LR
    Input["Wheel, middle click"] --> Zoom["zoom<br/>offset asked for"]
    Zoom --> Curve["curve<br/>distance, pitch, composition"]
    Curve --> Reveal["reveal<br/>what gives way"]
    Reveal --> Clearance["clearance<br/>looks over what stays"]
    Curve --> Clearance
    Clearance --> Camera["camera<br/>applied pose"]
    Reveal --> Veil["veil<br/>only writer of visibility"]
```

**Masses are judged from steps of 4 % of the distance**, for the same reasons as the sectors of a turn. Each step is decided from the seat, so zooming in and out ends with the very same view.

<a id="up-close"></a>
#### Up close

The rules of V7 open the city like a model seen from above. Three things they take for granted stop being true near the ground:

| Assumed | At 40° | At 12° |
|---|---|---|
| A wall cut at 1.8 m hides little | It hides 2 m of ground | It hides 8 m, and the legs of the figure |
| What is above the storey in use hides it | True | A ceiling above the camera hides nothing |
| Posts, sills and low walls are thin | They are, on screen | A post 0.7 m wide covers the figure |

`verdict/closeup.rs` corrects the decision for a camera closer than the framing. Every wall, storey and building ends in one of three states:

- **Whole**, when nothing that has to be seen is behind it.
- **Cut**, exactly as V7 says.
- **Gone**, when what V7 leaves of it still hides the figure.

What has to be seen shrinks as the camera comes closer, from the whole room down to the figure and the ground at its feet. The walls furthest from the figure stand again first. No distance is special, so there is no threshold at which the scene changes. From the framing outward the rule does not exist.

- **A wall is one thing.** Parts that touch in one plane form a panel, and it leaves with its posts, sills, lintels and details. A building in front leaves by whole wings. There is no hole that follows the figure.
- **Floors, flights, railings and bridges are left alone.** They keep what V7 decides.
- **A wall that has left needs more to come back** than it needed to leave, and on a stair it answers to the whole flight, not to each step.
- **Foresight.** While a close view turns, the sides it is about to reach are judged as well, and what one of them needs gone stays gone. A delay cannot do that: any delay brings some building back right before it has to leave again. It only ever delays a return.
- **Walls leave in half the time up close.** They cross the figure sooner.

**Tests.** `exposure.rs` measures the share of the figure that walls hide in what the shader receives, without the silhouette. `dolly.rs` zooms at rest and on foot.

#### How a wall leaves

The decision says which state to reach. `transition` holds the way there, and the shader draws it. The look can change without touching the decision. Four were filmed on the same walks:

| Look | What it shows | Verdict |
|---|---|---|
| Sliding cut | The top of the wall travels, with its dark face | Rejected. It reads as a machine moving the wall. |
| Patches, 0.7 m wide, fixed in the world | Clear-cut holes that grow. No grain. | Rejected. Half of a wall over a room looks like camouflage. |
| Patches with a border of grain | The same, softer | Rejected for the same reason |
| **Even grain between two fixed cuts** | The band becomes lighter everywhere at once, like glass | **Chosen** |

`--transition grain|patches|frayed` shows the last three. Alpha blending was left out without a trial: it needs a sorted transparent pass and leaves the depth pass, which ambient occlusion and the shape of the figure both read.

The band opens along the line of sight. A point is gone or not according to the ray that goes through it, so a ray crosses every face of a wall or none, and the inside never shows. Where that ray enters the part that stays, the shader draws its final top. Shadows keep the whole building at all times.

**Rejected: opening along the lines of sight.** A first proposal of P1.6.2 kept every storey and opened masses only on the lines between the eye and the places needed. It changed three times less of the picture, and scripts judged it well. The project owner played it and rejected it: the openings were confusing, and stairs showed many different glitches. What a player reads is a whole room, not the smallest hole that shows its floor.

#### Limits of V7

- The view removes everything above the storey in use, over the whole building. It shows less of the density around it, on purpose.
- A building must declare its envelope. Its levels must have slabs that cover a good part of it.
- Buildings made of one solid block show a large dark face where they are cut. Those in front of the figure now keep their foot, so this face shows more often.
- A storey change fades a large part of the picture for a quarter of a second. The grain can be seen then on bright roofs, at one pixel a cell.
- The pattern of the grain is fixed on the screen. It does not follow the wall while the camera moves.
- On a flight and on the landing at its foot, the landing ahead shows alone before its storey opens.
- Each part has one height, but for a wall [cut in pieces](#walls-between-rooms) beside a stair. A facade 30 m long is lowered as a whole, also where only one end of it is in the way.
- The view cannot show a boundary that the building does not have.
- Up close, railings and flights in front of the figure stay, and its silhouette shows through them.

## Regression protocol

1. **Previously hidden floor.** Start beneath a deck, let it reach shadow-only, then make it active without clearing history. Test the first update and the next 30 frames. Repeat with a partially faded deck, a normal portal crossing and a stage relocation. Assert full opacity, camera visibility and no stale hiding state on every active section.
2. **Foreground coverage.** Walk under the bridge, through the gallery, under the second crossing and into the nave. Include two overlapping roofs, a diagonal beam and a thin rail. Record the player, next landing, closed gate and a background reference. Include a camera turn in inspection followed by F1.
3. **Temporal stability.** Stop, reverse and move diagonally at 30, 60 and 120 Hz. Compare video or consecutive frames during transitions. Check for sudden whole-section changes, seams, sparkling and oscillation at rest. Test 16:9 and 16:10.
4. **Independence.** Replay identical movement with masking off, legacy masking and the new mode. Compare active IDs, positions within tolerance, collision, passage states and revisions. Change view, reset and toggle F4. Verify that inspection and the deliberate foundry cutaway still work.
5. **Masses.** Enter and leave each space. Hesitate at a threshold, turn back during a transition, change the foundry stage, and rebuild the projection. Assert that no shown floor gives way, that nothing is left floating, and that the decision does not depend on the order of the parts.
6. **Walls behind.** Face, leave, and slide along a wall that hides nothing, at a dead end, beside a doorway, and at a closed gate. Assert that it stays whole, and that a wall crossing the line of sight still opens.
7. **Every frame of a walk.** Replay walks at 30, 60, and 120 Hz and judge each frame, not only the pose at the end. Assert that the path shown is the one predicted, that no part opens without hiding the body or its way, and that real obstacles still open in time. The judge must not reuse the rule it checks.
8. **Stairs.** Climb and descend along each wall, not only in the middle of the flights, at 30, 60 and 120 Hz. Read what is drawn from the table sent to the shader. Assert that each storey appears once, the floor in use is whole, the figure is never out of sight, no section jumps or comes and goes, and the wall between two flights is low behind it and at least 1 m above the feet in front of it. Measure what is drawn of the wall, not the height of its cut: a whole wall can still end at the feet. See [climb.rs](../../apps/sandbox/src/climb.rs).
9. **Rest.** Stand still in many places and compare consecutive images pixel by pixel, with one rendering feature removed at a time, and with frames of varying length. Report patches, not a share of the image. Without a GPU, assert that the camera and the figure stop exactly, that no cut lies in a natural top from any walkway, and that systems sharing data have an order.
10. **Cost.** Repeat the [reference measurements](../demo/p1-results.md) with the same build settings, hardware, route and resolution. Report candidates, CPU and GPU timings, frame p95/p99, materials and draw calls where available. Separate shader warm-up and stage edits from steady walking.

Headless tests cover state and ordering. The existing geometric visibility test can miss an opaque pixel in a newly fading section. Review actual frames before accepting V2–V4. If the shader path is unavailable, ship the independent V1 fix and record the remaining visual work explicitly.

### Isolating flicker

The [P1.6.1 study](../demo/p1-6-1-results.md) followed these steps. Test depth conflicts, shadows, ambient occlusion, timing and changing mask decisions independently on each new case.

1. **Save the view** with F12 at the reported spot. The [report](../../README.md#report-a-defect) holds the state, the walk into the pose, and the machine. Replay it first in the game, and read whether it is faithful.
2. **Look at rest.** Run [`--still`](../../apps/sandbox/src/still.rs) with the report, then on the reference views, then with `--everywhere`. A pixel counts beyond four levels in any color channel between two of 24 consecutive images. Report the largest cluster, its position and its amplitude. The number of images that differ tells a surface without an owner from a single event.
3. **Vary time.** Compare `hybrid` with `hybrid-uneven`. A fixed frame time hides whatever depends on the duration of a frame.
4. **Remove one feature.** Compare each variant with the one that differs by that feature only: `hybrid-no-shadows` and `hybrid-no-ssao` with `hybrid`, `no-shadows` and `no-ssao` with `off`, `no-prepass` with `no-ssao`. Then compare the default with `--any-order`: what only that option brings back is made of surfaces at one depth.
5. **Look in motion.** Run [`--sweep`](../../apps/sandbox/src/sweep.rs). Two passes of the same walk must give the same images. Pixels that go back and forth while the camera creeps shimmer.
6. **Find the parts.** Both studies name the parts under a cluster, as drawn after cuts and [joints](../../apps/sandbox/src/joints.rs), and say when two share a plane. This is a lead. A ray cannot tell which fragment wins.
7. **Run one process** for the final figures. Several at once compete for the GPU, and ambient occlusion then changes a few pixels by itself.

Keep a failing test or replay for each confirmed cause. Compare identical traces before and after the change, at rest and in motion. Preserve supports, collisions, logical geometry and walkable elevations. Track draw calls and frame times.

### Reading a stair in motion

P1.6.2 asks two independent questions on each transition. What still hides a needed surface? What disappeared even though it helped explain the space? Mark reference regions by hand on matched frames so the visibility algorithm does not grade itself.

| Moment | Must remain readable | Failure to look for |
|---|---|---|
| Approach | Feet, first treads, direction of travel | A foreground slab remains across the flight. |
| Turn at a half-landing | Current footing, last landing and next flight | The view opens another storey or erases the stair enclosure. |
| Stop and reverse | Return path and stable surroundings | A rear wall dissolves on approach or cuts alternate after stopping. |
| Exit beside a closed door | Threshold, closure, alternate path and distant landmark | The closed route looks usable or a whole neighboring block vanishes. |

A large foreground mass may need to leave the view completely. Compare the smallest cut that exposes the relevant space with removing that mass. Preserve unaffected neighbors and the visible depth of the street. Measure the extra usable view gained from local dissolve with all other decisions held fixed. Keep it only where it improves the walk. Record a side-by-side clip and the reasons for each changed mass.

## Outcome

V1–V4 and V6 live in the sandbox. V5 adds two modules to `strate-core` and a list of spaces to the district. No part, floor, or route moved. These choices refine the decision above.

| Topic | Choice | Reason |
|---|---|---|
| Shape of the opening | A union of tapered capsules in world space around the body, the way ahead, and nearby thresholds | Radii in meters need no projection, bend around a landing, and never leave reachable ground |
| "In front" | Closer to the camera **in plan** than the protected point, and at least 0.5 m above its ground | At a 40° pitch, the top of a wall behind the figure is nearer to the camera than its feet. Camera depth alone would open it. |
| What cannot hide a target | A part with one face that has both the eye and the target in front | Depth in plan alone opened walls behind the figure, because the way ahead runs along them. This test is exact for a box and costs a few products per target. |
| Path on screen | Exactly the predicted one. Only its openness changes over time. | A path shifted or blended to look smooth went through the wall that stops the body, and opened it. |
| Right to open | A part within 0.45 m of a line of sight to the body, now or shortly, or to the way ahead. It keeps that right up to 0.75 m. | The soft rim of an opening reaches parts that hide nothing. The rim shapes an opening, it does not justify one. |
| Shared planes | Found from the shapes, then one part is drawn a few millimeters proud | Flush faces have no owner, so they flicker at rest and crawl in motion. The logical shapes stay exact. |
| Cut planes | A cut stops 6 mm under any natural top it would share a plane with | Floors, sills and ledges share round heights, and cuts follow the floor in view. Joints are settled before any cut exists. |
| Draw order | Fixed. Instances are culled on the CPU, not on the GPU. | Two surfaces that cross are exactly as far at a few pixels. GPU culling lists instances in the order its threads finish, so these pixels blinked. A fixed order alone would leave a pattern on shared planes, which is why these still get an owner. P1.5 had rejected it before [this evidence](../demo/p1-6-1-results.md#pixels-exactly-as-far-on-two-surfaces). |
| Rest | The camera and the figure end exactly where they aim | An interpolation never arrives when frames vary in length. It kept trembling by a few micrometers, enough to change edges. |
| State of a section | One mask buffer for the scene, a few bits in the `MeshTag` of each section | No material per section and no extra draw state |
| Depth prepass | Leaves out every fragment that is open at all. The color pass draws the grain. | Ambient occlusion would read near and far pixels side by side and darken the whole band. The grain uses its own normal and the occlusion of an open plane. |
| Shadows | Shadow maps run no fragment stage for opaque sections | Whole buildings keep casting their shadow |
| Slender parts | Rails never open. Beams and posts open for the body only. | A narrow beam hides no route. Opening parapets along the way ahead erased the edge of the bridge. |
| Grain | Static blue noise in screen space, 64 × 64 | Even at every coverage and still when the view is still |
| Section of a mass | Vertices clamped to a plane, instead of discarded fragments with caps | A discard shows the inside of a box, and a cap needs a second pass |
| Shadows of removed masses | Kept | The light in a room does not change when its roof leaves the view. The interior stays as dark as it really is. |
| Docks and bridges | Never removed | Hiding the East Dock exposed the structure below it and revealed nothing |

F9 cycles through the hybrid mode, the dissolve alone, and the P1 hiding. F4 turns everything off. `--occlusion` selects a mode for scripted runs. The older modes stay for comparisons.

### Rejected options

- **A wider dissolve.** It erases more of the building and still shows no edge to the room.
- **One horizontal cut for the whole view.** It cannot follow stairs or two levels, and it opens unrelated rooms.
- **A material or an entity for each building.** The table gives the same control with 17 materials in total.
- **Hiding whole owners.** A megastructure would vanish because of one wing.
- **A smaller radius or less noise.** It would weaken every justified opening and still touch parts that hide nothing.
- **Smoothing the points of the path.** Any average of two valid paths can lie inside a wall.

### Limits

- Spaces are declared by hand. A place without one is treated as open ground.
- Envelopes are declared by hand too. Upper storeys of a building without one are judged mass by mass.
- Structure above a tall hall leaves the view with its roof. A player on the floor of the hall does not see what spans it.
- The table holds 511 masses at once. Beyond that, a mass stays whole. The busiest place in the district is covered by a test.
- The search is limited to what lies between the eye and the area, so its cost follows local density, not the size of the city. Two layouts have been measured.
