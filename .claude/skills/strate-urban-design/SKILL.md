---
name: strate-urban-design
description: >-
  Use when designing or reviewing STRATE district layouts, land use, architectural forms,
  street relief, vertical routes, megastructures, voids, building histories or
  graybox playtests. Apply to demo level design and visual acceptance from P1.7A.1
  onward, including future procedural variants.
---

# Design and review a STRATE district

Keep repository content in English. Use this guide for the district demo. Keep its style, scales, names and coordinates out of engine defaults.

## Identify the task

1. Read the requested slice in [V6](../../../docs/demo/plan-v6.md) and its linked checks. For earlier studies use [V5](../../../docs/demo/plan-v5.md). Inspect the actual layout, latest results and open defects before choosing a baseline. Preserve P1, scale and any accepted relief reference.
2. Choose the [visual question](../../../docs/demo/architectural-direction.md#what-would-convince-us) the change should answer. Pick a location a player can visit twice. State what they should recognize from the second approach.
3. For a review, inspect the diff, plans, player views and movement evidence at the same commit. Report findings with locations, impact and a way to reproduce them. For implementation, follow the [coding guide](../strate-coding/SKILL.md). Use the [architecture guide](../strate-architecture/SKILL.md) for ownership, new primitives or contract changes.

## Compose a walk

- Start with [mixed uses](../../../docs/demo/architectural-direction.md#what-a-district-does). Vary how strongly one activity shapes the district. Map clusters in plan and section. Explain where another use takes hold through foot traffic, service access or a surviving entrance. Walk the transition across levels and check independent access.
- Sketch a plan and a section. Mark existing entrances, grades, anchors, protected routes, structural depth and a void that must stay open. Identify what the player sees beneath, across and above the route.
- Choose forms from the [direction](../../../docs/demo/architectural-direction.md#eight-families-to-draw-from) that fit the uses and age of the site. Contrast a continuous old frame with smaller interventions. Explain a bend, projection or setback through an actual constraint.
- Follow the [grammar](../../../docs/demo/architectural-grammar.md). Keep a landmark visible at first, lose it around a corner and reveal it again from another height. Give the player a return route and show where it joins the old fabric.
- Separate a sightline, a physical connection, a support and an ownership relation. At a projected crossing, label both elevations. Add a portal only where the player can physically cross.

**Example.** A pier under a public deck contains an old stair. A shop fills the next bay. From the shop door the player sees a bridge high above. After taking the stair, they can point back to the shop across an open shaft. If the view reveals only a black cut, compare with occlusion disabled and isolate the cause before moving geometry.

For commercial areas, use the [market walk](../../../docs/demo/architectural-grammar.md#market-walk). Compare a counter, a deep shop and a multilevel square. Trace customers and deliveries separately. Ask what the player can infer with signs hidden.

Keep sacred sites, including small shrines, rare outside religious districts. In a religious district they can shape whole streets alongside independent uses. For [cyber-religious sites](../../../docs/demo/architectural-direction.md#cyber-religious-architecture), follow the [sanctuary walk](../../../docs/demo/architectural-grammar.md#sanctuary-walk). In the viaduct study, connect a distant landmark, an enterable hall and a small shrine belonging to the same complex through one structural motif. Walk the public approach and the service return. Check local ceiling heights from the gallery and nave. Ask what the space suggests before naming its purpose. Keep beliefs, symbols and rituals in the demo.

## Verify the change

Apply [ADR-0002](../../../docs/adr/ADR-0002-spatial-contracts.md). Check S1–S3 and S6 on static studies. Implement and test S4 and S5 before transforming any building. Check support paths, actual openings and all final solids against affected routes, including old blockers and new fragments. Compare a successful edit to a full rebuild and prove a rejected edit leaves the world unchanged.

Walk both directions with the real controller. Try the shortcut open and closed. Check headroom on slopes, thresholds, landings and passage beneath crossings. Try to cross between vertically separated routes without a portal. Preserve identities and access states on rebuild.

Judge the normal [player camera](../../../docs/adr/ADR-0003-player-visibility.md) first, with plain materials and overlays off. For [the camera study](../../../docs/adr/ADR-0004-player-camera.md), compare A and B against hybrid at identical poses. Keep nearby buildings whole for minor occlusion and use a silhouette. Only when a nearby building persistently hides both the figure and the route, compare coherent removal (A) with a player-centered radial reveal (B, preferred for testing). Check that B affects only actual foreground blockers. No permanent halo or shortened walls. Open occupied interiors at the local storey top. Turn around the figure and compare close, default and distant views. Keep diagnostic captures separate. Record any pose that hides the active floor or removes a landmark. Preserve the controls and avoid geometry tuned to one azimuth.

## Report what is known

Follow the [slice review](../../../docs/demo/plan-v6.md#review-each-slice). Include the exact command and a short walk a reviewer can repeat. Report reachable height, visible depth and modeled extent separately. Preserve original PNG filenames.

Keep three distinct observations for architectural diversity, accumulated construction and perceived metropolitan scale. For each, name the location, what was visible, what remained unclear and the next check. Ask a first-time walker before explaining the intended history. Mark absent human or GPU evidence pending. Never grant owner acceptance on the basis of tests or a scripted tour.
