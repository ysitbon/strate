# ADR-0001 — STRATE procedural world engine architecture

**Status** — Proposed for P0–P1. The [P1 report](../demo/p1-results.md) records the first measurements. The eleven principles remain in force for the [V5 study](../demo/plan-v5.md).

**Scope** — STRATE, a sample district, and the Bevy sandbox. The demo supplies the world data. Engine packages must never reference its name, locations, identifiers, or layout, even in defaults or tests.

**Decision** — Keep the engine’s observable behavior stable while allowing algorithms, storage, scheduling, and rendering to evolve.

## Follow-up decisions

- [ADR-0002](ADR-0002-spatial-contracts.md) applies A02, A03, A06, A09 and A10 to floor capacity, reserved space and structural edits. A building keeps the same entrances and scale when its interior loads.
- [ADR-0003](ADR-0003-player-visibility.md) applies A02, A04, A05 and A10 to player visibility. Framing and masking are view decisions. Changing a camera must never rewrite a building or its routes.

## 1. Problem

In the sample district, an alley passes eight meters below a bridge. The same horizontal coordinates identify two different walking surfaces. Closing an entrance changes which routes the player can take. Hiding a bridge that blocks the camera must leave those routes intact.

This example separates three responsibilities. STRATE defines surfaces and connections. The demo defines places and their transformations. The application handles exploration and presentation. The first goal is to walk through the layered district by running `cargo run`.

Each arrow below means **depends on** at build time. The sandbox selects both the example world and the renderer. The same core also runs in headless tests.

```mermaid
flowchart TD
    Host["strate-sandbox"] --> Demo["district-demo"]
    Host --> Core["strate-core"]
    Host --> Bevy["Bevy"]
    Demo --> Core
```

**Reuse check.** Replace the district with a synthetic fixture containing two floors and a doorway. Only the host needs to select the new fixture. The engine can still test traversal with no renderer or district data.

## Architecture principles

A01–A11 guide design and review. The contracts in section 3 apply from the first playable build. The examples below describe ways to meet them. Start with the three packages in section 2. Add machinery only when its use case exists.

### A01. Choose patterns by responsibility

Use a functional core for decisions, data-oriented design for bulk computation, and Bevy’s native ECS for active runtime behavior. Apply hexagonal architecture at external boundaries such as storage and rendering. A plain function accepting data and returning a result can be a sufficient port.

Group integration by feature. Make logical edits deterministic and track their dependencies. Apply the read/write distinction from CQRS where queries and edits differ in cost or authority. Keep reads direct. Use event sourcing only for history that needs reconstruction. These choices do not require a separate read database, command bus, or framework.

### A02. Separate logical state, runtime, and Bevy projection

The logical world owns persistent identities, structure, access, and accepted changes. The runtime manages residency, pending work, and publication. Bevy projects the active subset into entities, meshes, colliders, and effects. The sandbox can host runtime responsibilities directly in P0–P1.

One logical structure may have zero, one, or many visual entities. Several structures can share a mesh. Keep stable IDs independent of Bevy `Entity` values. Unloading a visual region must leave a closed passage closed when the region returns. Test this by rebuilding the projection from logical data alone.

### A03. Use a functional core and an imperative shell

For a world edit, reason about `transition(WorldState, WorldCommand) -> Transition`. The inputs describe the relevant state and the requested change. The result is a rejection with a reason or an accepted change with any domain events and intentions for external work.

For example, closing an occupied passage rejects the edit without side effects. An accepted closure updates access and collision together, identifies affected surfaces, and can request a mesh refresh. The shell performs I/O and schedules that refresh after commit. The decision can run headlessly.

The notation describes behavior. Borrow slices, update a validated region in place, reuse scratch space, or return a small delta. Keep published revisions consistent for readers. Copying an entire world or allocating a command for each movement step would defeat this design.

### A04. Organize data around access patterns

Start with simple records and stable IDs. Keep spatially related data close. For a batch of support checks, measure the cost of scanning bounds and anchor IDs alongside cold history records. Compare a compact array of records with a structure of arrays (SoA) that separates frequently accessed columns. Keep transient dense indices local to their store.

SIMD, parallel iteration, GPU compute, and zero-copy views are options when profiling supports them. Compare equivalent workloads, including transfer, synchronization, and update costs. Check optimized results against a reference implementation for decisions that affect the world.

### A05. Use native ECS components and focused systems

Split components by query and update patterns. A player might have `ActiveSurface` and `Transform`. A visible span might have `LogicalId` and `Occluder`. Movement reads nearby walkable surfaces and writes the player pose. A camera system follows the pose. An occlusion system writes visibility without changing access.

