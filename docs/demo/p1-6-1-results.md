# P1.6.1 results

An investigation of the flicker that the project owner had seen since P1.5, with the tools to report and replay it.

**Confirmed in play.** The project owner tested the merged result by hand, and the reported flicker is no longer visible. Three causes of flicker at rest were reproduced, isolated and corrected on both layouts. No capture of the original defect was available, so the scripts alone could not prove that these were the patches seen in play. Every figure below comes from scripts.

The world did not change: no part, collision, support, route or identifier moved. Only the drawing did.

## Why the earlier check missed it

The P1.5 check stood in 16 chosen views, 22 on the section, and gave every frame the same duration. On `main` it finds 2 changing pixels on the first layout and 9 on the second. The new survey stands on every walkway of both layouts, 205 places, and also lets frames vary in length as they do on a real display.

| Changing pixels at rest, 1600 × 900 | P1 district before | after | Section before | after |
|---|---|---|---|---|
| Hybrid view, even frames | 271 | 0 | 126 | 0 |
| Hybrid view, uneven frames | 1,017 | 0 | 525 | 0 |
| Occlusion off | 56 | 0 | 107 | 0 |
| Largest patch | 216 | 0 | 65 | 0 |
| Places with a change, hybrid view, uneven frames | 46 of 89 | 0 | 38 of 116 | 0 |

A pixel counts as soon as it moves by more than 4 levels of 256 between two of 24 consecutive images. Each build ran alone on the machine, one process at a time. *Before* is the renderer of `main` with the new tools added, since `main` cannot visit the walkways.

The reference views, each drawn in 13 ways, give 494 series of images. None has a changing pixel with the new build.

## Causes

### Cuts in the plane of a natural top

