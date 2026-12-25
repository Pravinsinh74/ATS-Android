# ETS2 on cache version 3

State on 2026-12-05. ETS2 cooks, loads and draws through the same code as ATS. The cook is
complete and verified. The picture has the faults listed below; most are shared with ATS and
show more in ETS2 because its cities are denser.

Every command needs `--game <ETS2 folder> --map europe`. `ots fly` and `ots play` read the
packed store (`--cook A:/dev/cache/wts-cook-ets2-3002-ets2drive`; the `-v3` folder below is cooker version 3001 and no longer loads). `ots shot`, `build` and `bench` read the
older loose cache (`--cache DIR`) and cook into it as they go, so give them a different folder.

## Cook

`wts-cook all --defs def/world --defs def/vehicle --cache A:/dev/cache/wts-cook-ets2-v3`, one
run, on a PC that other sessions were using.

| | |
|---|---|
| Cold cook | 140.1 s (models 30.0 s, materials 5.2 s, textures 102.8 s) |
| Warm rerun | 4.3 s |
| Size on disk | 23.3 GiB in 6 packs |
| Archives | 116 mounted, 0 refused |
| Definition files read | 104,117, naming 65,032 models, 1,575 materials, 63,249 textures |
| Models | 64,986 cooked, 46 missing |
| Materials | 67,055 cooked, 0 missing |
| Textures | 111,918 cooked, 60 missing |
| Failed | 0 |
| Entries | 243,959 (215,325 unique blobs) |
| Meshes | 12.18 GiB raw, 3.98 GiB stored |
| Textures | 105.65 GiB raw, 19.26 GiB stored |
| `wts-cook verify` | 243,959 entries, 0 bad, 135.5 GiB decoded in 16.3 s |

Textures by cooked format:

| Format | Entries |
|---|---|
| BC1 sRGB | 47,156 |
| BC3 sRGB | 43,419 |
| BC3 linear | 6,906 |
| BC5 | 6,448 |
| BC4 | 4,764 |
| BC1 linear | 2,303 |
| BGRA8 sRGB | 843 |
| RGBA8 linear | 58 |
| BGRA8 linear | 13 |
| RG16 | 6 |
| BC2 sRGB | 2 |

Nothing was skipped. The 106 missing files are named by definition files and absent from the
install:

- 16 in `/vehicle/ai`, a folder this install does not have;
- 47 truck and trailer parts of content that is not installed (19 Scania R 2016 paint jobs,
  12 Tirsan SRI, 6 Tirsan SKS, 6 DAF XF paint jobs, 3 Scania R, 1 Renault T);
- 4 in `/vehicle/share/models` and 4 single files (a bus driver, `/model`, `/vehicle/machine`,
  a truck upgrade);
- 35 where the folder exists and the file does not (9 textures, 26 models).

## RG16 textures

Six textures, all truck normal maps that SCS stores as two 16-bit channels (DXGI format 35,
`R16G16_UNORM`). The cook keeps them bit for bit: 30 MiB of pixels, 19 MiB stored.

| Texture | Size |
|---|---|
| `/vehicle/truck/daf_xf_euro6/carpaint_n.tobj` | 2048x1024 |
| `/vehicle/truck/mercedes_actros_2014/carpaint_normal.tobj` | 2048x1024 |
| `/vehicle/truck/iveco_hiway/carpaint_normal_16.tobj` | 1024x1024 |
| `/vehicle/truck/iveco_hiway/chrom_normal_16.tobj` | 1024x512 |
| `/vehicle/truck/mercedes_actros_2014/lights_normal.tobj` | 512x512 |
| `/vehicle/truck/upgrade/doorhandle/mercedes_actros_2014/doorhandle_normal.tobj` | 256x256 |

27 materials use them, every one through the `texture_nmap` slot, on 138 truck models. No map
item places any of them. The ATS cache has no RG16 texture, so there was nothing to check there.

What was checked: `ots play --truck-texture <tobj>` puts a texture on the stand-in truck body.
With each of three RG16 maps (DAF at Calais, Actros at Berlin, Iveco at Roma) the body draws an
even yellow, red and green both near one half and blue zero, with no stripes or noise. The path
from store to decode to `R16G16_UNORM` upload to sampling is right.

What could not be checked: whether normals are inverted or flat. The renderer has no normal
mapping (no shader reads `texture_nmap`) and `ots play` draws the truck as boxes, so these six
textures never reach the screen in normal use. Judge the green-channel direction when normal
mapping lands, against a BC5 normal map on the same truck.

## Smoke test

`ots probe cities --map europe`: 1,020 sectors, 5,010,576 items, 1,024 lines, 11.3 s.

`ots play` at Calais (`--at -30340.4,42.2,-5005.6 --truck daf.xf_euro6 --script --hidden
--seconds 20`): starts in 5.81 s, 11 sector loads, 0 failed, 0 models and 0 textures missing
from the store, 503 frames, 6.8 GiB peak RAM. Frame time (39.8 ms mean) was taken with the GPU
shared and means nothing. The script check failed: the truck moved 59 m because the lane it
starts on ends. That is the script, not ETS2.

One ETS2 fault was fixed: truck chassis files that name only `detail_model` (DAF XF Euro 6)
stopped `ots play` with "no model". The loader now accepts either name.

## Pictures

Fly-over shots at six cities, loose cache warm, 0 failed textures in each. Positions are pixel
ranges in the 1920x1080 picture. None of these pictures is good.

**Berlin**
- Water is a flat pale cyan sheet (river, center left and right edge).
- Sky shows through the ground at the bottom right corner, along the canal bend (x 230-330,
  y 200-300) and by the river at the top left.
- White gabled slabs with no windows, left edge (x 30-230, y 250-330) and right (x 1600, y 580).
- A fan of salmon spikes in front of the palace (x 1100-1300, y 660-830).
- Flat cream roofs with no texture detail, bottom center and bottom right.
- Bright green strip along the road (x 430-770, y 430).
- Rows of gray posts in the park (x 1250-1500, y 350-480).

**London**
- Sky shows between ground pieces across the whole picture, and as rectangles in the road at
  the bottom (x 850-900 and x 1110-1200, y 960-1040).
- Pink speckled roof on the viaduct, left (x 40-420, y 430-700).
- Treatment basins are flat cyan (x 850-1150, y 640-740).
- Bright green strip around the warehouse (x 1100-1440, y 530-720).
- Black tree walls, upper left (x 230-900, y 270-330).

**Roma**
- Large sky-colored holes between ground pieces all around the interchange; ground pieces end
  in straight edges and overlap.
- Dark navy hedge bands on the hill (x 600-1350, y 130-240).
- Flat bright green by the fuel station (x 1070-1500, y 700-760) and on the median
  (x 860-900, y 400-500).

**Stockholm**
- A grass sheet with straight edges lies over the rail yard (x 410-1730, y 520-1000); tracks
  run under it.
- Small sky-colored patches on the ground across the industrial area and in the rails
  (x 1210-1340, y 340-380).
- Black tree blocks (x 1340-1550, y 470-520).

**Istanbul**
- A brown tiled sheet hangs over the blocks, center left (x 220-1080, y 290-440).
- A row of flat building pictures stands over a hole (x 70-1900, y 560-700).
- Sky shows through the ground (x 620-1480, y 490-600 and x 580-850, y 700-890).
- Pink untextured patch inside the curved block (x 250-420, y 780-950).
- Bright green strips on the road, right (x 1650-1800, y 740-1000).

**Reykjavik**
- The harbor has no water: sky color fills the center of the picture.
- Checkerboard of dark, sand and grass squares on the hillside (x 1150-1900, y 330-900).
- A long thin slab crosses the center (x 880-1080, y 500-1080).
- White gabled slabs, left (x 90-470, y 220-640), center (x 680-1000, y 310-460) and right.
- Gray mountain with white squares (x 750-1600, y 40-280).
- Bright green strips on the road (x 640-800, y 700-830).

