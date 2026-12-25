# Parity set: stock against ours at twelve spots

Twelve fixed spots in ATS. At each one the stock game takes a picture, our engine renders the
same view, and a score file says how far apart the two are. Render work is measured against
this set: fix something, rerun our side, read the numbers and look at the side-by-side.

First run: 2026-12-05, ATS stock map, our engine at commit `ee4dad3` plus this document's commit.

## The spots

All pictures are 1920x1080, clock 1:00 pm, no rain or overcast, traffic off, chase camera
(`cam2`). The list lives in `bench/parity-spots.json`.

| Id | Covers | Where | Position x, y, z |
|---|---|---|---|
| `barstow` | city junction | Barstow T-junction (the M0 compare spot) | -95851.8, 23.3, 12555.4 |
| `desert_i15` | open desert highway | I-15 east of Barstow | -91561.2, 22.3, 10763.9 |
| `forest` | forest road | Sierra road north of Truckee | -108105.3, 166.8, -18451.8 |
| `grade` | mountain grade | US-395 climb | -99739.1, 63.2, -3235.5 |
| `bridge` | bridge over water | I-40 Colorado River bridge | -84544.7, 38.5, 15484.1 |
| `tunnel` | tunnel | CA-1 tunnel portals | -116629.4, 33.3, -7714.1 |
| `interchange` | interchange with signs | I-15 gantries at Barstow | -96965.2, 22.8, 12647.4 |
| `rest` | rest area | CA-190 rest area | -95630.1, 81.0, 3833.0 |
| `yard` | industrial yard | Barstow rail yard | -96486.6, 20.1, 11858.5 |
| `farmland` | farmland | I-5 in the Central Valley | -111891.3, 8.5, -20228.1 |
| `main_street` | town main street | Truckee main street | -106059.7, 68.2, -16139.2 |
| `long_view` | long view | Nevada two-lane toward the mesas | -90482.0, 128.0, -11581.8 |

Spots that were tried and replaced:

- Bridge: the first start pose was on the center line and the game dropped the truck on the
  median barrier, where it tipped over. The pose moved 23 ft to the right, onto a lane.
- Long view: the first pick (highest road in the region) was a dirt track between pines with no
  view. A second pick gave a blank white game picture. The third, a Nevada highway facing the
  mesas, is the one in the set.
- Farmland: the first pose was on the I-5 median guardrail. It moved 26 ft onto the right lanes.
- Dropped as duplicates of a category: a second farm road, a supermarket lot, a depot, a second
  rest area and a downtown Los Angeles junction. Their poses are in the candidate lists named
  under "Where the files are".

## How to rerun

Both commands need `ots.exe` and `wts-baseline.exe` built in release mode in the same folder.

Whole set, game included (about 6 minutes: one game launch, 12 teleports, 12 renders):

```
ots parity --spots bench/parity-spots.json --out A:/dev/wts-parity/set \
  --runner A:/dev/world-truck-sim/run/rw-runner/rw-run.exe --repo A:/dev/roadwright \
  --mod A:/dev/world-truck-sim/run/m0-start-mod --run-dir A:/dev/world-truck-sim/run/parity \
  --queue "spira-tool heavy -n parity-game -t 590 --game --"
```

Our side only, no game launch (37 s for the twelve on a busy PC; about 1 to 2.5 s per spot):

```
ots parity --spots bench/parity-spots.json --out A:/dev/wts-parity/set --ours-only
```

Other switches: `--only ID,ID` runs some spots and leaves the tables alone; `--score-only`
rescores existing pictures after a change to the boxes in the spots file.

How the game side works (`wts-baseline shots`): one `rw-run` launch with its own home folder
under `run/parity`, muted, at 1920x1080 with traffic off. The command then talks to the game
through the bridge console. It sets `g_bad_weather_factor 0`, and for each spot it teleports,
waits until the truck stands still at the right place and heading, sets weather and clock
(`g_set_weather 0`, `g_set_time 13 0`), waits 14 s, and presses the screenshot key. The truck's
real pose at that moment goes into `<id>.game.json`, and our camera is built from that pose:
29.5 ft behind, 16.5 ft up, yaw 2.0 degrees right of the heading, 21.0 degrees down (fitted again 2026-12-06 on the 68 census and slice poses: mean dE 16.5 to 15.5 on the census, 14.2 to 13.1 on the slice, and the vertical shift of 16 to 28 px at the desert poses went to 0 to 8 px; 19.9 was fitted at town spots; 20.5 and 21.5 both score 13.4 on the slice; nothing depends on road grade or truck pitch), 55 degrees
vertical field of view.

## Where the files are

Nothing from the game is in the repo. Pictures and score files are in `A:/dev/wts-parity/set/`:

- `<id>.game.png`, `<id>.game.json`: the stock picture and the pose it was taken at
- `<id>.ours.png`: our render
- `<id>.side.png`: stock on the left with the masked boxes framed, ours on the right
- `<id>.score.json`: every number below, plus the eight-by-six grid cells with the most game
  edges that have no partner in ours
- `scores.md`, `scores.tsv`: the table

Candidate poses that were tried: `A:/dev/wts-parity/find/cand2.json` and `cand3.json`. The
finder that listed them is `cargo run --release -p wts-lab-ideas --example spot_find`.

## What each number says

All numbers leave out the masked boxes: the truck, the mirror, the route advisor, the
speedometer and the strip where the game shows notices.

| Number | What it is | It can tell | It cannot tell |
|---|---|---|---|
| dE all | Mean CIE76 color difference between the two pictures, on 8x8 pixel block means | How far the picture is from stock overall. Under 5 is close; over 20 is plain to see. | What is wrong. A dark sky and a missing building can give the same number. |
| sky, road, terrain, vegetation, buildings | dE between the mean colors of fixed boxes per spot | Whether a surface type has the right overall color and brightness | Texture detail or shape. A box is a fixed rectangle, so a camera offset or a missing object changes what is inside it. `-` means the spot has no such box. |
| dL, da, db | Mean lightness and color offsets, ours minus stock (CIELAB) | Brightness and tint. Positive db is too yellow, negative too blue. | Where in the picture |
| stops | Exposure offset, log2 of mean linear luminance, ours over stock | Too bright (positive) or too dark | Whether the cause is the sun, the sky, the tone curve or missing dark objects |
| edges missing % | Share of stock edge cells (4 px cells, Sobel) with no edge in ours within 2 cells, after the best whole-picture shift | Objects, markings and outlines that stock has and we lack or have elsewhere | Which object. Grass tufts and tree leaves count as much as a missing building. |
| edges extra % | The same from our side | Things we draw that stock does not: stray geometry, seams, cloud streaks | Same limit |
| shift px | The whole-picture shift that lines the edges up best | Camera mismatch. 0,0 is aligned. Over about 16 px means the box and edge numbers of that spot are less sharp. | Per-object misplacement |

