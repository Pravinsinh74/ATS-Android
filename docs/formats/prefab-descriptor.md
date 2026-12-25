# Prefab descriptor (.ppd), version 0x19 (game 1.62)

Confidence: **medium-high**. Field sizes and offsets cross-checked between W, TruckLib (read only) and
Roadwright `rw-catalog/src/ppd.rs` (our code), which parses all stock 1.62 ATS prefabs. The sample
checked locally has ppd 0x19, pmd 4, pmg 0x15.

## Sources and licenses

| Tag | Source | License |
|---|---|---|
| W | [map-docs wiki, "PPD"](https://github.com/sk-zk/map-docs/wiki) | none stated |
| T | [TruckLib.Core Prefab classes](https://github.com/sk-zk/TruckLib) | GPL-2.0; read only |
| S | [SCS wiki 1.9 prefab guide](https://modding.scssoft.com/wiki/Games/ETS2/Modding_guides/1.9) | none stated; older PPD (versions 0x15 to 0x18) |
| R | Roadwright `rw-catalog` | ours |

A prefab model is a `.pmg/.pmd/.pmc` (models.md) plus a `.ppd` that holds all logic: connection nodes,
lanes, signs, spawn points. The prefab is registered by a unit in `/def/world/prefab.sii` (keys
`model_desc` (the .ppd path), `prefab_desc`, `category`, etc.); the map item (map-sectors.md) picks it by
token.

## Header (96 bytes)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | version = 0x19 (25) |
| 4 | u32 x 11 | counts: node_count, nav_curve_count, sign_count, semaphore_count, spawn_point_count, terrain_point_count, terrain_point_variant_count, map_point_count, trigger_point_count, intersection_count, nav_node_count |
| 48 | u32 x 12 | table offsets, in this order: nodes, nav_curves, signs, semaphores, spawn_points, terrain_point_positions, terrain_point_normals, terrain_point_variants, map_points, trigger_points, intersections, nav_nodes |

All offsets are from the start of the file. Terrain points have a separate position table and normal
table (both terrain_point_count entries of float3). 4 + 44 + 48 = 96.

## Records

**Node (104 bytes)**: i32 terrain_point_idx; i32 terrain_point_count; i32 variant_idx; i32 variant_count;
float3 position; float3 direction (the outward direction of the connection); i32 x 8 input_lanes;
i32 x 8 output_lanes. Lane values are nav curve indices, -1 for none. 16+12+12+32+32 = 104. Nodes in the
file are the prefab's control nodes in order; node 0 is the origin.

**Nav curve (132 bytes)**: token name; u32 flags; u32 leads_to_nodes (bit per prefab node); float3
start_position; float3 end_position; quaternion start_rotation; quaternion end_rotation; f32 length;
i32 x 4 next_lines; i32 x 4 prev_lines; i32 next_count; i32 prev_count; i32 semaphore_id; token
traffic_rule; i32 nav_node_idx. The 1.62 field order was verified by R round trips.

Nav curve flags (specs/format-unknowns.md B.1): bit 2 force no blinker, bit 3 right blinker, bit 4 left blinker; 5-6 allowed vehicles (older PNCF
flags); bit 13 low probability; bit 14 limit displacement; bit 15 additive priority; bits 16-19 priority
(0-15). Details of the lower bits are in W; the older wiki lists the 1.9 era flags: forced, priority,
etc. (open question 3).

**Sign (52 bytes)** (specs/format-unknowns.md B.3): token name (the prefab sign locator name); float3 position (+8); quaternion rotation (+20); token model = sign id (+36); token part (+44).
The sign model and sign definition live in
`/def/world/sign.sii`.

**Semaphore (84 bytes)**: float3 position; quaternion rotation; u32 type; f32 x 4 timing (cycle); u32
x 4 id/profile; the rest unknown. Semaphore profiles in `/def/world/semaphore_profile.sii`.

**Spawn point (36 bytes)**: float3 position; quaternion rotation; u32 type; u32 flags. Types 0-25:
none, trailer, unload_easy, gas, service, truck_stop, weigh_station, truck_dealer, hotel, custom,
parking, task, meet, company, garage, buy, recruitment, camera, bus_station, unload_medium, unload_hard,
unload_rigid, weigh_cat, company_unload, trailer_spawn, long_trailer (T; the SCS wiki's list stops
earlier). The map items Company, Service, Fuel Pump, Garage, Bus Stop attach to spawn points via
`slave_uids` (map-sectors.md).

**Map point (48 bytes)**: used by the editor route planner and the UI map. Size agrees across sources; the inner fields (flags, position, neighbor indices, lane data) are not independently confirmed (open question 1).

**Trigger point (48 bytes)**: u32 id; u32 action_token; float3 position; f32 range; u32 flags; used by
Trigger/Trajectory items (open question 5).

**Intersection (16 bytes)**: u32 id; f32 radius; u32 flags; u32 range.

**Nav node (188 bytes)**: the lane graph vertices used for AI routing; contains position, rotation, two
neighbor node sets with 4 entries each, and flags. R reads 188 bytes; semantics are documented only in
T. Treated as opaque until the traffic AI is built.

**Terrain point variant (8 bytes)**: u32 start; u32 length; indexes the terrain point tables; a node
picks one by `variant_idx`.

## Rules for prefab items (W, S)

- A prefab needs 2 to 6 control nodes, placed clockwise starting from the origin; terrain points lie on
  the right side of the path going out of the prefab.
- Junction prefabs: the entry/exit lane counts of each node and the arm angles must fit the connecting
  roads (Roadwright rule D01: within 8 degrees).
- A model's `terrain_point` positions drive terrain blending to neighboring items.

## Open questions

1. Map point, trigger point and nav node record layouts: sizes agree between sources, inner fields only
   documented in the GPL TruckLib. Needs an independent check.
2. Whether ppd versions after 0x19 exist in later 1.62 patches (none seen locally).
3. Nav curve flag bits 0-4 and what bits 7-12 do in 0x19 (older wiki flags are for 0x15 to 0x18).
4. Semaphore record: the last 20 bytes are unlabeled in public sources.
5. How trigger points reference Trigger map items by name vs index.
6. Whether spawn point types above 25 exist in ATS 1.62 DLC content.
