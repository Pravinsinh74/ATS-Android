# Parity defect census (2026-12-06)

Ours against stock ATS at the twelve spots of `docs/parity-set.md` and at the Los Angeles and
Oakland play starts. Engine: main at `d2cc6aa`, release build; file and line references are for
that commit. No engine code was changed.

## How it was made

- Stock pictures: the twelve of `A:/dev/wts-parity/set/` (taken 2026-12-05), plus two new
  ones at the city starts, taken with `wts-baseline shots` through `rw-run` (1:00 pm, fair
  weather, traffic off).
- Ours: `ots parity --ours-only` over `A:/dev/wts-parity/census/spots.json` (the twelve plus
  `los_angeles` at -103267.8, 12.0, 17303.8 and `oakland` at -113110.6, 6.3, -8334.7, the poses
  `ots play --city` prints).
- Causes: `ots pick` on the faulty pixel names the mesh, material, effect and textures
  (`A:/dev/wts-parity/census/pick/digest.txt`, `digest2.txt`, full records beside them), then
  the code that handles that effect or mesh class was read. A cause marked **not traced** has
  the surface named and nothing more.
- One extra render with `WTS_DEBUG=4` (the sun-shadow term) at the two dark spots.

Pixel positions are in the 1280 by 720 previews. "Share" is the part of the frame outside
the masked truck and HUD, by eye.

## Where the pictures are

All under `A:/dev/wts-parity/census/`:

- `preview/<id>.side.jpg`: stock left, ours right, 1280 px wide
- `preview/<id>.game.jpg`, `preview/<id>.ours.jpg`: each side alone at 1280 px
- `crops/oakland-top.jpg`, `crops/oakland-wall.jpg`, `crops/grade-topright.jpg`
- `shadow/main_street.jpg`, `shadow/farmland.jpg`: the sun-shadow term
- `play/la-chase.jpg`, `play/oak-chase.jpg`: the same two starts from `ots play` (cooked store)
- `scores.md`: the score table of this run (mean dE of the twelve 20.3, of all fourteen 21.0)

## Scores of the two new spots

| Spot | dE all | sky | road | stops | edges missing % | edges extra % | shift px |
|---|---|---|---|---|---|---|---|
| `los_angeles` | 30.5 | 32.0 | 16.0 | +1.45 | 20 | 32 | -28,-20 |
| `oakland` | 20.5 | 21.3 | 22.3 | +0.44 | 13 | 27 | 0,0 |

## Ranked list across all spots

Most visible first. One row is one cause; a fix there clears every spot in the row.