Known limits of the set:

- Fair-weather clouds in the game differ from launch to launch (clear at some spots, cumulus at
  others). Rain and overcast are off. The sky number moves by a few points between game runs
  for that reason; the other numbers moved by under 1 point between two game runs.
- The game's chase camera settles a little differently on curves and slopes. `interchange`
  (-24,-28 px), `desert_i15` (0,-24), `main_street` (-4,-20) and `farmland` (-40,8) are the
  spots with a shift. The edge numbers are taken after the shift; the boxes are not moved.
- The truck is masked by default; `ots parity` draws the preview truck anyway (`--no-truck` turns it off), so unmasking the truck box scores it.
- One picture per spot at standstill. Flicker, pop-in and anything that moves are not covered.

## Scores, first run (2026-12-05)

| Spot | dE all | sky | road | terrain | vegetation | buildings | dL | da | db | stops | edges missing % | edges extra % | shift px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `barstow` | 22.6 | 35.3 | 11.6 | 9.7 | 12.1 | 16.4 | +1.0 | -0.6 | +1.0 | +0.04 | 7 | 16 | 0,-4 |
| `desert_i15` | 18.9 | 16.4 | 3.0 | 12.9 | 6.2 | - | +3.6 | +0.9 | +8.6 | +0.14 | 17 | 32 | 0,-24 |
| `forest` | 19.6 | - | 4.5 | 4.8 | 11.8 | - | -7.5 | +1.6 | -0.3 | -0.32 | 3 | 4 | 0,0 |
| `grade` | 15.7 | 17.1 | 17.5 | 5.7 | 4.2 | - | +7.6 | +0.2 | +1.6 | +0.32 | 24 | 22 | -4,0 |
| `bridge` | 22.5 | 5.0 | 5.8 | 38.7 | 31.3 | 34.9 | +12.4 | -1.1 | +0.8 | +0.48 | 23 | 34 | 4,0 |
| `tunnel` | 23.3 | - | 22.1 | 13.8 | - | 8.0 | +15.3 | -0.1 | +8.1 | +0.67 | 3 | 13 | 0,0 |
| `interchange` | 18.3 | 20.2 | 8.2 | 9.3 | 41.7 | 4.9 | +6.7 | +1.1 | +0.6 | +0.34 | 43 | 46 | -24,-28 |
| `rest` | 25.6 | 13.7 | 34.8 | 9.1 | 15.6 | 9.8 | +15.0 | +0.7 | +5.4 | +0.59 | 34 | 27 | 0,-12 |
| `yard` | 24.2 | 4.6 | 4.6 | 21.5 | 22.1 | 14.9 | +9.2 | -2.6 | +5.0 | +0.44 | 19 | 19 | 0,0 |
| `farmland` | 47.3 | 39.3 | 35.4 | 48.6 | 20.0 | - | -35.8 | -3.9 | -13.9 | -1.82 | 36 | 25 | -40,8 |
| `main_street` | 41.4 | 41.0 | 49.9 | - | 17.0 | 11.9 | -32.3 | -4.7 | -9.5 | -2.09 | 34 | 9 | -4,-20 |
| `long_view` | 16.1 | 11.6 | 8.4 | 9.5 | 26.4 | - | +7.9 | -0.1 | +0.4 | +0.35 | 31 | 26 | 0,-4 |
| **mean of 12** | 24.6 | 20.4 | 17.2 | 16.7 | 18.9 | 14.4 | +0.3 | -0.7 | +0.6 | -0.07 | 23 | 23 | |

The mean exposure offset of -0.07 stops hides two opposite errors: ten spots are 0.0 to 0.7
stops too bright and two are about 2 stops too dark.

## World-content pass (2026-12-05, branch `claude/jolly-cohen-d75cdf`)

Four kinds of fault were worked on: ground, green strips, small plants, barriers and fences.
Lighting was left alone. Scores are `ots parity --ours-only` against the same stock pictures.

| Spot | dE all before | dE all after | edges missing % before | after |
|---|---|---|---|---|
| `barstow` | 22.6 | 21.6 | 7 | 6 |
| `desert_i15` | 18.9 | 13.7 | 20 | 18 |
| `forest` | 19.6 | 19.3 | 3 | 2 |
| `grade` | 15.7 | 15.6 | 24 | 22 |
| `bridge` | 23.1 | 22.9 | 20 | 22 |
| `tunnel` | 23.5 | 22.8 | 2 | 3 |
| `interchange` | 19.0 | 18.0 | 49 | 33 |
| `rest` | 25.6 | 16.6 | 34 | 7 |
| `yard` | 24.4 | 22.4 | 21 | 11 |
| `farmland` | 47.3 | 46.9 | 37 | 36 |
| `main_street` | 41.4 | 41.1 | 33 | 29 |
| `long_view` | 16.1 | 15.8 | 31 | 20 |
| **mean of 12** | 24.8 | 23.1 | 23 | 17 |

No spot has a higher dE than before. `ots play --spot barstow --script --hidden` prints PLAY PASS.
Pictures: before in `A:/dev/wts-parity/groundfix-before`, after in `A:/dev/wts-parity/groundfix-after`,
crops in `A:/dev/wts-parity/groundfix-crops` (`KIND-before-after-crop.png` and `KIND-stock-after-crop.png`
for `ground`, `strips`, `plants`, `barriers`, `wall`).

Causes found and fixed:

1. Ground. Ground and road at the same height fought for the pixel, and terrain items came out a
   few decimeters above the road next to them (`rest`: the road was under sand). Roads now win at
   equal height, and ground within 1.5 m above a nearby road is pressed under it
   (`RoadIndex::press`, our own rule). `desert_i15` lost the yellow ground lying on the right lanes.
2. Green strips. The road templates' stand-in strips now take the ground material of their side.
3. Small plants. Detail vegetation was not built at all. `detail.rs` reads
   `def/world/detail_vegetation_def*.sii` and grows the sprites on each ground texture within
   105 m of a still's camera. The density divisor is fitted by eye.
4. Barriers and fences. Two causes. A curve model that lays its center parts one after another
   in the file (brick wall, concrete barrier) was measured over all of them, so each copy was a
   short piece in a long gap; one copy is now one part, and a group of parts is copies in a row.
   Road railings (three slots per side, `def/world/railing*.sii`) were read from the map and
   never built; they are built now (`bridge`: both deck rails).

