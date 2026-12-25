# STRATE district demo — Docks of the Absent

**V4 · Playable prototype plan for Rust and Bevy**

**Reference edition.** Keep this layout, its coordinates and tests for P0–P1 regression checks. Follow [V5](plan-v5.md) for all work after the first playable review, including the revised path to P2. V4 camera values are the baseline for comparison.

Trantor is a temporary codename for this demo only. All district names, coordinates, and local rules belong to the example. The reusable engine is STRATE.

Start with P0 and P1. Running `cargo run` should make the first crossing playable in P0. P1 connects the routes in the Three Thresholds block and adds four stages of the foundry. Review P1 visually before starting procedural variants in P2.

**What are we testing?** Is it already fun to find your way, pass under a road, and rediscover it higher up, with no textures, furniture, or inhabitants? A glimpse of another passage should make the player want to find its entrance.

[ADR-0001](../adr/ADR-0001-STRATE.md) governs implementation boundaries and performance criteria. This plan defines the places and routes. Use the ADR to resolve implementation conflicts. Rust and Bevy let us test vertical movement now. The final renderer remains open. All proposed values are tunable.

## 1. The first walk

At the first junction, the player can climb to a dock or slip into an alley. A few steps down, the underside of a long bridge comes into view. Supports narrow the passage. Two turns lead under a second road, then up behind the facades. On the dock, the player realizes they have reached the deck they saw from below. Halfway across, they recognize their street eight meters down. An open nave on the far side serves as a landmark and offers another way back.

Use *The Ascent* as a reference for the rhythm of movement across elevations. Design an original layout. Let the street climb, branch, narrow, pass indoors, and open onto a drop. Leave quiet stretches for the eye to rest. Avoid repeating three flat platforms with a single stairway between each pair.

| Experience | Spatial design | Visible failure |
|---|---|---|
| Density | Frame two routes and a deeply recessed facade at different heights | An arena ringed by towers |
| A readable maze | Several viable paths, a short detour, and a familiar landmark seen from a new angle | The player returns to the same corridor without recognizing it |
| Depth | See under a deck, follow a support down, and rediscover the lower path | Only the facades convey height |
| Continuity | Stairs, slopes, thresholds, and covered streets share one coordinate system | A teleport, transition fade, or sudden jump in elevation |
| Plausibility | Trace the supports from a deck to the main structure | A landing floats or a beam cuts through a doorway |

## 2. Inspect the 3D model

Open [district.html](district.html) locally in a modern browser. It runs without a server. The Rust prototype will run independently.

- **District** shows how buildings meet. Drag to rotate. Zoom with the wheel or the buttons. Lower the camera as far as possible to examine the skyline from the edge of the block.
- **Foundry** frames the west street and hides some foreground geometry. Compare stages 01 through 04 from one angle. Look for the removed floors and the reused bay. Choose **Eras** to color additions by period. Cut remnants appear in vermilion. Walkable floors stay light throughout.
- **Player** follows a 1.80 m figure. Try **Both Crossings**, **Toll House**, **Step Street**, **Pump Passage**, **District Loop**, and **Great Bridge**. **Route** draws the path even behind obstacles. Turn it off to judge wayfinding.
- **Variant** changes selected buildings and rooftop additions. The routes stay fixed to make silhouettes comparable. The four stages follow a deterministic, authored history of the foundry. The HTML model uses simplified geometry and guided movement. In Rust, allow free movement and test openings across their full width.

Section 5.1 defines connections and paths. Section 5.2 defines how structures change. The HTML illustrates scale and visual intent. When references disagree, preserve playable clearance and adjust the buildings. Keep the HTML renderer outside the Rust dependency graph.

## 3. Technical choices and setup

