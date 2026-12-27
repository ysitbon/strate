# ADR-0003 — Player visibility in layered spaces

**Status** — V1–V6 accepted and implemented in P1.5. P1.6 added [declared buildings](#declared-buildings). P1.6.2 proposes [V7](#v7-open-along-the-lines-of-sight), which opens masses exactly along the lines of sight to the places a person needs. It is the default in the sandbox and waits for the visual acceptance of the project owner. It replaces V3, V6 and declared buildings, which stay available for comparison under F9. V1, V2 and V5 still apply. See the [P1.5](../demo/p1-5-results.md), [P1.6](../demo/p1-6-results.md) and [P1.6.2 results](../demo/p1-6-2-results.md). Extends A02, A04, A05 and A10 of [ADR-0001](ADR-0001-STRATE.md). Applies to the player camera in the sandbox. Inspection and explicit diagnostic cutaways have their own controls.

## Problem observed in P1

A floor can remain transparent just as the player steps onto it. Large roofs sometimes fill the foreground even when the figure is visible. Whole sections pop out instead of revealing a local opening. See the [second crossing](../demo/captures/second-crossing.jpg) and [gallery](../demo/captures/gallery.jpg).

- In [occlusion.rs](../../apps/sandbox/src/occlusion.rs), `own_floor` prevents new hiding. A previously hidden section still passes through `fade` with a 250 ms hold and a 200 ms return. At 4.3 m/s the player can travel almost two meters before full recovery.
- Three body samples and one point 1.5 m ahead can miss the next landing. That fourth point uses the current foot elevation, even on stairs.
- [display.rs](../../apps/sandbox/src/display.rs) quantizes a 100 ms fade-out to a handful of material states. [projection.rs](../../apps/sandbox/src/projection.rs) splits geometry into sections with a 5 m target. Hiding an entire section can remove a large part of the street.

## Decision

Movement owns the active surface. The renderer protects it immediately. It then shows the **space** around the figure: the room it stands in, the rooms it is about to enter, and the ground nearby. Whole masses that hide this space leave the view or are cut. A local dissolve opens what remains.

**Revised after the first review.** V3 favored a local dissolve everywhere. It kept the figure in sight, but a player saw a room through a hole in its roof and could not read its shape, its exits, or its size. A wider hole has the same flaw. The dissolve is now the last resort, for bridges, docks, beams, and edges.

The sections below up to V6 record how this decision was built. **V7 changes what gives way**: a mass is no longer removed or cut as a whole, and the local dissolve is gone from the default view.

### Priorities

Of V1–V6. [V7](#v7-open-along-the-lines-of-sight) keeps rules 1, 2 and 6 and replaces the others.

Each rule outranks the ones below it.

| | Rule | Applied by |
|---|---|---|
| 1 | The floor in use is drawn in full, at once | `veil`, which ignores every other decision for that floor |
| 2 | Closed gates stay visible, and count among the points to reveal | `focus`, `verdict` |
| 3 | The occupied space is shown whole, and the next one near its doorway | `focus` |
| 4 | Masses that hide it are removed or cut | `verdict`, `reveal` |
| 5 | What still hides the body or the way ahead opens locally | `region`, `evidence`, `veil` |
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
| Camera | Keep 45° azimuth and 40° pitch initially. Compare framing only after V1–V3. |

If a wall sweeps across the player faster than it fades, anticipate its entry or accelerate the small inner opening. Keep peripheral changes gradual. Never delay restoration of active ground to smooth the image.

### V5. Describe spaces and supports

Two generic relations live in `strate-core`. Neither knows about a camera.

- **Space.** A named set of floors, an outline in plan, and a clear height. Openings come from the portals. This is the smallest description that answers "what is this room". It is also the volume that a later interior generator would fill. The district declares its spaces in [spaces.rs](../../demos/district/src/spaces.rs). A large or bent place is several spaces side by side.
- **Assembly.** Which parts rest on which, and which mass each rail, pilaster, or bracket belongs to. It is derived from the structure and answers one question for the view: what would be left in the air?

Both serve other uses, such as finding the room under a point or listing what a demolition affects.

### V6. Remove and cut masses

**What to show.** The occupied space counts whole. The space behind an open doorway joins it from 3.5 m away and leaves at 4.5 m. Open ground counts up to 8 m along connected floors. Each area becomes at most 64 points: its floor, its walls, the stout columns around it, its doorways, and its closed gates.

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

**Over time.** One row in a shared table describes one mass. All its sections read the same row, so a building moves as one. A mass comes back only when it hides less than half of the threshold. Transitions run both ways from wherever they stand: 0.35 s to leave, 0.35 s of delay, and 0.5 s to return.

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

### V7. Open along the lines of sight

Added in P1.6.2. The [playtest of P1.6](../demo/p1-6-results.md#manual-playtest) showed what V6 costs in a dense city. Hiding a storey hides everything above it over the whole building. Half the street disappears to show one landing, and the next landing changes the picture again.

**A mass opens only where it stands between the eye and a place that a person needs.** Everything else of the same mass stays: the storeys above, the street side, the silhouette, the foot.

A **place** is the room above one floor. It has an outline in plan, a base that may slope, and a height. The figure has one of its own, 2 m wide.

```text
        eye
          \  \
   ________\__\_____         stays: roofs and storeys that the lines miss
  |         \  \    |
  |          \  \   |        opens: the part of the mass that the lines cross
  |___________\  \__|
                \  \
        +--------\--\--+
        |  place  o     |     the room above the floor in use
        +---------------+
  ______|               |___  stays: the foot of the walls around the place
```

```mermaid
flowchart LR
    Feet["Feet and open portals"] --> Places["Places: rooms above floors"]
    Places --> Lines["Sightlines: who hides what"]
    Structure["Parts, owners, details"] --> Lines
    Eye["Camera"] --> Lines
    Lines --> Apertures["Apertures: rows and transitions"]
    Apertures --> Veil["Veil: one tag per section"]
    Floor["Floor in use"] --> Veil
    Veil --> Shader["Shader: cut along the lines"]
    Lines --> Reasons["Reasons: report, captures, view V"]
```

| Boundary | Module | Knows |
|---|---|---|
| Shape of a volume and what stands before it | `strate-core::prism` | Points and boxes. No camera, no building |
| Places to show | `places` | Walkable map and spaces. No camera |
| What opens for which place, and why | `sightlines` | Structure and eye. No time, no renderer. The only authority |
| Transitions, table, identities | `apertures` | Time. Decides nothing |
| Final tag of a section | `veil` | The floor in use comes first, as in V1 |
| Pixels | `dissolve.wesl` | The table |

**Which places.** Walk from the feet through open portals, along slopes and stairs, for 5 m. Each floor met on the way is a place. A closed gate ends the walk, so what lies behind it is never revealed. A flight, its landing and the next flight are three places that follow each other: climbing adds one at the front and drops one at the back. There is no storey, and no level at which the picture changes.

**What opens.** The rule names no building and assumes no regular floor.

| Case | Decision | Example |
|---|---|---|
| Parts of one owner hide 6 % or more of a place | They open together, for that place only | Front of the residence before the landing |
| They hide half of a doorway that leads out of a room in view, on a side that faces the camera | They open together, even if they hide no ground | Gallery above the way from the hall to the stairs |
| They hide a fifth of the figure or of the ground around its feet | They open for the figure | Bridge deck over the lane |
| Floor in use, or a few steps away | Stays. Opens for the figure alone | Next flight above the landing |
| Wall along the far side of the floor in use, with no way through that side | Stays, whatever it hides | Wall between two flights, on the flight nearer the camera |
| Rail or parapet below the waist | Stays | Edge of the belvedere |
| Lone column | Stays whole. Opens for the figure, or when it hides a fifth of the ground underfoot | Viaduct pillars, crane mast |
| Beam | Goes with its owner, or it would hang in the opening | Truss under the roof of the nave |
| Wall that touches the place | Keeps its foot, 0.8 m in a room and 0.3 m in the open | Near wall of the hall |
| Everything else | Stays | A tower keeps its top and its base |

**Ways out.** Ground alone is not enough to understand a room. A gallery can hang in front of a far wall, leave the whole floor in sight, and hide the only door. So each open portal that leads out of a room counts by itself, between the knees and the head of a person. A doorway near the camera is seen from its back and does not count.

```text
  wall                              eye
   |                            .
   |                       .
   |  gallery      [P] .
   |===============[P]             The parapet P hides no ground,
   |           .   [P]             but it stands on the line from
   |      .                        the eye to the door.
  door
   |______________________________
     corridor     hall, all its ground in sight
```

**A wall between two flights.** The same wall plays two parts. The project owner asked for this rule.

```text
   camera on this side                  camera on this side
        |                                    |
   [ flight ]                           [ flight o ]   the figure is in front:
   ==========  open                     ============   the wall stays
   [ flight o ]  the figure is behind   [ flight ]
```

Climbing behind it, the figure needs it open. Climbing in front of it, the wall closes the back of the stair, and opening it would only show the flight on the other side. On a landing it opens for the next flight, because the way leads there. A flight takes 0.7 s to climb, so the rule also reads the floor that the figure is about to step on, and the wall closes as fast as it opens. The rule reads the outline of the floor, its portals and the side of the camera. It knows nothing of stairs, so it also holds for a gallery along a wall.

**How a pixel is cut.** The shader extends the line from the eye through the fragment. If it enters the volume of an open place farther on, the fragment is dropped. The test is exact and gives the same answer for every surface on one line of sight. So no cut shows the inside of a wall and no cap is needed. A dark line of constant width marks the edge. Nothing is drawn as grain.

**Before it is needed.** The figure walks 1.1 m while an opening is decided and grows. A mass that will hide most of the figure within that distance opens now. Without this, it walks behind each post of a street before the post opens.

**Over time.** Each opening grows from the floor up in 0.22 s and closes the same way in 0.38 s. It reverses from where it stands. What has opened stays open while it still hides any of the place, then 1.2 s more while the place is in reach. That costs nothing: an opening that hides nothing does not show.

**Partial cut or full removal.** V6 is the full removal. Over the 39 reference poses, it changes 53 % of the picture on average, and V7 15 %. The ground within a few steps shows a little less with V7, 91 % instead of 95 %, because columns and overlapping flights stay. A large foreground building can still disappear completely: that is what happens when it lies entirely on the lines of sight. The [measurements](../demo/p1-6-2-results.md#full-removal-or-partial-cut) compare both, place by place.

**Costs.** One decision for each 0.2 m of movement. Its work follows what lies between the eye and the places, not the size of the city: a fixture with 500 more towers gives the same decision from the same candidates.

**Later kinds of traversal.** An irregular stair or a ramp is already a sloping floor. A lift, a ladder or a moving platform needs an entry in `places`: a volume to show and a way to reach it. Nothing else depends on how the figure moves.

#### Alternatives compared

| Alternative | Result |
|---|---|
| Whole masses, as in V6 | Shows the room, loses the city around it |
| Horizontal cut that follows the figure instead of the storey | Removes the abrupt change between storeys, still removes the whole top of the building |
| One sloping plane through the view | Opens unrelated rooms on both sides, and fails with two levels |
| A halo that widens on demand | Its soft edge eats rails and decks that hide nothing, and gives no shape to the room |
| Cutting columns at the edge of each place | They fall into pieces that stand on nothing. Tried, seen on the captures, dropped |

#### Limits of V7

- A place is convex and has at most 12 sides. A bent room is several places, as before.
- A lone column can hide part of the street until the figure walks behind it.
- Where a deck opens, its beams open too, so a column below may end in the open.
- The table holds 16 places and 511 masses. What finds no room stays whole. A test stands on every floor of both layouts, at every stage, and finds less than three quarters of the first in use and a quarter of the second.
- A wall between two flights closes and opens once for each storey, since the figure passes in front of it, then behind.
- The first meter above a floor in use is not opened for the way ahead. Two flights that overlap closely hide a part of each other, as they do in reality.

## Regression protocol

1. **Previously hidden floor.** Start beneath a deck, let it reach shadow-only, then make it active without clearing history. Test the first update and the next 30 frames. Repeat with a partially faded deck, a normal portal crossing and a stage relocation. Assert full opacity, camera visibility and no stale hiding state on every active section.
2. **Foreground coverage.** Walk under the bridge, through the gallery, under the second crossing and into the nave. Include two overlapping roofs, a diagonal beam and a thin rail. Record the player, next landing, closed gate and a background reference. Include a camera turn in inspection followed by F1.
3. **Temporal stability.** Stop, reverse and move diagonally at 30, 60 and 120 Hz. Compare video or consecutive frames during transitions. Check for sudden whole-section changes, seams, sparkling and oscillation at rest. Test 16:9 and 16:10.
4. **Independence.** Replay identical movement with masking off, legacy masking and the new mode. Compare active IDs, positions within tolerance, collision, passage states and revisions. Change view, reset and toggle F4. Verify that inspection and the deliberate foundry cutaway still work.
5. **Masses.** Enter and leave each space. Hesitate at a threshold, turn back during a transition, change the foundry stage, and rebuild the projection. Assert that no shown floor gives way, that nothing is left floating, and that the decision does not depend on the order of the parts.
6. **Walls behind.** Face, leave, and slide along a wall that hides nothing, at a dead end, beside a doorway, and at a closed gate. Assert that it stays whole, and that a wall crossing the line of sight still opens.
7. **Every frame of a walk.** Replay walks at 30, 60, and 120 Hz and judge each frame, not only the pose at the end. Assert that the path shown is the one predicted, that no part opens without hiding the body or its way, and that real obstacles still open in time. The judge must not reuse the rule it checks.
8. **Rest.** Stand still in many places and compare consecutive images pixel by pixel, with one rendering feature removed at a time, and with frames of varying length. Report patches, not a share of the image. Without a GPU, assert that the camera and the figure stop exactly, that no cut lies in a natural top from any walkway, and that systems sharing data have an order.
9. **Cost.** Repeat the [reference measurements](../demo/p1-results.md) with the same build settings, hardware, route and resolution. Report candidates, CPU and GPU timings, frame p95/p99, materials and draw calls where available. Separate shader warm-up and stage edits from steady walking.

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

The walks of `strides.rs` and the poses of `witness.rs` apply this table. Both read the picture from the tags and the table sent to the shader, never from the decision. P1.6.2 asks two independent questions on each transition. What still hides a needed surface? What disappeared even though it helped explain the space? Mark reference regions by hand on matched frames so the visibility algorithm does not grade itself.

| Moment | Must remain readable | Failure to look for |
|---|---|---|
| Approach | Feet, first treads, direction of travel | A foreground slab remains across the flight. |
| Turn at a half-landing | Current footing, last landing and next flight | The view opens another storey or erases the stair enclosure. |
| Stop and reverse | Return path and stable surroundings | A rear wall dissolves on approach or cuts alternate after stopping. |
| Exit beside a closed door | Threshold, closure, alternate path and distant landmark | The closed route looks usable or a whole neighboring block vanishes. |

A large foreground mass may need to leave the view completely. Compare the smallest cut that exposes the relevant space with removing that mass. Preserve unaffected neighbors and the visible depth of the street. Measure the extra usable view gained from local dissolve with all other decisions held fixed. Keep it only where it improves the walk. Record a side-by-side clip and the reasons for each changed mass.

For V7, add small worlds to `quarters.rs` when a district lacks a configuration. It holds a tower of any height, a building over a street, a sloping street, stacked flights, a bridge, a closed gate and a city of 500 towers.

## Outcome

This table describes V1–V6, the hybrid mode. V1–V4 and V6 live in the sandbox. V5 adds two modules to `strate-core` and a list of spaces to the district. No part, floor, or route moved. These choices refine the decision above.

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

F9 cycles through the lines of sight (V7), the hybrid mode (V6), the same cuts without the local dissolve, the dissolve alone, and the P1 hiding. F4 turns everything off. `--occlusion` selects a mode for scripted runs. The older modes stay for comparisons.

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