Declare the narrowest practical reads and writes. Keep immutable lookup data shared and partition frequent writes by owner. Let independent systems run concurrently. Measure fragmentation and query cost before splitting components further.

### A06. Make logical commits deterministic

Use the following phases to reason about an edit. They may run in a single function, in scoped system sets, or across multiple worker tasks.

| Phase | Responsibility |
|---|---|
| Collect | Capture requests with stable logical keys and the inputs needed for a decision. |
| Plan | Identify dependencies, affected regions, boundary owners, and revisions to read. |
| Generate | Compute candidate changes, in parallel where useful. |
| Validate | Check invariants and identify competing writes or incompatible proposals. |
| Commit | Recheck revisions, resolve conflicts by stable logical priority, validate the combined result, and publish consistent changes. |
| Project | Update affected render and runtime representations from the committed revision. |

**Worked example — two workers target the last supports.** At revision 12 a slab has two independent anchors, L and R. Each worker sees both anchors. Each removal passes validation in isolation. For this example the conflict policy gives request 17 priority over request 23.

```mermaid
flowchart TD
    Base["Revision 12 · L and R"] --> Left["17 · Remove L"]
    Base --> Right["23 · Remove R"]
    Left --> Check{"Safe together?"}
    Right --> Check
    Check -->|Yes| Both["Commit both edits"]
    Check -->|No| First["Stage 17 locally"]
    First --> Retry["Reject 23 · last anchor"]
    Retry --> Publish["Commit 17 only · R remains"]
```

Here the **No** branch applies. Only the commit publishes revision 13. Run the workers in both completion orders. Expect R to remain, one accepted removal, and no projection update for the rejected request. A third independent anchor would make the **Yes** branch possible.

If a decision depends on both jobs, wait for that set or define a deterministic fallback. Unrelated work can progress independently. Avoid a frame-wide barrier across all six phases.

### A07. Compose Bevy plugins by feature

A plugin registers the systems, resources, and ordering constraints for one feature. Keep the underlying rules callable without the plugin. Start with modules and extract plugins when independent registration or testing becomes useful.

| Candidate | Integration responsibility |
|---|---|
| `GenerationPlugin` | Submit region work and collect proposals for validation. |
| `GeometryPlugin` | Prepare mesh and collider data from accepted geometry. |
| `ProjectionPlugin` | Bind active logical IDs to entities and update or retire them. |
| `StreamingPlugin` | Manage residency requests and cancellation of obsolete work. |
| `NavigationPlugin` | Adapt input and movement to the current walkable surfaces. |
| `DiagnosticsPlugin` | Collect timings and draw optional overlays. |

Disabling diagnostics or changing registration order for independent plugins must preserve logical outcomes. Declare ordering dependencies explicitly where they matter.

### A08. Grow the workspace from demonstrated needs

Section 2 defines the starting workspace. The following names describe possible extraction boundaries. Keep them as modules until reuse, build isolation, or a measured dependency cost justifies a split.

| Candidate package | Responsibility and reason to extract |
|---|---|
| `strate-core` | Shared identities and contracts. Initially hosts the reusable calculations too. |
| `strate-geometry`, `strate-topology` | Extract spatial kernels or graph operations when independent consumers need them. |
| `strate-generation`, `strate-architecture` | Separate generation policies and generic building operations when multiple worlds reuse them. |
| `strate-history`, `strate-simulation` | Isolate reconstruction or time evolution when they acquire their own tests and consumers. |
| `strate-runtime` | Share residency, task coordination, and commit logic across hosts. |
| `strate-persistence`, `strate-bevy` | Keep storage formats and Bevy integration at the edges when they need independent builds. |

Module roots stay pure. Every `lib.rs` and `mod.rs` only declares modules and re-exports the public surface. Implementation, constants, and tests live in named modules, so that extracting a package later moves files without rewriting its entry point.

Dependencies point inward. The host chooses the demo and adapters. A reusable package must build without importing a demo. Keep Bevy out of logical packages and keep renderer types out of saved data.

### A09. Record selective history and recompute by dependency

For P1, derive the four building stages from authored operations. If durable reconstruction becomes a requirement, record accepted facts such as `BuildingConstructed`, `BuildingsMerged`, `SectionDemolished`, and `ConnectionCreated`. Use stable IDs, logical order, a known baseline, and versioned event semantics. Store resolved choices when a seed alone cannot reproduce a decision. Rebuild a selected revision headlessly and compare it with the original. Exclude camera motion, animation frames, and LOD changes.