- Use stable Rust, edition 2024 for new packages, and **Bevy 0.20** as the initial reference. Keep an existing compatible pin. Check examples from the matching tag before using an API. Commit the application’s `Cargo.lock`.
- For the first graphical run on Windows, prefer the native MSVC toolchain. Keep Windows and WSL build directories separate and record the target tested.
- Start a fresh project with the three packages below. Preserve equivalent boundaries in existing projects. P0 and P1 need no editor, external physics engine, Blender import, server, or streaming system. Reuse an existing reliable controller if available.
- Use standard 3D rendering, solid matte materials, angled sunlight with shadows, and enough ambient light to see the undersides of decks. Share unit cubes and materials. A solid slope can be a prism. For a tilted cube, align the top face with the intended segment and offset the center half a thickness below it along the local normal. Use clean vertical joints at landings.
- Skip detailed scenery, rain, dramatic post-processing, NPCs, simulation, weapons, inventory, sound, and cutscenes. Launch directly into the scene.

Place this manifest at the root of a new workspace. The sandbox’s only executable is the default entry point.

```toml
[workspace]
members = ["crates/strate-core", "demos/district", "apps/sandbox"]
default-members = ["apps/sandbox"]
resolver = "3"

[workspace.package]
version = "0.1.0"
edition = "2024"
publish = false

[workspace.dependencies]
strate-core = { path = "crates/strate-core" }
district-demo = { path = "demos/district" }
bevy = "0.20"
```

In each child manifest, set `[package]` to use the name below with `version.workspace = true`, `edition.workspace = true`, and `publish.workspace = true`. Declare only the dependencies used in `[dependencies]`, for example `strate-core.workspace = true`.

| Path | Cargo name | Entry point | Initial workspace dependencies |
|---|---|---|---|
| `crates/strate-core` | `strate-core` | `src/lib.rs` | None |
| `demos/district` | `district-demo` | `src/lib.rs` | `strate-core` |
| `apps/sandbox` | `strate-sandbox` | `src/main.rs` | `strate-core`, `district-demo`, `bevy` |

Run these commands from the root for P0 and P1. Show the first crossing before building a benchmark suite.

```sh
cargo run
cargo test -p strate-core -p district-demo
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo run --release
```

Add and test generation arguments in P2 only.

```sh
cargo run -- --seed 42 --layout reference
cargo run -- --seed 42 --layout dense
```

## 4. Camera and scale

| Parameter | Initial value |
|---|---|
| Space | Right-handed, Y up, XZ ground plane, 1 unit = 1 m |
| Player camera | Perspective, 45° azimuth, 40° below horizontal, 28° vertical field of view |
| Player | Simple 1.80 m figure, movement radius 0.35 m, origin at the feet |
| Target | Mid-body, vertical offset 0.90 m |
| Distance | About 30.7 m for an upright 3D figure occupying roughly 9% of screen height |
| Speed | 4.3 m/s, slow walk at 2 m/s with Shift |
| Drop | Reference floor at −48 m with distant masses at varying depths |

Start with a distance of approximately `1.8 × cos(40°) / (2 × tan(14°) × 0.09)`. Project feet and head onto the screen and adjust **distance** as needed. Repeat for any future camera-facing sprite. Test at 16:9 and 16:10. Preserve the subtle perspective.

- Place the camera on the +X, +Z side. Lock its orientation during play. Project its forward and right axes onto XZ, normalize them, and normalize diagonal input. Support physical WASD positions (ZQSD on French keyboards) and arrow keys.
- Smooth camera tracking with a frame-rate-independent time constant, initially about 0.12 s. Follow the continuous slope beneath visible steps. Never smooth collisions through a ceiling.
- Provide a separate free inspection camera. F1 restores the exact player framing. Inspection never moves the player. Keep the last valid position for the return.

## 5. Reproducible geometry

Positions are **centers of walkable surfaces** in meters, ordered `[x, y, z]`. Elevation refers to the top face. The first prototype fits in a sector roughly 80 m across. Distant scenery and silhouettes can extend beyond it.

