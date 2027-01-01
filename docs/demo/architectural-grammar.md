# Architectural grammar for the district

Use this guide to turn the [visual direction](architectural-direction.md) into a plan, a section and a walk. These are design operations for authored studies. The names below describe intent. They do not promise existing Rust types, geometry primitives or solver support.

## Start with the shared constraints

The old frame and the space that must stay open shape the same block. Work out where they meet before choosing a facade. For example, a workshop and a neighbor can carry opposite ends of one gallery. A street beneath it still needs its full clearance after a later room is added.

```mermaid
flowchart TD
    A["Existing grades and anchors"] --> B["Retained frame"]
    A --> C["Shaft and clear routes"]
    B --> D["Workshop bays"]
    B --> E["Neighboring core"]
    C --> D
    C --> E
    D --> F["Shared gallery"]
    E --> F
    C --> G["Remaining buildable space"]
    F --> G
    G --> H["Later additions"]
    H --> I["Check final solids and access"]
    I -->|"Conflict"| G
    I -->|"Valid"| J["Walk both levels"]
```

This diagram describes design dependencies. Draw physical support, ownership, access and sightlines separately. Contact between two solids does not open a door. A view across a shaft does not make the far ledge reachable. One owner can maintain a span carried by two other structures. Trace both support paths to anchors even when their owners differ.

## Choose a shape for a reason

| Design operation | Use in a section | Check before counting it |
|---|---|---|
| Extrude an irregular plan or chamfer a corner | Preserve the bend in an older lane | Check the narrowest walking width and the actual footprint |
| Taper, batter or step a mass | Splay a buttress or narrow an arcology above a deck | Check usable depth at each level, including the sloping face |
| Sweep a profile along an edge | Make a continuous cornice, conduit or structural rib | Check joints and the sweep around bends against openings |
| Facet a cylinder, ring or radial plan | Wrap a service gallery around a core | Check the inside clearance at chords and landings |
| Branch or flare a support | Carry a broad cap above smaller entrances | Trace each branch to a grounded support and protect headroom |
| Project, hang or bridge a volume | Span a lane or put a room beneath a deck | Identify attachments, underside clearance and access at both ends |
| Carve a slot, court or shaft | Keep daylight, long views and a return route | Measure the remaining opening after solids and railings are built |
| Subdivide, join or remove a bay | Expose a former exterior wall inside a later room | Verify the actual opening, retained structure and resulting paths |

Prefer a small composition of available shapes. Before adding a generic primitive, show the smallest example that existing shapes cannot represent faithfully. For a faceted or simplified collision proxy, compare visual edges and physical edges at the tightest doorway, corner and underside. Include a negative fixture that a coarse approximation would miss. Keep any tolerance tied to its documented purpose.

### Worked section through a crossing

Suppose a lower lane climbs from 0.0 m to +0.6 m across the footprint of an elevated span. The deck surface is at +4.0 m and its vertical thickness is 0.6 m. The soffit is at +3.4 m. The least clear height is **2.8 m** at the uphill edge. A rib hanging another 0.3 m there leaves **2.5 m**. With a required clearance of 2.6 m, reject that placement. Moving the rib to a higher bay is one possible remedy.

Use the actual overlap and final solid in the check. Sampled center heights would miss the failure. For a tilted slab, include the horizontal displacement of the bottom corners when extruding along the normal. Inspect both adjacent spaces and declared joints. A rectangle inscribed in the top face proves nothing about the rest of the solid.

### Worked sequence around the viaduct

