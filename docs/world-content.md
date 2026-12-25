# World content: what stock shows and `ots` did not (parity census row 11)

2026-12-06, worker `ots-worldcontent`. Code: `crates/wts-world/src/content.rs`, hooked in
`build.rs::gather` (two lines) and shown by `ots probe near`.

Sources (clean room): the game's own definition files read at run time (`/unit/hookup/**.sii`,
`/def/condition_data.sii`, `/def/vehicle/traffic_storage_*.sii`, `/def/world/mover*.sii`); the SCS
modding wiki pages "Map items" and "Units/hookup"; TruckLib (item kinds Hookup, Mover, Walker,
Cutscene) and ConverterPIX (`.pmg` locator hookup strings).

## Where each missing thing lives

| Thing (spots) | Held by | Before | Now |
|---|---|---|---|
| Parked cars, pickups, vans, trucks (all six spots) | `Hookup` map items `traffic.parked.*`, and locator hookups of prefabs and models, pointing at `parked_vehicle` units (`allowed_vehicle[]`, `condition_data[]`) | read, not placed | placed: chassis, wheels and paint from `traffic_vehicle` definitions, picked by a hash of the position, with the unit's time, area and chance conditions tested for 1 pm |
| Fire truck, event pickup (main_street) | same, with a named vehicle (`traffic.<name>`) instead of a type and tags | read, not placed | placed |
| Loaders, digger, telehandler, dozer, small props on locators (yard, others) | `lod_model_hookup` units on locators of prefabs (yard: `wy_railroad_construction.pmd`) | locator hookups not read | placed, first model of the list, variant and look from the unit |
| Silos, cable drums, pipes, pallets, generator (yard) | `cutscene_instance` hookup (`cutscene_names: wy_rail_con`) on the same prefab | not read | not built. The cutscene's own definition was not found under `/def` or `/unit`; see "Not built" |
| Bins, mailbox, hydrant, bushes along the curb (los_angeles) | `Curve` map items, model `suburb_props_plane_curve.pmd`, variation `mix2`, fixed step 28 m; two curves of 299 m and 325 m pass the spot | read and laid by `items.rs`, nothing visible | unchanged, not my file: see "Needs another owner" |
| Standing people (main_street 20, yard, barstow, oakland) | `Mover` map items with one node and speed 0, and `mover_hookup` locator units | read, not placed | placed in frame 0 of their idle clip, baked into a static model by the cooker (`wts-cook/src/posed.rs`) |
| Walking people, moving machines, trains | `Mover` with a path, `Walker` areas, `Trajectory` | read, not placed | not built (animation and AI) |
| Moving cars and trucks | spawned by the game on prefab and road lanes, no map item | `ots play --traffic` only | unchanged |
| Parked trailers (oakland: 220 in one sector; yard, barstow) | `parked_trailer` hookup units | not read | not built |
| Stacked containers (oakland) | not traced | | |
| Chevron barrier (barstow) | not traced | | |
| Dark traffic lights (all) | signal heads are placed by `build.rs`; lamp state exists only in `ots play --traffic` (`wts-app/src/traffic.rs`, `wts-traffic` signals) | dark in parity stills | unchanged, not my file. `ots play` shows them lit (red) at Barstow |
| Particles, sounds, animated hookups | `particles`, `sound`, `animated` hookup units | not read | counted, not built |

Counts for one sector come from `WTS_CONTENT_DEBUG=1`; `WTS_CONTENT_LOCS=<text>` lists each locator
hookup; `WTS_NO_CONTENT=1` turns the whole pass off.

## Guesses in the code (unconfirmed)
- The `Hookup` item flags are not read for the zone (the old area-bit guess turned stock's 50% neutral
  chance into 10% home and was dropped, `world-content-2.md` 1.3): the zone is the Traffic Areas covering the
  slot, nothing else.
  extra in one kind of area.
- The static world is dressed for 1 pm (`DRESS_MINUTE`), the hour of the census pictures. Night
  parking (the `sleep` condition) needs the hour passed in.
- The vehicle at a spot is picked by a hash of its position. Stock picks at random, so the exact car
  differs from any stock picture; the count and the kinds are what to compare.
- Chance conditions use 10/25/50/75/90% for very low to very high.

## Cooked store