| # | Defect | Spots | Cause | Size | Evidence picture |
|---|---|---|---|---|---|
| 1 | Whole scene 1.4 to 2.1 stops too dark, slate sky, no sun on any surface | `main_street`, `farmland` | The sun-shadow term is 0 over the whole near scene. At `farmland` the caster is a hill model overhead (`/model/rock/hills/mountains1_semidry.tobj`, 266 to 508 m on the ray, also drawn across the sky). At `main_street` the caster is **not traced**; the only large model on the rays is `/model/rock/wa_olympic_ridge_diff.tobj` at 800 to 940 m. Crates: `wts-render` shadows, `wts-world` model placement. | 100% of the frame at both spots; a player sees dusk at 1:00 pm | `shadow/main_street.jpg`, `shadow/farmland.jpg`, `preview/main_street.side.jpg` |
| 2 | Buildings, walls and barriers drawn white or plain gray | `los_angeles`, `tunnel`, `interchange`, `oakland` | Meshes built at load (buildings, curve models, signs) are cooked without vertex colour and without UV sets 1 and 2 (`wts-world/src/build.rs:311`, `cook_mesh`). The shader then draws the base layer alone (`draw.frag`, `surface()`: "A mesh with no second UV set or colour draws the base layer of any effect"). The colour of these materials is in the second layer: `ne_suburb_house_single_mid_color1.tobj` (`texture_mult`) on the houses, `concrete_over_01.tobj` on the walls, `softdecal_*` over layers on `amod` walls. | Los Angeles: every house, about 35% of the frame. Other spots 5 to 15% | `preview/los_angeles.side.jpg`, `play/la-chase.jpg`, `preview/tunnel.side.jpg` |
| 3 | Pale shoulders with a ragged edge along both road sides | `desert_i15`, `grade`, `tunnel`, `interchange`, `rest`, `long_view`, `farmland`, `forest` | The surface is the road template's edge layer, `/material/road/road_template/us/asphalt_us.tobj` with effect `eut2.dif.spec.weight.a.decal.over` (picked at three spots; `forest` has the same look and was not picked). `effect_kind` (`wts-render/src/scene.rs:53`) has no case for it, so it draws as a plain decal with the texture's own alpha and no vertex weight. Stock shows a dark shoulder that fades into the verge. The red track at `yard` is the same effect on `reddirtroad1.tobj`. | 5 to 10% of the frame at eight spots, in view the whole drive | `preview/grade.side.jpg`, `preview/rest.side.jpg` |
| 4 | Sky-blue flat patches in the ground | `farmland`, `forest`, `barstow`, `desert_i15`, `rest` | Holes: `ots pick` finds 0 surfaces, so the clear colour shows. `farmland`: the median beside a prefab piece; `forest`: the slope below the road on the right; `rest`: far left at the horizon (may be the 1,500 m edge of the still). Crate: `wts-world` (`terrain.rs`, `sidewalk.rs`); the missing piece is **not traced** per spot. | `farmland` 15%, `forest` 8%, `rest` 3%, others under 1% | `preview/farmland.side.jpg`, `preview/forest.side.jpg` |
| 5 | City skyline picture across the sky; mountain texture across the sky | `oakland`, `farmland`, lightly `main_street` | Backdrop models: `/model/panorama/ca_san_francisco/usa_2_oakland_to_sf_south.tobj` (465 m, `eut2.dif.spec.over`) and `mountains1_semidry` (row 1). They draw at full strength with a hard edge. The colour passes cull no faces (`wts-render/src/lib.rs:1008`, `CullModeFlags::NONE`), so a one-sided backdrop also shows from behind. Whether stock hides these by face, by distance or by item flag is **not traced**. | `oakland` 12%, `farmland` 10% | `crops/oakland-top.jpg`, `play/oak-chase.jpg` |
| 6 | Net fence across the lane | `yard` | Curve model `ut_fence_construction` drawn past its end node. `ots probe near` shows three `ut_6` curves; one is 4.0 m long and ends at -96489.0, 11864.2. The pick hits fence at -96487.7, 11858.4, six metres beyond that end, in the gate gap. Crate: `wts-world/src/items.rs` (curve rows). | 25% of the frame; the fence stands where the truck drives | `preview/yard.side.jpg` |
| 7 | Flat bright green ground; yellow blurred ground strips | `yard`, `farmland` (green); `desert_i15`, `bridge`, `tunnel` (yellow) | Green: prefab model pieces with `/material/ground/ter_trans_placeholder.tobj` (model mesh 510 submesh 27 at `yard`, mesh 267 submesh 8 at `farmland`). The stand-in swap in `wts-world/src/build.rs:452` covers road templates and road edges only. Yellow: a ground layer with `/material/terrain/dirt.tobj` lies over the real ground (`desert_i15`: over `sand_stones_grass_semigreen_01` at the same depth); why it is built is **not traced**. | `desert_i15` 15%, `yard` 8%, `farmland` 6%, `bridge` 3% | `preview/desert_i15.side.jpg`, `preview/yard.side.jpg` |
| 8 | Small plants: too many pale tufts at one spot, too few at others; bush belts thin; other tree kinds | `rest` (too dense), `grade`, `long_view`, `desert_i15` (too sparse), `barstow`, `forest`, `farmland`, `interchange`, `bridge`, `los_angeles` (trees) | Tufts are `wts-world/src/detail.rs` sprites (`/model/vegetation/grass/grass.tobj` at `rest`, `grass_dry_tall_1.tobj` at `grade`); its density is fitted by eye. Bush rows at `long_view` are `/model/vegetation/desert/bush_new.tobj` models in three thin lines. Which model of a set stock picks is **not traced**. | 10 to 30% of the frame at ten spots, low contrast | `preview/long_view.side.jpg`, `preview/rest.side.jpg` |
| 9 | Water flat pale turquoise, no reflection | `bridge` | Effect `eut2.water.stream.rfx` (generated mesh 807): drawn as a flat colour. `docs/materials.md` 4.20 has the formula; not built. Crate: `wts-render`. | 20% of the frame | `preview/bridge.side.jpg` |
| 10 | Terrain slope with a stone texture where stock has a rock cut; ground in hard stripes | `tunnel` | Right: ground `stones3_difspec.tobj` (generated mesh 1073) at 20 to 35 m stands in front of the rock models (`rock_bedrock_roadcut_01_02_grey`, 45 to 48 m). Left: one ground material (`tx_grass_city_semidry2_sparse.tobj`) in bands about 40 m wide. Both **not traced** past the pick. Crate: `wts-world/src/terrain.rs`. | 40% of the frame | `preview/tunnel.side.jpg` |
| 11 | Vehicles, people and props missing; traffic lights dark | `rest` (cars, bus, people), `main_street` (fire truck, pickup), `los_angeles` (bins, mailboxes, hydrant), `oakland` (truck, containers, lit signals), `yard` (silos, loaders, drums, pipes), `barstow` (chevron barrier) | **Not traced**: no pick can name a thing that is not drawn. `main_street` does show parked cars, of other models and colours. | 2 to 10% per spot, high contrast | `preview/rest.side.jpg`, `preview/yard.side.jpg` |
| 12 | Rocks drawn black with red patches | `grade`, `rest` | Model materials with effect `eut2.dif.spec.mult.dif.spec.tsnmapuv`: base `stones_sharp_gs.tobj` times `stones_sharp_sand_mult.tobj`; `az_cliff01_gs.tobj` at `rest`. This is the `FX_MULT` branch (`draw.frag:94`). Why the product is black is **not traced**. | 1 to 3%, strong contrast | `crops/grade-topright.jpg` |
| 13 | Far ground flat and pale; plants on far hills missing | `desert_i15`, `bridge`, `long_view` | Far ground uses `*_far.tobj` materials (`desert_sandy_soil_dry_01_rocks_01_far.tobj`, 1.2 km). The Joshua trees stock shows on the hill at `desert_i15` have no surface on the ray. **Not traced** further. | 5 to 10% near the horizon | `preview/desert_i15.side.jpg` |
| 14 | Gravel and dirt drawn as one flat layer | `yard` | Effects with `tg1` (`...tg0.tg1.heightmap` on `pebble_stones_4_512.tobj`, `dirtroad2.tobj`): `effect_kind` sends every `tg1` material to the base layer alone (`scene.rs:62`, comment says the shader does not make that UV yet). | 10% | `preview/yard.side.jpg` |
| 15 | Asphalt before the bridge deck looks like rubble | `bridge` | Prefab model mesh 203 submesh 15, `asphalt_granulated_lgt.tobj` as base and as over layer, effect `...weight.weight.dif.spec.weight.tsnmapcalc`. The texture is drawn about 20 times too large. UV scale **not traced**. The same material at `oakland` is fine-grained but too light. | 15% of the frame, near | `preview/bridge.side.jpg` |
| 16 | Road and sidewalk too light | `oakland`, `los_angeles` (+0.44, +1.45 stops) | Follows from rows 2 and 15 for the most part: white houses raise the picture; the meter cannot go lower. Not a cause of its own until those are fixed. | whole frame | `preview/oakland.side.jpg` |
| 17 | Sky: more and whiter cloud than stock | `yard` (sky dE 27.7), `rest`, `long_view`, `bridge` | Stock's fair-weather cloud differs from launch to launch (`docs/parity-set.md`, known limits). Not a defect that one picture can show. | top fifth | `preview/yard.side.jpg` |

