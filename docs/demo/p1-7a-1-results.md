# P1.7A.1 results

The two treatments of [ADR-0004](../adr/ADR-0004-player-camera.md) are playable next to the hybrid view, in one build. **A** removes the buildings that hide the figure and its route. **B** keeps them and opens them around the figure, as a sphere or as a projection.

```sh
cargo run --release -- --layout relief
```

Then press **B**, **N** and **H**. The game still starts in the hybrid view.

**Nothing is accepted and no default is chosen.** Scripts walked, turned and measured. They cannot tell whether the picture is pleasant, nor whether someone finds the way. The [playtest](#play-it-by-hand) decides.

![Street bend, lower lane, covered passage and terraced court in the four views](captures/p1-7a-1/streets.jpg)

![Mill stairs, roof crossing and service alley in the four views](captures/p1-7a-1/stairs-and-roofs.jpg)

The same walk in the four views, side by side: [the loop](clips/p1-7a-1/the-loop.mp4), [the other way around](clips/p1-7a-1/the-loop-backward.mp4).

## Play it by hand

| Key | Action |
|---|---|
| **B** | A or B. From the hybrid view, go to the last one used, B first |
| **N** | B as a sphere, or B as a projection |
| **H** | Hybrid baseline, and back |
| J / L, K, right drag, wheel, middle click | Turn and zoom, as before |
| 1 to 6, Backspace | Places of the walk, start |
| F12 | Save a defect with the treatment in use |

None of the three keys moves the figure, the camera or the world. The label at the bottom left names the treatment, the blockers by name, the height of the indoor cut, and what stays unresolved. `--clean` hides all text.

About fifteen minutes. Start from the courtyard, in the relief layout.

1. Press **B** and walk the loop once in B, without help. At the bend, in the passage and on the mill stairs, say where you would go next.
2. At the **passage mouth** (key 3), stop. Press **N** several times. Say which variant shows the way, and whether the sphere helps at all.
3. Press **B** several times at the same spot. Say what you lose when the building leaves.
4. Walk the loop again in A. Note each time something appears or leaves that you did not expect.
5. On the **roof crossing**, point at the lane you came along and at the lowest place you can see. Turn all the way around with L, in A then in B.
6. In the **service alley**, say whether the silhouette is enough. The treatments do nothing there.
7. Zoom in to 6 m and out to 55 m in the lane and on the crossing.
8. Press **H** wherever a view bothers you, and say whether the hybrid one is better there.
9. Then `--layout scale`: enter the residence, climb two storeys, turn back on a landing, and walk through the works. Say whether full walls hide too much.

Report anything wrong with F12. To launch directly in one view, add `--occlusion removal`, `sphere`, `projection` or `hybrid`.

## What was built

**The same policy for A and B**, outdoors:

| Situation | Rule |
|---|---|
| A building further than a neighbor hides more than 34 % of the figure or of the ground around it | It leaves as a whole after 0.1 s, and comes back 1.5 s after it hides less than 10 % |
| Neighbors together hide more than 60 % of the figure **and** 60 % of the ground | Severe after 0.25 s. Over once either falls under 35 % and 40 %, for 1.5 s |
| Anything less | Nothing moves. The silhouette shows the hidden part of the figure |

- **A neighbor** comes within 6 m of the figure at its own height, and stays one up to 8 m. Zoom and side do not enter into it.
- **The ground** is every floor within a 7 m walk, on a fixed grid of 1.5 m, with the way ahead.
- **The look** is taken on the built geometry, never on what is drawn. An opening cannot switch itself off.
- **Protected**: the floors within that walk with their rails and supports, and the ground itself. They never leave or open.
- **The camera** never moves on its own. It keeps the angle it had when the treatment was switched on.

**A** removes the blockers with their details, and keeps what ends below the ground in use. **B** opens the blockers only, in front of the figure and above its feet, with 4 m clear and 7 m at most, in 0.2 s, and closes in 0.35 s.

**Indoors**, the wing in use opens at the underside of the slab above the room. Walls stand whole up to it, and lower ones keep their height. The slab opens over this room only, and the next rooms stay closed. Orbit and zoom do not change the cut.

| Room | Floor | Cut at |
|---|---|---|
| Residence, hall over two storeys | 0.00 m | +6.40 m |
| Residence, corridor beside it | 0.00 m | +3.00 m |
| Infill, shop | 0.00 m | +3.50 m |
| Works, nave | 0.00 m | +25.00 m |

![Entering the residence, then climbing its stairs](captures/p1-7a-1/indoors.jpg)

No street, building or floor was changed. Two lists say which spaces are rooms and which owners are ground, and [nothing reads them](../../demos/district/src/setting.rs) but the camera.

## What was measured

### The loop

Both ways around, 2,454 images at 30 per second. "Hidden" means that more than 60 % of the figure and more than 60 % of the ground are still hidden after the treatment.

| | A | B, sphere | B, projection |
|---|---|---|---|
| Time hidden, there / back | 8 % / 8 % | **56 % / 56 %** | 9 % / 9 % |
| Figure still hidden, mean | 14 % / 15 % | 59 % / 60 % | 14 % / 15 % |
| Ground still hidden, mean | 19 % / 19 % | 63 % / 63 % | 26 % / 25 % |
| Buildings that leave or come back, per second | 1.1 | 1.5 | 1.5 |
| Back in less than 1.5 s, or gone for less than 1 s | 0 | 0 | 0 |

For B, a building that stops being removed and starts to open counts as two events.

- **The sphere misses the facade more than half of the time.** The camera looks down at 40°, so a tall neighbor crosses the line of sight well beyond 7 m. This is the miss that the ADR expected. It is recorded, and nothing makes up for it.
- **The severe case is the rule here, not the exception.** It holds for 83 % of the loop. With walls at full height, neighbors hide the street almost everywhere.
- **Where the time goes.** Under A and the projection, most of what remains hidden is behind the ground itself: the rim of the Sink and the hill.

### Every floor, from eight sides

Each floor at its center, eight sides, three distances, after everything has settled. 2,976 views in relief and 1,752 in scale.

| Still hidden | A | B, sphere | B, projection |
|---|---|---|---|
| Relief, outdoors | 11.6 % | 56.4 % | 11.4 % |
| Scale, outdoors | 9.1 % | 46.1 % | 6.4 % |
| Indoors, either layout | 22.8 % | 22.8 % | 22.8 % |

**These remain failures: no side helps, at some distance.**

| Place | Why | Treatments |
|---|---|---|
| `residence/first/3`, all three distances | Full walls around a narrow landing | All |
| `residence/flat/hall` close, `works/aisle` at the default distance | Full walls | All |
| `low/passage`, from afar | The viaduct would leave, but it carries the upper city | A and the sphere |
| 10 more floors or so in the relief passages, conduit and arch | The facade is out of reach | Sphere only |

### Cost

Core i7-12700K, RTX 4080 SUPER, 2800 × 1575, no VSync, `--bench-walk` on relief, three passes, one view after the other. Walk, range or value over all passes.

| | Hybrid | A | B, sphere | B, projection |
|---|---|---|---|---|
| Frame, median | 5.03 to 5.06 ms | 5.02 to 5.04 | 5.02 to 5.06 | 5.03 to 5.05 |
| Frame, p95 | 6.1 to 7.0 ms | 6.7 to 7.2 | 6.8 to 7.2 | 7.0 to 7.1 |
| GPU, median | 1.34 ms | 1.33 to 1.34 | 1.35 to 1.36 | 1.44 to 1.46 |
| View decision, p95 | 1.8 ms | 2.0 | 1.7 | 1.7 |
| Sections update, median | 0.24 ms | 0.19 | 0.30 | 0.30 |

The median frame is the same. The projection takes 0.1 ms more of the GPU.

### Stability

- **At rest**, no pixel changes in the seven places examined in relief, in any view. That is a small part of the floors: the survey was stopped after two minutes.
- **On every floor of relief**, a jump settles in its first frame and nothing changes over the next 30.
- **In motion**, the mean change between two images is 3.7 for hybrid, 3.4 for A, 4.1 for the sphere and 3.9 for the projection, out of 255. This measure counts the walk itself.

## What was checked

Fifteen scenarios play ADR-0004 in the whole application, without a window. Ten smaller checks cover the keys, the opening, the transitions, the recording and the two lists.

`cargo test --workspace`: 536 pass, 25 of them new. Four are ignored, three as before and the survey above. `cargo fmt` and Clippy are clean.

| Scenario | Result |
|---|---|
| Low wall, post across the figure, tower beside or behind | Nothing leaves and nothing opens |
| Alley under a tower of 3, 4, 10 and 20 storeys | Severe each time, same blocker for all |
| Two blockers, rear wall within 4 m, facade behind | Only the two in front are treated. At rest, on foot, and stopped again |
| Facade nine meters away | The sphere misses it, the projection does not |
| Exterior stairs of the mill and the service, both ways | The floor in use stays and nothing floats, at every frame |
| Full turn at three distances, in A and B | The same |
| Rooms of scale, turning and zooming | The cut stays at the local ceiling and no radial opening appears |
| Climb with hesitations at each change | One change of storey each time |
| Same walk in hybrid, A and both B | Same steps. Same camera and same decisions for A and B |
| B, N and H | Same footing and same camera before and after |

## Limits

- **Nobody has played it yet.** Manual camera corrections, reading the next turn and recognizing the lane below need a person.
- **Full walls hide the figure indoors** in about one view out of four. That is what the ADR asks for, and the tall works are the worst case: their walls stand 25 m high.
- **The service alley and the lane under the bridge keep the silhouette only.** The street beside them is readable, so the obstruction does not count as severe, yet the alley itself is not visible.
- **A tower that carries another building stays.** Removing both would empty the upper city. The label says so.
- **Hybrid has no such figures.** It cuts section by section, and the measure above reads whole buildings. Compare it by eye.
- **The thresholds are starting values**, chosen on this walk.

## Reproduce

```sh
cargo run --release -- --layout relief --occlusion projection                                          # start in one view
cargo run --release -- --layout relief --record <directory> --clip the-loop --occlusion removal        # images, trace.csv, and the reasons in reasons.csv
cargo run --release -- --layout relief --record <directory> --clip the-loop --occlusion sphere --clean # the same without text
cargo run --release -- --layout relief --capture <directory> --occlusion projection --clean            # the places of the walk
cargo run --release -- --layout relief --bench-walk --occlusion projection                             # frame and system times
cargo test -p strate-sandbox study::                                                                   # the scenarios
cargo test -p strate-sandbox every_side -- --ignored --nocapture                                       # every floor, from eight sides
```
