# Parity defect census, ETS2 (2026-12-06)

Ours against stock Euro Truck Simulator 2 at thirteen spots. Engine: main at `e67c374`, release
build. No engine code was changed. The ATS census this follows is `docs/parity-defects.md`
(branch `claude/ots-parity-census`); "ATS row N" below means row N of its ranked list.

## How it was made

- Spot list: `A:/dev/wts-parity/census-ets2/spots.json`, same format, camera and masks as the ATS
  set (`docs/parity-set.md`), map `europe`, clock 1:00 pm, fair weather, traffic off, 1920x1080.
- Candidates: `spot_find` (`wts-lab-ideas` example) over the Rhine-Ruhr box and the Innsbruck
  box; each pick was moved onto a lane with `wts-nav route` (it prints the lane point nearest a
  position; a second point 60 m on gives the heading). `duisburg` and `dusseldorf` are the poses
  `ots play --city` prints.
- Stock pictures: `wts-baseline shots` through `rw-run`, muted, home under
  `run/ets2census/shots`. Two things the tool does not do for ETS2 yet, worked around without a
  code change: the game folder went in through `ROADWRIGHT_GAME_DIR`, and the screenshot folder
  (fixed to the ATS name in `shots.rs:350`) was a directory junction to the ETS2 one. The start
  mod is the stock `/map/europe.mbd` copied to `run/ets2census/start-mod` (outside git).
- Ours: `ots parity --ours-only --game <ETS2> --map europe` over the same file (world cache
  `A:/dev/cache/wts-world-ets2census`), and `ots play --city` with the cooked store
  (`wts-cook-ets2-3002-ets2drive`) at Duisburg and Dusseldorf.
- Causes: `ots pick` on the faulty pixel (digest `pick/digest.txt`, full records beside it), one
  `ots probe near`, then the code. A cause marked **not traced** has the surface named and
  nothing more.

Pixel positions are in the 1280 by 720 preview of our picture. "Share" is the part of the frame
outside the masked truck and HUD, by eye.

## The spots

| Id | Covers | Where | Position x, y, z |
|---|---|---|---|
| `duisburg` | city edge, dual carriageway | Duisburg play start | -13889.9, 59.3, -6451.9 |
| `dusseldorf` | city slip road | Dusseldorf play start | -13546.1, 52.4, -4553.5 |
| `koln_city` | city street with tram track | Koln | -12495.6, 51.7, -2415.0 |
| `motorway` | motorway | east of Duisburg, under a rail viaduct | -12726.6, 51.2, -6847.6 |
| `motorway_bridge` | motorway bridge with a sign gantry | cable-stayed bridge west of Duisburg | -15312.7, 52.8, -7971.5 |
| `rest_area` | rest area | motorway parking west of Duisburg | -15005.6, 54.3, -6308.0 |
| `innsbruck_street` | city under a mountain | Innsbruck shopping street | 2816.0, 8.7, 19799.6 |
| `koln_bridge` | bridge over water | Koln Rhine bridge with tram track | -13004.2, 50.0, -2462.2 |
| `yard` | industrial yard | Duisburg container port road | -13877.8, 43.5, -7500.2 |
| `roundabout` | roundabout approach | Duisburg, river bridge behind | -13876.6, 51.0, -6851.6 |
| `country` | country road | two-lane road west of Innsbruck, uphill | 319.3, 141.9, 18589.1 |
| `tunnel` | tunnel portal | Innsbruck underpass, portal 50 m ahead | 3068.5, 10.0, 19695.4 |
| `long_view` | long view | same mountain road, downhill to a village | 320.3, 141.8, 18585.7 |

Spots that were tried and renamed: the first `tunnel` pose showed a street with no portal (now
`innsbruck_street`), the first `country` pose was a parking lot (now `rest_area`), the first
`interchange` pose was on a bridge (now `motorway_bridge`). The first stock picture at `yard`
was the loading screen (taken right after a 1.5 km teleport) and was taken again as the first
spot of a launch.