## Trace of rows 11, 12, 13, 15, the font materials and the black cab

Second pass, 2026-12-06, on main at `a405380` plus the census. Pictures and run output:
`A:/dev/wts-parity/trace/`. Two probes were added for it: `ots probe near` now names hookup,
mover and animated-model items, and `ots probe model` prints each piece's UV mask and the span
of each UV set.

| What | Cause | Evidence | Fix, and whose file |
|---|---|---|---|
| Font materials missing, city starts print "materials not in the store 2" | The shared cook `A:/dev/cache/wts-cook-3002` was written at 11:28 on 12-06. The cooker learned to follow quoted `.font` paths at 14:09 (`7bdf2a7`). The font is named in quotes by a sign text outside the folders the cooker walks, so its page material was never cooked. | `report.txt` of the shared cook: materials total 61108. Of `wts-cook-3002-signs2`, cooked with the new code: 61117. Both city starts on that cook print "materials not in the store 0" (`trace/play/*.out.txt`). | Coordinator: run `wts-cook all` on the shared cook with main's cooker. No code change. |
| City starts print PLAY FAIL | A second cause besides the font: with `--seconds 8` the scripted truck has not moved yet, and the check fails on "the truck moved only 0 m". | `trace/play/los_angeles.out.txt` line "FAIL: the truck moved only 0 m" with 0 missing materials. | Run the city starts for 40 s or more. |
| Cab black in play pictures | Not a drawing fault. `ots play` builds the W900 on chassis `6x4_mid` and takes the dealer's paint for it, `paint_job/color4.sii` (graphite black, base colour 0.003). Stock pictures come from the game's preview truck, `def/initial_save/preview/kenworth_w900.sui`: chassis `long1`, cabin `exclusive`, paint `color2.sii`. | Run output "paint 0.00 0.00 0.00; paint from the dealer's truck: .../color4.sii"; the preview file's `vehicle_paint_job_accessory`. | For side-by-side pictures, build the truck from the preview file's parts (`truck_model.rs`, shared: a few lines behind a flag). Not done. |
| Row 11: parked cars and trailers missing | Map items of kind `Hookup` are read and never placed. Their names are traffic classes: `traffic.parked.car.common`, `.cheap`, `.expensive`, `traffic.parked.trailer.custom`, `traffic.parked.truck`. | Within 150 m: `los_angeles` 26, `oakland` 43, `barstow` 33, `yard` 9 (`ots probe near X Z 150`). No use of `ItemData::Hookup` in `wts-world` or `wts-app`. | New code: place one vehicle of the named class at each hookup node, seeded by the item. The traffic model list in `wts-app/src/traffic.rs` already loads the car models. |
| Row 11: people, flags, cranes missing | Map items of kind `Mover` are read and never placed. Most stand still (speed 0, one node): `casu_wom_sit`, `casu_man_sit`, `n_ca_man_idl`, `work_idle`, `flagussmasta`, `crn_train_1`. | Within 150 m: `main_street` 23, `barstow` 13, `yard` 8, `oakland` 3. No use of `ItemData::Mover` in `wts-world` or `wts-app`. | New code: draw the mover's model at its first node in its rest pose (the model token resolves through `def/world/mover*.sii`); walking ones (`n_ca_man_wlk`, 21 nodes) come later. |
| Row 11: `rest` cars, bus and people | Not a hookup or mover: none within 400 m except three movers. Two `Trajectory` items and one `Cutscene` are there. The vehicles are most likely live traffic that parks along the trajectories; that is a reading of the item list, not shown by a run. | `ots probe near -95630.1 3833.0 400`. | Traffic on `Trajectory` items (new work). |
| Row 11: dark traffic lights | Signal models are placed (`wts-world/src/build.rs:1010` to 1022) from the prefab's semaphore profile. Nothing picks a lit state for them. `wts-app/src/flares.rs:191` lights only `flare.traffic.red`. | Code reading only. | Not traced to a fix. |
| Row 11: bins, mailboxes, hydrant at `los_angeles`; silos and loaders at `yard` | Not found. They are not hookups, movers or sign items near the spot. They may be parts of the house curve models or of the company prefab that the build leaves out. | The item lists of both spots name no such model. | Still open. |
| Row 12: rocks black with red patches | Narrowed, not closed. The same material draws correctly from 10 m (`trace/rock/near4.jpg`) and black and red at 98 m and 310 m, in the unlit view too (`trace/dbg2/grade-topright.jpg`), so lighting is not the cause. Checked and correct: both textures (base 512 BC1 gray, mult 512 BC1 sand atlas), the classifier (`FX_MULT`), the slot (`texture_mult`), the vertex colour (0.5), the UV mask (`0xf1ffff10`: base reads set 0, mult set 1, as drawn), UV set 1 inside 0.42 to 0.99. | The pictures named, `ots pick` at 1545,90 of `grade`, `ots probe model` of `stone_sharp_big1*.pmd`. | What is left is what the GPU samples at distance: the small mip levels of the second-layer texture, or the far detail level of the mesh. Both are in `wts-render` (`lib.rs`, shaders: look worker). Test: draw one such rock at 100 m with the mip level of `M.m.z` forced to 0 (`textureLod`), then with detail level 0 forced. |
| Row 13: far ground flat and pale | The ground is drawn as stored. The map names a `*_far.tobj` material there, and its effect (`eut2.dif.spec.weight.tsnmapcalc.tg0`) has one texture; the classifier's base-only reading is right for it. The pale look is the missing plants. | `ots pick` at 1700,140 and 300,100 of `desert_i15`: generated ground at 1.2 to 1.3 km with that material. | None for the ground. |
| Row 13: plants missing on far hills | Not traced. Joshua trees are drawn at 322 m at `desert_i15`, so the model and its placement work near the road. Which rule drops them at 1 km and more (strip end distance, a detail level, or the model's own far variant) is open. | `ots pick` at 150,170. | Still open; terrain plants are in files other workers hold this round. |
| Row 15: asphalt 20 times too large at `bridge` | The piece belongs to the template prefab `/prefab/fork_temp/us_joint_2-2_4m_tmpl.pmd`. Its road pieces carry UVs normalised to the template (set 0 spans 0 to 0.82 by 0 to 1 over a piece 29 m long), not in texture repeats. Drawn as stored, one copy of the asphalt texture covers the whole piece. The game must rescale template UVs by the road's size. | `ots probe model /prefab/fork_temp/us_joint_2-2_4m_tmpl.pmd`: "uv mask 0xffffff10; uv0 [0.00, 0.82, 0.00, 1.00]" for the asphalt material. | `wts-world/src/build.rs`, where template prefab pieces are cooked (next to the stand-in swap near line 452): scale UV set 0 of pieces with a `road_template` material by the piece's length and width in metres over the texture's tile size. The tile size per road look is not read yet. Other worker's file; not edited. |
| Row 15, second look (worker `ots-meshattrs2`, 2026-12-06) | Not a UV scale. No road look field holds a tile size (`def/world/road_look*.sii` has none), and the template prefab uses the same convention as road templates: U runs along the road at about 35.5 m a unit (24.4 m piece 0.68, 29 m piece 0.82; road template 15 m piece 0.43), V across at 4 to 5 m a unit. The rubble is the over layer: the piece's UV set 1 spans V 0.73 to 1.00, the gravel band of the same strip texture, and `draw.frag` `surface()` blends it in with `mix(base, over, clamp(2 * vertex alpha))`, 74% at the piece's mean alpha of 94. | Test build with the `FX_WEIGHT` branch switched off (not committed): the patch is plain dark asphalt like stock, dE at `bridge` 19.2 to 17.8, road region 11.4 to 10.0. Picture `A:/dev/wts-parity/meshattrs2/bridge_weight_test.jpg` (top as on main, bottom with the branch off). | `wts-render/shaders/draw.frag` line 99 to 100, the `FX_WEIGHT` weight: stock shows no gravel where vertex alpha is 0.2 to 0.5, so the weight is not twice the vertex alpha. Look worker's file; not edited. Nothing to fix in `build.rs`. |

Found on the way: the model parser ignored each piece's UV mask (which UV set each texture
reads; ConverterPIX `pmg_0x15.h`, `m_texcoord_mask`). It is now parsed into `Piece::uv_mask`
and printed, not yet applied. On the models checked here the mask matches what the cooker
Applied for slot 6 (2026-12-08): the normal map of every `tsnmapuv` effect reads the set named by mask
nibble 6. Cab paint pieces name set 3, which the loader used to drop (cap of 3 sets), so the shader read
a stud-grid part of the atlas and the 389 cab showed a tread-plate pattern. `Piece::uv_nmap` now holds it
and `wts-app/src/nmap_uv.rs` routes it into the spare vertex UV set. Stock still vs ours: `A:/dev/wts-parity/meshattrs3/paint/diamond-stock-fixed-before.jpg`.
assumes (texture 0 reads set 0, texture 1 reads set 1).

