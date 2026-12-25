# Slice defect list: Barstow jobs 9 and 11

The live list of what a driver sees along the two jobs of `docs/slice.md`, ours against stock
ATS at the same pose. Each row has a status and the main commit it was last checked at.

Last full read: 2026-12-06, main at `8239a76`, 54 chase pairs and 10 cab pairs, release build,
shared cook. All 54 poses now have a full-size stock picture and a score.

## What the first two reads got wrong

Every census picture before `7992cf9` came from one `ots parity` process drawing many poses.
In such a process every pose after the first drew second-layer textures from the wrong GPU
slot (`set_scene` and `add_chunk` remapped only the base texture; found and fixed by the mesh
worker). Rows that were only this fault, and are gone on the fixed build:

- the yellow blocks and cracked white bands on road pieces (old row 1, most of its 32 poses);
- the pale ragged shoulder (old row 4, 27 poses, now 2);
- the pale ice-blue boxes on verges (old row 11);
- the green strips along the road edge at most poses (old row 5, 19 poses, now 2).

The causes written for those rows (the `FX_WEIGHT` weight, the missing `decal.over` case)
were wrong for the pictures; they were read off the wrong textures.

## How it is made

- Routes: `ots jobs --city barstow --seed 1`. Job 9 is Bitumen to American Lines, 1.99 km.
  Job 11 is Bitumen to Coastline Mining, 6.59 km. The first 600 m are the same road.
- Poses: `ots probe route X1 Z1 X2 Z2 150 PREFIX` prints one pose every 150 m: `a00` to `a13`
  for job 9, `b04` to `b43` for job 11. `a00` is the pick-up yard, `a13` and `b43` the
  delivery yards.
- Chase pairs: `ots parity` takes the stock picture through `rw-run` (1:00 pm, weather 0,
  traffic off), then ours at the pose the game reports.
- Cab pairs at ten poses: `ots parity --also cam1` saves the stock seat view as
  `<id>.also1.game.png`. Ours is `ots play --stand POSE --cam seat --preview-truck --still`,
  one process per pose.
  The stock seat view carries the game's HUD: leave the box right 0.62 to 1.0, down 0.1 to 0.65 of the
  still out of any reading or score (blank it in both pictures). Always pass `--preview-truck`: without it
  ours is the dealer's truck, not stock's.
- Truck in chase pairs (2026-12-07): `ots parity` now draws the preview truck (`parity_truck.rs`, the build
  `ots play --preview-truck` makes: no trailer, wheels at the design load) at the pose in `<id>.game.json`;
  `--no-truck` leaves it out. The truck box of the file mask is kept by default, so scores stay on the
  pixels they were on; unmask it (`bench/parity-spots.json` `mask[0]`) to score the truck.
- Reading: Sonnet subagents fill one checklist per pair; twelve pairs and three cab pairs
  were checked by the author, and the counts below use the corrected letters.

Positions are fractions of our frame (x from the left, y from the top).

### Rerun after a fix lands

1. Build main, then `ots parity --spots A:/dev/wts-parity/slice/spots.json --out A:/dev/wts-parity/slice --ours-only`
   in the GPU queue: all 54 poses in about 3 minutes, scores in `scores.tsv`.
2. dE at `8239a76`, mean of 54: 14.2. The twelve poses scored since the first read (`a00`,
   `a01`, `a05`, `a11`, `a13`, `b04`, `b12`, `b20`, `b27`, `b32`, `b33`, `b43`): 22.9, 20.5,
   17.9, 17.9, 17.3, 12.4, 12.3, 13.4, 12.5, 10.5, 14.9, 11.4, mean 15.3. At `3abe5f0` they
   were 22.9, 24.2, 19.4, 19.4, 18.2, 12.4, 11.5, 20.5, 11.4, 13.4, 15.1, 13.0, mean 16.8.
   `b12` (+0.8) and `b27` (+1.1) score worse; the cause is not separated (plants, exposure and
   curve changes landed together).
3. `b39` (21.6, ours 16.8 L lighter) is a dimmed stock frame; do not read its score.

## Where the pictures are

All under `A:/dev/wts-parity/slice/`:

- `now/<id>.jpg`: stock left, ours at `8239a76` right, 1280 px wide
- `<id>.side.png`, `<id>.game.png`, `<id>.ours.png`: full size
- `preview/<id>.cab.jpg`: cab pairs, stock left, ours right
- `prev/`: ours at `3abe5f0`, for before and after
- `spots.json`: the poses; `scores.tsv`: the scores

## Ranked list at `8239a76`

One row is one cause. "Poses" is how many of the 54 pairs show it. Largest first, the road
surface ahead of the rest because the truck drives on it.