| Point | Coordinates | Shape and function |
|---|---|---|
| A | [22, 0, 22] | Lower Plaza, 12 × 12 m. Start of the street, house, and alley routes |
| B | [−22, 6, 22] | West Dock, 12 × 12 m. Entrance to the Great Bridge |
| C | [−22, 12, −22] | Upper Nave, 12 × 12 m. Four pillars and an 8 m ceiling |
| D | [22, 6, −22] | East Dock, 12 × 12 m. Junction of the alley, ramp, and bridge |
| Belfry | [−33, 0, −32] | Open-topped tower near C. Vertical landmark reaching +40 m |

The polylines below define centerlines. Letters refer to the table. Clip segments at landing edges. Use the **remaining** horizontal distance for each ascent.

```text
Lower alley · 3 m wide
A → [12,0,12] → [12,0,5] → [3,-2,5] → [3,-2,-10]
  → [12,-2,-10] → [12,-2,-26] → [4,0,-26] → [4,2,-33]
  → [22,6,-33] → D

Great Bridge · 3.8 m wide
B → D

Outer loop · 3.6 to 4 m wide
A → [10,0,22] → [10,2,30] → [1,2,30] → [1,4,22] → B
B → [-22,6,12] → [-26,6,12] → [-26,9,-2] → [-22,9,-2] → C
C → [-12,12,-22] → [12,6,-22] → D
D → [22,6,-12] → [22,3,0] → [22,0,12] → A
```

**First crossing** — At X = 3, Z = −3, the lower path is at −2 m and the deck at +6 m. The 8 m difference includes the deck and truss depth. Keep the route underneath clear. There is no vertical link here.

**Second crossing** — At X = 12, Z = −22, the lower path stays at −2 m beneath the start of the ramp at +6 m. Clear the beams before starting the climb. Both bridges overlook the same low route from different directions.

### Assembly

1. Build horizontal landings at corners first. Use squares as wide as the route except at the four plazas. Clip segments against the actual plaza outline. For diagonals, intersect the path strip with the polygon. Triangulate leftover wedges. Avoid overlapping coplanar faces.
2. Reserve clearance along every route before placing buildings. Aim for at least 2.6 m of headroom and 2.2 m of clear alley width. These are game design targets. Check the full body envelope around corners.
3. Use ramps for gentle grades and stairs for steeper climbs. Aim for 0.16 to 0.18 m risers and treads at least 0.28 m deep. Extend the flight or add a switchback landing when space runs short. Set `n = ceil(abs(dy) / 0.18)` and divide the rise evenly. Use a continuous collision slope.
   - Keep the switchback at Z = −33. Two 1.5 m half-landings leave 4 m of run for a 2 m rise in 12 steps.
4. Size the deck and supports for visual plausibility. Ordinary slabs are about 0.45 to 0.75 m thick. Add two braced side trusses 3 to 4 m deep on the main span. Seat their ends on abutments tied into large vertical cores. Support secondary steps and landings with brackets or piers. Keep the central shaft open.
5. Place a portal frame around [12, 0, 9] and a covered passage in the nave. Provide two real thresholds and clear space under each roof. Use jambs and a lintel around openings. Remove any invisible solid wall.
6. Build around the voids. Use tight bays, overhangs, and recesses at lower elevations. Gradually increase spacing and terrace depth with height. Carry some cores across several elevations. Avoid changing every building at one height.

These checks assess spatial consistency and visual plausibility. They do not model structural strength.

### 5.1 · Three Thresholds block — P1 priority

**Design the journey through an inhabited block.** An arcade leads to a street, a courtyard serves several stairs, and an interior landing opens onto a public terrace. Let the player switch routes midway. Buildings lean on one another, share walls, and incorporate circulation. Save the long crossing over open space for a single memorable moment.

Start P1 with A–D. Temporarily isolate this area so there is no detour via B or C. Keep the Great Bridge above the alley so the upper level stays visible.

