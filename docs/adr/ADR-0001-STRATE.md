# ADR-0001 — STRATE procedural world engine architecture

**Status** — Proposed for P0–P1. Revisit after the first playable walkthrough and baseline measurements.

**Scope** — STRATE, a sample district, and the Bevy sandbox. The demo supplies the world data. Engine packages must never reference its name, locations, identifiers, or layout, even in defaults or tests.

**Decision** — Keep the engine’s observable behavior stable while allowing algorithms, storage, scheduling, and rendering to evolve.

## 1. Problem

In the sample district, an alley passes eight meters below a bridge. The same horizontal coordinates identify two different walking surfaces. Closing an entrance changes which routes the player can take. Hiding a bridge that blocks the camera must leave those routes intact.

This example separates three responsibilities. STRATE defines surfaces and connections. The demo defines places and their transformations. The application handles exploration and presentation. The first goal is to walk through the layered district by running `cargo run`.

## 2. Initial dependencies

Start with three Cargo packages in a new repository. In an existing project, preserve equivalent boundaries that already work.

| Package | Owns | Internal dependencies |
|---|---|---|
| `strate-core` | Identity, spatial primitives, surfaces, portals, general operations, reusable validation and movement calculations | None |
| `district-demo` | District layout, local rules, elevations, access points, foundry scenarios, and route tests | `strate-core` |
| `strate-sandbox` | Application composition, Bevy integration, controls, camera, rendering, inspection, and measurements | `strate-core`, `district-demo` |

The core and the demo must build and run tests without Bevy, a window, or a GPU. They can use specialized math, geometry, and parallel computing libraries. Share compatible numeric representations with the renderer when that saves conversions. Reuse an existing vector library where possible.

In the sandbox, keep generic projection code separate from demo-specific choices. Extract `strate-bevy` or `strate-generation` when a second consumer or a build constraint justifies it. Avoid empty packages and interfaces for hypothetical consumers.

## 3. Engine guarantees

| Contract | Concrete test |
|---|---|
| Rendering-independent identity | Destroy and recreate a bridge’s visual entities. Its logical ID, connections, and access rules stay intact. |
| Explicit data ownership | Change occlusion, level of detail, or the camera. The navigation graph stays unchanged. |
| Logical reproducibility | Given the same inputs, version, settings, and decision order, reproduce IDs, openings, and connection elevations within the documented numeric tolerances. |
| Consistent edits | Reject demolition of the only support for a retained slab. The published state remains intact. |
| Explicit local dependencies | Close an upper stairway. The side entrance remains open and unrelated IDs stay unchanged. |

These contracts specify the expected outcomes. Rust function signatures, collection types, mutable data structures, and entity counts remain implementation choices.

## 4. Keep hot paths simple

**Local mutation.** An operation can take `&mut Region`, reuse a buffer, mutate a slice, or process a batch in parallel. Validate before writing if that makes the write infallible. Otherwise, stage the affected edits separately or support local rollback. Rejection must never expose a partial connection.

**Direct reads.** The controller can query an in-memory surface index directly. The camera can read ECS transforms. Movement steps, vertices, and individual entities need no mandatory message bus, journal, serialization, or command allocation.

**One owner per responsibility.** In P1, Bevy can exclusively own the player pose, input, animation, camera, and temporary effects. STRATE resolves movement against the supplied layout and access states. The demo owns the local rules and identifiers. Test traversal logic headlessly. Avoid copying the logical city every frame or maintaining two player simulations.

**Flexible granularity.** A facade can use a mesh per block, a set of instances, or several independently hideable entities. Split it enough to hide a bay without removing an entire street. A logical element can map to multiple visual elements and vice versa.

**Durable data.** Persist only decisions that must survive reconstruction. Four stages derived from explicit operations suffice for the foundry. Defer the save format, global journal, and full replay.

## 5. Two implementation examples

### Walking under the bridge

1. Read player input and the active surface in the sandbox.
2. Query nearby surfaces and resolve movement through permitted portals. Write the new pose and surface ID to the player component.
3. Compute framing and occlusion in Bevy. Preserve deck collisions even when the deck is invisible.

