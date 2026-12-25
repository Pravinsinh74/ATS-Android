# Truck against the world

In `ots play` the truck and its trailer are stopped by buildings, barriers, poles, signs and
parked props. This page says where the shapes come from, what they cost, how the contact
works, and what was measured. Dated 2026-12-05.

## Switches

| What | How |
|---|---|
| Collisions in `ots play` | On by default. `OTS_COLLIDE=0` in the environment turns them off. |
| Lines around the truck | Key F8. `OTS_COLLIDE_LINES=1` starts with them on (scripted runs have no keys). |
| Collisions in `drive_test` | Off by default. `OTS_COLLIDE=1` turns them on; it needs `WTS_GAME`, `WTS_COOK` and `WTS_CACHE`, and `WTS_MAP` for a map other than `usa`. |
| The collision test | `cargo run --release -p wts-drive --example collide_test -- [--no-pad] [name:x,z ...]` |
| What a sector ships | `cargo run --release -p wts-world --example collide_survey -- -- -24,3` (sector numbers) |

Line colors in the F4 view: green is a shape the game ships, orange is walls taken from the
visible model, blue is walls of a model bent along a curve. The view draws every triangle edge
within 80 m of the truck. Over 12,000 triangles it shrinks the reach to 50, 30, then 18 m. The
lines are made again, on their own thread, each time the truck has moved 40 m.

## What the game ships

A model can have a `.pmc` file next to its `.pmd`. It holds boxes, cylinders, spheres and convex
pieces per variant. The reader is `crates/wts-formats/src/collision.rs`, written from mwl4's
ConverterPIX (`structs/pmc.h`, `model/collision.cpp`), which is public. Three things that source
does not say were measured against the visible models with `collide_survey`: a box size is the
full extent, a cylinder's axis is the shape's own Z, and convex vertices are in the shape's frame.

Few models ship one. Counts of placed copies in three city sectors:

| Group | Barstow (-24, 3) | Truckee (-27, -5) | Bakersfield (-27, 1) |
|---|---|---|---|
| `model/sign` with a `.pmc` / all | 382 / 386 | 541 / 547 | 671 / 674 |
| `model/props` with a `.pmc` / all | 387 / 792 | 446 / 1,342 | 608 / 2,398 |
| `asset/props` with a `.pmc` / all | 5 / 84 | 0 / 12 | 13 / 239 |
| `model/building` with a `.pmc` / all | 0 / 102 | 0 / 222 | 0 / 397 |
| `model/barrier` with a `.pmc` / all | 0 / 19 | 0 / 795 | 0 / 304 |
| `prefab/corners` with a `.pmc` / all | 0 / 151 | 0 / 267 | 0 / 549 |

No public source says how the game keeps a truck out of a model that has no `.pmc`. For those
models the walls of the visible model stand in.

## Coverage by item kind

| Item kind | Shape used | Notes |
|---|---|---|
| Signs, traffic lights, sign posts | Real (`.pmc`) | 99% of placed signs ship one. The few without fall back to visible walls. |
| Props (lamps, hydrants, benches, bins, pumps) | Real where shipped, else visible walls | About a third to a half of placed props ship one. |
| Gas station prefabs | Real where shipped (3 of 10 at Barstow), else visible walls | |
| Buildings, depots, adverts, bridges, tunnels | Visible walls (fallback) | None ship a `.pmc` in the three sectors. |
| Barriers, railings and walls placed as models | Visible walls (fallback) | |
| Parked cars, trucks, trailers, bikes | Visible walls (fallback); a few bikes and machines are real | |
| Rocks and stones | Visible walls (fallback) | |
| Junction and corner prefabs | Visible walls (fallback) | Only faces steeper than 45 degrees. Their flat parts are ground. |
| Fences, walls and rails laid along a curve | Bent walls (fallback) | Faces lower than 0.25 m are left out so kerbs stay climbable. |
| Road templates with raised sides | Bent walls (fallback) | Same rule. |
| Roads, terrain, sidewalks, kerbs | None (ground) | The wheels feel them through the ground ray casts. A 0.1 m kerb is climbed at 10 mph with 0 obstacle contacts. |
| Trees, bushes, grass | None, on purpose | 11,819 to 37,037 copies a sector. A few tree models ship a `.pmc` (28 copies at Truckee); they are not used yet. |
| Decals, far scenery, water, sky | None, on purpose | |
| Railings and barriers that come from a road definition | None | The engine does not build them at all yet, so nothing is drawn there either. |
| Moving things (traffic, trains, animated movers) | None | Movers are met at their placed pose only. There is no traffic yet. |

"Nothing to collide with" in the build report counts placed copies that have no `.pmc` and no
face steeper than 45 degrees: 453 at Barstow, 998 at Truckee, 1,606 at Bakersfield. They are flat
things such as plazas and ground patches.

When a model has several variants with different shapes (35 of 44 such models at Barstow), the
build takes the variant whose visible parts match what the sector draws. That is a guess from
names and it can pick the wrong one.