| A → D | Entrance visible from the plaza | Experience along the way | Arrival at D |
|---|---|---|---|
| Step Street | Broad steps between two plinths | Two direct flights, a small plaza at +3 m, city views | Head-on via the main stairs |
| Toll House | Recessed doorway on one side of the plaza | Walk-through hall, interior stairs, gallery overlooking the street, courtyard, second stairwell | Side loggia at +6 m |
| Pump Passage | Narrow, angled delivery ramp | Alley at −2 m, two underpasses, climb behind the facades | Loading yard behind the dock |

Open all three exits in P1. An overhang can cover part of the street. Run the alley along solid foundations and through a hollow service room. Wrap the house around its courtyard as one inhabited mass. Cut real openings toward both other routes. Give the interior walls and ceilings so it feels enclosed.

#### Paths and cross-connections

Use these coordinates alongside the centerlines in section 5. They mark landing centers. Keep the corrected alley switchback at Z = −33. Insert explicit junction nodes into the surfaces they connect.

```text
Step Street · replaces the original A–D segment
A → R0 [22,0,12] → R3 [22,3,0] → R6 [22,6,-12] → D

Toll House · east of the plaza
A → H0 [33,0,22] → [33,0,11] → [39,0,11] → [39,3,0]
  → H3 [33,3,0] → [33,3,-11] → [39,3,-11] → [39,6,-22] → D

Pump Passage · additional nodes in the alley
A → V0 [12,0,12] → [12,0,5] → [3,-2,5] → [3,-2,-10]
  → [12,-2,-10] → [12,-2,-26] → [4,0,-26] → [4,2,-33]
  → [22,6,-33] → D

T0 · V0 ↔ R0 · porch under a building, 10 m long, floor at 0 m
T3 · R3 ↔ H3 · covered shopping gallery, 11 m long, floor at +3 m
```

- **T0** offers a second exit near the alley entrance. Replace any obstruction or old pillar with two offset jambs. The first steps should be visible in the distance from the porch.
- **T3** connects the middle street landing directly to the house. Cut a threshold in the wall at X = 28, provide 2.4 m of clear width, and open a view down onto the street. Let players enter halfway up and exit above or below.
- From A, try **V0 → T0 → R0 → R3 → T3 → H3 → D**. This route visits all three settings without backtracking. In reverse, the view toward the porch should reveal the coming descent.
- Keep [3,−2,−3] and [12,−2,−22] vertically disconnected. Overlap in projection never creates a doorway.
- The house spans approximately X = 28 to 44, Z = −27 to +27. Arrange two adjoining wings around an open courtyard. Give walls depth, reserve stairwells, and divide ceilings into bays for camera occlusion. Move any overlapping background buildings farther east. Leave rooms and courtyards empty in the prototype.
- Reserve 4 × 4 m for each street landing. Between R0 and R3, then R3 and R6, the 8 m clear run allows 17 steps rising 3 m in total, with a rest landing if needed. Inside the house, reserve 3 × 3 m landings and two flights each rising 3 m. Keep doorways level. A playable portal requires a shared edge interval of positive width. A single shared vertex is insufficient.

#### Connectivity contract

For block tests, collapse unbranched chains into edges. Retain A, D, V0, R0, R3, and H3. The reduced graph has six vertices and nine bidirectional edges. Its independent cycle count is 9 − 6 + 1 = 4. This count applies only to the isolated block.

1. Establish three A–D routes with no shared intermediate vertices. Each must work alone with the other two route families and both cross-connections closed. A shared strip of sidewalk does not count as a second route.
2. Close and restore each edge in turn. All six nodes must remain connected. Closing both cross-connections together must preserve the three base routes. With both open, close the street between R3 and R6 and verify that the player reaches D through H3 without descending.
3. Walk the routes to verify widths, joints, and turns. Diagnostic gates must close the visible passage, collision opening, and logical link together. Never trap a player mid-crossing. Trigger the first test from A.
4. Filter links by traversal capabilities before pathfinding. P1 uses walking only. P2 may add a fire escape, walkable roof, ladder, freight lift, or gate unlocked from the far side. A one-way drop cannot guarantee a return trip. Provide an exit when the lift is unavailable.
5. Apply these requirements to the reference block and major urban junctions. Elsewhere, mix through-buildings, short dead ends, secluded courts, and one-way paths. Repeating the same triangle of streets in every block would make the city predictable.