## Where the pictures are

All under `A:/dev/wts-parity/census-ets2/`:

- `set/<id>.game.png`, `.game.json`, `.ours.png`, `.side.png`, `.score.json`: full size
- `preview/<id>.side.jpg` (stock left, ours right), `preview/<id>.game.jpg`, `preview/<id>.ours.jpg`: 1280 px
- `crops/`: `rest-road.jpg`, `motorway-trunks.jpg`, `bridge-dashes.jpg`, `roundabout-hedge.jpg`,
  `koln-wires.jpg`, `tunnel-holes.jpg`, `dus-strip.jpg` (cut from our full-size pictures)
- `play/duisburg-chase.jpg`, `play/dusseldorf-chase.jpg`: `ots play` from the cooked store
- `pick/digest.txt`, `pick/<id>.txt`; `scores.md`; `log/`
- `preview/interchange.*` are left over from before the rename; ignore them.

## Scores

| Spot | dE all | sky | road | stops | edges missing % | edges extra % | shift px |
|---|---|---|---|---|---|---|---|
| `duisburg` | 38.9 | 39.8 | 30.3 | +2.63 | 20 | 33 | 0,-36 |
| `dusseldorf` | 23.3 | 23.0 | 12.6 | +0.85 | 8 | 13 | 4,0 |
| `koln_city` | 20.3 | 9.8 | 4.5 | -0.20 | 20 | 19 | 4,-12 |
| `motorway` | 21.8 | 11.9 | 16.6 | +0.57 | 12 | 22 | -4,-12 |
| `motorway_bridge` | 25.2 | 18.7 | 17.6 | +0.93 | 13 | 23 | 0,-4 |
| `rest_area` | 26.6 | 11.8 | 16.9 | +0.34 | 24 | 9 | 0,0 |
| `innsbruck_street` | 27.5 | 60.4 | 26.6 | -1.62 | 37 | 24 | 4,-4 |
| `koln_bridge` | 18.8 | 9.8 | 4.9 | +0.14 | 20 | 30 | 24,-8 |
| `yard` | 32.9 | 37.3 | 45.8 | +2.05 | 19 | 37 | 0,-20 |
| `roundabout` | 30.1 | 34.4 | 15.5 | +1.46 | 9 | 18 | 0,0 |
| `country` | 14.7 | 15.4 | 4.3 | -0.06 | 9 | 6 | 0,0 |
| `tunnel` | 35.5 | 28.0 | 36.0 | -2.37 | 52 | 43 | -4,-8 |
| `long_view` | 23.6 | 10.9 | 23.0 | +0.82 | 8 | 40 | 4,0 |
| **mean of 13** | 26.1 | 23.9 | 19.6 | +0.43 | 19 | 24 | |

The ATS set stands at 21.0 over its fourteen. The sky and road boxes are the two generic ones of
the spot file; no terrain, vegetation or building boxes were drawn for ETS2.

## Ranked list across all spots

Most visible first. One row is one cause. "ATS" says whether the ATS census has the same cause.