Keep one saved walk and the same camera poses throughout. A static drawing of an era is useful for B.1 and B.2. Applying changes to a world starts only after the [B.3 checks](plan-v6.md#p17b3-building-history) pass.

| Era | Intervention | What survives | Test from the street |
|---|---|---|---|
| 0 | Build an industrial viaduct beside workshop bays | Piers, track alignment and service lane | Walk below the future crossing and locate the end pier |
| 1 | Adapt the rail deck to a public street | Original supports and stair access | Enter the workshop and leave through an old loading opening above |
| 2 | Join a neighboring building across the lane | Both shells and the lower route | Walk across an occupied shared floor and then under that same room |
| 3 | Remove one bay and expose the old core | Anchored fragments and a second way out | Find the former exterior wall, the new light well and the way back |
| 4 | Fit small homes and a public terrace around the retained core | Shared access, service reserve and an open view down | Return to the old pier from a new entrance at a different height |

The old spans may repeat. Later rooms can fill one bay completely, leave another open and split a third around an existing stair. Give adjacent plots independent histories. For example, a long workshop can keep its roof while the neighbor loses a bay and gains a court. Show enough unaltered fabric to make that contrast legible.

### Market walk

Follow a [concentration of shops](architectural-direction.md#what-a-district-does) through a retained industrial frame. Keep an older residential stair open between two storefronts. Let the market grow busiest where the stair meets traffic from the lift. Draw the customer's path and the delivery path before placing signs or goods. Keep the three changes of scale readable in plain gray.

1. **Ramen counter.** Recess a serving hatch into a former maintenance bay on the stair landing. Give the vendor a rear door and the customer a place to stop clear of the stair. Leave a view down past the rail.
2. **Used robot shop.** Turn the corner into a deeper plot. A wide threshold admits bulky machines from the lane. A narrow customer entrance reaches the sales floor beside a repair bench recess. Connect the rear bay to the delivery passage.
3. **Market square.** Let the lane open into a court surrounded by several levels of shops. Climb a public stair to a gallery, pick out the shop entrance below and return to the counter by a second landing. Leave space above the frontages for future displays.

Trace the return as if the stalls were closed. Residents must still be able to reach their stair without crossing a shop. Walk the delivery passage separately. Check the tightest turn against the intended load and keep public steps clear. Ask where a player would stop for a meal, take a machine for repair and meet a group. Record the spatial clues they used. A row of identical bays with different signs fails this comparison.

### Sanctuary walk

Build a [cyber-religious landmark](architectural-direction.md#cyber-religious-architecture) into one existing structural bay. In this example a power relay occupies the space between two old viaduct piers. The neighborhood still uses its service stair. An added forecourt and nave give the relay a ceremonial approach. A smaller shrine recessed into the same complex on the return lane echoes the opening in the facade. This is a rare site in a mixed block. Reserve repeated sacred destinations along a street for religious districts.

```mermaid
flowchart TD
    A["Lower lane"] <--> B["Forecourt and gate"]
    B <--> C["Low vestibule"]
    C <--> D["Nave facing the relay"]
    D <--> E["Side aisle"]
    E <--> F["Stair to gallery"]
    F <--> G["Upper street"]
    E <--> H["Rear service passage"]
    H <--> I["Lane shrine"]
    I <--> A
    G -.->|"View across the void"| B
```

Solid links are two-way walks. The dotted view adds no portal. The relay and its dais are destinations for the eye. Keep the through-route clear of both.

| Section | Worked dimensions in the demo | Test |
|---|---|---|
| Approach | Lane at 0 m, forecourt and nave at +1.70 m, vestibule ceiling at +4.50 m | Fit the approach steps and landings. Verify 2.80 m clear under the lowest beam. |
| Main volume | Nave ceiling at +19.70 m, oculus between two deep ribs, ring underside at +11 m | Trace the ring's hangers into the retained frame. Walk around the dais and see the gate again from the rear aisle. |
| Side wing | Gallery and upper street at +6.80 m, local gallery ceiling at +10 m | Fit the 5.10 m climb in actual flights. Keep the stair clear of the ring and test the upper threshold in both directions. |
| Return | Rear passage descends to the lane, with the shrine recessed outside the walking width | Walk back to the start without using the gallery. Close the optional gallery link and repeat the lower loop. |

These heights are one possible section. Verify the final solids, run, risers, landings and clearances under [ADR-0002](../adr/ADR-0002-spatial-contracts.md). The gallery slab stops at the side of the nave. A single cut at +10 m across both spaces would erase the upper nave. Check the [camera study](../adr/ADR-0004-player-camera.md#cut-at-the-local-storey-top) from the vestibule, center aisle and gallery. Keep the tall hall's own upper boundary and avoid leaving a ring floating when its support is hidden. Report any visibility failure with the pose.

For a historical variant, preserve the original service route and move the public entrance into a former loading bay. Compare the hall before and after the conversion. Reject a shrine that narrows the active stair, a new support that blocks the return or a gallery that appears connected across a void. Apply the same S4 and S5 prerequisites as the viaduct sequence.

## Keep a proposed change honest

Use [ADR-0002](../adr/ADR-0002-spatial-contracts.md) for S1–S6 and its [edit rules](../adr/ADR-0002-spatial-contracts.md#transformations-and-cost). Keep the original program, thresholds, permissions and occupied footing in the comparison. Contact checks describe connectivity to an anchor. They do not certify load capacity.

| Attempt | Accept when | Deliberately break it |
|---|---|---|
| Occupy a reserve | The room fits its original envelope, has headroom and an accessible entrance | Let one corner cross a missing portion of the floor |
| Join buildings | Both openings are clear and a supported floor actually spans the intended rooms | Replace the removed wall with solid fragments or claim an unrelated slab |
| Cut a new path | The final path clears old and new solids, including fragments with new IDs | Leave a cut fragment or a pre-existing column in the path |
| Remove a structural bay | All retained parts still reach anchors and occupied footings remain valid under the relocation policy | Leave a cycle of parts supported only by each other |
| Add a second entrance | The new entrance works and old thresholds, IDs and access states survive | Rebuild with the shortcut closed and silently reopen it |

On failure, leave structure, access, collision, revision and event history unchanged. On success, compare incremental evaluation against a full rebuild, including neighboring owners and reversed processing order. Rewalk with the controller. Check the same setup with the shortcut closed.

## Keep the engine reusable

- **District demo** owns the plots, dimensions, combinations of forms, authored transformations, names and player questions.
- **Core** owns reusable geometry, identity and world rules under [ADR-0001](../adr/ADR-0001-STRATE.md). A support graph may have several incoming supports. A rendering parent alone cannot express that relation.
- **Sandbox** presents the result and diagnostic views under [ADR-0003](../adr/ADR-0003-player-visibility.md) and compares the [proposed visibility rules](../adr/ADR-0004-player-camera.md) against that baseline. A cut changes the view only. It must leave the collision and access model intact.

For P2, keep the same checks when authored choices become generated choices. Record the seed, rejected alternatives and any fallback. Test diversity in paths, profiles and histories as well as silhouette. See [Plan V6](plan-v6.md#p2-and-beyond).