Still visible, of these four kinds:

- `rest`: a pale hard-edged ground quad right of the road in the middle distance; a half-buried
  boulder on the left; plants brighter than stock.
- `desert_i15`: yellow dirt patch on the right verge (x -91575 to -91540, z 10775 to 10800).
- `forest`, `farmland`: sky-blue ground patches; `farmland` also has a slab in the sky and the
  road under sand in the near half.
- `tunnel`: white untextured ground patches on the left slope; the right wall is still gray
  blocks on a white band.
- `bridge`: a green strip between two loose barrier blocks at the bottom left; a dry-grass strip
  in the median gap where stock has concrete; the guardrail on the right runs into the start of
  the deck rail (start and end parts of railings are not built, nor bridge columns).
- `interchange`: the left wall is continuous but brown brick with pale stains where stock is
  plain gray; the row of bushes on the left verge is missing; the far wall on the right
  carriageway stands in separate panels.
- `grade`: dark rocks float in the sky above the right hill; the tall dry grass on the left
  verge is thinner than stock. Green strips at the `tunnel` road edges were not rechecked.
- `yard`, `long_view`: short loose fence pieces and loose guardrail posts were not rechecked
  one by one after the curve fix.
- All spots: the streamed path (`ots fly`, `ots play`) has no detail plants yet; the per-quad
  "no detail vegetation" flags and distribution maps are not read; patch paint and prefab
  corner ground still use per-vertex lookups on per-quad values.

## Vegetation and ground pass (2026-12-05, branch `claude/quirky-knuth-18c71b`)

Three faults seen from the seat in `ots play --spot barstow --script` (interior shot at 39 s,
truck at -95859, 12400 heading north-north-west). A stock picture of the
same spot was taken afterwards from the chase camera (9 m back, 5 m up), see "Against stock" below.

1. **Flat bright-blue patches left and right of the road: fixed.** They were holes (the clear
   colour, no geometry) in the ground beside prefab nodes, in both draw paths. A prefab item's
   per-node ground lists are in the prefab descriptor's node order, and the author-moved
   vertices are relative to the item's first node; `sidewalk.rs` paired list `i` with the
   item's node `i` and then threw the moved vertices away with a distance guard. Wrong for
   every prefab whose origin is not node 0 (here `2o01a`, `2k013`, `2o0bn`).
2. **Smeared, streaked leaves on the cottonwood at the upper right: reduced, not gone.** The
   streaks are in the sun-shadow term (`WTS_DEBUG=4`), in both draw paths: a leaf card that
   lies along the sun's rays reads one shadow-map texel along its whole length. Such a card now
   takes its shadow from a point lifted 4 m towards the sun (`LEAF_LIFT` in `draw.frag`, a look
   choice, not measured from stock). Left over: two or three darker vertical bands at the left
   of the crown.
3. **No small plants in streamed sectors: added.** A sector package now lists its plants
   (place, turn, size, model; 24 bytes each), placed by the same code and seeds as the still
   path. `crates/wts-app/src/detail_ring.rs` keeps one mesh of the plants within 105 m of the
   camera, every sprite facing it, rebuilt on a job each 3 m of travel. `WTS_NO_DETAIL=1`
   turns it off. Sector builder version 8.

Small plants at Barstow (nine sectors around the spot):

| Sector | plants | | Sector | plants | | Sector | plants |
|---|---|---|---|---|---|---|---|
| -25,2 | 229,558 | | -24,2 | 134,637 | | -23,2 | 268,087 |
| -25,3 | 487,334 | | -24,3 | 463,496 | | -23,3 | 442,794 |
| -25,4 | 410,285 | | -24,4 | 206,326 | | -23,4 | 65,019 |

2,707,536 plants, 65 MiB of package memory for the nine. In the 60 s drive the ring was built
94 times, held 1,318 plants on average (2,420 at the end; the still path grows 2,625 around
the same point, the difference was not traced), and a build took 4.8 ms on a job on average,
32 ms at worst.

Frame time, scripted drive, 60 s, GPU to itself, one run each:

| | mean | median | 99th percentile | worst | GPU mean | result |
|---|---|---|---|---|---|---|
| ring on | 2.34 ms | 2.30 ms | 3.68 ms | 15.99 ms | 1.581 ms | PLAY PASS |
| ring off (`WTS_NO_DETAIL=1`) | 2.34 ms | 2.17 ms | 9.21 ms | 21.89 ms | 1.551 ms | PLAY PASS |

Scores, `ots parity --ours-only` against the same stock pictures (dE all):

| Spot | before | after | | Spot | before | after |
|---|---|---|---|---|---|---|
| `barstow` | 21.6 | 21.0 | | `interchange` | 18.0 | 18.0 |
| `desert_i15` | 13.7 | 13.6 | | `rest` | 16.6 | 16.5 |
| `forest` | 19.3 | 18.9 | | `yard` | 22.4 | 22.5 |
| `grade` | 15.6 | 15.6 | | `farmland` | 46.9 | 46.9 |
| `bridge` | 22.9 | 22.9 | | `main_street` | 41.1 | 41.1 |
| `tunnel` | 22.8 | 22.8 | | `long_view` | 15.8 | 15.7 |

Mean 23.1 to 23.0. `yard` is 0.1 worse: its shrubs use the leaves effect, the lift takes a
little shadow off them, and that spot was already too bright (vegetation box 18.9 to 19.1).

Vegetation and ground faults still visible in the Barstow drive, by position:

- Interior, 39 s: a thin bright-green line along the near edge of the yellow field, left of
  the road, middle height.
- Interior, 39 s: cottonwood at the upper right, two or three darker vertical bands at the
  left of the crown; leaf edges are blocky.
- Chase, 20 s: a short blue strip (hole) at the far left, at the horizon, between the trees
  and the low white fence.
- Chase at the brake, 54 s: a blue slab and a black quad beside it left of the guardrail,
  centre left (ground missing at the bridge end).
- Chase at the brake, 54 s: a flat bright-green strip along the guardrail, bottom left.
- Chase at the brake, 54 s: two blue areas at the far left beside the lower road, on the pink
  ground. Not checked whether they are water or holes.
- Chase at the brake, 54 s: a yellow grass patch with a straight hard edge on the sand, right,
  middle height.
- Chase at the brake, 54 s: the tree at the upper right has pale, blown-out leaf tips.
- Top view north of the bridge (`ots shot`, not in the drive): a blue sliver along the north
  edge of the west field, a blue rectangle beside the next prefab north, a blue triangle on
  the east side.