| # | Defect | Spots | Cause | Size | ATS | Evidence picture |
|---|---|---|---|---|---|---|
| 1 | Tree walls missing: stock has a closed wall of trees beside the road, ours has open grass with a few single trees, and the city behind shows through | `duisburg`, `dusseldorf`, `rest_area`, `long_view` (forest on the left hill), lightly `motorway`, `roundabout` | The ground there is plain terrain (`grass_green_balt.tobj`, `grass_dense1_balt.tobj`, generated meshes) with no tree on the ray. `ots probe near` at Duisburg lists terrain items and single tree models (`linden1_balt`, `fir_tall1`, `young_trees_group_birch_01`) but no model that would make a wall, so the wall comes from the plant belts of the road and terrain items. Which field is not placed, or placed too thin, is **not traced**. Crate: `wts-world` (plants on roads and terrain). | 30 to 45% of the frame at `duisburg` and `dusseldorf`; it also raises exposure there (row 4) | Same family as ATS row 8, far larger here | `preview/duisburg.side.jpg`, `preview/dusseldorf.side.jpg`, `play/duisburg-chase.jpg` |
| 2 | Whole scene 1.6 to 2.4 stops too dark; black mountain where the sky should be | `innsbruck_street`, `tunnel` | A hill model overhead: `/model2/rock/hills/mountains1.tobj` is the first surface on a sky ray, at 143.6 m (`innsbruck_street`, pixel 720,40) and 85.7 m (`tunnel`, pixel 240,80). Stock shows blue sky and a sunlit street. The sun-shadow term was not rendered on its own here, so "the hill shades the scene" is taken from the ATS finding with the same model class. | 100% of the frame at both | Same as ATS rows 1 and 5 (`mountains1_semidry` there) | `preview/innsbruck_street.side.jpg`, `preview/tunnel.side.jpg` |
| 3 | Road drawn white with a cloud pattern | `rest_area` | Generated mesh 1620 with `/material/special/placeholder_01.tobj`, effect `eut2.dif.spec.shadow`, lies 0.1 m over the lot's real ground (`asphalt_parklot_base_dirt.tobj`). A stand-in material that stock does not show. The swap in `wts-world/src/build.rs:455` knows `ter_trans_placeholder` only. | 35% of the frame, the lane the truck stands on | New to ETS2 (same family as ATS row 7, another placeholder name) | `crops/rest-road.jpg`, `preview/rest_area.side.jpg` |
| 4 | Picture 0.8 to 2.6 stops too bright, road pale | `duisburg`, `yard`, `roundabout`, `motorway_bridge`, `dusseldorf`, `long_view` | Not a cause of its own at `duisburg`, `dusseldorf`, `roundabout`: the dark tree walls of row 1 are missing, so the frame is mostly sky and grass. At `yard` the stock sky is dark gray (the weather had not cleared in that launch), so its +2.05 is not a fair number. `motorway_bridge` and `long_view` have no missing trees near the camera and are still +0.9 and +0.8: **not traced**. | whole frame | Same as ATS row 16 | `preview/yard.side.jpg`, `preview/motorway_bridge.side.jpg` |
| 5 | Sky-blue patches and strips in the ground | `tunnel`, `koln_city`, `dusseldorf`, `duisburg` (play picture), `long_view` (one dash) | Holes: `ots pick` finds 0 surfaces at `tunnel` 640,300 and 120,390 and at `koln_city` 200,300. At `dusseldorf` 1020,560 the only surface is a ground decal (`/material/special/decal_ground_01.tobj`, generated mesh 1706) with nothing under it, so the clear colour shows through the decal along the kerb. `tunnel`: the ground around the underpass ramp. `koln_city`: the far half of the tram bed. The missing piece per spot is **not traced**. Crate: `wts-world` (`terrain.rs`, prefab ground). | `tunnel` 6%, `koln_city` 5%, `dusseldorf` 3% | Same as ATS row 4 | `crops/tunnel-holes.jpg`, `crops/dus-strip.jpg`, `preview/koln_city.side.jpg` |
| 6 | Sand-coloured ground where stock has paving or grass | `koln_city` (sidewalk and tram bed), `roundabout` (strip along the left kerb), `rest_area` (islands and verges, grass in stock), `yard` lightly | Generated ground with `/material/terrain/dirt.tobj`, effect `eut2.dif.spec.weight.tg0.heightmap` (`koln_city` mesh 3334 submesh 2, `roundabout` mesh 4676, `rest_area` meshes 1621 and 1625). At `roundabout` the real sidewalk (`sidewalk_a_balt.tobj`) lies 1.6 m behind it on the ray. Which builder emits the dirt layer is **not traced**. | `koln_city` 20%, `rest_area` 20%, `roundabout` 3% | Same as ATS row 7 (yellow strips) | `preview/koln_city.side.jpg`, `preview/rest_area.side.jpg` |
| 7 | Water flat pale cyan, no reflection, no waves | `koln_bridge`, `roundabout` (river top right) | `koln_bridge` 1020,200: one surface with no base texture (the water material). Drawn as a flat colour. At `roundabout` the pick at 1020,180 lands on far ground (`grass_sparse_main_sfr.tobj`, 217 m), so the pale river there is **not traced**. | `koln_bridge` 20%, `roundabout` 5% | Same as ATS row 9 | `preview/koln_bridge.side.jpg` |
| 8 | Tram overhead wires drawn as a fan of dozens of slanted lines | `koln_bridge` | Stock shows two contact wires and their span wires. Ours draws many thin lines from each mast down to the track bed. `ots pick` sees none of them (thin geometry; the ray lands on the backdrop at 565 m). Model and row **not traced**. | 15% of the frame, over the left half | New to ETS2 | `crops/koln-wires.jpg` |
| 9 | Tree groups drawn as bare leaning trunks; a bush standing on the carriageway | `motorway` (right, 950 to 1100, 0 to 250), `motorway_bridge` (left, 180 to 240, 140 to 190), `rest_area` (right edge) | Sprite tree models: `/model2/vegetation/deciduous/dense_trees/trees_dense1_sprites.tobj` (model mesh 818 at 19.8 m), `maple_dense_trees_sprites.tobj` (mesh 230 at 49 m, on the bridge deck's line), `trees_dense_balt.tobj`. Effect `eut2.leaves.shadow`. The trunks lean 15 to 25 degrees and carry almost no crown. Whether these models turn to the camera in stock is **not traced**. | 3 to 8% per spot | New to ETS2 | `crops/motorway-trunks.jpg` |
| 10 | Hedge drawn as separate tilted blocks with gaps | `roundabout` (both sides) | Generated mesh 4146 submesh 29, `/asset/vegetation/decorative/buxus_hedge/buxus_hedge.tobj`, effect `eut2.leaves.tsnmapcalc.shadow`. Stock has one unbroken clipped hedge about 1.5 m high. Ours places short pieces at alternating angles, each lighter than stock. Placement rule **not traced**. | 15% of the frame | New to ETS2 | `crops/roundabout-hedge.jpg` |
| 11 | Parked trucks and cars missing | `rest_area` (four trucks and trailers), `innsbruck_street` (cars in the lot), `yard` | Parked vehicles on parking places are not drawn. | 3 to 8% per spot, high contrast | Same as ATS row 11 | `preview/rest_area.side.jpg` |
| 12 | Hard shoulder and outer lane much paler than the driving lanes | `motorway_bridge` (right, 830 to 1100, 150 to 500) | Two road layers at the same depth: generated mesh 1503 submesh 3 (`asp_rough_03_difspec.tobj`, `eut2.dif.spec.weight.tsnmapcalc`) over submesh 2 (same base, over layer `asp_rough_03_tile_difspec.tobj`, effect `...weight.weight.dif.spec.weight.tsnmapcalc`). Stock shows one dark surface. Which layer should win is **not traced**. | 12% | Related to ATS row 3 (road template layers), other effect | `preview/motorway_bridge.side.jpg` |
| 13 | Lane dashes magenta | `motorway_bridge` (centre line, 690 to 720, 240 to 340) | Generated mesh 1503 submesh 0, `/road_template/un/default/lines_hw_difopa.tobj`, effect `eut2.dif.spec.decal.over`. The file exists in the archives. Why it draws magenta is **not traced**. | under 1%, in the lane ahead | New to ETS2 | `crops/bridge-dashes.jpg` |
| 14 | Tyre and dirt stains on the road darker and larger than stock | `dusseldorf`, `duisburg`, `yard` | Model decal `/asset/decal/dirt_decal_04_big.tobj`, effect `eut2.dif.spec.decal.over` (`yard` mesh 244, `duisburg` mesh 227). Stock shows them faint. | 5% | Not in the ATS list | `preview/dusseldorf.side.jpg` |
| 15 | Near building missing | `tunnel` (stock: red and glass shop front on the left third) | Ours has open grass there (`grass_green_balt.tobj` at 11 m). The stock truck settled 1.2 m from the asked pose, beside the building, so both cameras stand at the same place. Building item **not traced**. | 30% of the frame at this spot | Not in the ATS list | `preview/tunnel.side.jpg` |
| 16 | Dark rectangle in the tram bed | `koln_bridge` (60 to 180, 250 to 290) | Pick lands on a bridge model part 14.7 m away (`concrete_gs_01.tobj`, model mesh 293): the track bed has a gap and the structure below shows. | 2% | Same as ATS row 4 in effect | `preview/koln_bridge.side.jpg` |
| 17 | Backdrop city drawn as flat pale blocks | `koln_bridge`, `duisburg`, `motorway` (skyline) | Panorama models (`/model2/panorama/flats_06_mid_at.tobj` at 565 m, `panorama_civil_01_de_diff.tobj` at 753 m). Paler than stock at `koln_bridge`. At `duisburg` they show only because row 1 removes the trees in front. | 3 to 5% | Same as ATS row 5 | `preview/koln_bridge.side.jpg` |
| 18 | Grass tufts sparse and pale where stock has thick tall grass | `duisburg`, `dusseldorf`, `rest_area`, `country` | Tuft sprites (`/asset/vegetation/grass/grass_1.tobj`, `eut2.leaves`, generated mesh 5571). Density fitted by eye, as in ATS. | 10% | Same as ATS row 8 | `preview/dusseldorf.side.jpg` |
| 19 | Sky: other cloud than stock | all | Stock's fair-weather cloud differs from launch to launch. | top fifth | Same as ATS row 17 | `preview/country.side.jpg` |

Same as an ATS row: 2, 4, 5, 6, 7, 11, 16, 17, 18, 19, and row 1 in kind. New to ETS2: 3, 8, 9, 10,
13, and rows 12, 14, 15 which the ATS list does not have. ATS rows not seen at these spots: 2
(white buildings: the pick shows the same "no vertex colour or second UV set" on `amod` walls at
`koln_city` and `koln_bridge`, but the walls do not read as wrong), 3, 6, 10, 12 to 15.

## Per spot

### duisburg (dE 38.9)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right, 700 to 1280, 0 to 400 | Open grass slope, a blue-roofed shed, flats and a tower; stock has a closed wall of trees | Row 1; ground `grass_green_pref_balt.tobj` at 13 m | 35% |
| Left, 0 to 200, 0 to 250 | Two thin trees; stock has a tree wall | Row 1 | 8% |
| Whole frame | +2.63 stops | Row 4 | 100% |
| 330 to 480, 180 to 260 | Guardrail ends with a flat grey plate in the median | **not traced** | 1% |
| Road, 500 to 700, 250 to 400 | Dark stain larger than stock | Row 14 | 2% |

### dusseldorf (dE 23.3)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 700 to 1100, 230 to 700 along the right kerb; 0 to 150, 250 to 290 | Sky-blue strip | Row 5 (decal with nothing under it) | 3% |
| Top, 300 to 1280, 0 to 150 | Single trees and two office blocks in full view; stock has a tree wall | Row 1 | 25% |
| Right, 900 to 1280, 150 to 500 | Brown-green ground with few tufts; stock has thick grass | Rows 18 and 1; ground is `grass_green_balt.tobj` | 15% |
| 300 to 420, 180 to 200 and 580 to 620, 180 to 190 | Orange patches on the road ends | Road piece `ger_01.tobj` (model mesh 769 submesh 4) with vertex alpha 0.31; **not traced** | under 1% |
| Road | Dark stains | Row 14 | 5% |

### koln_city (dE 20.3)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 0 to 480, 160 to 420 | Sky-blue strip along the tram track | Row 5, 0 surfaces | 5% |
| 0 to 500, 250 to 560 and 700 to 950, 200 to 720 | Sand-coloured tram bed and sidewalk; stock has grey setts and paving slabs | Row 6, `dirt.tobj` (mesh 3334) with `decal_ground_01` over it | 20% |
| 590 to 610, 0 to 320 | Mast stands in the lane edge; stock has it on the sidewalk | **not traced** | 1% |

### motorway (dE 21.8)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 950 to 1100, 0 to 250 and 1000 to 1100, 620 to 720 | Bare leaning trunks | Row 9 | 6% |
| Top, 300 to 900, 20 to 90 | Skyline in view; stock has trees | Rows 1 and 17 | 5% |
| Whole frame | +0.57 stops, road paler | Row 4 | 100% |

### motorway_bridge (dE 25.2)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 830 to 1100, 150 to 500 | Pale shoulder and outer lane | Row 12 | 12% |
| 690 to 720, 240 to 340 | Magenta dashes | Row 13 | under 1% |
| 180 to 240, 140 to 190 | Bush on the left carriageway | Row 9, `maple_dense_trees_sprites` at 49 m | 1% |
| 520 to 900, 340 to 360 | White band across the lane (expansion joint) brighter and wider than stock | **not traced** | 1% |
| Whole frame | +0.93 stops | Row 4 | 100% |

### rest_area (dE 26.6)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 500 to 1280, 150 to 720 | White road with cloud pattern | Row 3 | 35% |
| 0 to 500, 150 to 500; 1100 to 1280, 300 to 720 | Sand and dirt where stock has grass islands and dark asphalt | Row 6 | 20% |
| 400 to 800, 90 to 150 (stock) | Four parked trucks missing | Row 11 | 5% |
| 300 to 1000, 250 to 600 | Kerbs drawn as dark raised strips cut into short arcs; stock has pale kerbs around grass | **not traced** | 3% |
| Right edge and top | Trees thin and leaning | Rows 1 and 9 | 10% |

### innsbruck_street (dE 27.5)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Whole frame | -1.62 stops, no sun on any surface | Row 2 | 100% |
| Top, 300 to 1100, 0 to 60 | Black hill instead of sky and green slope | Row 2, `mountains1.tobj` at 143.6 m | 8% |
| 1000 to 1100, 180 to 210 (stock) | Parked cars missing | Row 11 | 2% |
| 60 to 400, 250 to 330 (stock) | Bollards and planters on the sidewalk missing; a bush stands there | **not traced** | 3% |
| 1150 to 1280, 40 to 100 | A shop sign on a post in ours only | **not traced** | 1% |

### koln_bridge (dE 18.8)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 700 to 1280, 130 to 270; 0 to 250, 130 to 200 | Flat pale cyan water | Row 7 | 20% |
| 0 to 600, 0 to 400 | Fan of slanted wires | Row 8 | 15% |
| 60 to 180, 250 to 290 | Dark rectangle in the tram bed | Row 16 | 2% |
| 1230 to 1280, 150 to 480 | Wide dark post at the right edge; stock has a thin mast | **not traced** | 2% |
| Top, 0 to 1280, 80 to 130 | Far bank drawn as flat pale blocks | Row 17 | 5% |

### yard (dE 32.9)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Whole frame | +2.05 stops against an overcast stock picture | Row 4; retake stock before trusting it | 100% |
| 0 to 650, 380 to 720 | Pale concrete slab with stains; stock has dark asphalt | Road `ger_02.tobj` (model mesh 833 submesh 14) under `dirt_decal_04_big`; whether the colour is exposure only is **not traced** | 30% |
| 420 to 1050, 180 to 380 | Island with dry ground and four shrubs; stock has taller, denser birches | Rows 18 and 1 | 10% |
| 900 to 950, 0 to 370 | Lamp post in the island; stock has it 3 m nearer the camera | **not traced** | 1% |

### roundabout (dE 30.1)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 700 to 1000, 150 to 720; 0 to 200, 200 to 400 | Hedge in tilted blocks | Row 10 | 15% |
| 0 to 400, 380 to 520 | Sand strip along the kerb | Row 6 | 3% |
| 850 to 1280, 120 to 240 | Pale flat river | Row 7 | 5% |
| Top right, 600 to 1280, 0 to 150 | Arch bridge and river in full view; stock has trees in front | Row 1 | 12% |
| 880 to 1280, 250 to 720 | Brown path and bare grass bank; stock has shrubs behind the hedge | Row 1 | 10% |
| Whole frame | +1.46 stops | Row 4 | 100% |

### country (dE 14.7)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 0 to 500, 120 to 250 | Earth bank more orange and taller than stock | Ground `grass_green_sparse_it.tobj` on the slope; **not traced** | 5% |
| 150 to 480, 60 to 110 | Snow mountain sharp and large; stock hides it in haze behind trees | `alpine_mountain1.tobj` at 801 m, row 17 | 3% |
| Right, 900 to 1280, 0 to 120 | Fewer conifers than stock | Row 1 | 5% |
| Both verges | Tufts thinner | Row 18 | 10% |

The closest spot of the set.

### tunnel (dE 35.5)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Whole frame | -2.37 stops | Row 2, `mountains1.tobj` at 85.7 m | 100% |
| 0 to 430, 0 to 720 (stock) | Shop building missing | Row 15 | 30% |
| 580 to 1100, 280 to 320; 0 to 260, 300 to 400 | Sky-blue patches around the ramp | Row 5 | 6% |
| 1050 to 1250, 220 to 270 | Brown streaks on the road | Road lines `lines_eu_01.tobj` (model mesh 548 submesh 8) over `ger_01`; **not traced** | 2% |
| 480 to 700, 330 to 720 | Grey slabs in steps across the lane | **not traced** | 10% |

The portal itself is behind the truck mask in the stock picture, and the inside of a tunnel is
not covered by any spot.

### long_view (dE 23.6)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Left, 0 to 500, 0 to 200 | Bare green slope with tree shadows; stock has dark forest | Row 1 | 15% |
| Whole frame | +0.82 stops, road pale | Row 4 | 100% |
| 30 to 100, 465 to 475 | Sky-blue dash in the verge | Row 5 | under 1% |
| 600 to 1100, 90 to 160 | Village houses larger and sharper than stock, no haze | **not traced** | 3% |

### Duisburg and Dusseldorf from `ots play` (cooked store)

`play/duisburg-chase.jpg`, `play/dusseldorf-chase.jpg`: the same rows 1, 4, 5 and 14 as the
stills; nothing that the stills lack. The truck is red (the game's default green in stock).
Both runs print PLAY FAIL only for the 20 s length ("the truck moved only 80 m"); 0 obstacle
steps, 0 sectors not placed.

## Not checked

- The sun-shadow term (`WTS_DEBUG=4`) at `innsbruck_street` and `tunnel`.
- Inside a tunnel; night; rain; anything that moves.
- `yard` brightness: the stock picture is overcast.
- Terrain, vegetation and building score boxes (none drawn for ETS2).
- Rows marked **not traced**.
- Timing. No `--exclusive-gpu` run was made.

## Follow-ups for the tools

- `wts-baseline shots`: take `--game`, and build the screenshot folder from the game
  (`shots.rs:350`), so ETS2 needs no junction.
- `wts-baseline shots`: wait for the loading screen to end after a long teleport.
- `spot_find`: print whether a road has lanes in the nav graph; several picks were scenery roads.
