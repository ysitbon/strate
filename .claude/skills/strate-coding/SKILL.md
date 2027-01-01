---
name: strate-coding
description: >-
  Use when writing, refactoring, debugging, or testing Rust and Bevy ECS code in
  STRATE. Covers world transitions, movement, data layout, systems, feature plugins,
  generation jobs, visibility, building geometry, incremental updates, and regression tests.
---

# Implement a STRATE change

Use English for code, comments, diagnostics, UI, tests, and commit messages. Read the relevant [A01–A11 principles](../../../docs/adr/ADR-0001-STRATE.md#architecture-principles). They define the contracts. Use [the architecture guide](../strate-architecture/SKILL.md) when changing ownership, package dependencies, or a contract.

Follow [V5](../../../docs/demo/plan-v5.md) through P1.7A and [V6](../../../docs/demo/plan-v6.md) from P1.7A.1 onward. Use [the urban design guide](../strate-urban-design/SKILL.md) for district composition and playtests. Preserve the existing fixtures and controls. Implement the requested slice and report which checks need a real player or GPU.

## Choose the smallest working change

1. **A01, A02, A08 — Find the owner.** Trace one input to its observable outcome. Put reusable decisions in `strate-core`, scenario data and route fixtures in `district-demo`, and Bevy integration in `strate-sandbox`. Follow existing package boundaries if they have evolved. Start with a function or module. Keep specific place names, seeds, and coordinates out of engine defaults and tests.
2. **A10 — Write a discriminating test.** Reproduce the failure or express the new behavior with a small fixture. Include one case where a plausible shortcut fails. Run the focused test before and after the edit when possible.
3. **A03, A11 — Choose the path.** For a read or movement step, borrow nearby data and return a value. For a structural edit, define what can reject it, when readers see it, and which outputs change. Keep I/O, task submission, and rendering outside the decision.
4. Implement only the relevant recipes below. Rerun the focused test and check one unrelated behavior for regressions.

## Rust decisions and local mutation · A03, A04

Model IDs and units explicitly where confusing them would cause a bug. Prefer borrowed slices and small typed results. Use an enum for expected rejection reasons. Keep allocation out of repeated queries where practical. Validate before mutating, or stage a local change if later work can fail.

For example, isolate the decision to close a passage. This small Rust example illustrates a rule and its negative path. Adapt it to existing types.

```rust
#[derive(Debug, PartialEq, Eq)]
enum Closure {
    Unchanged,
    Occupied,
    Close,
}

fn decide_closure(open: bool, occupied: bool) -> Closure {
    match (open, occupied) {
        (false, _) => Closure::Unchanged,
        (true, true) => Closure::Occupied,
        (true, false) => Closure::Close,
    }
}

#[test]
fn closing_requires_an_open_empty_passage() {
    assert_eq!(decide_closure(true, true), Closure::Occupied);
    assert_eq!(decide_closure(true, false), Closure::Close);
    assert_eq!(decide_closure(false, false), Closure::Unchanged);
}
```

Read occupancy from the current authoritative state. Only `Close` can lead to a write. Revalidate if occupancy could change between decision and commit. Publish access and blocking geometry together. Test that rejection leaves the revision, collision state, and emitted effects unchanged. Test a repeated closure for idempotence.

For a hot loop, identify the fields actually read. Start with simple records. Compare packed arrays, SoA, parallel batches, or GPU work against the same reference input when a profile warrants it. Include conversion and synchronization costs. Avoid using store indices as durable IDs.

## Module roots · A08

Keep every `lib.rs` and `mod.rs` pure. They contain module documentation, `mod` declarations, and `pub use` re-exports. Put types, functions, constants, macros, and tests in named modules. This also applies to shared test helpers such as `tests/common/mod.rs`. A reader should see the public surface of a crate at a glance, and moving code between modules should never touch its callers.

```rust
//! Docks of the Absent: a hand-authored district built on `strate-core`.

mod district;
mod docks;

pub use district::{District, Landmark};
```

## Bevy systems and plugins · A02, A05, A07

Inspect the pinned Bevy version and nearby systems before choosing APIs. Express the narrowest useful access in system parameters. For a movement change, split the work along these boundaries.

| System | Reads | Writes |
|---|---|---|
| Resolve movement | Input, local surface index, current surface and pose | Player pose and active surface |
| Follow player | Resolved player pose | Camera transform |
| Hide occluders | Camera, player, active surface, candidate bounds | Visibility of obstructing sections |

Order these dependencies explicitly. Keep unrelated systems free to run. When using deferred commands, check when required writes become observable to downstream systems. Test the first affected tick. Avoid a globally writable world resource or implicit observer chains for authoritative changes.

Use a feature plugin when systems need independent registration. Keep rule functions testable without an app. Track projection by stable logical ID and revision. On recreation, discard obsolete entity bindings. Test that hiding or despawning a visual span leaves the underlying path walkable.

## Visibility and spatial regression recipes

When a new place hides itself from the player, declare its space in the world definition first. Do not add a rule for one place. For P1.7A.1 compare the [ADR-0004 proposal](../../../docs/adr/ADR-0004-player-camera.md) against the current implementation. The baseline follows [V7](../../../docs/adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time). Test a change to `verdict` on the synthetic town, then on every foundry stage: no shown floor gives way, nothing floats, and hesitating at a boundary settles. Then run `climb.rs`, which walks stairs along their walls and judges what is drawn at every frame. A pose at rest does not show a wall that jumps. Look at captures in the hybrid and dissolve modes from the same pose, with the Reasons view (V) to explain each mass.

Use [ADR-0003](../../../docs/adr/ADR-0003-player-visibility.md) for camera work. In the headless sandbox, first hide a deck until it casts shadows only. Change the footing, run exactly one update and inspect every section for that floor. Check the effective material, render layers and stale fade state. A helper that advances multiple frames can conceal ordering errors. Repeat at partial opacity. For shader work, compare real motion with the same input trace and camera before changing framing. For flicker, run `--still` and look for patches of changing pixels: a share of the whole image hides them. For an opening that appears while walking, add the walk to `motion.rs`, which judges every frame at three rates, and read the `trace.csv` saved by `--record`. A pose that has settled proves nothing about the frames before it.

Use [ADR-0002](../../../docs/adr/ADR-0002-spatial-contracts.md) for building work. Add negative fixtures for a slab disconnected from the shared wing, a wall replaced without a clear doorway and a column added then cut in a single intervention. Check final fragments against reserved paths and compare accepted results with a complete rebuild. Verify unchanged state on rejection.

## Generation and commits · A06, A09

For concurrent edits, trace `Collect → Plan → Generate → Validate → Commit → Project` for the affected data. A synchronous edit can inline these steps.

- Capture stable decision keys and revisions for all read dependencies, including borders. Separate topology choices from visual variation.
- Let workers build proposals. At commit, check freshness, resolve competing proposals in stable logical order, and check joint invariants. Discard stale work. Never break ties by task arrival or ECS iteration.
- Publish accepted changes before dependent movement. Update only affected projections when worthwhile. Use a full local rebuild as a reference. Keep unrelated regions independent.
- When replay is required, record accepted facts with versioned semantics and stable IDs. Do not record each frame, camera movement, or LOD switch.

**Regression case.** Two jobs each remove one of two supports. Each proposal alone is valid. Reverse completion order and assert that the same logical outcome survives, the slab remains anchored, and the rejected proposal produces no effects.

## Verification · A10, A11

Choose checks that expose the risk.

- **Movement** — Cross the same horizontal point at two heights, then cross a real portal both ways. Test a large movement step at a jamb.
- **Incremental work** — Compare the affected result with a full rebuild and verify that unrelated IDs stay stable.
- **Generation** — Permute adjacent region order, compare shared connections, and keep failing seeds or minimized property-test cases.
- **Performance** — For a claimed improvement, compare optimized builds on identical inputs. Report workload, timings, and what was unavailable.

Start with `cargo test -p <package> <test_filter>` using the actual package and test names. Then run the applicable [workspace checks](../../../README.md#test) and the V5 slice tests. Keep headless coverage separate from a real graphical walkthrough. Report changed behavior, tests run, and any unverified assumptions. Documentation-only changes do not require scaffolding a workspace.