## Per spot

### barstow (dE 17.7)

| Position | Defect | Cause | Size |
|---|---|---|---|
| 390,200 and 1040,200 | Two sky-blue flat patches on the ground | Hole, 0 surfaces (row 4) | under 1%, seen when passing |
| Right, 880 to 1280, 170 to 600 | Chain-link fence and hedge stand at the kerb; stock has a wider road, a sand verge, then the fence | Fence is generated mesh 1627 (`metal_fences_01.tobj`) at 15.6 m. Which side is off (road width or fence) **not traced** | 20% |
| Left, 0 to 330, 100 to 440 | Fan palm and yellow-green shrubs; stock has a pine, a white flowering tree, orange flowers | `washingtonia_palm` model at 13 m; plant choice (row 8) | 15% |
| Centre far, 640 to 720, 120 to 140 | Yellow chevron barrier missing; road goes on | Row 11 | 1%, straight ahead |
| 550 to 750, 170 to 185 | Dark rectangle on the junction | `asphalt_parklot_base_cracks.tobj` ground at 90 m beside the road surface | 1% |
| Right, 1000 to 1280, 150 to 330 | Hedge blocks bright green, tree leaves pale | `hedge1.tobj`, `nuttall_oak.tobj` leaves | 5% |

### desert_i15 (dE 13.7)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right verge, 800 to 1280, 220 to 500 | Yellow-brown field; stock has pale sand with tufts | `/material/terrain/dirt.tobj` layer over the real ground (row 7) | 15% |
| Both road edges | Pale ragged shoulder; stock has dark asphalt with a rumble strip | Row 3 | 8% |
| Right hill, 680 to 1280, 40 to 130 | Bare smooth sand with gray blocks; stock has Joshua trees, shrubs and a power line | Row 13 | 8% |
| Left mountains, 0 to 680, 30 to 100 | Flat pale gray; stock has brown ridges | `desert_sandy_soil_dry_01_rocks_01_far.tobj` at 1.2 km (row 13) | 6% |
| Right, 940 to 1280, 140 to 160 | Blue strip | Hole (row 4) | under 1% |
| Right, 700 to 1280, 130 to 290 | Fence wires sag across long spans; stock has a post-and-rail fence | Curve model, **not traced** | 3% |