Streamed `ots play` draws only what the cooked store holds, and the shared store was cooked from
`def/world`, `def/sign` and `font/sign`. Until it also holds the roots below, `content.rs` leaves the
new models out (one message, no "not in the store" counts):

    wts-cook all --cache <store> --defs unit/hookup --defs def/vehicle/ai --defs def/vehicle/ai_wheel
      --defs def/vehicle/f_wheel --defs def/vehicle/r_wheel --defs def/vehicle/t_wheel

That adds 1,656 models, 2,399 materials and 2,340 textures, 0.47 GiB stored, in 2 s. 13 models and one
texture named by those files are absent from the archives. The durable fix is to add these roots to
`MAP_ROOTS` in `crates/wts-cook/src/all.rs:217`. A copy of the store with them cooked is at
`A:/dev/cache/wts-cook-3002-worldcontent`.

## Needs another owner

- Los Angeles curb props (bins, mailboxes, hydrant): two `Curve` items of `curve.0602i`
  (`/model/props/planes/suburb_props_plane_curve.pmd`, variation `mix2`, fixed step 28 m, 299 m and 325 m)
  pass the `los_angeles` spot and draw nothing. Traced 2026-12-06, two causes, both outside my files:
  1. Every part of that model is a card collapsed to a line: `center32` has the box
     x -0.09..-0.09, z 79.77..79.77, y 0.01..1.18. The material effect is
     `eut2.billboard.tsnmapcalc.shadow.asafew` and the second texture set holds the half width in x
     (-0.38..+0.38) with 32768 in y. Nothing in the repo handles `eut2.billboard`, so the triangles have
     no area. Fix in the renderer: for that effect move each vertex by `uv1.x` along the camera's
     horizontal right vector in the vertex shader. Stopgap in `wts-world/src/items.rs` `bend_curve`:
     move each vertex of such a piece by `uv1.x` along model x before bending (the card then faces along
     the street).
  2. The parts sit one after another along z in the file (`center7` at 4.1 m, `center32` at 79.8 m,
     `center38` at 111.5 m). `part_extent` (`items.rs`, inside `bend_curve`) returns nothing for a part
     of zero length (`lo < hi`), so `singles` is empty, `apart` is false and one copy is measured as
     the whole 108 m spread; each chosen part is then drawn at its own offset inside that copy. Fix:
     let `part_extent` return zero-length parts (`lo <= hi`), treat the model as `apart` when the
     chosen parts do not overlap in z, and subtract the chosen part's own least z (not the
     variation's) when the copy is laid, so every copy puts its card at the copy's start.
  Not tested: neither change was built, the file belongs to the ground worker.
- `eut2.billboard` cards (77 materials in the map cook) still go through the leaf-card spread; they need a camera-facing path (mesh worker).
- Lamp state in stills: `ots parity` and `ots shot` have no signal state; `wts-app/src/traffic.rs`
  owns it.

## What moving traffic and people need

1. Skinned draw of `Mover` models with one clip from `model_anim` (the cab already draws skinned
   meshes). Standing people then need only a fixed or looping clip at the item's node.
2. Movers with a path: travel along the item's nodes at `speed`, with `delay_at_end` and the bounce or
   loop flag from the item.
3. Walkers: an area and a count of people; pick points inside, walk between them.
4. Cars and trucks: `wts-traffic` already spawns and drives them in `ots play --traffic`; parity
   stills would need a seeded spawn at the picture's hour.
5. Standing people in frame 0 of their idle clip: placed now as static posed models (see below).

## Scenes, standing people and parked trailers (second pass, 2026-12-06)

### Scenes (yard props: silos, pipes, pallets, drums, cable reels)

- A `cutscene_instance` hookup unit names its scene file by its own unit name:
  `cutscene.instance.wy.railroad.construction` is `/map/scenes/prefab/wy_railroad_construction.sbd`.
  The `cutscene_names[]` value in the unit (`wy_rail_con`) appears in no scene file and is not used.
  This was read off the two listings (unit names and file names). In a streamed drive from the yard
  3 hookups found their file and 6 did not (not traced: likely garage scenes kept in another folder).
- Scene file layout, decoded from the files themselves with the sector item reader:
  16-byte map header, 52 bytes of bounds (3 integers, 10 floats), node count, item count, the items
  in sector item form, the nodes (56 bytes each), 12 closing bytes. `read_scenes` in
  `crates/wts-world/src/content.rs` rebuilds the bytes in sector order and parses them.
