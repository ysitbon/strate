---
name: strate-architecture
description: >-
  Use when designing or reviewing STRATE architecture changes in Rust or Bevy ECS
  that affect engine and world boundaries, walkable surfaces, navigation, building
  transformations, determinism, scheduling, plugins, storage, replay, incremental
  updates, invariants, building capacity, occlusion, or rendering performance.
---

# STRATE architecture

Use English for all repository content, including comments, diagnostics, UI labels, commits, and pull requests. Keep names, coordinates, and rules specific to a demo in that demo. Never import a demo into an engine package or use its identifiers as engine defaults.

For implementation, debugging, and test recipes, use [the coding guide](../strate-coding/SKILL.md).

Read [ADR-0001](../../../docs/adr/ADR-0001-STRATE.md) before making structural decisions. Follow [V5](../../../docs/demo/plan-v5.md) through P1.7A and [V6](../../../docs/demo/plan-v6.md) from P1.7A.1 onward. Use [the urban design guide](../strate-urban-design/SKILL.md) for district composition and playtests. Keep [V4](../../../docs/demo/plan-v4.md) sections 5.1, 5.2 and 8 as reference fixtures. The HTML tour illustrates the original design. Retain the playable P1 district for comparisons.

## Review the relevant spatial decision

- **Player visibility** — Apply [ADR-0003](../../../docs/adr/ADR-0003-player-visibility.md) V1–V7 as the baseline. Compare the [ADR-0004 proposal](../../../docs/adr/ADR-0004-player-camera.md) before P1.7B. Can the player read the whole room, its exits, and its size? Keep one writer for the final visibility of a section, and keep spaces and supports in the core free of any camera. Can previously hidden ground recover on the first frame? Is the next reachable landing readable in motion? Compare color, depth, shadows and logical state. Reject any camera-driven change to the physical skyline.
- **Enterable buildings** — Apply [ADR-0002](../../../docs/adr/ADR-0002-spatial-contracts.md) S1–S6. Inspect a measured plan and section. Distinguish gross area, reserved capacity and walkable rooms. Check both endpoints of shared access across edits and detail changes.
- **District layout** — Separate reachable elevation from skyline height. Trace independent routes with and without optional traversal capabilities. Require an observable construction history in plain gray and a human walkthrough before moving to procedural variants.

## Apply the eleven architecture principles

Use the [architecture principles](../../../docs/adr/ADR-0001-STRATE.md#architecture-principles) as a review checklist. Select the items relevant to the change. Cite the principle ID and a concrete failure case for any finding. The candidate packages and plugins describe future options.

| ID | Review question |
|---|---|
| A01 | Does each abstraction serve an actual decision, query, or external boundary? |
| A02 | Can the projection be unloaded and rebuilt without losing logical state or identity? |
| A03 | Can a headless test exercise acceptance and rejection without I/O or premature effects? |
| A04 | Does a data layout change improve the measured workload while preserving the reference result? |
| A05 | Do component boundaries and system access allow independent work to proceed concurrently? |
| A06 | Where is the authoritative commit? Can stale work or two individually valid edits break a joint invariant? |
| A07 | Can a feature register its own systems without hiding critical ordering in observers? |
| A08 | Does a proposed crate have a concrete consumer or build constraint? Do dependencies point inward? |
| A09 | Which accepted facts need replay? Which derived data must change, and what stays untouched? |
| A10 | Which invariant can fail? Pick a unit, property, differential, or replay test that would catch it. |
| A11 | Does the change introduce global writes, per-object overhead, an ECS replacement, or unnecessary synchronization? |

## Identify who owns the data

Before editing, identify the observable behavior, the package responsible for it, and the systems that read it. Preserve existing dependencies where they already enforce these boundaries.

| Question | Default owner | Examples |
|---|---|---|
| Would the calculation work in another world? | `strate-core` | Cross an opening, validate a support, connect surfaces |
| Does the decision depend on a particular place or its history? | `district-demo` | Position a gallery, remove floors, define a closure scenario |
| Does it depend on the camera, input, or GPU? | `strate-sandbox` | Hide a bridge deck, interpolate a pose, batch meshes |

Treat `lib.rs` and `mod.rs` as the table of contents of a package. They declare modules and re-export the public surface, nothing else. Report any type, function, constant, or test defined there as a finding against A08.

Keep the first two packages testable without Bevy. The sandbox can own the active player pose and mutate components directly. Keep logical IDs independent of ECS entities. A hidden surface must remain walkable. A sealed opening must stay closed after its visual entities are recreated.

## Choose an implementation that fits the change

1. Trace the hot path and the data it reads or writes. For movement, query neighboring surfaces and update the local pose. Avoid copying the district or recording a durable event on every step.
2. For an edit, validate before publishing or stage a reversible local change. Keep access rules and collisions consistent before the next affected movement step. Check that rejection leaves both unchanged.
3. Order systems with observable dependencies. Preserve parallel execution elsewhere. Before publishing deferred work, check the revisions of all inputs read, including shared boundaries. Test a stale result that arrives late.
4. Break ties with stable keys. Keep decisions independent of ECS query order, unordered collections, and task completion order. Separate topology decisions from rendering variations.
5. Allow local mutation, batching, reused buffers, and storage optimizations that preserve these contracts. Justify new abstractions with a current need. If a constraint blocks a measured improvement, document the trade-off and the test that will protect the revised behavior.

## Verify the behavior

Select tests that match the change. Use synthetic fixtures in the core and real routes in the demo.

- **Navigation** — Cross two stacked surfaces at the same horizontal coordinates. Verify that each retains its elevation without a connecting portal.
- **Editing** — Close a stairway, take a detour, then reopen the route. Reject a demolition that would leave a slab unsupported.
- **Projection** — Hide or recreate a visual element. Verify that logical IDs and connections remain unchanged.
- **Generation** — Replay with identical parameters, permute the processing order, and compare canonical connections. A roof variation must preserve the route.
- **Performance** — Measure optimized builds before and after the change on the same route, seed, and configuration. Separate CPU, GPU, and generation costs. Report available percentiles and measurement limits.

For reviews, report concrete regressions with locations, reproduction steps, and missing tests. For implementation, run relevant checks from the [workspace instructions](../../../README.md#test) and the current slice. Distinguish headless tests from visual checks. Documentation-only changes do not require creating a Rust workspace.