### forest (dE 17.8)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right, 950 to 1280, 200 to 400 | Sky-blue flat surface below the road | Hole (row 4) | 8% |
| Both road edges | Pale concrete-like shoulders with a ragged edge; stock has none | Row 3 (same look, not picked here) | 8% |
| Verges | Short green-brown grass; stock has red-brown forest litter | Ground is `or_forest_far.tobj` (a far material) at 16 m. Why the far variant is near **not traced** | 30% |
| Trees | Yellow-green spruce; stock blue-green fir and tall pine; far blue mountains missing | `blue_spruce_co.tobj`; row 8 | 30% |
| Left edge, 0 to 70, 0 to 290 | White leaning pole | **Not traced** | under 1% |

### grade (dE 12.4)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Top right, 980 to 1280, 40 to 120 | Black rocks with red patches | Row 12 | 3% |
| Top, 780 to 1000, 0 to 40 | Dark specks floating in the sky | `shrubs_dry2.tobj` leaf cards at 466 to 487 m with nothing under them on the ray | 1% |
| Horizon, 0 to 700, 30 to 90 | Dense dark pine row; stock has scattered trees on bare hills | `pine_ponderosa` models at 447 m (row 8) | 5% |
| Both verges | Sparse tufts; stock has dense tall dry grass | `grass_dry_tall_1.tobj` sprites, density (row 8) | 25% |
| Right, 1080 to 1280, 0 to 200 | Large white dead tree; stock shows a dark tree at the corner only | `tree_dry_generic_difopa.tobj` at 42 m | 5% |
| Both road edges | Pale ragged shoulder; left yellow line mostly covered | Row 3 | 8% |
| Left far, 0 to 500, 80 to 110 | Guardrail of the other carriageway and marker posts missing | Row 11 | 1% |