**Example — three edits to the same bay.** Assuming history is enabled, compare what survives a reload with what must change immediately.

| Edit | Durable world change | Work triggered |
|---|---|---|
| Hide the bay for the camera | None | Update visibility for this view. The floor stays walkable. |
| Reject demolition of its last support | None | Report the failed support check. Keep the revision and all derived data. |
| Remove the bay after validating an alternate route | Record `SectionDemolished` with the bay ID and affected parts | Update affected supports, surfaces, links, and collision together. Refresh meshes and occlusion bounds from the new revision. |

Recheck shared boundaries when the edit reaches a neighboring region. Publish gameplay-critical changes before movement uses them. Visual updates may follow later. Compare the resulting routes and contacts with a full local rebuild. Use that rebuild directly while it is cheap.

### A10. Turn invariants into executable checks

Start with focused unit tests. Use property tests such as `proptest` for varied layouts and edit sequences. Retain failing seeds and reduced cases. Add differential tests where two implementations exist.

| Invariant | Check when the feature exists |
|---|---|
| Determinism and stable IDs | Repeat a versioned input and compare canonical IDs, decisions, and connections under the documented tolerances. |
| Connectivity and navigability | Check required routes in the graph and walk them with the controller to detect blocked openings. |
| Support to anchor | Reject floating parts and support cycles with no path to a foundation. |
| Chunk continuity and generation-order independence | Generate adjacent regions in both orders. Compare seam positions, openings, and ownership. |
| Locality | Compare an incremental edit with a full rebuild. Unrelated IDs and decisions must remain unchanged. |
| Replay | Reconstruct an accepted revision from its baseline and versioned history. Compare canonical logical state. |
| Convergence | Permute worker completion and discard stale results. After all relevant work settles, compare with a serial run using the same logical decision order. |

If a discrete rule stabilizes and warrants a proof, consider Lean for topology, connectivity preservation, or transition invariants. State the assumptions and test the Rust implementation against the model. A graph proof alone cannot establish physical clearance, floating-point accuracy, or rendering behavior. No proof toolchain is required for P0–P1.

### A11. Avoid designs that constrain the engine prematurely

- Avoid giving every system writable `ResMut<WorldState>` access. Scope writes to the data each system owns.
- Avoid an entity for every potential world object or an actor and mailbox per building or inhabitant. Materialize active work at a measured granularity.
- Keep world rules out of rendering systems. Make critical transitions explicit and avoid implicit observer cascades.
- Avoid universal event sourcing, per-step serialization, and a global synchronization point for unrelated regions.
- Reuse Bevy’s ECS. Avoid a custom ECS, one interface per algorithm, speculative crates, and placeholder plugins. Require a concrete use case or measurement for additional layers.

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

The arrows below represent two-way walkable links. The alley and deck overlap in plan view. The stairs provide the only connection between them in this fixture.

```mermaid
flowchart TD
    Entry["Alley entrance"] <--> Alley["Alley · −2 m"]
    West["West ramp"] <--> Deck["Deck · +6 m"]
    Alley <--> Yard["Lower yard"]
    Deck <--> East["East landing"]
    Yard <--> Stairs["Stairs"]
    East <--> Stairs
```

**Check the active surface.** Stop in the alley directly below the deck, then hide the deck. The player stays at −2 m. Walk through the yard, climb the stairs, and return to the same horizontal coordinates on the deck. The player now stands at +6 m. Selecting the highest surface at each position would skip the entire detour.

Rendering may interpolate at a different rate. A frame with no city edits should trigger neither district regeneration nor topology serialization.

### Closing the upper stairs

This second fixture adds a side entrance. Passage P7 starts open at revision 8. The first request to close it arrives while the player stands in the doorway. The second arrives after the player steps clear.

```mermaid
sequenceDiagram
    participant App as Sandbox
    participant World as Logical world
    participant Move as Movement
    participant View as Bevy projection
    App->>World: Close P7
    World-->>App: Reject · doorway occupied
    Move->>World: Query P7
    World-->>Move: Open at revision 8
    Move->>App: Player steps clear
    App->>World: Retry closure of P7
    World->>World: Recheck and commit
    World-->>App: P7 changed at revision 9
    Move->>World: Query P7
    World-->>Move: Closed at revision 9
    App-->>View: Refresh P7 from revision 9
```

At revision 9 the controller must already see both a closed route and a blocking collider, even while the gate mesh is stale. Run both attempts again without a renderer. After a successful closure, repeat the close request and verify that the revision stays at 9. Walk through the side entrance, reopen P7, and verify that the stairs work again.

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