- Every scene has one `CameraPoint`; its node is the scene origin. Each `Model` item is placed at its
  offset from that node, turned by the hookup's rotation. `Compound` items are flattened.
- 111 of the 170 scene files parse. The rest are an older map version (896) or hold item kinds the
  reader does not know. Scenes can also hold `Hookup`, `Mover` and `Sign` items; only `Model` items
  are placed.
- Checked at `yard`: 71 models placed, and the silos, pipes, pallets, cable reels, cabin and loader
  attachments sit where the stock picture has them.

### Standing people

- A `Mover` item with one node and speed 0 names a `mover_model_group` unit (`mover.work_idle`). The
  group lists `desc_tags[]`; every `mover_desc` unit whose `group_tags[]` hold all of them fits. One
  body and one of its `variants[]` are picked from the item's position.
- They are drawn in the model's bind pose: arms held out from the body. Stock plays the idle clip
  named by the group's `anim_tags[]` through `mover_anim` units. That needs a skinned draw for world
  models, which belongs to the renderer.
- Flags (`flagus*` movers) have no unit of that name in `def/world/mover*.sii` and are left out.
- `WTS_NO_STANDING_MOVERS=1` leaves people out.

### Parked trailers

- `parked_trailer` hookups are read (`allowed_trailer[]`, `rear_align`, `probability_day`) and matched
  to `traffic_trailer` units in `def/vehicle/traffic_storage_trailer*.sii`. A trailer backs up to the
  hookup with its rear at the locator when `rear_align` is set, else centred.
- On by default since the cook fix of 2026-12-06. The cook used to spread every squeezed triangle
  with a second texture set into leaf cards, whatever its material; `billboard::expand_model` now asks
  for the material and spreads only `leaves` effects (and `eut2.billboard` cards, unchanged for now).
  Census of the ATS map cook: 494,442 triangles in 81 other effects were being spread (lamps 116,181,
  building layers 86,209). `billboard::REV` is 2, so every model cooks again (46,909 models, 25 s).
  `WTS_CLUMP_CENSUS=1` on `wts-cook all` lists the materials left alone.
- `def/vehicle/trailer` is in `MAP_ROOTS`; a store cooked before that leaves trailers out in streamed
  play (no "not in the store" count).
- Checked: car transporter at the Barstow dealer (-97038, 11983) and a box trailer at a Los Angeles
  dock draw whole; `long_view` bushes and `forest` trees keep their volume.
- The trailer's own length comes from its model file (`Registry::ends`), not the cooked box.
- Not built: landing gear down, company paint (`company_look`).

### Seen and not mine

- (Fixed on main by the texture-slot and vertex-extras landings, checked 12-06 at `cd839cc`: they draw gray.) The two cement silos at `yard` drew black. Their body material is
  `eut2.dif.spec.mult.dif.spec.iamod.dif.spec.tsnmapuv`, which the renderer does not shade.

## Results

Six census spots, `ots parity --ours-only`, stock picture left, ours right:
`A:/dev/wts-parity/worldcontent/preview/<spot>.after.side.jpg` and `<spot>.before-after.jpg`.

| Spot | Colour difference before | after | Still wrong, by position |
|---|---|---|---|
| rest | 12.0 | 12.0 (buildings region 6.9 to 4.7) | parked cars at the far lot, top left, now show; kinds differ from stock |
| main_street | 39.2 | 39.4 | cars now on both sides; fire truck at right middle is dark where stock's is white and red; a purple car and a yellow SUV where stock has a white pickup and a yellow sports car (random pick); no people; buildings too dark (not this task) |
| los_angeles | 30.6 | 30.6 | bins left middle, hydrant and mailbox right middle still missing; houses white, no trees (not this task) |
| oakland | 20.5 | 20.5 | no visible change; distant yard trucks and trailers missing; skyline too big, fence too tall (not this task) |
| barstow | 17.6 | 17.7 | cars at the far crossing differ; chevron barrier missing; fence on the right that stock lacks (not this task) |
| yard | 20.5 | 20.7 | loaders, dozer and parked pickups now show, top left; silos, drums, pipes, pallets missing top left to top middle; orange fences and green strips that stock lacks (not this task) |

