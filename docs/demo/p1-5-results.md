# P1.5 results

This page records what P1.5 changed, how it was checked, and what is still open. It covers steps V1–V6 of [ADR-0003](../adr/ADR-0003-player-visibility.md) on the unchanged P1 district.

**Accepted for this iteration.** The project owner played the hybrid view, reported four defects, all fixed below, then reviewed the result by hand and accepted it. The hybrid view is now the reference implementation. The [known limitations](#known-limitations) still apply. Every image and clip below comes from a scripted run.

## The hybrid view

The first version of P1.5 opened a soft hole around the figure. The review found it insufficient: the player saw the figure, but not the room. The hybrid view shows the space instead.

- **Roofs and upper floors** of the occupied space leave the view.
- **Buildings in front** leave with everything attached to them.
- **Walls on the camera side** are cut 0.8 m above the nearest floor, and follow stairs. Far walls stay whole.
- **The next room** appears when the figure comes within 3.5 m of its doorway.
- **Bridges and docks** stay. The local dissolve opens them around the figure.

Brown faces are cuts. Shadows do not change, so a room keeps the light it has under its roof.

### Same pose, dissolve and hybrid

The dissolve is on the left, the hybrid view on the right.

| Place | What the hybrid view adds |
|---|---|
| ![Nave](captures/hybrid/nave.jpg) | **Nave.** The whole floor, the rear walls, and both ways out. Three supports stand and the front one is cut. |
| ![Gallery](captures/hybrid/gallery.jpg) | **Gallery.** The passage from the terrace to the courtyard, with its openings on both sides. |
| ![Courtyard](captures/hybrid/courtyard.jpg) | **Courtyard.** All four sides, the arcade, and the stairs behind it. |
| ![Toll hall](captures/hybrid/toll-hall.jpg) | **Toll House.** The hall, its two doorways, and the stairs that follow. |
| ![Second crossing](captures/hybrid/second-crossing.jpg) | **Second crossing.** The lane on the left. The bridge and the dock still cover part of the way, see the limits. |
| ![Under the bridge](captures/hybrid/under-the-bridge.jpg) | **Under the bridge.** The lane past the wall on the right. The bridge keeps its truss. |
| ![Under the foundry](captures/hybrid/under-the-foundry.jpg) | **Under the foundry.** The full flight and both landings, instead of the wing that covers them. |
| ![Lower Plaza](captures/hybrid/plaza.jpg) | **Lower Plaza.** No change. Nothing hides it. |
| ![Closed stairs](captures/hybrid/closed-stairs.jpg) | **Closed stairs.** Both gates stay solid, and the side entrance is in plain sight. |

### In motion

Same layout, identical movement.

| Clip | Shows |
|---|---|
| [Toll House](clips/hybrid/toll-house.mp4) | From the plaza through the hall, the stairs, the courtyard, and the arcade |
| [Foundry street](clips/hybrid/foundry-street.mp4) | Under the shared wing, then into the nave |
| [In and out](clips/hybrid/in-and-out.mp4) | Entering and leaving through the porch and the gallery |
| [Hesitating at a door](clips/hybrid/hesitating-at-a-door.mp4) | Small steps back and forth across a threshold |
| [Overlapping structures](clips/hybrid/overlapping-structures.mp4) | Second crossing, then the back stairs |
| [Under the bridge](clips/hybrid/under-the-bridge.mp4) | Walking below a deck, then stopping |

## First playtest: two defects

The project owner played the hybrid build and reported two defects. Both were older than the hybrid view. Both were reproduced before any change.

### Flicker at rest

**What happened.** Patches of up to 1,400 pixels changed color while nothing moved. An earlier version of this page said that nothing flickers. That was wrong: it compared a share of the whole image, which hides a small patch.

**Cause.** Two conditions had to meet.

1. Parts end flush all over the district: a pillar with its capital, a pilaster with its wall. Between 71 and 90 pairs of parts that look different shared a visible plane at each stage, so neither won the depth test.
2. The GPU writes the instances of a batch in a different order from one frame to the next. The last one drawn won.

With a fixed drawing order, the same geometry gave no changing pixel in any place. Frozen time, no shadows, no ambient occlusion, no depth prepass, and flat color all kept the flicker, which rules them out.

**Fix.** [joints.rs](../../apps/sandbox/src/joints.rs) finds these planes from the shapes and gives each one an owner. The other part stands 4 mm proud of it, a quarter of a pixel. One kerb needs five steps, 20 mm. Floors never move. Only drawn boxes change. Collisions, supports, and the district itself do not.

| Pixels that change at rest, 16 places at 1600 × 900 | Before | After |
|---|---|---|
| Hybrid | 3,222 | 2 |
| Dissolve | 2,083 | 1 |
| Legacy | 2,130 | 1 |
| Off | 2,004 | 1 |
| Largest patch | 1,399 | 1 |

A pixel counts as soon as it moves by more than 4 levels of 256 within 24 consecutive images. The two pixels left in the hybrid view are in the pump room and the nave.

| Before, then after | |
|---|---|
| ![Detail of the nave](captures/stability/detail-nave.jpg) | Top of a pillar in the nave, hybrid view |
| ![Heat map of the nave](captures/stability/heat-nave.jpg) | The same view. Changing pixels are colored, the rest is dimmed. |
| ![Heat map of the plaza](captures/stability/heat-plaza.jpg) | Lower Plaza with occlusion off |

A fixed drawing order was not kept as the fix. It needs 399 draw calls instead of 15, adds about 0.15 ms to a frame, and leaves a still pattern that would crawl while walking.

**Later.** [P1.6.1](p1-6-1-results.md) visited every walkway instead of 16 views, with frames of varying length. It found causes that this study could not see, and added a fixed order on top of these joints.

### Walls dissolving behind the figure

**What happened.** Facing a wall behind the figure opened a hole in it, although it hid nothing. Over 1,856 poses, 301 had more than 0.5 m² of such openings, and the worst had 8 m². The way ahead caused 58 % of that area and the body 42 %.

**Cause.** The way ahead slides along a wall like the figure does. An opening then compared each fragment with the closest point of that path, often several meters further on, and found the wall nearer to the camera. It never asked on which side of the wall the target stands. The hybrid choice of masses was not involved: it does not depend on the heading in any of the 68 places tested.

**Fix.** If one face of a part has both the eye and the target in front of it, that part cannot hide the target. The shader now tests this for each target. A wall opens gradually as the target passes behind it, from 0.30 m to 0.05 m in front of its face. A body against a wall stands 0.35 m away. The choice at a doorway is aimed 0.6 m before it, so the wall around it follows the same rule.

The same 1,856 poses now have no such opening. Everything that crosses the line of sight to the body still opens fully.

| Before, then after | |
|---|---|
| ![Arcade, dissolve](captures/stability/wall-dissolve.jpg) | Rear arcade, dissolve |
| ![Arcade, hybrid](captures/stability/wall-hybrid.jpg) | Same pose, hybrid view |
| ![Upper Nave, hybrid](captures/stability/workshop-hybrid.jpg) | Upper Nave, hybrid view. The pillar that still opens stands between the camera and the floor beside the figure. |

The view **targets**, reached with V, colors each opening by its cause: body (orange), way ahead (blue), former way ahead (purple), or doorway (green).

![Openings colored by target](captures/stability/targets.jpg)

### Reproduce by hand

1. **Flicker.** Run `cargo run --release`, press 3 for the Upper Nave, and stand still. Look at the top of the pillar at the upper right. On commit `ccc3396`, it flickers.
2. **Walls.** Climb from the plaza to the courtyard of the Toll House. Walk into its rear walls, straight up the screen, and slide along them. Press F9 to compare the hybrid view and the dissolve. The walls stay whole.
3. **Cause of an opening.** Press V until the readout shows `Targets`.
4. **Scripted.** `cargo run --release -- --size 1600x900 --still <directory>` prints the changing pixels of each place and saves heat maps, in under two minutes. `--capture <directory>` saves the poses above as `facing-*.png`.

## Second playtest: two defects while moving

The project owner played again and reported two more openings that nothing justified, both on the terrace beside the foundry. They were reproduced with the same movements before any change.

### A wall behind the figure dissolves while walking to it

**What happened.** Walking to the rear wall of the recess opened a large hole in the lining beside the figure. It closed once the figure stood still, so the captures at rest never showed it.

**Cause.** The predicted way ahead was right: it stops 0.35 m before the wall, like the body. The path on screen was not that prediction. To look smooth, it was shifted along with the body, then blended back. At a wall, the shift kept pushing its end forward, up to 0.30 m too far at 60 images per second. The test that keeps walls behind a target whole lets go within the last 0.30 m. The wall then opened fully.

![Room at the end of the way ahead and strongest opening, before and after](captures/motion/rear-wall-trace.svg)

**Fix.** The path is now shown exactly as predicted. Only its openness changes over time. When the figure turns, the new path opens in its own place while the former one closes in its own place. Nothing moves between the two, so no point can cross a wall. Over 544 walks, the prediction moved smoothly by itself in 99.9 % of frames. The rest are real changes of route.

![Before, targets, and after, toward the rear wall](captures/motion/rear-wall.jpg)

Three moments of the walk. Top, before. Middle, the same build in the **Targets** view: the way ahead (blue) opens the wall, and the body (orange) opens the cornice. Bottom, after.

### Noise on a cornice beside the figure

**What happened.** The corner of a cornice and the post below it dissolved, although neither hid the figure or its way.

**Cause.** An opening is fully clear up to 1.5 m and fades out at 3.5 m. That soft rim was enough to open any part it reached. The cornice stands 1.5 to 1.8 m away from every line of sight. This was common: among 272 poses at rest, 152 had such an opening in the hybrid view and 219 in the dissolve.

**Fix.** A part now has to be in the way before it can open. [evidence.rs](../../apps/sandbox/src/evidence.rs) measures how close it comes to the lines of sight to the body and to the way ahead.

- It starts to open within 0.45 m, half the width of the figure. It closes again beyond 0.75 m, so it does not hesitate at the limit.
- The body is also tested where it will stand once the part has faded, with the camera it will have then. Obstacles still open early.
- A path or a doorway on its way out keeps open what it opened, and nothing more.
- A detail follows the wall it belongs to.

Radii, noise, and durations are unchanged. A justified opening keeps its soft rim.

![Before, targets, and after, beside the cornice](captures/motion/cornice.jpg)

Same layout. The former way ahead is purple.

The **Region** view, reached with V, now outlines both kinds of parts. Orange parts are in the way. Pale ones are within reach of the opening but stay whole.

![Parts in the way and parts left whole](captures/motion/evidence.jpg)

### In motion

Before on the left, after on the right, with identical movement.

| Clip | Shows |
|---|---|
| [Toward a rear wall](clips/motion/toward-a-rear-wall.mp4) | Short and long steps toward the wall, hybrid view |
| [Toward a rear wall, dissolve](clips/motion/toward-a-rear-wall-dissolve.mp4) | The same walk in the dissolve |
| [Beside a cornice](clips/motion/beside-a-cornice.mp4) | Along the terrace, hybrid view |

### Every frame of 13 walks

The walks go to a wall and stop, push against it, approach it slowly or at an angle, slide along it, reverse, enter a dead end, pass a cornice, cross a doorway, and go behind and below buildings. Each runs at 30, 60, and 120 images per second in both views. A judge that shares no code with the new rule casts rays from the camera to the room taken by the body.

| Frames with a needless opening, of 5,409 | Before | After |
|---|---|---|
| Hybrid | 4,761 | 0 |
| Dissolve | 5,364 | 0 |

A frame counts as soon as one part loses more than 1 % without hiding anything in the last 1.1 s, the time an opening may take to close. The same walks require every part that does hide the figure to be open. The walks were chosen near such parts, so the first column is not an average of the district.

Each fix is needed on its own. With the old smoothing and the new rule, the lining still opens. With the new path and no rule, the cornice still opens. The tests fail in both cases.

### Reproduce by hand

1. Run `cargo run --release` and climb to the terrace at +9 m, beside the foundry. The readout shows `foundry-street/terrace`.
2. **Wall.** Enter the recess, `foundry/rebuilt-recess`. Walk to its rear wall in short steps, then keep pushing. The wall stays whole.
3. **Cornice.** Step back onto the terrace and face left. The cornice and the post below it stay whole.
4. **Real obstacles.** Walk under the second crossing and into the pump room. The deck and the walls still open around the figure.
5. Press F9 to repeat in the dissolve. Commit `7207ae5` shows both defects.
6. **Scripted.** `--record <directory>` saves each walk with a `trace.csv`: predicted and shown path, room around its end, part opened the most, target, and share removed.

## Compare by hand

Start with `cargo run --release`.

| Key | Effect |
|---|---|
| F4 | Occlusion handling on or off |
| F9 | Hybrid view, dissolve alone, or P1 section hiding |
| V | Region to keep in view, mask, protected floor, candidate sections, targets, reasons, masses, spaces |
| C | P1 framing, raised framing, last custom framing |
| T | Tuning panel. `[` `]` select, `-` `=` adjust, R resets one value, Delete resets all. Closing it logs the values. |

Keys follow their physical position on a US keyboard.

![Reasons, masses, spaces, and the tuning panel](captures/hybrid/diagnostics.jpg)

Top left, the reason why each mass gives way: roof (blue), cut wall (green), foreground (orange), left without support (yellow). Top right, one color for each mass that moves as one. Bottom left, the occupied space and the points that must stay in view. Bottom right, the tuning panel.

A good first session: walk the lane from the plaza to the back stairs, enter the gallery from the terrace, then climb to the nave. Then walk through the Toll House. Press F9 at each stop to compare the modes from the same pose.

## Measurements

Core i7-12700K, GeForce RTX 4080 SUPER, Vulkan, 2800 × 1575, release build, VSync off. The four modes ran one after the other on 25 December 2026, with nothing else running. Each value is the range of three passes of the same walk through the lane, porch, street, gallery, and courtyard.

| Walk | Off | Legacy | Dissolve | Hybrid |
|---|---|---|---|---|
| Frame, median ms | 2.37–2.38 | 2.42–2.46 | 2.56–2.61 | 2.44–2.47 |
| Frame, p95 ms | 2.65–2.72 | 2.72–2.83 | 3.09–3.12 | 2.85–2.90 |
| Frame, p99 ms | 2.91–3.00 | 2.98–3.06 | 3.33–3.43 | 3.13–3.16 |
| GPU, median ms | 1.24 | 1.26–1.27 | 1.78–1.79 | 1.62 |
| Draw calls, median | 15 | 19 | 15 | 15 |
| Materials | 17 | 44 | 17 | 17 |
| Memory, GiB | 0.50–0.51 | 0.52–0.55 | 0.59–0.61 | 0.51–0.53 |
| Local opening, median / p99 µs | 63 / 79 | 69 / 83 | 102 / 152 | 94 / 135 |
| Choosing masses, median / p99 µs | 0 | 0 | 0 | 2 / 431 |
| Sections opened locally, median / p99 | 0 | 0 | 97 / 108 | 50 / 78 |
| Parts that give way, median / p99 | 0 | 0 | 0 | 55 / 76 |

- **Hybrid against dissolve.** The hybrid view costs less on the GPU, because it draws fewer layers and opens half as many sections.
- **Choosing masses.** Most frames reuse the last decision. A new one typically takes 0.15 to 0.45 ms.
- **Standing still.** 2.33–2.36 ms, against 2.29–2.38 ms for the dissolve and 2.29–2.32 ms with masking off.
- **Changing stage.** Finding again what each part carries adds about 1.5 ms to an edit of 1 to 44 ms. Closing a gate adds 0.05 ms.
- **Final build.** A last fix to attached details came after this session. The hybrid mode was measured again: 2.45–2.47 ms median, 3.13–3.19 ms p99, 1.60–1.62 ms GPU.
- **After the first playtest.** Same walk, 26 December 2026. Hybrid: 2.45–2.47 ms median, 3.13–3.19 ms p99, 1.63–1.64 ms GPU. Dissolve: 2.62 ms median, 1.82–1.83 ms GPU. The joints cost about 0.02 ms, and the test of each target about 0.03 ms in the hybrid view and 0.06 ms in the dissolve. Finding the joints takes 27 ms at startup and at each change of stage.
- **After the second playtest.** Old and new builds one after the other, 26 December 2026. See the table below.
- **Not measured.** A modest GPU, a laptop, and a larger city.

Draw calls count the indirect calls of the depth, shadow, and color passes. Bevy draws many meshes with each.

### Before and after the second playtest

Same walk, three passes for each build. This session was noisier than the earlier ones, so compare the columns with each other only.

| Walk | Hybrid before | Hybrid after | Dissolve before | Dissolve after |
|---|---|---|---|---|
| Frame, median ms | 2.60–3.17 | 2.68–2.73 | 2.91–3.27 | 2.95–3.03 |
| Frame, p99 ms | 3.26–4.31 | 3.45–3.90 | 3.76–4.45 | 3.84–4.08 |
| GPU, median ms | 1.62–1.63 | 1.29–1.30 | 1.84–1.88 | 1.51–1.52 |
| Local opening, median / p99 µs | 134 / 243 | 156 / 272 | 146 / 283 | 190 / 362 |
| Sections opened locally, median / p99 | 50 / 82 | 0 / 7 | 97 / 108 | 29 / 46 |

Checking what is in the way costs 0.02 to 0.04 ms of CPU time. The GPU saves about 0.33 ms, because fewer sections open. Draw calls and materials do not change. A first pair of hybrid runs was discarded, because the system had capped the old build at 60 images per second. In it, the new build ran at 2.95–3.51 ms.

### Earlier baseline

The P1 build, measured the same day before the hybrid mode existed: 2.42–2.44 ms median, 2.71–2.95 ms p95, 3.01–3.37 ms p99, 1.13 ms GPU, 44–45 materials, 0.46–0.54 GiB. The dissolve then ran at 2.55–2.57 ms median and 1.72–1.75 ms GPU.

## Stability in motion

Measured before the fixes above. The last two fixes raise the largest change by less than 2 % in every clip. Consecutive images at 30 Hz, 1600 × 900. A pixel counts as changed above 12 levels of 256. Moving the camera alone changes many pixels, so the first column is the reference.

| Largest change between two images | Off | Dissolve | Hybrid |
|---|---|---|---|
| Foundry street | 23.1 % | 23.2 % | 20.2 % |
| Gallery | 17.1 % | 18.0 % | 16.7 % |
| In and out | 23.3 % | 23.5 % | **34.3 %** |
| Overlapping structures | 32.9 % | 32.9 % | 32.9 % |
| Reversing | 18.4 % | 18.2 % | 18.9 % |
| Under the bridge | 16.8 % | 16.3 % | 21.9 % |
| Toll House | not recorded | 20.2 % | 18.3 % |
| Hesitating at a door | not recorded | 13.6 % | 8.2 % |

The peak of "In and out" is the large roof in front of the gallery, which sinks in 0.35 s as the figure climbs the street. For a figure at rest, see [Flicker at rest](#flicker-at-rest).

## Checks

- 171 automated tests pass, 103 of them in the sandbox. Formatting and Clippy are clean.
- **Floor in use.** Every portal is crossed both ways with the far side hidden beforehand, in the three modes. The floor is whole on the first frame.
- **Nothing floats.** At every foundry stage and from the center of every walkway, no shown floor gives way and every part left standing still has a support. Walkways and their rails are the exception: they stay drawn even if the terrain below them is removed.
- **Stable decisions.** Hesitating anywhere settles. The order of the parts does not matter. Turning back reverses a transition from where it stands.
- **Same world.** One walk replayed in all four modes gives identical positions, floors, passages, parts, and revision.
- **Tests that can fail.** Ten rules were removed one at a time. Two removals went unnoticed at first, and tests were added for them. Each removal now makes a test fail.
- **Shared planes.** At every stage, no two parts that look different are drawn in one plane, floors aside. The positions on screen are checked too, after stage changes and after the cutaway.
- **Walls behind.** In the dissolve and in the hybrid view: a wall faced and left, a dead end, a doorway, a courtyard, a tall building, and the center of every walkway in three directions. In the dissolve: a closed gate, a climb, a descent, and the way under the bridge. Synthetic walls cover a route that turns a corner or passes behind.
- **Walks, frame by frame.** See [Every frame of 13 walks](#every-frame-of-13-walks). Five rules were broken on purpose: the exact path, the need to be in the way, the opening of real obstacles, the limit on closing targets, and the camera ahead. Each makes a test fail.
- **At rest again.** The 16 places still show 2 changing pixels in the hybrid view and 1 in each other mode.
- **Rendering.** The nine places were examined at 16:9, and six of them at 16:10. With and without bindless resources, 38 images were compared. At most 627 pixels of 1.44 million differ by more than 8 levels. After the first playtest, at most 108 differ in 45 hybrid images.

## Known limitations

- **Second crossing.** The bridge and the East Dock still cover much of the lane. Removing them would hide the route above, so only the local opening helps.
- **Straight edges.** A part that hides nothing stays whole, even next to one that opens. The opening can then stop at the joint between them instead of fading out. This shows mostly in the dissolve, for example under the bridge.
- **Return of attached beams.** An entrance beam can fade back in while the pylons below it are still rising.
- **Quick changes.** A large roof leaving the view is noticeable, as the table above shows. The durations can be tuned.
- **Spaces are declared by hand.** A room without a declared space is treated as open ground and keeps its roof unless that roof hides the surroundings.
- **Single pixels.** Where two solids cross, a pixel can land exactly on the line between them and still change at rest. Without shadows, smoothing spreads one such case to 11 pixels.
- **Floors nearby.** The test of the side applies to boxes. A floor has its own outline and can still open slightly beside a route: 8 poses of 1,856, 3 m² at most, counted before the second playtest.
- **Beside the line of sight.** A pillar within 0.45 m of the line of sight still opens, even if it only covers the floor next to the figure.
- **Fine joints between roof panels.** They are 2 cm wide, about one pixel. They are still at rest and may shimmer while walking.
- **Foundry cutaway.** Two parts of the same era can share its cutting plane. This inspection view was not measured.
- **Dark interiors.** The nave keeps the shadow of its roof.
- **Hardware.** One fast desktop computer.

## Next

P1.6 reuses this view in a denser section and declares a space for each room. See its [results](p1-6-results.md). The older modes stay available with F9 for comparisons.

## First version: the local dissolve

Kept for reference. These parts still apply: V1 protects the floor, V2 looks ahead, and V3 opens what the hybrid view leaves in place.

### Why P1 lost the floor and the route

| Player feedback | Cause in P1 |
|---|---|
| The floor stepped onto stays transparent | The active floor was protected from new hiding only. A deck already hidden still waited 250 ms, then faded in for 200 ms: close to 2 m of walking. |
| The destination, stairs, or next turn cannot be read | The test used three points of the body and one point 1.5 m ahead, at the height of the feet. It missed landings, turns, and slopes. |
| Occluders vanish abruptly, in whole pieces | Hiding applied to sections of about 5 m, in 100 ms, over a few opacity steps. |
| Too much disappears, or too little | A section that met one sight line left entirely. A roof just above that line stayed entirely. |

### What changed

1. **V1, active floor.** The floor under the feet is drawn in full on the first frame, whatever its state before. Near an open joint, so is the contact patch on the other side.
2. **V2, way ahead.** The real movement function walks up to 4.5 m along the current heading, over open passages only. The result bends around landings and stops at gates, walls, and drops. Up to four nearby thresholds also get a small opening.
3. **V3, local dissolve.** The shader removes only the pixels between the camera and that region. Buildings keep their outline and their shadows.
4. **V4, tuning.** Every parameter changes while playing, next to the P1 mode and the P1 framing.

### Before and after

P1 on the left, P1.5 on the right, from the same poses and the P1 camera.

| | |
|---|---|
| ![Second crossing](captures/p1-5/second-crossing.jpg) Second crossing | ![Gallery](captures/p1-5/gallery.jpg) Gallery |
| ![Closed stairs](captures/p1-5/closed-stairs.jpg) Closed stairs | ![Under the foundry](captures/p1-5/under-the-foundry.jpg) Under the foundry |
| ![Under the bridge](captures/p1-5/under-the-bridge.jpg) Under the bridge | ![Nave](captures/p1-5/nave.jpg) Nave |

These clips show the legacy mode on the left and the dissolve on the right, with identical movement. The legacy side already includes the V1 fix.

| Clip | Shows |
|---|---|
| [Under the bridge](clips/under-the-bridge.mp4) | Walking below a deck, then stopping |
| [Onto a hidden deck](clips/onto-a-hidden-deck.mp4) | Standing on the deck that was just in the way |
| [In and out](clips/in-and-out.mp4) | Entering and leaving through the porch and the gallery |
| [Gallery](clips/gallery.mp4) | From the terrace to the courtyard |
| [Overlapping structures](clips/overlapping-structures.mp4) | Second crossing, then the back stairs |
| [Reversing](clips/reversing.mp4) | Quick reversals and diagonals |
| [Still at a boundary](clips/still-at-a-boundary.mp4) | Standing next to the gallery roof, with two small steps |
| [Foundry street](clips/foundry-street.mp4) | Under the shared wing, then into the nave |

![Mask, protected floor, and candidates](captures/p1-5/diagnostics.jpg)

**GPU cost of the dissolve.** It adds about 0.5 ms at 2800 × 1575, because overlapping fragments each evaluate the opening. Skipping fragments outside a bounding sphere saved only 0.03 ms and was dropped.
