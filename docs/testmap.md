# The test map

One small map that loads in the real game and in `ots` (goal: `docs/goal.md`, "One test map for
both engines"). `wts-testmap` builds it from the player's own install each time. Nothing it
writes goes into git: the map lives under `run/`, which is ignored.

## Build it

```
cargo build --release -p wts-testmap -p wts-app -p wts-baseline -p wts-nav
wts-testmap build --plan loop  --out run/testmap-loop     # the loop map, under 1 s
wts-testmap build --plan block --out run/testmap-block    # step 1: four whole Los Angeles sectors
```

`--game DIR` picks the install, `--src-map usa` the stock map, `--name otstest` the new map's name.
The output folder is a map mod: `map/otstest.mbd`, `map/otstest/sec*.{base,aux,snd,data,desc,layer}`.
Beside the map it writes:

- `testmap.json`: the manifest. Per piece: the stock rectangle and sector files it came from, how
  far it was moved, items kept and cut by kind, and where the loop enters and leaves it. Then the
  start pose, one pose per piece, the loop length and the sectors written.
- `spots.json`: the same poses in the format `ots parity` and `wts-baseline` read.

Other commands: `wts-testmap survey [--top N]` ranks stock sectors by metres of road steeper
than 5 %, and `wts-testmap where X Z` prints how one stock sector's items sit in its square.

## What is in the loop map

Six pieces, each a square cut from the stock ATS map, set down one after another and joined by
295 copied road segments into a closed loop of 17.6 km. Five sector files, 4.1 MB.

| Piece | Stock place | Square | What it covers |
|---|---|---|---|
| `la-city` | Los Angeles centre, sector -26,+4 | 1000 m | dense city, 64 prefabs (junctions, ramps), 378 signs, 3 companies, 2 garages, a fuel pump, 7 service points |
| `desert` | Nevada, sector -21,-2 | 700 m | open desert, 5 roads, terrain and brush |
| `truck-stop` | sector -11,+1 | 600 m | a fuel station outside town: 1 fuel pump, 2 garages, 6 service points, 16 prefabs, 128 signs |
| `oakland-signs` | Oakland centre, sectors -29,-3 and -29,-2 | 900 m | 255 signs, 37 prefabs (city junctions), 132 trajectory items, a company |
| `forest` | near Eureka, sector -30,-7 | 700 m | a tree-lined town street, 5 prefabs; not dense forest |
| `grade` | sector -24,-16 | 900 m | a climb of 27 m between the loop's way in and way out |

`wts-testmap survey --fuel` lists the sectors that have fuel pumps, fewest prefabs first; the
`truck-stop` slot takes the first of them that a road crosses.

How a piece is cut:

- An item is kept when every node it uses lies inside the square. Items that reach over the edge
  are dropped, and so are the parts of a prefab whose prefab was dropped.
- A road whose neighbour was dropped is an open end. The tool looks for a way through the piece
  from one open end to another over vehicle roads and prefabs, in the direction the roads run.
- Each plan slot lists several places. The tool takes the first place that a plain two-lane road
  crosses (one lane each way, no centre offset), because that lane layout exists in every kind of
  country and the lanes of a joining road then meet the lanes at both ends.
- Joining roads are copies of the road at the way out, with nodes no more than 50 m apart. The
  height eases from one end to the other.
- An open end can lie hundreds of metres inside its square. The joining road runs straight on
  from it, along the end's direction, until it is 15 m past the square's edge. It curves only
  between the squares and comes in to the next piece straight the same way.
- The next piece is put at the first place where the joining road's tightest bend is 100 m or
  wider. The closing road is the shortest clear curve with the same limit.
- Everything of a piece in a joining road's path is removed: scenery, roads, rails and junctions
  within 9 m of the centre line (45 m inside a piece's own square, except 60 m from the road's
  ends), and terrain strips within that distance plus their own width.

## Run it in `ots`

```
ots shot --map-mod run/testmap-loop --map otstest --cache run/cache-loop --at X,Y,Z --look YAW,PITCH
ots play --map-mod run/testmap-loop --map otstest --sector-cache run/world-loop \
    --at X,Y,Z --script --route-loop run/testmap-loop/testmap.json [--laps N] --hidden --mute
```

`--map-mod DIR` mounts the folder over the game's archives. `--route-loop` routes pose to pose
through the manifest and back to the first. Use your own cache folders as above: the shared ones
under `A:/dev/cache` belong to the stock map. Set `WTS_NAV_CACHE` to your own folder too; the lane
graph cache is keyed on the map name and the `.mbd` file's time.

One lap is 17.6 km and does not fit a 10 minute job, so drive it in three parts. `--loop-part
FROM:LEGS` routes LEGS legs starting at pose FROM (1 is the first pose), and the run ends when the
truck reaches the last lane of the route:

| Part | Flag | From, to | Length | `--seconds` |
|---|---|---|---|---|
| 1 | `--loop-part 1:2` | `la-city`, `desert`, to `truck-stop` | 3.7 km | 300 |
| 2 | `--loop-part 3:3` | `truck-stop`, `oakland-signs`, `forest`, to `grade` | 4.5 km | 330 |
| 3 | `--loop-part 6:1` | `grade`, the closing road, to `la-city` | 9.5 km | 480 |

Start each part at its first pose with `--at`. The start point is 4 m ahead of the pose and
2.25 m to its right, on the lane that runs the loop's way:

```
jq -r '.poses[] | [.position[0]+.facing[0]*4-.facing[1]*2.25, .position[1],
    .position[2]+.facing[1]*4+.facing[0]*2.25] | map(tostring) | join(",")' run/testmap-loop/testmap.json
```

Check the lanes without a window (about 1 s):

```
OTS_MOD=run/testmap-loop OTS_MAP=otstest WTS_NAV_CACHE=run/nav WTS_NAV_ANY=1 \
    wts-nav route --from X,Y,Z --to X,Y,Z
```

`WTS_NAV_ANY=1` lets a route start on any lane. Without it `wts-nav` snaps to the largest network
of the map, which here is the street grid inside `la-city` and not the loop.

## Run it in the real game

Through `rw-runner`, queued, muted, with its own home folder:

```
wts-baseline shots --spots run/testmap-loop/spots.json --size 1920x1080 --out run/shots-loop \
    --runner <rw-run.exe> --repo <roadwright> --mod <abs>/run/testmap-loop --run-dir <abs>/run/game-loop \
    --queue "spira-tool heavy -n <name>-game -t 590 --game --"
ots parity --spots run/testmap-loop/spots.json --out run/shots-loop --ours-only \
    --map-mod run/testmap-loop --map otstest
wts-baseline run --spots run/testmap-loop/spots.json --only POSE --secs 20 --warm 15 ...   # frame times; one pose per launch
```

The game loads the mod with `rw-run launch --preview otstest --mod DIR --start x,y,z,fx,fz`.

## First results (2026-12-06, RTX 4090, 1920x1080)

Loading:

- The loop map loads in the real game: the truck is placed 14.6 s after launch, and the five
  per-pose launches took 6.9 to 10.5 s from teleport to a drawn frame.
- `ots` draws everything around the start 1.3 to 1.8 s after launch (3 sectors, shared GPU).
- The four-sector block (`--plan block`) loads in `ots` but hangs the real game after the
  teleport: one core busy, no log line. One desert sector loads in the game as cut, as stock files
  and moved to the origin, so the fault is in that block and was not found.

Stock game, 20 s standing at each pose after 15 s of warm-up, one launch per pose, each inside one
`spira-tool heavy --game --exclusive-gpu` job:

| Pose | mean ms | fps | p95 ms | p99 ms | worst ms | load s |
|---|---|---|---|---|---|---|
| `la-city` | 1.648 | 607 | - | 3.267 | - | 7.8 |
| `desert` | 2.262 | 442 | 2.806 | 3.343 | 4.232 | 10.5 |
| `oakland-signs` | 2.385 | 419 | 2.574 | 2.928 | 3.365 | 7.1 |
| `forest` | 3.204 | 312 | 4.780 | 6.004 | 6.661 | 6.9 |
| `grade` | 2.397 | 417 | 3.238 | 3.509 | 3.879 | 9.5 |

`la-city` and `oakland-signs` were measured before the joining roads' strips were cleared (70
items); the other three after.