The colour difference rises a little where cars appear because our pick differs from stock's and the
score compares pixels.

Frame time, shared GPU (other jobs running, so only the pair matters), `ots play --spot barstow
--script`, 60 s, own store with the roots cooked:

| Run | Mean | Median | 99th | GPU all | Opaque and sky |
|---|---|---|---|---|---|
| without content | 10.27 ms | 11.14 | 17.08 | 5.65 | 4.76 |
| with content | 10.33 ms | 11.43 | 16.60 | 5.73 | 4.98 |
| with content, second run | 10.69 ms | 10.66 | 22.74 | 5.94 | 5.04 |

All three print PLAY PASS with models, textures and materials "not in the store" at 0. The 0.1 to 0.4
ms is inside the noise of a shared GPU (an earlier pair on a quieter queue read 5.39 without and 5.04
with). A quiet-GPU pair is owed: the two commands above with `WTS_NO_CONTENT=1` and without, each
with its own `--sector-cache` folder, because the switch does not change the sector cache key.
AI vehicles have no far LOD in this pass (the chassis model is drawn at every distance).

Streamed play with the store cooked: `A:/dev/wts-parity/worldcontent/preview/play-main_street.jpg`
(`ots play --at -106059.7,68.2,-16139.2 --script`, PLAY PASS). Nine parked cars and a van stand in
the stalls with wheels and paint. Wrong in that picture and not from this task: dark sky with a pale
streak top left, dark trees.

## Yard cars behind the fence (slice b32 to b43, traced 2026-12-07)

- At `b40` stock shows seven cars in the Coastline Mining car park; we show one. The cars are `traffic.parked.car.common`
  hookups on the locators of placed models (not `Hookup` items), so `place` gets `area = None`.
- That unit's condition lines need `condition.zone.work & working.hours` (prob very high) or `zone.home`; with no
  area only the last line holds (`not zone.home & not zone.work & not rest_area`, prob medium). At 13:00, 5 of 6 hooks
  around (-98570, 9995) fail on the chance roll ("condition not met").
- Not fixed: where stock gets the zone of a locator is unknown (not the item flags: bits 8-15 of a Model item hold its
  colour variant, and the `Hookup` area bits `AREAS` are only read off `Hookup` items). Candidates: the prefab or
  model item's own flags, or the city/zone polygons of the map. Next step: read the zone from items near
  b40 that stock fills (car park `-98563,9997`) and compare their flags to an empty residential lot.
- No moving mover (train) exists in the sectors around b40, so the "railcars" are the one maroon site building
  (which we draw) and the cars above. No railcar item is missing there.
- Checked 2026-12-07 for the dark train line behind the fence at `b36`, `b39`, `b40`: the sectors around it hold no
  `Mover` with more than one node or a speed, no `AnimatedModel`, no `Walker`, and no hookup that names a train car
  (the 99 `traffic.parked.trailer.custom` hooks allow only `truck context`, i.e. a semi trailer; the train cars are
  `traffic_trailer` units in `def/vehicle/ai/train_cars*.sui`, reached only through `traffic_storage_train*.sii`). So the
  map data places no railcar: stock draws them from its traffic spawner on the rail `Trajectory` items (38 near b37),
  which is not world content. Needs the RE answer on how trains are spawned before anything can be built.
- Implemented 2026-12-07 from the RE spec (`hookup-conditions.md`): a hookup's zone is the set of tags of the Traffic
  Area items covering its position (node polygon, or `range` around the nodes) plus the `data_context` tags of each
  area's rule (`def/data_context.sii`); `Hookup` item flag areas still add their tag. The roll stays a stable hash of the
  hook position (stock's seed is untraced). At `b40` the car park now fills (6 cars and 4 light trucks in the lot; stock
  shows 7 cars, different mix by chance). Not checked: residential streets (home zone lines) against stock.
- Correction 2026-12-07: the first zone commit (4c0722b) did nothing: the `data_context` units name rules as
  `traffic_rule.industry` while a Traffic Area item stores `industry`, so no tag matched. Fixed (the prefix is stripped).
  Now the six `traffic.parked.car.common` hooks in the b40 lot all fill (1 light truck, 5 cars; 90% line). Stock re-rolls
  the draw per load (three launches filled the same five slots with different vehicles); we keep a stable hash of the
  hook position, because a built sector is cached and would freeze one roll anyway.