| # | Letter | Defect | Poses | Frame | Cause | File to change | Status |
|---|---|---|---|---|---|---|---|
| 1 | B | Road pieces at crossings and joints: yellow blocks, cracked white bands, tire-tread bands, "STOP" letters, a hard-edged dark rectangle across the lane | 32 (10 of 14 in town, `b04` to `b06`, `b11`, `b16` to `b21`, `b29`, `b30`, `b32` to `b39`, `b41` to `b43`) | 5 to 25%, on the lane | Road pieces of template prefabs and template roads with `asphalt_granulated_drk.tobj` or `_lgt`, effect `eut2.dif.spec.weight.weight.dif.spec.weight.tsnmapcalc`. The over layer reads another band of the same strip texture through UV set 1 and is mixed in at twice the vertex alpha; stock shows none of it at alpha 0.2 to 0.5 (test by worker `ots-meshattrs2`, `docs/parity-defects.md` row 15, second look). Picked here at vertex alpha 1.00 (`a01`, yellow) and 0.23 (`a13`, letters). The dark rectangles are `/material/special/decal_ground_01.tobj` and `/asset/decal/dirt_decal_04_big.tobj` with effect `eut2.dif.spec.decal.over`, drawn at full strength | `crates/wts-render/shaders/draw.frag` lines 99 to 100 (the `FX_WEIGHT` weight); `crates/wts-render/src/scene.rs:53` (`effect_kind` has no case for `decal.over`) | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 2 | D | Sky a flat, more saturated blue where stock is paler with thin cloud wisps (was: white with cloud) | 41 (`a07`, `b04` to `b43`) | 10 to 15% | Was: one fixed entry of the climate arrays, `VARIANT = 5`, a cloudy sky. `def/climate.sii` gives the climate `clear_skyboxes_count: 3`: entries 0 to 2 are the clear skies, and the stock pictures ran weather 0. Now the count is read and entry 0 is used; of the three it scores closest (mean dE of the 12 scored poses: entry 5 17.5, entry 0 16.8, entry 1 17.3, entry 2 17.0) and its sky patch is nearest stock (`b27`: stock 189 212 255, ours 168 209 255, before 238 248 254). Left: the cloud mask (`skycloud_mask_texture`, `/asset/skybox/shared/m_cl_sky.tobj`) is not drawn, and which of the three clear entries stock picks at a given moment is not known | `crates/wts-render/src/daylight.rs` (`clear_variant`); cloud mask: `crates/wts-render/src/lib.rs` sky pass | Better at this landing: white sky gone at all 12 scored poses; wisps and paleness open |
| 3 | C | Small plants: bare sand where stock has dense dry shrubs; some bushes larger than stock | 31 (`a04`, `b06` to `b08`, `b10`, `b12` to `b20`, `b23` to `b28`, `b30` to `b40`) | 5 to 10%, low contrast | Census row 8. Tufts are the detail sprites, whose density is fitted. The large clumps at `a04` are sprites too: the pick hits only the ground material `sand_stones_shrubs_semidry_01` | `crates/wts-world/src/detail.rs`, `crates/wts-cook/src/billboard.rs` | Better at `add79df` plus branch `claude/ots-plants3` (2026-12-06, 54 poses re-rendered, pairs in `A:/dev/wts-parity/plants3/s3/pair/`). Fixed: bushes on the asphalt at `a04` and on the shoulder at `b27` (band plants now count from the road look's real edge, 8.0 m there, not a fixed 4.5 m); tufts on the paved shoulder at `b20` (tufts count from the road edge and from the prefab ground line); bare cells of mixed ground. Still wrong: `a04` bush at 0.85, 0.40 about twice stock size; `b06`, `b08`, `b10` left verge 0.00 to 0.30, 0.25 to 0.40 nearly bare where stock has green shrubs; `b25` to `b28` right verge 0.75 to 0.95, 0.20 to 0.50 misses the row of tall gray shrubs beside the shoulder; `b24` misses the bush at 0.90, 0.47; `b31` left 0.00 to 0.35, 0.60 to 0.90 gravel where stock has a shrub mass; `b32`, `b34` bushes at 0.70 to 0.95, 0.20 to 0.60 larger and greener than stock's low gray ones; `b39`, `b40` left verge fewer and paler than stock's gray shrubs; everywhere the tufts read paler and less yellow than stock (whole frame is brighter) and stones (`|distance|model` entries) are not grown |
| 4 | H | Pale ragged shoulder and gray patches at the lane edge | 27 (`b04` to `b08`, `b10` to `b29`, `b31`, `b40`) | 3% | Census row 3: road edge layer `asphalt_us.tobj` with effect `eut2.dif.spec.weight.a.decal.over`, which `effect_kind` has no case for (picked twice at `b12`) | `crates/wts-render/src/scene.rs:53` | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 5 | G | Bright green strips along the road edge, green polygons on the sand | 19 (`a03`, `b04` to `b06`, `b20`, `b21`, `b29`, `b30`, `b32` to `b39`, `b41` to `b43`) | 2 to 12% | Two surfaces. `b20`, `a03`: detail sprites with `grass_dry_1.tobj` and a near-white tint (0.98, 1.0, 0.87) in a dense row at the road edge. `b36`, `b42`: the ground itself (`wy_sagebrushes_dry_sparse.tobj`, `ca_sand.tobj`) drawn green; why is **not traced** | `crates/wts-world/src/detail.rs`; ground: `crates/wts-world/src/terrain.rs` | Not seen at `add79df` plus branch `claude/ots-ground3`: all 19 poses read again, no green strip or polygon in any (`A:/dev/wts-parity/ground3/base/s1.jpg` to `s3.jpg`). No change of this branch did it; the tuft change `52e998c` landed between. `b36` has a wide flat pale band where stock has sand with brush (row 4's surface) |
| 6 | J | Sky-blue flat panels on lawns, lots, curbs and shoulders | 11 (`a00`, `a01`, `a04` to `a07`, `a10`, `a11`, `b04`, `b05`, `b11`) | 1 to 12% | Two causes. `a10`: a generated mesh with `/umatlib/special/none_umat.mat` (effect `eut2.none`) is drawn; it should be skipped. `b05`: a hole, 0 surfaces (census row 4) | `crates/wts-world/src/build.rs` (drop `eut2.none` pieces); holes: `terrain.rs`, `sidewalk.rs` | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 7 | I | Signs, poles and domes in the wrong look: company sign a gray board, purple poles, green domes | 10 (`a02`, `b06`, `b32` to `b37`, `b39`, `b40`) | 2 to 6% | Sign at `b36`: `coastline_mining.tobj` with effect `eut2.building.lvcol.day`. Domes: `factory_props_ibe.tobj`, effect `eut2.dif.spec.tsnmap.a`. Poles: `eut2.dif.spec.mult.dif.iamod.dif.add.env.tsnmap` on a plant model 245 m away. `effect_kind` sends the first two to the plain base-texture case. The fault inside each effect is **not traced** | `crates/wts-render/src/scene.rs:53`, `shaders/draw.frag` | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 8 | L | Rumble strips missing on the shoulders | 7 (`b22` to `b28`) | 4% | Road look `us_tmpl12` names them as an added part: `add_parts_right[]: rmbl` in `def/world/road_look.template.sii`. The template model `/road_template/us/us_2_freeway_one_way.pmd` has the parts `rmbl` and `rmb`. No code reads `add_parts_right`, `add_parts_left` or `overlay_schemes` | `crates/wts-world/src/build.rs` (`bend_template`, the `shown` filter near line 531) and the road look reader in `crates/wts-formats/src/defs.rs` | Closed at `a4acc8d`, corrected on branch `claude/ots-ground3`: the look's `add_parts_right[]` is a menu, the road item's `right_additional_parts` and `left_additional_parts` say which are on. `b22`, `b24`, `b27` keep both strips; the ladders that `a4acc8d` put on `b32`, `b33`, `b38`, `b39`, `b41` are gone, as in stock `b39` |
| 9 | M | Black rectangles in the sky, flat black blocks behind walls | 4 (`a10`, `a11`, `b08`, `b13`) and `b07` | 2 to 6% | `a10`: leaf cards of a cottonwood 240 m away (`cottonwood_difopa.tobj`, effect `eut2.leaves.tsnmapcalc.shadow`) drawn black. Same pattern as the black rocks of trace row 12: right near, black far | `crates/wts-render/src/lib.rs`, shaders | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 10 | N | Thin seam line across the road every template length | 6 (`b23` to `b28`) | 1 to 3% | Where two copies of the road template meet. **Not traced** past the mesh (generated mesh, `asphalt_us.tobj`) | `crates/wts-world/src/build.rs` (`bend_template`) | Open at `5454ef0`; 12-06: no seam visible at `b25` on the 634b87c render (1280 px preview), other poses of the row not rechecked |
| 11 | F | Pale ice-blue boxes on the verges | 3 (`b27`, `b28`, `b30`); 7 at `bda7291` | 2 to 5% | Detail sprites with `/asset/vegetation/grass/shrubs_3.tobj`, effect `eut2.leaves`, tint 0.47, 0.60, 0.51, drawn as solid quads. Whether the texture or its alpha is lost is **not traced** | `crates/wts-world/src/detail.rs` | Better at `5454ef0` (fewer poses; no fix named for it) |
| 12 | K | Railcars and yard vehicles missing | 1 (`b40`); 10 at `bda7291` | 2% | Parked cars now stand in town (`4344ec7`, hookup and parked vehicles). Railcars behind the fence at the Coastline Mining approach are still missing; not picked | `crates/wts-world/src/items.rs` | Better at `5454ef0` |
| 13 | A | Hill texture over the sky or the whole view, scene dark | 0; 10 at `bda7291` | was 100% | A far model item drawn at the wrong node | fixed by `a63fe28` (far models stand at node i+1) | Fixed at `5454ef0`: `b22` to `b31` show road, light and sky |
| 14 | E | Town asphalt darker and patchier overall | 1 (`b43`); 6 at `bda7291` | 30% at `b43` | The patches are the decals of row 1 (`dirt_decal_04_big.tobj` picked at `a05`, `decal_ground_01.tobj` at `a09`). Counted there | as row 1 | Merged into row 1 |
| # | Defect | Poses | Where | Cause | File to change | Status |
|---|---|---|---|---|---|---|
| 1 | Sky a flat saturated blue where stock is paler with haze at the horizon and thin cloud | 40 (`b04`, `b08` to `b43`) | top 10 to 15% | The clear entry of the climate is in use since `3abe5f0`. The cloud mask (`skycloud_mask_texture`, `/asset/skybox/shared/m_cl_sky.tobj`) is not drawn, and the horizon haze is weaker | sky pass in `crates/wts-render/src/lib.rs` | Better (was white with cloud); open |
| 2 | Small plants: bare sand or sparse tufts where stock has dense dry shrubs (`b12`, `b20`, `b22`, `b24`, `b25`, `b35`, `b36`); bushes larger and greener than stock (`a02`, `a04`, `b27`, `b32` to `b34`, `b38`); one bush on the shoulder or lane edge (`a08` 0.35, 0.40; `b27` 0.65, 0.90) | 18 | verges, 5 to 15% | Detail sprites and band plants; density is fitted. The plants step `0266fff` changed only bands a quad paints off | `crates/wts-world/src/detail.rs`, band plants | Open at `8239a76`; no pose here changed with `0266fff`. The plants worker's `ecbb36b` landed after this read and reports the bushes on the asphalt at `a04` and on the shoulder at `b27` and the tufts on the paved shoulder at `b20` fixed (band plants count from the road look's real edge); its own list of what is left: `b06`, `b08`, `b10` left verge nearly bare, `b25` to `b28` right verge misses the tall gray shrubs, `b32`, `b34` bushes larger and greener than stock. Not re-read here. 12-06 plants4 (builder 46): detail models with welded corners (5 or 6 vertices: `az_shrub_dead1`, `id_shrub9`, `id_shrub9b_reddish`, `id_grass_shrub7`) were skipped and now draw as triangle sprites; the dry_group2 debris and the stones stay skipped. At `b22` the near verge has no band plants in ours (the road items there carry none; the terrain items start 35 m out) where stock shows 3 gray round shrubs and a green one within 25 m of the rail: not traced to a source. `model_scale_tweak_coef` and `density_tweak_coef` are 1 in the stock file, so they explain nothing. Probes added: `WTS_DUMP_DEFS=1` (detail defs and model sprites), the `veg item` lines of `WTS_PROBE_VEG`. Pictures `A:/dev/wts-parity/plants4/s2` |
| 3 | Dark ribbed bands on the lane where stock has plain asphalt (`a00` 0.40, 0.50; `a01` 0.25, 0.85; `a13` 0.33, 0.85; `b04`, `b05`, `b07`, `b42`, `b43` 0.30, 0.70), and black hashes over the double yellow center line (`b32` 0.45, 0.80; `b40` 0.35, 0.60) with a ribbed band on the right shoulder where stock has none (`b40`) | 10 | on the lane, 2 to 8% | What is left of old row 1 after the texture-slot fix. Traced 12-06: road submeshes 1, 2, 4 of meshes 615, 1201, 469, 640, 1037 carry `decal_ground_01.tobj` (decal.over, `/automat/af/af015b13e607500c.mat`) and `road_lines.tobj`. The look is `road.us_tmpl19` (template `us_1-1_country_1`), whose `add_parts_right[]` lists `rmb_c` and `rmb`. At 5454ef0 (before 7826cbb and a4acc8d) `b40` showed a plain double yellow with no hashes, so the add-parts drawing made the hashes and the shoulder band. Still unknown: the rule that decides which parts a stock look shows (freeway looks show the strip, country looks do not). First test: skip `rmb`/`rmb_c` for `us_tmpl19`, rerun `b40`, `b32` | `crates/wts-world/src/build.rs` (reads `add_parts_right/left`, about line 1298; owner: the worker of a4acc8d) | Open |
| 4 | Parked cars behind the fence missing (railcars are not missing: the maroon "railcar" is a building we draw) | `b40` (7 stock cars, 1 ours); the other poses of the old list (`b32` to `b37`, `b39`, `b43`) were not recounted | 0.05 to 0.40, 0.20 | World content worker 2026-12-07: no railcar is missing; the parked-car gap comes from locator hookups getting no zone (fixed: zones from Traffic Area items, `7b9a10d`; b40 lot fills) | `crates/wts-world/src/content.rs` | Cars fixed. Railcars: standing depot consists since `4e35144` (`WTS_FORCE_TRAIN`); stock line at b37 longer and mixed, rules asked of RE |
| 5 | Sky-blue flat panels: on the lawn (`a01` 0.90, 0.58), on the road where stock has a sand patch (`b04`, `b05` 0.20, 0.60, `b11` 0.70, 0.47), thin blue curb outlines (`a11`, `a12` 0.90, 0.60 to 0.95) | 6 | 1 to 4% | `a10` earlier: a generated mesh with `/umatlib/special/none_umat.mat` (effect `eut2.none`) is drawn. Traced 12-06: `a01` has holes with 0 pickable surfaces in the ground near (-95776, 13252), so the blue is the sky showing through a missing ground piece. The road patches: `ots pick` through the blue at `b05` (about 390,660 px) and `b11` (about 1410,504 px) finds 0 surfaces, while pixels a few hundred px away on the road hit road meshes 1098/1099 (`asphalt_granulated_drk.tobj`), so the blue is a missing ground piece exactly where stock draws a sand patch (same cause as `a01`: no ground under it). `b04` at 384,648 hits road mesh 1099 submeshes 2 to 4 (`decal_ground_01.tobj` decal.over over asphalt), so `b04` is the road decal, not a hole | `crates/wts-world/src/terrain.rs` (ground hole), `crates/wts-world/src/build.rs` (`eut2.none` pieces) | Open; `a00`, `a04` to `a07`, `a10` are clear now |
| 6 | Black shapes: a row of black blobs on the horizon (`b25`, `b27` 0.50, 0.10; `b30` 0.80, 0.10), black boxes in the sky (`b11` 0.85, 0.03), a black blob in the yard (`b43` 0.30, 0.10) | 5 | 1 to 3% | Far leaf cards and far models drawn black, as in the old row 9 (`cottonwood_difopa.tobj`, effect `eut2.leaves.tsnmapcalc.shadow`). Rejudged on 634b87c (after cecb43a): the row of black blobs on the horizon is still there at `b25`/`b27`; traced 12-06 with `ots pick` at b25 (1200..1600, 158): far bush models, meshes 251 to 254 and 257 submesh 0, textures `bushes_far.tobj` + `bushes_far_mask.tobj`, effects `eut2.leaves.rfx` and `eut2.leaves.shadow.rfx`, vertex colour (0.47, 0, 0) with alpha 0 or 0.5. The red-only vertex colour on a far-leaf effect is the likely cause of black (untested) | `crates/wts-render/src/lib.rs`, shaders | Mostly fixed: rejudged 12-07 on 6b8f821, b25 horizon bushes draw dark green-gray, no longer black or navy (stock is a lighter green; cause of the remaining tone gap not traced) |
| 7 | Company sign a blank gray board | 4 (`b35` to `b38`) | 0.92, 0.15 to 0.40 | Traced 2026-12-06 with `ots pick` and a render with the grime layer hidden: the board's own material (`coastline_mining.tobj`, `eut2.building.lvcol.day`) was fine. The wash came from a second skin on the sign model, `eut2.unlit.vcol.tex.awhite.decal.mult` (`decal_building_01.tobj`, vertex alpha 0.49), which we alpha-blended over the logo instead of multiplying. Interim fix: `Mat::class` hides that effect. The real fix is a multiply blend state (see `docs/signs.md` item 1 of the route defects) | `crates/wts-formats/src/material.rs`; renderer for the blend | Fixed at `b35` to `b38` (logo reads "CORSTLINE MINING" at preview size, as stock). The same sign's back plate at `b36` 0.87 to 1.00, 0.08 to 0.45 is this sign; stock hides that corner under its mirror inset. The grime dirt on this and other `awhite.decal.mult` boards is not drawn |
| 7b | Realtor totem at `a10` 0.90 to 1.00, 0.25 to 0.90, absent in stock | 1 (`a10`) | 0.90, 0.25 to 0.90 | Model item `/model/building/shop/wa_shop7_totem.pmd` at -96328.05, 21.93, 12059.77, look `default`, variant `shwcs1_v1` (variant 0 of 4, shows parts `v0`, `v1a`), item flags 0. Material 0 is `wa_ad_muster.tobj` (the "sample ad" board). Variant choice is right (checked in the model's visibility table). **Why stock does not draw it is not traced**; the map data gives no flag that hides it | `crates/wts-world/src/build.rs` (Model items) | Open |
| 8 | Dark pit in the ground beside the road | 5 (`b33`, `b34`, `b36` to `b38`) | 0.85, 0.30 | Traced 12-06: terrain mesh 969 submesh 2 (`wy_sagebrushes_dry_sparse_height.mat`) has black side walls, probable cause: a terrain cell edge drawn without a matching neighbor (not tested) | `crates/wts-world/src/terrain.rs` | Re-read 2026-12-07 at `8a12f6e` on `b33` (truck -98694.6, 10202.7): the dark thing is at -98676, 10185 (mesh numbers moved; at that spot the terrain strips are `or_gravel_grey2_mid_height` and `wy_layered_lake_bank_height`, bank heights 24.22 to 25.12 beside a 25.12 to 26.17 shoulder, and the prop `/model/distribution/liquid/sewer1.pmd` at -98676.4, 24.1, 10185.5 sits at the start of that channel). Our picture shows the concrete block with a green top and dark side walls, and a dark notch where the channel starts; stock shows a pale grey slab and a smooth channel. Not a cell edge hole: the walls are about 1 m steep faces whose face normal is near horizontal, so they shade black. Not fixed: whether stock shades terrain with the face normal, a smoothed normal or the up vector is a rule question (RE). Pictures: `A:/dev/world-truck-sim/run/done/claude-ots-roll2-pics` Fixed 2026-12-07 for road and terrain-item strips (spec terrain-edges 2: smoothed per-vertex normals, edge columns one-sided, first column averaged with the road edge normal, stored `normals` last): `b33` step beside `sewer1` is pale like stock, dL +13.2 to +12.8; a few small dark notches remain at the far right of the picture (prefab corner and outline ground in `sidewalk.rs` still use face normals). 2026-12-07 trace of the far-right notches: they are sun shadows of ditch walls on the ditch floor (jagged cascade edges in the top-down shot at -98640, 10140), not geometry or normals (stored normals there have y over 0.7); the stock still has the mirror picture over that part, so nothing to compare. Question to RE in terrain-edges.md section 4 (do terrain faces cast shadows). Prefab ground normals: section 3. |
| 9 | Green polygons on the yard ground | 2 (`b43` 0.30 and 0.50, 0.30; `b33` ditch edge 0.70, 0.40) | 1 to 3% | The ground itself drawn green (`wy_sagebrushes_dry_sparse.tobj`, `ca_sand.tobj` picked earlier); **not traced** | `crates/wts-world/src/terrain.rs` | b43 wedges fixed 2026-12-07 (branch claude/ots-tertrans): they were the kerb corner models `shoulder_xrail_*` (sidewalk.rs), not road templates (those already swap); corners now take the prefab's listed ground when no node is painted. Still placeholder: `el_distrib_small_variant.pmd` mat 17 and `tx_warehouse_drive_through_shop.pmd` (plain models, no terrain); `vis_tran` road-to-road blends not built; `b33` untouched |
| 10 | Pale ragged patch at the lane edge | 2 (`b05` 0.50, 0.40; `b40` 0.10, 0.90) | 1% | Traced 12-06: `b05` pixel 960,432 hits model mesh 517 submesh 5 (`asphalt_granulated_drk.tobj`, effect `eut2.dif.spec.weight.tsnmapcalc.rfx`, vertex colour 0.5) at (-95946.1, 29.5, 12846.7); the decal.over class is the cause below | `crates/wts-render/src/lib.rs` (class) | Nearly gone. Renderer note 12-06: the cause found at `cd839cc` is the class of `eut2.dif.spec.weight.a.decal.over` (cut-out, so the soft edge draws at full strength). Classed blended, the sky shows through the strip along both road edges (no ground under it), so that change waited for the ground. Ground done (branch `claude/ots-ground4`, builder 48): the road's side ground now starts at the template's own surface (`template_solid_reach`, decal pieces left out), not at the outer edge of its `decal.over` strips, which hang 0.5 to 0.6 m past it. Tested with `a.decal.over` forced to the blended class (local change, not landed): `b12` has no sky strip along either edge. The renderer owner can now class `eut2.*.a.decal.over` as blended |
| 11 | Orange netting on the left curb | 1 (`a13` 0.05, 0.50) | 2% | Traced 12-06: generated mesh 2401 submesh 13 at (-96325.3, 20.7, 11923.9), texture `ut_fence_construction.tobj`, effect `eut2.dif.spec.shadow.a`. Probable cause: the fence texture alpha is not applied for this effect, so the orange base shows (not tested) | `crates/wts-render/src/lib.rs` (alpha test for `.a` effects) | Not reproduced: rejudged 12-07 on 6b8f821, no orange netting at a13 left curb |
| 12 | Thin seam line across the road | 1 seen (`b27` 0.50, 0.62) | 1% | Where two copies of the road template meet | `crates/wts-world/src/build.rs` (`bend_template`) | Open |
| 13 | Chain-link fence along the yard: stock reads darker and denser (mesh pattern dark against the sand), ours lighter and thin. Seen with the corrected stock camera (hm-1207) | 1 (`b37`, 0.00 to 0.55, 0.28 to 0.45) | 3% | Not traced (fence texture alpha or shading) | not yet found (census owner) | Open |
| 14 | Long freight consist on the far rail line behind the fence (stock, about 65% of image width at `b37`) missing; ours is a short consist inside the yard | 1 (`b37`, 0.20 to 0.85, 0.30) | 1% | Most likely a moving traffic train caught in the still: waits for the moving-train spawner (`crates/wts-world/src/content/train.rs` places standing ones only) | `crates/wts-world/src/content/train.rs`, `crates/wts-traffic` | Open |
| 15 | Foreground sagebrush: stock denser and fuller along the fence side (same as plants row 2, seen again at `b37` with the corrected camera) | 1 (`b37`) | 5% | Row 2 of this table | vegetation (census owner) | Open |
| 16 | Cars standing in lots and on side streets missing (stock: dark parked cars in the lot at `a05` 0.90, 0.60; `a10`, `a11` 0.80 to 0.95, 0.50 in the strip lot and at the curb; `b04` far lots; `a01` 0.10, 0.45 at the left curb). Ours: none in these lots, even though locator hookups fill the `b40` lot | 6 (`a01`, `a05`, `a10`, `a11`, `b04`; surveyed `a00` to `b05` with hm-1207) | 1 to 2% | Not traced. Lot cars are likely the traffic parking rule, not the hookup rule (`hookup-conditions.md` covers hookups only). RE question: which rule puts cars in town lots (area flag, density, vehicle pick) | `crates/wts-world/src/content.rs` | Zone from Traffic Areas only (flags rule dropped, `world-content-2.md` 1.3): a05 now 50% neutral, cars in the lots and at the curb; slots are random draws as in stock, so single lots still differ (`a10`, `a11` strip lot empty in ours at this draw) |
| 17 | People missing: three pedestrians at the fence behind the gravel at `b05` (stock 0.83, 0.62) | 1 (`b05`) | under 1% | Not traced. Pedestrian rule not in `A:/dev/wts-re/specs`. RE question: how are walkers spawned and placed | none yet | Mover hookups (`mover_hookup.<suffix>`, locator people) now stand since this landing (`world-content-2.md` 2): about 30 per sector in town, body and variant drawn from the group tags; `a05` shows a person at the red building door like stock. Left out: `electrician`, `m_angry01` (no body in the group files), walking Movers (speed above 0) |
| 18 | Moving cars far down the road in stock (`a10`, `a11`, `b04` 0.40 to 0.55, 0.15) | 3 | under 1% | Traffic caught in the still; ours has none in `parity` stills (`ots play --traffic` spawns them) | `crates/wts-traffic`, `crates/wts-app/src/traffic.rs` | Open (same cause as row 14) |
| 19 | Traffic-signal heads dark (stock lit red at `a05` to `a11`, `b04`, one lit green side) | 8 | 1 to 2% | Known: lamp state exists only in `ots play --traffic` (`docs/world-content.md` line 26). Stock still shows red on the facing signals; rule for the state at load time unknown. RE question: what state do signals start in at load | `crates/wts-app/src/parity.rs`, `crates/wts-traffic` | Lit lamps now drawn in `ots parity` (`parity_signals.rs`): state from the creation clock of `wts_traffic::signals` at placeholder delays (`STILL_AFTER_TELEPORT_S`, `STILL_INTERVAL_S`; 12-07: `SIGNAL_TIME_S` is gone). Result: `a02`, `a05`, part of `a08` match stock (red facing); `a10`, `a11` left and centre heads show green where stock shows red, so either the real delay differs or those prefabs' profiles differ (base_left: red 44 s). Needs the live teleport-to-still and still-to-still delays measured. 12-07 check against stock (`a02`, `a05`, `a08`, `a10`, `a11`): `*_no_lamp` heads (the `dbl_sh_nl` pair on the `a10` left mast arm) are dark as in stock; `a05` far heads match; `a11` stock shows the arm head at 0.35, 0.04 green and ours red, and the `a10` and `a11` far head at the pole (0.59, 0.15 and 0.54, 0.15; stock green) has no head body in ours; ours draws a red pair on the centre mast arm at `a10` where stock shows none (pop-in or missing in stock) |
| 20 | Chain-link fence at the construction yard `b05` (stock 0.55 to 0.90, 0.60 as a dark mesh over a gravel wall); ours bare gravel | 1 (`b05`) | 1% | Not traced (fence item or its texture alpha, like row 13) | not yet found | Open |

Fixed since the first read:

- Hill texture over the road, `b22` to `b31`: fixed by `a63fe28`; confirmed again here and by
  the renderer worker on `ab47d2e`.
- Rumble strips missing on the freeway shoulders, `b22` to `b28`: fixed by `7826cbb`; all
  seven poses show them.
- The "STOP" letters at `a13` were never a defect: stock paints them, the truck hides them.

## Re-read at `1d448df` (2026-12-06, all 54 poses redrawn, ours halves viewed at 640 px)

Row numbers are those of the ranked list above. Status here wins over the Status column there.

| Row | Now | Poses where it shows | Owner |
|---|---|---|---|
| 3 lane bands | Centre-line hashes at `b32`, `b40` and the shoulder band at `b40` are gone. Still there: curved dark skid bands across the lane at `b35` to `b38` (stock lane is plain), dark vertical streaks at `b42`, a dark diagonal mark at `b04` | `b35` to `b38`, `b42`, `b04` | rumble/road worker (`build.rs`, road decals) |
| 5 blue panels | Unchanged: lawn at `a01`, road patches at `b04`, `b05`, `b11`, thin blue curb outlines at `a11`, `a12` | `a01`, `a11`, `a12`, `b04`, `b05`, `b11` | ground subagent (`terrain.rs`) |
| 6 black shapes | Unchanged: black blobs along the horizon at `b25`, `b27` (far bushes, row 6 trace) | `b25`, `b27` | plants subagent |
| 7 company sign | **Fixed at `b36`, `b37`**: the sign face now shows COASTLINE MINING. `b35`, `b38` show it small; the plain gray board beside it at `b38` was not compared with stock | `b38` (board) | none open for the sign face |
| 8 dark pit | Unchanged: dark ditch interior at `b33`, `b34` | `b33`, `b34`, `b36` to `b38` | ground subagent |
| 9 green polygons | Unchanged: green patch on the yard ground at `b43` | `b43` | ground subagent |
| 11 orange netting | Unchanged at `a13` | `a13` | renderer subagent |
| 12 seam | **Still there, faint** at `b23`, `b24`, `b27`, `b28` (thin darker line across lane and shoulder; stock has none). Cause test at `b24` (660, 612 px): the ray crosses generated mesh 716 submesh 2 (`eut2.dif.spec.decal.over.rfx`) twice at the seam, so the decal is drawn twice where two template copies meet | `b23` to `b28` | `build.rs` (`bend_template`), the decal strip overlaps at the join; not fixed, test is the pick only |

Rows 1, 2, 4, 10 and the cab rows were not re-read in this pass.

### Traces added 2026-12-07 (ours halves, `ots pick` at the pixel named)

| Defect | Pose, pixel | What the ray hits | Likely cause | File |
|---|---|---|---|---|
| Row 3 curved dark skid bands | `b35` 450,600; `b36` 900,600 | model mesh 230 submesh 10, `/automat/60/60bec8969712f8b5.mat`, effect `eut2.dif.spec.decal.over.rfx`, base `/material/special/decal_ground_01.tobj`, over submesh 15 (`asphalt_granulated_lgt.tobj`, effect `...weight.weight.dif.spec.weight.tsnmapcalc.rfx`) | The skid bands are the `decal_ground_01` strip drawn at full strength. It is the same material that the seam row (mesh 716 submesh 2, `b24`) and `b04` (mesh 1099 submesh 2) hit, so rows 3, 10 and 12 probably share one cause: the decal.over class and double coverage of this decal | `crates/wts-render/src/lib.rs` (decal.over class), `build.rs` (strip placement) |
| Row 3 streaks at `b42` | 780,600 | model mesh 194 submesh 25, `/automat/3e/3e62cba26298fe07.mat`, `eut2.dif.spec.weight.tsnmapcalc.rfx`, base `asphalt_concrete.tobj`, then generated mesh 852 submesh 0 (`nm_sand_far_height.mat`). No decal on the ray | Not a decal here: the streaks come from the concrete road piece's own texture or weight layer. Not narrowed further | road piece texture, `build.rs` |
| Row 3 diagonal mark at `b04` | 600,430 | Three terrain layers in the same spot: generated mesh 2041 submesh 1, mesh 1103 submesh 2, mesh 1151 submesh 3, all `/umatlib/legacy/terrain/ca_sand_height.mat` (`eut2.dif.spec.weight.tsnmapcalc.tg0.heightmap.rfx`, `ca_sand.tobj`) | The mark sits on the sand beside the road, not on the road. Three overlapping sand terrain layers draw there; the dark diagonal is likely one layer's weight edge. Not tested | `crates/wts-world/src/terrain.rs` |
| Row 9 green patch at `b43` | 1185,270 | model meshes 103 and 95 (`dirt_decal_04_big.tobj`, decal.over), generated mesh 653 submesh 0 (`generic_chalky_soil_dry_gravel_01_01_w_tg0_height.mat`), generated mesh 1301 submesh 15, `/automat/78/78bc7e76008f874e.mat`, effect `eut2.dif.spec.weight.tsnmapcalc.tg0.rfx`, base `/material/ground/ter_trans_placeholder.tobj` | The green is most likely the `ter_trans_placeholder` terrain-transition texture drawn instead of the ground it blends into (mesh 1301 submesh 15). `b43` 960,324 also hits mesh 374 submesh 1 with `/material/road_template/ter_trans_placeholder.tobj`. The texture colour was not read, so this is a guess | `crates/wts-world/src/terrain.rs` (transition layers) |

## Brightness

All pictures are at 1:00 pm, so nothing here says whether it changes with the hour.

- Chase view, a road patch at 0.27, 0.65 (sRGB mean, ours over stock): `a01` 1.11, `a05` 0.85,
  `b12` 0.84, `b20` 0.83, `b27` 0.87, `b36` 0.89, `b43` 0.98. Ours is darker on open road and
  about equal in the yards. Whole-frame lightness: ours 0.6 L darker on the mean of 54.
- Cab view, a road patch at 0.42, 0.55: `a00` 1.06, `a01` 1.12, `a05` 1.10, `a10` 1.12,
  `a13` 1.19, `b12` 1.02, `b20` 1.11, `b27` 1.02, `b36` 0.97, `b43` 0.92. Ours is 2 to 19%
  lighter in town and equal or darker on the open road. It is not a uniform 1.3 times.

## Cab pairs at `8239a76`

Ten poses: `a00`, `a01`, `a05`, `a10`, `a13`, `b12`, `b20`, `b27`, `b36`, `b43`.

The stock pictures show a Peterbilt 389, not a W900. Preview mode starts from
`def/initial_save/preview/vehicle.sui`, which includes `peterbilt_389.sui`: chassis `long`,
cabin `exclusive`, interior `hi_std`, mirror `shape03`, paint `color2`.
`ots play --preview-truck` reads the same file and builds the same truck and parts.

With the same truck on both sides the cab, dashboard, windshield post and mirror arm line up
in all ten pairs. What still differs, the same way in all ten:

| Position | Stock | Ours | Cause | File to change | Status |
|---|---|---|---|---|---|
| 0.55, 0.65, 5% | Red hood that changes with the light: 187 10 3 at `b12`, 142 13 9 at `a13`, 185 106 108 at `a01` | The same pink at every pose: 188 126 170 | Same paint file on both sides (`color2.sii`). Ours adds a fixed pale reflection from the seat; stock reflection follows the surroundings. Traced 12-06: the hood is the cabin part `c_c` material 1 (`/automat/bf/bf42073690c18e0c.mat`, effect `eut2.truckpaint.tsnmapuv.flipflake.rfx`, base `/vehicle/truck/peterbilt_389/color_ao.tobj`, vertex colour 128); the flake and reflection terms of that effect are the suspect. Renderer 12-06: it was the reflection. From the seat the hood is seen at 8 to 9 degrees (n.v 0.15), Schlick gives 0.46, and `env_vehicle` returned the true day sky (about 6 in scene units, exposure 0.15), so the sky added 0.3 to 0.7 over the paint; stock adds 0.05 to 0.08 (b27, sky part of the hood 200 72 85 against 190 40 40 where trees are mirrored). Stock's vehicle cube reads as a low-range capture: vehicle reflections other than glass now stop at 1 per channel | truck paint material in `crates/wts-render/shaders/draw.frag` | Better: red at all four poses checked (ours 218 77 76 at `a01`, `a13`, `b12`, `b27`; crop 0.52 to 0.68, 0.65). Left: ours is the same at every pose, stock goes from 169 13 7 (`a13`) to 224 127 129 (`a01`) with what the hood mirrors (dark tree shapes, buildings); ours mirrors no scenery. Pairs: `A:/dev/wts-parity/render5/cab1/<id>.pair.jpg` |
| 0.50, 0.08, 10% | Roof lining 42 46 54 | 24 28 34, about 0.6 times | Cab interior light. Renderer 12-06: the lining faces down and is in the cab's shadow, so it gets sky ambient times A = 0.25 (down) x 0.76 (away from the sun) x 0.62 (near, seen head-on) = 0.12. Stock is 2.1 times that in linear (44 47 56 against 29 30 39 at `b12`, crop 0.40 to 0.60, 0.19 to 0.24). Changing A moves every downward face in the world; not changed | `crates/wts-render/shaders/draw.frag` (interior parts) | Open |
| 0.02, 0.55, 3% | Red mirror housing and glass at the left edge | A flat pale pane; the glass shows plain sky | Mirror `shape03.sii` is placed; its glass picture is not what stock shows. Traced 12-06: `mirror03_interior.pmd` (`/vehicle/truck/upgrade/mirror/peterbilt_389/`) glass pieces use `eut2.dif.lum.rfx` with `/material/environment/{close,far,close_s,far_s}_mirror_reflection.tobj` (diffuse 0, so the picture is the lum term), plus the exterior `mirror03.pmd` pane `eut2.dif.spec.add.env.nofresnel.rfx` on `/vehicle/truck/share/glass_ex.tobj`. We draw the sky there | `crates/wts-app/src/mirrors.rs` | Open |
| 0.12, 0.90, 4% | Dark perforated air cleaner | Bright chrome cylinder with a blue reflection | Environment reflection too strong on chrome from the seat. Traced 12-06: chrome material `/automat/8f/8fa03b635ef5d0ee.mat`, effect `eut2.dif.spec.add.env.nofresnel.tsnmapuv.rfx`, base `/vehicle/truck/peterbilt_389/chrome.tobj`, diffuse 0.214 (used on the truck parts and the mirror). The effect adds the environment map on top of the diffuse; which truck piece is the air cleaner was not picked | truck materials in `draw.frag` | Better at the hood fix (same cause, same change): a flat mid-gray cylinder, no blue. Left: stock's perforated lower part is darker than its chrome top; ours is one even gray |
| 0.52, 0.75, 2% | Dark displays | Orange display and map screen lit | Ours draws the dashboard displays lit at 1:00 pm | `crates/wts-app/src/truck_model.rs` (dashboard display parts) | Open |

## Fix order

1. Row 3: it is on the lane. Trace which template parts the bands are.
2. Row 1: the cloud mask and horizon haze, in view for three quarters of the drive. Renderer note 12-06: `skycloud_mask_texture` of every clear entry is `/asset/skybox/shared/m_cl_sky.tobj` (1024x256, sky panorama layout) and holds no cloud shapes: rgb black above with a white band at the horizon, alpha white below a quarter of the height. It can only fade something toward the horizon (the haze, likely); the thin cloud has to come from the sky texture or its shading.

Sky, renderer trace 2026-12-06 (pictures `A:/dev/wts-parity/cabexp/sky0`, `sky5`; `OTS_SKY_VARIANT=n` picks the entry):
- The daytime clear entries 0 to 2 of `def/climate/default/nice.sii` are `s_nice00..02_10_80_g.tobj`: smooth blue gradients with no cloud at all (decoded). Their `skycloud_mask_texture` is `m_cl_sky.tobj`, a horizon band only. No clear entry can show wisps.
- Entry 5 (`s_nice05_10_80_g.tobj`) is a blue sky with thin cirrus streaks and small cumulus near the horizon; entries 6 to 12 carry large cumulus, 3 and 4 are overcast.
- The stock pictures do not share one weather. `a07` (and the `a` series) shows a clear gradient sky, which entry 0 matches. The `b` series shows pale sky with thin white streaks and, in its mirror, cumulus: entry 5 matches that look (`b12`, `b27`, `b35`). With entry 5 those three score worse (b27 11.6 -> 13.9) because the streaks fall in other places than stock's and the brighter sky lowers our exposure, but they read as the same kind of sky; entry 0 is the flat saturated blue of this row.
- So this row is a capture fault more than a renderer fault: the stock `b` pictures ran a cloudy entry while ours run a clear one. Fix: recapture the `b` series with a pinned clear weather, or give each spot the sky entry of its capture. The public SCS Blender Tools sky graph (`eut2/sky/__init__.py`) mixes the base and over textures only and does not use the masks, so how the game applies `skycloud_mask_texture` stays unknown; nothing was built for it.
- Brightness follows the same split (`stops` and `dL` from the scores): entry 0 gives `a07` +0.06 stops and the `b` poses -0.10 to -0.25 (b12 -0.25, b27 -0.10, b35 -0.15); entry 5 brings the `b` poses to -0.16, +0.02, -0.08 and pushes the clear `a07` to +0.26. The open-road gap the census measured is mostly the weather entry of the capture (its own light colours and sky), not our exposure or ambient. Do not refit exposure until each spot is compared under the stock capture's entry.
3. Row 2: plants, one file family.
4. Row 4: railcars and yard vehicles along the last 1.6 km of job 11.

## Not done

- Rows marked **not traced** have a position and no cause.
- The per-pose letters come from quick subagent reads; twelve chase pairs were checked by the
  author. Counts for rows 2, 4 and 6 can be off by a few poses.
- Brightness is measured at one hour only.
- The Peterbilt 389 was stood at ten poses, not driven.
- The stock chase picture of `b39` is a dimmed frame and its score is not read.
- The route advisor (money and damage rows, rest indicator, tilted mini-map) has its own defect list by position: `docs/ui.md`, "Route advisor against stock, pass of 2026-12-06 (tilted map, money, damage, rest)".

## Plants re-read at main with `e3fd371` (2026-12-07)

Twenty poses redrawn (`a02`, `a04`, `a08`, `b06`, `b08`, `b10`, `b12`, `b20`, `b22`, `b24` to `b28`, `b32` to `b36`, `b38`), stock | before | after viewed for `b12`, `b20`, `b25`, `b27`, `b32`, `b34`, `b36`, `a04`, `b08`, `b10`.
- Row 2 (small plants): **no visible change** at any of those poses. Stock still has dense dry shrubs where ours has bare sand or sparse tufts: left verge at `b25` and `b08`, left and right verge at `b12` and `b20`, the median at `b32`. The small shrub models from `e3fd371` do not show at these positions. Open.
- Row 6 (black blobs on the horizon): **fixed at `b25` and `b27`**; the dark treeline is now green bushes. Black rectangles still sit on the horizon at `b08` (upper right) and `b10` (upper left). Open for those two.

### Row 6 black rectangles at `b08` and `b10`, traced 2026-12-07

Striped black rectangles hang in the air on the horizon (`b08` upper right near 1205,112 and 1360,112 px; `b10` upper left near 120,105 px). `ots pick` at those pixels hits generated billboard meshes: `b08` mesh 1910 submesh 2 (171 to 207 m, at about -96480, 37.7, 12633), `b10` mesh 1964 submesh 3 (234 m, at about -96809, 37.0, 12780). Both use `/automat/5c/5c850752fd72d150.mat`, effect `eut2.billboard.tsnmapcalc.shadow.asafew.rfx`, base texture `/model/props/planes/us_lamps.tobj`. These are the far lamp planes (the cooked billboards of street lamps). The texture's cut-out and stripes are not applied, so the plane draws as a dark striped rectangle. Cause not tested. Files: `crates/wts-cook/src/billboard.rs` (plane build), `crates/wts-render/src/lib.rs` and shaders (billboard effect class). Owner: renderer.

## Sky index and a10/a13 framing check (2026-12-07)

- `ots parity` takes the sky entry: `--sky N` for every spot, a `"sky"` number in a spot (wins) or at the top of the spots file. Without one the climate's clear pick stays. Pin the stock side to the same index (`g_set_weather 0 i`, `g_set_skybox N`; spec `sky-weather.md` §6). From the spec: stock's `b` poses ran entry 5, the `a` poses one of entries 0 to 2, so a spots file wants `"sky": 5` on the `b` spots and 0, 1 or 2 on the `a` spots. Not yet set in `spots.json`; the existing stock pictures were taken with the random draw.
- Parity's default camera pitch is now 21.0 (was 19.9) to match `chase_cam.rs`. The slice `spots.json` already carried the stock numbers (back 9.0, up 5.03, yaw 2.0, pitch 21.0, fov 55), so every picture in this file used them.
- a10 totem and a13 netting redrawn with those numbers (main plus this change). The frames still do not line up with stock, so the framing explanation is **not confirmed**: at `a13` the STOP sign sits about 98 px (of 960) further right in stock than in ours; at `a10` the planter bushes are larger and about 250 px (of 1920) further left in stock, so stock's camera is closer or turned. Parity's camera has no pull-in against obstacles (`chase_cam.rs` has one in the game loop), which would explain a closer stock camera. At `a10` the totem lands at the right frame edge, where stock has the mirror inset and the route panel; it may be hidden there, but ours is placed 100 px from the edge, so this is not proven. At `a13` ours shows the netting at the very left edge; stock's left edge shows plain curb at the same height. Both rows stay open until parity uses the same camera pull-in as the game.

### Parity camera field of view (2026-12-07)

`fov` in the spots file and in `Camera` is the **vertical** field of view in degrees (`fov_y`). The runtime harness measured stock's chase camera at 48.517 degrees vertical (77.400 horizontal at 16:9; `runtime-measured.md`), against the 55.0 the camera had been fitted with. `spots.json` (slice, outside the repo), `bench/parity-spots.json` and the parity default now say 48.517.

All 54 slice poses redrawn: **mean dE 13.06 at fov 55, 15.14 at fov 48.517** (worse). The other camera numbers (back 9.0, up 5.03, yaw 2.0, pitch 21.0) were fitted together with fov 55, so they need refitting at the measured fov before the score can improve. After the change: `a13` STOP sign still about 70 px (of 960) further left in ours than in stock, `a10` planter bushes still lower and larger in ours (about 50 px). Looks like yaw and pitch differ per pose, not a single fov error.
The obstacle pull-in cannot be reused offline: `chase_cam::clear_length` reads the game loop's obstacle set (`collide_view::obstacles`), which is empty (`None`) in `ots parity`, so parity would need its own obstacle loading. Not done.

## Rows 9 and 7, rechecked 2026-12-07 (build of main `5d9efd1`, `ots parity --ids` and `ots pick`)

**Row 9, green polygons (b43, b33).** Two different surfaces, neither a building file.
- `b43`, the green wedges beside the rail crossing (ours 450,255 and 990,285 at 1920x1080): `ots pick` puts the
  nearest surface on recipe meshes 372 and 374 (bent road-template pieces), submesh 1,
  `/automat/c4/c494ee4633235d33.mat`, effect `eut2.dif.spec.weight.weight.dif.spec.weight.rfx`, base and over texture both
  `/material/road_template/ter_trans_placeholder.tobj`, vertex colour 0.50 0.50 0.50 with alpha 0.00. The surface is the
  ground stand-in texture drawn as itself. Near this pixel the items are the roads `rl_tmpl1` (two pieces,
  `5390ce751f2400a7`, `5390ce7547a400ab`) and `us_0` (look `reddirtroad1`, variant `no_lanes`), plus the terrain items.
  The builder that should swap the placeholder for the verge ground is `crates/wts-world/src/build.rs`
  (`StandIn`, `bend_template`, `bend_template_recipe`, `is_stand_in`); it did not do it for these pieces. Which of the three
  roads leaves the piece unswapped is not pinned (the roads list `mats share_21`, grid `0x9`, so `inner_ground` should give a
  ground; the second `ter_trans_placeholder` on the over layer, not the base, may be what the check misses). Not tested:
  the placeholder's colour was not read (`probe cat` and `probe extract` do not open `.tobj`).
- `b43` worst-differing draw (not green, same tiles): generated ground mesh 1301 submesh 15, `/automat/78/78bc7e76008f874e.mat`,
  `eut2.dif.spec.weight.tsnmapcalc.tg0.rfx` (diff 3893, 8 tiles). Behind the wedge at ours 1215,185 sits a
  `decal.over` layer (mesh 953 submesh 13, `decalset_02_difopa`), the same effect family as rows 3, 10, 12.
- `b33`, the pale green strip on the ditch edge: generated ground meshes 641 submesh 5 and 971 submesh 2,
  `/umatlib/legacy/terrain/wyoming/wy_sagebrushes_dry_sparse_height.mat`, effect `eut2.dif.spec.weight.tg0.heightmap.rfx`,
  base `wy_sagebrushes_dry_sparse.tobj`, heightmap texture `wy_sagebrushes_green_sparse_height.tobj` (the name says
  green). Worst draw in the pose is another heightmap ground (mesh 641 submesh 2, `grassland_clay_soil_grass_semidry_01_debris_01_w_tg0_height.mat`).
  Suspect: our heightmap effect lets the heightmap texture's colour through. Not checked against the stock rule.
  Pick at the strip's other pixels hit bushes (`coyote_brush_dry`), so the strip's own pixels need a tighter pick.
- Ground built in `crates/wts-world/src/terrain.rs`.

**Row 7, Coastline sign.** Rechecked at `b36` and `b38`: the sign face reads "COASTLINE MINING" in ours and stock at 1280 px
and the grime layer (`eut2.unlit.vcol.tex.awhite.decal.mult`) is still hidden by the interim `Mat::class` rule, not yet
multiplied (spec `effect-mult-alpha.md` section 1: target = dst x mix(1, colour, alpha)). The plain gray board standing beside the sign
at `b38` (ours 830,95 of 1280) is in stock too, same place and size, so it is not a defect and not a `.mult` layer.
Verdict: the "gray board" is the sign face before the fix; what is left is the missing grime tint, which waits for the
renderer worker's `.mult` blend. Row 7 can be marked fixed except for that tint.

## Truck in the parity pictures, rescore 2026-12-07

All 54 poses, fov 48.517, preview truck drawn at the game's reported placement point (no trailer).
Mean dE: **15.19** with the file mask as it was (truck box masked, so the score is on the same pixels as the
run without a truck: 15.14); **17.15** with the truck box unmasked. Looking at b43: ours is the right truck (red
Peterbilt 389 cab) but stands about 3 m farther from the camera than stock's: the stock cab back is 170 px wide
at 1280 px (about 5.6 m from the camera, from a 2.5 m cab width and the 77.4 degree horizontal fov), ours at
the reported point 9 m behind is 110 px. So either the stock camera is nearer than 9 m behind the placement point
(the spec's own two measurements, 12.3 m and 21.2 m, show the chase distance is not fixed) or the placement
point is not the model origin. The unmasked score therefore mostly measures that, and waits for the harness's exact
stock cameras. Files: `crates/wts-app/src/parity_truck.rs`; score tables in `A:/dev/wts-parity/slice/ta` (masked) and `tb` (unmasked).

## Exact stock cameras (`slice-cameras.json`), 2026-12-07

`ots parity --cameras A:/dev/wts-re/specs/slice-cameras.json` places the camera of each pose from the file (position,
forward from the file's quaternion, vertical fov, near plane; no offsets) and scores against the existing stills.
All 54 poses, preview truck drawn, file mask as before:

| Camera | Mean dE | Edges missing % | Edges extra % |
|---|---|---|---|
| Old (9.0 m back, 5.03 m up, pitch 21, yaw 2, fov 48.517) | 15.19 | 11.8 | 18.9 |
| File's cam2 (21.4 m back, 6.54 m up, pitch -12.5, fov 48.517) | **22.36** | 38.5 | 26.2 |

With the truck box unmasked: 17.15 old, 25.49 new. The new numbers are worse for a reason the picture shows (b43,
`ca/b43.side.png`): the stock still has the camera about 6 m behind the truck's cab (the cab fills 27% of the width), and the
file's camera is 21.4 m behind (the truck is a small thing in the middle). The file was read 15 s after selecting cam2; the
stills were shot right after the teleport, and the spec already records that the chase distance is not fixed (12.3 m at a
yard load, 21.2 m after a drive). So the file's camera and the stills' camera are two different states of the same camera.
**Defect row 13 (owner: camera harness): the stock stills do not carry the camera the file describes; reshoot the 54 stills with
the camera read at the moment of the shot, or read `cam2` right at the shot.** Until then the old camera scores
better against these stills and stays the default; `--cameras` is for the reshot set. The vertical shift of 48 px (the search limit)
in the new run is that height and pitch difference.

## Four yard defects, traced 2026-12-07 (build of `bfbcf2a`)

Stills: the yards worker's `run/yards/stock/shots-gate` (our ids `sb_gate`, `lum_gate`, `pnp_gate`, `pns_gate` are the
matrix's `sb_whs`, `lum_car_dlr`, `pnp_wd_pln`, `pns_con_whs`). Ours rendered with `ots parity --ids`; `ots pick` for the pixels.

| Row | Defect | Item, mesh, material, effect | File that builds it | Probable owner |
|---|---|---|---|---|
| 14 | `sb_whs`: loblolly pines and a tamarisk at about -101499, 25.0, 10416 where stock has a low bush (worst-diff draws in `sb_gate`: meshes 403, 405, 400 submesh 0, diff 11492, 8348, 4319) | Terrain item at -101498.8, 25.0, 10534.5 (len 126.2, running to z 10408), right side, vegetation sets `76` "loblolly pine medium" (density 500, 0 to 90 m, scale type 4) and `ut_8` "ut tamarisk dry mix" (density 150, 0 to 130 m). Models `/asset/vegetation/coniferous/loblolly_pine/loblolly_pine_difopa`, material `/automat/60/60bc22ef996c0117.mat`, effect `eut2.leaves.tsnmapcalc.shadow.rfx`. No Model, Prefab or Road item stands there, so the trees are all placement. Stock draws a low bush: the painted quad band value (switch-off) or the density figure for this set is wrong here | `crates/wts-world/src/vegetation.rs` (band value, `DENSITY_AREA`) | world-content (plants, row 2) |
| 15 | `lum_car_dlr`: camera at -100259.4, 27, 16218.2 is inside a grey surface | Buildings item `scheme29` at -100253.0, 22.1, 16214.2 to -100249.8, 23.0, 16220.6 (len 7.3, no heights listed), model mesh 303 submesh 136 (`/automat/dd/ddf70d8fdbd54b30.mat`, `eut2.dif.spec.mult.dif.spec.iamod.dif.spec.tsnmapuv.rfx`, `plaster_gs_01` base, `iamod_building_01`, vertex colour 0.37) 1.0 m from the camera at y 26.7, wall submesh 134 (`concrete_gs_01`) behind. Stock's picture shows the same grey three-walled canopy with the truck inside it, so the walls are not missing in ours; stock's camera stands outside it. `ots parity` has no chase obstacle pull-in (`chase_cam::clear_length` needs the game loop's `collide_view::obstacles`). 2026-12-07: the spec rest pose puts the camera at -100258.5, 26.28, 16216.25 (truck at -100259.36, 22.0, 16209.24, 0.0187 turns); a probe in `ots play` (the sector loaded, nothing missing) found no obstacle triangle within 25 m of the pivot in any direction, so the pull-in does not move it: the building's walls are not in our collision data, the wall in ours is the visible mesh 303 (submeshes 132 to 153) | `crates/wts-app/src/parity.rs` (camera), `crates/wts-app/src/chase_cam.rs` (pull-in); building height only if stock's canopy is lower in a picture from outside | camera (pull-in in parity), then world-content if the canopy height differs |
| 16 | `pnp_wd_pln`: hedges taller than stock's, and a blue ground rectangle where stock has grass | Blue: model mesh 28 submesh 0, `/automat/54/54d4499bfb0dd84f.mat`, effect `eut2.dif.spec.decal.over.rfx`, `/material/special/decal_ground_01.tobj`, vertex colour 0.50, alpha 1.00 at -106413.8, 10.0, 13771.3: the same decal.over effect as rows 3, 10 and 12 drawn as a flat colour. Hedges: generated mesh 5591 submesh 6, `/automat/64/6461aac9ae7839d6.mat`, `eut2.leaves.tsnmapcalc.shadow.rfx`, `buxus_hedge.tobj` (no vertex colour), at the gate road of prefab `d_wd_pln` variant `pnp_paper` (origin -106402.5, 10.0, 13754.5; road `us_tmpl19`, look `asph_gen`). `buxus` is in no `def/world` vegetation, detail or railing file, so the hedge is a model part (prefab or road template) not a placed plant; its height is not read yet | decal: the decal.over blend (road-joins worker, `crates/wts-render`); hedge: prefab model in `crates/wts-world/src/standin.rs` or `build.rs` | decal: road-joins / renderer; hedge: world-content |
| 17 | `pns_con_whs`: a cream slab covers the gate drive where stock shows plain concrete | Prefab `d_con_whs1` variant `plaster_son`: model mesh 479 submesh 23 (`/automat/30/30918ecb1f72cede.mat`, `eut2.dif.spec.weight.tsnmapcalc.rfx`, `asphalt_parklot_con2_difspec`, vertex colour 0.50) and submesh 22 (`/automat/de/de1f68fd5a4646c5.mat`, `eut2.dif.spec.weight.weight.dif.spec.weight.tsnmapcalc.tg0.tg1.rfx`; second layer not drawn: diff 5611, the worst draw), plus generated ground mesh 1616 submesh 2 `ca_sand_height.mat#fffef8` (cream colour key `fffef8`, diff 2591) and mesh 1501 submesh 3 `tx_concrete_mixed_sparse_height.mat#d9d9d8` (diff 2087) under it | prefab ground pieces: `crates/wts-world/src/standin.rs`; layered weight effect: `crates/wts-render` (`eut2.*weight.weight`, second layer); ground colour keys: `crates/wts-world/src/terrain.rs` | ground agent (row 8) and renderer worker |

Not pinned: which road or prefab model draws mesh 28 (the blue decal) at `pnp_gate`; the painted band value at the `sb_gate` terrain quads; the hedge's height rule.

## Cab pairs scored with the HUD blanked, 2026-12-07

`ots parity --cab DIR --out OUT` scores the ten cab pairs: stock `OUT/<id>.also1.game.png` against ours `DIR/<id>.png`
(`ots play --stand X,Y,Z,HEADING --cam seat --preview-truck --still DIR --still-name ID --time 13:00 --frame 1920x1080`,
the stand from `truck_position` and `truck_heading_turns` of `slice-cameras.json` cam1 entries, heading deg = (1 - turns) x 360). The stock HUD
box (right 0.62 to 1.0, down 0.1 to 0.65) is left out of both pictures and nothing else is masked; pairs are in `<id>.cab.side.png`.

| Pose | dE old render (`8239a76` era) | dE now (main `1d943ba`) | dL now | edges missing % now |
|---|---|---|---|---|
| a00 | 11.9 | 12.3 | +2.2 | 7 |
| a01 | 11.2 | 11.9 | +3.3 | 12 |
| a05 | 10.8 | 11.4 | +3.3 | 8 |
| a10 | 10.5 | 11.8 | +3.2 | 8 |
| a13 | 11.1 | 12.2 | +4.6 | 10 |
| b12 | 14.6 | 16.4 | +3.6 | 15 |
| b20 | 9.8 | 11.5 | +3.9 | 9 |
| b27 | 12.1 | 13.7 | +6.0 | 9 |
| b36 | 11.2 | 12.7 | +5.3 | 8 |
| b43 | 10.4 | 12.1 | +3.4 | 9 |
| **mean** | **11.4** | **12.6** | +3.9 (was +2.3) | 10 (was 12) |

Edges got better (fewer missing: 12 to 10%) and colour got worse: ours is brighter by about 0.1 more stops (+0.3 to +0.47 against stock), dL up
1.6 on average. The same like-for-like mask on both. The brightening came in between the two builds; the cause is not found (the dash glow and
screen changes of main `4ac8002` are the nearest suspect, not checked). The b12 shift (-8, 16) is the same as before.

### Cab brightness bisect, 2026-12-07

Cause of the cab pairs getting brighter (b27, HUD blanked, same `ots play` still command per step, first-parent commits of main between `8239a76` and `a07004b`):
`8239a76` dL +4.3 (a00 +1.9, a13 +4.1; the older pictures in `cab/` were taken some other way and gave +2.3 on average, so they are not the baseline);
`6fdd6ab`, `6ced0cb`, `ec7c709` all dL +2.8 (stops +0.25; the sky-clipped reflections of `d62fbc0` and the dark-screen commits took it down);
`83d261f` dL **+5.3** (stops +0.43). First bad: `83d261f` "live vehicle cube (512 HDR, 3 faces a frame, blur+mips) to the reflection spec;
paint/chrome/mirror reflection terms". That is the spec-backed live vehicle cube (`vehicle-reflection.md`), not a fit; it adds the scene's
light to chrome and paint, so the cab picture is brighter than the version with a clipped cube. It is not reverted. What stays open for the
renderer owner: stock is dimmer than ours by 0.43 stops at b27 with the cube in, so a term of the reflection (cube gain, mip blur or
the sky level at 1:00 pm) is still too bright; the picture before the cube was closer (+2.8). Run log: `A:/dev/wts-parity/slice/bis/drive.log`.

## hm-1207 stills: exact cameras and cab pairs at reflection quality 1 (2026-12-07, main with `919ebe2`)

New stock stills (`<id>.hm.png` chase, `<id>.cab.hm.png` cab, 1280x720, no trailer, preview truck, 13:00). Ours drawn with
`WTS_REFLECTION_QUALITY=1` (the stills' static cube; parity defaults to it). Sky is a random draw in stock, so a sky band (top 16% of
the picture, the horizon of cam2 sits near 14%) is masked in both rows on top of the file mask; truck box unmasked.

| Camera, 54 poses | Mean dE | Edges missing % | Edges extra % | dL | Poses over dE 20 |
|---|---|---|---|---|---|
| Old (9.0 m back, 5.03 m up, pitch 21, yaw 2, fov 48.517) | 18.8 | 13 | 15 | +10.7 | 15 |
| `--cameras slice-cameras.json` (cam2, vfov 48.517) | **13.6** | **4** | **6** | +8.7 | 12 |

The corrected file wins, so the camera is no longer defect row 13. `--cameras` stays opt-in only because the file lives outside the repo
(`A:/dev/wts-re/specs/`, and lint forbids user paths); run it with that path. Brightness is still high (dL +8.7 over the whole picture; poses
over dE 20 are the terrain/sky-band ones, see the rows above).

Cab pairs (cam1 stand and heading from the file, HUD box blanked, ours scaled to 1280x720 with area filter, quality 1):

| Pose | dE | dL | stops |
|---|---|---|---|
| a00 | 11.5 | +0.5 | +0.08 |
| a01 | 11.2 | +3.6 | +0.40 |
| a05 | 10.7 | +2.1 | +0.26 |
| a10 | 10.5 | +2.7 | +0.34 |
| a13 | 9.1 | +3.1 | +0.30 |
| b12 | 15.7 | +5.1 | +0.42 |
| b20 | 11.1 | +4.9 | +0.45 |
| b27 | 12.3 | +2.8 | +0.26 |
| b36 | 11.0 | +3.5 | +0.30 |
| b43 | 9.0 | +2.9 | +0.25 |
| **mean** | **11.2** | **+3.1** | **+0.31** |

Quality 1 takes the cab from +0.43 to +0.31 stops but not to zero: ours is still brighter than stock in every cab pose (b12, b20 worst, red hood
too bright). Owner: renderer (SSAO/reflection), not changed here. Run dir `A:/dev/wts-parity/slice/cab3` and `hmc`, `hmo`.

### Row 14 (sb_whs pines) probe, 2026-12-07

At the item (terrain `5371fcf3e91a00df`, right side, sets `76` 0 to 90 m and `ut_8` 0 to 130 m) the pines stand 0 to 90 m from the curve with painted band
value 0 at 26 of 27 probed plants (one has 4), so neither the quad flag bits nor start/end remove them. The spec gives no lattice layout or PRNG seed,
so the lattice rule cannot be implemented as stock does it.

## Census at main `61418b5`, default camera = spec rest pose (2026-12-07)

`ots parity` now defaults to the spec's rest camera (main `bafb3db`), so the old camera is gone from the default. All 54 poses against the hm-1207
chase stills (1280x720), `WTS_REFLECTION_QUALITY=1`, the file mask plus a sky band (top 16%) masked; truck box unmasked.

| Run | Mean dE | Edges missing % | Edges extra % | dL | Poses over dE 20 |
|---|---|---|---|---|---|
| Old camera (9.0 m back, 5.03 m up, pitch 21) | 18.8 | 13 | 15 | +10.7 | 15 |
| New default (spec rest pose) | **13.5** | **4** | **6** | +8.5 | 12 |
| Sky band only (random sky draw, not comparable) | 17.6 | | | +7.2 | |

Camera rows: row 13 is closed (the framing matches in every picture I read, edges missing 4%, shift 0,0 on nearly all poses).

Top five (dE, dL, edges extra): `b25` 34.3 +32.1 21%; `b38` 31.7 +28.6 11%; `b34` 29.4 +26.1 18%; `b18` 26.9 +23.6 16%; `b30` 26.6 +24.1 7%.
All five are far brighter than stock (dL +24 to +32) with the framing right: stock's hm-1207 stills for these poses show an overcast or hazy
sky and flat, grey light (b25 a dark cloud deck, b38 and b34 a pale haze), ours a clear blue sky and full sun. The sky entry is a random draw in the
stills and was not pinned, so part of this is the stills' weather, not our lighting. To tell the two apart the stills need a pinned sky (owner: camera
harness), or ours must be drawn with the sky the still shows. Until then these five are not renderer defects.

New rows from this pass:

| # | Owner | Defect | Position |
|---|---|---|---|
| 18 | ground | Thin blue hairline across the lane after the gore fix | `b05` camera view (coordinator's report; not re-read here). 2026-12-07 at main `8a12f6e` (road node roll): `ots parity --only b05` shows no blue anywhere; the old still had a blue hole at the lower left gore (sky through a terrain gap), now sand as in stock. Closed. Remaining in the same picture, not in stock: a pale sand wedge across the right lane from x 690, y 160 to x 950, y 540 of the 1280 px view (new row 20) |
| 20 | ground | Sand-colored wedge on the right lane of `b05` (stock: plain asphalt) | `b05` view, from (690, 160) to (950, 540); also in the older still, so not from the roll change. Not traced 2026-12-07 census worker: the sand is generated mesh 2345 submesh 2 (`ca_sand_height`), coplanar with the model asphalt (mesh 1002 submesh 8) at -95940.9, 29.6, 12844.7, from terrain item `5371f0330d9a0f4c` whose curve starts on the road: depth fight. Fix needs the road and prefab asphalt drawn after ground with a queue bias (spec item-collision-and-curves section 8 answer); that is a renderer change (`wts-render` has one owner), so left open. |
| 21 | ground | Sky-blue sliver (terrain gap) beside the far carriageway near -94690, 12184 (Barstow) | Not water: top-down shot shows a wedge up to 1.5 m wide. Cause measured 2026-12-07: the road item `us_tmpl12` at -94749.5, 12178.2 builds a terrain strip with inner 8.0 m (template solid reach; `half` is 8.62) plus size 4.2 m, outer row at z 12187.95 at x -94689; the next terrain item's author-moved inner vertices sit at z 12188.96 (the same 1.00 m gap one row earlier: 12188.77 vs 12189.78). Flat (no roll) the heights differed by 0.46 m, with the roll by 0.18 m, so the roll matches the author's ground; the 1.0 m horizontal gap is the road's terrain inner edge (8.0 m here, 9.0 m would close it). Needs the stock rule for the terrain strip's start (RE question) Closed 2026-12-07 (spec terrain-edges 1): the strip now starts at the template edge plus the road edge model's `width` (else the model's x reach); the sliver at -94690, 12184 is gone in the top-down shot. 14-row matrix delivers. |
| 19 | truck | Pale blue-lilac frame/chassis between the cab and the rear wheels in every chase view; stock's is dark grey | all poses (b25, b38, b34 pictures); seen at the lower middle of the picture, below the cab. Fixed: at reflection quality 1 the non-paint add.env materials (plates, chassis) sampled our bright sky stand-in; stock binds the static LDR cube for them too (vehicle-reflection-numbers.md 3), now sampled |


### Row 16 hedges, checked at main `edd2ac9` (2026-12-07)

The hedges at `pnp_wd_pln` are map Curve items (111 `hedge_buxus1`, 113 `hedge_buxus1_concrete`), not prefab meshes: for example 111 at -106413, 13762 (len 33.7),
-106470, 13785 (49.7), -106407, 13803 (48.3), all with centre variation `medium`, first/last part `med_start1`/`med_end1`, no height offsets, scale 1; the item at
-106487, 13776 (122.7 m, flags 0x200000) has look, first and last part empty. `items.rs` already builds curves by the item's variation name with the
`curve_model.sii` weights and start/end lists, so the part choice is the spec's. The part heights read from the model: `medium` parts (`cen_sml*`, `sw_cent1..5`, `med_start*`, `med_end*`)
are 1.56 to 1.71 m high, `tall` parts (`center1..9`, `tall_s*`, `tall_e*`) 2.5 to 2.9 m, `low_*` 1.0 to 1.2 m. A rough size comparison against the cab in the stock picture puts stock's hedge near 1.7 m, which is the
`medium` height; so no change to the part rule was found, and the apparent extra height in our picture is not shown to come from the choice of parts. What would settle it: one stock
screenshot with a measured reference next to the hedge (a stand at the hedge, side-on), or the parts we drew (`ots parity --ids` gives mesh and submesh, not part name). Not changed.

### Row 14 (terrain-item trees) rewritten to the stock rules, 2026-12-07

`crates/wts-world/src/vegetation.rs` now places plants as stock does (spec `yard-rows-14-17.md` section 7): one quad per grid cell with the bit-29 "no vegetation" mask,
density as the side in metres of a 616-point lattice cell aligned to world x/z, two-triangle quads with the start/end clip, one MT19937 stream per side and slot
(`((side+666+slot+item_seed)*333)`), draw order model, scale, rotation, first-sphere kind 1 removal, the nine scale pairs. `veg_pool.rs` holds the stream and the lattice cell.
**The 616-point table is a placeholder** of our own (a seeded jittered 22 x 28 grid), so counts match stock but plant positions do not; the real table is not in the repo
(owner decision) and one function (`veg_pool::point`) swaps it. Unconfirmed: which engine side index is left (default left 0, right 1; `WTS_VEG_SIDES=swap` flips it).
Not done: the hi-poly distance rule, sphere kinds 2 and 3, distribution maps, detail vegetation (grass). BUILDER_VERSION 59.
At the `sb_whs` item (right side) the pines are now 3 within 70 m of the gate, scale 0.35 to 0.5, with tamarisks at 0.6, 40 within the same radius; the 78 open cells of the grid are the only ones planted.
The 54-pose census with the new build: mean dE 13.4 (was 13.5), no pose worse by more than 0.2.

### Row 14 follow-up: sphere kinds 2 and 3, hi-poly distance, distribution maps (2026-12-07)

- Sphere kind 2 now draws the set model's `sprite_model` card and kind 3 its hi-poly model (first sphere in list order decides; kind 1 removes). A model without a sprite keeps its hi-poly model.
- `high_poly_distance` (raw metres) rides on every `Placement` (`hi_distance`, `Placement::low_at(distance)`), with the camera as the reference point (our choice: the spec says the
  reference is a per-side value computed at generation and not recovered). The world build does NOT apply it: it has no camera, the plants live in static sector meshes, and the renderer
  has only geometric LODs (meshlet error), not a per-instance model switch. Open question for the renderer owner: how are plants to switch hi-poly to sprite by camera distance (two chunks with
  distance ranges, or an instance flag)? Until then unforced plants are hi-poly at every distance, as before.
- Per-side "no hi-poly by distance" item flags (spec 7.5 says bit 29 and bit 6, one per side): which bit belongs to which side is not stated; not read.
- Distribution maps: section 7.4 gives the rule (byte 0 drops the point, else model index = min((byte+1)>>5, count-1), map tiled over world x/z by `distribution_tex_gen`), but not enough to read the texture: which channel of the
  `distribution_map_path` texture, whether the u axis is world x and v is world z or the reverse and whether v is flipped, whether `distribution_tex_gen` is the tile side in metres or a scale, and which mip is read. Neither
  set `76` nor `ut_8` has a map, so Barstow is unaffected. Exact question for the RE agent: for one set with a map (name it), the texel read for a plant at world (x, z): channel, u and v as functions of x and z and the tex_gen value, wrap rule.

### Plant hi-poly / sprite chunks: the renderer hook needed (2026-12-07, no code changed)

Decision (coordinator): two chunks with distance ranges, no per-instance flag. Can wts-world express it without wts-render? No. What the renderer has today: `cull.comp` decides per draw slot with
one global distance per class (`near_enough = dist < (veg ? F.view.y : F.view.x)`, `veg` from the material's `MAT_VEG`) and a per-chunk-instance view mask (`I.lo.x`: 1 not in mirrors,
2 mirrors only, 3 all but the vehicle cube). There is no per-mesh or per-instance distance window, and the geometric LODs (`d.lod_error`) pick a simplified mesh by projected size, not a different model.
Hook needed (one owner of `crates/wts-render` and the shaders, so not done here):
1. A distance window per chunk instance, `[near_m, far_m)`, default `[0, inf)`. The cleanest place is the instance record (`gpu_types::Instance`, a spare lane next to `lo.x`, or a second word packed with the view mask),
   written by `Renderer::add_chunk` from a new field on the chunk's instance description.
2. In `cull.comp::decide`, after `dist` is computed: `if (dist < I.window.x || dist >= I.window.y) return v;` before the `near_enough` test, and the same test with the mirror and shadow distances (a plant's window applies to the sun-shadow cascades too, or the sprite casts no shadow).
   Distance is the nearest point of the draw's bounding sphere, as `dist` already is; a hi-poly tree whose sphere reaches past `hi_distance` stays until its nearest point passes it.
World side once the hook exists (about 40 lines in `build.rs`/`vegetation.rs`, `BUILDER_VERSION` bump): plants are grouped by `Placement::hi_distance` (a handful of values); per value one hi-poly mesh with window `[0, hi_distance)` and one sprite mesh
(`sprite_pmd`, only for models that have one) with window `[hi_distance, inf)`. Plants forced low by a kind-2 sphere go to the sprite mesh with `[0, inf)`; kind-3 plants to the hi mesh with `[0, inf)`. Reference point is the camera, as chosen.

### Row 14 section 8: hi-poly at build time, flag bits, distribution maps (2026-12-07, BUILDER_VERSION 61)

This replaces the "camera reference" paragraph and the "renderer hook needed" section above: no renderer change is needed.
- Hi or sprite is decided once at build time. Reference = the 3D midpoint of the column-0 edge vertices of row r and r+1 (one point for the whole row, any column); a plant is hi when
  its 3D squared distance to it is below `high_poly_distance^2` (the stored byte, metres as it stands; `U8Tenths.0`, not `to_f64`), else the sprite (a model without a sprite stays hi).
  Kind 2 forces the sprite and kind 3 the hi model. No `hi_distance` on `Placement` any more.
- Flags: item bit 13 turns the rule off for the item (terrain items; roads read 0 here); cell word `0x40000000` turns it off for that cell, `0x60000000` forces it back on, `0x20000000` still skips.
  Bits 29 and 6 of the item flags are collider booleans, not hi-poly bits. Detail vegetation (grass) skips cells with bit 28 set; this module places no grass, so nothing to do yet.
- Side index: left 0, right 1 (`WTS_VEG_SIDES` removed): right seeds 222111 / 222444. Not yet checked against one stock plant.
- Distribution map (`.dmd`): 44-byte header, u16 W at 12 and H at 14, W*H bytes; `u = x / tex_gen.x`, `v = z / tex_gen.y` in world metres (a component under 0.001 becomes 1.0), nearest texel, 32-bit unsigned wrap.
  Byte 0 drops the point before any draw; else model `min((byte+1)>>5, count-1)` from the set's models listed once each (occurrence weights unused), then scale and rotation draws.
  The Barstow sets (76, ut_8) have no map, so only Oregon and Washington grounds change. Unit tests cover the row-midpoint split, the three flag cases and the map read.
- Open: whether stock also fades or switches by camera distance inside the hi batches (RE: not recovered).

## Census on the sky-pinned stills hm-1207s (2026-12-07, main `8052ee1`)

Stock: `<id>.hms.png` (13:00, weather 0, sky entry 0 read back; `hms-sky.json`). Ours: `ots parity --spots hm.spots.json`, default camera, `WTS_REFLECTION_QUALITY=1`, sky 0, the file mask only (no sky band masked now). Run dirs `A:/dev/wts-parity/slice/hmz` (54 chase) and `cabz.out` (10 cab, ours from `cab3s`).

| Run | Mean dE | Edges missing % | Edges extra % | dL |
|---|---|---|---|---|
| hm-1207 stills (random sky), sky band masked | 13.5 | 4 | 6 | +8.5 |
| **hm-1207s (sky pinned), nothing extra masked** | **9.6** | 3 | 5 | +2.7 |
| cab pairs, 10 poses | 12.3 | 8 | 8 | |

The weather rows are gone: the old top five (b25 34.3, b38, b34, b18, b30) now sit at 8.8 to 12 like the rest. The mean fell by 3.9 and dL from +8.5 to +2.7, so most of the old brightness gap was the stills' sky.

New top of the list (dE, dL, stops, edges extra): `b12` 21.3 +18.2 +1.18 11%; `b05` 15.1 +12.5 +0.80 10%; then `b28` 12.3, `b31` 12.0, `b16` 11.8 (all about +3 to +5 dL, nothing alone). Cab: `b20` 17.9 (+12.8, +1.16 stops), `b43` 15.9 (+11.6, +0.99), `b12` 15.3; the other seven 9.3 to 12.3 at +0.0 to +0.37 stops.
- `b12` chase: stock's sand and road are visibly darker and bluer than ours at the same sky (ours pale tan, stock dusky), the strongest brightness gap left; the same pose is bright in the cab view. Looks like ground/light under this sun position at b12, b05, b20 and b43 (all four are +0.8 to +1.2 stops, the rest +0.1 to +0.3). Owner: renderer (light/exposure at those poses) or ground colour; not isolated here.
- `b05` chase: a pale diagonal stripe across the right shoulder in ours (not in stock) next to the lane; in line with row 18.
- Pale blue-lilac chassis between the truck wheels at every chase pose (row 19), still.
- b05: stock has a row of trees on the far left horizon that ours lacks (row 14 area, positions are the placeholder lattice).

Row 16 (hedges) closed: the stock reading is `medium`, `hedge_buxus1`, about 1.7 m (1.66 to 1.96 m); ours places `medium` parts, 1.56 to 1.71 m high, so the part choice matches and the hedge height is within the measurement.

## b05: far-left tree row and the pale wedge on the right (traced 2026-12-07, main `ae274dc`, no code changed)

Pose `b05` (camera -95934.9, 29.6, 12849.6, spec rest pose). Calibration from three picks: the picture is about 24.8 px per degree (focal about 1420 px), picture centre looks along bearing 178.4 deg (atan2(dz, dx)), horizon near y 150 px.

### 1. Stock's tall tree row behind the sound wall (picture x 0 to 300, y 10 to 95)

Stock shows a continuous canopy of tall (25 m or more) trees directly behind the wall, from the left edge to about x 300. Ours has crowns only from y 65 to 95, mostly small and sparse, and a hillside showing through at x 0 to 50.
- What is there in the map, bearing 154 to 178 deg from the camera, 100 to 300 m out (`ots probe near`): 5 explicit Model-item trees (eucalypt5_small_ibe, boxelder_maple04, boxelder_maple02 x2, norway_maple_royal_red; two Compounds) and 5 cypress, all drawn in ours (picks hit `model mesh 97` at 165 to 178 m). The wall at 100 m is `generated mesh 1817`, brick material.
- The rest has to come from vegetation sets. Items whose bands reach there: terrain `54df9b6621360000` (right side, width 94.6 m, 0 to 200 m: `id_03` cottonwood mix, density 700, and `nm_37` ponderosa mix, density 900), terrain `5371f0330d9a0f4c` (`id_04` mormon tea, `61` boxelder shrubs, density 400 and 500, width 50 m), road `5371f031cc1a0e45` (left `31`, density 200, with a distribution map).
- Ours places only 11 cottonwoods and 7 pines for `54df9b66` over a region of about 400 m of its length, none between the wall (z 12880) and z 12956, so none of them reach the picture's left area. Cell sizes at density 700 and 900 are 700 m and 900 m (section 7.3: `cell = density.to_f64()` metres), which gives one tree per about 800 m2 and 1300 m2.
- Cause not proven. The qualitative evidence says stock's stand is much denser than one tree per 800 m2 (a closed canopy), so either the lattice cell for these sets is not the decimal density in metres (density x 0.1 would give 70 m and 90 m, one tree per 8 m2, which reads as a closed stand), or the stand is something else (a Model-item belt we do not draw, a different draw rule for cottonwood/pine sets). The Barstow item `sb_whs` (set 76, density 500) was fitted with the 500 m reading and its stock count "pines are rare and tiny" fits it, so the two readings cannot both hold for one rule.
- Exact question for the RE agent: for terrain item `54df9b6621360000` (`id_03`, density raw 7000, `nm_37`, density raw 9000, width 94.6 m, scale types 1 and 0), how many plants does stock generate along 100 m of its length, and what is the lattice cell side (700 m, 70 m, or other)? If a second quantity (a per-quad cap, a count tied to `density_tweak_coef`, or a quality factor) scales density, which one?
- Not changed: no existing spec covers it.

### 2. Pale wedge on the right of the lane (picture x 790 to 950, y 290 to 540)

A sand-coloured triangle tapering into the lane beside the white edge line, not in stock.
- Picks along it (`ots pick --id b05 --px 840,350` and `800,300`): two coincident surfaces at the same height, 29.6 m at about 15 to 19 m from the camera (-95940.9, 29.6, 12844.7): the road model `model mesh 1002 submesh 8` (`/automat/6d/6d9206802711bc75.mat`, `asphalt_granulated_drk.tobj`, `eut2.dif.spec.weight.tsnmapcalc`) and the ground `generated mesh 2345 submesh 2` (`/umatlib/legacy/terrain/ca_sand_height.mat`, `ca_sand.tobj`, heightmap effect). At 900,470 only the road shows (mesh 517 submesh 5, same material).
- So it is the ground's sand triangle lying exactly in the road's plane and z-fighting through the asphalt where the diagonal of a quad crosses the road. The ground comes from the terrain item `5371f0330d9a0f4c` (curve at -95932.2, 29.6, 12836.0, length 118.5, right side 50 m with a 5x10 grid, left 0 m, flags 0x2a54422), whose strip starts at its curve, which lies on the road here.
- Owner: ground (the shoulder and terrain-under-road rules; the quad words of that grid include 0x10000055 and 0x20000022 among its distinct values, bit 28 and bit 29 patterns). A render-order fix would be a depth bias on the road over the ground or a cut of the ground under the road; neither is done here. Not changed.

### 3. Dark stair-shaped slabs in the sky above the far tree line (new, picture x 20 to 450, y 55 to 70)

Dark flat sloped slabs with stepped edges float above the horizon at 195 to 205 m. Picks hit `generated mesh 1817 submesh 1`, `/automat/5c/5c850752fd72d150.mat`, effect `eut2.billboard.tsnmapcalc.shadow.asafew.rfx`, base `/model/props/planes/us_lamps.tobj` (`us_lamps_n.tobj`), at 41.5 m (11.5 m above the road) near -96108, 12927 to -96118, 12925. They also appear in the old census pictures (before the plant change), so they are not from the section 8 work. They look like the street-lamp glow billboards drawn opaque and dark in daylight. Owner: renderer (billboard effect / alpha test) or the world mesh builder; not traced further.

## b05 closed canopy: curve vegetation (BUILDER_VERSION 65)

Cause of the missing far-left canopy: `items.rs` skipped vegetation-only curve models, so tree rows (`rus_1z001`) and shrubs (`rus_1z002`) along roads were never placed. `wts-world/src/vegetation.rs::curve_plants` now places them from the `vegetation[]` lines (spec `roadside-vegetation.md` source 2; meaning inferred): spacing, lateral offset, scale and rotation ranges, model chosen by the subcurve's `center_part_variation`. The b05 canopy behind the sound wall now appears like stock. Full 54-pose census: mean dE 9.2 (was 9.6); b09 -1.6, b13 -1.5, b14 -1.3, b15 -1.1; a02 7.5 to 9.0 and a03 7.6 to 9.7 got worse (a03 picture shows no obvious cause; positions are placeholder-random, so a different tree sits where stock has none); b05 15.1 to 15.2 (crowns still shorter than stock). Open: lateral sign, per-name vs global spacing, hi/sprite rule for curve plants (all hi now), height offsets; stock palm (`tx_1z004`) not checked.

Curve plants per spec section 9 (BUILDER_VERSION 66): sequence, mid-slot positions, laterals, rotation, scale, start/end offset blend and `height_offsets[i]` now follow the spec; hi-poly unless item flag bit 20. Not done: frame yaw is not added when the rotation range is empty (our rows use uniform ranges), collision, lateral handedness still taken as right. Rerun a02 9.0, a03 9.7, b05 14.9 (was 15.2). a02 and a03 did not move at all between the two plant layouts, so their rise from 7.5 / 7.6 is not from tree positions (a merged main change to the leaf shader landed between those runs; not isolated).

## Rows 3 and 5 (detail vegetation), 2026-12-07

Detail vegetation now skips a painted cell whose quad word has bit 28 (0x10000000) set (spec yard-rows-14-17 8.2); `Paint::shares` in `detail.rs` returns no share there. Effect on the 54 poses is small: mean dE 9.2 both before and after, b06 8.2 to 8.0, b20 6.2 to 6.1, a03 unchanged at 9.7, tufts a little less bright (mean dL 2.7 to 2.6). It does not fix row 3 (bare verges at b06, b08, b10, b25 to b28, b31, b39, b40 where stock has shrub masses) or row 5 (not seen since the ground3 branch). The spec has no detail-vegetation density rule: our tuft count is `area * def.density * defs.density / RATE_DIV`, fitted, not read from stock.
Question for RE: for detail vegetation (`grass_dry_1`, shrub sprites; terrain-item `detail_vegetation_min/max` and the road look's `vegetation` entries), what decides how many instances a triangle or cell gets (the lattice of 8.1 or an area rate), what is the per-side density value's unit, and which model list a ground material picks? Also: do the shrubs at b06/b25 to b28 come from the tree-vegetation sets (placed) or from detail vegetation?
### Canal water width (2026-12-07, main `69cb16c`)
Checked against the spec's 28 to 55 m: at z 17300 the canal floor and water run from about x -102600 to -102555 (floor meshes at -0.08 to -0.12 m, water `water_calm` at -0.03 m, banks rising east of -102555 and west of -102600), so the channel is about 45 m wide and the banks stand outside it, as reading B says. The water looks 13 m wide from above because the mud decals (`wa_mud_decal`, curve `35`, Blend material, scale 0.65, 10 to 14 m wide, flags 0 and 1, lying 0.1 m over the water from the channel edges inward) cover the rest. Whether stock draws those decals over the water is not known (no stock still within 6 km: `b19` at -97870, 12670).

## Starter job walk-through (2026-12-07, main `2a311a9`; stages 1 to 4 of 7)

Run: `ots play --spot barstow --menu-script 9 --seed 1 --hidden --mute` (job 9, Backhoe Loader JCB 4CX, Bitumen to American Lines, 29.6 mi), the scripted drive standing in for hands. Pictures (1280 px previews) in `A:/dev/world-truck-sim/run/starter-walk/`. Stages 5 to 7 (drive the route, park, deliver) wait for the yards worker's Leave-leg fix: on this build the truck leaves the pick-up yard straight at the edge and tips (up.y 0.09, `no clear turn round found`). Sound was not checked (muted run). Nothing was compared against a stock picture at the same spot; "unlike stock" entries are marked unverified.

Reached: 1 list on screen, 2 route to the trailer, 3 drive through the yard to the trailer (no placement), 4 back under it and couple by key T (fifth wheel 0.14 m from the kingpin).

| # | Stage and picture | Position | Defect | Likely owner |
|---|---|---|---|---|
| 1 | Stage 3, `menu-drive.jpg` (and every seat picture) | x 0-110, y 460-590 | Black round disc beside the left mirror; the rectangular mirror above it (x 0-95, y 205-470) works | renderer (mirrors, round glass face) |
| 2 | Stage 3, `menu-drive.jpg` | x 610-670, y 505-535 | Dash clock reads 1:00 in every picture while the HUD clock says 1:55 pm (1:46 pm, 2:38 pm in other pictures): the dash clock does not follow the game clock | HUD / dash |
| 3 | Stage 2 and 4 chase pictures | x 485-795, y 130-500 | Cab back panel is near-black with swirled reflections; no paint or panel detail. Unlike stock: unverified | renderer (truck paint / reflection) |
| 4 | Stage 4, `menu-back-under.jpg` | x 0-100, y 320-410 | Dark wedge with a white mark at its left edge on the yard asphalt, sharp-edged | ground (yard decal or terrain paint) (2026-12-07 ground worker: the yard asphalt there is the prefab `id_road_service.pmd` at -95891.8, 13108; its dark patches are `decal_ground_01.tobj` `decal.over` pieces (vertex alpha mean 0.62), drawn blended from the base texture alpha as `yard-rows-14-17.md` 2 says. Top-down of the pick-up yard: patch edges are sharp where the texture alpha is. No ground, terrain or normal source found; pixel not picked and no stock still of the yard interior exists (hmz a00 faces the street), so stock-parity unverified) |
| 5 | Stage 4, `menu-back-under.jpg` | whole frame | While backing under the trailer the chase camera looks away from it (the truck faces away) and the mirror that would show it is the broken one (defect 1): a player cannot see the trailer. Unlike stock: unverified | renderer (mirrors); camera if stock turns the view |
| 6 | Stage 2, `menu-to-trailer.jpg` | x 1045-1270, y 465-495 | Money and fatigue bars sit directly on the map; the bar fills show 0% and `$0` as expected, no defect except that they overlap the speed-limit sign column. Unverified against stock | HUD |
| 7 | Stage 3, `menu-drive.jpg` | x 520-760, y 630-660 | Prompt band "Drive to American Lines" sits over the steering wheel hub and gauges' lower edge; it hides the bottom of the dash buttons. Unverified | HUD |

Works as intended in these four stages: list opaque, sorted nearest first with SHORT marks, key help and map hidden while it is up, Enter takes the job, route band and 13.4 mi prompt appear, the trailer stands at the pick-up place, T couples, the "Drive to American Lines" prompt and a new route (30.2 mi) appear.
Not covered yet: drive the route, park, delivered panel, camera behind a coupled trailer, sound cues, controls beyond Up/Down/Enter/T.

### Starter job walk-through, second visit (2026-12-07, main `a8a5074`, with the yards Leave fix `61d3437`)

Same run (`--menu-script 9 --seed 1`, twice). Stages 5 to 7 were not reached in either run, so no delivery pictures exist yet. Both runs ended in the pick-up yard (Bitumen, trailer at -95892.5, 26.9, 13115.0), and the two runs differ from each other and from the run before the merge, which coupled by driving. The scripted drive is not repeatable on this build.

| # | Stage | Position | Defect | Likely owner |
|---|---|---|---|---|
| 8 | 3, yard drive, run 1 at 127 to 130 s | -95878, y 26.9 to -15 in 3 s, z 13134 (about 19 m in front of the trailer, truck moving 3-4 mph forwards) | The truck fell through the world: y reached -39109 and 520 mph by 210 s; the script then put it 6 m in front of the trailer. Ground under it had no collision for that spot | ground / collision (yard) |
| 9 | 4, backing, run 2 at 150 to 160 s | -95897, z 13125 (about 10 m behind the trailer's rear end, 1.5 m left of its axis) | Backing past the trailer, the truck dropped 26.9 to 21.1 m (a 5.8 m step with no curb, wall or collision) and stood there in reverse until the time ran out; the coupling never happened | ground (yard edge), then the script's backing (it does not stop at a drop) |
| 10 | 4, mirror recheck, `recheck-interior-15ft.jpg` | x 0-110, y 460-590 | Fixed: the round mirror now shows a convex reflection (sky, a building, the truck's chrome). The black disc is gone | (was renderer) |
| 11 | 4, backing, same picture | rectangular mirror x 0-95, y 205-470; round mirror above | Neither mirror shows the trailer while backing at 15 ft from the kingpin: the rectangular one shows sky and a little ground, the round one trees and a building. Whether a stock mirror would show it at this angle is not verified | renderer (mirror cameras) or the truck's mirror angle, unverified |
| 12 | 4, same picture | x 560-740, y 495-600 | The steering wheel spoke covers the left half of the gauge cluster and the dash clock, because the wheel is turned to full lock; the clock cannot be read. Normal for a turned wheel in stock | none |

Still to do: stages 5 to 7 (drive the route, park, deliver) once the pick-up yard is passable in the scripted run (defects 8 and 9 first), sound cues, a stock picture for each unverified row.

## World-content survey `b06` to `b43` (2026-12-07, build of main `61d3437`)

Stock `slice/<id>.hms.png` against ours from `ots parity --cameras slice-cameras.json` (reflection quality 1). Pairs (stock on top) in
`A:/dev/wts-parity/survey/pair/<id>.jpg`. Positions in a picture are fractions of its width and height. World positions come from
`ots pick --cameras` (new: the pick now uses the same camera as `parity --cameras`) on ours, then `ots probe near X Z R`; the pick and
probe output is in `A:/dev/wts-parity/survey/pick/`. Rows continue rows 16 to 20 of the ranked list; 21 is taken in the census table,
so these start at 22. `b12` to `b19` show no content difference. Parked-car colours (`b40`) differ because each slot is a random draw,
as in stock: not a defect.

| # | Defect | Poses | Where | Cause | File to change | Status |
|---|---|---|---|---|---|---|
| 22 | Self-storage units: stock has red doors and red roof trim, ours grey and white | 1 (`b06`, 0.65 to 0.88, 0.15 to 0.30) | 3% | `nm_selfstorage1.pmd` look `default`, variants `open01` (parts `_02`, `_01`) at -96169.8, 23.4, 12732.0 and `open02` at -96159.6, 23.4, 12701.6; the pick at 0.88, 0.21 meets its `doors_00.tobj` at -96155.3, 12695.0. Not traced: the look's colour or the material | model looks (`crates/wts-world/src/items.rs`) | Open |
| 23 | Yellow and black crash cushion at the guardrail end in ours; stock shows none | 1 (`b07`, ours 0.97, 0.67, 10 m out) | 1% | Generated barrier mesh 2866 (`or_crash_barrier1.tobj`) at -96315.8, 29.0, 12726.9, from road `us_tmpl12` at -96318.4, 12734.5, template variant `brd_brk`. Not traced which end part stock uses there | road side parts, `crates/wts-world/src/build.rs` | 12-07: the cushion is the Curve item 0x5603a20af218 (model 10, `first_part` s1_wide, subcurve flag 1 = other side), drawn at its start node; `world-content-2.md` 10.1 says stock draws that piece too but the stock `b07` still shows plain rail there. RE question: what makes stock draw no end cap at that node (item view distance is byte 40 = 400 m, not a cause) |
| 24 | Wooden utility pole with crossarms and wires on the street right of the freeway wall, in stock only | 1 (`b09`, stock 0.73, 0.00 to 0.25) | 1% | Not found: `probe near -96624 12596 30` (the ground behind the pole, 170 m out) lists trees, four `traffic.parked.car.common` hookups and terrain only. The pole stands nearer the camera; not picked | not yet found | Open |
| 25 | Emergency scene on the freeway (red fire truck, police car, about five cones) in stock only | 1 (`b24`, stock 0.49 to 0.56, 0.17 to 0.24) | 1% | On ours that spot is the road about 160 m ahead, near -98199, 23.0, 11835. `probe near` within 40 m lists two `us_tmpl12` roads and a wooden fence curve, no prefab, model or sign: the scene is spawned, not placed | `crates/wts-traffic` | Profile-dependent (road events come from a profile's save, `world-content-2.md` 8), not a defect |
| 26 | Moving vehicles far ahead on the freeway in stock only | 2 (`b22` 0.52, 0.14; `b23` 0.56, 0.15 and 0.60, 0.14) | under 1% | As row 18: traffic caught in the still | as row 18 | Open |
| 27 | White delineator posts at the road edges in stock, none in ours | 5 (`b25` 0.35, 0.26 and 0.61, 0.25; `b26` 0.21, 0.21 and 0.39, 0.17; `b27` 0.36, 0.25 and 0.60, 0.22; `b28` 0.02, 0.20; `b31` 0.36, 0.35) | under 1% each | `probe near -98340 11545 30` (`b25`): one road `us_tmpl12` (variant `brd_brk`, edges `sh sh`) and two fence curves, no sign items. Where posts stand as items (`b07`: `ref_post_white_02_white.pmd` Sign items at -96327.0, 12722.6 and -96312.7, 12727.4) ours draws them, so these come from something we do not read, likely the road template | `crates/wts-world/src/build.rs` | 12-07: Road item side models now drawn (`road_posts.rs`, spacing from the item as `world-content-2.md` 9). PLACEHOLDERS: first post at the item start, offset counted from the center line, yaw along the road. At `b25` ours stand at the white and yellow edge lines where stock stands about 8 m outside the white line, so the offset is probably counted from the road edge (RE question: reference, first-post offset, yaw) |
| 28 | Barbed-wire fence along the right verge in ours; stock shows none | 6 (`b25` to `b30`, ours 0.55 to 1.0, 0.12 to 0.33) | 2 to 4% | Curve items `ks_0i001` (look `default`, centre part `metal`, flags 0x0) from -98326.8, 23.1, 11539.3 to -98345.1, 11519.0 and on to -98365.7, 11499.6. Not traced why stock draws none (a flag we do not read, a view-distance rule, or a thinner model). Check a nearer stock still first | curve items (`crates/wts-world/src/build.rs`) | 12-07: ours draws both items (`probe near`: view byte 40 = 400 m, flags 0); the stock `b25` still shows no wire fence on the right verge although `world-content-2.md` 10.2 says stock draws it, so the spec claim is not supported by the still. RE question: does stock hide it (a node-flag or item-state rule) |
| 29 | Parked trailers in the Coastline Mining yard in ours; stock shows none | 7 (`b33`, `b34` 0.24 to 0.30 and 0.40 to 0.50, 0.15; `b35` to `b39` a far row 0.12 to 0.82, 0.11) | 1 to 2% | Seven hookups `traffic.parked.trailer.custom` with flags 0x20020 from -98682.9 to -98717.1, 27.0, 10029.6 to 10032.2 (the pick at `b33` meets an `scs_bulkfeed` trailer at -98711.2, 29.8, 10036.2). Stock fills none of them at this time | `crates/wts-world/src/content.rs` | Open, RE question |
| 30 | Lot cars: stock fills two rows (about 20 cars), ours one row (about 10) | 1 (`b43`, 0.00 to 0.19, 0.15 to 0.20) | 1% | 16 hookups `traffic.parked.car.common`, flags 0x100, in two rows: -98231.9 to -98256.3, 27.0, 9807.2 to 9812.3 and -98233.6 to -98258.7, 9785.6 to 9791.7 (the pick meets a `verano` at -98233.5, 9793.6). Not traced: the share of slots filled or what 0x100 means. See row 16 | `crates/wts-world/src/content.rs` | Open, RE question |
| 31 | Asphalt plant tower drawn near black; stock shows a light, lit structure there | 1 (`b43`, ours 0.27 to 0.31, 0.03 to 0.17) | 1% | `ne_asphalt_plant_batch_tower_mid.pmd` look `gray` at -98200.3, 18.6, 9776.5 and -98202.2, 18.6, 9768.2; the pick meets `ne_asphalt_concrete_plants3.tobj` 143 m out. Not traced; compare row 9 (black far) | `crates/wts-render` or the model's material | Open |
| 32 | Chain-link fence: stock a dense dark mesh, ours thin and light | 6 (`b33` stock 0.00 to 0.52, 0.13 to 0.19; `b35`, `b36`, `b37`, `b39`, `b41`) | 1 to 3% | As row 13 | as row 13 | Open |
| 33 | Blue patches and streaks on the ground in ours | 4 (`b22` 0.80 to 1.0, 0.29 to 0.33; `b32` 0.67, 0.19; `b33` 0.55, 0.25; `b36` 0.25 to 0.35, 0.30 and 0.65 to 0.73, 0.40) | under 1% | At `b36` the pick meets ground mesh 727 (`generic_chalky_soil_dry_gravel_01_01`) at -98691.2, 27.1, 10147.0 with no surface nearer; likely sky seen through a gap in the ground, like census row 21. Not traced | ground (`crates/wts-world`) | Open |
| 34 | Dark pits at the verge in ours, flat ground in stock | 3 (`b32` left 0.22 to 0.35, 0.14 to 0.17; `b33`, `b34` right 0.92 to 1.0, 0.20) | 1% | At `b33` the ray passes into the pit and meets shrubs at -98627.2, 27.6, 10151.4; `probe near -98627 10151 20` lists no item. Likely a terrain hole or a missing ground piece. `b32` not picked | ground (`crates/wts-world`) | Open |

Seen but not picked (one pose each, less sure): `b06` a white truck by the storage gate in stock (0.60, 0.17; a
`reefer_cargo2.pmd` model stands at -96133.8, 12739.8); `b07` the far wall tan in ours, grey in stock; `b10` smoke plumes in
ours (0.58, 0.04 and 0.04, 0.04); `b20` three or four power pylons in ours only (0.69 to 0.82, 0.09 to 0.17); `b21` hazard
markers on the guardrail ends in ours (0.55 and 0.67); `b36`, `b37` a red-roofed building at the pylon base in ours (0.80 to
0.87, 0.13); `b40` an extra silo and tanks in ours (0.37 to 0.58, 0.03 to 0.10); `b43` a bright green lawn right of the
crossing in ours (0.65 to 0.75, 0.15 to 0.17).

RE questions from this survey:
1. Which end part does stock draw where a `brd_brk` barrier starts (row 23)?
2. How does stock spawn road events such as the `b24` emergency scene, and can one stand there at load (row 25)?
3. Where do the delineator posts at `b25` to `b31` come from: a road template's side models, their spacing (row 27)?
4. Does stock draw curve `ks_0i001` at -98327, 11539, and if not, what rule hides it (row 28)?
5. What do flags 0x20020 mean on a `traffic.parked.trailer.custom` hookup, and when does stock fill one (row 29)?
6. What share of `traffic.parked.car.common` slots does stock fill, and what does flag 0x100 change (row 30)?

## a02 and a03 rise (7.1 / 7.0 to 8.9 / 9.9), bisected 2026-12-07

Same spots, ours-only, throwaway worktree, stock pictures from hmq. dbe6ea6: a02 7.1, a03 7.0. 90572c2 ("terrain grid of a road side starts after the road edge width", spec terrain-edges 1): a02 8.9, a03 9.9. 71fb307 (before a018234): 8.9 / 9.7. So the leaf dither and billboard cutout (a018234) did not do it, nor the curve plants. In the picture at a03 a flat sky-blue ground hole opens beside the road on the left (about x 0.54 to 0.63, y 0.53 to 0.63 of the frame, the shoulder below the sign post) that dbe6ea6 does not have; the same ground change also shifts the slope edge above it. Owner: the ground worker (`build.rs`, 90572c2). f42b87f (physics) lies between dbe6ea6 and 90572c2 and was not tested alone.
### Stock mirror reference (2026-12-07, run home copied from `ots-control`, game 1.62.2.2s)

Question: does stock show the trailer in the mirrors while backing at about 15 ft? Not answered like for like. The only save with a trailer in a run home is `autosave_job` of the `ots-control` home: a Western Star 57X in the Winnemucca yard with an oversize flatbed (Huge Tires), not the Kenworth W900 and not the Bitumen yard. The rw-run bridge there has no throttle or steering control (`list_controls` lists none, `aforward` is unknown), the engine did not start from the bridge, `goto` does not move the truck and `cheat teleport` is an unknown command, so the truck could not be moved to 15 ft. The picture is the trailer just uncoupled at 0 ft: `A:/dev/world-truck-sim/run/starter-walk/stock-interior-uncoupled-0ft-w57x.jpg`.

What it shows (1280 px preview): the game draws a picture-in-picture rear view at x 1110-1265, y 58-265 (right-hand side, over the windscreen) in which the trailer and its load show; the left mirror glass at x 0-40 is cut off by the frame. Ours has no such picture in the seat view. Whether the picture is a default setting or the owner profile's option (`adj_uimirror`) is not known: the profile in this home may have set it. No renderer defect is written for it until that is checked on a fresh profile.

Needed for a like-for-like picture: a save with a Kenworth W900 and an uncoupled trailer at a yard, plus a driving control in the bridge (throttle and steering axes) or a working teleport command.

### Stock rear picture-in-picture: default or profile option (2026-12-07)

Settled from the config files, no drive. The game's "HUD mirrors" (the UI mirrors, `adj_ui_mirrors` in its texts; the option text says `mirrors_keep_hidden`: "Keeps both HUD mirrors hidden", the checkbox comment says "no popups") are on by default:

| Variable | Fresh generated profiles (`preview_profiles/70726576696577` in vegfix-parity, parity-cams, cr-run/home-stock65; `p2` in exposure-zones, spec-wc2, hookmatch) | ots-control profile now | ots-control profile, older backup |
|---|---|---|---|
| `g_mirrors_keep_hidden` | 0 | 0 | 0 |
| `g_mirrors` | 1 | 1 | 2 |
| `g_mirrors_visibility_setup` | 5 | 5 | 5 |
| `r_deferred_mirrors`, `r_mirror_view_distance` (global `config.cfg`) | 1, 80 | 1, 80 | |

So the picture in the stock interior picture is not a profile option: a fresh profile has the same values.

| # | Stage | Position | Defect | Likely owner |
|---|---|---|---|---|
| 13 | Any seat or chase view | x 1110-1265, y 58-265 of a 1280 picture (a 155 by 207 box, right of the windscreen, under the roof edge) | Stock draws a rear-view picture-in-picture (looks back along the truck's right side; in the saved picture it shows the trailer's side and load, the yard behind and sky). Ours draws none | renderer / HUD (UI mirrors) |

When it shows: seen in two of two stock pictures (the chase picture with the trailer coupled and the seat picture with it just uncoupled), both with the truck stationary and ignition off, so it is not only for reverse or an uncoupled trailer. Whether it shows at speed, with the turn signals, or only in some gears is not known from the file names. RE questions for the spec (wts-re): (1) what `g_mirrors` 0, 1 and 2 mean and what `g_mirrors_visibility_setup` 5 selects; (2) the trigger for the popup and its fade; (3) the picture's camera (position on the truck, yaw out, field of view) and its size in design units; (4) whether the left mirror gets a second box. Not written from the one picture: the camera's numbers.

### HUD mirror built (row 13, 2026-12-07)

`crates/wts-app/src/hud_mirror.rs` from `specs/hud-mirrors.md`: right (passenger) window by default in the seat and outside views at any speed; **F4** steps the mode 1, 2, 3, 0 of the camera class in use (setup value 5 = 0b0101, interior bits 0-1, others bits 2-3); layout 1440 x 900 design space scaled by height/900, right window pinned right, 4-unit inset and frame. At 1280 x 720 the picture is x 1110-1264, y 60-264 (unit test), the same box as the stock shot. The picture is the cab mirror camera of slot 2 (left window: slot 0), read from the renderer's mirror sheet: hooks in `wts-render/src/mirrors.rs` (`mirror_sheet`, `force_mirror_views`) and `overlay.rs` (`add_view`), nothing in `lib.rs` or the shaders. Pictures: `run/starter-walk/hud-mirror-chase.jpg`, `hud-mirror-interior.jpg`.

Placeholders (open in the spec): the HUD view's own FOV, far plane and update rate (here the glass's own: 56 x 71 degrees, 80 m, every frame); the frame tint (here a dark grey; the stock frame looks near black); which picture group (1 x 2 as the shot shows); how the 256 x 512 target fills the 154 x 204 box (the sheet's slot is 384 x 512 px, so no crop or stretch); the key (stock F2 is the city list here). Defects against the stock shot: ours shows a narrower view (the stock one is wider, the truck's wheel is large at its left edge); content at the same place and time was not compared like for like.

## Census rerun with the fresh sky-pinned stills (2026-12-07, main `11bf4cc` plus later merges)

Stills replaced by the coordinator: b12, b12 cab, b05, b20 cab, b43 cab (`.old` copies kept). Run dirs `hmt` (54 chase) and `cabt` (10 cab; ours cab pictures are the earlier `cab3s`, not re-rendered).

| Run | Mean dE | Edges missing % | Edges extra % | dL |
|---|---|---|---|---|
| hm-1207s, old five stills (before curve plants) | 9.6 | 3 | 5 | +2.7 |
| hm-1207s, old five stills, curve plants and detail bit 28 | 9.2 | 3 | 5 | +2.6 |
| **hm-1207s, fresh five stills, current main** | **8.5** | 3 | 5 | +1.6 |
| cab pairs, 10 poses, fresh b12, b20, b43 (was 12.3) | 10.9 | 7 | 7 | |

Poses that moved most: b05 14.9 to 7.3 and b12 21.0 to 9.3 (the old stills were the dark outliers; b05 dL +12.4 to +1.4, b12 dL +18.4 to +4.1). The 54-pose mean drop of 0.7 is nearly all those two. Cab: b12 15.3 and b27 12.3 are the worst; a00 11.4. Row 12 worst-case list should now be read from `hmt.log`.

## Detail vegetation per spec section 10 (BUILDER_VERSION 76)

`detail.rs`: `RATE_DIV` is gone. Plants per m2 = `616 / density^2` (density = the def's value in metres, grass setting 2; a painted cell of two materials takes the share-weighted mean density, spec 10.5); a def without a density takes the global 60; scale is `1 +- N/100` from the model string's `|N` suffix; rotation uniform over a turn. Ours draws random points of the triangle, so counts match stock's lattice and positions do not (stock's scale and rotation use C `rand()` and cannot match either). Not done: the spec's band distances (start raw x 0.01 m, end raw/1000 x 105 m) still use the earlier fit (`edge + raw/10`, start 5 m at the default), the A/B corner-weight blend (10.6), distribution maps (10.8), the lattice walk itself.
Census, same fresh stills, hmt to hmu: mean dE 8.5 to 8.5, edges extra 5 to 4 %. Rows 3 poses b06 7.7, b08 7.7, b10 7.7, b25 8.1, b28 11.1 unchanged to 0.1; b31 10.7 to 10.6, b39 8.9 to 8.8, b40 9.7 to 9.6; row 5 pose a03 6.8 and b20 7.4 unchanged. The b06 picture is visibly the same with three times the old plant rate: the tufts are small and pale, so the rate is not what separates ours from stock there. The bare-verge look at b06 is more likely quads whose material has no def (spec 10.12: `3`, `share_342`, `511`, ...) versus our texture-keyed lookup, or the band start; not tested.

## Detail vegetation, rest of section 10 (BUILDER_VERSION 79)

Each step censused on the fresh stills (54 poses, mean dE; rows 3 and 5 poses). Start (ea79a9a): 8.5; b06 7.7, b08 7.7, b10 7.7, b20 7.4, b25 8.1, b27 9.0, b28 11.1, a03 6.8.
1. Material lookup by terrain material token to `grassdef.<token>` (`share_N` read as `shr_N`), in place of the ground-texture lookup for painted cells (`WTS_DETAIL_LOOKUP=texture` brings the old rule back; `WTS_PROBE_LOOKUP=1` prints the counts). b06 verge (150 m around -96050, 12822), materials of each painted side with a def, texture rule against token rule: `["3","share_342","511"]` 2 against 0; `["share_22","share_342","504","share_137","509","share_74","inv","511"]` 3 against 3; `["252","252","share_137","509"]` 3 against 1; `["252","nv_1","share_29"]` 1 against 1; `["3","share_342","share_570"]` 1 against 0. So the old rule gave plants to `3`, `share_342`, `511` (shared textures with a def) that stock gives none. Census 8.5, b06 7.7 to 7.6, b27 9.0 to 9.1, a03 6.8 to 6.7: no move.
2. Band distances (start raw x 0.01 m, end raw/1000 x 105 m, from the side edge): 8.5, b27 9.2, a03 6.8: no move.
3. Corner-weight blend (bits 8 to 11 are corner flags, not sixteenths; share of A = mean corner weight; B equal to A or without a def drops its points): 8.5, b20 7.5: no move.
4. Distribution maps (`.dmd` byte picks the model, 0 drops the point; map sampled at world x, z, not item-relative): 8.5, b27 9.0: no move (Barstow grounds have maps only for `share_5` wheat).
None of the four moves b06, b08, b10 or b25 by more than 0.1 dE.

b06 verge, left of the road, stock against ours at the pixel level (`hmv2/b06.game.png` and `b06.ours.png`, crop x 0 to 360, y 210 to 360): what stock has that ours lacks. (a) Tuft colour: stock tufts are warm tan to yellow dry grass with a darker brown base, a few grey-white ones; ours are grey-green and paler. (b) Ground: stock sand is pinker and mottled with soft darker patches around the clumps (tuft shadow or terrain texture detail); ours is a flat cream. (c) Edge: stock has no hard grey band between the sand and the lane (the sand fades into the asphalt edge); ours shows a grey strip about 20 px wide along the road edge. (d) Count and size look alike: both have roughly 20 clumps in the crop; ours stand in clearer rows and some are larger. So the plant rate and placement rules no longer separate the two; colour (the tuft texture tint or the leaf shader), the ground texture tone, and the grey shoulder strip (ground worker) do. Not changed.
### HUD mirror: measured numbers applied (row 13, 2026-12-07)

Applied from `specs/hud-mirrors.md` 4 and 6: the HUD view is the cab main-mirror camera (30 x 56.37 degrees, near 0.1 m, far 80 m, 256 x 512 target; lower glass 90 x 90), so the cab glass views changed with it (`mirrors.rs`: was 56 x 71 and 86 x 91). The box shows v 0.15 to 0.85 of the target at full width; frame RGB 78, 97, 128 (measured stock pixel), 3 px at 720p. The FOV, far, tint and group placeholders are gone. Still open: the tonemap on the target, the FOV formula per truck, the key (F4; stock F2 is the city list). Picture: `run/starter-walk/hud-mirror-interior-measured.jpg`. Defect against the stock shot: the spots differ (stock stands at a yard with the trailer's wheel at the picture's left edge; ours on the road with the truck's side out of the picture), so the content was not compared like for like; box and frame position match.

### HUD items that differ from the stock picture, with the RE question each needs (2026-12-07)

Stock `stock-interior-uncoupled-0ft-w57x.jpg` against our `hud-mirror-interior-measured.jpg` (1280 x 720). No spec covers these (hud-mirrors.md and dash-backlight.md are done); positions are of the stock picture.

| # | Position | Stock | Ours | RE question |
|---|---|---|---|---|
| 14 | x 5-305, y 32-115 | Card "Start the ignition / Use <key name> to start the ignition" (title row, grey body, amber icon) | none | Which tutorial and state notices exist, their trigger conditions, texts, card layout (sizes, colours, fade) and where they stack |
| 15 | x 520-760, y 32-88 | Centre card "Ignition off. Press E to turn the ignition on." with an amber underline bar | none (our notices are a plain panel) | Same as 14: centre notice layout, how the bar runs (timer or fixed), how long it stays |
| 16 | x 1045-1270, y 435-505 | Job card above the map: cargo icon and name, weight, pay in amber, destination flag and city, time left | none (money and one bar only) | Which fields the job card shows and from which job values; the formats (lb, $ grouping, h min); when it shows and hides |
| 17 | x 1045-1270, y 465-490 | Row with $ balance and a "/ 7d" earnings figure, then three percent bars (each with its own icon) | balance and one bar | What the 7-day figure counts, and the three bars' meanings and sources (fatigue, damage, cargo?) |
| 18 | x 1060-1270, y 690-705 | Strip under the map: flag, "Fri 3:01 pm PDT: 5 h 21 min: 260 mi" (arrival time, time left, distance) | none | Formula for arrival time and time left (speed used, rest stops) and when the strip shows |
| 19 | x 1115-1215, y 515-530 | Clock reads "Fri 9:40 am PDT" with a time-zone name | "Mon 1:01 pm", no zone | How the zone name is chosen (map position or city), and the day-name source |
| 20 | x 10-130, y 600-705 | Speedometer arc scaled 0-30 at standstill, gear row below with arrows | 0-20 scale | How the dial's full scale is picked (speed limit, truck, units) |

## b06 verge: the three differences traced (2026-12-07, worker ots-slice-census, main `447e0a6` build)
Pose b06, left verge, stock `hmt` against ours `hmu`.
1. **Grey strip (~20 px at the road edge).** Source: the shoulder model's opaque cutout decal piece (`eut2.dif.spec.weight.a.decal.over`, `asphalt_granulated_drk`) covers a strip at the `sh` (1.0 m) edge where our ground starts late; stock draws sand there. Material class: `.a` makes it AlphaTest before the decal check, so the decal is cut, not blended (spec yard-rows-14-17 section 2 says `decal.over` blends by texture alpha, no cut). Experiment: ground_decal before alpha_test in `material.rs::class()` blends it correctly but exposes a ground gap (sky blue) and the census gets worse (8.5 to 8.9). So the real defect is the missing ground strip in the terrain-item builder / `sidewalk.rs` (terrain-edges.md: the grid starts at road edge plus edge-model width). For renderer2 / ground owner; not edited here.
2. **Tuft tint.** The detail defs read for b06 (`shr_22` grass_green_medium, `shr_137` tundra moss, `shr_74` shrub clusters, `shr_29` grass_semigreen) are plain `eut2.leaves` plants whose colour is the model texture times the instance vertex colour (spec 10.9: the interpolated ground vertex colour; palette = QuadInfo `colors`, the same palette `terrain::keyed` uses for the ground, b06 verge `0x00cacaec` = pink). We draw plants with NO ground tint. Test: tinting each plant with its ground batch's `#rrggbb` (palette multiply) made the tufts darker and greyer, census 8.5 to 8.9 (b06 7.6 to 7.9, b25 8.1 to 9.0), reverted. Stock tufts are bright golden yellow, so a plain rgb multiply is wrong. `effects/leaves.md` 5 says albedo = B.rgb x diffuse x 2(r, r, r): vertex RED only, as a grey shade. **RE question:** for `eut2.leaves.detveg` / `.detmdl` (detail plants), how does the per-instance colour (ground palette colour) enter the pixel colour: rgb multiply, red only as a grey shade (x2?), or recolor_* lab-space (`.recolored`)? Give the formula and whether the model's own vertex colour (mask.r) is also read.
3. **Ground tone (sand pinker and mottled in stock, flat cream in ours).** Ours picks `ca_sand_height.mat` (base `ca_sand.tobj`, nmap, heightmap). The mottling around clumps is not a second texture layer we skip by data (the .mat names one base, one nmap, one height); it is either the heightmap/parallax term (`effects/heightmap.md`, shader) or the tuft shadow/AO under the sprites. Pink: the palette colour above is applied to the ground key by `terrain::keyed`; not re-measured numerically here. For renderer2: compare the sand's pixel mean at b06 (stock vs ours) after the road/terrain draw-order change. **RE question:** does the stock terrain pixel shader multiply the palette colour in sRGB or linear, and is the detail texture (`texture_det` / height layer) scaled by distance? No number was fitted.
### HUD rows 19, 20 and the mirror frame (specs/hud-driving.md, 2026-12-07)

Row 20 fixed: dial full scale = rpm limit rounded up to the next 1000 (`rpm_dial_scale`; W900 2000 gives 0-20, a 2080-2200 limit gives 0-30; test). Row 19: the clock shows the zone abbreviation of the state under the truck ("Mon 1:01 pm PDT" in Barstow; `zone_names` reads `time_zone_name` of `def/country/*`); weekday was already (minutes/1440) mod 7 from Monday. Mirror frame colour is `clr_mirror_frame` BF191817 (near-black, 75% alpha); the 78, 97, 128 was that over the scene. Picture: `run/starter-walk/hud-driving-1-3.jpg`.
Placeholders (spec Open): the zone text comes from the key name (`@@tz_pdt@@` gives PDT), not the locale file; the zone offset is not added to the clock (what base time the game clock is stays open); `secondary_time_zone_area` overrides and the summer-time switch are not read; `g_time_zones` is taken as on.

### HUD rows 16-18: job card, 7-day earnings, damage bars, arrival strip (specs/hud-driving.md, 2026-12-07)
Built in `ui/adviser.rs`, `ui/status.rs`, `ui/route.rs`, `freight.rs`. Checked in a hidden job run against the stock shot: card (icon, name, mass, amber pay, destination, time left), three damage bars (truck, trailer, cargo, shown with a job on), strip "Mon 1:48 pm PDT: 47 min: 30 mi".
Placeholders (the spec's Open section): ETA speed basis; mass rounding; late colours and thresholds; amber hold time; damage aggregate; cargo name prettifier and zone text from the key name (locale names); 7-day earnings is a session total (stock keeps a per-day profit log); time left uses the route ETA (no deadline exists); zone offset not added to the clock; `secondary_time_zone_area` overrides and summer-time rule not read.
Defect: the finances row shows "$0" and no "/ 7d" string when the total is zero (not checked with a nonzero total in a picture).

### HUD rows 14-15: notice cards (specs/hud-driving.md section 1, 2026-12-07)
Built in `hud_notice.rs` (hook: 2 lines in `hud.rs`, `hud_notice::job` from the advisor). Left tutorial card "Start the ignition" (376 x 180, title strip, amber icon, body, 2 px bar on the seam), centre card "Engine off. / Press E to start the engine." with the amber 4 px line. Trigger: engine off (card shows while it is off); the hint also needs a job and shows once, lingers 5 s after the engine starts. `OTS_NOTICE_TEST=1` forces the engine-off state for pictures; `OTS_HINTS=0` and `OTS_NOTICES=0` are the two cvars.
Placeholders: fade 0.25 s in and 0.5 s out; bar fills over the 5 s linger (direction open); no priority queue (one kind); the key letter is our engine key, not looked up; texts written in English here, not read from the locale files; the hint icon is an amber square with "i" (real icon is a texture); colours of the two fills estimated; both cards show together as in the stock shot although the spec says a persistent notice blocks hints; the ignition and engine families, damage hint and other hints are not built (we have no separate ignition).
Defect: not compared pixel by pixel with the stock shot; the body text and title sizes use our two faces, not the stock title font.

## Worst census poses b28, b31, b29, b16, b17 (2026-12-07, ours `hmu` = main `447e0a6`, stock `hmt`; positions are x, y of the picture, 0 to 1)
Tone first (census `score.json`): ours is lighter than stock (dL +3.3 b28, +1.2 b31, +8.0 b29, +4.5 b16, +4.6 b17) and less red (da -1.6 to -2.4), edges extra 3 to 9 %, missing 2 to 8 %. Row-wide; not a placement matter.
| # | Defect | Poses and position | Source (traced with `ots pick`, `WTS_PROBE_VEG`) | Owner |
|---|---|---|---|---|
| 1 | Large dark-green shrub with hard card edges (two crossing planes visible) on the right shoulder, stock has bare gravel | b28 0.80 to 1.00, 0.70 to 0.82 | Tree set `ut_13` (road item `53d570942c1a0000` side 1, band 0 to 300 m, density 500): model `tamarisk_dry_ut.pmd`, mesh 333, effect `eut2.leaves.shadow.rfx`, hit at 7.0 m, y 27.1 on a shoulder at 24.5. Placed as spec section 7 says; stock draws none there. Card edges drawn solid: leaves shader | RE question 1; shader to renderer2 |
| 2 | Pale slabs on the asphalt and shoulder (rectangles) | b28 0.10 to 0.25, 0.68 to 0.75; b16 0.62, 0.55 (ours panel) and 0.12, 0.31; b29 0.20, 0.35 | `eut2.dif.spec.weight.a.decal.over` on `asphalt_granulated_drk.tobj` (mesh 2319) and `decal_ground_01.tobj` (mesh 799 submesh 2): the opaque cutout decal, same cause as b06 strip (row above). Blending it (hmw1) raises dE at all five poses (+0.2 to +0.9), because it exposes a ground gap | material class: `crates/wts-formats/src/material.rs`; the gap: terrain builder (renderer2) |
| 3 | Blue dotted line along the right shoulder edge | b16, b17 0.80 to 1.00, 0.82 to 0.95 (ours panel); b31 0.52 to 0.70, 0.62 | Sky through a seam between ground pieces: picks at the line hit only one ground piece (`sand_stones_grass_semigreen_01_w_tg0_height.mat`, mesh 1305/1314) with no second surface | terrain builder seam (renderer2) |
| 4 | Hills behind the road bare, stock has dense shrub dots | b16, b17 0.0 to 0.85, 0.08 to 0.25; b29 right horizon | Picks at 190 to 570 m hit ground only (`ca_sand_height`, `ut_stones_sharp_height`, `sand_stones_shrubs_semidry_01`). Our shrubs end where the item sets end: terrain item `5371f031121a0c49` sets `id_04`, `tx_03` run 0 to 200 m but the side is 50 m wide, so nothing grows past ~50 m | RE question 2 |
| 5 | Dark polygon shadows on far hills | b16 0.35 to 0.45, 0.06 to 0.10; b17 0.30 to 0.40; b31 0.50, 0.55; b28 | Terrain shadow of the far hill, hard-edged; stock hill is smooth | renderer2 (shadow) |
| 6 | Right verge shrubs: ours dense pale grey-green, stock fewer and orange-brown | b29 0.70 to 1.00, 0.10 to 0.25 | Colour of the shrub models plus the tint question (RE question in the b06 section); count not checked | spec agent answer, then detail/veg |
| 7 | Left shrub mass lower with a dark arrow-shaped hole; right verge dark brown bushes where stock has pale tall grass | b31 0.05 to 0.35, 0.55 to 0.70; right 0.55 to 1.00, 0.20 to 0.40 | Not traced to a source | open |
| 8 | Overpass at the horizon missing in stock, drawn in ours | b29 0.37 to 0.50, 0.08 | Not traced | open |
RE question 1: stock draws no `ut_13` tamarisk within 15 m of the right edge at b28 although road item `53d570942c1a0000` side 1 lists it with band 0 to 300 m. Is there a rule that drops it (ground-mesh clip, slope, per-item flag, minimum size) and which?
RE question 2: what grows shrub dots on hills 150 to 500 m from the road in stock (tree sets of a wide terrain item, such as b28's side width 300 item `581f93de3ba40001`, detail vegetation with the 210 m terrain band, or far models)? Give item kind, set and distance rule.
No data or placement fix was made: every placement matches the specs read so far, and the rest is shader or terrain-builder.
### Starter job walk-through, third visit (2026-12-07, main `fb175fe` with the yards collision `bf8cb18`)

Run: `ots play --spot barstow --menu-script 9 --seed 1 --seconds 540 --size 1280x720 --hidden --mute` (pictures and log in `A:/dev/world-truck-sim/run/walk2/`). Stages 5 to 7 still not reached.

| # | Stage | Position | Defect | Likely owner |
|---|---|---|---|---|
| 13 | 3-4, yard drive then backing, 105 to 235 s | -95871.9, 26.9, 13121.3 (about 20 m east of the trailer at -95892.5, 13115.0, 1.1 m beside its axis at the stop in front) | No fall-through now. The scripted drive pulls forward past the trailer's place to z 13100, backs with steer +0.72, throttle 0.40, and stops at 0 mph from 160 s on, in reverse, 20 m from the trailer; it holds full lock and throttle for 75 s and never couples (the run's FAILs: not coupled, 27.4 m from the lane, stood still 37.8 s). Something stops the reverse (a yard collision wall, or the script's backing path crossing it); not told apart | yard collision (`bf8cb18`) or the job-menu script's backing |

## The three untraced defects, and a census on main `96da54b` (2026-12-07)
- **b31 dark arrow-shaped polygon in the left shrub mass** (ours 0.10 to 0.19, 0.12 to 0.16 of the pose; full-res px 140, 268): a `coyote_brush_dry` card, model mesh 203, effect `eut2.leaves.tsnmapcalc.shadow.rfx`, vertex colour (0.50, 0.00, 0.66, alpha 0): the packed-mode value with a zero green channel draws the card dark. Shader / vertex-colour decode (`leaves-vertex-colour.md`) -> renderer2. Not a hole: the card is drawn, only dark.
- **b29 "overpass" at the horizon** (px 860, 119): not an object. The first hit is a pale `wa_sand_gravel_height.mat` ground patch 147 m out, with a dark shadow beside it; stock shows sand there. Ground tone / shadow, same family as the b06 ground-tone finding. Behind it a `bush_dry` model row (mesh 238), as stock.
- **b29 right-verge shrub colour** (px 1600, 320): detail sprites of the `shrub_3` family (`shrubs_3.tobj`, effect `eut2.leaves(.shadow).rfx`), whose per-model material diffuse reads (0.47, 0.60, 0.51) green-grey against warm variants (0.95, 0.88, 0.84); the draw is pale grey-green where stock is orange-brown. Same open question as the b06 tint (RE question in that section: how detail plants take instance colour).
- **Census on current main** (`96da54b`, stock stills `hmt`; run `A:/dev/wts-parity/slice/hmy`): mean dE 8.7 (8.5 at `447e0a6`). Worst five: b28 11.8, b31 11.1, b29 11.1, b16 11.1, b17 10.9. Rows 3 and 5: b06 8.0, b08 8.1, b10 8.1, b25 8.8, b27 9.4, a03 6.8, b20 7.7. Every change since `447e0a6` is outside this branch's files.
### HUD finances row and stock stills for the notice cards (2026-12-07)
Fixed: the money row showed only the balance. The game's `txt.adviser.finances` text is split over two lines in the file and our parser keeps the first; the right string (`%1`, one pixel lower, right aligned) is now added in `ui/adviser.rs`. It reads "/ 7d: $0" at zero.
Stock still (rw-runner, preview save of the usa map, `run/jobmenu/stock1.jpg`, `stock2.jpg`): the stock row shows only "EUR 500,000" with no right string and one damage group (truck 0%, no job) — the preview has no profit log, so whether stock hides the right string at zero or only in a preview save is not known; a career profile is needed. The notice cards could not be forced: no ignition or engine-off card appears in the preview save (engine disabled, key pressed once), and the profile at `run/home-ingame` has no saves. Cards stay unverified against stock until the owner's Barstow profile appears.
Hand-driving stages 5-7: `ots play` has no input bus or key script (only `ots fly --bus`), and the hidden window takes no outside keys, so a person-style drive needs a new input-script option. Not built; not asked for as code.

## Hill shrubs at b16/b17: plants were buried under the ground (2026-12-07, spec world-content-2 section 18)
Overlay: our `id_04` and `tx_03` positions (`WTS_PROBE_VEG` now prints the height; `ots pick --marks FILE` projects "x,y,z" lines to picture pixels; `ots pick --ground FILE` prints the ground surface heights under each point) on the stock still showed our plants fall on the hill where stock has its dots, but the ours render drew almost none. Ground check on 805 of the 3222 plants within 500 m at b16: 632 lay below the ground, median 9.7 m, worst 37 m (a pick at a plant at 268 m hit the ground 4.8 m in front of it). Cause: `place_band` took each grid vertex at the road centre height (curve point plus a flat offset), ignoring the profile height across the side and the stored moved vertices, which the ground mesh has. Spec yard-rows-14-17 7.1: plant y is the barycentric height of the terrain grid's own vertices. Fix: `vegetation.rs` builds the grid as `build::terrain_strip` does (row frames, `terrain::height` with the profile coefficient and the previous cross-section, stored offsets with the `MOVED_LIMIT` rule). BUILDER_VERSION bumped. After: 3 of 890 below ground, none floating.
Census (hmz against hmy, same stills): mean dE 8.7 to 8.6; b06 8.0 to 7.2, b04 -0.7, b05 -0.9, b16 11.1 to 10.8, b17 10.9 to 10.5, b31 11.1 to 10.8, 20 poses better by 0.2 or more, a09 worse by 0.2, b28 11.8 to 12.0, b29 11.1 to 11.2.
Count and scale against section 18: scale `id_04` 0.8 to 1.2 (probe 0.85 to 1.19), `tx_03` fixed 0.6 (probe 0.60): as stated. Count: 616 per cell side squared (cell 400 m and 500 m) as stated, 3562 placed within 500 m of b16; stock still shows about twice as many dots, each smaller. No count or scale rule is stated, so nothing was changed there; the spec agent's executable reading decides. Road-side items (`53d5a4f2c81a0001`) still take `base` as the template half width and no previous cross-section; section 18.1 candidate 2.
### Hand input in the pick-up yard (2026-12-07, main `fb175fe` + `bf8cb18`)
No new input option was needed: `OTS_KEYS` (`controls.rs`, docs/controls.md) already sends timed key presses through the keyboard path, so `OTS_KEYS="2:KeyW:6,9:KeyS:3,14:KeyT,16:KeyW:3,20:KeyS:9,31:KeyT" ots play --job 9 --seed 1 --city barstow --seconds 40 --hidden --mute` is a hand drive (no scripted driver). Result: coupled at the start; W drove 25 m out, T uncoupled at -95885.8, 13089.7, W pulled forward, S (brake, then reverse at standstill) backed up, T coupled again with the fifth wheel 0.00 m from the kingpin. No wall, drop or fall-through on that straight line.
Not done: the whole route by hand (stages 5 to 7). `--job 9` starts the truck facing away from the route (south, the lane starts north at -95874.5, 13148.8), so a person must turn round first; with D held for 7 s (`2:KeyW:14,2:KeyD:7`) the truck ended at about -95877, 13114 facing the office building with the trailer folded across it, picture `A:/dev/world-truck-sim/run/hand/p0.jpg`. Finding the turn needs a closed loop (position and heading back from the run); the key list is open loop. The scripted driver from the same start (`--script`) fails at -95871.6, 13105.7 in its Leave leg ("stands against something"): defect 13's owner (yards).

## Census regression bisect (2026-12-07, full 54-pose census per commit, clean worktree builds)

Mean `.de` per commit: 3ae8ffc 8.43, f745424 8.50, 6eac015 8.75, a7603be 8.75, 342f9bd 8.52 (detail vegetation branch, no leaf commits),
447e0a6 8.86, bf8cb18 8.85, 7dd0c46 8.69, bf2e814 8.73, 6fc531a 8.73, 96da54b 8.72. (7dd0c46 had 49 of 54 poses; the rest ran later.)
- **Culprit: 6eac015** "leaves: forward-lit cards take the camera-facing normal" (+0.25 mean; 42 of 54 poses worse): b38 +2.1, b30 +1.1, b13 +0.9, b12 +0.8, b14 +0.7;
  worst-five b28 +0.3, b16 +0.4, b29 +0.5, b31 +0.3. Picture `A:/dev/wts-parity/slice/bisect_pics/b38_before_after_stock.jpg` (left 3ae8ffc, middle 6eac015, right stock):
  shrubs turn dark green, stock is pale yellow-green. a7603be changed nothing further (0.0).
- f745424 (decal.over ignores vertex colour): a05 +3.7 only (a05 14.3), mean +0.07. 7dd0c46 (decal.over reads vertex rgb x2 and alpha) takes a05 back to 7.9: net good.
- 342f9bd to 447e0a6 (detail vegetation merged with the leaf commits): +0.11 (b26 +0.8, b25 +0.6, b28 +0.4, b38 -0.7).
- 447e0a6 to 96da54b (bf8cb18, 7dd0c46, bf2e814, 6fc531a, 96da54b): mean 8.86 to 8.72, all from a05 (14.3 to 7.9); no other pose moves more than 0.2. bf2e814, 6fc531a and 96da54b change nothing in the census.
- The "8.5" baseline was the build before f745424 and 6eac015 (hmu 8.50). Nothing was reverted.

## Vegetation against spec 18.4 (2026-12-07)
1. Spheres: before, one global list of every item's spheres with local centres used as world positions, so none ever matched. Now per item (own list only, first match in list order, edge inclusive,
   kind 1 removes, kinds 2/3 force low/hi), centre + node 0 position. The origin is not named by the spec: the one item with spheres near b28 (uid 5371f030eb1a0d81, 1 sphere r 5 kind 1) fits its bounds with node 0 (y and x inside, z 4.7 m past the max) and with the bounds' minimum corner (all inside); RE question below. Curve items grow plants without spheres (inclusion mode with flag bit 8 is not parsed, not checked).
2. Cell side, 616 points, no thinning, scale byte x127.5 (max 2.0), hi/low fixed at build time from the edge-midpoint distance: already as the spec says.
3. Leaves fade (240 m full, gone by 300 m) is in `fx_veg.glsl`; no plant past 300 m is drawn by us except through that fade.
4. Road-side grid start: the plants started at the template reach only; the ground grid starts at the template's solid edge plus the road edge width (`sh` 1.0 m, terrain-edges 1). The plants now use the same start (`road_start`, same helper `edge_width_pair` as the ground build). Census 8.6 unchanged (no pose moves 0.1); b28 stays 12.0, so the missing plants at the b28 shoulder are not explained by the start or the spheres.
5. Side-grid per-vertex `offsets`: applied (since 861657b) as the ground build does, with `MOVED_LIMIT`.
RE question: which origin does an item's `vegetation_spheres` centre add (node 0 position, bounding-box minimum, other)?
## Renderer round 5 (2026-12-07, branch `claude/ots-renderer5`; census = `ots parity --cameras slice-cameras.json` on `hm.spots.json`, stills `slice/<id>.hms.png`, runs `A:/dev/wts-parity/slice/r5base`, `r5a` to `r5d`)
| Change | Mean dE of 54 | Poses | Verdict |
|---|---|---|---|
| Baseline (main `f648999`) | 8.539 | b06 7.4, b29 11.1, b31 10.7 | - |
| Tuft palette tint (spec yard-rows-14-17 11.1 to 11.5): `far_color` bytes x mesh byte 128, shader 4 x I x V.r | 9.8 | b06 7.9, b29 15.3, b31 13.2 | Not default. `WTS_TUFT_TINT=1` turns it on. Tufts draw about five times darker than stock (b29 verge shrubs dark brown, stock orange-brown). `far_color` of the Barstow grounds is 0.17 to 0.31 per channel, which is the linear value of a mid grey byte; read as plain floats into the byte the tint ends near 0.1. |
| Leaves shadow pass as effects/leaves.md 6 (vertices with fade-in or packed shadow-off dropped; a pixel casts only if mask alpha >= sat((0.5 N.toSun + 0.5)^2 + 0.001)) | 8.461 | b06 7.3, b29 11.1, b31 10.6; a01 8.5 to 7.6, a04 9.3 to 8.4, b28 11.8 to 11.3 | Landed. |
| `decal.over` with `.a` blended (spec decal.md 2.2, 3) | 8.469 (+0.008) | b05 -0.3, b07 +0.4, b10 +0.4, b28 +0.2 | Not landed: spec-correct but the mean does not fall; it exposes ground gaps (item below). Patch kept as one line in `MaterialInfo::class`: test `decal` and `over` before the `a` alpha-test rule. |
| Single-layer ground height bump (effects/heightmap.md 6, eps = tile / texture size) | 11.009 | every pose darker, b31 19.2 | Rejected: with `heightmap_world_to_uv_scale` taken as the 8 m tile the normals are near horizontal and the albedo darkens by sat(0.4 z + 0.6) to nearly 0.6. The attribute is not in the `.mat` (`heightmap_height_range`, `texgen_0_gen`, `far_color` are). |
Findings:
- **b31 dark arrow**: not vertex colour. The colour path already follows leaves.md 5 (`c.rgb *= 2 V.r`, only red). Debug view `WTS_DEBUG=4` (shadow factor) shows the arrow is a sun shadow on the shrub cards, cast by cards that stock drops from its shadow pass (fade-in vertices, thin mask alpha). Fixed by the shadow rule above.
- **Ground effect tile**: `build::ground_uv` tiles every ground at 8 m; `.mat` `texgen_0_gen` is 8 for the grounds read here, but other ground materials carry other values (spec tg0.md). Not checked how many.
- **b12 "hole" at 1920 px x 130 to 240, y 480 to 525**: the blue line along the shoulder edge, same as rows 3 and 5 of the census table. `ots pick` at the line hits one surface only (generated mesh 1203 submesh 3, `ca_sand_height`, 16.7 m, -97675.8, 26.9, 12739.0); `probe cover` there lists road `5371f031b49a0c30` (us_tmpl12, 6.5 m left of its axis, side terrain 7.1 m wide). So the seam is the outer edge of the road's side terrain: a crack, not a missing item.
- **b06 gap near -96049, 28.6, 12815.5**: `probe cover` lists terrain `5371f0330d9a0f4c` (ends there, left side width 0), prefab `2o07j` node 1 at -96052.3, 12824.1 (ground 6.6 m, 9.2 m away) and prefab `2o056` node 0. The terrain item `5371f031...` (right side 50 m) starts at 12811.2 and the road `us_tmpl12` at 12824.1: the strip between z 12811 and 12824 is covered by the prefab ground and the road's side only. Not traced to the two meshes 1534 and 2508.

### Starter job by hand, closed loop (2026-12-07, main with `e3536f5`; `OTS_DRIVE_PORT`, docs/controls.md)
Driven by `handdrive` from the job start (coupled, facing away from the route): three-point turn in the lot, out the gate at 61 s, then the route at 9 m/s to 2340 of 2383 m (373 s), pictures in `A:/dev/world-truck-sim/run/hand/` (`s1.jpg` yard, `s2.jpg` stop). The yard can be left and the road driven by a person without a wall where the road is. Stages 6 and 7 (park and deliver) were not reached.
| # | Stage | Position | Defect | Likely owner |
|---|---|---|---|---|
| 14 | 3, leaving the lot | -95879.6 to -95877.1, 13126.5 (a traffic cone and two barrels, `barrel_01`, `barrel_03`, Sign items) | Solid: the truck and trailer stand against them at z 13121.7 on the straight way to the gate; they must be driven round (6 m gap to the building). Whether stock cones and barrels are solid is not verified (a cone usually tips over) | collision (yard props) |
| 15 | 5, last 187 m of the route | -96618.2, 11819.4 (route point -96616.8, 11816.2 on to -96487.2, 11860.5) | The route's last stretch runs into a roadwork zone ("PAVEMENT ENDS", portable barriers at -96613.3, 11821.5 and -96609.5, 11810.1, orange mesh fence along it): the truck stops there with the trailer folded 39 degrees (th 117, truck h 78) and cannot go on. Whether stock routes through the work zone or the fence is solid in stock is not verified. HUD there reads "4 min, 2 mi" left | collision (roadwork props) or route (lane choice) |
Also: the card says 29.6 mi while the route is 2.38 km (it was so before; the HUD strip reads "47 min: 30 mi" at the start and "2 mi" near the end of a 1.5 mi drive).

## Roadwork stop at -96618.2, 11819.4 (2026-12-08, jobmenu)
- Stock (rw-runner, cheat teleport): the yard cone and barrel set at -95878, 13126 is solid; the roadwork pavement is open with orange fence along both edges only (spec world-content-2.md 22.3: these Sign props are solid and dynamic, mass 50 and 100, so stock pushes them aside; we have them static, not built).
- Spec 22.1: the planner refuses hidden and secret roads and prefabs (item bit 25 and 16 roads, bit 17 and 5 prefabs). wts-nav now sets `eflag::HIDDEN` on those lanes and the route search skips them (nav cache format 4). The Bitumen route did not change (2.38 km, 102 lanes): it does not use the hidden dirt roads, it goes through the junction prefab us_23n.
- Ours still stops there at heading 78 deg with the trailer 39 deg off, throttle on. Collision lines show green on the PAVEMENT ENDS sign pole (-96615.8, 11822.8) beside the front-right of the cab and nothing across the lane; likely cause: that solid sign as an immovable wall where stock's is a free body. Not proven; stages 6 and 7 not reached.