Rendering may interpolate at a different rate. A frame with no city edits should trigger neither district regeneration nor topology serialization.

### Closing the upper stairs

1. The application targets a stable passage ID. Check whether it can close, including whether the player is standing in the doorway.
2. Update the passage and its collision data as one logical decision. The next movement step must observe a consistent state. Retain the previous version on failure.
3. Notify the projection through a revision, a changed ID, or a direct update. Avoid blocking the world on a visual rebuild.
4. Verify the side entrance detour and the restored route after reopening. Recomputing a small block is acceptable when cheap. Measure before building an invalidation system.

Changing a gate material must leave every route intact. The route change must also work without a renderer.

## 6. Scope of determinism

For P0–P1, stabilize IDs, connections, transformation decisions, and layout attachment points. Document units, rounding, and tolerances for numeric comparisons. Distinguish step traversal tolerance from save precision. Test logical outcomes in the reference environment. Bitwise equality across processors, compilers, and GPUs is outside this initial guarantee.

The camera, shadows, animations, and graphics preparation order can vary. Never let incidental ECS iteration order, unordered collections, or task completion order determine topology.

From P2 onward, derive choices from stable keys for location, version, and decision type. Changing a rooftop addition must leave the street in place. Compare results in canonical order at relevant boundaries. Avoid a global sort every frame.

## 7. Scheduling and parallel work

Order only systems whose relative order affects results. Apply a closure before resolving affected movement, then update the camera after movement. A single global chain from collection through generation and validation to rendering would force all work to wait for the slowest step.

P0–P1 can run synchronously. If profiling later warrants long-running jobs, use the following rules.

- Identify the sector, algorithm version, parameters, and revisions of inputs read, including shared borders.
- Compute in parallel on the required data. Reuse allocations and bound the number of tasks in flight.
- Recheck inputs on completion. Discard stale proposals without overwriting newer edits.
- Publish disjoint sectors independently. Give each shared boundary a single logical owner or publish both sides together. Resolve conflicts with a stable rule.
- When availability affects gameplay, synchronize only the required data or specify a reproducible fallback. Discarding stale work alone cannot guarantee identical replay.

GPU compute, SIMD, batching, structure-of-arrays storage, caches, and specialized indexes are all options. Keep a comparable reference case for calculations that affect world decisions.

## 8. Measure before committing to an implementation

**P1.** Deliver the prototype first, then establish a baseline. Use an optimized build on the target machine. Record hardware, version, resolution, VSync, and settings. Separate cold starts from warmed-up runs. Repeat each sequence three times and retain the results of each pass.

| Scenario | Useful measurements | Decision |
|---|---|---|
| Stationary camera followed by inspection orbit | Median, p95, and p99 frame times, CPU and GPU times where available, visible geometry | Separate rendering cost from world updates |
| Walk through an alley, porch, gallery, and interior | Movement and occlusion times, candidates queried, locations of worst frames | Decide whether to index locally or change occluder granularity |
| Close and reopen a stairway from the plaza | Time to take effect, amount of data recomputed, meshes rebuilt | Decide whether local invalidation is worth the complexity |
| Cycle through all four stages and return to the start | Transformation and display time, active resources, memory after repeated cycles | Check for leaks and choose between recomputation, caching, or background work |

At 60 frames per second, the entire frame takes 16.67 ms. Use that figure as context for the whole application. It carries no per-system budget or prototype performance commitment. When GPU or display access is unavailable, report only what was measured and describe the remaining procedure.

**P2–P3.** Compare the reference and dense layouts with a fixed seed. Also vary the number of distant sectors while holding the active area constant. Movement costs that grow with world size warrant checking for a global scan.

## 9. When to revisit this decision

Changes to storage, parallelism, or rendering that preserve the contracts are routine implementation work. To revise a contract, record the failing case, measurements before and after, consequences for existing worlds, and the test protecting the new behavior.

Demonstrate reuse in three steps before proposing another architectural layer. Build two surfaces and their connecting passage in a `strate-core` test without importing the demo. Build the block and test its detours in `district-demo` without Bevy. Display the result in the sandbox.