### bridge (dE 19.1)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right and far left | Water flat pale turquoise | Row 9 | 20% |
| Near, 0 to 1280, 480 to 720 | Rubble where stock has asphalt | Row 15 | 15% |
| Left near, 0 to 270, 430 to 700 | Two dark barrier pieces with a green strip between them; stock has one concrete median wall | Model mesh 389, `concrete_gs_01_natural.tobj` (`mult...iamod`), vertex alpha 0.55 | 6% |
| Median, 230 to 590, 130 to 420 | Yellow strip on the deck | `/material/terrain/dirt.tobj` (row 7) | 3% |
| Right, 1200 to 1280, 265 to 320 | Large green river-name board close to the lane; stock shows none there | Sign board (generated mesh 933, `ui.rfx`) at 13 m. Placement **not traced** | 1% |
| Left far, 0 to 320, 30 to 170 | Rail bridge pale gray; stock dark steel | `/model/panorama/ca_sf/baybridge.tobj` on a generated mesh (row 2) | 5% |
| Right far | Mountains flat gray; fewer palms | Rows 13 and 8 | 5% |

### tunnel (dE 19.3)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right, 700 to 1280, 60 to 600 | Slope with stone texture; stock has a gray rock cut | Row 10 | 25% |
| Left, 0 to 520, 150 to 600 | Ground in hard diagonal stripes | Row 10 | 15% |
| Right wall, 650 to 1280, 150 to 700 | Gray concrete; stock is rust brown | `concrete_gs_01_natural.tobj`, generated mesh 1568 (row 2) | 8% |
| Both road edges | Pale ragged shoulder | Row 3 | 8% |
| Top right, 1075 to 1120, 0 to 70 | Yellow upright slab | `/material/terrain/dirt.tobj` on generated mesh 1568 submesh 6 (row 7) | under 1% |
| Left wall, 0 to 190, 135 to 165 | Blue-gray; stock rust brown | Row 2 | 1% |