A seventh shot (Athens) was taken and not judged.

## Faults and causes

| Fault | Cause | ETS2 only? | State |
|---|---|---|---|
| `ots play` stops on "no model" | Chassis names `detail_model` only | Yes | Fixed (`wts-drive/src/data.rs`) |
| Bright green strips beside roads and on medians | Road templates and edges use `ter_trans_placeholder.tobj`, a stand-in the game swaps for the texture of the terrain next to the road. No code does the swap. | No. ATS has 128 such materials; ETS2 has 486 on 3,762 models (France, Germany, Italy, Baltic and Black Sea variants), so it shows on most roads. | Open. Needs a texture override per road side through world, stream and render. `plaintex users --path placeholder` lists them. |
| Checkerboard terrain | Painted terrain takes one material per cell (`terrain::cell_materials`) with no blend between corners | No | Open; shows wherever the painting uses contrasting brushes, as in Iceland |
| White slabs and plain roofs | Likely: layered effects (`eut2.dif.spec.mult.dif.spec.iamod...`, `...amod...`) draw their base layer only; at Reykjavik those effects carry 2,050 of 6,828 draws. Not proven per slab. | No | Open |
| Water flat cyan or absent | No water shading. The geometry is built: water is ordinary road, terrain and patch ground with a water material (see "Water" below). | No | Open, shading only |
| Sky through the ground | Three causes, see "World-building pass" below: prefab node ground with no corner model was never built (fixed); backdrop areas the map leaves open; holes with no cause found yet | No | Partly fixed |
| Black trees | Leaf materials drawn without their lighting | No | Open |
| Cold `ots shot` reports failed textures | Two threads cooking one path shared a temp file name | No | Fixed (`wts-cook/src/cache.rs`) |
| Three R8 ground textures draw gray | Single-channel texture shown as-is | Not checked on ATS | Open |
| Fallback ground texture | `FALLBACK_GROUND` in `wts-world/src/build.rs` is an ATS path that ETS2 does not have | Yes | Open, small |
| `shoulder_space_*` of road looks | Never read | No | Open |
| Stockholm grass sheet | Terrain and road items 9 to 12 m above the yard (`profile25`, 67 m of ground; a road at 12.2 m). Rail portals stand at its edge, so it reads as a real lid over the tracks. Not a proven fault. | Unknown | Needs a game picture |
| Reykjavik slab | Likely the curve item `2000o` (294 m long, at -73040, -98961). The strip model is drawn as placed. Not proven wrong. | Unknown | Needs a game picture |
| Istanbul tiled sheet, Berlin spikes | Not found | Unknown | Open |

Effects: the ETS2 cache has 488 material effects and the ATS cache 421. 159 effects (1,036
materials) are in ETS2 only, most of them vehicle effects because the ETS2 cook includes
`def/vehicle`. The ones the map uses: `eut2.decalshadow` (78 materials), `eut2.dif.tg0` (19),
`eut2.dif.shadow.tg0` (18), `eut2.dif.flat` (8), `eut2.dif.weight.dif.tg0` (6),
`eut2.unlit.tex` (5). The renderer treats every effect as a base texture, so none of these
fails; none is drawn as the game draws it.

## World-building pass (2026-12-05)

The six shots were taken again from fixed poses, since the first set's poses were not kept. All
use `ots shot --game <ETS2> --map europe --look 0,25 --radius 900` at 1920x1080:

| City | `--at` |
|---|---|
| Berlin | `11228.7,160,-9750` |
| London | `-39546.9,240,-11300` |
| Roma | `6261,120,49800` |
| Stockholm | `24794.6,140,-47650` |
| Istanbul | `75753,140,47900` |
| Reykjavik | `-73021,125,-98650` |

Positions below are pixels in these pictures, so they differ from the list above.

### Causes, ranked by how much of the picture they spoil

| # | Cause | Where it shows | ATS group in `parity-set.md` | State |
|---|---|---|---|---|
| 1 | Prefab node ground with no corner model was never built. ETS2 forks, exits and fuel stations carry up to 250 m of ground on a node (`dlc_it_24` 250 m, `dlc_it_148` 143 m, `dlc_it_31` 130 m) and no corner model. The builder only made ground where a corner model exists. | Roma: the holes beside the interchange ramps and all around the fuel station. London: holes beside the junctions. | Sky through the ground | Fixed, commit b170a81 |
| 2 | Backdrop areas the map leaves open. The Reykjavik center holds models scaled to 0.6 and 0.8 and cut planes, with no ground item under them (`ots probe cover` returns nothing there). Shots from 120 to 240 m up look into places the road never shows. | Reykjavik center; Berlin bottom left and bottom center; Roma left edge and bottom right corner | None: the ATS spots are at road height | Not a fault in world building. Judge ETS2 from road height. |
| 3 | Holes with ground items nearby and no cause found. | Roma around the mall (x 190-960, y 540-900) and inside the interchange (x 780-1000, y 330-400); London between lots (small, across the picture) | Sky through the ground | Unknown |
| 4 | Terrain-transition placeholder texture is drawn as is. | Roma fuel station (x 1040-1530, y 490-780); London, Istanbul, Reykjavik road edges | Green road-edge strips | Cause known. Needs a texture override per road side through world, stream and render, so it is outside this pass. |
| 5 | One material per painted cell, no blend. | Reykjavik hillside (x 1150-1900, y 330-900); Roma top right (x 1380-1900, y 240-330) | Wrong ground patches | Cause known. The blend is shading work. |
| 6 | Water material drawn as a flat base color. | Berlin river and canal; Istanbul sea, left; Reykjavik, left | Bridge spot | Cause known, shading. Geometry is built. |
| 7 | Building and leaf materials: white slabs, pink roofs, black or navy tree walls. | Berlin slabs (x 300-530, y 440-620 and others); London viaduct roof (x 0-500, y 410-760) and black fences; Roma hedge bands (x 880-1290, y 190-270); Stockholm tree blocks (x 800-1350, y 420-470) | Vegetation and building groups | Shading. Passed to the parity worker. |
| 8 | Single items: Stockholm lid, Reykjavik strip, Istanbul tiled band (x 320-1000, y 260-340), Berlin billboard tree (x 1380-1430, y 560-630). | One place each | None | See the table above |

Things checked and ruled out:
- The pre-907 single-curve layout is never built. Every curve probed in the six ETS2 areas is
  the multi layout, which is built, so this is not a cause here.
- No map item type holds water.

Not built by any code yet, found while reading the builder: road `railings`,
`center_material`, road-side `models` and `shoulder_space`; Buildings `height_offsets`,
`stretch_coef` and `look`; Hookup, Mover, AnimatedModel and Hinge items. Railings are the
likely cause of the ATS "broken barriers and fences" group. None was started in this pass.

### The fix

`rw_catalog::ppd` now returns each node's terrain points per model variant (header counts at
0x18 and 0x1c, tables at 0x44, 0x48 and 0x4c; layout from ConverterPIX `prefab.h` and the PIP
"TerrainPoints" section of SCS Blender Tools). `wts-world/src/sidewalk.rs::outline_ground`
builds the grid: one row per outline point, columns stepping away from the prefab by the
terrain profile's widths. Two facts were measured on stock data, not taken from a source:

- The stored grid always has `size_y` = outline points - 1 and `size_x` = the profile's column
  count (Roma: 10 points and 130 m give 12x9; 26 points and 143 m give 12x25).
- The stored point normal is the surface's up vector. The ground runs along the outline's
  tangent crossed with it. The first version read the normal as the outward direction, sent
  every strip toward world +X and covered the Roma fuel station lot.