## Known difference: the occupancy roll

Stock re-rolls which parked vehicle stands at a spot (and whether one does) every time the area loads.
Ours rolls once from a hash of the spot's position (`chance(p, salt)` in `content.rs`) and the result is
cached in the sector. Two loads of the same spot always agree here and may disagree in stock. Moving the
roll out of the cached build into spawn time is a later step; until then compare counts and kinds, not
which exact car stands where.

## Trains (in steps)

Stock trains are AI traffic on rail lanes (rules: `A:/dev/wts-re/specs/train-spawning.md`, not copied here).
Step 1, lane geometry (`wts-world/src/rail.rs`, `wts_nav::build::road_lanes`): the shipped maps carry
train lanes on `Road` items whose look lists `traffic_lane.rail.train.cargo` / `.passenger` (21404 and 1547
lane edges in the ATS graph); prefabs carry only tram curves (`rail_tram`, 50). `ots probe rails X Z R`
prints the train lanes near a spot; the lane layout is the navigation graph's (checked: the same lanes, ends
and lengths as `wts-nav rails --near X,Z --r R`). At b37 the rails run from -98355,9934 west to -99176,9754
and east of the yard.

Step 2, standing depot trains (`wts-world/src/content/train.rs`, called at the end of `content::collect`):
- Rules used (behavior spec `train-spawning.md`, game data under `def/vehicle`): locomotive = a `traffic_vehicle`
  of `traffic_storage_train` with tag `cargo` (EMD SD40 or Atlantic Lines); cars = `traffic_trailer` units of
  `traffic_storage_trailer_train` tagged `depot` (5 to 8) or `depot_short` (2 to 3), each only where its
  `traffic_spawn_condition` of `type: area` holds (a list that starts `!` means none of the rest; else any of
  them); `slave_trailer` follows its car. `s_train_dp`: frequency 0.02, one consist per company area.
  In an area with none of the tags `plane`, `wind_turbine`, `underground` only `train_car.cargo.box.depot`
  qualifies, so a depot consist is a locomotive and 5 to 8 box cars.
- A consist stands head first on a rail lane, units end to end behind it along the track (lanes that lead in
  are chained within 2.25 m); each unit's front sits where the previous unit's rear ends plus 0.5 m
  (the gap is a guess, not read from data). Not moving: stock's stop-forever rule (`train_stop_f`) is the
  standing state, no train drives yet.
- Where: natural spawns only in Traffic Area items whose rule carries the `company` tag (the roll is a hash
  of the area, see the known difference above). `WTS_FORCE_TRAIN=<x>,<z>` stands one consist on the nearest
  train lane within 30 m of that spot whatever the area and the roll say; `WTS_TRAIN_DEBUG=1` prints the
  lane, head and units; `WTS_NO_TRAINS=1` turns it off. Sector caches do not key on these variables: use
  a private sector cache when forcing.
- Seen at b37 (`A:/dev/wts-parity/worldcontent/train/`): a forced consist at -98900,9786 (Atlantic Lines
  locomotive and eight red box cars, 150 m) stands on the west rails where stock's picture shows a longer
  mixed line of dark flat cars and red cars (about twice as long); positions of the line along the rails differ.
- Missing rules (asked of RE): see the list in the landing note: what defines a company area where the map has
  no Traffic Area item (none near b37; Company items sit at -98108,9829 and -99083,9749), the length and mix
  of the train stock shows there, `crossing_distance_min`, and how many train lanes one area holds.

Step 3, cargo consists and real coupler pitch (answers in `train-spawning.md`, "Answers 2026-12-07"):
- `WTS_FORCE_TRAIN=x,z` now stands a **cargo** consist (one of the locomotive's `trailer_chains[]`, uniform;
  per group one car design that passes its area conditions, a count in the group's range of that design;
  `train_cargo` is the 21-unit pool of `traffic_storage_trailer_train_cargo`, autoracks excluded from the pool
  and named only in chains). `WTS_FORCE_TRAIN=x,z,depot` stands the `s_train_dp` consist as before (one design
  repeated).