- Any streamed view in the first seconds after a sector loads: leaf cards at the lowest
  texture mip draw as solid green strips until the textures stream in.
- Small plants: sprites face the point the ring was built around, so one 3 m to the side of
  the camera is up to half a radian off square at 6 m; plants appear and vanish at 105 m
  without a fade; their density is still fitted by eye.

Against stock at the same spot (chase camera, 13:00, `A:/dev/wts-parity/vegfix-stock/vegfix.side.png`
and `crops.png`; dE all 29.4, ours +0.97 stops brighter):

- Ground left and right of the road, where the holes were: stock has pale sand with dense
  desert scrub. Ours is a flat yellow grass field with a few plants. The holes are closed with
  the wrong material. Likely cause, not confirmed: `corner_ground` falls back to the grid's first
  material when the stored grid's row count differs from the strip's.
- Cottonwood at the upper right: stock's crown is dense and dark green with no streaks. Ours is
  pale, thin and see-through.
- Bottom left, the island with the black fence: stock is grey concrete. Ours is flat bright green.
- Right, beyond the white fence: ours shows the blank green back of a sign that stock does not
  show (the stock mirror overlay covers part of that area).
- Small plants on the sand right of the road: stock has many more, and larger, than ours.
- Road surface: ours is near white, stock is mid grey.
- The two cameras do not match in pitch: ours looks further down.

Not checked: sector build time and
cache file size with the plant lists; ETS2; `ots fly` along the gate route.

Pictures (outside the repo): `A:/dev/wts-parity/vegfix-after/crop-tree-before-after.png`,
`crop-ground-before-after.png`, `interior-ba.png`, `chase-both.png`, `tree/ba.png` (still,
lit and shadow term), `probe/two.png` (top view); before shots in `A:/dev/wts-parity/vegfix-before/`.

## Surface pass (2026-12-06, branch `claude/zealous-mayer-a0fe0e`)

Faults named from pictures at the two Barstow spots (`barstow`, and the drive spot at
-95859, 12400 used in the pass above). Cause and state of each:

1. **Yellow fields where stock has sand with scrub: fixed.** A quad grid stores its paint
   either per vertex or per cell (`2o01a`: 6x6 with 36 values). Prefab corner ground and
   outline ground read only the first kind, so every per-cell grid drew its first material,
   `dirt_height`. `terrain::grid_cells` reads both.
2. **Thin blue slivers in the fields and a 17 m quarter-circle hole: fixed.** Three causes.
   Corner ground started past the kerb model and spaced its columns evenly, while the road
   strip that shares its end row starts on the node and steps by the terrain profile; both
   store the same fan vertex, so the rows parted by up to 1.5 m. Corner ground now starts on
   the arc and uses the profile. A corner whose definition names no model (`sw1m` on `2o0bn`)
   got no ground at all; it now gets outline ground. Road strips dropped moved vertices more
   than `size + 30` m away; stock fans reach 84 m, so the limit is now the corner limit (400 m).
3. **White fast-food building: fixed.** Two things were not read. A model item's extra parts
   (`_dirks`, `_taco`, shop-front parts) were dropped, so brand roofs and signs were missing.
   A `model_def` has a `color_variant` list (`name | part pattern : r,g,b | ...`); the map
   item picks an entry in bits 8-15 of its flags, counted from one (measured: `_cofibreak`
   has 5 and `adv_cofibreak` is entry 4 from zero, `_burger` has 2 and `burger` is entry 1).
   Parts whose name matches a pattern are multiplied by the colour. The roof is now red, the
   walls dark, the umbrellas red and white, as in stock.
4. **Blue patch at the left planter and one past the fence on the right of `barstow`: not
   fixed, cause found for the left one.** No surface lies on that ray. Two ground pieces meet
   there with a 0.3 m height step (23.8 and 23.5 at -95828, 12530), and the camera looks
   through the step. From above it is a thin dark line running west-south-west from the
   corner planter.
5. **Pale, thin cottonwood: not fixed.** Material `eut2.leaves.tsnmapcalc.shadow`, mask
   loaded, vertex red 0.28 to 0.5. Not traced further.
6. **Pale buildings with flat windows: not fixed.** `baked.*`, `building.*` and `window.*`
   effects still draw their base texture only (`docs/materials.md`). Models with a baked
   LOD also have one baked texture per colour variant (`_lod1_baked_N_dif`); we always draw
   LOD 0, so those are not needed yet.

Not fixed and outside this pass: the bright green strips and island at the drive spot
(`ter_trans_placeholder.tobj` on prefab model pieces, as in the pass above); the pale
junction surface there is the stock texture `asphalt_concrete` under a picture that is one
stop brighter than the stock capture (+0.99 stops), not a blend fault.

### Scores

Same pictures of the game, same binary for both runs (warm cache).

| Spot | dE before | dE after | buildings before | buildings after |
|---|---|---|---|---|
| `barstow` | 21.0 | 20.9 | 16.1 | 14.9 |
| `desert_i15` | 13.6 | 13.6 | - | - |
| `forest` | 18.9 | 18.9 | - | - |
| `grade` | 15.6 | 15.5 | - | - |
| `bridge` | 23.0 | 22.9 | 33.4 | 33.3 |
| `tunnel` | 22.8 | 22.8 | 7.7 | 7.7 |
| `interchange` | 18.0 | 18.0 | 6.1 | 6.1 |
| `rest` | 16.4 | 16.4 | 11.4 | 11.4 |
| `yard` | 22.5 | 22.5 | 15.5 | 15.5 |
| `farmland` | 47.0 | 47.0 | - | - |
| `main_street` | 41.1 | 41.5 | 11.7 | 14.2 |
| `long_view` | 15.7 | 15.7 | - | - |
| **mean** | 23.0 (22.967) | 23.0 (22.975) | | |

`main_street` scores 0.4 worse and carries the mean up by 0.008. Its shop fronts now have
their signs, awnings and wall colours (red brick, green boards), which is closer to stock by
eye, but the spot is 2 stops darker than stock and darker walls sit further from the bright
stock walls. The score should turn once the area lighting there is right (worklist row 1).
After the ground fixes alone the mean was 22.9. Drive spot: 29.4 before, 28.9 after.

### Tools added

- `ots pick --spots FILE --out DIR --id SPOT --px "X,Y;X,Y"`: the surfaces on the ray
  through a parity picture pixel, nearest first, with material, effect, textures and
  vertex colour. Zero surfaces means a hole.