The hybrid view cuts walls 0.8 m above the floor in view. A window sill 0.8 m high then shares a plane with the wall cut beside it. P1.5 gave [shared planes](p1-5-results.md#flicker-at-rest) an owner once and for all, from faces that never move. A cut makes a new face, which follows the figure.

| Before | Changing pixels before | After |
|---|---|---|
| ![Stair of the Toll House](captures/p1-6-1/cut-stair.jpg) | ![Heat map](captures/p1-6-1/cut-stair-heat.jpg) | ![After](captures/p1-6-1/cut-stair-after.jpg) |
| ![Front of the infill](captures/p1-6-1/cut-shop.jpg) | ![Heat map](captures/p1-6-1/cut-shop-heat.jpg) | ![After](captures/p1-6-1/cut-shop-after.jpg) |

Brown marks the faces of a cut. They tore through the ledge and the sills beside them, and the tears moved with the camera.

**Evidence.** The largest patch at rest, 216 pixels at the foot of the Toll House stair, joins the cut base of the lodging and a string course of the annex, 28.504 m from the camera for both. Without the fix, a headless test finds 21 such pairs, only at the three places where the survey saw patches. Changing the drawing order alone would hide the blinking and leave a pattern that crawls on these planes.

**Fix.** A cut stops 6 mm under any natural top that it would meet. The rule reads shapes, so it holds for any layout. It names no place and no part.

### Pixels exactly as far on two surfaces

Two parts that cross meet along a line. On that line, about one pixel in 6,000 gets exactly the same depth from both, and the last one drawn shows. Bevy culls instances on the GPU, which lists the survivors in the order its threads finish. That order changes from one image to the next, so these pixels blink. Edge smoothing then stretches each one into a run of 4 to 12.

![Blinking pixels along edges, enlarged](captures/p1-6-1/ties.png)

This matches the wording of the report, *where pieces of architecture overlap*. It also depends on the view: a step to the side removes one blinking point and creates another.

**Evidence.** Take the final build and let the GPU choose the order again, with `--any-order`. Of the 205 places, 59 blink in the hybrid view: 54 pixels on the first layout, 43 on the section, never more than 8 together. With the stable order, none does. With occlusion off, as many or more pixels blink, so masking plays no part.

**Fix.** The game now culls on the CPU, which keeps a stable order. Vertices, depths and offsets are untouched, so no surface gains a bias. P1.5 had [rejected a fixed order](p1-5-results.md#flicker-at-rest) because it would only hide shared planes. Those are now separated by geometry, and what is left are single pixels that no offset can separate: parts that cross always cross somewhere.

### A camera that never quite stops

The camera and the figure closed a share of the remaining distance at each frame. The rounding of that share depends on the duration of the frame, so the camera kept trembling by one or two millionths of a meter. That is enough for an edge that falls between two pixels to switch sides.

**Evidence.** With even frames the camera stands still, which is why the earlier probe saw nothing of it. With uneven frames, the P1 district went from 271 to 1,017 changing pixels and the section from 126 to 525. A headless test catches the movement without a GPU.

**Fix.** The camera ends on its target once it is within 0.1 mm, less than a hundredth of a pixel. The figure does the same with its heading.

### Also corrected, without a visible effect

Several systems shared data without a declared order. One of them could read the region around the figure before or after its update. Reversing that pair on purpose changed no image in the walks tried here, so it explains none of the flicker. The order is now declared, and a test fails when two systems share data without one.

## In motion

`--sweep` creeps, walks, stops, turns back and stops again. It plays each walk twice. Any difference between the two comes from the renderer, since the walk is the same.

| Pixels that differ between two passes, hybrid view | Before | After |
|---|---|---|
| P1 district, foot of the Toll House stair | 6,575, up to 2,102 together | 13, up to 4 |
| Section, door of the infill | 467, up to 209 together | 0 |
| Section, residence entrance, all six variants | 20,418, up to 6,598 together | 0 |

At the entrance, whole bands along the rim of an opening differed between two passes, up to 6,598 pixels together. They appear only when the GPU chooses the drawing order. They never appeared with occlusion off, nor with a stable order: five runs, one without the cut fix and one with the order of systems reversed. Why the order moves such a wide band is not explained.

![Rim of an opening that differs between two passes](captures/p1-6-1/rim.jpg)

**Shimmer stays.** While the camera creeps by a tenth of a pixel per frame, some pixels on long edges and shadow borders go back and forth. This comes from edge smoothing, which judges each image alone:

- without smoothing, it drops 5 to 15 times;
- without ambient occlusion, it barely changes;
- it does not follow the lines where parts cross.

Smoothing over time would reduce it. That is a choice of look and cost, outside this slice.

## What was ruled out

| Suspect | Test | Finding |
|---|---|---|
| Joints between flush parts | Suspects listed under each patch, both layouts | Hold for natural faces. Missed the faces made by cuts. |
| Depth precision | Distances of both parts under each blinking pixel | Depths are exactly equal, not nearly equal. A finer buffer would not help. |
| Shadow cascades | `no-shadows` against `off`, `hybrid-no-shadows` against `hybrid` | The patches stay without shadows |
| Ambient occlusion | `no-ssao` against `off`, `hybrid-no-ssao` against `hybrid` | The patches stay. It has a [separate effect](#what-remains-uncertain) when the GPU is shared. |
| Masking decisions | `off` against `hybrid` | Pixels where parts cross blink in both. The cut patches come from where a cut lies, not from a choice that wavers. |
| Masks and tags one frame apart | Read in the renderer | Both are written before the same frame is drawn |
| Discarded fragments and their grain | `dissolve` against `hybrid` | Still when the view is still |

## Report a defect

Press **F12** in the game. The [README](../../README.md#report-a-defect) describes the folder it saves and the three ways to replay it. Nothing in the format belongs to a district: it names a layout, a stage, closed passages, a camera, settings and a walk.

A replay plays the recorded frames with their exact durations, then compares four things with the report: the world, the end of the walk, the position of the camera, and the masses that give way. It says which one differs if the code changed since.

This was tried in the real game window, with keys sent to it: one report at rest and one while walking. Both replays ended with *same world, walk, view, and masses as in the report*. Drawing the first one again in 13 ways gave no changing pixel.

## Cost

Core i7-12700K, GeForce RTX 4080 SUPER, driver 621.47, Vulkan, 1600 × 900, release build, VSync off. Each value is the range of three passes of the same walk, with nothing else running.

| Walk | Median frame | p95 | GPU median | Draw calls |
|---|---|---|---|---|
| P1 district, before | 2.72–2.79 ms | 3.17–3.57 ms | 0.60 ms | 15 |
| P1 district, after | 2.62–2.70 ms | 3.21–3.26 ms | 0.54–0.55 ms | 398 |
| Section, before | 3.17–3.26 ms | 3.97–4.17 ms | 0.61–0.62 ms | 15 |
| Section, after | 2.99–3.06 ms | 3.76–3.85 ms | 0.57 ms | 499 |

Frames are not slower. The work that the GPU no longer does to cull and to group instances pays for the extra draw calls. Choosing the masses that give way, which now also settles each cut, keeps its time: 95 % of decisions take under 0.29 ms on the first layout and 1.3 ms on the section, against 0.28 and 1.4 ms before. The same build with `--any-order` gives 15 draw calls again and 2.98–3.11 ms on the first layout, 3.18–3.21 ms on the section.

The number of draw calls follows the variety of visible meshes and materials, so this has to be measured again with a much larger district.

The tools cost nothing measurable in play. The game keeps the last 12 seconds of the walk in memory. Images are only read back after F12.

## Checks

- **Rest.** With frames of varying length, the camera and the figure stop exactly.
- **Cuts.** From every walkway of both layouts, no cut lies in the natural top of a neighbor.
- **Order.** No two systems share data without a declared order, apart from timing counters and the store of meshes.
- **Reports.** A report written, read and replayed brings back the walk, the view and the masses.

Each of the first two tests fails without its fix. They all run without a GPU, so they check decisions and geometry. Comparing images needs a graphics card, and `--still` or `--sweep` run by hand.

## What remains uncertain

- **The exact patches.** The owner no longer sees the flicker. Which of the three causes they saw is not known, since no capture of it exists. If it comes back, F12 at that spot gives what was missing.
- **A busy GPU.** When several games run at once, up to 13 connected pixels change faintly in a few images, at places that differ from one run to the next. They only appeared in variants with ambient occlusion, and none remains when the game runs alone. The mechanism is not known.
- **Other hardware.** One computer, one graphics card and one driver were measured. The drawing order depends on both.
- **Other sizes.** Every survey ran at 1600 × 900. A report keeps its own window size.
- **Shimmer in motion**, described above.

## Check by hand

1. Run `cargo run --release -- --layout scale` and walk the places where it flickered before. Stop often, and look where parts cross.
2. Stand at the residence entrance, then walk past the infill and look at its sills.
3. Run `cargo run --release`, and stop at the foot of the Toll House stair.
4. Add `--any-order` to compare with the former drawing order. It does not bring back the other two causes.
5. Press F12 wherever something still flickers, and send the folder.

## Reproduce

```sh
cargo run --release -- --size 1600x900 --still <directory>                                # reference views, 13 ways to draw them
cargo run --release -- --layout scale --size 1600x900 --still <directory> --everywhere    # every walkway
cargo run --release -- --layout scale --size 1600x900 --sweep <directory> --share 4/22    # the residence entrance, in motion
cargo run --release -- --layout scale --size 1600x900 --bench-walk                        # frame times
```

Run one at a time. Heat maps color the changing pixels and dim the rest.