`ots`, scripted drive of the loop (shared GPU, so not a timing to compare): 235 s at
`--cruise 55` covered 3.1 km through `la-city`, `desert`, `oakland-signs` and into `forest`, and
ended PLAY PASS. Frame time mean 2.83 ms (354 fps), p99 5.69 ms, worst 27.79 ms; the truck stayed
upright and never touched the ground with its body.

Missing content in every `ots` drive: 0 models, 0 textures, 0 materials not in the store, 0 frames
with a needed sector not drawn.

The `ots` figures at the same five poses under an exclusive GPU are still owed. Timing runs are
the coordinator's; the command is `ots parity --spots run/testmap-loop/spots.json --ours-only
--map-mod run/testmap-loop --map otstest` for pictures and a standing `ots play --at POSE` per pose
for frame times.

Picture match at the five poses (`ots parity`, colour difference dE, lower is closer):

| Pose | dE | brightness | edges missing % | edges extra % |
|---|---|---|---|---|
| `la-city` | 20.1 | +2.4 | 16 | 24 |
| `desert` | 15.2 | +8.4 | 13 | 20 |
| `oakland-signs` | 12.9 | +2.7 | 23 | 30 |
| `forest` | 26.3 | +7.0 | 8 | 28 |
| `grade` | 24.3 | -8.0 | 13 | 13 |
| mean | 19.7 | +2.5 | 15 | 23 |

Defects in the `ots` picture against the game's, by position:

- `la-city`: a road surface seam across the lower third where the joining road starts; the hedge
  on the left drawn as separate blocks; parked cars missing top centre; clouds where the game has
  a clear sky.
- `desert`: light slabs in both bottom corners and a sky-coloured hole bottom right at the join;
  bushes a brighter green.
- `oakland-signs`: power-line cables missing right of centre.
- `forest`: a dry-grass terrain slab over the road in the bottom third; trees larger and more of
  them; lamp posts missing.
- `grade`: sky-coloured terrain holes left middle, right middle and bottom left; a wide gravel
  wedge bottom right.

In the game's own pictures the world ends at each piece's edge, and the left half of
`oakland-signs` is flat grey ground.

## Second round: the lap, and what it exposed (2026-12-06)

The first results above are from the five-piece map of the first round (8.6 km). The map is now
six pieces and 17.6 km, so its poses moved; the stock-game timings were not repeated.

The lap in `ots`, three parts, on the final build, shared GPU (frame times are not for comparison):

| Part | Driven | Time | Furthest from lane centre | Result |
|---|---|---|---|---|
| 1 `--loop-part 1:2` | 3,674 m | 163.2 s | 3.36 m | PLAY PASS |
| 2 `--loop-part 3:3` | 4,494 m | 250.2 s | 3.38 m | PLAY PASS |
| 3 `--loop-part 6:1` | 9,458 m | 382.7 s | 0.74 m | PLAY PASS |

Every part: truck upright, body never touched the ground, 0 models, 0 textures and 0 materials
not in the store, 0 frames with a needed sector not drawn. The real game loads the same map and
places the truck at all six poses (`run/shots-final`; the `oakland-signs` picture is the game's
"dozing" screen).

Engine faults found and fixed (`crates/wts-world`):

- Terrain slab over the ramp in `grade` (test map 1494, 41, 2305; stock -95251, -61689).
  `ots` paired each height of a terrain profile with the outer edge of its column. The heights
  belong to the inner edge: the first height is the vertex at the road's edge. So every bank sat
  one column too far out, and the highway's bank there was 5 m too high 30 m out and covered half
  the ramp. Evidence: only under the inner-edge pairing is the profile named "down straight" a
  steady slope and "down dam" a steady slope with one berm. Pictures: `run/before/slab.ours.png`
  and `run/shots-after/slab.ours.png` on the test map, `run/look/stock-top.jpg` and
  `run/look/stock-top-after.png` on the stock map, the game's `run/shots-slab/slab.game.png`.
  The truck now drives through the piece (part 3).
- Pale kerb along roads with a `sh` shoulder (seen at `grade`, `forest` and `desert`). The
  shoulder model has one look per road surface. `ots` drew its first look; the game draws the
  look named like the road side's template look.
- Sky-coloured holes beside a road where its side profile differs from the road before it (seen
  at the `grade` pose, and at the same road on the stock map, -95728, -61800). `ots` gave a road
  one cross-section for its whole length, so two roads in a row met with a step and a gap. The
  map format stores a "previous profile" on terrain items: a strip starts at the profile before
  it and ends at its own. Roads now do the same with the road that ends at their first node, and
  terrain items use their stored field. Pictures on the stock map: the game's
  `run/shots-gstock/gstock.game.png`, `run/look/gstock-before.png`,
  `run/shots-gstock/gstock.ours.png`. The blend is linear along the road; the game's curve was
  not measured.

Still wrong in `ots` at that stock spot after the fix: a thin sky-coloured strip far left behind
the trees, a dark steep band halfway up the bank on the right, a shoulder strip paler than the
game's, and dark branches lying on the ground at the foot of the left tree.

Picture defects of the first round, sorted:

| Defect | Cause | State |
|---|---|---|
| `grade`: terrain slab, wide gravel wedge | engine: profile pairing | fixed |
| `grade`, `forest`, `desert`: pale kerbs along the road | engine: shoulder look | fixed, shoulder still paler than the game's |
| `grade`: sky-coloured holes left and right of the road | engine: no blend from the previous road's profile | fixed on the stock map; the test-map pose was not pictured again |
| `desert`: sky-coloured hole and slabs at the join | copy: the joining road is a copy of the `la-city` street (pavement, 5 m of side ground) | stays |
| `forest`: dry-grass slab over the road | copy: the joining road's side terrain, gone with the profile fix and the straight run in | gone |
| `la-city`: road seam where the joining road starts | copy: two road looks meet | stays |

## Known faults

- Joining roads are bare: 5 to 30 m of side ground copied from one road, then nothing. At a
  join the picture shows sky-coloured gaps in both engines.
- The road into `oakland-signs` runs 555 m inside that piece's square, because the stock road
  there was cut at the far edge. A strip 45 m each side was cleared for it (295 items in all
  joins), which took rails, two junctions and some of the signs the piece was cut for.
- The joins at `oakland-signs` link a two-lane road to a one-way street with two lanes. `ots`
  links the lanes by position and routes through; whether the game's traffic crosses those joins
  was not checked.
- The closing road is 8.5 km, almost half the lap. Pieces cannot be turned, so the loop closes
  the long way round.
- `cargo test -p wts-world --test sector_edge` fails on main without this branch's changes too
  (6,870 vertices missing, 35 extra).

## What it does not cover

- ETS2. The plan cuts only the ATS map `usa`.
- Whole-sector cases: far models, long view distances over many sectors, sector streaming at speed.
  The pieces are 600 to 1000 m squares, so everything beyond their edges is empty.
- Weather, night, and the stock map's traffic density. City and census spots stay as the check
  that the test map is not hiding a case.
- Dense forest. The `forest` slot found a town street; no redwood sector has a plain two-lane road
  across a 700 m square.
- Ground changes (dirt, gravel). The `truck-stop` piece is paved.
- The four-sector Los Angeles block (`--plan block`) still hangs the real game.
