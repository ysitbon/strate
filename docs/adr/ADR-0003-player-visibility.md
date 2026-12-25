# ADR-0003 — Player visibility in layered spaces

**Status** — V1–V4 implemented in P1.5, pending a human playtest. See [Outcome](#outcome) and the [P1.5 results](../demo/p1-5-results.md). Extends A02, A04, A05 and A10 of [ADR-0001](ADR-0001-STRATE.md). Applies to the player camera in the sandbox. Inspection and explicit diagnostic cutaways have their own controls.

## Problem observed in P1

A floor can remain transparent just as the player steps onto it. Large roofs sometimes fill the foreground even when the figure is visible. Whole sections pop out instead of revealing a local opening. See the [second crossing](../demo/captures/second-crossing.jpg) and [gallery](../demo/captures/gallery.jpg).

- In [occlusion.rs](../../apps/sandbox/src/occlusion.rs), `own_floor` prevents new hiding. A previously hidden section still passes through `fade` with a 250 ms hold and a 200 ms return. At 4.3 m/s the player can travel almost two meters before full recovery.
- Three body samples and one point 1.5 m ahead can miss the next landing. That fourth point uses the current foot elevation, even on stairs.
- [display.rs](../../apps/sandbox/src/display.rs) quantizes a 100 ms fade-out to a handful of material states. [projection.rs](../../apps/sandbox/src/projection.rs) splits geometry into sections with a 5 m target. Hiding an entire section can remove a large part of the street.

## Decision

Movement owns the active surface. The renderer protects it immediately, then reveals only the foreground obscuring the body and the next walkable space. The temporal transition controls how quickly the opening changes. Its spatial falloff controls the edge. Tune the two independently.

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

## Regression protocol

1. **Previously hidden floor.** Start beneath a deck, let it reach shadow-only, then make it active without clearing history. Test the first update and the next 30 frames. Repeat with a partially faded deck, a normal portal crossing and a stage relocation. Assert full opacity, camera visibility and no stale hiding state on every active section.
2. **Foreground coverage.** Walk under the bridge, through the gallery, under the second crossing and into the nave. Include two overlapping roofs, a diagonal beam and a thin rail. Record the player, next landing, closed gate and a background reference. Include a camera turn in inspection followed by F1.
3. **Temporal stability.** Stop, reverse and move diagonally at 30, 60 and 120 Hz. Compare video or consecutive frames during transitions. Check for sudden whole-section changes, seams, sparkling and oscillation at rest. Test 16:9 and 16:10.
4. **Independence.** Replay identical movement with masking off, legacy masking and the new mode. Compare active IDs, positions within tolerance, collision, passage states and revisions. Change view, reset and toggle F4. Verify that inspection and the deliberate foundry cutaway still work.
5. **Cost.** Repeat the [reference measurements](../demo/p1-results.md) with the same build settings, hardware, route and resolution. Report candidates, CPU and GPU timings, frame p95/p99, materials and draw calls where available. Separate shader warm-up and stage edits from steady walking.

Headless tests cover state and ordering. The existing geometric visibility test can miss an opaque pixel in a newly fading section. Review actual frames before accepting V2–V4. If the shader path is unavailable, ship the independent V1 fix and record the remaining visual work explicitly.

## Outcome

P1.5 implements V1–V4 in the sandbox only. Neither `strate-core` nor the district changed. These choices refine the decision above.

| Topic | Choice | Reason |
|---|---|---|
| Shape of the opening | A union of tapered capsules in world space around the body, the way ahead, and nearby thresholds | Radii in meters need no projection, bend around a landing, and never leave reachable ground |
| "In front" | Closer to the camera **in plan** than the protected point, and at least 0.5 m above its ground | At a 40° pitch, the top of a wall behind the figure is nearer to the camera than its feet. Camera depth alone would open it. |
| State of a section | One mask buffer for the scene, a few bits in the `MeshTag` of each section | No material per section and no extra draw state |
| Depth prepass | Leaves out every fragment that is open at all. The color pass draws the grain. | Ambient occlusion would read near and far pixels side by side and darken the whole band. The grain uses its own normal and the occlusion of an open plane. |
| Shadows | Shadow maps run no fragment stage for opaque sections | Whole buildings keep casting their shadow |
| Slender parts | Rails never open. Beams and posts open for the body only. | A narrow beam hides no route. Opening parapets along the way ahead erased the edge of the bridge. |
| Grain | Static blue noise in screen space, 64 × 64 | Even at every coverage and still when the view is still |

Legacy hiding stays available with F9, F4 turns both off, and `--occlusion` selects a mode for scripted runs. Remove the legacy path once a person has accepted the new one.