- `ots probe tex PATH.tobj OUT.dds`: a game texture's top level as a DDS for a viewer.
- `ots probe near` prints a model item's flags and extra parts.
- `WTS_PROBE_CORNERS=1`: one line per prefab corner (arc, size, grid, moved count).

## Exposure pass (2026-12-06, branch `claude/ots-look2-d0c6dd`)

Daytime pictures were washed out after the game's sky replaced the procedural one. The set
without `--time` still drew the old sky, so it did not show what `ots play` shows; it now
draws the game's sky and the file's 1:00 pm exposure bounds, as play does.

### What differed from stock

- **Exposure.** We drew every scene at one value (0.165 in the fixed frame, 0.169 from the
  clock). The climate file (`def/climate/default/nice.sii`, every `sun_profile`) gives a
  range instead: `min_scale` 0.372 and `max_scale` 0.657 to 0.742 times `target_gray` 0.294
  to 0.299, so 0.110 to 0.218 at 1:00 pm, with `bright_adaptation_speed` 0.902 and
  `dark_adaptation_speed` 0.376. Stock moves inside that range with the scene: bright sand
  and concrete are exposed lower than a forest road. At the fixed value ten of the twelve
  spots measured 0.16 to 0.64 stops brighter than stock.
- **Sky brightness is not the fault.** The sky texture times `sky_color` gives a blue sky at
  the brightness stock shows; the sky score did not move when the sky was swapped at the
  same exposure.
- **Tone curve: not changed.** Nothing in the scores pointed at it, and it was not tested
  on its own.
- **`farmland` and `main_street`** are 1.4 to 2.1 stops too dark for a reason that is not
  exposure (at `farmland` a terrain piece overhead shadows the scene). They sit at the upper
  bound now and are left out of the fit.

### What changed

- A light meter (`crates/wts-render/src/meter.rs`): 64 by 36 pixels of the finished frame
  are copied out with the frame's own commands, the tone curve is undone, and the level is
  the geometric mean. The exposure is `0.175 * level^-0.46` inside the file's bounds and
  follows at the file's two speeds. By night the meter has no weight and the fitted night
  value stays.
- The two numbers are a fit, not from the file: the file does not say how stock meters. They
  are a least-squares fit in log space to the ten clear-day spots (the exposure each needed
  against the level read there). A full-strength meter (`0.60 / level`) hit the upper bound at
  ten spots and scored 25.3.
- After the fit six spots sit at the lower bound (0.110) and are still 0.10 to 0.25 stops
  bright. That rest is not exposure: stock cannot go lower either, so our surfaces or light
  are brighter there.
- `color_saturation` (1.09) is read but not applied. With it all twelve spots scored worse
  (mean 21.0 against 20.5 at the same exposure); our picture is already more yellow than
  stock (`db` +0.8 to +5). `WTS_SATURATION=file` applies it for a test.
- Test switches: `WTS_EXPOSURE=x` (fixed), `WTS_METER=0` (the hour's fixed value),
  `WTS_SATURATION=x|file`.

### Scores (dE all, and stops in brackets)

| Spot | procedural sky, 0.165 (before the sky merge) | game sky, clock 13:00 (washed out) | game sky, 0.165 | meter (this pass) | exposure used |
|---|---|---|---|---|---|
| `barstow` | 20.9 (-0.05) | 19.4 (+0.24) | 18.7 (+0.16) | 17.6 (+0.01) | 0.144 |
| `desert_i15` | 13.6 (+0.08) | 13.0 (+0.26) | 12.5 (+0.18) | 13.7 (-0.16) | 0.117 |
| `forest` | 18.9 (-0.30) | 18.0 (-0.11) | 18.6 (-0.23) | 17.9 (-0.07) | 0.185 |
| `grade` | 15.5 (+0.35) | 16.5 (+0.47) | 15.3 (+0.41) | 12.4 (+0.10) | 0.119 |
| `bridge` | 22.9 (+0.48) | 24.7 (+0.66) | 23.8 (+0.60) | 19.1 (+0.23) | 0.110 |
| `tunnel` | 22.8 (+0.64) | 23.8 (+0.73) | 22.8 (+0.64) | 19.3 (+0.25) | 0.120 |
| `interchange` | 18.0 (+0.32) | 17.5 (+0.57) | 16.4 (+0.50) | 14.1 (+0.25) | 0.126 |
| `rest` | 16.4 (+0.23) | 18.3 (+0.56) | 17.1 (+0.51) | 12.0 (+0.16) | 0.110 |
| `yard` | 22.5 (+0.38) | 25.6 (+0.57) | 24.8 (+0.51) | 20.5 (+0.15) | 0.110 |
| `farmland` | 47.1 (-1.83) | 48.1 (-1.78) | 47.1 (-1.75) | 43.2 (-1.38) | 0.213 |
| `main_street` | 41.4 (-2.31) | 41.9 (-2.54) | 41.9 (-2.52) | 39.2 (-2.07) | 0.213 |
| `long_view` | 15.6 (+0.31) | 18.1 (+0.56) | 17.0 (+0.50) | 14.2 (+0.10) | 0.110 |
| **mean of 12** | 23.0 | 23.7 | 23.0 | 20.3 | |

Eleven spots are better than before the sky merge. `desert_i15` is 0.1 worse (13.6 to 13.7):
the meter puts it 0.16 stops under stock, the largest miss of the fit on the dark side.
Sky 21.6 to 16.2, road 15.3 to 13.5, terrain 16.2 to 12.0 against the game sky at 0.165.

Night: the Barstow 10:00 pm picture is the same before and after (55 dB between the two;
exposure 1.0 both times).

### Remaining differences, by position (three spots)

Previews, stock, washed out, now: `A:/dev/wts-parity/look2-previews/`
(`long_view-`, `rest-`, `desert_i15-stock-before-after.jpg`).

- `long_view`: sky, top third: ours has white cloud and haze across the whole width, stock
  is deep blue with thin cloud. Sand both sides of the road: ours is lighter and more
  orange. Right of the road, near: stock has a row of green shrubs, ours has two small dark
  ones. Road: ours is a lighter gray with a brighter center line.
- `rest`: sky: ours is close to white over the whole top, stock is blue with broken cloud.
  Horizon, far left: a blue strip in ours where stock has hills. Left verge: our scrub is
  greener and denser. Sand: lighter than stock.
- `desert_i15`: right verge, near to middle: a yellow-orange field in ours where stock has
  pale sand with scrub. Sky: paler than stock, cloud bank over the mountains missing its
  blue gaps. Mountains, left: ours are hazier.

### Not checked

- Other hours than 1:00 pm and 10:00 pm, dusk and dawn, other weather variants.
- How the exposure moves while driving (into a tunnel, under a bridge): the speeds are taken
  as shares per second and were not compared with stock video.
- ETS2.

## Far models and house walls (2026-12-06, branch `claude/ots-look3`)

Three look defects left open by the exposure pass. Pictures: `A:/dev/wts-parity/look3b`
(twelve day spots), `look3-night` (Los Angeles houses at 23:00), `look3-previews` (stock left,
ours right).

**Far models stood on the road (`farmland`, `main_street`).** A far-model map item has one node
more than it has models: node 0 is the item's own centre (the middle of the rectangle the
models are meant to be seen from), model `i` stands at node `i + 1`. We placed model `i` at
node `i`, so the first backdrop mountain of every item stood on the centre, over the road, and
shadowed the scene; the last one was never placed. Fixed in `wts-world/src/items.rs`.