### interchange (dE 14.1)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Left wall, 0 to 430, 95 to 250 | Brown with blue-gray streaks; stock uniform gray block | `generic_bricks_01_difspec.tobj`, `amod`, diffuse 0.52, 0.38, 0.25, generated mesh 1884 (row 2) | 10% |
| Right far wall, 610 to 1280, 95 to 160 | Same brown streaked wall; stock light tan | Same material, generated mesh 1890 | 5% |
| Top left, 0 to 230, 0 to 95 | Gray panelled block; stock has palms and a white building | `metal_plates_gs_02.tobj`, `mult...iamod`, model mesh 476 | 3% |
| Both verges and median | Green bushes and the trees at top right missing | Row 8 | 8% |
| Right, 1210 to 1280, 350 to 420 | Median barrier ends early | Curve row end (row 6 family) | 1% |
| Left edge of the road | Pale ragged shoulder | Row 3 | 5% |

### rest (dE 12.0)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Both verges | Dense pale grass tufts everywhere; stock has sparse tufts and shrubs on orange sand | `grass.tobj` detail sprites (row 8) | 40% |
| Far left, 130 to 520, 100 to 160 | Rest area empty: cars, truck, bus, people missing | Row 11 | 3% |
| Far left, 0 to 280, 115 to 150 | Dark blue band at the horizon | Hole (row 4) | 3% |
| Far right, 880 to 1280, 105 to 130 | Black flat rock shapes | `az_cliff01_gs.tobj` (row 12) | 1% |
| Both road edges | Pale ragged shoulder | Row 3 | 8% |
| Left, 100 to 200, 220 to 300 | Boulder and large green bushes missing; a red-flowering ocotillo stands at 440,150 | Rows 11 and 8 | 3% |

### yard (dE 20.5)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Near, 0 to 1280, 380 to 600 | Orange net fence across the lane | Row 6 | 25% |
| 720 to 1140, 160 to 400; 870 to 1280, 420 to 480; 0 to 350, 430 to 480 | Flat bright green ground | `ter_trans_placeholder.tobj` (row 7) | 8% |
| Right, 760 to 1100, 255 to 420 | Gravel pile drawn as a flat gray patch | `tg1` material (row 14) | 6% |
| Left middle, 0 to 520, 60 to 240 | Silos, loaders, cable drums, pipes missing; an orange fence runs along the rail | Row 11 | 10% |
| Near, 230 to 400 and 880 to 1000, 480 to 720 | Red-orange tracks on the ground | `reddirtroad1.tobj`, `weight.a.decal.over` (row 3) | 4% |
| Sky | Cloud; stock is clear | Row 17 | 20% |

### farmland (dE 43.2)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Whole picture | 1.38 stops too dark | Row 1 | 100% |
| Top, 0 to 1100, 0 to 110 | Dark slab and mountain texture across the sky | `mountains1_semidry` model (rows 1 and 5) | 10% |
| Median, 0 to 640, 130 to 480 | Sky-blue flat patch | Hole (row 4) | 15% |
| Bottom left, 0 to 340, 480 to 700 | Dark green flat block | `ter_trans_placeholder.tobj` on model mesh 267 (row 7) | 6% |
| Right, 740 to 1280, 120 to 350 | Dark ground with pale tufts and conifers; stock has dry yellow grass, an orchard and leafy trees | Ground `nm_grass_dry_patch.tobj`, `wa_sand_gravel.tobj`; trees `coast/tree.tobj` (row 8) | 20% |
| Right road edge | Wide pale gravel shoulder | Row 3 | 5% |