### 5.2 · The Dockside Foundry — building on remnants

**Make the history of the building visible in both section and silhouette.** Each addition should reveal what it reuses, blocks, or crosses. Use the street climbing from B toward C. From a distance, keep the street visible beneath an extension spanning two workshops. At player height, show the abutments on either side and the drop in light under the building.

#### Four stages of one site in P1

| Stage | Geometry change | What to look for |
|---|---|---|
| 01 · Origins | Build two workshops on thick walls with different bay widths and heights. Add three ducts to the west and a round tank opposite. | Two distinct exterior facades flank the street with open sky between them. |
| 02 · Merger | Seat abutments on both cores, span the street with two trusses, build three shared floors, then add a recessed top floor. Open the old walls between connected spaces. | The street is now covered. A shared residential wing joins the workshops overhead. The old walls remain visible in section. |
| 03 · Demolition | Remove the top floor and front facade. Cut back each shared floor by a different amount. Keep the back wall, sound bays, and anchored column stubs. | Light returns to the street. A notch cuts through three levels. Partial slabs reveal the former depth of the building. |
| 04 · Rebuilding | Add an offset volume on the old west core, place homes opposite, and support facade offsets with brackets. Leave part of the breach open. | Two uneven rooflines appear from the plaza. From the street, identify former exterior walls and the extension’s attachment points. |

**Local reference points** — Use the axes from section 5. The street runs near X = −22 between Z = −16 and −5. Center the west workshop near [−33, 0, −9] and the other near [−13, 0, −10]. Preserve clear space for the street and nave. The truss bottoms sit near +17.4 m. The first shared slab is at +22.2 m. The three stacked bays reach +34.2 m. The highest additions approach +45 m. A 6 to 11° angle on a rebuilt wing is enough where the plot actually shifts. Avoid arbitrary rotation on each floor.

**Construction order** — Begin with two workshops and a street. Add a shared wing. Remove real sections of bays. Rebuild only part of the opening. Keep stairs, lower ground, connections, and inspection views fixed. P1 covers public spaces under and around the foundry. Reserve headroom and circulation space for later interior work.

#### Data and generation

Hand-author the operations for all four stages in P1. Use simple primitives drawn by the same system as the floors. Derive each stage from the previous one. Introduce seeded selection of valid operations in P2.

| Element | Data to retain |
|---|---|
| Plot and bay | Footprint, orientation, width, base elevation, reserved circulation |
| Building part | Stable ID, original owner, creation era, role, shape, supports |
| Intervention | Operation, source parts, additions and removals, logical date, opened or closed connections |
| Merged group | Linked cores, contact surfaces, openings, and shared uses. Preserve each part’s origin. |
| Reserved space | Walking envelope, courtyard, shaft, sky access, landmark sightline. Specify which operations can occupy it. |

In Rust, describe walls, slabs, beams, and bays in local coordinates. For rectangular demolition, split a part at the cut planes and retain the desired fragments. Create exposed edges and remove obsolete collisions and links. Defer general 3D Boolean operations. For angled additions, use oriented boxes and verify contact against actual parts. Touching bounding boxes can enclose disconnected solids.

A merger requires shared floor area, an open wall, and two anchors. A beam between towers alone fails this test. Tie every new support to a retained part. Make any overhang’s truss, bracket, or transfer beam visible. Preserve a functional trace, such as a former window converted to an interior doorway or a partly covered courtyard.

#### P2 procedural variant