| Spot | dE before | dE after | stops before | stops after |
|---|---|---|---|---|
| `farmland` | 43.2 | 25.4 | -1.38 | -0.18 |
| `main_street` | 39.2 | 16.6 | -2.07 | -0.22 |
| mean of 12 | 20.3 | 16.9 | | |

Other spots moved 0.3 or less, except `tunnel` 19.3 to 19.7 (next paragraph).
After batch 5 was merged (2026-12-06): mean 16.2, `farmland` 18.0, `main_street` 16.7, `tunnel` 19.6.

**House rows had no wall paint (Los Angeles, night and day).** Rows of houses are curve models
(`/model/building/house/ne_suburb_house_curve_mid.pmd`). Their walls use
`eut2.dif.spec.mult.dif.iamod.dif.add.env.tsnmap`: a near-white base times a paint texture on
the second UV set. Bent pieces kept only UV set 0, so the shader drew the base alone: flat pale
walls. Curve-model pieces now keep colour and UV sets 1 and 2 (`bent.rs`, `SourcePiece.ext`, from
branch `claude/ots-meshattrs`, which found the same cause; this branch's own copy was dropped in
the merge). Road templates do not (`PieceMemo::get_plain`): with the streams the road effects'
layers came out too bright (mean 19.0). The concrete barrier at `tunnel` has the
same effect family and is now darkened by its vertex colour (0.32); stock's barrier there is
rust red, which neither version draws, so the spot reads 0.4 worse with no visible change.

Still wrong at the houses, by position (night picture):
- Windows of every house: dark. Stock lights two upper windows of the house at the right and
  one or two per house ahead. The window quads (`eut2.lightmap.night`, 10 to 16 triangles per
  house) are in our mesh 5 cm in front of the wall (`ots pick` names them) and the culling pass
  lets them through at night, but nothing shows. The cause is in the draw (shader or pass), not
  in the world data.
