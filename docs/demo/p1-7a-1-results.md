# P1.7A.1 results

The two treatments of [ADR-0004](../adr/ADR-0004-player-camera.md) are playable next to the hybrid view, in one build. **A** removes the buildings that hide the figure and its route. **B** keeps them, and opens a cone through what hides the figure or its next steps.

```sh
cargo run --release -- --layout relief
```

Then press **B** and **H**. The game still starts in the hybrid view.

**The owner played the first cone and rejected it.** On the mill stairs the figure showed, and the steps that lead to the landing did not read, because too much around them was transparent. B is revised below. **Its new verdict is pending, nothing is accepted and no default is chosen.**

![Mill stairs from the approach to the arrival: rejected B, revised B, and A](captures/p1-7a-1/mill.jpg)

![Service stair and alley in the same three views](captures/p1-7a-1/service.jpg)

![Street bend, roof crossing, covered passage and its mouth in the same three views](captures/p1-7a-1/streets.jpg)

Same walk, same camera, side by side:

| Clip | What it shows |
|---|---|
| [Up the mill](clips/p1-7a-1/up-the-mill.mp4) | From the lower court to the north roof, with a stop and one step back on the turn |
| [Down the mill](clips/p1-7a-1/down-the-mill.mp4) | The same way down |
| [Around the mill turn](clips/p1-7a-1/around-the-mill-turn.mp4) | At rest: a full turn, then 12 m and 55 m |
| [Down](clips/p1-7a-1/down-the-service.mp4) and [up the service stair](clips/p1-7a-1/up-the-service.mp4) | South roof, landing, alley, street |
| [The loop](clips/p1-7a-1/the-loop.mp4) | The whole walk |

## Play it by hand

| Key | Action |
|---|---|
| **B** | A or B. From the hybrid view, go to the last one used, B first |
| **H** | Hybrid baseline, and back |
| J / L, K, right drag, wheel, middle click | Turn and zoom, as before |
| 1 to 6, Backspace | Places of the walk, start |
| F12 | Save a defect with the treatment in use |

Neither key moves the figure, the camera or the world. The label at the bottom left names the treatment. In A it lists the blockers and what stays unresolved. In B it tells how much is hidden without the cone and with it, which parts open, and which ones stay in the way and why. `--clean` hides all text.

**Short walk, three minutes.** Start with `--occlusion cone`, on the mill stairs: court, gate, turn, north roof. Stop on the turn, go back one step, and turn around with L. Say where the next step is before you take it. Then come back down. Do the same from the south roof to the service alley.

About fifteen minutes. Start from the courtyard, in the relief layout.

1. Press **B** and walk the loop once in B, without help. At the bend, in the passage and on the mill stairs, say where you would go next.
2. Say whether **what stays** is enough to understand the stair, and whether anything still opens that should not. The cone is clear over 4 m around the figure and ends at 7 m.
3. Press **B** several times at the same spot. Say what you lose when the building leaves.
4. Walk the loop again in A. Note each time something appears or leaves that you did not expect.
5. On the **roof crossing**, point at the lane you came along and at the lowest place you can see. Turn all the way around with L, in A then in B.
6. In the **service alley** and the **covered passage**, compare A and B. A leaves only a silhouette in the alley. B shows the surroundings of the figure and nothing of the city.
7. Zoom in to 6 m and out to 55 m in the lane and on the crossing.
8. Press **H** wherever a view bothers you, and say whether the hybrid one is better there.
9. Then `--layout scale`: enter the residence, climb two storeys, turn back on a landing, and walk through the works. Compare A, where full walls hide the figure, with B, which goes through those in the way.

Report anything wrong with F12. To launch directly in one view, add `--occlusion removal`, `cone` or `hybrid`.

## What was built

**B, the cone.** It goes from the camera to the torso of the figure. Sightlines decide what may open, and the cone decides where on that obstacle to open.

- **Lines** go to the figure, to every floor within 3 m on foot, and along the way ahead: treads, turns and landings. They cross the built geometry, never what is drawn, so an opening cannot close itself.
- **A part opens** if it hides the figure or the next steps where the cone can clear them. Lying in the cone is not enough. Every blocker in a row opens, with its ledges and panes.
- **It is clear over 4 m** around the figure, and fades out up to 7 m, as before. It stops at the figure.
- **The floor in use, its rails and low parapets never open**, from the first frame.
- **Other floors and the wall between two flights** of one stair open around the figure only, over 1.2 m, and only when they hide it.
- **What carries or edges the route**, such as a retaining wall or a post, opens over 2.6 m.

