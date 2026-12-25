# Barstow offer matrix (2026-12-06)

Every job the J list offers at Barstow for seeds 1, 2 and 3 (52 a seed), driven by the scripted run in the CPU
simulation (`sim_jobs_env` in `crates/wts-app/src/freight_yard.rs`; same collision world and driver as the window)
on main 8239a76, 55 mph, 1500 s a job. The offer list comes from `offer_list_env` in the same file.

70 of the 156 rows were run: every row under 20 km whose source yard, destination yard and trailer type had not
been run already. 10 deliver. Rows of 20 km or more were not run; their yards are the ones below.

Two window runs (seed 1, jobs 1 and 3) deliver too. Both fail PLAY: job 1 because the truck was 5.3 m off the lane
centre at -96209.6, 27.5, 12119.7 (the throw on the road below), job 3 because sector (-27, 3) was still uploading
when it came inside the 5.5 km radius (0.33 s at 40 mph, frames of 6 to 10 ms: late streaming, not a dropped frame).

## Stock parking limits (2026-12-07)

The delivery check now uses the limits measured in a live stock delivery (clean-room spec `trailer-parking.md`
section 4): the trailer's tail at most 1.25 m beside the place's axis (was 1.5) and at most 3.5 degrees off its
direction (was 15). The depth window (1.5 m past the node to 3.0 m short of it) already matched the measured depths.
Same build otherwise (gate routing), 55 mph, 1500 s a job.

| Rows (seed:job) | End (beside, along, off) | Now |
|---|---|---|
| 1:1 1:2 2:2 2:12 2:26 3:25 3:34, 34:45 | 0.31 to 0.64 m, 0.68 to 0.70 m, 1.1 to 2.3 degrees | deliver |
| 1:3 1:10 1:34 2:10 2:38 | 0.37 to 0.44 m, 0.67 to 0.70 m, 5.9 to 6.1 degrees | fail: heading only |
| 1:9 1:26 1:27 1:37 (American Lines) | 1.6 to 7.3 m, 21 to 38 m, 98 to 164 degrees | fail, as before |
| 1:40 2:13 1:36 3:35 3:42 1:28 3:40 1:46 (the gate table below) | nearest 5.8 m, 2.7 m, 36 degrees (re_train 3:35) | fail, as before |