- Whole picture 2 stops darker than stock (stock's sky glow and street light pools).

**Barstow cab view: pale ground.** Not a material and not a highlight (`WTS_DEBUG=14` is black
on the road; the diffuse view carries the brightness). It is exposure. Road ahead, sRGB:

| | chase view | cab view |
|---|---|---|
| stock | 127 | 81 |
| ours | 137 | 154 |

Stock shows the outside 1.3 stops darker from the cab than from behind the truck; ours gets
brighter, because the meter counts the dark cab. With the exposure pinned to the climate file's
lower bound (`WTS_EXPOSURE=0.110`) our road is still 131. Two changes are needed, neither done
here: read the meter grid before the cab is drawn, and refit the meter and its bounds with
cab-view pairs (the file's `min_scale` does not hold stock's cab view).

Not done: the far model's visibility rectangle (`half_size`), far-model items with child items
(flag 0x2), the blue strip and green placeholder block at `farmland`.

## Defects per spot

Ours against stock, most visible first. Positions are in the picture (left, right, top, bottom,
near, far). No spot is free of defects.

**barstow**
1. Sky, whole top: ours has streaky white clouds on a saturated blue; stock has a pale sky with soft cumulus.
2. Far side of the junction, center: the yellow chevron barrier and the red store are missing; a white building stands in their place.
3. Left third, near: a different plant set (ours: palms and dense shrubs; stock: one pine, a flowering bush, orange flowers on red gravel).
4. Right third: two large trees and a low concrete planter that stock does not have; stock's hedge and fence along the sidewalk are missing.
5. Light pole on the left casts no shadow across the gravel.

**desert_i15**
1. Right lane and shoulder, near to middle: a large yellow grass ground patch lies over the road.
2. Road edges, both sides: bright green flat strips.
3. Far mountains: washed out to near white; stock shows brown ridges with dark shrubs.
4. Both verges: grass tufts missing; the hill on the right has no Joshua trees or shrubs and is replaced by flat sand and a row of power poles.
5. Sky: streaky clouds; stock is clear.

**forest**
1. Right edge, middle: a sky-blue flat surface where the slope drops away (a hole or water plane in the terrain).
2. Road edges, near left and right: bright green strips.
3. Road: ours has a double yellow center line and white concrete curbs; stock has a plain road with a single edge line and no curb.
4. Verges: ours is short green-brown grass; stock is red-brown forest floor with leaf litter.
5. Trees: darker and denser, and the tall trunks in stock's right half are missing.

**grade**
1. Horizon, whole width: a dense dark pine row; stock has bare hills with scattered trees.
2. Left verge, near to far: the tall dry grass is missing; ours is flat sand.
3. Right edge, top: a large dead tree and floating dark blobs in the sky that stock does not have.
4. Road edges: bright green strips; the left yellow edge line is barely visible.
5. Road surface is lighter than stock (road box dE 17.5).

**bridge**
1. Water, right half: flat light cyan with no reflection or waves; stock is dark blue with reflections.
2. Median, center left: the continuous concrete barrier is broken into separate tilted blocks with a green strip next to it.
3. Right side: the steel bridge railing is missing; a guardrail end and a green sign panel float past the deck edge.
4. Left, far: the rail bridge and its bank are pale and untextured; stock's are dark steel and brown earth.
5. Left half: the second carriageway's barrier and railing are missing.

**tunnel**
1. Left slope, near to middle: large white untextured patches on the ground.
2. Right side: the brown rock-colored wall is replaced by gray concrete blocks with gaps, on a white band.
3. Road edges: bright green strips.
4. Above the right portal: the message sign is a black box; its gantry is missing.
5. Rock face on the right: texture at a different scale, lighter, without the dark crevices.

**interchange**
1. Left, near to middle: the sound wall is drawn as separate tilted panels with gaps.
2. Right, middle: the concrete median barrier is missing except for a few loose blocks; a row of box-like wall pieces stands behind it.
3. Gantries, top center: the green sign boards are missing; only the frames are drawn.
4. Both verges: roadside bushes missing (vegetation box dE 41.7); green flat strips.
5. Top left: a large pale building corner that stock does not show.

**rest**
1. Near half of the picture: the road is buried under sand; it only appears from the middle distance.
2. Road, middle distance: washed out to near white with green strips on both sides (road box dE 34.8).
3. Rest area, left, far: parked cars, the bus and people are missing.
4. Both verges: bushes, grass tufts and marker posts missing.
5. Left, far: a dark flat slab under the rest area platform.

**yard**
1. Near, left and center: an orange net fence stands across the lane and the company sign is far too large and close.
2. Near right and left: bright green ground strips.
3. Left, middle distance: silos, loaders, cable drums, pipes and stacked goods are missing.
4. Right: the fence line is missing; ours shows short loose fence pieces.
5. Gravel piles: flat gray without stones; sky has streaky clouds.

**farmland**
1. Whole picture: about 1.8 stops too dark with a dark gray-blue sky.
2. Median, center left: a large sky-blue flat patch with a dark green block in front of it.
3. Top: a slab of terrain texture hangs in the sky across the upper left.
4. Left: the guardrail is drawn as loose floating posts; the fence along the far carriageway has a garbled stretched texture.
5. Right: the orchard rows and the dry grass verge are missing; ours has dark flat ground and a few dark trees.

**main_street**
1. Whole picture: about 2.1 stops too dark; dark slate sky with no sun on the facades.
2. Road: parking bay lines on the right, the hatched area and the center line are mostly missing; dark green strips run along both sides.
3. Left: the store fronts are plain white boards; stock has painted brick, signs and awnings.
4. Right, middle: the fire truck is missing; parked cars differ in place and model.
5. Far, center: the mountain backdrop is missing; ours shows dark trees and a white band.

**long_view**
1. Right half, near to middle: the bush belt along the road is reduced to three thin strips.
2. Both verges: grass tufts and small shrubs missing; ours is flat orange sand.
3. Right, far: a dark fence line and a second road that stock hides behind bushes.
4. Far ridge, left: paler, with white cliffs where stock has brown layered rock under them.
5. Road edges: pale concrete-like shoulders and small green chips; stock has a gray gravel shoulder.

## Ranked worklist

The same cause grouped across spots, most visible to a player first. "Check" names the number
that should move when the group is fixed.

| # | Defect group | Spots | Check |
|---|---|---|---|
| 1 | Scene far too dark with a dark slate sky in the Sierra and Central Valley (area lighting or climate not applied) | `main_street`, `farmland`, lightly `forest` | stops from -2.1 and -1.8 toward 0; sky box |
| 2 | Wrong ground: sky-blue flat patches where terrain should be, terrain over the road, a terrain slab in the sky, white ground patches | `farmland`, `forest`, `desert_i15`, `rest`, `tunnel` | terrain and road boxes; edges extra |
| 3 | Bright green untextured strips along road edges | every spot except `barstow` | edges extra; look at the road edges |
| 4 | Small plants missing or wrong: grass tufts, bushes, orchard rows; wrong tree sets | `desert_i15`, `grade`, `long_view`, `rest`, `interchange`, `barstow`, `farmland`, `forest` | vegetation box; edges missing |
| 5 | Barriers, walls, railings, guardrails and fences broken into loose or tilted pieces, or with a garbled texture | `interchange`, `bridge`, `tunnel`, `farmland`, `yard`, `long_view` | edges missing and extra at the road sides |
| 6 | Signs and props: sign boards, message sign, parked vehicles, yard goods, misplaced fence and oversized company sign | `interchange`, `tunnel`, `rest`, `yard`, `main_street`, `barstow` | edges missing; buildings box |
| 7 | Sky: streaky clouds on saturated blue at every spot; far mountains washed out, no haze | all with sky; `desert_i15`, `long_view` for the mountains | sky box (mean 20.4) |
| 8 | Water drawn flat cyan without reflection | `bridge` | terrain box of `bridge` (38.7) |
| 9 | Road surface: washed out at distance, lighter asphalt, missing parking and crossing markings, wrong center line and curbs | `rest`, `grade`, `tunnel`, `main_street`, `forest` | road box |
| 10 | Buildings without their textures (white fronts, pale bridge steel) | `main_street`, `bridge`, `barstow` | buildings box |
| 11 | Desert spots 0.3 to 0.7 stops too bright | `tunnel`, `rest`, `bridge`, `yard`, `long_view`, `grade`, `interchange` | stops |

## Cab view and night windows (2026-12-06, branch `claude/ots-cabexp`)

Measured, not specified (2026-12-06, second pass). Stock cab (`cam1`) and chase (`cam2`) pictures of
the same pose and minute, taken in one launch with `wts-baseline shots --also cam1`:
eight poses on the Barstow job routes at 1:00 pm (`A:/dev/wts-parity/slice/<id>.game.png` and
`<id>.also1.game.png`) and six of them again at 5:30 pm (`A:/dev/wts-parity/cabexp/eve/`).

The mirror widget (top right, the same rear view in both pictures) gives the exposure of the cab picture
against the chase picture: its road, linear, cab over chase.

| Pose | 1:00 pm | 5:30 pm |
|---|---|---|
| `a00` | 1.30 | - |
| `a01` | 1.25 | 1.27 |
| `a05` | 1.12 | 0.98 |
| `a13` | 1.14 | 1.06 |
| `b12` | 1.47 | 1.05 |
| `b20` | 1.21 | 1.00 |
| `b27` | 1.37 | 1.09 |
| `b43` | 1.85 | - |
| mean (geometric) | 1.32 | 1.07 |

So the stock cab view is exposed the same or higher than the chase view, never lower: the dark cab is in
the metered picture. There is no interior-camera offset and no separate lower bound to fit. Our meter
already does this (it meters the whole frame): at Barstow it gives the cab view about 1.2 times the
chase exposure.

The road through the windshield against the road in the chase picture, divided by the widget ratio,
is what the glass passes: 0.69, 0.79, 0.87, 0.58, 0.79 at 1:00 pm and 0.68, 0.81, 0.67 at 5:30 pm (five
poses where a clean road patch exists in both), median 0.74. The file values give 0.7 to 0.93 (tint
0.933 times the windshield piece's vertex colour 0.76 to 1), so vehicle glass uses the file values with
no fitted factor: tint times vertex colour (SCS Blender Tools glass, `Cd = diffuse * tint * vc2`).

What this corrects: the first pass (landed as `b9fcd9b`) fitted a 0.63 glass factor and took the cab out
of the meter, from the single picture `look2-cab/barstow.game.png`, where the outside is 1.3 stops
darker in the cab than in the chase picture. The fourteen pairs above do not show that; the picture was
most likely taken while the exposure was still adapting after the camera change. Both changes are
taken back. Barstow cab road ahead, sRGB: 128 before the first pass, 109 with it, 136 now.

Still open: ours is brighter than stock in both views (road at `a01`, linear: chase 0.26 against 0.20,
cab 0.28 against 0.18), so the gap is the day exposure and road shade, not the cab.
Checked again 12-06 (renderer) on the slice census pictures at `5454ef0` and later: over all 54 poses the mean exposure difference (`stops`, log2 of the mean linear luminance ratio) is -0.003, with five poses above +0.25 and five below -0.25; `a01` itself scores -0.06. So the still path (`ots parity`) has no day exposure bias. The gap above was measured on `ots play` shots (`--shots`, truck in view, the meter adapting over the drive); what differs between the two paths is not traced.

Black round mirror at the lower left of the W900 cab view (12-06, renderer, traced, not fixed): it is the fender mirror `/vehicle/truck/kenworth_w900/accessory/fl_mirror/mirror_01_int.pmd`, whose glass is `eut2.dif.lum.rfx` with diffuse 0 and base `/material/environment/hood_mirror_reflection.tobj`. `wts-app/src/mirrors.rs` `kind_of` knows only `far_mirror_reflection` and `close_mirror_reflection`, so the glass is drawn as a material with diffuse 0: black. The fix is a third mirror kind with its own view: `kind_of` returns it for `hood_mirror_reflection`, `find` groups its glass apart from the door mirrors (today the key is kind bit, inside, side), and the renderer needs a fifth and sixth view (`MAX_MIRRORS` is 4, the atlas is split in two halves by side in `mirrors.rs` line 318). Showing it the door close mirror's view instead would stretch that picture over a round face; not done.

Pink W900 hood in the cab view (12-06, renderer, traced, not fixed). The hood is `eut2.truckpaint`
(`/automat/55/551ac0cdf2de878d.mat`: specular 1, env_factor 1, fresnel bias 0.025 for truckpaint, base alpha
about 0.85). Our formula matches SCS Blender Tools `add_env_ng.py`, `fresnel_schlick_ng.py` and
`refl_normal_ng.py`. The new debug view `WTS_DEBUG=16` (red Fresnel, green mirrored-ray height, blue n.v) reads
on the Barstow hood: n.v 0.20 to 0.28, Fresnel 0.30 to 0.48, mirrored ray 5 to 10 degrees above the horizon.
The geometry is right, so the hood mirrors open sky everywhere.

The difference is what the reflection sees. Measured on the hood strip (480x60 at 820,650, red pixels,
display-linear green, which the red paint itself barely has):

| | a00 | a01 | a05 | a13 | b12 | b20 | b27 | b36 | b43 | ours (Barstow) |
|---|---|---|---|---|---|---|---|---|---|---|
| mean | 0.018 | 0.142 | 0.088 | 0.006 | 0.010 | 0.072 | 0.058 | 0.012 | 0.014 | 0.381 |
| max | 0.16 | 0.30 | 0.23 | 0.11 | 0.22 | 0.16 | 0.17 | 0.17 | 0.22 | |

Stock's peaks (0.2 to 0.3) are near our flat level, but stock's hood shows the scene: at `a01` the trees ahead
and to the left appear as dark upside-down silhouettes on the far half, with pale sky on the near half. The rig
runs `g_reflection 1`, `g_reflection_scale 0`: a live cube of the surroundings, not a fixed sky. Our
`env_vehicle` (common.glsl) has sky and a thin band of dark scenery under 5 degrees only. Raising that band to
12 degrees took the hood mean from 0.38 to 0.31 and would shift chrome and glass, so it was taken back. The fix
is a live vehicle cube: render the surroundings around the truck at low size, a face or two per frame, and
sample it in `env_vehicle`. The free mirror view slots in `wts-render/src/mirrors.rs` (four views, the W900 uses
two) are the cheapest path. It costs GPU time per frame, so it waits for a go-ahead. The same cause likely makes
the chrome air cleaner too bright. A second, smaller difference: our hood's lit diffuse alone (`WTS_DEBUG=13`)
has green 0.048 against stock's 0.003 to 0.010, so the paint colour itself is a little pink. Not traced.
Pictures: `A:/dev/wts-parity/cabexp/hood/` (d0 normal, d13 diffuse, d14 reflection, d16 terms).

Renderer 12-06, later the same night (branch `claude/ots-render5`): until the live cube exists, vehicle reflections
other than glass stop at 1 per channel in scene units, as a low-range cube capture would. The day sky is about 6
there, so paint and chrome now mirror it at a sixth. Peterbilt hood from the seat: green 77 sRGB (display-linear
0.074, inside stock's 0.006 to 0.142) at `a01`, `a13`, `b12` and `b27`, red everywhere, no pink; the air cleaner
is mid-gray. Ours is still the same at every pose (no scenery in the reflection). Pairs:
`A:/dev/wts-parity/render5/cab1/<id>.pair.jpg`; chase check `A:/dev/wts-parity/render5/look/chase_b27.jpg` (roof
top red, deck plate gray, as stock).

Night windows. The lit panes of the Los Angeles house rows (`eut2.lightmap.night`, quads 5 cm in front of
the wall) were drawn but could not be seen: the panes are dim texels (about 0.07 linear) and the cover was
their plain luminance, so a fourteenth of the colour reached the screen. The cover is now 16 times the
luminance (`LIGHT_COVER`, fitted) and the colour is the texture's own (`GLOW_LIGHT` 1.0, was 0.6), which
is what adding the texture over a dark wall gives. This rule serves every `light.tex` and `lightmap.night`
quad; only the Los Angeles spot was compared.

Defects at the night spot, ours against stock (`cabexp/la-night-stock-ours.jpg`):
- House walls, right third: dull yellow in ours, near black in stock (night ambient on walls too high).
- House walls, right third: dark red letter-like scribbles across the siding in most runs, none in one
  run of the same build. Looks like a wrong second texture on the wall material, and it changes between
  runs, so a loading-order fault. Not looked into.
- The lit house in stock stands further left and further away than our nearest row.
- Stock's street lamp pool on the left (bright patch on the ground) is missing in ours.