## Build cost per sector

Obstacles are built on a job from the sector package and cached next to the sector cache
(`collide/*.wcol`, same key as the sector plus a version). The streamer in
`crates/wts-drive/src/truck/contact.rs` runs on its own thread, keeps the sectors within 400 m
of the truck, and drops them past 1,200 m.

| Sector | Built cold | Read from the cache | Size | Triangles |
|---|---|---|---|---|
| Barstow (-24, 3) | 320 ms | 11 ms | 17.80 MiB | 350,943 |
| Barstow (-25, 3) | 538 ms | 24 ms | 43.55 MiB | 839,044 |
| Barstow (-24, 2) | 27 ms | not timed | 0.95 MiB | not noted |
| Truckee (-27, -5) | 621 ms | 27 ms | 45.73 MiB | 988,021 |
| Truckee (-27, -4) | 83 ms | 4 ms | 7.10 MiB | 141,019 |
| Bakersfield (-27, 1) | 1,119 ms | 50 ms | 79.74 MiB | 1,582,585 |
| Bakersfield (-27, 2) | 581 ms | 26 ms | 40.43 MiB | 792,081 |

A cold build needs the sector package, which costs about as much again when it is not cached
(330 to 740 ms). The scripted Barstow run holds four sectors: 97.1 MiB, loaded in 56 ms from the
cache.

The size is the weak point. Almost all of it is visible-model walls: 13,404 triangles are real
shapes at Barstow (-24, 3) against 398,175 visible and 132,754 bent. See the open points.

Layout: each distinct shape is stored once in its model's frame with a bounding-volume tree over
its triangles. A placed copy is a transform and a box. A 64 by 64 grid over the sector lists the
copies in each cell. A query is a box and it never allocates.

## How the contact works

File: `crates/wts-drive/src/truck/contact.rs`. `Truck::tick_with_obstacles` runs the plain tick
and then the contact step.

- The truck is two boxes from its own data (cab with hood, and the frame behind it), the trailer
  one box. All start 0.45 m above the ground, so kerbs and low things pass under the body and are
  left to the wheels.
- Each box is tested against the triangles in its reach (box against triangle, 13 axes). The
  contact points are the triangle clipped to the box, at most 96 a tick.
- Obstacles push sideways only. A face that would lift the body or press it down is skipped or
  met as the wall under it. A crash cannot throw the truck into the air.
- Ten passes of impulses, taken in turn with the trailer coupling. Friction 0.35, no bounce.
  Position correction is 0.4 of the overlap, at most 0.1 m a tick.
- A tick with no contact leaves the truck state and the replay hash exactly as with collisions
  off. A tick allocates nothing.
- The truck never waits. If a needed sector's obstacles are not loaded, the truck sees none
  there and the tick is counted ("steps with a needed sector's obstacles not loaded").

## Checks

All runs are release builds on 2026-12-05. `collide_test` drives the Kenworth W900 at 30 mph (the
kerb at 10 mph), keeps the throttle down for 3 s after the first touch, and runs every case twice
to compare replay hashes. The pad is a made-up flat sector with a wall, a 0.3 m post and a 0.8 m
rail. The other targets are found in the map around the named spot.

| Spot | Run | Speed before | 0.5 s after | At the end | Deepest overlap | Upright (1 = level) | Lift | Verdict |
|---|---|---|---|---|---|---|---|---|
| pad | wall, head on | 29.7 mph | -0.1 | 0.0 | 0.077 m | 1.000 | 0.03 m | pass |
| pad | post, head on | 29.7 | 0.0 | 0.0 | 0.013 m | 1.000 | 0.03 m | pass |
| pad | rail at 15 degrees | 29.7 | 22.2 | 6.1, slid 19.7 m, turned 12 degrees | 0.016 m | 1.000 | 0.03 m | pass |
| pad | rail at 15 degrees, with trailer | 24.5 | 22.3 | 17.5, turned 14 degrees | 0.034 m | 1.000, trailer 1.000 | 0.03 m | pass |
| pad | wall, with trailer | 24.5 | -0.2 | 0.0 | 0.022 m | 0.999, trailer 1.000 | 0.03 m | pass |
| Barstow | building wall, head on | 20.9 | 0.0 | 0.0 | 0.101 m | 0.986 | 0.08 m | pass |
| Barstow | pole (0.3 m), head on | 29.7 | 0.2 | 0.2 | 0.301 m | 0.998 | 0.09 m | pass |
| Barstow | wall face at 15 degrees | 29.3 | -0.4 | 0.0 | 0.131 m | 0.997 | 0.05 m | pass |
| Barstow | kerb (0.1 m) | 9.8 | slowest 9.7 | 9.8 | 0 contacts | 1.000 | 0.04 m | pass |
| Barstow | building wall, with trailer | 20.5 | -0.1 | 0.0 | 0.116 m | 0.988, trailer 0.986 | 0.09 m | pass |
| Truckee | building wall, head on | 19.7 | 0.2 | 0.5 | 0.134 m | 0.983 | 0.17 m | pass |
| Truckee | wall face at 15 degrees | 29.4 | 0.0 | 0.0 | 0.044 m | 1.000 | 0.03 m | pass |
| Truckee | building wall, with trailer | 16.6 | -0.1 | 0.0 | 0.015 m | 0.992, trailer 0.987 | 0.26 m | pass |
| Bakersfield | building wall, head on | 30.1 | 0.0 | 0.5 | 0.279 m | 0.999 | 0.03 m | pass |
| Bakersfield | pole (0.3 m), head on | 29.8 | 0.0 | 0.0 | 0.005 m | 0.999 | 0.05 m | pass |
| Bakersfield | wall face at 15 degrees | 29.1 | 0.0 | 0.0 | 0.043 m | 0.999 | 0.06 m | pass |
| Bakersfield | kerb (0.1 m) | 9.8 | slowest 9.4 | 9.8 | 0 contacts | 1.000 | 0.04 m | pass |
| Bakersfield | building wall, with trailer | 24.5 | 0.0 | 0.0 | 0.102 m | 0.999, trailer 0.998 | 0.05 m | pass |