- Pitch: units couple hook to hook, read from the model's `hook_f` / `s_hook` locators and the locomotive's
  `hook_t_0` (no extra gap by the data); a model without them falls back to its body ends plus 0.5 m.
- Seen (`A:/dev/wts-parity/worldcontent/train/top.jpg`, camera above the yard looking at it): an EMD or Atlantic
  Lines locomotive with boxcars, autoracks and containers coupled end to end along the rail lane, wheels on the
  rail. Stills at the b37 pose cannot be paired yet: our b37 chase picture has the train behind the fence line
  and the camera pitch differs from stock's, so the position along the rails is not matched to stock's line.
- Natural spawns still only fire for company Traffic Areas (depot rule). The cargo rules `s_train_crg` and
  `s_train_p` (half the attempts each on a `rail.train` lane, count limit per vehicle type world-wide, timer
  with two unknown constants) belong to moving trains and are not built.

### Trains: natural cargo spawn (step 4)
Without `WTS_FORCE_TRAIN`, each sector holding at least 300 m of cargo rail rolls once (hash of its first rail lane) for a standing `s_train_crg` consist. Chance = L/(L+T)/3 with T = P/0.015 s (spec frequency), L = 42.5 s lifetime near the player, 3 = rail sectors in view. `T = lerp(0.5, 1.5, u)/0.015` (P_lo, P_hi measured live: `runtime-measured.md`; u rolled per sector). About 13% of sectors show a train, so a given pose (b37 included) often has none: stock rolls per load and the train drives, a static snapshot cannot match that. `WTS_TRAIN_SEED=<n>` re-rolls (sector cache is not keyed on it: bump or clear the cache). Real fix: the moving-train spawner (task 3).

### Mover hookups (people on model locators)
`mover_hookup.<suffix>` units place one standing or sitting person at the locator: group `<suffix>` (the same group table the standing Mover items use), body and variant drawn from the group's tags (`world-content-2.md` 2). The world is dressed for 1 pm, so `active_during_night: false` ones stand. Missing: groups with no matching body (`electrician`, `m_angry01`), walking Movers.

### Signal lamps in parity stills
`ots parity` lights the lenses of the signals within 700 m (`crates/wts-app/src/parity_signals.rs`). A light is created at the first still that has it in range and ticks from there (`wts_traffic::signals::ticking_time`: 0.1 s taken at creation, no update for 137 frames on a cold load, then 0.1 s every 6 frames; phase `(ticking + cycle) mod total`, spec `world-content-2.md` 3, 6 and 11). The delays between teleport and still (`STILL_AFTER_TELEPORT_S` 20 s, `STILL_INTERVAL_S` 20 s) are marked placeholders: the live values are not measured. Heads whose model file is `*_no_lamp` are never lit. `WTS_NO_SIGNALS=1` leaves them out. `ots play --traffic` keeps its own clock per light (`SignalSet::lamp`, created when the set that has it is read).

Step 4, moving trains and level crossings (`wts-traffic/src/trains.rs` sim, `wts-app/src/trains.rs` drawing; `ots play --trains`):
- Off by default. `--trains` runs one live train per consist kind on the graph's rail lanes (prefab curves continue them through crossings), spawn 600 m ahead or 200 m behind, taken out beyond 800 m ahead or 250 m behind, speed from the locomotive def. `--train-at X,Z` forces one and, with `--shots`, writes five pictures at the first crossing.
- Crossings: gates follow profile intervals 50, 550, 350, 20 m: orange lights when a front is within 550 m, red and arms down (7.5 s clip) within 350 m, arms up once the rear is 20 m past and 4 s have gone, green at 50 m. Arms are the skinned gate model baked at 14 frames per clip; static gate models are left out of the sectors while `--trains` is on.
- Fixed 2026-12-08: `semaphore_pmd` now drops the `model: N` count line (builder version 89), so crossing gates draw from the right slot in the default build.
- Waiting on RE (named constants in trains.rs): the two spawn-timer constants, the stop-at-area rule, horn start distance. Not built: horn sound, road cars stopping at a red crossing, wheel animation. Untested: `train_only` trajectories and the 60 stop spots (none in range of the test spot).
- Seen: forced train at Barstow, crossing -94655.8,13648.2 (`A:/dev/wts-parity/trains/` or the run's shots folder): gates up, down, train across, rising, up again.