Nodes that do have a corner model keep the old path. Their grids (12x1, 2x4) do not match the
prefab's own outline.

### ATS scores before and after

`ots parity --ours-only` on the twelve spots, game pictures reused. Before is commit ff8cefa.

| Spot | dE all before | dE all after | Cells that moved |
|---|---|---|---|
| `barstow` | 22.6 | 22.6 | none |
| `desert_i15` | 18.9 | 18.9 | none |
| `forest` | 19.6 | 19.6 | none |
| `grade` | 15.7 | 15.7 | none |
| `bridge` | 23.1 | 23.1 | none |
| `tunnel` | 23.5 | 23.5 | none |
| `interchange` | 19.0 | 19.0 | none |
| `rest` | 25.6 | 25.6 | none |
| `yard` | 24.4 | 24.4 | buildings 15.7 to 15.8 |
| `farmland` | 47.3 | 47.3 | vegetation 20.0 to 19.9, stops -1.80 to -1.81 |
| `main_street` | 41.4 | 41.4 | none |
| `long_view` | 16.1 | 16.1 | db +0.4 to +0.5 |
| **mean of 12** | 24.8 | 24.8 | sky 20.4, road 17.6, terrain 16.7, vegetation 19.1, buildings 15.7 in both |

The fix does not move the ATS pictures. `ots play --spot barstow --script --hidden` prints
PLAY PASS after the merge with main.

### After-pictures: what is still wrong

**Roma**
- Sky holes around the mall (x 190-960, y 540-900), left edge (x 0-250, y 400-560), inside the
  interchange (x 780-1000, y 330-400) and bottom right corner (x 1500-1750, y 980-1080).
- Bright green around the fuel station (x 1040-1530, y 490-780).
- Dark ground steps where pieces meet at different heights (x 1100-1500, y 370-520).
- Navy hedge bands (x 880-1290, y 190-270); checkerboard ground (x 1380-1900, y 240-330).
- Black glass front on the mall (x 640-830, y 730-840).

**London**
- Small sky holes between lots across the picture, largest at x 180-560, y 620-720 and
  x 1310-1420, y 440-640.
- Pink speckled viaduct roof (x 0-500, y 410-760).
- Black fence runs (x 640-1000, y 960-990 and x 310-490, y 840-960).
- Bare trees with no leaves, bottom center and right.
- Bright green edge on the warehouse lot (x 1080-1370, y 490-620).

**Berlin**
- Sky-colored areas at the bottom left (x 130-700, y 700-1080) and bottom right
  (x 1300-1900, y 620-1080).
- Flat pale cyan water in the canal and river.
- White slabs with no windows (x 300-530, y 440-620; x 690-760, y 780-960; x 1590-1760,
  y 510-630).
- A flat tree picture standing alone (x 1380-1430, y 560-630).
- Flat cream roofs, bottom right (x 1030-1340, y 700-880).

**Stockholm** (unchanged by the fix)
- Grass sheet over the rail yard (x 580-1500, y 450-800), sky color in the portals under it.
- Black tree blocks at its far edge (x 800-1350, y 420-470).
- Sky patches on the industrial ground (x 0-560, y 290-640).
- Tree cards standing in a line on the right (x 1460-1780, y 360-540).

**Istanbul**
- Brown tiled band over the far blocks (x 320-1000, y 260-340).
- Sky holes behind the tree line (x 650-880, y 520-600) and right of the railway
  (x 1690-1920, y 540-760).
- Flat pale cyan sea, left (x 0-520, y 400-1080).
- Pink patch inside the curved block (x 440-540, y 580-670).
- Far apartment rows stand as flat fronts (x 0-1900, y 330-500).

**Reykjavik**
- Sky color fills the center (x 560-1700, y 380-1080); models stand in it with nothing under
  them. Cause 2.
- Checkerboard hillside (x 1150-1900, y 330-900).
- Long thin strip across the center (x 900-1230, y 420-1050).
- White slabs, left and center; gray mountain with pale squares (x 800-1480, y 130-300).
- Pale cyan sheets on the left (x 0-640, y 230-420).

### Water

No map item type holds water. Water is ordinary ground: the terrain of road and terrain items
and bezier patches, painted with a water material token (`water_02_rsc`, `water_05_rxc`,
`water_01_rxc` and others) whose material uses a water effect. `wts_formats::material`
already classes these as `MaterialClass::Water`. The surface is flat because the author placed
the items flat at water level.

So the geometry is already built by the terrain path, and nothing was added. The renderer
needs:
1. A water effect for `MaterialClass::Water` draws: the material's own colors and wave
   textures, a reflection of the sky, and a fade toward the horizon color.
2. Blending and depth: drawn after opaque ground, no depth write, so shore ground under the
   sheet shows at shallow angles.
3. No cell-material checkerboard on water quads: a water cell next to a ground cell needs the
   same corner blend as cause 5.

## The 909 uncompressed textures

909 textures are stored as plain pixels: 3,361 MiB of pixels, 406.9 MiB stored (1.7% of the
cache).

| Where | Count | Pixels | Stored |
|---|---|---|---|
| `/vehicle/truck` (paint jobs, flags, flake patterns) | 649 | 3,182 MiB | 314 MiB |
| `/model/sign` | 208 | 165 MiB | 90 MiB |
| `/vehicle/bus` | 15 | 1.4 MiB | 0.1 MiB |
| `/material/custom` | 8 | 4.6 MiB | 0.6 MiB |
| Other | 29 | 8 MiB | 2 MiB |

840 are BGRA8 sRGB, 9 BGRA8 linear, 54 RGBA8 linear and 6 RG16. 459 have alpha at 255
everywhere and 89 are gray. In the truck set, 74.6% of 4x4 blocks hold one color, which is why
zstd already brings them to a tenth.

Lossless routes, measured on all 909 at zstd 3 with `plaintex routes`. Every route decoded back
to the same bytes.

| Route | Stored | Change | Decode, one core |
|---|---|---|---|
| Pixels as today | 406.8 MiB | | 248 MiB/s |
| One plane per channel | 384.8 MiB | -5.4% | |
| Each pixel minus the one to its left | 360.2 MiB | -11.5% | 233 MiB/s |
| Planes, median-edge predictor | 315.9 MiB | -22.4% | 81 MiB/s |
| Same after subtracting green | 308.2 MiB | -24.2% | 75 MiB/s |

A lossless route exists. The best one saves 99 MiB, 0.4% of the cache, and decodes at a third
of the speed. Left-pixel delta saves 47 MiB at nearly the same decode speed and is the one to
take if any. Neither is in the cook: another worker is changing material storage and a format
change belongs with that. zstd 19 was not measured.

## Drivability pass (2026-12-05)

Worker `ets2drive`. Goal: an ETS2 truck that stays on the road in a scripted drive in three
cities. Cook used: `A:/dev/cache/wts-cook-ets2-3002-ets2drive` (cooker version 3002; the
`wts-cook-ets2-v3` store is version 3001 and the current program refuses it). Cold cook 101 s,
0 failed, 24.3 GiB.

### Why the truck left the road, by cause

