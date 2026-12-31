# P1.6.2 results

A building now shows the storey in use like a plan with walls, and hides everything above it. The view stays steady on stairs, along the walls as well as in the middle of the flights.

**Accepted.** The project owner played every version, and accepted the picture of this one. [P1.6.2b](p1-6-2b-results.md) then let the camera turn. In the one before, stairs [stood open below the figure](#ninth-review-the-wall-behind-the-second-flight). Now the wall between two flights closes them, up to the next storey. The [list to play it](#play-it) stays as a reference. Every figure below comes from scripts and tests. The physical world did not change: no part, collision, support, route or identifier moved.

```sh
cargo run --release -- --layout scale   # the section at human scale
cargo run --release                     # the P1 district
```

| Before, P1.6.1 | After |
|---|---|
| ![Switchback before](captures/p1-6-2/stairs-before.jpg) | ![Switchback after](captures/p1-6-2/stairs.jpg) |
| ![Half landing before](captures/p1-6-2/half-landing-before.jpg) | ![Half landing after](captures/p1-6-2/half-landing.jpg) |
| ![Street entrance before](captures/p1-6-2/entrance-before.jpg) | ![Street entrance after](captures/p1-6-2/entrance.jpg) |

**Since the fifth review, the walls between rooms stay at 1.8 m** and no longer follow the figure. The project owner chose this among [three policies](p1-6-2-interior-walls.md), and the key **I** still compares them. The pictures, clips and figures from the fourth review down were made before, with walls that follow the figure: add `--interior-walls dynamic` to get that view.

## Ninth review: the wall behind the second flight

Two captures of the works, 6.7 m and 14.8 m up, showed the same fault. The figure climbs the second flight of a turn, and the wall that should stand behind it is cut near the bottom of the turn. The first flight shows through below. [ADR-0003](../adr/ADR-0003-player-visibility.md#stable-stairs) holds the corrected rule.

![Both reported places: before on the left, now on the right](captures/p1-6-2/stairs-works-wall.jpg)

Commit `bf6fd27` is on the left and the new version on the right, at the same instants of the same walk. [The video](clips/p1-6-2/stable-past-the-wall-of-the-works.mp4) climbs both turns, stops at each reported place, and comes back down.

The project owner then found the same fault in the residence, on `residence/first/0/on` at 2.3 m, and asked for one rule everywhere.

![The residence, one storey apart: before on the left, now on the right](captures/p1-6-2/stairs-residence-wall.jpg)

These are the reported place and the same one a storey higher. [The video](clips/p1-6-2/stable-past-the-wall-of-the-residence.mp4) goes up and down.

**Cause.** In the works, the hall is one storey, from 0 to 17.9 m. The rule for its stair took the landings at 0, 8.5 and 17 m for storeys, and cut the wall in the same way on both flights in between. The trace of both places shows one rule, `interior walls`, with the lower landing as its only reference:

| Place | Wall between the flights | Before | Now |
|---|---|---|---|
| `works/stairs/0/on`, 6.7 m | `spine/0`, from 0 to 8.5 m | Cut at 1.80 m | Whole, up to 8.5 m |
| `works/stairs/1/on`, 14.8 m | `spine/1`, from 8.5 to 18 m | Cut at 10.30 m | Whole, up to 18 m |

In the residence, the storey in use cut the wall at 1.8 m wherever the figure was. On the ground floor the wall was not even known as one of the stair, since its foot goes down to the paving, 0.5 m under the floor.

**Now every wall between two flights is whole behind the flight in use.** It goes up to the next storey. It is cut only while it would hide a flight: 1.8 m above the floor of the storey, or above the foot of the hidden flight in a hall. The rule reads one fact of the geometry, a flight on each side, whatever the building, the storey or the depth of the foot. The scale layout has seven such walls, five in the residence and two in the works. The reference layout has none. Which flight stands in front of the wall follows from the direction of the camera.

**Why not one height for a whole turn.** The wall stands in front of the first flight and behind the second one, so no single height serves both. These are the shares of places where the lower wall would hide the figure entirely, taken alone:

| End of the lower wall | First flight | Half landing | Second flight |
|---|---|---|---|
| 1.80 m | 0 | 0 | 0, and the first flight shows below |
| 8.50 m, its natural height | 88 % | 28 % | 0 |

So it is cut on the first flight and on the half landing, and whole on the second flight. A first correction cut it at 6.05 m from the half landing on. The project owner found that it still ended too low behind the figure, and it is gone.

**What moves.** The wall changes once for each turn. On the way up it rises after 0.3 m of climb on the second flight, about half a meter of walk. On the way down it is cut on the half landing, where the next flight goes behind it. Stops, steps and changes of direction on a flight move nothing. The 0.3 m are those that storeys already use, and keep the wall still while one hesitates at the edge.

**What did not change.** 18 426 decisions were compared one by one: every place of the layout 1 m apart, under the three policies, and with the camera on four sides for `fixed-low`. Only the seven walls differ. From the present side they do so from the second flight of each turn. Turned to the other side, the camera sees the two flights the other way round, and the wall is whole behind the first one. The other walls of the stairs keep 1.8 m, and the policies `dynamic` and `fixed` are untouched.

The figure is more than half hidden as often as before, from places 0.6 m apart: on the flights 10.0 % in the residence and 23.9 % in the works, on the landings 16.7 % and none.

**Tests.** In `stairwell.rs`, from four places of the second flight of all seven turns, in its middle and along the wall, the wall is whole, covers the first flight and never the figure. From every place of the stairs and eight sides, it is whole behind the flight in use and cut elsewhere. A walk of 16 legs on each turn, up and down with stops and changes of direction, moves it once up and once down, at 30, 60 and 120 Hz. Two older tests that expected 1.8 m behind the figure were changed.

## Eighth review: stairs that stay still

The project owner found the seventh version much steadier, except on stairs. At the second landing of the residence (`residence/first/2`, +6.8 m), the wall between two flights and the wall of the corridor stood at 0.8 m between neighbours at 1.8 m, and other walls changed at each landing. In `fixed-low`, the walls of a stair now end 1.8 m above their own floor, whatever the figure does there. [ADR-0003](../adr/ADR-0003-player-visibility.md#stable-stairs) holds the rule.

![Stair of the residence: before on the left, now on the right](captures/p1-6-2/stairs-residence.jpg)

Commit `4881375` is on the left and the new version on the right, at the same instants of the same walks: on the landing that was reported, on the last flight below it, and one storey down.

![Stair of the works, before and now](captures/p1-6-2/stairs-works.jpg)

Videos of both versions side by side: [stair of the residence](clips/p1-6-2/stable-along-the-first-stair-and-back.mp4), [stair of the works](clips/p1-6-2/stable-along-the-stairs-of-the-works-and-back.mp4). Each one goes there and back, with half landings and changes of direction.

### What moved, and why

Each change was traced to a part and a rule from every place of both stairs, 0.6 m apart in the residence and 1 m in the works.

| What one saw | Rule | Now |
|---|---|---|
| The wall between two flights at 0.8, 1.8 m or whole | `beside_climbs` lowered it for the flight behind it, and measured from the lowest floor served | 1.8 m, and whole behind the flight in use [since the ninth review](#ninth-review-the-wall-behind-the-second-flight) |
| The wall in front of a landing at 0.8 m once the figure stood on it | The same | 1.8 m |
| Walls of the stairwell whole, then cut from 3.5 m before the door | The same, from the next room | 1.8 m from everywhere |
| The back wall whole again after 0.6 m of climb | An exception for what stands behind a stair | Removed |
| Walls of the next storey low, or gone, on the last steps | `continue_walls`, and the clear way ahead | Come with their storey |
| The wall in the stair of the works at five heights over two turns | Each flight and landing had its own answer | One height for each turn |
| Upper flights of the works that came and went | Judged like a ceiling in front of the hall | Stay |
| Beams that came and went over the hall | The exact place of the eye | Judged from the room, and gone with the floor they carry |

`beside_climbs` and `continue_walls` no longer run in `fixed-low`. No timer, slack, distance or name of a building was added. What `dynamic` and `fixed` draw is the same in 4 million decisions compared one by one. The reason shown for four parts changed under `fixed`.

### The seven parts, and what is left

The seventh review ended with 7 parts cut at several heights from one floor. There are 4, none of them near a stair.

| Parts | Before | Now |
|---|---|---|
| `residence/2/wall/north`, `residence/3/wall/north` beside the second stair, `residence/4/wall/north` | 0.8 or 1.8 m on the first flight above their landing | 1.8 m |
| Two posts of the gatehouse, from `high/forecourt` | 1.8 or 3.25 m | Unchanged. The figure stands on the edge of that building. From outside, its posts are cut like a building in front, and from its edge with their own storey. |
| Two posts of the chandlery, from `low/east` | 1.8 or 3.95 m | Unchanged, for the same reason |

Parts that are gone from some places of a storey and drawn from others are another matter. No wall of a stair is one of them, but for the two turns of the works. These remain:

- **The landing ahead**, five of them in the residence. It shows from the last flight and from the half landing at its foot, and is gone from the rest of the storey, where it would cover the way up. An earlier review asked for it.
- **The first deck of the next flight**, three of them. It comes with that landing, 0.2 m of climb before the storey opens.
- **The wall between the flights of the works.** It is also whole behind the second flight [since the ninth review](#ninth-review-the-wall-behind-the-second-flight). Its lower part is whole and its upper part appears when the figure comes within 0.5 m of the landing at 8.5 m. The upper part becomes whole in the same way below 17 m. These are the storey changes of that hall.
- **Crane, footbridge and its high door** in the works. They hang over the hall, and return once they are no longer between it and the camera.
- **The rear facade of the ground floor of the residence**, 39 pieces. It drops to 1.8 m near its back door, to show the terrace behind it. This is a door, not a stair, and was already so.
- **Buildings in front** give way when they hide the stair, and return. They keep one height while they are cut.

### What a stair shows at 1.8 m

Places 0.6 m apart on flights and landings. "Half hidden" is a figure with more than half of its body covered.

| | Places | Half hidden, before | Now | Hidden entirely, before | Now |
|---|---|---|---|---|---|
| Residence, flights | 160 | 2.5 % | 10.0 % | 0 | 0 |
| Residence, landings and half landings | 389 | 10.8 % | 16.7 % | 0 | 0 |
| Works, flights | 176 | 20.5 % | 23.9 % | 4 places | 6 places |
| Works, landings | 72 | 0 % | 0 % | 0 | 0 |
| Rooms of the residence, to compare | 151 | 16.6 % | 16.6 % | 0 | 0 |

- **Every flight can be read.** The worst of the residence hides more than half of the figure in 3 of its 16 places. The steps in front of the wall and those above it stay in view.
- **Landings of the residence now look alike.** The second and fourth floors join the third and fifth, which were already at 1.8 m: 34 %. The wall of the corridor hides the legs there, and the silhouette shows them.
- **The two lower turns of the works** hide the figure the most, close to the wall between the flights. It did so before in nearly the same places. The two more are 2.4 m up each turn, one step from the others.
- **So no stair got a lower cut.** One can be derived from the geometry if playing shows the need: 0.8 m in front of a landing hides 17 % of its floor instead of 67 %. A step would then show at both ends of that piece.

Over all 1330 places of the walkways, 1.5 m apart, the figure is more than half hidden in 8.9 % instead of 8.0 %, and entirely in 1.2 % as before. It is in full view in 70 % as before. Doorways within 5 m are hidden a little less, 22.3 % instead of 23.9 %.

### What it costs

The decision is faster, since the rule for flights no longer runs. Timed alone, twice each and in turn, from 1134 places:

| Decision | Before | Now |
|---|---|---|
| Mean | 1.57 ms | 1.41 to 1.42 ms |
| 95th percentile | 3.18 to 3.24 ms | 2.71 to 2.83 ms |
| 99th percentile | 4.70 to 5.23 ms | 3.30 to 3.58 ms |

Frames and GPU were not measured again. The shader and the number of parts sent to it did not change.

### Tests and limits

`stairwell.rs` holds the new rule, and its four tests fail on the version before. From every place of a storey, with the camera on eight sides, each wall of a stair has one height. In the works they follow the landings, and the flight in use since the ninth review. Walks that approach, climb, stop, turn back and leave move no wall at 30, 60 and 120 Hz before the next storey, and one wall moves once for each storey passed.

Older tests that expected a wall to follow the flight now check `dynamic`, and the opposite is checked by default. Nothing in view hangs in the air or stands above what holds it.

- **Only the present side was tuned.** With the camera turned by 90°, 180° or 270°, other parts still show several heights from one floor: 100, 76 and 92, against 99, 89 and 105 before. Most are buildings in front. Decks and beams of the works stair are among them.
- **`dynamic` keeps two faults of its own**, found while its tests were written again: close to the inner wall of the first stair, the wall behind the figure stands up 0.4 s late at 60 and 120 Hz, and the wall between two flights goes up and down once as a storey opens. They were there before.

## Seventh review: cuts that stay still

The exceptions for stairs described here, down to 0.8 m, [have been removed since](#eighth-review-stairs-that-stay-still).

The project owner filmed a walk in the lower street, always on the same ground and with the same camera. The row of shops in front dropped from 1.8 m to 0.8 m as the figure came close, and rose again as it left. The architecture must stay still while the place stays the same, even if the figure is partly hidden. [ADR-0003](../adr/ADR-0003-player-visibility.md#stable-cuts) holds the new rule.

![Walk to the facade: before on the left, now on the right](captures/p1-6-2/stable-street.jpg)

Commit `1c24d1d` is on the left and the new version on the right, at the same instants of the same walk: from afar, at the facade, and on the way back. The walk goes there and back twice in [the video](clips/p1-6-2/stable-up-to-a-facade-and-back.mp4).

### What the trace showed

On the walk of the film, 17 parts of `south-row/west` change at once and nothing else does. All of them are asked by one rule, `wing in front`: cut at 0.80 once the figure is 0.6 m from the facade, and cut at 1.80 again from 1.0 m. The rule cut a wing at 1.8 m, counted how much of the figure was still hidden, and took 0.8 m from one half on. It went back below 30 %. Those two shares are 0.4 m of walk apart, so any step back and forth moved the row.

### Every height that followed the figure

The same count was made in more places than the street. Each one was read in the code, then measured from all floors.

| Where | What it did | Now |
|---|---|---|
| Building in front (`leaves`) | The whole wing at 0.8 m | Removed |
| Near side of the storey in use | All of it at 0.8 m | Removed |
| Far facade that is in the way (`facades`) | All of it at 0.8 m | Removed |
| Single wall or post in front (`in_front`) | 0.8 m | Removed |
| Wall beside a stair (`beside_climbs`) | 0.8 m for the figure, or for a stair | For the stair only |
| Landing ahead, and frame above a stair in a hall | Gone while they covered the figure | Gone only while they cover the steps |

`dynamic` and `fixed` decide as before in every place, compared one by one.

### What may still go down to 0.8 m

- **The wall between two flights**, which hides the steps behind it at 1.8 m.
- **The wall in front of three landings** of the residence. At 1.8 m it hides 67 % of the landing, and 17 % at 0.8 m. It goes down when the figure steps on the landing. It used to do so already from the wash house next door.

Both depend on the stair and the direction of the camera, not on where the figure stands. In the works, the wall and the columns beside the stair used to go down as well. They hide a tenth of the steps at most at 1.8 m, so they keep that height.

![The wash house, before and now](captures/p1-6-2/stable-wash-house.jpg)

### What still moves, on purpose

- **A building comes in the way, or no longer is.** It leaves from its whole height to 1.8 m, and returns.
- **The figure enters a building, leaves it, or changes storey.**
- **A stair opens** from 3.5 m before its door: the wall between its flights is whole, then cut.

### What it costs

| | Before | Now |
|---|---|---|
| Parts cut at several heights from one floor | 564 on 28 floors | **7** on 5 floors |
| Moves on the filmed walk, there and back twice | 68 | **0** |
| Moves on a zigzag along the east street | 131 | **87** |
| Uneven joints between walls that meet, per view | 5.68 of 139 | 5.57 of 139 |
| Figure more than half hidden | 5.0 % | 8.0 % |
| The same, residence / works / outdoors | 11.0 / 5.5 / 3.6 % | 21.0 / 9.6 / 3.9 % |
| Figure hidden entirely | 1.2 % | 1.2 % |
| Figure in full view | 70 % | 70 % |
| Ground around the feet hidden | 16.2 % | 17.5 % |
| Doorways within 5 m hidden | 22.7 % | 23.9 % |
| **Decision**, 95th / 99th percentile | 3.38 to 3.48 / 5.4 to 5.5 ms | 3.44 to 3.55 / 5.6 to 5.7 ms |
| **Frame**, 95th / 99th percentile | 20.5 to 22.1 / 22.6 to 24.8 ms | 21.7 to 22.6 / 24.1 to 24.4 ms |
| **GPU**, median | 1.03 to 1.13 ms | 1.10 to 1.11 ms |

Of the 7 that are left, 4 belong to a building whose edge the figure stands on, where its own storey takes over from the view of the street. The 3 others are walls in front of a landing, seen from the last steps before it and from the rest of the flight.

**The price is the figure.** It is half hidden more often, mostly in the residence and close to a near wall. It is never hidden entirely more often than before, and its silhouette shows the rest. Decisions were timed alone, in turn, from 378 places looked at for the first time; their average is the same. Frames and GPU were measured at 1600 × 900 while another game used the graphics card, so they compare the two versions and are far above the values of the sixth review. One of the two runs of the new version is left out: its window had been minimized. Draw calls (500), meshes (151) and materials (17) are the same.

With the camera turned by 90°, 180° and 270°, the figure is more than half hidden in 9.5, 11.5 and 11.3 % against 6.1, 8.0 and 8.1 % of the places.

### Compared on other walks

Each clip was drawn by both versions and compared frame by frame.

| Walk | Frames that differ |
|---|---|
| Street, up to the facade and back | From 0.8 m to 1.8 m, as above |
| Entrance, corridor and rear room of the residence | None |
| Hall to the stairs, and up the second stair | None |
| Kiosk to the works, and floor of the works | None |
| Upper passage | None |
| Around the wash house | Its wall no longer drops near the stair |
| Stairs of the works | The landing above shows sooner, and the wall at the foot ends at 1.8 m |

![Stair of the works, before and now](captures/p1-6-2/stable-works-stairs.jpg)

## Sixth review: cuts at one height

The fallback at 0.8 m described here, for what still hides the figure, [has been removed since](#seventh-review-cuts-that-stay-still).

The project owner played `fixed-low` at 1.8 m and found its cuts out of step with the rest: facades far below the walls that meet them, walls beside a stair above theirs, posts and stairs that had lost their parts. Every cut now ends at 1.8 m above its floor. It only goes down to 0.8 m where a cut at 1.8 m would hide half of the figure, or the flight in use. [ADR-0003](../adr/ADR-0003-player-visibility.md#one-height) holds the rule.

In every picture, commit `22aae57` is on the left and the new version on the right, from the same place and the same walk.

**Rear room of the residence** (capture 16-1)

![Rear room, before and after](captures/p1-6-2/cuts-rear-room.jpg)

**Corridor beside the stair** (16-2)

![Corridor, before and after](captures/p1-6-2/cuts-corridor.jpg)

**Entrance** (16-3)

![Entrance, before and after](captures/p1-6-2/cuts-entrance.jpg)

**Kiosk and shop in front of the street** (16-4)

![Street, before and after](captures/p1-6-2/cuts-street.jpg)

**Hall of the works** (17-1)

![Hall of the works, before and after](captures/p1-6-2/cuts-hall.jpg)

**Stair of the works**, +7.9 m (17-2)

![Stair of the works, before and after](captures/p1-6-2/cuts-stairs.jpg)

**Upper passage**, +17.0 m (17-3)

![Upper passage, before and after](captures/p1-6-2/cuts-passage.jpg)

| Walk between these places | Before and after, side by side |
|---|---|
| From the entrance to the corridor, the rear room and the stair | [from-the-door-to-the-rear-room](clips/p1-6-2/cuts-from-the-door-to-the-rear-room.mp4) |
| From the kiosk, under the viaduct, into the works | [from-the-kiosk-to-the-works](clips/p1-6-2/cuts-from-the-kiosk-to-the-works.mp4) |
| Up the first flights of the works | [up-the-stairs-of-the-works](clips/p1-6-2/cuts-up-the-stairs-of-the-works.mp4) |
| Through the upper passage | [through-the-high-passage](clips/p1-6-2/cuts-through-the-high-passage.mp4) |

### Part by part

Heights are elevations. *Near* and *far* are taken from the camera.

| Capture | Parts | Kind | Decided before | Before | Now |
|---|---|---|---|---|---|
| 16-1 | `0/north`: piers, panes, sills and `post/0/5` | Far facade of the storey | Lintels in front of the figure were removed, and panes with them. Piers and posts stayed. | Posts 3.0, piers 2.40, one at 1.80, panes gone | All of it at 1.80 |
| 16-1 | `0/core/west` | Wall beside a stair | Low, for the flight behind it | 0.80 | 1.80 |
| 16-2 | `0/core/west`, `0/core/east` | Walls beside a stair | Back wall of a stair: whole. The other with the storey. | 3.0 and 2.35 | 1.80 |
| 16-2 | `0/north/pier/2/0` | Far facade | Cut as the end of a partition | 1.80 | Whole, 2.40, like its neighbors |
| 16-3 | `0/south`: piers, sills, corners; the porch | Near facade | Near side: always 0.8 m | 0.80, porch 2.35 | 1.80 |
| 16-4 | Kiosk, kiosk row and shop | Buildings in front | Foot of a wing: always 0.8 m | 0.80 | 1.80 |
| 17-1 | `works/stairs/post/4` | Frame of a stair, in a hall | In front of the figure, like a wall | 0.80 | Whole up to the cut of the hall, 17.35 |
| 17-1 | `works/east`: bases, both sides of the door, `column/0`; booth and piers of the viaduct | Near facade of the hall, building in front | Near side: always 0.8 m | 0.80 | 1.80 |
| 17-2 | `works/stairs/post/3`, `post/4` | Frame of the stair | In front of the figure; hides a flight | 6.05 on this walk, and 0.80 | Whole up to the cut of the hall |
| 17-2 | `works/stairs/spine/1` | Wall behind the flight in use | Hides the flight behind it, which is not in use | 9.30 | Whole, 18.0 |
| 17-2 | Deck `works/head`, beam `edge/1` | Floor above, connection to the frame | Above the room, and in front of the figure: hidden, although they cover nothing needed | Gone | Whole |
| 17-3 | Posts of the gatehouse | Frame of a passage | Near side: always 0.8 m | Four of six at 17.80 | Whole, 20.25 to 20.40 |
| 17-3 | Residence, fifth storey: facade, panes, piers, stair wall | Building in front | Foot of a wing: always 0.8 m | 17.80, panes gone | 18.80 |

**The stair of the works was complete all along.** Its posts, beams, rear wall and upper landing exist in the world. The view had removed them: four rules, each for its own reason. They are in the last rows of the table.

### Why heights still differ

- **Far and near facades.** The far one hides nothing, so it stays whole with its lintels, until a part of it comes in front.
- **0.8 m beside a flight in use.** The first piece of the wall between two flights still hides the steps at 1.8 m, as on capture 16-2.
- **Halls.** The works keep their height of 17 m. Only their near side is cut.
- **`works/bench/east`** is 1.1 m high in the world. It is not raised.
- **The footbridge of the works** is still hidden from the stair at +7.9 m. It passes in front of the figure and hides a flight.

### Missing from the building, not from the view

- The frame of the stair of the works has beams on its two short sides only. Nothing links the posts along the flights.
- The kerb and the guard at the foot of that stair stop at 1.1 m. No wall stands on them.

The two open edges [found in the fourth review](#missing-from-the-building-not-from-the-view) are still there.

### What it costs

All 1330 places of the walkways, 1.5 m apart, without the silhouette and the local opening.

| | Before | Now |
|---|---|---|
| Uneven joints between walls that meet, within 25 m of the figure, per view | 8.3 of 138 | **5.7** of 139 |
| The same, in the residence | 28.1 of 203 | **15.9** of 206 |
| Figure more than half hidden | 3.9 % | 5.0 % |
| The same, residence / works | 8.9 / 4.1 % | 11.0 / 5.5 % |
| Figure in full view | 76 % | 70 % |
| Ground around the feet hidden | 12 % | 16 % |
| Doorways within 5 m hidden | 19 % | 23 % |
| Moves of all parts on the way to these places, 60 Hz | 4346 | 4150 |
| Most moves of one part on that way | 3 | 2 |
| **Decision**, 95th / 99th percentile | 2.12 to 2.15 / 3.40 ms | 2.36 to 2.39 / 3.68 ms |
| **Frame**, 95th / 99th percentile | 6.9 to 7.2 / 7.4 to 7.9 ms | 6.9 to 7.1 / 7.5 to 7.7 ms |
| **GPU**, median | 0.57 to 0.58 ms | 0.57 to 0.58 ms |

A decision costs about 0.25 ms more at these percentiles, and is taken every 0.2 m of walk. Frames, GPU time, draw calls (500), meshes (151) and materials (17) are the same. Two runs of each version in turn, three passes each, at 1600 × 900, next to a running copy of the game.

**The price is ground.** Higher facades hide more of the floor near the feet: 16 % of it on average, from 12 %. Posts that stay whole cross the figure in the works. Its silhouette shows there.

With 1.8 m everywhere, the figure is more than half hidden in 22 % of the residence. The fallback at 0.8 m brings this to 11.0 %, and what remains comes from the walls between rooms, which were chosen fixed.

`dynamic` and `fixed` still show what they did, but for 0.1 % of their decisions: a pier at the end of a facade now follows that facade.

### The camera will turn

`cuts.rs` puts the camera on eight sides of every place. Nothing hangs in the air, cuts keep the two heights, and the sides of a door agree. Nothing in the view of a player changed: the camera does not turn yet. [ADR-0003](../adr/ADR-0003-player-visibility.md#one-height) lists what still assumes one side.

## Fourth review: places that keep their boundaries

Six screenshots came back with the missing walls drawn in red. Each line was matched to a physical part, then to the rule that had removed it. In every picture and clip below, the reviewed version, commit `b498448`, is on the left and the new one on the right.

**From one landing of the second stair to the next**, +13.6 m then +15.3 m.

![First landing, before and after](captures/p1-6-2/boundary-landing.jpg)

![Half landing, before and after](captures/p1-6-2/boundary-half-landing.jpg)

**Above a stair that goes down**, +10.2 m. The landing had lost its walls, and the stair far behind its enclosure.

![Upper floor, before and after](captures/p1-6-2/boundary-upper-floor.jpg)

**The hall, then the foot of the stairs.**

![Hall, before and after](captures/p1-6-2/boundary-hall.jpg)

![Foot of the stairs, before and after](captures/p1-6-2/boundary-stairs.jpg)

**The terrace.** The house in front had vanished down to the ground.

![Terrace, before and after](captures/p1-6-2/boundary-terrace.jpg)

| Walk | Before and after, side by side |
|---|---|
| From the first landing to the half landing, back, and up again | [up-the-second-stair](clips/p1-6-2/boundary-up-the-second-stair.mp4) |
| Around the upper floor | [around-the-wash-house](clips/p1-6-2/boundary-around-the-wash-house.mp4) |
| From the hall to the stairs and back | [from-the-hall-to-the-stairs](clips/p1-6-2/boundary-from-the-hall-to-the-stairs.mp4) |
| Along the terrace, down to the court, and to the rear door | [along-the-terrace](clips/p1-6-2/boundary-along-the-terrace.mp4) |

### What was drawn in red

All parts belong to the building `residence`. The place in use comes first, then what else was in view. Heights are elevations.

| Picture | Part, role, extent | In use; in view | Asked for before, and by what | Before | Now |
|---|---|---|---|---|---|
| Hall and foot of the stairs | `0/party/1`, wall, 0 to 3.0 | Hall, or `first/0`; the corridor and the rear room | Cut of the storey: 2.35. In front: 0.80, for 8 % of the **corridor** | 0.80 | 2.35 |
| The same | `0/wall/south/1` and `/2`, walls, 0 to 2.7 | The same | 2.35, then 0.80, for 14 % of the **corridor** | 0.80 | 2.35 |
| The same | `0/wall/north/2`, wall, 0 to 2.7 | The same | 2.35, then 0.80, for 14 % of the **rear room** and 4 % of the landing | 0.80 | 2.35 |
| Half landing, corner at the bottom | `4/wall/north`, wall, 13.6 to 16.6 | `second/4`; flight `second/3/on` | 15.95, then 14.40, for a flight **below the landing just left** | 14.40 | 15.95 |
| Both landings, line behind | `4/north/head`, beam, 16.0 to 16.6 | `second/4` | Above the storey: hidden. It hides nothing. | Gone | Whole |
| Half landing, slab | `plate/residence/second/5`, deck, 16.6 to 17.0 | `second/4` | Above the storey: hidden. It covers neither the figure nor the way from there. | Gone | Whole |
| First landing, line in the air | `edging/residence/second/5/0/1`, rail and posts | `second/4` | Nothing: taken for a rail of the flight it ends on | In the air, without a floor | Gone with its floor |
| Upper floor, perimeter | `3/wall/north` and `3/core/east`, walls, 10.2 to 13.2 | `first/top`; stair `first/2` | In front: 11.0. Hides a flight: cut at 9.3, from the low end of the flight that goes **down**. That is under their own floor. | Gone | 11.00 |
| Upper floor, stair far behind | `3/second/east/1`, wall, 10.2 to 12.9; `second/spine/3`, wall, 10.2 to 13.6 | `first/top` | Cut of the storey: 12.55. The flight between them climbs to 13.6. | 12.55 | Whole |
| Terrace | `0/north/sill/0/0` and `/1`, −0.5 to 0.9 | `court/terrace`, 0.0; the court, −1.7 | Wing in front: cut at −0.9, from the **court** | Gone | 0.80 |

### Causes

Both hypotheses of the review were right, and neither explains every picture.

| Cause | Pictures | Correction |
|---|---|---|
| Every place in view could lower the walls of the one in use. A room left 1.5 m ago still counted as in use. | Hall, foot of the stairs, corner of the half landing | A place has a rank. The one in use, and the next steps, may lower a wall. What lies around shows over the walls and through the doors, and moves none of them. |
| A cut was taken from the lowest floor hidden, whatever the wall stands on | Upper floor | A wall is never cut under its own floor, once the figure is there |
| The same, for a building in front | Terrace | It is cut from the floor beside it, and the place in use comes first |
| Lintels and posts of every wall went with the ceiling, also where nothing is behind them | Line behind the landings | Outer walls on the far side keep their full height |
| The walls of a stair stopped at the cut of the storey, below the end of its flight | Stair far behind | A stair that is not in use keeps the walls around it |
| The landing ahead belongs to the next storey, so it was hidden until that storey opened | Half landing | It shows as soon as it covers neither the figure nor its next steps |
| A rail was given to whatever its last post touched | Line in the air | It belongs to the floor it runs along. Two floors share a corner post, which stays with the last of them. |

One more rule came from testing these. **A wall inside the storey is lowered for the room in use only when it hides about a sixth of it.** It used to take 1.5 %, so a wall fell to show a corner. The ground within 1 m of the feet is still always cleared, and the walls of a high hall, which hide much more, keep the old threshold.

### Missing from the building, not from the view

With the view handling off, these places are empty too. Nothing was added in the renderer.

- **Behind the half landings of both stairs** there is an open band between the sill and the beam, 14.5 to 16.0 m at the one in the picture, and no guardrail. The generator takes the beam for a wall that closes the edge.
- **Above the stair that goes down, on the side of the court**, the facade is open between a beam at 9.2 to 9.8 m and another at 12.6 to 13.2 m. It is declared as an open front, so no parapet exists.

Both belong to the geometry of the demo and need a decision there.

### What did not get worse

| | Before | Now |
|---|---|---|
| Walks that end with another picture, human scale | 31 of 1240 | 22 of 1240 |
| The same, P1 district | 32 of 679 | 32 of 679 |
| Straight walks of up to 12 m where a part changes three times or more | 35 of 788 | 31 of 788 |
| Parts in the air, details above what holds them, human scale | 0 | 0 |

**In the places of this review.** Coming from the hall, the walls of the corridor used to stay low at the foot of the stairs, and stood for a figure that came down from the first landing. The slack that prevents hesitation was too wide for them: what a wall hides of its own room barely depends on where the figure is. It is now one point of share. No walk inside the residence ends differently any more. Those that remain are on the stairs of the works, where walls wait on purpose, and under the viaduct.

## Third review: architecture that holds together

The transitions were accepted as the baseline. The defects were in what remained once the decisions were made. In every picture and clip below, the reviewed version, commit `8601ca2`, is on the left and the new one on the right.

**In the works.** A panel stood above a cut wall, and a beam crossed the picture with nothing below it.

![In the works, before and after](captures/p1-6-2/works-coherence.jpg)

**Under the viaduct.** The booth behind the figure lost its corner, and the buildings in front vanished down to the ground. The same beam is there.

![Under the viaduct, before and after](captures/p1-6-2/viaduct-coherence.jpg)

**One place in the street, reached two ways.** From the viaduct at the top, along the street at the bottom. The two pictures on the left differ. Those on the right are the same.

![The same place reached from two sides, before and after](captures/p1-6-2/one-place-two-ways.jpg)

| Walk | Before and after, side by side |
|---|---|
| Works, viaduct, passage, viaduct, street, and across again | [under-the-viaduct](clips/p1-6-2/coherence-under-the-viaduct.mp4) |
| Into the works and across the hall | [in-the-works](clips/p1-6-2/coherence-in-the-works.mp4) |
| To the same place along the street | [from-the-street](clips/p1-6-2/coherence-from-the-street.mp4) |

### What each part was asked

The number of parts that give way matches the screenshots of the review: 228 and 218 for the two pictures of the street, 1633 in the passage.

| Defect | Part, role, building | Fixed to, touches | Asked for before | Before | Now |
|---|---|---|---|---|---|
| Panel above a cut wall | `works/door/leaf`, trim, works | `works/bench/east/1`; the bench and `works/door/rail` | Detail: cut at 4.50, from the rail above it, which is gone | Whole, 4.5 m | Cut at 1.10, the top of its bench |
| Beam in the air | `south-row/west/cornice`, trim, south row | `south-row/west/mass`; also a parapet of `high/crossing` | Building in front: gone. Then detail: cut at 16.50, as a railing of the crossing | Whole, 16 m up | Gone with its wall |
| Corner behind the figure | `viaduct/booth/wall/4`, wall, viaduct | Itself; front and floor of the booth | Cut of the storey: 2.35. Then in front of the room: 0.80 | 0.80 | 2.35 |
| Shutter beside it | `viaduct/booth/shutter/3`, trim, viaduct | `viaduct/booth/front`; that wall | Detail: 0.80, from that wall | 0.80 | 2.35 |
| No foot in front | `south-row/west` and `east`, `residence` | Themselves | Building in front, seen from further away: all gone, and kept so | Gone | Cut at 0.80 |
| Tall panes over a low front | `south-row/*/street/front/*/pane`, trim, south row | `front/head`, a beam; sill and piers | Building in front: 0.80. Then detail: 2.70, from the beam above, which is gone | Whole, 2.7 m | Cut at 0.80 |

### Causes

| Cause | Correction |
|---|---|
| A building kept the manner in which it had left. Gone from a distance, it stayed gone where a low cut was enough. The first area judged also chose for the others. | The cut comes from all the places that the building hides now. Nothing about it is remembered. |
| Seen from more than a meter away, a building in front could only vanish | It is cut like any other, and only its wings in the way are |
| A detail took the height of the mass above it, even when that mass was gone | It ends where something in view still holds it |
| Any detail that touched a guardrail was taken for a part of it | Only when both have the same owner |
| A sample of the room fell inside the wall of the next one, and others lay against the foot of a wall. Those walls seemed to hide the room. | Such a sample is left out, and lines of sight start 0.1 m off the ground |
| The slack that prevents hesitation reached 5.5 m of walk and 0.5 m around each wall, everywhere | 2 m and 0.2 m. Stairs keep the wider values: the climbs flicker without them. |

No place or building is named in these rules. [ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives them.

### How far the way there still matters

Each place was reached from eight sides, by walks of up to 6 m, and compared with a figure placed there directly. A difference counts when no place within 1.6 m gives the same result.

| | Before | Now |
|---|---|---|
| Walks that end with another picture, human scale | 157 of 1240 | 31 of 1240 |
| The same, P1 district | 78 of 679 | 32 of 679 |
| Straight walks of up to 12 m where a part changes three times or more | 35 of 788 | 35 of 788 |

Most of the walks that remain are on stairs, where walls wait longer on purpose. The narrower slack did not bring flicker back, as the last line shows.

### See why a part gives way

F12 now also writes `visibility.csv`. Each line is a part that a rule named: its role, its building, what it is fixed to and touches, what every rule asked for in order, and the final decision with its reason.

## Second review: five defects

The project owner played the storey view and reported five defects. Two things were wrong: what decided that a wall gives way, and how the wall left. They are corrected in separate commits.

- **A** is the version that was played, commit `6e97771`.
- **B** has the same decisions as C, with walls that still slide. It is commit `7d302d2`, with the last correction to the decisions added.
- **C** has the new decisions and walls that fade in place. It is the version delivered.

The three were filmed on the same walks, with the same camera and the same frames.

| Walk | A, B and C side by side |
|---|---|
| A building in front leaves | [passing-the-houses](clips/p1-6-2/abc-passing-the-houses.mp4) |
| At the door of the shop | [at-the-shop-door](clips/p1-6-2/abc-at-the-shop-door.mp4) |
| Small moves at the foot of a stair | [hesitating-at-the-stairs](clips/p1-6-2/abc-hesitating-at-the-stairs.mp4) |
| Crossing, stopping and turning on a landing | [stopping-at-the-turn](clips/p1-6-2/abc-stopping-at-the-turn.mp4) |
| On the second flight | [on-the-upper-flight](clips/p1-6-2/abc-on-the-upper-flight.mp4) |

A building in front leaves, every 0.07 s:

![A building in front leaves: A, B, C from top to bottom](captures/p1-6-2/abc-building.jpg)

Crossing the landing, stopping, and turning back, every 1.6 s:

![The landing: A, B, C from top to bottom](captures/p1-6-2/abc-landing.jpg)

### What caused them

| Defect | Cause | Correction |
|---|---|---|
| A building in front leaves in pieces, with dark bands and large dark faces | Its parts were judged one by one, so some left while others were cut. They returned after 0.1 s or 1.2 s. The sliding cut also drew its dark top at every height. | The building is judged as a whole and leaves in one manner. The cut no longer moves. |
| A hole opens in the roof of the kiosk, for no reason | The local opening also served places the figure could walk to | It serves only the body, and only parts that belong to no building |
| The wall and railing beside a stair rise and drop at its entrance | The decision depended on the exact surface under the feet. One step from the corridor to the landing changed it. | Places are measured by the walk between them. Railings stay with their floor. |
| The wall between two flights comes back too late on the landing | The same cause. It came back only on the first step of the next flight, after 1.2 s. | It depends on what it hides from where the figure stands. It comes back near the middle of the landing, also when the figure stops there. |
| On the second flight, the flight below shows and the back wall is gone | Walls of the stairwell were cut 0.8 m above the floor of the storey, whatever flight was in use | They are cut above the lowest floor that matters at that level. The back wall hides none, so it stays. |

The last review of the captures found one more, made by the first version of these corrections. In the works, the footbridge above the stair came back during the climb and hid it. Everything in the building counted as a wall of the stair. Only what stands beside the stair, and starts no higher than its last step, counts now. A test climbs there too.

No place, stair or building is named in these rules. [ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives them.

### How walls leave

![Four looks on the same frames: sliding, grain, patches, patches with grain](captures/p1-6-2/transitions.jpg)

From top to bottom: the sliding cut, the even grain, the patches, the patches with a border of grain.

**The even grain between two fixed cuts was chosen.** The lower part of the wall stays solid and the rest becomes lighter everywhere at once. The patches are closest to Baldur's Gate, where they work on painted walls. On these plain gray volumes they look like camouflage.

The amount of edges in the picture shows it. Each frame was slightly blurred, as the eye does with a fine grain, then its edges were summed while a building leaves:

| Look | Before | Highest on the way | After |
|---|---|---|---|
| Sliding cut | 42.7 | 44.4 | 42.1 |
| **Even grain** | 42.7 | **43.2** | 42.1 |
| Patches | 42.7 | 46.8 | 42.1 |
| Patches with grain | 42.7 | 46.8 | 42.1 |

While a storey changes, the sliding cut and the even grain are equal on this measure, at 41.8. The patches reach 45.3 and 47.1.

`--transition patches` and `--transition frayed` show the two others in play.

The figure stays readable during a fade. Its shape used to come from the depth pass, which leaves out the grain, so it was lost for up to 0.2 s behind a wall on its way. It now also shows on the grain.

### The delay of 1.2 s is gone

It hid decisions that changed their mind. Every wall now returns after 0.1 s and fades in 0.25 s. What prevents hesitation is slack in meters inside the decision: a wall drops at one place and rises at another.

## A first proposal, rejected

This slice first went another way. Masses opened only along the lines of sight to the places needed, and every storey stayed in the picture. It changed three times less of the picture than the hybrid view, and an independent judge found the route in sight almost as often.

**The project owner played it and rejected it.** The openings were very confusing, and stairs showed many different glitches. The owner preferred the previous hybrid view, despite its bugs, and named the reference: Baldur's Gate, Diablo, and other games with this kind of view.

So the hybrid view is back, and this slice corrects it. The rejected version stays in the history of the branch, at commit `9282161`.

## What was wrong on stairs

The defects were found by filming climbs along the walls of the stairwell, as the owner asked, then by a test that reads every frame.

| Seen in play | Cause | Correction |
|---|---|---|
| The next landing and its flights float above the figure | Any floor within reach counted as a place to show | Floors of other storeys are left out, except the landing that the flight leads to |
| The storey changes late, or twice | It depended on the room under the feet | It opens when the feet are 0.5 m below its floor, with 0.3 m of slack on the way down |
| Walls jump from one height to another | A new cut height applied in one frame | The change takes 0.25 s. It was a slide, and is now [a fade in place](#how-walls-leave). |
| Windows and pillars appear at once | They forgot the transition of their wall when a storey opened | They continue from where the wall stands |
| Walls come and go on a landing | A wall rose as soon as nothing asked for it | It waited 1.2 s, and now [depends on the place](#what-caused-them) |
| Dark bars hang across rooms | Lintels and window heads stayed above the cut | The whole storey stops 0.55 m under its ceiling |
| Front walls rise again in front of the figure | They were judged by what they hid at each step | They stay low for the whole storey |
| Buildings open while the figure is still in the street | Their rooms counted from the outside | Rooms open once the figure is inside |
| Half-erased posts and walls | The local dissolve | Left to what belongs to no building, such as bridges and docks. The figure shows through the rest. |

Before the last two rows of transitions were corrected, one climb of two storeys had 194 sections that jumped or came back. It now has none.

[ADR-0003, V7](../adr/ADR-0003-player-visibility.md#v7-one-storey-at-a-time) gives the rules.

## Two cases reported by the project owner

**The wall between two flights.** It is low while the figure climbs behind it, and stands while the figure climbs in front of it. The wall is built storey by storey, so the part of one storey ends where the flight ends. The part above continues it, at the height it keeps once the figure reaches the landing.

| Behind the wall | In front of it |
|---|---|
| ![The wall is low](captures/p1-6-2/behind-the-wall.jpg) | ![The wall stands behind the figure](captures/p1-6-2/before-the-wall.jpg) |

The works follow the same rule:

![In front of the wall in the works](captures/p1-6-2/works-before-the-wall.jpg)

**The way out of the hall.** The gallery above the hall is hidden, so the doorway to the stairs shows.

![The hall, the doorway and the stairs](captures/p1-6-2/hall-to-the-stairs.jpg)

## In motion

- [Up two storeys, against the outer walls](clips/p1-6-2/climbing-along-the-walls.mp4)
- [Up two storeys, against the wall between the flights](clips/p1-6-2/climbing-along-the-spine.mp4)
- [Down two storeys, against the walls](clips/p1-6-2/coming-down-along-the-walls.mp4)
- [From the street into the residence](clips/p1-6-2/entering-the-building.mp4)

## What the tests check

`climb.rs` walks two storeys up and down, against the outer walls and against the wall between the flights, at 30, 60 and 120 Hz. It reads what is drawn from the table sent to the shader, not from the decision. At every frame:

- the floor under the feet is whole;
- the figure is never out of sight for more than 0.1 s;
- no section gains or loses height faster than a transition allows;
- no section leaves and comes back within 0.8 s;
- each storey opens once, in order;
- 0.45 s after the figure passes in front of the wall between two flights, that wall stands at least 1 m above its feet. On the last half meter of the flight, 0.79 m is enough.

Two of these checks changed in this review. The exception for the wall just left behind is gone. The last one was refined: near the top of a flight, the wall of the next storey now has its final height of 0.8 m above the coming floor, where it used to stand higher and then drop. The first 0.25 m climbed on a flight is also left out when the figure leaves it, since the wall may still be fading.

`steady.rs` walks through the places of the five defects, at the same three rates, and reads the same table:

- crossing the entrance of a stair again and again changes nothing;
- crossing a landing moves the wall once, also when the figure hesitates in the middle of it;
- turning back while the wall is on its way takes it back, without a jump;
- railings stay as long as their floor;
- the back wall of a stair stays, and flights left behind stay enclosed;
- the footbridge above the stair of the works stays away for the whole climb;
- nothing opens around a figure in plain sight;
- a building in front leaves as one, in one manner;
- no cut travels: between two frames, a section is on one fade or at one of its ends, and all of a part fades together;
- nothing changes once the figure has stopped, and no grain is left.

`coherence.rs` reads what is left once every decision is made:

- from every walkway of both layouts, every 4 m, nothing hangs in the air, no detail outlasts its owner, and none stands above what holds it. The same check finds the cornice and the panel when they are put back;
- four places give exactly the same picture placed there or reached from two to four sides;
- all over the human scale layout, the way there only matters near a limit, but for 4 % of the walks at most;
- from the works to the street and back under the viaduct, at three rates and on every frame, the shops keep their foot, the booth its corner, and the cornice never outlasts its wall;
- six crossings between the street and the viaduct show the same two pictures;
- the table of a report names every part that gives way.

`enclosure.rs` covers the six pictures of the last review, each with its opposite. Its tests fail on the version before, but for the one that checks that a wall right in front of the figure is low.

- The corridor looks the same from the hall, along two ways, and from the stairs.
- The room next door is in view, and no wall between the two moves for it. The same walls are low for a figure right behind them.
- The landing above a stair that goes down keeps its walls, from three sides. On the last steps up to a floor, its walls wait until the figure is there.
- A stair further away stays enclosed, and its near wall drops for a figure on its flight.
- On the climb, the wall behind stays whole. The next landing is hidden from the flight that it covers, and shows from the half landing.
- The house beside the terrace ends at the edge of the terrace, and nothing stands in its doorway.
- Four walks there, back, and there again, at three rates: no part moves more than twice on the way, nothing moves at rest, and both arrivals look the same.

`cuts.rs` covers the sixth review:

- the parts marked on the captures end at the expected height;
- from every walkway and with the camera on eight sides, nothing hangs in the air, near walls and facades end at 1.8 m, or at 0.8 m with a stair in view, and both sides of two doors agree;
- the frame of the stair of the works stays whole;
- on the four walks above, at three rates, no part moves more than twice.

For the seventh review, it also checks that cuts stay still:

- a wall right in front of the figure stays at 1.8 m. The test asked for 0.8 m before;
- on three walks up to a facade, along it and back, in two streets and at three rates, no part moves at all. This test fails on the version before;
- from all places of a flat floor, 1 m apart, what is cut is cut at one height. More than 3000 pairs of a floor and a part are compared.

Two tests expect 1.8 m where they expected 0.8 m, and the back wall of a stair is now 1.8 m high on its first steps. One test held that the default policy changes nothing but the walls between rooms. It now holds for `fixed` only.

A test also compares the 766 pieces of guardrail of both layouts with the floor each one was made for. `steady.rs` now also checks that a rail leaves with its floor. In `coherence.rs`, rails are therefore no longer compared with the posts they touch.

A small angled building checks that the tall wing in front is cut, its cornice goes, and the low wing stays with its plinth.

Two older tests changed. A mass in front of a room is now expected to keep its foot, where it used to vanish. The figure may step back 2 m from a doorway before the next room closes, where it was 4 m. The others pass as they were.

Another test in `climb.rs` stands on each flight of both stairs of the residence, at nine places on each, and checks how much of the wall between them is drawn. A small house with two halves at different levels checks that a storey is read from its slabs. The passage from one state to another has its own tests. The older tests still run on both layouts and every foundry stage: no floor in use gives way, nothing floats, decisions settle, and the walk is the same with any view.

372 tests pass, with formatting and Clippy.

## Rest and cost

**This review.** 1600 × 900, release build, three passes through each layout, one version after the other. A game was running on the same graphics card, so frame times only compare the two versions.

| | Before | Now |
|---|---|---|
| **Decision**, 95th / 99th percentile, human scale | 4.08 / 6.03 ms | 3.97 / 5.65 ms |
| Decision, 95th / 99th percentile, P1 district | 0.78 / 1.02 ms | 0.74 / 1.00 ms |
| Frame, 95th / 99th percentile, human scale | 20.7 to 21.1 / 22.8 to 23.0 ms | 21.3 to 21.7 / 23.2 to 23.4 ms |
| Frame, 95th / 99th percentile, P1 district | 19.1 to 19.4 / 20.2 to 20.4 ms | 19.2 to 19.5 / 20.0 to 20.6 ms |
| GPU, median, human scale | 0.60 to 0.63 ms | 0.66 to 0.68 ms |
| Draw calls, meshes, materials, human scale | 500, 151, 17 | 500, 151, 17 |

A decision costs the same. Frames follow the 60 Hz pace set by the game next to them, and are up to 0.8 ms longer at the 95th percentile. That gap is not explained: no pass or draw call was added. The numbers are twice those of the review before, which ran without the game, so the two tables do not compare.

One threshold changed after these runs. The final version was measured alone on the human scale layout: 3.25 / 4.95 ms for a decision and 0.58 to 0.64 ms on the GPU. One of its three passes ran at a faster pace, so these are not set against the version before. At most 264 parts need a row in the table of the shader, where it was 287.

**The third review.** 1600 × 900, release build, three passes through each layout, one version after the other. Another program was running at first, so the first pair of runs on the human scale layout is left out. All passes below ran at the same pace.

| | Before | Now |
|---|---|---|
| **Decision**, 95th / 99th percentile, human scale | 1.65 / 2.83 ms | 1.81 / 3.21 ms |
| Decision, 95th / 99th percentile, P1 district | 0.30 / 0.59 ms | 0.33 / 0.62 ms |
| Frame, 95th / 99th percentile, human scale | 6.1 to 6.2 / 6.6 to 6.7 ms | 6.1 to 6.2 / 6.6 to 6.9 ms |
| GPU, median, human scale | 1.24 to 1.29 ms | 1.26 to 1.27 ms |
| Draw calls, meshes, materials, human scale | 500, 151, 17 | 500, 151, 17 |

A decision costs about a tenth more, and frames take the same time. Cut parts need a row each in the table of the shader: 287 at most, of 511. No pixel changes at rest: the reference views of both layouts, each drawn in the same ways as before.

**The review before.** 1600 × 900, release build, walks through a whole layout, three passes each. **Another program was using the graphics card**, so frame times are longer than in the earlier version of this page and vary from one run to the next. Only runs made in the same conditions are compared.

| | A | C |
|---|---|---|
| **Decision**, 95th percentile, human scale | 2.4 to 2.7 ms | 3.3 to 3.5 ms |
| Decision, 99th percentile, human scale | 3.4 to 3.6 ms | 4.8 to 4.9 ms |
| Decision, 95th / 99th percentile, P1 district | 0.7 / 1.0 ms | 0.5 / 1.0 ms |
| Frame, 95th percentile, human scale, slow passes | 20.6 ms | 20.7 to 21.4 ms |
| Frame, 99th percentile, human scale, slow passes | 22.2 to 22.4 ms | 22.2 to 23.3 ms |
| **GPU**, median, human scale, fast / slow passes | 0.55 to 0.58 / 0.67 to 0.69 ms | 0.57 / 0.63 to 0.65 ms |
| GPU, median, P1 district, fast passes | 0.55 ms | 0.56 ms |
| GPU, depth pass alone, human scale | 0.05 ms | 0.06 ms |
| Draw calls, median, human scale / P1 district | 500 / 399 | 500 / 399 |
| Meshes / materials, human scale | 151 / 17 | 151 / 17 |

The two versions ran in turn, twice each on the human scale layout. The display changed its pace during the runs, with either version: some passes ran at about 9.4 ms per frame, others at 16.7 ms. Only passes at the same pace are compared. C had a single fast pass on the human scale layout, and its 95th percentile was 11.5 ms, against 10.5 to 10.7 ms for A.

- **CPU.** Decisions cost about a third more on the human scale layout, close to 1 ms at the 95th percentile. Every wall near a stair is now compared with the floors it may hide. A decision is taken every 0.2 m of walk, not on every frame. Frames lose up to 0.8 ms at the 95th percentile. The P1 district declares no building and pays nothing.
- **GPU.** Fades add about 0.01 ms, in the depth pass. No pass, material or draw call was added. The table sent to the shader has two rows for each mass instead of one: 16 KiB on each frame.
- The version before this review took 1.4 ms per decision and 4.7 ms per frame when alone on the machine. **The new one was not measured alone.**

**At rest**, no pixel changes: 39 reference views of both layouts, each drawn in 13 ways, 24 images each, with three runs at once.

## Play it

About five minutes, with `--layout scale`.

1. Walk from the lower street to the residence door. The building should open when you step in, and not before.
2. In the hall, look for the doorway to the stairs.
3. At the foot of the stairs, go back and forth between the corridor and the first steps. Nothing should change.
4. From the hall, walk to the corridor and the first steps. The walls of the hall and of the corridor should stand. None should drop when you walk right behind it.
5. Climb along the outer walls, then along the wall between the flights. That wall should be low when you climb behind it, and whole when you climb in front of it. Stop on a landing, on each side of its middle.
6. Turn back in the middle of a flight, then while a wall is fading. Nothing should jump or flicker.
7. On the second floor up and above, walk around the landing and past the stair that goes down, then climb the second stair. The floor should keep its walls, and the back of the stair its beam. Then go out by the rear door to the terrace: the house should keep a low edge.
8. Walk along the low street, past the kiosks. Each building should leave and return as one.
9. Leave by the upper door, then come back through the works: catwalk, stairs, hall. Nothing should float or stand above a cut wall.
10. Go out under the viaduct, into the passage, then to the street. The buildings in front should keep a low outline all the way. Come back to one spot of the street from both sides: it should look the same.
11. Press F9 to compare with the older techniques, and F4 to see the city without any handling.
12. Go back to the places of the [sixth review](#sixth-review-cuts-at-one-height): connected walls should end in one line, and the stair of the works should stand complete.
13. Walk up to the shops of the lower street, along them, and away. Only the figure should move.
14. Press F12 wherever the picture is wrong, and send the folder.

Then run the P1 district without `--layout`. Visit the second crossing, the gallery, the nave and the Toll House.

Questions for the review: does a wall that fades distract you less than one that slides? Does the change of storey come at the right moment? Are the dark tops of the cut walls clear, or too strong? Is the figure easy to follow behind posts?

## Limits

- **The figure is half hidden close to a near wall**, and only its silhouette shows there. A cut at 1.8 m also hides more ground than one at 0.8 m. See [what it costs](#what-it-costs).
- **Two edges are open in the building itself**, behind the half landings and above the court. See [above](#missing-from-the-building-not-from-the-view).
- **Walls inside a storey now hide a little more of the next rooms.** This is the choice of this review: the boundary comes first.
- **A wall in front of a landing drops while the figure is on it**, and rises after the first steps up.
- **The density above is gone while inside.** This follows from the chosen view. The playtest of P1.6 had noted this loss.
- **Solid blocks show a large dark face** where they are cut, in front of the covered street and the courtyard. Buildings in front now keep their foot, so this shows more often, as at the bottom of the pictures of the street.
- **Posts in the street still cross the figure.** Its shape shows through them.
- **The landing ahead shows alone** for a moment, just before its storey opens.
- **The P1 district declares no building.** It keeps the rules of P1.5, with the new timing, the fades and the shape of the figure.
- **The wall between two flights stands only 0.8 m high on the last steps.** It has the height of the next storey, so that it does not move again on the landing.
- **The kiosk facing the shop is cut while the figure is at the door.** It hides the street the figure walks out to. It used to stay whole, with a hole in its roof.
- **The grain shows for a quarter of a second** on bright roofs, on a large screen with one pixel per cell. It is fixed on the screen, not on the wall.
- **The residence changes as a whole at the edge of the viaduct.** It hides the passage from below, and stands behind the figure from the street. On one diagonal of the street it closes, then gives way again 2 m further.
- **While coming down, the landing of the storey just left** stays in view for about 4 m of walk.
- **Climbs are judged frame by frame in the residence only.** In the works, tests check the railings and the footbridge, and captures the rest.
- **The measures of time were not made alone on the machine.** They compare versions, and are not reference values.