1. Lay out routes and reserve their volumes first. Choose contiguous plot groups, street corners, party walls, and several permanent voids.
2. Give each group a history. Mix a hall divided into housing, two workshops joined over a street, a silo reused by a gallery, a partly demolished building with one rebuilt wing, and an untouched building. Leave some facades and masses simple.
3. Read the previous state for each operation. Select candidate parts by contact, bay width, and available access. Derive the choice from the location, era, and decision type. Additional random draws on one site must leave the neighboring street unchanged.
4. Apply the operation to a local copy. Retest paths, openings, supports, and reserved volumes. Repair or reject an intervention that destroys essential access or leaves a part floating. Log the reason.
5. Vary silhouette, depth, and history. Measure repeated facade motifs and floor profiles. Flag towers capped by the same small rooftop box even if their sizes differ.

#### Additional P1 acceptance tests

- Map 7, 8, 9, and 0 to the four stages in inspection mode. Keep camera, zoom, and seed fixed. Add era colors and a foundry cutaway. Leave the player on a shared surface or return them to B if their surface disappears.
- Compare 02 and 03. Parts and their collisions must actually disappear. Compare 01 and 04. Ducts and tank remain recognizable. Preserve at least one demolition gap.
- Build a directed support graph. Every group must reach a foundation through plausible contacts. Reject both a bracket shifted 15 cm clear of the wall and a ring of parts with no foundation. This geometric check does not model loads or strength.
- Walk under the shared wing both ways and retest all six reference routes. Keep pillars out of the alley and ceiling offsets above head height. Check edges and corners too.
- Use the same camera position for all four stages. With plain gray materials and no legend, ask an observer to point out the added volume, missing floor, and old street beneath both buildings. Revise the section if color alone explains the changes.

## 6. Implementation phases

### P0 · Make the first crossing playable immediately

Build only A, the alley up to the first bend beyond the bridge, B, D, and the bridge between them. Add a mass under each end and a distant wall to reveal the drop. Start on foot at A. A diagnostic key may move the player to B to see the scene from above. Make that key unnecessary in P1.

**Minimum movement behavior**

- Represent each floor with a convex XZ polygon, a height function, and an ID. A plane is enough for straight slopes. Between `a` and `b`, project onto the horizontal segment and use the resulting parameter to interpolate Y.
- Track the active floor ID. Define portals between adjoining walkable edges with width, normal, and endpoint elevations. Change floors only through their shared opening, allowing 2 cm of joint tolerance. Block remaining edges.
- Sweep the player disk in XZ or subdivide motion into increments of at most 0.10 m. Account for radius at solid edges. Keep portal seams open and narrow the opening only at jambs. Handle both sides of stairs. Slide along walls. Prevent falls during this study.
- Resolve motion before sampling height on the active surface. **Never select the highest floor at the same XZ.** Passing below a bridge must preserve the current level. Share data across visible geometry, collisions, and debugging.
- Show height, active floor name, and camera mode unobtrusively. Provide a reset to spawn.

**Exit criterion** — Walk under the bridge, stop directly below it, backtrack, then cross above. Camera orientation stays fixed and the active floor stays correct.


### P1 · Connect the routes and assess vertical movement

Build section 5.1 in isolation first. Reconnect B and C, construct the foundry from section 5.2, and complete the scene from section 5. Make every path freely walkable in both directions. Provide three distinct entrances at A and three recognizable exits at D. The B–D shortcut must actually reduce walking distance between its endpoints.

**Handle occlusion early**

1. Divide large roofs, facades, and bridges into independently hideable sections a few meters long. Each section retains its collision geometry, role, and ID.
2. Test segments from the camera to the feet, torso, and head, then to a point on the path about 1.5 m ahead. Test angled boxes in local space. Compute occlusion before applying visibility changes to prevent flicker.
3. Hide only obstructions and always preserve the active floor. Where possible, retain the far edge of a bridge, side pillars, and ground shadows. Binary hiding is enough in P0. In P1, add a short delay before restoring visibility, then a soft transition if the result stays legible.
4. If the player remains hidden, show a fallback marker and record the location as a defect. Provide a toggle to inspect occlusion errors from the player camera.