| # | Cause | Where it showed | Fix |
|---|---|---|---|
| 1 | Roads with an old look had no surface. The 32 looks in `road_look.sii` (Britain is built from them) name no template model, and the builder only laid template models. | London: the truck fell through 30 m from its start and was 3,237 m under the map after 35 s. | `wts-world/src/legacy_road.rs` lays the surface from the look's widths and texture coordinates with the road item's `road_material`. |
| 2 | Visibility areas were ignored. An area lists items, and a flag says whether they show only from inside its rectangle. Backdrop meant for one viewpoint was drawn and solid everywhere. | Berlin: a 23 m forest wall across a bridge 113 m from the start, listed by an area 770 m away. | `wts-world/src/visibility.rs`: each child keeps the state a viewer standing at it would see. |
| 3 | A model item whose rotation or scale is not a number became a NaN instance. It collides near and far and draws nothing. | Roma: the truck jammed 15 m from its start on an exit ramp (722 steps in contact). Berlin: a plane tree at 10449.6, -10373.1. | `build.rs` `dquat` and `basis` treat such values as not turned and not scaled. |
| 4 | Bezier patch control points were turned by the node's rotation. They are offsets in world axes. | Roma: the largest hole in the city, about 80 m across at 6167, 49623. | `build.rs` `patch`. |
| 5 | The prefab payload arrays (`corners`, `node_terrain`, `quads`) were indexed by the item's node order. They follow the descriptor's node order. Of 188 Roma and London nodes where the two differ, the stored grid fits the outline for 187 by descriptor index and 76 by item index. Barstow has no such node, so ATS is unchanged there. | Roma: a wedge at 6361, 49737 and a hole at 6019, 49499. | `sidewalk.rs` `prefab_corners`. |

Roma ground map (1 km square around 6261, 49500, 8 m cells, `what_at --holes`): 2,464 empty
cells before, 2,136 after causes 4 and 5. About 1,900 of those are the two backdrop edges of
the square. Largest enclosed gaps left: 3,136 m2 at 6593, 49603 (walls and tree walls around
it and no ground item, so backdrop), 1,792 m2 at 6136, 49834 and 1,408 m2 at 6712, 49716
(not examined).

### Scripted drives

`ots play --game <ETS2> --map europe --cook <3002 store> --truck daf.xf_euro6 --script
--cruise 30 --seconds 180 --hidden --mute --city <name>`, with `--route-follow` where marked.
One run each, GPU shared with other sessions. The three passing rows are from the branch after
its last merge of main (prefab list order from main, 7e19aae); the failing rows and the Roma
ground map are from before it.

| City | Mode | Result | Driven | Worst off lane | Steps touching an obstacle |
|---|---|---|---|---|---|
| London | lane-follow | PLAY PASS | 844 m (a 168 m loop) | 0.70 m | 0 |
| Roma | route-follow to Ancona | PLAY PASS | 1,784 m | 0.96 m | 0 |
| Paris | route-follow to `laurent` | PLAY PASS | 1,966 m | 1.11 m | 0 |
| Berlin | route-follow to Winsen | PLAY FAIL: 5.05 m off the lane (limit 5.0) | 1,964 m | 5.05 m | 0 |
| Berlin | route-follow to Dresden | PLAY FAIL: rolled over at 49 s | 596 m | 7.93 m | 406 |
| Berlin | lane-follow | prints PLAY PASS, but stood against a wall from 30 s on | 226 m | 0.83 m | 9,282 |
| Stockholm | route-follow to Gavle | PLAY FAIL: stopped by an obstacle | 438 m | 4.44 m | 7,923 |

In all seven runs the truck waited 0 frames for ground and nothing was missing from the store.

ATS `just drive-check` on the merged branch: PLAY PASS (Barstow, no sector late, nothing
missing from the store).

### What is still wrong in the chase pictures

The pictures are in `run/ets2drive/<city>N/chase.png` on the worker's checkout, not in the repo.

**London** (`londonF`, roundabout)
- Truck is drawn as boxes (x 850-1060, y 470-800).
- Black band along the kerb on the left (x 0-1140, y 410-750) and the right (x 1510-1920,
  y 400-460).
- Bare trees with black, jagged edges (x 0-520, y 0-400).

**Roma** (`romaF`, motorway toward Ancona)
- Sky-colored strip in the median left of the truck (x 0-900, y 400-890): no ground there.
- Black top panels on both noise walls (x 0-1050, y 355-395 and x 1060-1920, y 355-470).
- Gantry signs are blank green boards (x 900-1090, y 288-322) and black boards (x 710-840,
  y 290-322).
- A small black object hangs over the left carriageway (x 670-695, y 482-492).
- Bushes stand on the paved shoulder (x 1240-1320, y 520-630 and x 665-695, y 390-425).
- Truck is drawn as boxes.

**Paris** (`parisF`, ring road)
- Sky-colored strips in the median (x 0-480, y 630-880 and x 730-830, y 445-500).
- Bright green placeholder strip along the left road edge (x 340-860, y 430-1080).
- A concrete barrier lies sunk into the left edge of the truck's lane (x 650-900, y 410-1080).
- Sky-colored patches on the hill to the right (x 1200-1380, y 320-350) and a black shard
  on the grass (x 1550-1700, y 520-560).
- Tree blocks drawn near black (x 570-720, y 240-300 and x 1340-1520, y 250-330).
- Blank sign board (x 750-805, y 240-275). Truck is drawn as boxes.

**Berlin** (`berlin7`, lane-follow run, stopped)
- A forest picture 89 m tall stands across the road in front of the truck (x 0-1920,
  y 0-620). It is curve `2d004` (a tree wall) from 10303.7, 38.7, -10003.6, 56 m long, and
  its far node lies about 42 m lower. No visibility area lists it.
- Gap between the road and the left carriageway, dark green inside (x 0-500, y 590-800).
- Black strip under the kerb on the right (x 1380-1560, y 640-1080).

The London and Roma fly-over pictures were retaken from the poses in "Pictures"
(`run/ets2drive/shots/*-after.png`). London: the roads are whole. Small sky rectangles remain
at x 70-190, y 825-840; x 860-900, y 755-775; x 1360-1410, y 875-915; x 1780-1830, y 765-778
and beside the right boulevard (x 1290-1400, y 470-640). Roma: the mall lot is whole. Sky
slivers remain at the left edge (x 0-190, y 400-560), under the bridge (x 820-940,
y 350-370) and at the bottom right (x 1510-1670, y 975-1025 and x 1210-1250, y 920-1010).

### What still blocks ETS2 parity for driving

1. Berlin and Stockholm do not pass. Berlin toward Winsen drives 1.96 km upright with no
   contact and fails only the lane limit, by 5 cm, at one junction about 780 m in. The figure
   is the same at cruise 30 and 25, so the route's lanes jump there (lane graph, `wts-nav`).
   Toward Dresden the truck hits a bridge railing after a junction near 9716, -9800 and
   rolls. Plain lane-follow heads east into the forest wall above. Stockholm was not examined.
2. Tree-wall curves that dive under the ground and belong to no visibility area. Cause not
   found.
3. Visibility areas are applied once, at build time. Backdrop meant to be seen from inside a
   rectangle is missing when the camera is there. The real rule needs the camera each frame.
   The lane graph still has lanes on roads the areas hide.
4. Old-look roads have no painted lines and no kerb, and the texture repeat along the road
   is assumed (one per 10 m).
