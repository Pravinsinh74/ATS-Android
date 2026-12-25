# Map sectors (.mbd, .base, .aux, .snd, .data, .desc, .layer), map format 907 (game 1.61 to 1.62)

Status: spec from public sources, 2026-12-05. Confidence: **high** for everything marked "verified"
(those layouts parse and rewrite byte for byte on the real ATS 1.62 map, 4,674 of 4,674 files, using
Roadwright's `rw-scsmap`), **medium** for items that never occur in the stock map.

All numbers are little-endian. "Version" below is the map format version from the file header (907 in
1.61 and 1.62). Field order is file order. Nothing in these files is length-prefixed at item level, so
one wrong field breaks every item after it.

## Sources and licenses

| Tag | Source | License | Used for |
|---|---|---|---|
| W | [map-docs wiki by sk-zk](https://github.com/sk-zk/map-docs/wiki) | none stated (GitHub wiki, no LICENSE file); treated as all rights reserved, so facts only, own words | Field lists, flag bits, version history |
| R | Roadwright `crates/rw-scsmap` and `docs/format-notes.md` (our own code) | ours | Byte-exact verification against stock 1.56 and 1.62 maps; corrections to W |
| T | [TruckLib](https://github.com/sk-zk/TruckLib) / TruckLib.Core | GPL-2.0, read only, nothing copied | Cross-check of field order |
| M | [ts-map](https://github.com/dariowouters/ts-map) templates | MIT | Older (825 to 875) layouts, cross-check |
| S | [SCS modding wiki](https://modding.scssoft.com/wiki/Main_Page) | SCS Software, no license stated | Item semantics, editor behavior |

Per-item page URLs follow the pattern `https://github.com/sk-zk/map-docs/wiki/<Item-Name>`.

## Files of a map

```
map/<name>.mbd                       root file
map/<name>/sec+XXXX+YYYY.base        items, game logic (roads, prefabs, companies, ...)
map/<name>/sec+XXXX+YYYY.aux         items, visual (models, terrain, buildings, curves, ...)
map/<name>/sec+XXXX+YYYY.snd         sound items (optional)
map/<name>/sec+XXXX+YYYY.data        cosmetic payload of roads and prefabs
map/<name>/sec+XXXX+YYYY.desc        sector description (own version, no common header)
map/<name>/sec+XXXX+YYYY.layer       editor layers (optional; absent in the shipped ATS map)
```

- A sector is a 4000 m by 4000 m square, 1 unit = 1 m. `XXXX` and `YYYY` are the sector indices as
  signed 4-digit numbers with a sign character: `sec+0000+0000`, `sec-0001+0000` (seen in the
  ATS 1.62 extract: 925 sectors, each with .base .aux .data .desc .snd). Source: W "Home", R.
- Which sector an item belongs to: the center point of the positions of its nodes (average of the
  node positions), not the node positions themselves. A road from (-15,0,35) to (35,0,-15) has its
  center at (10,0,10) and so sits in sector (0,0). Source: W ".base, .aux and .snd".
- Exception: a Bezier patch, buildings, curve, model or terrain item parented by a Far Model is
  written to .base instead of .aux. Source: W.
- .base must hold, and .aux must hold, the types listed in the table below, and both files must exist
  even when one is empty.

## Primitive types

| Name | Size | Meaning |
|---|---|---|
| u8 u16 u32 u64, s8 s16 s32, f32 | as named | little-endian |
| token | 8 | up to 12 characters from `0-9 a-z _`, packed as a base-38 number: digit 0 ends the string, 1-10 are `0`-`9`, 11-36 are `a`-`z`, 37 is `_`; the first character is the lowest digit. `euro2` encodes to `0x00750461`. Verified (R, test in `primitives.rs`). Wiki W "Token" says only "8-byte type, 12 characters" |
| string | 8 + n | u64 byte length, then UTF-8 bytes, no terminator |
| fixed(k) | 1 to 4 | integer = value x k. Used: node and desc positions i32 /256 (1/256 m); u16 /10; u8 /10; s16 /100; s32 /100; s8 /127 |
| float3 | 12 | x, y, z as f32 |
| quaternion | 16 | f32 in the order w, x, y, z (scalar first). Forward of a node is -Z |
| uid | 8 | u64 item or node id. 0 means "none" |
| Vec<T> | 4 + n x size(T) | u32 count, then elements. Written `array_x` in W |
| array[N] | N x size | fixed count, no prefix |

## Common header (all files except .desc)

| Offset | Type | Field | Meaning |
|---|---|---|---|
| 0 | u32 | core_map_version | 907 for 1.61 and 1.62. Table of versions: 1.59 to 1.62 = 907, 1.58 = 906, 1.57 = 905, 1.55 to 1.56 = 903, 1.51 to 1.54 = 901. Source: W "Map format version" |
| 4 | token | game_id | always `euro2` (ATS too); the game refuses the map otherwise |
| 12 | u32 | game_map_version | always 3; the game refuses larger values, accepts lower |

Total 16 bytes. The desc file does not have it.

## .mbd (root)

Header, then:

| Type | Field | Meaning |
|---|---|---|
| u64 | editor_map_id | changes each editor session; meaning unknown |
| f32 x 4 | start_position | preview-mode start: x, y, z and a fourth value (R found it packs a 512 m block id; see open questions) |
| f32 x 4 | start_rotation | quaternion |
| u32 | game_tag | W: always 0xB2C0C0DE |
| f32 | time_compression | map scale outside cities |
| f32 | city_time_compression | map scale inside City areas |
| u8 | europe_map_ui_corrections | bool, only set in europe.mbd |

## .desc (sector description, 40 bytes at desc version 3, 32 at version 2)

| Type | Field | Meaning |
|---|---|---|
| u32 | desc_version | 3 since game 1.61, 2 before. In the 1.62 extract: 925 files at version 3, 9 at version 2 (R) |
| i32 x 2 (1/256) | min_boundary | default (0, 0) |
| i32 x 2 (1/256) | max_boundary | default (4000, 4000); purpose unclear (items sticking out of the sector, per W) |
| u32 | flags | no stock sector sets any |
| token | climate_profile | name from `/def/climate.sii`; default `default` |
| token | reflection_cube | only when desc_version >= 3; meaning not documented |

## .base / .aux / .snd (identical structure, different item types)

After the header:

| Type | Field | Meaning |
|---|---|---|
| u32 | item_count | |
| item[item_count] | items | each item: u32 item type, then the common item header, then the type body |
| u32 | node_count | |
| node[node_count] | nodes | the nodes of the items in this file; usually sorted by uid |
| u32 | vis_area_child_count | |
| u64[...] | uids | items in this file parented by a Visibility Area set to "Show objects"; the uid is written to the sector of the child, not the area |

Items by file (W): .base = Bus Stop, City, Company, Cut Plane, Cutscene, Ferry, Fuel Pump, Garage,
Map Area, Map Overlay, Prefab, Road, Service, Sign (with a traffic rule), Traffic Area, Trajectory,
Trigger, Visibility Area. .aux = Animated Model, Bezier Patch, Buildings, Camera Path, Camera Point,
Compound, Curve, Environment Area, Far Model, Gate, Hinge, Hookup, Model, Mover, Sign (without a
rule), Terrain, Walker. .snd = Sound.

### Node (56 bytes, verified)

| Offset | Type | Field | Meaning |
|---|---|---|---|
| 0 | u64 | uid | |
| 8 | i32 x 3 | position | global (not sector-relative), 1/256 m |
| 20 | f32 x 4 | rotation | quaternion w, x, y, z |
| 36 | u64 | backward_item_uid | item behind the node |
| 44 | u64 | forward_item_uid | item in front of the node |
| 52 | u32 | flags | see below |

Backward and forward item: for a polyline item (road, terrain, building, curve) the item "behind" and
"in front of" the node along the item's direction. A prefab node with nothing attached holds the prefab
as forward item. A single-node item is the forward item and the backward item is 0. The prefab's origin
node must hold its prefab as forward item. (W "Node".)

Node flags (W): bit 0 red node; 1 country border; 2 free rotation; 3 curve locator; 4 player vehicle
type change; 5 forward item truck; 6 forward bus; 7 forward car; byte 1 (bits 8-15) forward country id;
byte 2 (bits 16-23) backward country id; bit 26 locked; 28 backward truck; 29 backward bus; 30 backward
car. Country ids index `/def/country`. Bits 5-7 and 28-30 arrived in 905.

Checks done on the 1.62 map (R): every node uid named by any item exists in some sector; node rotations
are unit quaternions except 2 of 7,495,916.

### Item header (57 bytes including the type id, verified)

| Offset | Type | Field | Meaning |
|---|---|---|---|
| 0 | u32 | item_type | table below |
| 4 | u64 | uid | |
| 12 | f32 x 5 + f32 x 5 | kdop | five minimums then five maximums |
| 52 | u32 | flags | the main flag field; bits differ per item type |
| 56 | u8 | view_distance | meters /10, default 400 m, editor maximum 1500 m |

k-DOP axes (R, from stock boxes; W does not name them): x, y, z, (x+z)/2, (x-z)/2. The editor pads the
model-derived box by 0.125 m and rounds to the 1/256 m grid. W: "if there are too many items with all
values 0 the game crashes", so an engine that writes maps must fill boxes; a reader can ignore them.

### Item type ids (W "Item type IDs", all present in R)

| Id | Item | File | Id | Item | File |
|---|---|---|---|---|---|
| 0x01 | Terrain | aux | 0x22 | Trigger | base |
| 0x02 | Buildings | aux | 0x23 | Fuel Pump | base |
| 0x03 | Road | base + data | 0x24 | Sign | base or aux |
| 0x04 | Prefab | base + data | 0x25 | Bus Stop | base |
| 0x05 | Model | aux | 0x26 | Traffic Area | base |
| 0x06 | Company | base | 0x27 | Bezier Patch | aux |
| 0x07 | Service | base | 0x28 | Compound | aux |
| 0x08 | Cut Plane | base | 0x29 | Trajectory | base |
| 0x09 | Mover | aux | 0x2A | Map Area | base |
| 0x0B | Environment Area | aux | 0x2B | Far Model | aux |
| 0x0C | City | base | 0x2C | Curve | aux |
| 0x0D | Hinge | aux | 0x2D | Camera Path | aux |
| 0x0E | Parking (?) | n/a | 0x2E | Cutscene | base |
| 0x0F | Animated Model | aux | 0x2F | Hookup | aux |
| 0x12 | Map Overlay | base | 0x30 | Visibility Area | base |
| 0x13 | Ferry | base | 0x31 | Gate | aux |
| 0x15 | Sound | snd | 0x16 / 0x17 / 0x1C | Garage / Camera Point / Walker | base / aux / aux |

0x0E (Parking) has no layout in any public source and never occurs in stock data (R rejects it).

## Shared structs

**vegetation** (16 bytes, verified): token name; u16 density (/10); u8 hi_poly_distance (/10 m);
u8 scale_type; u16 start (/10 m); u16 end (/10 m). scale_type: 0 = 80 to 120 %, 1 = 60 to 100 %,
2 = 50 to 80 %, 3 = 100 to 140 %, 4 = 35 to 50 %, 5 = 100 %, 6 = 80 %, 7 = 60 %, 8 = 180 to 200 % (906+).

**vegetation sphere** (20 bytes): float3 center; f32 radius; u32 type (1 no vegetation, 2 low poly,
3 high poly). Center: x is the position along the item from 0 to 1, y meters above the terrain, z
meters sideways from the item. (W)

**quad_info** (terrain grid of one side; verified):

| Type | Field | Meaning |
|---|---|---|
| u16 | material_count | |
| {token material, u16 rotation} x count | materials | UV rotation of the material texture; the first entry is the main material |
| u16 | color_count | |
| u32 x count | colors | RGBA; default list holds white |
| u16 | size_x | columns: quads from the road edge outward (see road-terrain-generation.md) |
| u16 | size_y | rows: quads along the item |
| u32 | storage_size | size_x x size_y |
| u32 x storage_size | quads | one packed word per quad, row by row (`y * size_x + x`, R) |
| u32 + {u16 x, u16 y, float3} | offsets | overridden vertex positions, relative to the backward node (W) |
| u32 + {u16 x, u16 y, float3} | normals | overridden normals |

Quad word, eight 4-bit nibbles (W; nibble order assumed least significant first, see open questions):
0 main material index; 1 blend material index; 2 blend opacity; 3 to 6 corner color index (bottom
left, bottom right, top left, top right); 7 vegetation override (bit 0 no detail vegetation, bits 1-3:
0 normal, 1 none, 2 low poly, 3 high poly).

**railing**: token model; s16 offset (/100 m). **board override** (signs): token area_name; u8 flags
(bit 0 offset present, bit 1 board present); optional s8 x, s8 y (/127); optional token board_def.

## Roads, prefabs, terrain (the three that M0 generates)

### Road (0x03), base part, verified

After the item header (whose `flags` carry the first flag word):

| Type | Field | Meaning |
|---|---|---|
| u32 | road_flags | second flag word |
| token | road_look | unit in `/def/world/road_look.sii` (legacy) or `road_look.template.sii` (template) |
| token | right_lanes_variant, left_lanes_variant | traffic variant |
| token | right_template_variant, left_template_variant | model variant of the road template per side; single carriageways use only the right |
| token x 4 | right_edge_right, right_edge_left, left_edge_right, left_edge_left | edge models from `/def/world/road_edge.sii` |
| token + f32 | right_profile + coef, left_profile + coef | terrain profile and coefficient |
| token x 2 | right_template_look, left_template_look | look of the template model |
| token | road_material | legacy roads only |
| 3 x {token + s16 right railing, token + s16 left railing} | railings | offset /100 m |
| s32 x 2 | right_road_height, left_road_height | /100 m offset |
| u64 x 2 | node0_uid, node1_uid | backward and forward node |
| f32 | length | cached arc length; see spline section |

Item flags (first word, W): bits 0-1 left terrain noise, 2-3 right terrain noise (0 = 100 %, 1 = 50 %,
2 = 0 %); 4-5 left and 6-7 right terrain transition (0 = 16, 1 = 8, 2 = 4, 3 = 32); 8-9 left and 10-11
right sidewalk size (0 = 8 m, 1 = 4, 2 = 2, 3 = 0); 12 right and 13 left vegetation collision; 14 water
reflection; 15 left-hand traffic; 16 secret road; 17 and 18 invert railing (right, left); 19 city road
(legacy); 20 right and 21 left model 0 shift; 22 no AI vehicles; 24 high-poly road; 25 hide in UI map;
26 no collision; 27 no boundary; 28 right and 29 left no detail vegetation; 30 stretch terrain (obsolete).

road_flags (second word, W): bit 0 low-poly vegetation; 1 superfine (legacy); 2 ignore cut planes; 4
center blocked (905+); 5 right model 1 shift; 6 listed twice in W as "right model 1 shift" (likely
left; see open questions); 7 no terrain shadows; byte 1 = DLC guard; 17 smooth detail vegetation;
18 to 21 flip of right/left model 0/1; 22 left and 23 right shoulder blocked; 24 and 25 railings
double-sided (left, right); 26 and 27 railings center part only; 28 GPS avoid; 31 center no detail
vegetation.

### Road data part (.data), verified

Entry in the .data file: u64 uid, then:

| Type | Field | Meaning |
|---|---|---|
| token | overlay_scheme | |
| side x 2 (right, then left) | right, left | see side struct |
| token | center_material | |
| u32 | center_material_color | RGBA |
| u16 | center_material_rotation | UV rotation |
| u32 | random_seed | vegetation placement seed |
| f32 | previous_length | 903+; sum of lengths of the chain behind this road |
| token | center_vegetation | |
| u16 | center_vegetation_density | /10 |
| u8 | center_vegetation_scale | |
| u8 | center_vegetation_offset | /10 m |
| u16 x 4 | left_dvdm, right_dvdm, left_dvd, right_dvd | detail-vegetation band start and end, /10 m |
| Vec<vegetation sphere> | | |
| Vec<token> x 2 | left_additional_parts, right_additional_parts | enabled add-on parts of the template model |
| Vec<edge override> x 2 | left, right | {s16 position, u16 count, token edge, token look (905+)}; sections are three quads long |
| Vec<variant override> x 2 | left, right | {s16 position, u16 count, token variant} |
| token x 4 | right_edge_right_look, right_edge_left_look, left_edge_right_look, left_edge_left_look | 905+ |

Side struct (right first, then left): 2 x {token model, s16 offset /100, s16 distance /100} (repeating
roadside models such as lamps); u16 terrain_size (/10 m, max 6500 m); 3 x vegetation; token sidewalk
(legacy); quad_info.

### Prefab (0x04), base part, verified

| Type | Field | Meaning |
|---|---|---|
| token | prefab_model | unit in `/def/world/prefab.sii` |
| token | prefab_variant | |
| Vec<token> | additional_parts | |
| Vec<u64> | node_uids | node 0 is always the origin (red) node; then clockwise |
| Vec<u64> | slave_uids | Bus Stop, Company, Fuel Pump, Garage, Service items tied to spawn points of the model |
| u64 | ferry_link_uid | Ferry item, else 0 |
| u16 | origin_idx | index in the ppd, not in node_uids |
| per node: token terrain_profile, f32 coef | | one entry per node |
| token | semaphore_profile | ONE token after the node entries (R verified; W reads as if per node) |

Item flags (W): 0 tunnel; 1 custom semaphores; 2 no collision; 5 secret; 6 merge roads (901+); 16 no
boundary; 17 hide in UI map; 19 show semaphores; 21 no activation; 22 left-hand traffic; 23 no detail
vegetation; 24 water reflection; 25 ferry entrance; 26 ignore cut planes; 27 no AI vehicles; 29 low-poly
vegetation; 30 no terrain shadows.

Prefab data part (verified): token look; 6 x {u16 terrain_size /10, u16 detail veg min /10, u16 detail
veg max /10, 2 x vegetation}; Vec<vegetation part> where each part is a 16-byte vegetation struct plus
16 bytes of unknown meaning (kept as eight u16); u32 random_seed; Vec<vegetation sphere>; 6 x {token
corner_model, token corner_variant, token corner_look}; 6 x quad_info. "6" is fixed, regardless of how
many nodes the prefab has.

### Terrain (0x01), aux, verified

Item flags (W): 0-1 right noise; 2-3 right transition; 4-5 step size (0 = 4 m, 1 = 16, 2 = 12, 3 = 2);
6 right vegetation collision; 7 water reflection; 8 invert railing; 9 no collision; 10 no boundary; 11
right no detail vegetation; 12 stretch (obsolete); 13 low-poly vegetation; 14 ignore cut planes; 16 no
terrain shadows; 18 smooth detail vegetation; 19 adaptive tessellation (901+); 24-25 left noise; 26-27
left transition; 28 left vegetation collision; 29 left no detail vegetation.

Body: u64 node0_uid; u64 node1_uid; float3 node0_offset; float3 node1_offset (added to the node
positions when generating); f32 length (offsets ignored for the length); f32 previous_length (903+);
u32 random_seed; 3 x railing; then for right and then left: u16 terrain_size (/10), token profile, f32
profile_coef, token previous_profile, f32 previous_coef (the profile of the preceding terrain item in
the chain; W: "terrains won't generate properly if blank"), 3 x vegetation, u16 dvdm, u16 dvd; then
Vec<vegetation sphere>; quad_info right; quad_info left; token right_edge, right_edge_look, left_edge,
left_edge_look. Minimum length = step size / 2; maximum 99,999 m.

## Other items, field order (verified unless noted)

- **Buildings 0x02**: token scheme; token look; u64 x 2 node uids; f32 length; u32 random_seed; f32
  stretch_coef; Vec<f32> height_offsets. Flags: 0 no accessories, 1 water reflection, 2 ignore cut planes,
  3 no collision, 4 no shadows, 5 no mirror reflection, byte 1 DLC guard, byte 2 color variant (1-based).
- **Model 0x05**: token model; token look; token variant; Vec<token> additional parts; u64 node_uid;
  float3 scale; token terrain_material; u32 terrain_color; f32 terrain_rotation. Flags (W): 0 left-hand
  traffic, 1 water reflection, 2 ignore cut planes, 3 no model hookups, 4-5 LOD variant, 8-12 color
  variant (1-based; W also lists bit 12 as "detail vegetation": overlap, see open questions), 13 no
  collision, 14 no shadows, 15 no mirror reflection, 17 hide terrain.
- **Curve 0x2C**, version 907: u64 x 4 node uids (backward, forward, then two helper nodes, 0 when
  unused); f32 length; u32 subcurve_use_mask (bit i = slot i in use, slot A must be used, holes allowed);
  one subcurve per set bit (lowest slot first). Subcurve: token model; u32 flags (0 invert geometry, 1
  stepped geometry, 2 perlin noise, 3 ignore drop-to-ground offsets, 31 no path interpolation); u32
  random_seed; f32 stretch_coef; f32 scale; f32 fixed_step (0 = model default); token terrain_material;
  u32 terrain_color; f32 terrain_rotation; token first_part, last_part, center_part_variation; token look;
  Vec<f32> height_offsets; f32 initial_height_offset; f32 x 2 start offset from base curve; f32 x 2 end
  offset. Before 907 the body was one scheme: token model; u64 x 4 nodes; f32 length; u32 seed; f32
  stretch; f32 scale; f32 fixed_step; token terrain_material; u32 terrain_color; f32 terrain_rotation;
  token first, last, center; token look; Vec<f32> height_offsets. Item flags: 0 water reflection, 1
  ignore cut planes, 2 no collision, 6 no shadows, 7 no mirror reflection, 16-19 color variant, 20 low
  detail, 21 use linear path, 22 detail vegetation. Maximum curve length 1000 m. (The 907 layout was
  proven on real 1.62 files by R.)
- **Company 0x06**: token city; u64 prefab_uid; token company (unit in `/def/company/<name>.sui`); u64
  node_uid (linked to the prefab's company-point spawn); Vec<u64> spawn_node_uids; then **one u32 per
  spawn node with no count of its own** (R correction of W): bits 0-1 unload difficulty (1 easy, 2
  medium, 3 hard), bit 2 load point, bits 4-7 trailer length 14 m (0) to 28 m (14), 15 = unlimited, bits
  16-19 trailer type (0 any, 1 box, 2 tank, 3 dump and bulk, 4 platform/log/container, 5 livestock, 6
  log). Item flag bit 31 always 1.
- **Mover 0x09**: Vec<token> tags; token model (unit in `/def/world/mover.sii`); token look; token
  variant; f32 speed; f32 end_delay; f32 width; u32 count; Vec<f32> segment lengths; Vec<u64> node uids
  (path order is node order). Flags: 0 curved path (Catmull-Rom), 1 day, 2 night, 3 bounce, 4 follow
  direction, 5 water reflection, 6 ignore cut planes, 9 no sound, 10 nice weather, 11 bad weather, 12
  prefer non-movable animation, 13 uniform placement, 14 keep orientation on bounce. Not verified on
  stock data beyond Mover itself (R: 2 of Movers miss node back-references).
- **Walker 0x1C** (deprecated since 1.36, kept functional; absent from stock, so unverified): token
  name_prefix; f32 speed; f32 end_delay; u32 count; f32 width; f32 angle; Vec<f32> lengths; Vec<u64>
  node uids. Flags: 0 curved path, 1 day, 2 night, 3 bounce, 4 follow direction, 5 off in nice weather,
  6 off in bad weather, 7 no random speed.
- **Sign 0x24**: token model; u64 node_uid; token look; token variant; u8 board_count then that many
  {token road, token city1, token city2} (legacy; 0 or 3 seen); string override_template (e.g.
  `sign_templ.it_51`); only if the string is non-empty: Vec<board override> (906+) then Vec<{u32 id,
  token area_name, Vec<{u16 kind (1 s8, 2 s32, 3 u32, 4 f32, 5 string, 6 u64), u32 index, value}>}>.
  Flags: 24 follow road direction, 26 water reflection, 27 ignore cut planes, 30 no collision.
- **Compound 0x28**: u64 node_uid; Vec<item> children; Vec<node> child nodes (children are full items,
  aux types only; a .base child crashes the game per W).
- **Far Model 0x2B**: f32 x 2 half_size; Vec<{token model, float3 scale}>; Vec<u64> child uids; Vec<u64>
  node uids (first is the item's own). Flags: 0 water reflection, 1 use map items, 2 far shadows.
- **Bezier Patch 0x27**: 16 x float3 control points; u16 x tessellation; u16 z tessellation; u64 node_uid;
  u32 random_seed; 3 x {token name, u16 density /10, u8 hi-poly distance /10} (11 bytes, not the common
  16-byte vegetation struct; R correction); Vec<vegetation sphere>; quad_info.
- **Others** (field order from R): City {token city, f32 width, f32 height, u64 node}; Service {u64 node,
  u64 prefab_uid, Vec<u64> trailer nodes}; Fuel Pump {u64 node, u64 prefab_uid, Vec<u64> nodes}; Garage
  {token city, u32 buy_mode, u64 node, u64 prefab_uid, Vec<u64> trailer nodes}; Bus Stop {token city,
  u64 prefab_uid, u64 node}; Cut Plane {Vec<u64> nodes}; Environment Area {f32 x 2 half_size, s32
  fog_mask_preset, token climate (901+), token reflection_cube (901+), u64 node}; Hinge {token model,
  token look, u64 node, f32 min_rotation, f32 max_rotation}; Animated Model {Vec<token> tags, token
  model, u64 node}; Camera Point {Vec<token> tags, u64 node}; Camera Path {Vec<token> tags, Vec<u64>
  nodes, Vec<u64> track nodes, Vec<u64> curve control nodes, Vec<keyframe {s32 speed easing, s32 rotation
  easing, f32 speed multiplier, f32 fov, float3, float3}>, f32 camera_speed}; Hookup {string name, u64
  node}; Sound {token sound, token reverb, f32 x 2 area size, u64 node}; Map Overlay {token look, u64
  node}; Ferry {token port, u64 prefab_uid, u64 node, float3 unload_offset}; Traffic Area {Vec<token>
  tags, Vec<u64> nodes, token rule, f32 range}; Trajectory {Vec<u64> nodes, token access_rule,
  Vec<{u32 node_index, token rule, Vec<f32> params}>, Vec<{token route, token checkpoint}>, Vec<token>
  tags}; Map Area {Vec<u64> nodes, u32 color index}; Cutscene {Vec<token> tags, u64 node, Vec<action>};
  Visibility Area {u64 node, f32 x 2 half_size, Vec<u64> children}; Gate {token model, Vec<u64> nodes, 2
  x {string trigger, s32 node_index}}; Trigger {Vec<token> tags, Vec<u64> nodes, Vec<{token name,
  action params}>, f32 range only when exactly one node}. Action params: u32 count (0xFFFFFFFF = no
  parameters, nothing follows) then count x f32, then Vec<string>, Vec<token> target tags, f32 target
  range, u32 flags. Cutscene actions have no name token (R). Flag tables per item are on the W pages.

## Polyline items (road, terrain, buildings, curve) (W "Polyline item")

- The path is a cubic Hermite spline from the backward node to the forward node. Tangent length at both
  ends = the straight distance between the two nodes; tangent direction = the vector (0, 0, -d) rotated
  by that node's rotation.
- `length` and node rotations are cached in the file, and the game trusts them. Wrong values show up
  until someone opens the node dialog and cancels. A reader should recompute length from the spline and
  not rely on the stored value for geometry.
- Automatic node rotation (when free rotation is off): an end node with one neighbor takes the angle of
  its segment; a middle node averages the rotation of the incoming direction with the next node's.
- Length limits: road 1000 m max, and min 3.75 m (normal), 1.25 m (high poly), 0.4 m (superfine).
- W gives no formula for arc length; TruckLib approximates it (GPL, not copied). R's checker accepts a
  stored length within 5 percent (at least 2 m) of its own arc length.

## Version history that matters for a reader (W "Map format changelog")

- 901 (1.51): curve flag renamed low detail; Environment Area gains climate and reflection cube; Far
  Model far-shadows flag; Prefab merge-roads flag; terrain adaptive tessellation flag; Sign no-collision.
- 903 (1.55): Bus Stop and Company start with the economy link struct; Road data and Terrain gain
  previous_length.
- 905 (1.57): road look and edge-look tokens, edge override look, "center blocked", node vehicle flags.
- 906 (1.58): sign board overrides; vegetation scale 8.
- 907 (1.59): curve with up to four schemes. 1.61: desc version 3. 1.62: new DLC guard values (Iceland).
- Stock 1.62 headers: 907 in 3,701 files, 906 in 21, 903 in 16, 901 in 2 (R). A reader must accept every
  version from 900 to 907 because untouched sectors keep old versions.

## Open questions

1. Nibble order of the quad word (W lists nibble 0 first; assumed low bits first). Check against a real
   road with two terrain materials.
2. Columns of a quad grid (`size_x`): W says "TODO". R and our work derive it as the count of terrain
   profile steps needed to reach the terrain size (see road-terrain-generation.md); not proven for
   prefab corner grids.
3. Road flag bits 5 and 6 are both documented as "right model 1 shift"; Model flag bit 12 is both a
   color-variant bit and "detail vegetation". The wiki is wrong or ambiguous in both places.
4. `.mbd` `start_position` fourth float: R found a packed block word (`((zb+2048)<<12)|(xb+2048)` as float
   bits, per `docs/format-notes.md`), W says unknown. Needs the RE flow before a map writer relies on it.
5. 1.62 ATS and ETS2 DLC guard values per state are only listed on W "DLC guard"; the 1.62 list
   ends at "Iceland" (ETS2) and "Illinois, South Dakota" additions came in 1.59.
6. Unknown 16 bytes in prefab vegetation parts, `Hinge` flags, `Camera Point` flags, `Camera Path`
   flags: undocumented in every public source.
7. Whether new item types or fields appear after 907 is unknown; the next game update decides. The
   reader should fail loudly on an unknown item type, because items are not length-prefixed.
8. Units of Mover `speed` ("not sure about the unit" in W).