None of the backing failures ends inside the new limits; the closest, re_train 3:35, is 5.8 m beside and 36 degrees
off. The five rows that no longer pass finish their backing with the tail 0.4 m off the axis and the trailer turned 6
degrees to take it out (`backing.rs` aims the trailer at the axis until the tail stops 0.8 m short of the node). Two
finish changes were tried and dropped: capping that turn at 1.7 degrees in the last 10 m, and fading it to none over
the last 10 m, left 9 and 11 of the 14 rows at 3.6 to 3.9 degrees. The land gate's job 45 seed 34 still delivers.
Rerun on main 13f492d (after the landing; main had new truck, collision and drive-ground changes): the same 8
deliver and the same 5 fail on heading, but hms_con_svc 2:27, which delivered on 14c9282 (1.1 m beside, 3.1 degrees on
the pre-merge build), now folds twice in its back leg and stops against something at -104588.6, 9.9, 5998.7 with the
trailer 34 m out and 47 degrees off. Not the parking rule: the first bad commit is 71917e4 (pull-away gear by time to
1500 rpm, `wts-drive/src/truck.rs`, branch `claude/ots-drivematch`), found by `just bisect-job` with 1500 s a run (the
recipe's 570 s is too short for this row: it reaches the yard at 782 s).

The flag word is now read by the spec (`Spot::difficulty`, `is_load`, `is_unload`, `length_m`; `docs/jobs.md`). Routes
still lead to the medium places, the only ones read as unloading places before; the same 14 rows end exactly as
above. Pick-ups then started on the first easy unloading place, because a rig put on a load point stood 0.5 to 1.4 m deep
in something (rows 1:1, 1:3, 2:2, 34:45). They start on load points now (below). Row numbers are as before (re_train
Bakersfield is still 3:35).

Pull-up (`backing.rs` `Phase::PullUp`): when the tail reaches the node with the trailer more than 2 degrees off the
axis or the tail more than 0.9 m beside it, the scripted driver pulls forward along the axis (at least 14 m, until the
rig is straight, at most 36 m) and backs in again, up to three times. All 13 rows deliver again on this build (main
739b01a plus the pull-up): 1:3 1:10 2:38 end at 0.02 m and 0.1 degrees, 2:10 at 0.13 m and 2.2 degrees, 1:34 at 0.14 m and
2.9 degrees; the other eight end as before (0.3 to 0.64 m, 1.1 to 2.3 degrees). On the flat strip (`reverse_test`, 21
starts) the two starts that ended 2.4 and 3.7 degrees off now end at 0.1. Still failing: re_train Bakersfield 3:35 never
reaches the node. There is no room to straighten on the axis (the rig stops 17 m out, 17 m beside it), so it backs in
at about 45 degrees and the trailer's rear corner meets the building beside the dock 2 m out and 5.8 m beside the axis;
unfold and back again repeat the same pose until the time runs out (5.8 m, 36 degrees). A shunt (pull up along the axis
when blocked near the node) was tried and dropped: it ended 13.7 m out. Getting in there needs a planned approach
(another staging side or turn direction). Row 1:39 (re_train Los Angeles) stops on the road this time, 17.2 km into a
13.3 km route (searched twice), before any backing.

re_train Bakersfield 3:35 delivers (2026-12-07, branch claude/ots-yards on main 04ba8ab): 0.04 m beside, 0.67 m along,
0.1 degrees. The new place-frame map (`OTS_YARD_TRACE=1`: u rows, v columns, the truck's and the tail's track) showed
the cause was not the building: the dock is a bay walled for 14 m on both sides, about 4 m clear, and the rig did reach
the axis, but a pile 2 to 5 m right of the axis 50 to 55 m out stopped it lining up with the trailer still 12 m off.
The lane check now wants 2.5 m clear on the axis (the truck stops for anything 1.5 m from its middle and runs up to a
metre off its line) and may pick a lane on the far side of the axis: the rig straightens 3 m left of it and backs in
straight. A planned 90-degree approach (across the front of the bays, then a reverse arc) was not needed for this row.
The other 12 rows: 10 deliver as before; seed:job 1:10, 1:34 and 2:10 (Coastline Mining) now stop against something on
the way to the staging point (-98063.1, 28.2, 9818.1), before any lining up, and do so without this change too.
`just bisect-job 502373e 04ba8ab 10 1` names the merge ac45314 (ground6 into main, after the spot flag word moved this
row to the place at -98037.2, 27.0, 9790.0). The staging turn there runs onto drive ground at 32.3 m, 5.3 m over the
yard, in a strip about 2.5 m long at -98062.3..-98064.2, 9818.4..9819.1 (`OTS_SIM_LINE`): above the obstacle band, so
the yard grid does not see it. A ground defect, for the ground worker.

Pick-ups at load points (spec "Load points 2026-12-07" and its correction of the same day: the trailer lies ahead of
the node) are on by default; `OTS_LOAD_POINTS=0` turns them off. All 14 rows deliver either way, the same in every run
since the job test waits for its workers (lockstep). Elegrid 38:2 delivers, and Bitumen's 10:2 backs 10 m straight up
before it turns round (`docs/jobs.md`, "Pick-ups at load points"). The vehicle-body sweep before the trailer is
made (spec L5) runs at every take; it hits nothing in the 14 rows. Row 9:1 (job 9, seed 1) is checked too, and it
now delivers: the rig backs through the 4 m gap between American Lines' logo sign and a construction light on a
line 1 m right of the axis (`docs/jobs.md`, "9:1 at American Lines"). `just land-self` runs 3:1 as well as 17:34 (Chemso to Starbridge, 6 km; 45:34 moved out, see Known failures).
3:3 delivers at 55 mph (0.50 m beside, 0.53 m along, 1.5 degrees). Angel City Airport leaves 39 m of axis before
two parked cars, so the rig straightens on a line 40 degrees off the axis and curves onto it 18 m out (the
short-lot back-in, `docs/jobs.md`, "Job 3, seeds 1 to 6"). It also delivers at 40, 50, 60 and 65 mph, but not at
45, where the route's hand-over clips an object before the turn.

Prefab collision from `coll` parts (2026-12-07, `docs/jobs.md`, "Collision from coll parts"): 13 of the 20 rows
deliver (45:34, 1:1, 2:1, 3:1, 10:1, 2:2, 12:2, 26:2, 38:2, 25:3, 3:2, 3:5 and 3:3). Seven stall where the scripted driver used
to pass through buildings, walls and posts that now stand:

| Rows | Where it stands | Leg | What it meets |
|---|---|---|---|
| 34:1, 34:3, 35:3 | -96748.7, 24.5, 11857.8 (supermarket depot) | Leave | the trailer waits in a 10 m bay between 1.5 m barriers; the first lane starts 49 m behind it past a kerb line, and no turn round is found |
| 10:2, 9:1 | -95871, 26.9, 13104 (Bitumen pick-up) | Leave | no turn round; the lane lies behind the buildings, through gaps of 3 to 4 m |
| 3:4, 3:6 | -102026.5, 7.9, 17620 (`re_train`) | Back | `us_rail_bumper_end` and a cabin |

The way out planned with the trailer (2026-12-07, `docs/jobs.md`): 16 of the 20 rows deliver. All Leave stalls
are gone: 10:2, 34:1 and 34:3 deliver. Four rows stop in their Back leg:

| Rows | Where it stops | What happens |
|---|---|---|
| 9:1 | American Lines, the trailer 1.9 m beside the place's axis, 54.6 m along it | the yard driver loops Reverse, Recover (blocked 48.8 m out), Align at the same spot |
| 35:3 | Page & Price Paper, Oxnard, 35.9 m beside the axis | Back leg |
| 3:4, 3:6 | -102026.5, 7.9, 17620 (`re_train`) | `us_rail_bumper_end` and a cabin, as before |

With the same search at the delivery place (2026-12-07): 17 of 20 deliver; 35:3 delivers. Left: 9:1 (rig at
-96499.7, 11846.4, American Lines) and 3:4, 3:6 (rig at -102027.3, 17616.0, Rail Export), no forward way to the axis.

### Known back-leg failures (owner call, 2026-12-07)

17 of 20 is enough for this round. Three rows are known failures in their Back leg: expected, not gate failures.
`just land-self` runs 17:34 and 3:1, which deliver.

| Row | Place | Where the rig stops | Why |
|---|---|---|---|
| 9:1 | American Lines (-96436.6, 11864.2, axis -0.95, -0.32) | -96499.7, 11846.4 | something on the axis 42 to 48 m out; no forward way to the axis, the yard driver loops Reverse, Recover |
| 3:4 | Rail Export (`re_train`) | -102027.3, 17616.0 | no forward way to the axis (`us_rail_bumper_end` and a cabin) |
| 3:6 | Rail Export (`re_train`) | -102027.3, 17616.0 | as 3:4 |

A back-in search with the trailer (planned backwards from the parked rig, followed with the yard driver's
backing law) delivers 9:1: 0.13 m beside, 1.44 m along, 3.4 degrees off. It is parked on branch
`claude/ots-yards-backin` (c2083e3), not landed: 3:5 then stops in its Back leg at Bitumen (-95885.2, 13106.1),
where the trailer drags along a low object 1 m high and the search plans the same 12 m of backing along it three
times.

The same run (20 rows) shows 8 rows stopping in their Road leg, before any yard, on the main merged at 015f1b4. At
-96696.8, 12744.6 the truck runs at 53 mph into an object 0.12 m wide and 1.2 m tall at the lane's centre.

| Rows | Where |
|---|---|
| 12:2 | -88358.1, 30.5, 14135.5 |
| 26:2, 25:3, 34:3 | -96696.8, 20.3, 12744.6 |
| 35:3, 3:3, 3:4, 3:6 | -100042.1, 19.4, 16338.7 |

At 64ba68c, before that merge, 12:2 delivers.

### Road-leg stalls fixed (2026-12-08)

`just bisect-job 64ba68c main 12 2 1500` names 1ee6a72 (road-side model offset counted from the road edge), merged
in 927e627. At all three positions the truck hits the first delineator post of a Road item. Our placeholder puts that
post at s = 0, and with the lateral now counted from the road edge it stands on a merging carriageway's lane. The
post units set `dynamic: true` with a mass, which stock treats as a free body the truck knocks aside
(world-content-2.md 12.2 and 22.3). Such posts are now drawn but get no fixed collision shape
(`SectorPackage::free`). Where along the item the first post stands is still open (run/lanes/re-questions.md).

With that fix and coll floors as wheel ground (item-collision-and-curves.md 10), 16 of the 19 matrix rows deliver.
12:2, 26:2, 25:3, 34:3 and 3:3 deliver again, and 3:4 and 3:6 are back to their known Back-leg failure at
-102026.9, 17616.7. 35:3 stops in its Road leg at -102415.1, 14.5, 15655.5:

| Row | Where | What happens |
|---|---|---|
| 35:3 | -102415.1, 14.5, 15655.5 | at -102350, 15696 the drive ground steps up 0.55 m along a diagonal strip (bridge split `or_bridge_split_0-3_exit`). The truck jumps 1 m at 45 mph, holds steer -0.06 after landing and runs into a pole 10.7 m tall, 7.3 m off its lane. |

The step is in the plain drive ground. The coll floors only make one wheel track meet it about 1 m sooner. The build
before this change makes the same 1 m jump and the same steer and passes the pole about 1.8 m further away
(run/yards/mx/g-base35.txt). The step in the drive ground is the defect to fix; the pole is a fixed solid.

## Routes end at the yard's gate (2026-12-07)

A company item names its prefab, and the prefab's nodes where a road joins it are the yard's gates (`Site::gates`,
from the map items; `arrive_env` in `freight_yard.rs` prints them). Before this, `offers::arrive` ended a route on the
lane nearest to the unloading place or to a point 34 m along its axis. In five of the nine new yards below, that lane
was a street along the back or side fence, not the street that leads in. A route now ends on the lane at a gate, at
the place nearest to that gate; yards without a gate the lane graph reaches keep the old rule.

| Yard | Row then (seed:job) | Route ended on | Now |
|---|---|---|---|
| hms_con_svc Bakersfield | 2:27 | road behind the west fence, 80 m from the gate | delivers |
| sb_whs Mojave | 1:48 (now 1:46) | road 70 m east; 14.7 km route | gate, 8.0 km route; stops in its back leg at -101501.0, 25.0, 10386.5 |
| pns_con_whs Indio | 1:40 | street north of the lot | gate; stops at -94166.8, 10.0, 19650.4 (back leg, 61 m beside the place's axis) |
| re_train Bakersfield | 3:35 | road west of the lot | gate; out of time with the trailer 5.8 m beside the axis, 2.7 m along, 36 degrees off |
| lum_car_dlr Los Angeles | 3:40 | road south of the lot | gate; stops at -100251.0, 22.0, 16183.8 (back leg) |
| gpw_rd_grg Indio | 2:13 | gate already | stops at the gate, -94060.1, 10.0, 20126.6 (end leg) |
| pnp_wd_pln Oxnard | 1:36 | gate already | stops at -106398.5, 10.0, 13749.4 (back leg) |
| aml_rail_str Bakersfield | 3:42 | gate already (on a lane 2 m apart) | stops 30.7 m out on the axis, 0.1 m beside it, at -105165.8, -0.1, 7658.3 |
| pt_trk_dlr Bakersfield | 1:28 | gate already | stops at -104023.8, 0.1, 8665.1 (back leg), as before |

The 12 rows that delivered on 3b1e715 and job 45 seed 34 still deliver. The offer order changes where two offers of a
yard now have different road lengths, so some rows got new numbers: seed 1 jobs 46 to 48, seed 2 jobs 46 to 49 and
seed 3 jobs 3/4 and 13/14 trade places (job 3:3 is now pns_con_sit1, 3:4 is aport_lax).

The bridge-pillar rows that now pass the bridge (main 00a9da4 with the gate rule) stop in Los Angeles yards, all in
their back leg: dw_air_pln 1:12 at -104280.0, 12.0, 17420.1; aport_lax 3:4 at -104248.8, 12.0, 17244.3; re_train
1:39 at -102045.0, 7.6, 17630.0; 42p_pck_pln 2:35 at -102999.4, 8.2, 17209.2; pns_con_sit1 3:3 and 3:28 at
-104510.1 and -104514.2, 23.3, 15840. Row 3:47 (sg_whs to ent_whs) stops at the sg_whs kerb, a ground row.

Stock pictures 25 m south of each new stop (`ots parity`, chase camera on the game's own pose; pictures in the
worktree's `run/yards/stock/shots-gate`):
- pt_trk_dlr: the parked cars our truck backs into stand in the same customer row in stock. Not a content defect.
- aml_rail_str Bakersfield: concrete beams, pipes, toilets, container and timber stand as in stock.
- gpw_rd_grg: stock parks a blue SUV in the bay where we park a yellow Mustang (parked cars are drawn
  at random; not a defect by itself). The tire stacks at the gate are hidden by the truck in the stock picture.
- sb_whs: we have small loblolly pines and a tamarisk where the truck stops (-101500.0, 25.0, 10416.1 and
  -101498.6, 25.0, 10417.0); stock shows a low bush there and no pine. For the world-content worker.
- lum_car_dlr: our camera, 5 m up at -100259.4, 16218.2, is inside a grey surface; stock at the same pose looks
  past the gate canopy into the lot. The canopy is lower or placed differently in ours. For the world-content worker.
- pnp_wd_pln: our hedges along the gate road are taller than stock's, and a flat blue rectangle lies left of the road
  where stock has grass. pns_con_whs: a flat cream slab covers the gate drive where stock shows plain concrete.

## Rerun on main 3b1e715 (2026-12-07)

The same 70 rows, same settings (55 mph, 1500 s a job; rows that ran out of 570 s were rerun with 1500 s).
12 deliver (10 before). Seed:job below.

| Rows | Where it stops | Leg | Owner | Rows (seed:job) |
|---|---|---|---|---|
| 12 | delivered | | | 1:1 1:2 1:3 1:10 1:34 2:2 2:10 2:12 2:26 2:38 3:25 3:34 |
| 10 | -102682.8, 12.1, 16708.2 (bridge pillar toward Los Angeles) | Road | ground | 1:4 1:12 1:35 1:39 2:11 2:35 3:3 3:4 3:28 3:47 |
| 4 | -102541.0, 8.0, 17360.9 and -102551.3, 8.9, 17353.9 (street over the water canal; seed:job 1:4 1:35, run as `4:1` and `35:1`) | road | Not an obstacle (0 contacts, throttle 1.0, 0 mph). The drive ground took every generated mesh as ground, Item meshes too: the canal's concrete bank (`/model/railing/water_canal_curve.pmd`, curve `0i004`, scale 1.5, no collision file) crests at 10.14 m across the street's 8.0 m, a 45 degree ledge the truck and its 25 t trailer climbed and stuck on. Stock draws no such ledge (parity pictures at -102541, 17361 and -102560, 17346). Item and Decor meshes are no drive ground now (`wts-drive/src/collision.rs`); they stay obstacles in `collide.rs`. All 12 delivering rows still deliver. The two rows now stop at -102344.0, 8.0, 17486.3 (re_train gate, contacts 8: guard rail and plastic barrier posts 1.4 to 1.8 m beside the lane) with the old job 11 seed 2 stop. Left: our canal rim still shows 2 m above the street (renderer, scale on height), see the picture pair A:/dev/wts-targets/ground4/jn/out/j1.side.png. | ground, yards |
| 4 | re_train yard gate (-102344.0, 8.0, 17486.3) and the gate props at -102306, 17527 (2026-12-07, ground6) | obstacle + ground | Obstacles now come only from models with a `.pmc` (spec item-collision-and-curves 1.1): rails and barriers at the gate no longer stop the truck, 1:4 and 1:35 pass it. Job 4 seed 1 then stood at -102301.7, 9.2, 17538.4: `/prefab/tollgate/tx_entrance_yard_gate.pmd` bases (1.2 m over the lane) were drive ground and launched it; tollgate props are no ground now and both rows deliver (0.1 m, 0.2 degrees; 0.1 m, 2.5 degrees). The 10 earlier delivering rows still deliver. Open: our canal bank still crests across the street (a flag-0 curve; forcing the mirror on it moves the bank off the street, see docs/process.md). | ground, yards |
| 8 | -98993.0, 27.0, 9687.4 (Chemso curve item) | Leave | ground | 1:17 1:18 1:19 1:20 2:18 2:19 2:20 3:20 |
| 6 | -95657.7, 26.9, 13136.7 (sg_whs kerb corner) | Leave | ground | 1:46 1:47 2:45 2:47 2:48 3:45 |
| 4 | -104120 to -103985, about 0, 6260 to 6284 (Bakersfield road) | Road | ground | 1:13 2:4 2:28 3:27 |
| 2 | -101877.8 and -101871.8, 25.0 | Road | ground | 3:10 3:39 |
| 4 | -96426.9, 20.1, 11867.9 (American Lines; props as in stock) | Back | yards | 1:9 1:26 1:27 1:37 |
| 3 | -99707.1, 22.3, 16729.4 (ent_whs Los Angeles) | Back | yards | 1:38 2:46 3:11 |
| 4 | Elegrid: leave -95885.7, 27.0, 13386.9 (2); back -95887.5, 27.0, 13393.7 and -95866.1, 27.0, 13422.1 (2) | Leave, Back | yards | 2:40 3:41; 2:9 1:33 |
| 1 | -96750.9, 24.5, 11922.0 (ed_mkt) | Back | yards | 1:45 |
| 9 | one yard each, reached now that the long rows run 1500 s: -94223.1, -94060.5, -106398.4, -105478.7, -105181.7, -104622.1, -104023.8, -101417.8, -100283.5 | Back | yards | 1:40 2:13 1:36 3:35 3:42 2:27 1:28 1:48 3:40 |
| 1 | -102055.1, 30.2 | End | yards | 2:39 |
| 4 | arrived, not parked when the time ran out | Back | yards | 1:25 2:25 2:33 2:37 |
| 2 | 9 to 18 m short of the route's end when the time ran out (16 km routes) | Road | time | 2:3 3:12 |

The ed_mkt throw is gone: job 33 seed 1 now reaches Elegrid and stops in its back leg.

## Failures by place (main 8239a76)

| Rows | Where (x, y, z) | Leg | Cause | Owner |
|---|---|---|---|---|
| 10 | -102682.8, 12.1, 16708.2 (bridge toward Los Angeles) | road | Not the pillar: `us_bridge_pillar_01.pmd` hangs 2 to 17 m below its node (box y -4.0 to 11.1, under the 12.1 deck). The truck stopped against a tree wall: generated Item mesh (material `treewalls3.tobj`, effect `eut2.grass`), one 17 m tall, 42 m long quad across the road at x -102691..-102685. Generated Item meshes now leave out submeshes whose material draws plants (`collide.rs` `is_plant`, obstacle cache `VERSION` 4); the sector's obstacle triangles fall from 7.4 M to 3.6 M. Fixed at the landing of branch `claude/ots-ground4`: 9 of the 10 rows pass the bridge (seeds 1 to 3). They now stop later: jobs 4 and 35 (seed 1) at -102540.7, 8.0, 17360.1 and -102551.3, 8.9, 17354.0 with 0 contacts (driver at 0 mph, gear 1, in a city junction; job 39 passes the same spot), job 11 seed 2 at -102343.7, 8.0, 17486.3 (contacts 4 to 21) | ground (done); the later stops are new rows |
| 8 | -98993.0, 27.0, 9687.4 (Chemso storage, start) | leave | a 3 m tall curve item (mesh 1058 Item submesh 7, x -99073..-98865) runs diagonally across the place's axis about 15 m in front of the rig; the truck's nose touches it after 5 m | ground (wrong side or offset, like the wall fixed in ab47d2e?) |
| 4 | -96192.1, 23.2, 12133.0 and -96208.1, 22.3, 12112.0 (east of ed_mkt) | road | the ground throws the truck 11 m up between -96231.1, 22.1, 12118.2 and -96220.9, 26.9, 12121.7 with no obstacle contact; it lands turned round | ground |
| 4 | -96426.9, 20.1, 11867.8 (American Lines, deliver) | back | the route ends east of the place and the place opens west; the staging turn finds no clear circle, and the rig drives into the cones, barriers and machines in front of the place | yard (mine) |
| 4 | -103990.7, -2.5, 6259.9 to -104119.4, -1.2, 6284.1 (Bakersfield) | road | stops on flat road (mesh 941, heights -2.50); nothing within 5 m but road, terrain and sidewalk | not found yet |
| 9 | -95657.7, 26.9, 13136.7 (6 rows leaving), -95649.6, 26.8, 13139.9 and -95626.7, 26.2, 13118.9 (3 rows delivering; one ran out of time going round the recover loop) (sg_whs) | leave, back | the kerb corner `/prefab/corners/kerb_corner_r16_8.pmd` at -95649.3, 26.7, 13125.6 stops the truck; its touch reaches 2 m up | ground or yard |
| 3 | -99707.1, 22.1, 16729.4 (ent_whs, Los Angeles) | back | backing gives up | yard (mine) |
| 3 | -95885.7, 27.0, 13386.9 (Elegrid, 2 leaving) and -95887.5, 27.0, 13393.8 (1 delivering) | leave, back | leaving: the way to the first lane is not open; delivering: the backing gives up | yard (mine) |
| 2 | -101871.8, 25.0, 10698.3 | road | the end of road mesh 535 (x -101969..-101872) | ground |
| 11 | one each: -96767.0, 31.8, 12220.0 (road), -96750.9, 24.5, 11922.0 (ed_mkt), -94223.0 and -94060.6 (Indio), -106398.7 (Oxnard), -105153.1, -104622.1, -104023.8 (Bakersfield), -101417 and -102055.1 (Mojave), -100283.6 (Los Angeles); see the table | back, end, road | not looked at | |
| 2 | Indio (bit_rd_wrk) | road | time up near the route's end (1500 s for 16 km): slow pull-away, with the gearbox author | |

Delivered: every in-town row into Bitumen (bit_rd_svc) and into Coastline Mining (cm_brx_pln), and Bitumen to
Bitumen at Kingman.

A hand driver meets the ground rows (bridge pillar, the throw east of ed_mkt, the Chemso item) the same way the
script does. The yard rows are the script's own backing; a hand driver backs in by eye.

## All offers

| Seed | Job | From | To | Trailer | km | Result |
|---|---|---|---|---|---|---|
| 1 | 1 | aml_rail_wrk | bit_rd_svc | dropdeck | 1.9 | Delivered |
| 1 | 2 | aml_rail_wrk | bit_rd_svc | dropdeck | 1.9 | Delivered |
| 1 | 3 | aml_rail_wrk | cm_brx_pln | dropdeck | 6.7 | Delivered |
| 1 | 4 | aml_rail_wrk | re_train (los_angeles) | lowboy | 13.3 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 1 | 5 | aml_rail_wrk | pns_con_sit2 (salt_lake) | dropdeck | 49.5 | not run (20 km or more) |
| 1 | 6 | aml_rail_wrk | lsf_crg_fwd (del_rio) | lowboy | 108.8 | not run (20 km or more) |
| 1 | 7 | aml_rail_wrk | ven_whs (yankton) | dropdeck | 123.1 | not run (20 km or more) |
| 1 | 8 | aml_rail_wrk | nmq_min_svc (peoria) | dropdeck | 157.6 | not run (20 km or more) |
| 1 | 9 | bit_rd_svc | aml_rail_wrk | dropdeck | 2.0 | Back leg: stands at -96426.9, 20.1, 11867.9 |
| 1 | 10 | bit_rd_svc | cm_brx_pln | dropdeck | 6.6 | Delivered |
| 1 | 11 | bit_rd_svc | cm_brx_pln | dropdeck | 6.6 | not run (same yards and trailer as a run row) |
| 1 | 12 | bit_rd_svc | dw_air_pln (los_angeles) | dropdeck | 14.3 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 1 | 13 | bit_rd_svc | gal_oil_svc (bakersfield) | lowboy | 18.1 | Road leg: stands at -104119.4, -1.2, 6284.1 |
| 1 | 14 | bit_rd_svc | sc_frm (riverton) | flatbed | 77.7 | not run (20 km or more) |
| 1 | 15 | bit_rd_svc | vor_oil_sit (longview_tx) | flatbed | 125.4 | not run (20 km or more) |
| 1 | 16 | bit_rd_svc | garc_train (little_rock) | lowboy | 130.4 | not run (20 km or more) |
| 1 | 17 | chm_che_str | chm_che_plnt (bakersfield) | gastank | 11.9 | Leave leg: stands at -98992.4, 27.0, 9687.6 |
| 1 | 18 | chm_che_str | re_train (bakersfield) | gastank | 12.5 | Leave leg: stands at -98992.4, 27.0, 9687.6 |
| 1 | 19 | chm_che_str | re_train (bakersfield) | fueltank | 12.5 | Leave leg: stands at -98992.8, 27.0, 9687.5 |
| 1 | 20 | chm_che_str | gas_che_str (indio) | fueltank | 17.9 | Leave leg: stands at -98992.8, 27.0, 9687.5 |
| 1 | 21 | chm_che_str | re_train (casper) | chemtank | 87.0 | not run (20 km or more) |
| 1 | 22 | chm_che_str | ven_whs (st_joseph) | box | 134.2 | not run (20 km or more) |
| 1 | 23 | chm_che_str | syn_che_plne (aberdeen_sd) | gastank | 135.5 | not run (20 km or more) |
| 1 | 24 | chm_che_str | syn_che_str (port_fourcho) | chemtank | 162.8 | not run (20 km or more) |
| 1 | 25 | cm_brx_pln | sg_whs | lowboy | 7.1 | Back leg: stands at -95649.6, 26.8, 13139.9 |
| 1 | 26 | cm_brx_pln | aml_rail_wrk | dropdeck | 7.8 | Back leg: stands at -96426.9, 20.1, 11867.9 |
| 1 | 27 | cm_brx_pln | aml_rail_wrk | lowboy | 7.8 | Back leg: stands at -96426.8, 20.1, 11867.7 |
| 1 | 28 | cm_brx_pln | pt_trk_dlr (bakersfield) | dropdeck | 8.9 | Back leg: stands at -104023.8, 0.1, 8665.2 |
| 1 | 29 | cm_brx_pln | nmq_min_plnt (omaha) | lowboy | 127.9 | not run (20 km or more) |
| 1 | 30 | cm_brx_pln | mwm_wst_whs (little_rock) | lowboy | 135.6 | not run (20 km or more) |
| 1 | 31 | cm_brx_pln | ali_car_dlr (des_moines) | dropdeck | 141.8 | not run (20 km or more) |
| 1 | 32 | cm_brx_pln | ws_trk_dlr (baton_rouge) | dropdeck | 151.4 | not run (20 km or more) |
| 1 | 33 | ed_mkt | ele_epw_svc | dropdeck | 2.2 | Road leg: stands at -96192.1, 23.2, 12133.0 |
| 1 | 34 | ed_mkt | cm_brx_pln | box | 6.9 | Road leg: stands at -96208.1, 22.3, 12112.0 |
| 1 | 35 | ed_mkt | re_train (los_angeles) | box | 12.8 | Road leg: stands at -102682.7, 12.1, 16708.4 |
| 1 | 36 | ed_mkt | pnp_wd_pln (oxnard) | box | 16.2 | Back leg: stands at -106398.7, 10.0, 13750.4 |
| 1 | 37 | ele_epw_svc | aml_rail_wrk | dropdeck | 2.0 | Back leg: stands at -96426.8, 20.1, 11867.7 |
| 1 | 38 | ele_epw_svc | ent_whs (los_angeles) | lowboy | 9.3 | Back leg: stands at -99707.1, 22.1, 16729.4 |
| 1 | 39 | ele_epw_svc | re_train (los_angeles) | dropdeck | 13.3 | Road leg: stands at -102682.7, 12.1, 16708.4 |
| 1 | 40 | ele_epw_svc | pns_con_whs (indio) | gooseneck | 15.5 | Back leg: stands at -94223.0, 10.0, 19523.4 |
| 1 | 41 | ele_epw_svc | vp_epw_sit (dodge_city) | log | 100.8 | not run (20 km or more) |
| 1 | 42 | ele_epw_svc | avs_met_scr (glasgow_mt) | lowboy | 120.1 | not run (20 km or more) |
| 1 | 43 | ele_epw_svc | apx_met_scr (sioux_city) | dropdeck | 129.0 | not run (20 km or more) |
| 1 | 44 | ele_epw_svc | nmq_min_qry (davenport) | gooseneck | 151.2 | not run (20 km or more) |
| 1 | 45 | sg_whs | ed_mkt | box | 1.9 | Back leg: stands at -96750.9, 24.5, 11922.0 |
| 1 | 46 | sg_whs | wal_mkt (los_angeles) | box | 8.8 | Leave leg: stands at -95657.7, 26.9, 13136.7 |
| 1 | 47 | sg_whs | 42p_pck_pln (los_angeles) | box | 12.0 | Leave leg: stands at -95657.6, 26.9, 13136.6 |
| 1 | 48 | sg_whs | sb_whs (mojave) | box | 14.7 | Back leg: stands at -101417.8, 25.6, 10373.4 |
| 1 | 49 | sg_whs | pns_con_sit (yuma) | dropdeck | 24.6 | not run (20 km or more) |
| 1 | 50 | sg_whs | re_train (ogden) | box | 53.5 | not run (20 km or more) |
| 1 | 51 | sg_whs | bit_rd_grg (roswell) | lowboy | 70.8 | not run (20 km or more) |
| 1 | 52 | sg_whs | equ_whs (longview_tx) | box | 121.5 | not run (20 km or more) |
| 2 | 1 | aml_rail_wrk | bit_rd_svc | dropdeck | 1.9 | not run (same yards and trailer as a run row) |
| 2 | 2 | aml_rail_wrk | bit_rd_svc | lowboy | 1.9 | Delivered |
| 2 | 3 | aml_rail_wrk | bit_rd_wrk (indio) | dropdeck | 16.2 | time up, driven 16225 m of a 16234 m |
| 2 | 4 | aml_rail_wrk | gal_oil_svc (bakersfield) | dropdeck | 18.2 | Road leg: stands at -103990.7, -2.5, 6259.9 |
| 2 | 5 | aml_rail_wrk | hms_con_svc (flagstaff) | lowboy | 31.9 | not run (20 km or more) |
| 2 | 6 | aml_rail_wrk | vp_epw_sit (odessa) | gooseneck | 95.1 | not run (20 km or more) |
| 2 | 7 | aml_rail_wrk | nmq_min_qry (fort_dodge) | dropdeck | 139.5 | not run (20 km or more) |
| 2 | 8 | aml_rail_wrk | nmq_min_qrys (houma) | dropdeck | 149.4 | not run (20 km or more) |
| 2 | 9 | bit_rd_svc | ele_epw_svc | dropdeck | 0.3 | Back leg: stands at -95887.5, 27.0, 13393.8 |
| 2 | 10 | bit_rd_svc | cm_brx_pln | lowboy | 6.6 | Delivered |
| 2 | 11 | bit_rd_svc | re_train (los_angeles) | lowboy | 13.2 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 2 | 12 | bit_rd_svc | bit_rd_svc (kingman) | dropdeck | 14.8 | Delivered |
| 2 | 13 | bit_rd_svc | gpw_rd_grg (indio) | dropdeck | 15.1 | Back leg: stands at -94060.6, 9.9, 20134.3 |
| 2 | 14 | bit_rd_svc | re_train (artesia) | flatbed | 74.9 | not run (20 km or more) |
| 2 | 15 | bit_rd_svc | bit_rd_svc (aberdeen_wa) | dropdeck | 98.8 | not run (20 km or more) |
| 2 | 16 | bit_rd_svc | jns_rail_str (des_moines) | dropdeck | 135.7 | not run (20 km or more) |
| 2 | 17 | chm_che_str | chm_che_plnt (bakersfield) | gastank | 11.9 | not run (same yards and trailer as a run row) |
| 2 | 18 | chm_che_str | chm_che_plnt (bakersfield) | chemtank | 11.9 | Leave leg: stands at -98993.0, 27.0, 9687.4 |
| 2 | 19 | chm_che_str | blo_frm_str (oxnard) | chemtank | 13.3 | Leave leg: stands at -98993.0, 27.0, 9687.4 |
| 2 | 20 | chm_che_str | gas_che_str (indio) | chemtank | 17.9 | Leave leg: stands at -98993.0, 27.0, 9687.4 |
| 2 | 21 | chm_che_str | hs_mkt (modesto) | dropdeck | 24.9 | not run (20 km or more) |
| 2 | 22 | chm_che_str | aport_den (denver) | fueltank | 89.2 | not run (20 km or more) |
| 2 | 23 | chm_che_str | garc_train (dallas) | gooseneck | 120.0 | not run (20 km or more) |
| 2 | 24 | chm_che_str | eg_che_str (joplin) | gastank | 126.8 | not run (20 km or more) |
| 2 | 25 | cm_brx_pln | sg_whs | box | 7.1 | time up, driven 7601 m of a 7057 m |
| 2 | 26 | cm_brx_pln | bit_rd_svc | dropdeck | 7.3 | Delivered |
| 2 | 27 | cm_brx_pln | hms_con_svc (bakersfield) | dropdeck | 11.5 | Back leg: stands at -104622.1, 9.9, 5990.0 |
| 2 | 28 | cm_brx_pln | gal_oil_svc (bakersfield) | lowboy | 15.4 | Road leg: stands at -104098.0, -1.3, 6281.2 |
| 2 | 29 | cm_brx_pln | dg_wd_saw (redding) | dropdeck | 46.7 | not run (20 km or more) |
| 2 | 30 | cm_brx_pln | re_train (clovis) | gooseneck | 81.5 | not run (20 km or more) |
| 2 | 31 | cm_brx_pln | hms_con_svc (pueblo) | lowboy | 87.1 | not run (20 km or more) |
| 2 | 32 | cm_brx_pln | xtm_con_svc (des_moines) | lowboy | 140.9 | not run (20 km or more) |
| 2 | 33 | ed_mkt | sg_whs | box | 1.9 | Road leg: stands at -96208.1, 22.3, 12112.0 |
| 2 | 34 | ed_mkt | ele_epw_svc | dropdeck | 2.2 | not run (same yards and trailer as a run row) |
| 2 | 35 | ed_mkt | 42p_pck_pln (los_angeles) | box | 11.9 | Road leg: stands at -102682.7, 12.1, 16708.4 |
| 2 | 36 | ed_mkt | pnp_wd_pln (oxnard) | box | 16.2 | not run (same yards and trailer as a run row) |
| 2 | 37 | ele_epw_svc | sg_whs | dropdeck | 0.5 | Back leg: stands at -95626.7, 26.2, 13118.9 |
| 2 | 38 | ele_epw_svc | cm_brx_pln | dropdeck | 6.6 | Delivered |
| 2 | 39 | ele_epw_svc | ele_epw_sit (mojave) | dropdeck | 9.2 | End leg: stands at -102055.1, 30.2, 11093.0 |
| 2 | 40 | ele_epw_svc | re_train (los_angeles) | lowboy | 13.3 | Leave leg: stands at -95885.7, 27.0, 13386.9 |
| 2 | 41 | ele_epw_svc | tay_con_grg (amarillo) | lowboy | 80.7 | not run (20 km or more) |
| 2 | 42 | ele_epw_svc | st_met_wrk (san_angelo) | dropdeck | 98.4 | not run (20 km or more) |
| 2 | 43 | ele_epw_svc | dpw_oil_svc (buffalo) | lowboy | 108.6 | not run (20 km or more) |
| 2 | 44 | ele_epw_svc | aport_ord (chicago) | lowboy | 164.2 | not run (20 km or more) |
| 2 | 45 | sg_whs | chm_che_str | box | 6.7 | Leave leg: stands at -95657.7, 26.9, 13136.7 |
| 2 | 46 | sg_whs | ent_whs (los_angeles) | dropdeck | 9.0 | Back leg: stands at -99707.1, 22.5, 16730.0 |
| 2 | 47 | sg_whs | ent_whs (los_angeles) | box | 9.0 | Leave leg: stands at -95657.6, 26.9, 13136.5 |
| 2 | 48 | sg_whs | ven_whs (los_angeles) | box | 11.6 | Leave leg: stands at -95657.4, 26.9, 13136.0 |
| 2 | 49 | sg_whs | sb_whs (mojave) | box | 14.7 | not run (same yards and trailer as a run row) |
| 2 | 50 | sg_whs | gas_che_str (camp_verde) | box | 33.8 | not run (20 km or more) |
| 2 | 51 | sg_whs | hms_con_svc (riverton) | dropdeck | 76.5 | not run (20 km or more) |
| 2 | 52 | sg_whs | oh_con_hom (san_antonio) | dropdeck | 117.6 | not run (20 km or more) |
| 3 | 1 | aml_rail_wrk | bit_rd_svc | dropdeck | 1.9 | not run (same yards and trailer as a run row) |
| 3 | 2 | aml_rail_wrk | bit_rd_svc | lowboy | 1.9 | not run (same yards and trailer as a run row) |
| 3 | 3 | aml_rail_wrk | aport_lax (los_angeles) | lowboy | 14.0 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 3 | 4 | aml_rail_wrk | pns_con_sit1 (los_angeles) | dropdeck | 14.5 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 3 | 5 | aml_rail_wrk | gal_oil_svc (bakersfield) | dropdeck | 18.2 | not run (same yards and trailer as a run row) |
| 3 | 6 | aml_rail_wrk | cm_min_qry (nogales) | dropdeck | 47.9 | not run (20 km or more) |
| 3 | 7 | aml_rail_wrk | pet_oil_well (san_antonio) | dropdeck | 121.9 | not run (20 km or more) |
| 3 | 8 | aml_rail_wrk | nls_rd_wrk (fayetteville) | lowboy | 123.0 | not run (20 km or more) |
| 3 | 9 | bit_rd_svc | aml_rail_wrk | dropdeck | 2.0 | not run (same yards and trailer as a run row) |
| 3 | 10 | bit_rd_svc | vp_epw_sit (mojave) | dropdeck | 8.7 | Road leg: stands at -101871.8, 25.0, 10698.3 |
| 3 | 11 | bit_rd_svc | ent_whs (los_angeles) | box | 9.3 | Back leg: stands at -99707.2, 22.1, 16730.3 |
| 3 | 12 | bit_rd_svc | bit_rd_wrk (indio) | dropdeck | 16.2 | time up, driven 16158 m of a 16176 m |
| 3 | 13 | bit_rd_svc | pet_oil_well (san_antonio) | dropdeck | 120.7 | not run (20 km or more) |
| 3 | 14 | bit_rd_svc | nls_rd_wrk (marysville) | lowboy | 123.9 | not run (20 km or more) |
| 3 | 15 | bit_rd_svc | nmq_min_qry (sioux_falls) | dropdeck | 128.9 | not run (20 km or more) |
| 3 | 16 | bit_rd_svc | tay_con_sit3 (cedar_rapids) | dropdeck | 145.1 | not run (20 km or more) |
| 3 | 17 | chm_che_str | chm_che_plnt (bakersfield) | gastank | 11.9 | not run (same yards and trailer as a run row) |
| 3 | 18 | chm_che_str | chm_che_plnt (bakersfield) | gastank | 11.9 | not run (same yards and trailer as a run row) |
| 3 | 19 | chm_che_str | re_train (bakersfield) | gastank | 12.5 | not run (same yards and trailer as a run row) |
| 3 | 20 | chm_che_str | gal_oil_svc (bakersfield) | box | 15.8 | Leave leg: stands at -98991.9, 27.0, 9687.7 |
| 3 | 21 | chm_che_str | chm_che_plnt (phoenix) | gastank | 35.6 | not run (20 km or more) |
| 3 | 22 | chm_che_str | re_train (pocatello) | chemtank | 71.3 | not run (20 km or more) |
| 3 | 23 | chm_che_str | re_train (kennewick) | chemtank | 92.4 | not run (20 km or more) |
| 3 | 24 | chm_che_str | sc_frm (havre) | chemtank | 123.0 | not run (20 km or more) |
| 3 | 25 | cm_brx_pln | bit_rd_svc | lowboy | 7.3 | Delivered |
| 3 | 26 | cm_brx_pln | aml_rail_wrk | dropdeck | 7.8 | not run (same yards and trailer as a run row) |
| 3 | 27 | cm_brx_pln | gal_oil_well (bakersfield) | dropdeck | 15.3 | Road leg: stands at -103990.6, -2.5, 6260.9 |
| 3 | 28 | cm_brx_pln | pns_con_sit1 (los_angeles) | lowboy | 15.9 | Road leg: stands at -102682.8, 12.1, 16708.3 |
| 3 | 29 | cm_brx_pln | sg_whs (sacramento) | dropdeck | 38.8 | not run (20 km or more) |
| 3 | 30 | cm_brx_pln | nmq_min_str (raton) | dropdeck | 79.7 | not run (20 km or more) |
| 3 | 31 | cm_brx_pln | nls_rd_wrk (shreveport) | dropdeck | 133.6 | not run (20 km or more) |
| 3 | 32 | cm_brx_pln | jns_rail_str (lafayette) | lowboy | 150.4 | not run (20 km or more) |
| 3 | 33 | ed_mkt | sg_whs | box | 1.9 | not run (same yards and trailer as a run row) |
| 3 | 34 | ed_mkt | bit_rd_svc | dropdeck | 2.2 | Road leg: stands at -96192.1, 23.2, 12133.0 |
| 3 | 35 | ed_mkt | re_train (bakersfield) | box | 15.0 | Road leg: stands at -96767.0, 31.8, 12220.0 |
| 3 | 36 | ed_mkt | pnp_wd_pln (oxnard) | box | 16.2 | not run (same yards and trailer as a run row) |
| 3 | 37 | ele_epw_svc | aml_rail_wrk | dropdeck | 2.0 | not run (same yards and trailer as a run row) |
| 3 | 38 | ele_epw_svc | cm_brx_pln | dropdeck | 6.6 | not run (same yards and trailer as a run row) |
| 3 | 39 | ele_epw_svc | vp_epw_sit (mojave) | log | 8.7 | Road leg: stands at -101877.8, 25.0, 10699.1 |
| 3 | 40 | ele_epw_svc | lum_car_dlr (los_angeles) | dropdeck | 9.7 | Back leg: stands at -100283.6, 21.3, 16233.9 |
| 3 | 41 | ele_epw_svc | aml_rail_str (bakersfield) | lowboy | 13.4 | Leave leg: stands at -95885.7, 27.0, 13386.9 |
| 3 | 42 | ele_epw_svc | aml_rail_str (bakersfield) | gooseneck | 13.4 | Back leg: stands at -105153.1, 0.0, 7653.6 |
| 3 | 43 | ele_epw_svc | st_met_wrk (san_angelo) | dropdeck | 98.4 | not run (20 km or more) |
| 3 | 44 | ele_epw_svc | asb_gen_pln (aberdeen_sd) | dropdeck | 130.5 | not run (20 km or more) |
| 3 | 45 | sg_whs | ent_whs (los_angeles) | lowboy | 9.0 | Leave leg: stands at -95657.8, 26.9, 13136.9 |
| 3 | 46 | sg_whs | ent_whs (los_angeles) | box | 9.0 | not run (same yards and trailer as a run row) |
| 3 | 47 | sg_whs | re_train (los_angeles) | gooseneck | 12.9 | Road leg: stands at -102682.8, 12.1, 16708.2 |
| 3 | 48 | sg_whs | sb_whs (mojave) | box | 14.7 | not run (same yards and trailer as a run row) |
| 3 | 49 | sg_whs | sht_mkt (pueblo) | box | 80.7 | not run (20 km or more) |
| 3 | 50 | sg_whs | ent_whs (wichita_fall) | dropdeck | 99.3 | not run (20 km or more) |
| 3 | 51 | sg_whs | elm_whs (austin) | box | 120.4 | not run (20 km or more) |
| 3 | 52 | sg_whs | ent_whs (harrison) | box | 125.1 | not run (20 km or more) |

## Known failures (2026-12-08, jobmenu)
- 45:34 (SellGoods to Bitumen, Barstow): stops at -96618.2, 11819.4, ends Driving. Cause: PAVEMENT ENDS sign pole at -96615.8, 11822.8 is solid here; stock's is a dynamic Sign body (world-content-2.md 22.3, mass 50/100). Out of the land-self gate until Sign items are dynamic.
