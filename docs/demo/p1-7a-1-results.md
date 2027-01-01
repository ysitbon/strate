# P1.7A.1 results

The two treatments of [ADR-0004](../adr/ADR-0004-player-camera.md) are playable next to the hybrid view, in one build. **A** removes the buildings that hide the figure and its route. **B** keeps them, and makes everything between the camera and the figure transparent.

```sh
cargo run --release -- --layout relief
```

Then press **B** and **H**. The game still starts in the hybrid view.

**Nothing is accepted and no default is chosen.** Scripts walked, turned and measured. They cannot tell whether the picture is pleasant, nor whether someone finds the way. The [playtest](#play-it-by-hand) decides.

![Street bend, lower lane, covered passage and terraced court in the three views](captures/p1-7a-1/streets.jpg)

![Mill stairs, roof crossing, above the lane and service alley in the three views](captures/p1-7a-1/stairs-and-roofs.jpg)

The same walk in the three views, side by side: [the loop](clips/p1-7a-1/the-loop.mp4), [the other way around](clips/p1-7a-1/the-loop-backward.mp4).

## Play it by hand

| Key | Action |
|---|---|
| **B** | A or B. From the hybrid view, go to the last one used, B first |
| **H** | Hybrid baseline, and back |
| J / L, K, right drag, wheel, middle click | Turn and zoom, as before |
| 1 to 6, Backspace | Places of the walk, start |
| F12 | Save a defect with the treatment in use |

Neither key moves the figure, the camera or the world. The label at the bottom left names the treatment. In A it lists the blockers and what stays unresolved. In B it tells how much of the figure and of the ground would be hidden without the cone, and how much still is. `--clean` hides all text.

About fifteen minutes. Start from the courtyard, in the relief layout.

1. Press **B** and walk the loop once in B, without help. At the bend, in the passage and on the mill stairs, say where you would go next.
2. Say whether the cone is **wide enough**. It is clear over 4 m around the figure and ends at 7 m.
3. Press **B** several times at the same spot. Say what you lose when the building leaves.
4. Walk the loop again in A. Note each time something appears or leaves that you did not expect.
5. On the **roof crossing**, point at the lane you came along and at the lowest place you can see. Turn all the way around with L, in A then in B.
6. In the **service alley** and the **covered passage**, compare A and B. A leaves only a silhouette in the alley. B shows the surroundings of the figure and nothing of the city.
7. Zoom in to 6 m and out to 55 m in the lane and on the crossing.
8. Press **H** wherever a view bothers you, and say whether the hybrid one is better there.
9. Then `--layout scale`: enter the residence, climb two storeys, turn back on a landing, and walk through the works. Compare A, where full walls hide the figure, with B, which goes through them.

Report anything wrong with F12. To launch directly in one view, add `--occlusion removal`, `cone` or `hybrid`.

## What was built

**B, the cone.** It goes from the camera to the torso of the figure. Everything in it is transparent: buildings near or far, walls, roofs, bridges and the ground, outdoors and indoors.

- **It is always there.** It waits for no threshold and no delay. It only shows where something is in the way.
- **It is clear over 4 m** around the figure, and fades out up to 7 m. It looks the same size at any depth.
- **It stops at the figure.** What stands behind it, beside it or below its feet stays whole.
- **The floor in use never opens.** The other floors within a 7 m walk show the way, so they open only when they hide more than 20 % of the figure: the upper flight of a stair, or the bridge overhead.

The first version of B waited for a severe obstruction and opened its confirmed blockers only. The owner asked for the cone instead.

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

![Hall, stairs and room of the residence, then the nave of the works, in B](captures/p1-7a-1/indoors.jpg)

No street, building or floor was changed. Two lists say which spaces are rooms and which owners are ground, and [nothing reads them](../../demos/district/src/setting.rs) but the camera.

## What was measured

### The loop

Both ways around, 2,454 images at 30 per second. "Hidden" means that more than 60 % of the figure and more than 60 % of the ground are still hidden after the treatment.

| | A | B |
|---|---|---|
| Time hidden, there / back | 8 % / 8 % | **0 % / 0 %** |
| Figure still hidden, mean | 14 % / 15 % | 0.1 % / 0.1 % |
| Ground still hidden, mean | 19 % / 19 % | 13 % / 13 % |
| Buildings that leave or come back, per second | 1.1 | None |

- **Without any treatment**, 84 % of the figure and 84 % of the ground would be hidden on average.
- **At worst**, the cone leaves half of the figure hidden, for 3 images out of 1,225. That is the time a floor takes to open.
- **The severe case of A is the rule here, not the exception.** It holds for 83 % of the loop. With walls at full height, neighbors hide the street almost everywhere.
- **What A leaves hidden** is mostly behind the ground itself: the rim of the Sink and the hill.

### Every floor, from eight sides

Each floor at its center, eight sides, three distances, after everything has settled. 2,976 views in relief and 1,752 in scale.

| Still hidden | A | B |
|---|---|---|
| Relief, outdoors | 11.6 % | **0 %** |
| Scale, outdoors | 9.1 % | **0 %** |
| Indoors, either layout | 22.8 % | **0 %** |

**These remain failures of A: no side helps, at some distance.**

| Place | Why |
|---|---|
| `residence/first/3`, all three distances | Full walls around a narrow landing |
| `residence/flat/hall` close, `works/aisle` at the default distance | Full walls |
| `low/passage`, from afar | The viaduct would leave, but it carries the upper city |

### Cost

Core i7-12700K, RTX 4080 SUPER, 2800 × 1575, no VSync, `--bench-walk` on relief, three passes, one view after the other. Walk, range or value over all passes.

| | Hybrid | A | B |
|---|---|---|---|
| Frame, median | 4.76 to 4.84 ms | 4.65 to 4.70 | 4.75 to 4.85 |
| Frame, p95 | 7.2 to 7.7 ms | 6.2 to 6.9 | 7.4 to 7.6 |
| GPU, median | 1.34 to 1.35 ms | 1.32 | 1.64 to 1.66 |
| View decision, p95 | 1.9 ms | 2.4 | 1.6 |
| Sections update, median | 0.23 ms | 0.20 | 0.35 |

The median frame is the same. The cone takes 0.3 ms more of the GPU, because every building asks the shader whether it stands in the way.

### Stability

- **At rest**, no pixel changes in the 17 places examined in relief, in any view. That is a part of the floors: the survey was stopped after 85 seconds.
- **On every floor of relief**, a jump settles in its first frame and nothing changes over the next 30.
- **In motion**, the mean change between two images is 3.7 for hybrid, 3.4 for A, and 4.2 for the cone, out of 255. This measure counts the walk itself, and a city that stays whole moves more on screen.

## What was checked

Sixteen scenarios play ADR-0004 in the whole application, without a window. Ten smaller checks cover the keys, the cone, the transitions, the recording and the two lists.

`cargo test --workspace`: 536 pass, 25 of them new. Four are ignored, three as before and the survey above. `cargo fmt` and Clippy are clean.

| Scenario | Result |
|---|---|
| Every floor of both layouts, from eight sides | The cone leaves at most 20 % of the figure hidden |
| Low wall, post across the figure, tower beside or behind | Neither removes anything. B shows the figure behind the wall, A leaves it to the silhouette |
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

- **Nobody has played it yet.** Manual camera corrections, reading the next turn and recognizing the lane below need a person.
- **The cone shows little of the way.** In the covered passage or the service alley, the screen is a plain roof with an opening of 7 m. The next turn may be out of it.
- **Solid buildings are hollow.** Where the cone cuts one in front of a stair, its dark inside shows below the feet.
- **In A, full walls hide the figure indoors** in about one view out of four, as the ADR asks. The service alley and the lane under the bridge keep the silhouette only.
- **In A, a tower that carries another building stays.** Removing both would empty the upper city. The label says so.
- **Hybrid has no such figures.** It cuts section by section, and the measure above reads whole buildings. Compare it by eye.
- **The thresholds are starting values**, chosen on this walk.

## Reproduce

```sh
cargo run --release -- --layout relief --occlusion cone                                                # start in one view
cargo run --release -- --layout relief --record <directory> --clip the-loop --occlusion removal        # images, trace.csv, and the reasons in reasons.csv
cargo run --release -- --layout relief --record <directory> --clip the-loop --occlusion cone --clean   # the same without text
cargo run --release -- --layout relief --capture <directory> --occlusion cone --clean                  # the places of the walk
cargo run --release -- --layout relief --bench-walk --occlusion cone                                   # frame and system times
cargo test -p strate-sandbox study::                                                                   # the scenarios
cargo test -p strate-sandbox every_side -- --ignored --nocapture                                       # every floor, from eight sides
```