**Proposed controls**

| Input | Action |
|---|---|
| Physical WASD or arrows | Walk freely relative to the screen |
| Shift | Slow down to inspect a threshold |
| F1 / F2 | Player view / orbit inspection with zoom |
| F3 | Cycle through gray, structure, surfaces, and portals |
| F4 | Toggle occluder hiding |
| F5 | Toggle route and ID overlays |
| F6 | From A, close or reopen the R3–R6 ascent |
| 1 to 4 | Jump to A, B, C, or D for diagnostics only |
| 7, 8, 9, 0 | Inspect foundry stages 01 through 04 |
| Backspace | Return to A and restore the initial camera |
| N / P in P2 | Next / previous variant with its number visible |

In gray mode, make floors slightly lighter than facades, undersides darker, and the player a contrasting orange or ivory. In structure mode, distinguish supports, spans, floors, and neighboring masses. Evaluate the gray scene first with route overlays off.

**P1 deliverables** — Code, working controls, tests, a short README, known limitations, and if possible four actual player-camera captures. Include the first performance measurements from ADR section 8 as the environment permits. Review slopes, route choices, and occlusion with the player before starting P2.

### P2 · Generate a multilayered urban maze

After the P1 review, retain the reference layout and tests. Switch between reference and dense layouts without recompilation. The seed must change routes themselves. Apply section 5.2 and check 3D connectivity, clearance, and occlusion in reproducible scenes.

Start with two or three blocks. Use a graph of surfaces and directed spatial connections with local rules. Bound each change and make it reversible.

1. **Fix landmarks.** Keep A, B, C, D, the Great Bridge, and the first crossing. Reserve key sightlines and the drop. Produce one variant at constant density before varying several parameters.
2. **Change routes.** Replace a long ramp with flights, an offset landing, a gallery through a building, and a balcony exit. Preserve the start and end connections. Try another variant around the outside of the core.
3. **Add a local loop.** Branch from the lower alley toward the west through a hall and reconnect via switchback stairs. Let players emerge at a different elevation or facade. Add a short optional detour to an overlook where the main route is recognizable.
4. **Vary block shapes.** Use 1 to 4 m offsets, shared plinths, brackets, angled alleys, stepped terraces, and off-axis bridges. Place buildings around usable spaces. Avoid random displacement of every vertex. Leave openings of 8 to 14 m between tight passages.
5. **Blend layers.** Sample a continuous 3D field based on elevation, nearby cores, and distance to the drop. Gradually vary width, bay spacing, setbacks, and overhead cover. A single structure can include both a massive base and a newer gallery.
6. **Validate before building.** Reject changes that sever a route, obstruct an opening, remove all viewpoints, or put a support in a lower passage. After a bounded number of attempts, retain the last valid state and report the fallback. Count repeated reference layouts as fallbacks.
7. **Make variants comparable.** Derive choices from seed, stable location ID, version, and decision type. Separate random draws for topology, shape, and secondary volumes. A roof edit must leave stairs in place. Save the seed and parameters for failing cases.

**Dense layout targets** — Compare at least three distinct routes from A to D, two crossings without vertical connections, one interior passage, and an additional local loop. Aim for several perceptible elevation changes in a 60 to 90 second walk. Leave level stretches and a quiet high point where players can reconstruct the district mentally.

### P3 · Expand after validating the district

Build two adjacent sectors with shared street, floor, and bridge connections. Give each cross-boundary structure one logical owner and shared anchors. Generate left then right, reverse the order, and compare connections. Once they match, experiment with preloading and unloading. Measure CPU time for generation, mesh creation, and entity spawning separately. Defer the full city, exhaustive interiors, and inhabitants.

## 7. Suggested Rust organization