5. London has no route to another city (`--route-follow` stops with "no route from the
   start"), so its pass is plain lane-follow.
6. The ETS2 truck is drawn as boxes.
7. No stock ETS2 picture exists to compare any of this against.

Probes added: `cargo run --release -p wts-world --example what_at` (what stands at a point;
`--holes` prints a ground map and the largest gaps) and `ots probe vis X Z R [children]`.

## Drivability pass 2 (2026-12-06)

Worker `ets2drive2`, branch `ots-ets2drive2`. It took the five open faults of the first pass
and found each cause by position. Two are fixed, one is fixed in part, two are map data and
not builder faults as far as public data shows.

### The check that passed a standing truck

The scripted run printed PLAY PASS at Berlin while the truck stood against a wall for 150 s:
it had driven over 100 m first and stood upright near a lane. `crates/wts-app/src/stall.rs`
now tracks the longest stretch with throttle above 0.2 and speed under 0.5 m/s; over 5 s
fails the run and prints where it stood. The summary also prints where the truck was
furthest from its lane and which lane it followed. `OTS_LOG_EVERY=<seconds>` sets the log
interval (default 5).

### Causes by position

1. **Berlin lane-follow stops at 10302, -9988: the map closes the road there.** Tree-wall
   curve `2d004` runs from 10316.3, -9968.1 to 10303.7, -10003.6 and on to 10319.8, -10056.7,
   across the carriageway, with barrier curve `blkw_14005` and kerb curves `1403c` beside it.
   Both nodes of the tree wall stand at 38.7 to 38.8 m; the first pass's "far node 42 m
   lower" was wrong (the low triangles are the model's `_ext` parts). The lane graph still
   has lanes through the closure, so plain lane-follow drives into it. Not a builder fault.
   The run now fails, as it should.
2. **Berlin to Winsen, 5.05 m off lane at 9330, -9990: the measure, not the truck.** The
   route changes lane there between two lanes 4.5 m apart, and the offset was measured
   against the new lane from the moment of the switch. The autopilot now measures against
   the nearer of the old and the new lane until the truck is within 1 m of the new one.
   Worst offset is now 2.24 m.
3. **Berlin to Dresden, roll at the bridge near 9716, -9800: side ground lay as a lid over
   an underpass ramp.** The slow road at 9691.1, -9820.6 (look `blke_40`) carries 80 m of
   flat side ground at 41.4 m. Under it the route's ramp (lanes 558198, 559368, 557778) drops
   from 41.4 to 35.1 m. The truck rode onto the lid and fell off its end. `RoadIndex::uncover`
   now takes away ground triangles that lie 1.5 to 4.5 m above another road's carriageway.
   This is our own rule; nothing public says how the game keeps that ground off the ramp.
   The truck now follows the ramp down. **Still failing:** about 60 m further, at 9716, -9756,
   the truck is thrown 1.3 m up (road 35.98 m, truck 37.6 m), its body touches the ground and
   it rolls or stands at 9717.9, 36.4, -9749.1. `what_at` lists only road there. Cause not
   found.
4. **Stockholm to Gavle, stopped at 25915, -48499 after 438 m: a railing model set down
   whole.** Buildings row `dlc_no_10` uses `/model2/wall/concrete_wall/concrete_wall_01_sc.pmd`:
   a 45 m model made of three 15 m parts (`start`, `center`, `end`) plus collision stand-in
   parts (`*col*`). It was set down whole on a 28.2 m row, so 17 m of wall stood in the lane.
   Railing models (`railing_model: true`) whose three parts lie apart along Z are now laid
   part by part: `start`, as many `center` as fit, `end`, with `+Z` along the row. The
   stand-in parts are no longer drawn. Survey (`railing_survey` example): 491 of 909 ETS2
   railing models and 142 of 433 in ATS are built that way; `start` is at the low Z end in
   456 of the 491. **Still failing:** the truck now drives 1,881 m and stops at
   24551.3, 9.5, -48462.8, where a pier of curve `2k000`
   (`/model2/bridge/un_generic_bridge_bottom_01.pmd`, first part `start2`, centre `2_2_5m`,
   scale 0.55, from 24542.0, 19.8, -48461.8) hangs down to 11.2 m over a ramp at 10.2 m.
   Cause not found; curve models may need the same part layout as railings.
5. **Roma, three enclosed ground gaps: no map item puts ground there.** `ots probe cover`
   lists no item at all at 6593, 49603 and at 6712, 49716. At 6136, 49834 the two candidates
   end short: prefab `dlc_it_2` ground reaches 50 m and is 85.4 m away; road `template46`
   terrain reaches 70 m and is 99.8 m away. Whatever fills these in the game is not in the
   item data read so far. No picture was taken and the hole map was not re-run.

Builder version is 16 (sector caches from before are rebuilt).

### Scripted drives

Same command as the first pass, 180 s at cruise 30, one run each, GPU shared with other
sessions. All rows are from the code of this pass before its merge of main.

| City | Mode | Result | Driven | Worst off lane | Steps touching an obstacle |
|---|---|---|---|---|---|
| Berlin | route-follow to Winsen | PLAY PASS | 1,795 m | 2.24 m | 0 |
| Berlin | route-follow to Dresden | PLAY FAIL: rolled over at 54.5 s at 9716.6, -9754.3 | 562 m | 3.86 m | 0 |
| Berlin | lane-follow | PLAY FAIL: stood under throttle 147.5 s from 22.5 s at 10302.3, -9987.8 | 226 m | 0.83 m | 9,273 |
| Stockholm | route-follow to Gavle | PLAY FAIL: stood under throttle from 163.1 s at 24551.3, -48462.8 | 1,881 m | 2.25 m | 120 |
| London | lane-follow | PLAY PASS | 845 m | 0.70 m | 0 |
| Roma | route-follow to Ancona | PLAY PASS | 1,774 m | 0.96 m | 0 |
| Paris | route-follow to `laurent` | PLAY PASS | 1,965 m | 1.14 m | 0 |
| Wien (new) | route-follow | PLAY PASS | 2,124 m | 2.24 m | 0 |
| Amsterdam (new) | route-follow | PLAY PASS | 1,748 m | 2.79 m | 0 |
| Warszawa (new) | route-follow | PLAY PASS | 2,044 m | 1.19 m | 19 |
| Prague (new) | route-follow | PLAY PASS | 1,894 m | 2.24 m | 0 |
| Munchen (new) | route-follow | PLAY PASS | 2,127 m | 2.24 m | 0 |

In all twelve runs the truck waited 0 frames for ground. The 2.24 m figures are route lane
changes (half the gap between two lanes), not drift. Warszawa's 19 contact steps were not
traced to a position. An earlier Dresden run of the same code stood at 9717.9, -9749.1
instead of rolling: the fault is the same, the outcome varies.

**Warszawa** (`f-warszawa/chase.png`, positions in a 960 px preview): dark bands across the
road (x 0-700, y 180-540); a rough gravel texture under the crossing stripes on the right
(x 580-960, y 240-380); blue patches beside the left fence (x 230-300, y 215-245) and at
x 530-570, y 195-205; the truck is not drawn.
**Wien** (`f-wien/chase.png`): bright green placeholder strip at the kerb, bottom right
(x 690-790, y 470-540); the truck is not drawn.
**Amsterdam** (`f-amsterdam/chase.png`): the top half of the tree walls on the right is near
black (x 615-960, y 0-150); black gap strips along both kerbs (x 0-360, y 215-500 and
x 440-700, y 215-540); pink placeholder center line (x 320-440, y 215-540); the truck is
not drawn. Prague and Munchen pictures were not read.

ATS `just drive-check` after the merge of main, with `--vsync` (the owner's GPU limit that
day): PLAY PASS (Barstow, no needed sector late, nothing missing from the store). Its frame
times are capped and are not a measurement; the ETS2 drives were not rerun after the merge.

### What the pictures at the fixed spots show

In `run/ets2drive2/` on the worker's checkout, not in the repo. Both were taken with
`OTS_COLLIDE_LINES=1`.

**Berlin, the ramp under the bridge** (`b3-dresden-lines/chase.jpg`)
- The ramp is open: road surface runs down under the bridge deck.
- Lid ground remains under the bridge where the ramp is more than 4.5 m below it.
- The truck is not drawn.

**Stockholm, the second stop** (`s3-gavle-lines/chase-brake.jpg`)
- Two blue-outlined collision prisms hang over both lanes (x 300-750, y 0-360 in the
  1280 px preview): the bridge pier parts of curve `2k000`.
- The truck is not drawn. Lane marks are pink (placeholder).

No picture was taken at the fixed wall spot (25917, -48505).

### What is still open

1. Berlin to Dresden: the jump at 9716, -9756.
2. Stockholm to Gavle: the pier at 24551, -48462.
3. Lanes run through places the map closes with walls and barriers (Berlin 10302, -9988).
4. Railing models with parts not apart on Z, and buildings that are not railings, are still
   set down whole with `-Z` along the row and X centered. Not checked against any spot.
5. The lid rule and the railing layout were not checked for their effect on ATS pictures,
   only on the Barstow drive check.
6. Sector build time with the railing models loaded was not measured.
7. Route-follow runs hold about 18 GiB of private memory from the start.
8. (Fixed in pass 3.) The ETS2 truck was not drawn in chase pictures.

## Drivability pass 3 (2026-12-06)

Worker `ets2drive3`, branch `ots-ets2drive3`. Of the four jobs: two fixed, one fixed in effect with the cause only partly known, one is map data.

1. **The ETS2 truck was not drawn: two key names and a missing preset.** ETS2 chassis and cabin units name the model `detail_model`, not `model`, so no chassis or cabin part existed and nothing was placed (0 instances, 0 draws). The DAF's `data.sii` also lists cabin and interior as required slots with no defaults. `truck_model::load` now reads `detail_model`, and with no cabin default and no `--truck-preset` it loads the game's showroom truck `def/vehicle/truck_desktop/<truck>.sii` (the file `--truck-preset` takes, docs/teaser.md). The ETS2 cab calls the seat spot `interior1` and the wheel `swheel`; both are aliased to `interior` and `steering_w`. At Berlin: 35 parts, 40 instances, 92 draws; chase and cab views show the truck (`run/ets2drive3/a/chase.view.png`, `interior.view.png`). Defect still visible: `doorstep` finds no locator on this cab, so the step is not drawn.
2. **Berlin to Dresden, thrown 1.3 m up at 9716, -9756: the truck's upper body corners.** The body contact casts from each of eight box corners, from 1.5 m above the corner, 2.2 m down. For the four top corners that start is under any slab less than 1.5 m over the roof. The underpass lid of pass 2 (side ground at 41.4 m, edge at z -9756, 5.4 m over the ramp) is such a slab: the cast hit its top face, read the roof corner as sunk 1 m into ground and pushed the truck up. `ground_scan` (new `wts-app` example, a downward ray grid over `wts_drive::collision`) found no surface at the wheels higher than 36.1 m, which ruled out the road. `wheels::body_ground` now casts the top corners from 0.3 m above and 1.0 m down. The truck follows the ramp and does not touch the ground. The run then goes 1,340 m and stops somewhere else (open item 1).
3. **Stockholm to Gavle, pier at 24551, -48462: a bridge-bottom cap over a ramp.** Curve `2k000` (`un_generic_bridge_bottom_01.pmd`) holds pier caps 21 m wide and 15.66 m deep (`start2`, `end2`; `model_parts` example lists the part boxes) and the item scales it 0.55, so the cap hangs 8.6 m below the deck at 19.8 m, to 11.2 m: 2 m above terrain and 1 m over the ramp lane (10.2 m) the route uses under the bridge. `ground_scan` shows no ground there, so the stop came from the obstacle built from the cap's walls. The map's real supports are separate pillar models. Whether the game scales the cap's depth is in no public source I found. Rule taken (ours): curve models under `/bridge/` named `*_bottom_*` get their own mesh class `Decor` and no obstacle; they are still drawn, so the cap still hangs in the picture. Builder version 17. The truck drives 2,020 m with 0 obstacle contacts. Picture from before the rule: `run/ets2drive3/gavle/chase-brake.view.png` (cap with blue outline over the lane).
4. **Berlin lane-follow at 10302, -9988: the map data does not mark the closure.** Lanes both sides (558853 and 558854 east; 559378 and 559381 west) are in the main network, joined by prefab `ch_4200s` curves 0 to 3. The two roads' item flags differ only in bit 28, which is set on ordinary open roads elsewhere in Berlin; node and curve flags show nothing. The SCS wiki's road properties list "No AI vehicles", "GPS Avoid" and "Show in UI map" but no closure flag; no public map-format page found names one. Left as is: lane-follow into the tree wall fails.

### Scripted drives (final binary, own sector cache, 180 s at cruise 30, one run each)

| City | Mode | Result | Driven | Worst off lane | Obstacle steps |
|---|---|---|---|---|---|
| Berlin | route-follow to Winsen | PLAY PASS | 1,979 m | 2.24 m | 0 |
| Berlin | route-follow to Dresden | PLAY FAIL: stood under throttle 33.9 s from 136 s at 9649.2, 44.0, -9135.8 (also memory growth and sectors not drawn, cold cache) | 1,342 m | 4.21 m | 2,739 |
| Berlin | lane-follow | PLAY FAIL: stood 147.4 s from 22.6 s at 10302.3, -9987.8 (map closure) | 226 m | 0.83 m | 9,263 |
| Stockholm | route-follow to Gavle | PLAY FAIL only on memory growth 13,174 to 16,878 MiB | 2,020 m | 2.24 m | 0 |
| London | lane-follow | PLAY PASS | 844 m | 0.70 m | 0 |
| Roma | route-follow to Ancona | PLAY PASS | about 1,780 m | 0.96 m | 0 |
| Paris | route-follow to `laurent` | PLAY FAIL only on memory growth 8,020 to 10,230 MiB | 1,966 m | 1.21 m | 0 |
| Wien | route-follow | PLAY PASS | 2,121 m | 2.24 m | 0 |
| Amsterdam | route-follow | PLAY PASS | 1,788 m | 2.75 m | 0 |
| Warszawa | route-follow | PLAY PASS | 2,130 m | 1.23 m | 0 |
| Prague | route-follow | PLAY PASS | 1,960 m | 2.24 m | 0 |
| Munchen | route-follow | PLAY PASS | 2,133 m | 2.24 m | 0 |

Eight PASS, four FAIL (two of them only the memory check). The memory failures were not rerun: the builder version bump made every sector cache cold in the new cache folder, so sectors were built during the runs. Not confirmed as the cause. `just drive-check "--vsync"` after the merge of main: PLAY PASS.

### Still open

1. Berlin to Dresden stands at 9649.2, 44.0, -9135.8 at the mouth of a roofed hall (prefab `ger_hw3_r2_merge_double`): hard hit (22.8 mph), 2,739 contact steps, but the collision-lines picture (`run/ets2drive3/dresden2/chase-brake.view.png`) shows no outline near the truck. Source not found.
2. Bridge-bottom caps are drawn hanging over the ramp.
3. The Berlin closure exists only in scenery.
4. `doorstep` has no locator on the ETS2 DAF cab; `interior2` was not checked.
5. The ground change and the builder version were not compared on ATS pictures.

## Drivability pass 4 (2026-12-06)

Worker `ets2drive4`, branch `claude/ots-ets2drive4-ec8d7c` (cut from `ots-ets2drive3`). Five review fixes, then the Duisburg stall.

### Review fixes

1. **Builder version.** `BUILDER_VERSION` is 18. Pass 3 changed what a cached sector stores and left it at 17.
2. **Top body-corner casts.** Pass 3 shortened the four top corners' cast to start 0.3 m above the corner for every truck and trailer, so a rolled body more than 0.3 m under the surface got no hit. `body_ground` (`wts-drive/src/wheels.rs`) now uses the short cast only while the body's up axis has y above 0.5; otherwise all eight corners cast from 1.5 m above, 2.2 m long. Two unit tests: an upright roof ignores a slab 1 m overhead; a rolled roof finds ground 1 m above it. Dresden still has no jump (up.y 1.000 for the whole run, body never touched). ATS: Barstow `--fixed-step` hash `f1bdb7a09077d515`, the same on this branch twice and on main's binary.
3. **The `Decor` rule for bridge bottoms.** Curve models whose path holds `/bridge/` and `_bottom`: ETS2 has four (`un_generic_bridge_bottom_01`, `_02` and their one-sided forms; 1.66 m deep, except the cap part at 15.66 m), ATS has two. `ca_train_bridge_1_bottom` is a slab from 0.30 to 0.75 m under the item line. `ks_topeka_arcade_bridge_bottom_curve` reaches 21.29 m down: arches standing on piers. The pass-3 rule took the Topeka piers' obstacle away. The rule is now: `generic_bridge_bottom` by name, or any bridge-bottom model with no vertex more than 3 m under the line. Topeka keeps its obstacle. Not driven.
4. **Docs.** The pass-3 count reads eight PASS, four FAIL. The ledger row now covers passes 3 and 4.
5. **Memory growth, the truth.** Gavle on a warm cache still fails: 12,107 to 15,720 MiB, 1.298x of a 1.25x limit. The growth comes in two steps as the sectors needed go from 8 to 10, so it is streaming, not cache building. Dresden shows the same (14,028 to 17,998 MiB, 1.283x). Paris could not be judged: it drove 210 m (7,405 to 7,407 MiB). Nothing in this branch grows memory; the limit or the start-of-run reading needs the streaming owner's look.

### Duisburg: a wall across the road at -13540.8, 59.4, -6076.2

Curve item `wall_concrete_01_de` (a 10.13 m high wall, look `v3`) runs from -13581.9, 49.23, -6040.2 to -13514.3, 49.22, -6094.7, under the road. The map gives each curve item a list of height offsets, one per copy end, plus one for the start (`height_offsets`, `initial_height_offset`; rw-scsmap `items/scenery.rs`). The builder never read them. Here the 21 values lower the copies by up to 0.87 m, cancelling the rise of the curve between its two end nodes. Without them the wall top stood at 60.2 m, 0.8 m over the road surface at 59.41 m: a beam across both lanes. The truck's body met it at 39.4 s and stood.

`bend_curve` (`wts-world/src/items.rs`) now gives each copy the straight line through the offsets at its two ends. Curves with all offsets zero build as before and share bend parameters as before. Wall top now 59.1 to 59.4 m. Duisburg: PLAY PASS, 1,252 m, 0 obstacle steps.

### Scripted drives (own sector cache, 180 s at cruise 30, one run each)

Binary: this branch with main merged up to `708f19f`. Main was merged once more after the table (HEAD `3653262`); on that binary only ATS `just drive-check` and the two spot checks below were run.

| City | Mode | Result | Driven | Worst off lane | Obstacle steps |
|---|---|---|---|---|---|
| Berlin | route-follow to Winsen | PLAY PASS | 1,957 m | 2.24 m | 0 |
| Berlin | route-follow to Dresden | PLAY FAIL: stood 50.7 s from 119.3 s at 9649.3, 43.9, -9136.1; memory 14,028 to 17,998 MiB | 1,341 m | 4.19 m | 983 |
| Berlin | lane-follow | PLAY FAIL: stood 146.6 s from 23.5 s at 10302.4, 38.7, -9987.6 (map closure) | 226 m | 0.79 m | 9,365 |
| Stockholm | route-follow to Gavle | PLAY FAIL only on memory growth 12,107 to 15,720 MiB (warm cache) | 2,011 m | 2.24 m | 0 |
| London | lane-follow | PLAY PASS | 844 m | 0.70 m | 0 |
| Roma | route-follow to Ancona | PLAY FAIL: stood 167.7 s from 2.4 s at 6276.3, 7.9, 49429.7 | 8 m | 0.96 m | 0 |
| Paris | route-follow to `laurent` | PLAY FAIL: stood 16.3 s from 0.1 s at -29677.4, 16.1, 5333.9 | 210 m | 0.71 m | 0 |
| Wien | route-follow | PLAY PASS | 2,106 m | 2.24 m | 0 |
| Amsterdam | route-follow | PLAY PASS | 1,784 m | 2.01 m | 0 |
| Warszawa | route-follow | PLAY PASS | 2,115 m | 1.15 m | 0 |
| Prague | route-follow | PLAY PASS | 1,962 m | 2.24 m | 0 |
| Munchen | route-follow | PLAY PASS | 2,137 m | 2.25 m | 0 |
| Duisburg | lane-follow | PLAY PASS | 1,252 m | 0.37 m | 0 |
| Dusseldorf | lane-follow | PLAY PASS | 669 m | 1.78 m | 0 |

Nine PASS, five FAIL of fourteen. Spot checks on the merged HEAD: Duisburg PLAY PASS, 1,252 m, 0.36 m, 0 obstacle steps; Gavle fails only on memory, 12,109 to 15,713 MiB (1.298x), 2,009 m. ATS `just drive-check` on the merged HEAD: PLAY PASS, hash `f1bdb7a09077d515`.

### Roma and Paris: not from this branch

Both passed in the pass-3 table and stand at the start now. Paris fails the same way on main's own binary and with the height offsets switched off. The pass-3 table was made before the branch took main's physics merges of 12-06. In both runs the truck starts 0.5 to 1.0 m above the lane (Roma: ground 8.97 m, lane 8.01 m; Paris 16.14 against 15.60), then sits in gear 4 at idle rpm (410; 534 to 549) under full throttle on a steep start. No obstacle or body contact. The likely cause is the automatic gearbox picking a launch gear without the grade and not shifting down; that belongs to the physics owner. Roma was not run on main's binary.

### Still open

1. Berlin to Dresden stands at 9649.3, 43.9, -9136.1 at the hall mouth (pass 3, item 1). Cause still unknown.
2. Roma and Paris stand at the start (above).
3. Gavle and Dresden memory growth of 1.28x to 1.30x while streaming.
4. Dusseldorf: sector -5,0 chunk not placed, "scene array vertices is full" (179,087,944 needed, 178,954,240 fit). Worker `ots-vertexcap` has it.
5. Duisburg end picture (`run/d4/duisburg-chase-brake.jpg`): the road ends at a hard edge against blurred backdrop facades ahead; a blue strip on the left carriageway; a dark box top left behind the HUD; a white wedge at the right edge.
6. Height offsets were not compared against a stock picture, and not on ATS pictures. The rolled-truck cast is covered only by the unit tests.

## Drivability pass 5 (2026-12-06)

Worker `ets2drive5`, branch `ots-ets2drive5`. The five drives that failed in pass 4: four now pass, one is map data.

### Roma and Paris: the automatic gearbox could park for good

Both starts climb 11 % (ground scan at 6276, 49429: 8.61 m to 7.27 m over 12 m). `cargo run --release -p wts-drive --example hill_start` puts the real DAF on a plane of that grade without the GPU and shows three faults. None is in the spec; the rules that fix them are ours and say so in the code.

1. **A gear the engine cannot pull was never left.** The clutch settles with the engine at or under idle (410 rpm in 4th), where it gives too little to move the truck. The downshift rule is off while pulling away and the drop-to-neutral rule is off under throttle. Now: after one second of full pedal, idle rpm and no gain in speed, one gear lower.
2. **The launch hold outlived the launch.** During a gear change the throttle is cut until the clutch has closed, and the clutch does not close while the engine is under the launch hold (900 rpm). A shift made before the first clutch closure kept the hold, so the throttle stayed at 0 for the rest of the run. This also happened on level ground when the pedal went down 0.5 s after the truck was dropped. Now a gear-to-gear change ends the hold.
3. **1-2-1 hunting on a climb.** The gear search leaves out the speed lost in the shift under 1.5 m/s, so on a steep hill it picked a gear the truck was too slow for when the clutch closed. Now, on a climb over 3 %, an upshift is taken only to a gear still over its downshift speed after the loss.

`hill_start` after the change, DAF, pedal down 0.5 s, 1.5 s and 2.3 s after the drop: grades of -6, 0, 3, 6 and 11 % all pull away and shift up (11 %: 16.8 m/s in 10th after 30 s). At 16 % the truck holds 3rd at 4.5 m/s. The level launch from a settled truck is unchanged to the centimetre (497.21 m after 30 s before and after).

### Dresden: a tunnel leg our builder invents

The truck stood at 9649.2, 44.0, -9136.1, the mouth of curve item `hw2_round_oneway_tunnel_it_blkw` (from 9645.4, -9130.4 to 9689.9, -9101.2). The map scales this two-lane tube by 1.28 and lays it over four 4.5 m lanes: the tube is 18.8 m wide outside, and its legs stand about 0.9 m inside the outer lanes. The route's lane centre is 6.85 m from the axis; the leg's inner face is at about 8.1 m. The model ships no `.pmc`, so the game has no shape to stop a truck with there; our obstacle build makes walls from the visible mesh of every bent model. With the model left out (`WTS_ITEMS_SKIP`) the drive passes, 2,017 m.

Rule now (`wts-world/src/items.rs`): a curve model under `/tunnel/` with no `.pmc` is class `Decor`, no obstacle. Of the 85 models in ETS2's `/model2/tunnel`, three ship a `.pmc` (`tunnel_hw3_ger`, `ibe_tunnel_signs`, `ibe_tunnel_lights_madrid`) and keep their obstacle. `BUILDER_VERSION` was 19 on the branch and is 38 after merging main (main reached 37 on its own). Picture of the stall before the fix: `run/d5/dresden-stall.jpg`.

### Memory: what grows is the number of sectors held

Private memory moves in steps with the sectors held and is flat between steps. Gavle: 8 held 12.0 GiB, 10 held 14.1 GiB, 11 held 15.7 GiB; a 420 s run stayed at 17,052 MiB for the last 210 s with 11 held. One ETS2 city sector costs 0.5 to 2.3 GiB of private memory (Warszawa lowest, Amsterdam highest). Sector 6,-13 (Gavle) decodes to 400 MiB of generated meshes, 340 MiB of it curve-item models (`sector_probe`). No leak was found.

The check now compares memory per held sector (limit unchanged, 1.25x), and the trace prints sectors held and the bytes the streamer counts.

Two things this shows and does not fix:
1. The streamer counts 303 to 493 MiB on Gavle while the process holds 12 to 15.7 GiB. Its budget (2 GiB at this view step) sees about a thirtieth of the real cost.
2. Memory was never seen to fall: no run got far enough to unload a sector.

### Berlin lane-follow: map data

Stands at 10302.4, 38.7, -9987.6 as before. Cause as in pass 3, item 4: the lanes on both sides are joined in the map's lane network and the closure exists only as scenery.

### Scripted drives (one binary: branch with main merged at `af8a8e9`; own sector cache, cold; 180 s at cruise 30, one run each)

| City | Mode | Result | Driven | Worst off lane | Obstacle steps | Private memory after 1 min, at the end (sectors held) |
|---|---|---|---|---|---|---|
| Berlin | route-follow to Winsen | PLAY PASS | 1,954 m | 2.24 m | 0 | 14,352 MiB (10), 15,106 MiB (12) |
| Berlin | route-follow to Dresden | PLAY PASS | 2,022 m | 4.20 m | 0 | 14,032 MiB (9), 17,997 MiB (13) |
| Berlin | lane-follow | PLAY FAIL: stood 146.6 s from 23.5 s at 10302.4, 38.7, -9987.6 (map closure) | 226 m | 0.79 m | 9,334 | not printed in this mode |
| Stockholm | route-follow to Gavle | PLAY PASS | 2,009 m | 2.24 m | 0 | 13,064 MiB (8), 16,768 MiB (11) |
| London | lane-follow | PLAY PASS | 840 m | 0.70 m | 0 | not printed in this mode |
| Roma | route-follow to Ancona | PLAY PASS | 1,941 m | 0.96 m | 0 | 8,028 MiB (12), 8,605 MiB (13) |
| Paris | route-follow to `laurent` | PLAY PASS | 1,920 m | 1.11 m | 0 | 7,969 MiB (10), 9,987 MiB (14) |
| Wien | route-follow | PLAY PASS | 2,101 m | 2.24 m | 0 | 13,340 MiB (12), 14,192 MiB (12) |
| Amsterdam | route-follow | PLAY PASS | 1,394 m | 1.84 m | 0 | 27,225 MiB (12), 27,570 MiB (12) |
| Warszawa | route-follow | PLAY PASS | 2,112 m | 1.14 m | 0 | 6,088 MiB (13), 6,304 MiB (14) |
| Prague | route-follow | PLAY PASS | 1,957 m | 2.24 m | 0 | 8,950 MiB (14), 9,181 MiB (15) |
| Munchen | route-follow | PLAY PASS | 2,121 m | 2.25 m | 0 | 16,927 MiB (12), 19,282 MiB (14) |
| Duisburg | lane-follow | PLAY PASS | 1,252 m | 0.32 m | 0 | not printed in this mode |
| Dusseldorf | lane-follow | PLAY PASS | 669 m | 1.77 m | 0 | not printed in this mode |

Thirteen PASS, one FAIL of fourteen. ATS `just drive-check` on the same binary: PLAY PASS.

Main moved before landing. On the binary with that main merged (`5b8f86a`, builder version 36) only two drives were rerun: Berlin to Dresden PLAY PASS (2,018 m, 16,878 MiB with 9 held, 21,401 MiB with 13 held) and Roma PLAY PASS (1,957 m). Memory per sector is higher there than in the table (main added parked cars and hookup models); the other twelve were not rerun.

### Still open

1. Amsterdam holds 27 GiB for 12 sectors and runs slowly: 1,394 m against about 2,000 m elsewhere, with no stall (longest stand 0.6 s). The truck shows 29 mph and covers 52 m in 10 s of clock.
2. Stockholm to Gavle past the table's 2 km: at cruise 60 for 420 s the truck stands from 244 s at 24575.4, 18.0, -49404.2 (body touched the ground, 3,116 m driven). Not looked into.
3. Whether a bent model with no `.pmc` should ever be an obstacle. The tunnel rule is the narrow form; fences, walls and rails with no `.pmc` still get walls from their mesh.
4. The three gearbox rules were not compared with a stock recording on a hill, and have no unit test: the test truck in `truck.rs` does not show the faults, only the real DAF does. The ATS fixed-step hash was not compared with main after the change.
5. Berlin closure (map data).
6. The 16 % case holds 3rd at the limiter instead of shifting up.

## Left to do

1. Terrain-transition placeholder swap (the green strips). Largest visible ETS2 fault.
2. Second layers of the layered building effects; water shading; the terrain holes with no
   cause yet (see "Drivability pass": the Roma mall and London lots are closed, smaller gaps
   remain). Shared with ATS.
3. Normal mapping, then the RG16 direction check.
4. ETS2 fallback ground path.
5. A stock ETS2 picture at one spot to compare against, as Barstow is for ATS. None exists.
   Take it at road height: the fly-over poses look into backdrop areas the map leaves open,
   and the Stockholm lid and Reykjavik strip cannot be judged without it.
6. Cook timing on a quiet PC.

Tools: `cargo run --release -p wts-cook --example plaintex` (`list`, `routes`, `users`) and
`--example effects` (`--other DIR`, `--model PMD`); `WTS_LIST_MATERIALS=1 ots build X Z R`
prints every material in a scene.