### main_street (dE 39.2)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Whole picture | 2.07 stops too dark, slate sky | Row 1 | 100% |
| Right, 770 to 1250, 175 to 380 | Dense white posts and tilted posts; stock has spaced blue-gray bollards | **Not traced** (two picks hit the lot surface) | 5% |
| Right, 880 to 1060, 110 to 170 | Fire truck missing; parked cars of other models | Row 11 | 4% |
| Left, 335 to 580, 130 to 240 | Pickup and two cars missing | Row 11 | 3% |
| Top, 420 to 600, 15 to 45 | Thin white streak in the sky | Edge of `wa_olympic_ridge_diff` at 800 m (row 5) | under 1% |
| Left edge, 0 to 90, 50 to 310 | Green and white building that stock does not show | **Not traced** | 3% |

### long_view (dE 14.2)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Right, 700 to 1280, 240 to 470 | Three thin bush strips; stock has a dense bush belt | `bush_new.tobj` rows (row 8) | 15% |
| Both verges | Flat orange sand; stock has tufts and small shrubs | Ground `ca_sand_stones_red.tobj`, few sprites (row 8) | 40% |
| Right far, 820 to 1280, 170 to 290 | Fence line and a second road in plain view | Follows from the missing bushes | 4% |
| Far right, 780 to 1280, 120 to 175 | Gray flat ground; stock has purple and orange mountains | Row 13 | 4% |
| Both road edges | Pale ragged shoulder | Row 3 | 8% |

### los_angeles play start (dE 30.5)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Both sides, 0 to 1280, 20 to 350 | Every house white, no wall or roof colour | Row 2: generated mesh 2820, `eut2.dif.spec.mult.dif.iamod.dif.add.env.tsnmap`, colour in `*_color1.tobj` | 35% |
| Top, 150 to 1000, 0 to 110 | Trees behind the houses and the palms missing; a far tower shows | Row 8 (`maple_dense_trees` at 247 m is the one clump drawn) | 8% |
| Kerbs, 400 to 860, 120 to 260 | Trash bins, mailboxes and the fire hydrant missing | Row 11 | 1% |
| Whole picture | 1.45 stops too bright | Row 16 | 100% |

The play picture (`play/la-chase.jpg`) shows the same white houses.

### oakland play start (dE 20.5)

| Position | Defect | Cause | Size |
|---|---|---|---|
| Top, 630 to 1060, 0 to 80 and 130 to 600, 0 to 110 | City skyline picture with a hard left edge; blue towers on the left larger than stock's | Row 5 | 12% |
| Right, 850 to 1280, 255 to 580 | Blurred yellow strip along the wall | Decal `/asset/decal/dirt_decal_04_big.tobj` (`decal.over`, vertex colour 0, 0, 0) over `generic_chalky_soil_dry_gravel_01_01`. Vertex colour ignored or decal tone **not traced** | 5% |
| Right, 700 to 1280, 150 to 480 | Wall base pale blue-white; stock dark concrete | `concrete_gs_01.tobj`, generated mesh 3454 (row 2) | 6% |
| Near road | Lighter than stock, with a darker hard-edged rectangle at 0 to 710, 210 to 265 | `asphalt_granulated_lgt.tobj` on prefab model mesh 869 beside `tx_concrete_mixed_sparse.tobj` ground (rows 15 and 16) | 40% |
| Top, 70 to 240, 10 to 55 and 540 to 660, 50 to 70 | Signal heads dark; stock shows green lights | Row 11 | under 1% |
| Right far, 880 to 1280, 60 to 240 | Barrier rows and a ramp where stock has containers, a crane and a parked truck | Row 11 | 6% |

The play picture (`play/oak-chase.jpg`) shows the same skyline and yellow strip.

## Not checked

- The truck: masked in the set. In both play pictures the cab is black where stock's is red.
- Night, rain, dusk; anything that moves (flicker, pop-in).
- Whether each hole is in the map data or in our build.
- `ots play` reads the cooked store and `ots parity` reads the archives. Only the two city
  starts were looked at through both.
- Both 8 s scripted starts printed `materials not in the store 2`
  (`/font/lcd_italic_0.mat#ff0000`, `#ff9217`) and PLAY FAIL.