**Why the first cone failed.** It opened whatever its circle crossed, short of the floors nearby.

| On the mill stairs, in the rejected version | Cause |
|---|---|
| The core between the two flights is gone | False opening. It hides neither the figure nor the next steps from the turn |
| The annex, the gate and the facade beside the stair are gone | False openings |
| The hole shows dark insides below the feet | Consequence of opening solids that hid nothing |
| The exit is out of sight at the turn | Not transparency: a roof in front hides it beyond the 7 m of the cone. This one remains |

![The revised cone, and the surfaces that it opens in red](captures/p1-7a-1/mask.jpg)

Two faults of the measure came out on the way, and both hid failures:

- **A camera inside a tower** was taken to see none of its walls. Towers are drawn in pieces, and the next piece shows.
- **Window panes** were left out as ornaments. They are opaque, and hid the figure in the works and the courtyard.

**A, the removal**, outdoors:

| Situation | Rule |
|---|---|
| A building further than a neighbor hides more than 34 % of the figure or of the ground around it | It leaves as a whole after 0.1 s, and comes back 1.5 s after it hides less than 10 % |
| Neighbors together hide more than 60 % of the figure **and** 60 % of the ground | Severe after 0.25 s. Over once either falls under 35 % and 40 %, for 1.5 s |
| Anything less | Nothing moves. The silhouette shows the hidden part of the figure |

- **A neighbor** comes within 6 m of the figure at its own height, and stays one up to 8 m. Zoom and side do not enter into it.
- **The ground** is every floor within a 7 m walk, on a fixed grid of 1.5 m, with the way ahead.
- **The look** is taken on the built geometry, never on what is drawn. A removal cannot switch itself off.
- **Protected**: the floors within that walk with their rails and supports, and the ground itself. They never leave.
- **The camera** never moves on its own, in A or B. It keeps the angle it had when the treatment was switched on.

**A** removes the blockers with their details, and keeps what ends below the ground in use.

**Indoors, in A and B**, the wing in use opens at the underside of the slab above the room. Walls stand whole up to it, and lower ones keep their height. The slab opens over this room only, and the next rooms stay closed. Orbit and zoom do not change the cut.

| Room | Floor | Cut at |
|---|---|---|
| Residence, hall over two storeys | 0.00 m | +6.40 m |
| Residence, corridor beside it | 0.00 m | +3.00 m |
| Infill, shop | 0.00 m | +3.50 m |
| Works, nave | 0.00 m | +25.00 m |

![Stairs, half landing and room of the residence, works and courtyard: rejected B, then revised B](captures/p1-7a-1/indoors.jpg)

No street, building or floor was changed. Two lists say which spaces are rooms and which owners are ground, and [nothing reads them](../../demos/district/src/setting.rs) but the camera.

## What was measured

### Stairs, step by step

Both ways on each route, one look every 0.1 s, read from the sections as drawn, fades included. The rejected and the revised B are judged by the same rule.

| Route | | Figure hidden | Next steps hidden | Opened for nothing: rails, next floors, stair cores | Opened for nothing: the rest |
|---|---|---|---|---|---|
| Mill | Rejected B | 0.0 % | 5.8 % | 1.0 m² | 75 m² |
| | **Revised B** | 0.4 % | **18.6 %** | **0 m²** | **35 m²** |
| | A | 4.4 % | 13.9 % | | |
| Service stair | Rejected B | 1.6 % | 10.5 % | 18.8 m² | 103 m² |
| | **Revised B** | 1.5 % | 13.6 % | **0.4 m²** | **51 m²** |
| | A | 10.0 % | 16.3 % | | |
| Roof crossing | Rejected B | 0.0 % | 0.4 % | 13.6 m² | 5 m² |
| | **Revised B** | 0.0 % | 0.5 % | **0 m²** | **0 m²** |
| | A | 0.0 % | 0.5 % | | |
| Loop, without the stairs | Rejected B | 0.0 % | 11.3 % | 4.8 m² | 100 m² |
| | **Revised B** | 0.4 % | 18.8 % | **0.1 m²** | **61 m²** |
| | A | 35.8 % | 38.9 % | | |
| Residence | Rejected B | 0.7 % | 5.0 % | 1.2 m² | 55 m² |
| | **Revised B** | 0.5 % | 9.7 % | **0 m²** | **18 m²** |
| | A | 33.5 % | 47.8 % | | |