| Package | Possible modules | Responsibility |
|---|---|---|
| `strate-core` | `geometry`, `topology`, `walk`, `building` | Surfaces, clearances, portals, generic construction operations, movement resolution, reusable validation |
| `district-demo` | `docks`, `three_thresholds`, `foundry` | Coordinates, place IDs, historical interventions, and route tests. Add generated variants from P2 onward |
| `strate-sandbox` | `main`, `scene`, `camera`, `controls`, `diagnostics` | Application composition, entities, camera, occlusion, measurements, and mapping input to movement |

Keep the ADR invariants. Adapt module boundaries to the code’s actual size. The core can calculate a crossing from borrowed local state. Bevy can own the active player pose and update it directly. Avoid a command protocol per step.

Prefer simple functions. A surface has an ID, an XZ boundary, a height plane, and openings. A building part has a shape, a transform, a role, and support IDs. A connection describes two edges and their shared interval. Reuse these descriptions to visualize errors in the scene. Persistent IDs must remain independent of temporary Bevy entity IDs.

## 8. Acceptance tests and decision criteria

### Automated tests

- Run the section 5.1 contract on the isolated A–D block before adding detours through B and C. Record the actual fallback route walked for each closed gate.
- Maintain −2 m when approaching the first crossing from the alley and +6 m from B or D. Both surfaces share XZ coordinates with no common portal. Repeat at the second crossing.
- Use the controller to traverse openings in both directions. Verify continuity at slope edges and room to turn. A graph search alone can miss a beam blocking a route.
- Test the edges of every route with a full body envelope, including corners, jambs, and stair undersides. Reject solid volumes inside the envelope. Test a large time step and diagonal input.
- For every slab, verify a chain of geometric support contacts to a foundation or anchored wall. Include negative tests for a floating landing, a pillar in the alley, and an unanchored support cycle.
- Verify return from the free camera, visibility of the active floor, and player framing. Specifically test the camera passing behind an angled beam.
- In P2, replay seeds 0 through 99 headlessly. Measure fallback counts and compare route signatures. Identical parameters must yield the same sorted surfaces and connections. Verify that generation produces multiple topologies.

### Cross-connection walkthrough

From A, take porch T0 and gallery T3. Return from D through the service alley. Close the upper street stairs with F6 and find the side entrance to the house without the route overlay. If the door is invisible, adjust the sightline and facade setback. If following the main street still solves the route, check the closure and any paths around the gate.

### Five-minute manual walkthrough

| Time | Action without navigation aids | What to observe |
|---|---|---|
| 0–1 min | Choose an exit instinctively at A and descend into the alley | The entrance and lower floor are distinguishable |
| 1–2 min | Pass under the bridge, stop, and reverse direction | The body and next turn stay visible while the bridge retains its presence |
| 2–3 min | Climb back to D and cross toward B | Recognize the alley below and the destination opposite |
| 3–4 min | Reach C, cross the nave, and return on the other side | Navigate by the belfry silhouette and changes in height |
| 4–5 min | Inspect the same scene from the side, then return to walking | Trace each bridge to its supports and identify volumes with no function |

**If the district feels flat**, change the actual route, especially landing positions and time spent at one elevation. **If it feels confusing**, open a landmark sightline at one fork at a time. **If the camera hides the entire district**, move the bridge or shorten the roof before adding transparency rules. **If variants look alike**, compare junctions, cross-sections, and the sequence of climbs. Tower height differences can conceal identical routes.

### Technical references

- [Bevy 0.20 release and features](https://bevy.org/news/bevy-0-20/)
- [Bevy 0.20.0 API](https://docs.rs/bevy/0.20.0/bevy/)
- [Installation and prerequisites](https://bevy.org/learn/quick-start/getting-started/setup/)
- [3D rendering primitives](https://bevy.org/examples/3d-rendering/3d-shapes/)
- [Orbit inspection camera](https://bevy.org/examples/camera/pan-orbit-camera-cad/)