The trailer coupling gap stayed at 0.000 m in every trailer run. Every case gave the same replay
hash on its second run. Truckee had no pole and no kerb with a clear run-up within reach of the
spot, so those two were not run there.

Limits of these numbers:

- The only true low rail is the made-up one on the pad. None of the three spots has a guardrail
  within 250 m with a clear run-up, so the map "15 degrees" rows hit a wall face or a fence
  instead. Each of those stopped the truck where the pad rail let it slide, probably because the truck
  met a post or an edge first.
- The uphill walls (Barstow, Truckee) are reached at about 20 mph: the run-up is too short for 30.
- "Lift" is the highest the truck origin got over the ground under it. A sample that jumps 2 m
  in one tick is the ray finding another ground layer and is left out.

Tick cost with collisions on, and allocations:

| Run | Mean | 99th percentile | Worst | Ticks |
|---|---|---|---|---|
| Pad and Barstow, all ticks | 0.0107 ms | 0.0330 ms | 0.270 ms | 11,699 |
| Pad and Barstow, ticks that touched | 0.0144 ms | 0.0349 ms | 0.111 ms | 1,272 |
| Truckee and Bakersfield, all ticks | 0.0286 ms | 0.0649 ms | 0.181 ms | 8,682 |
| Truckee and Bakersfield, ticks that touched | 0.0362 ms | 0.0703 ms | 0.074 ms | 753 |

Heap allocations inside the tick: 0 over 40,762 ticks.

`drive_test` passes with collisions off and with `OTS_COLLIDE=1`. All 13 replay logs give the
same hashes in both modes, since no tick on the gate route touches an obstacle (0 touched, 0 with
obstacles missing). Median tick 0.0060 ms off and 0.0061 ms on. With collisions on, the worst
tick was 113 ms once and 2,370 ms in another run. Those are waits, not contact work: the test
wrapper waits for a sector's obstacles so its result does not depend on load timing, and `ots
play` never waits.

`ots play --spot barstow --script --hidden --mute` prints PLAY PASS with collisions on, with the
lines on, and with `OTS_COLLIDE=0`. With collisions on the truck step averaged 37 to 48 us across runs (32 to 46 us
with them off), 0 steps touched an obstacle, and 1 step, the first, ran before its
sector's obstacles were loaded. Frame rates of these runs are not comparable: other workers were
using the GPU.

Unit tests: `cargo test -p wts-drive contact` (4 tests). `cargo check --workspace --all-targets`
passes with main merged in.

## Open points

1. Memory. One city sector holds 18 to 80 MiB of obstacle triangles, almost all from visible
   models. Convex hulls or simplified walls per model would cut this by a large factor. Not done.
2. The ground treats steep prefab faces as drivable. A truck can ride up a 1.2 m raised island
   as if it were a ramp. This is in the ground code, not the obstacle code. The obstacle step
   only pushes sideways, so it does not add to it.
3. Road-edge railings and barriers that come from road definitions are not built by the engine.
   They are neither drawn nor solid.
4. Trees are not solid. A few ship a `.pmc`; using only those trunks would be cheap.
5. The variant of a `.pmc` is picked by a name match with the visible parts. A wrong pick gives
   a shape that does not match the picture. F4 shows it.
6. The obstacle cache key does not include the cooked store's version. A re-cook that moves
   model vertices would need a bump of `VERSION` in `crates/wts-world/src/collide.rs`.
7. Not compared with the stock game. How hard stock stops a truck at a wall, and which props it
   lets a truck knock over, are not measured.
8. In the F4 picture at Barstow, lamp posts left and right of the junction carried no lines, and
   the diner was outlined only inside the reduced reach. Not yet explained for the lamp posts.