- **On protected surfaces**, the floor in use and its rails lose nothing at any step. What is left in the fourth column is next floors and stair cores that close half a second late.
- **At rest**, 16 places from eight sides and three distances: no part opens unless it hides something, except ledges fixed to one that does. What the table still counts are those ledges, and walls that close half a second late.
- **The price is the hidden next steps.** More of the next steps stays hidden, above all behind the core of the mill, which now keeps its shape.
- **With the two faults of the measure corrected**, the revised B hides 0.4 % of the figure on the mill, 3.7 % on the service stair and 0.7 % on the loop. The figure disappears while a new obstacle fades out. In the recorded clips this never lasts more than 3 images at 30 per second.

### A wider opening

The core is the only part that still hides much of the mill route, up to half of the next steps behind it for a moment. Opening it twice as wide brings the hidden steps from 18.8 % to 14.6 % with the corrected measure. It also dissolves the core again, which is what the playtest rejected. **The narrow opening stays**, and the radii of the cone are unchanged.

![The core opened over 1.2 m, over 2.4 m, and A](captures/p1-7a-1/wider.jpg)

Retaining walls and posts looked different: nothing is lost by opening them over 2.6 m. Hidden steps fall from 35 % to 16 % on the service stair and from 32 % to 19 % on the loop.

### The loop

Both ways around, 2,454 images at 30 per second. "Hidden" means that more than 60 % of the figure and more than 60 % of the ground are still hidden after the treatment. These figures leave out the fades.

| | A | B, revised |
|---|---|---|
| Time hidden, there / back | 8 % / 8 % | **0 % / 0 %** |
| Figure still hidden, mean | 14 % / 15 % | 0 % / 0 % |
| Next steps still hidden, mean | 19 % / 20 % | **12 % / 11 %** |
| Ground within 7 m still hidden, mean | 19 % / 19 % | 23 % / 23 % |

- **Without any treatment**, 84 % of the figure and 84 % of the ground would be hidden on average.
- **The ground of B went from 13 % to 23 %.** Nothing opens any more for ground that is not among the next steps.
- **The severe case of A is the rule here, not the exception.** It holds for 83 % of the loop. With walls at full height, neighbors hide the street almost everywhere.
- **What A leaves hidden** is mostly behind the ground itself: the rim of the Sink and the hill.

### Every floor, from eight sides

Each floor at its center, eight sides, three distances, after everything has settled. 2,976 views in relief and 1,752 in scale.

| Still hidden | A | B, revised |
|---|---|---|
| Relief, outdoors | 11.6 % | **0 %** |
| Scale, outdoors | 9.1 % | **0 %** |
| Indoors, either layout | 30.2 % | **0 %** |

A view counts when more than 60 % of the figure and of the ground are hidden. Indoors, A was reported at 22.8 %: the measure took slabs that stay beside the room for open. The images of A are the same as before, short of a few pixels that also differ between two launches of one build.

**These remain failures of A: no side helps, at some distance.**

| Place | Why |
|---|---|
| `residence/first/3`, all three distances | Full walls around a narrow landing |
| `residence/hall` and `residence/flat/hall` close, `works/aisle` at the default distance | Full walls |
| `low/passage`, from afar | The viaduct would leave, but it carries the upper city |

### Cost

Core i7-12700K, RTX 4080 SUPER, 2800 × 1575, no VSync, `--bench-walk` on relief, one view after the other. Three passes of the walk for each run.

| | Hybrid | A | Rejected B | Revised B |
|---|---|---|---|---|
| Frame, median | 4.99 to 5.01 ms | 4.99 to 5.02 | 4.98 to 5.04 | 4.95 to 5.33 |
| Frame, p95 | 5.8 to 6.1 ms | 5.8 to 6.2 | 5.6 to 6.6 | 6.0 to 8.0 |
| GPU, median | 1.34 ms | 1.33 | 1.62 | **1.48** |
| View decision, median / p95 | 0.01 / 1.8 ms | 0.01 / 2.7 | 0.01 / 1.5 | 0.06 / **3.0** |
| Sections update, median | 0.23 ms | 0.22 | 0.34 | 0.47 |

The GPU gains because fewer sections ask the shader. The processor pays for the evidence: the view decision doubles at its worst. A second run of hybrid and the end of one run of A are left out, because something else slowed the computer threefold. The same happened for a moment in the second pass of the revised B, which gives its highest values.

### Stability

**At rest**, no pixel changes in any view, in the 5 places examined with the revised cone. That is one place out of eight.

## What was checked

`cargo test --workspace`: 547 pass, 6 surveys are left out. `cargo fmt` and Clippy are clean.

**Eleven new scenarios read what is really taken from each surface**, easing included, and not what the rule meant to do. Nine of them were written first and all nine failed on the rejected cone.

| New scenario | Result |
|---|---|
| Rear wall at (−0.3, 1.1, 4.0), where the cone alone takes 89 % | Nothing is taken |
| Wall beside every line of sight, with and without a blocker in front | Nothing is taken |
| Two and three blockers in a row, at rest and on foot | All open and stay open. The rear wall stays whole |
| Nothing in the way | Nothing opens |
| Landing with a rail, two flights and the wall between them, from three sides | All whole. The wall in front opens |
| The same wall when it hides the figure | It opens around the figure only |
| Jump to another floor, and A, B and hybrid in turn | The footing and its rails are whole in the first frame |
| Mill, service and residence stairs, both ways, every 0.1 s | The footing and its rails never open |
| 16 places, eight sides, three distances | Every opening hides something |
| Every place of both layouts, at three distances | The figure shows. This one found the panes |
| Camera inside a tower | The tower opens |

The earlier scenarios still hold:

| Scenario | Result |
|---|---|
| Every floor of both layouts, from eight sides | The cone leaves at most 20 % of the figure hidden |
| Low wall, post across the figure, tower beside or behind | A removes nothing. B shows the figure behind the wall, A leaves it to the silhouette |
| Alley under a tower of 3, 4, 10 and 20 storeys | A removes the tower each time, B goes through it |
| Two blockers, rear wall within 4 m, facade behind | A removes the two in front only. At rest, on foot, and stopped again |
| Facade nine meters away | Both show the figure |
| Exterior stairs of the mill and the service, both ways | The floor in use stays and nothing floats, at every frame |
| Full turn at three distances, in A and B | The same |
| Rooms of scale, turning and zooming | The cut stays at the local ceiling |
| Climb with hesitations at each change | One change of storey each time |
| Same walk in hybrid, A and B | Same steps, and the same camera for A and B |
| B and H | Same footing and same camera before and after |

## Limits

- **Nobody has played the revised B yet.** Scripts cannot tell whether someone finds the way.
- **The cone still shows little of the way.** In the covered passage or the service alley, the screen is a plain roof with an opening of 7 m. The next turn may be out of it, as on the mill turn.
- **The core of the mill hides part of the next steps** from the gate and the first flight.
- **At the mouth of the covered passage, the steps down no longer show.** The rejected B showed them. Two pieces of the conduit house stay in front, `south/2` and `vault/2`. Each hides 5 to 7 % of the next steps, under the 8 % that open a part.
- **A part opens as a whole or not at all.** Near the mill gate, the piers of the arcade open one by one, and some stay as stubs. The same happens around a room of the residence.
- **Solid buildings are hollow.** Where the cone cuts one that is really in the way, its dark inside can show. It is rarer than before.
- **The figure can vanish for up to 0.1 s** while a tower that slides in front of it fades out.
- **In A, full walls hide the figure indoors** in about three views out of ten, as the ADR asks. The service alley and the lane under the bridge keep the silhouette only.
- **In A, a tower that carries another building stays.** Removing both would empty the upper city. The label says so.
- **Hybrid has no such figures.** It cuts section by section, and the measure above reads whole buildings. Compare it by eye.
- **The thresholds are starting values**, chosen on this walk.

## Reproduce

```sh
cargo run --release -- --layout relief --occlusion cone                                                # start in one view
cargo run --release -- --layout relief --record <directory> --clip the-loop --occlusion removal        # images, trace.csv, and the reasons in reasons.csv
cargo run --release -- --layout relief --record <directory> --clip up-the-mill --occlusion cone --clean # the same without text
cargo run --release -- --layout relief --capture <directory> --occlusion cone --clean                  # the places of the walk
cargo run --release -- --layout relief --bench-walk --occlusion cone                                   # frame and system times
cargo test -p strate-sandbox study::                                                                   # the scenarios
cargo run --release -- --layout relief --capture <directory> --occlusion cone --clean --paint mask       # the same places, with what opens in red
cargo test --release -p strate-sandbox every_side -- --ignored --nocapture                             # every floor, from eight sides
cargo test --release -p strate-sandbox along_the_stairs -- --ignored --nocapture                       # what each route loses
PLACES=mill-stairs cargo test --release -p strate-sandbox what_is_in_the_way -- --ignored --nocapture  # every part in the way of one place
```
