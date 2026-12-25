# Roads and terrain: how geometry is generated from items and definitions

Confidence: **medium-low**. The data inputs (item fields, def keys) are well documented and verified on
1.62. How the game deforms a road template model along a spline is NOT documented publicly; sections
below say which parts are fact and which are inference.

## Sources and licenses

| Tag | Source | License |
|---|---|---|
| W | [map-docs wiki](https://github.com/sk-zk/map-docs/wiki) (Road, Terrain, Road-data, Quad-info pages) | none stated |
| S | [SCS modding wiki, Map Editor tutorials](https://modding.scssoft.com/wiki/Tutorials/Map_Editor) and [Engine/Units](https://modding.scssoft.com/wiki/Documentation/Engine/Units) | none stated |
| D | Stock 1.62 ATS defs `def/world/road_look.template.sii`, `road_look.sii`, `road_edge.sii`, `terrain_profile.sii` (the player's own data, read as plain text) | game data, not redistributed |
| R | Roadwright `rw-edit` (`editor/defs.rs`, `geom.rs`, `rules.rs`) and `rw-gen/src/library.rs` (our code) | ours |

## 1. What a road item points at

A road item (map-sectors.md) names a `road_look` token. That token is a unit in one of two files:

- `/def/world/road_look.template.sii` (template looks, used by all current roads).
- `/def/world/road_look.sii` (legacy looks, 1.4x era, still present).

### Template look keys (D, verified by reading the 1.62 file; unit class `road_look_template`)

| Key | Type | Meaning |
|---|---|---|
| `template_right`, `template_left` | string path | `.pmd` of the road model under `/road_template/...`. Single carriageway: only right is set. Divided: both |
| `lanes_right[]`, `lanes_left[]` | unit refs | `traffic_lane.*` units: lane count and type per side |
| `lane_offsets_right[]`, `lane_offsets_left[]` | float2 `(x, y)` | lateral offset of each lane's center in meters, e.g. `(1.75, 0)`; second value unused in samples |
| `road_offset` | float | lateral shift of the whole road from the item path |
| `shoulder_space_left`, `shoulder_space_right` | float | width reserved for shoulder |
| `compatible_edges_left[]`, `compatible_edges_right[]` | unit refs | allowed `road_edge` units |
| `template_variants_right[]`, `template_variants_left[]` | unit refs | `road_template_variant` units: `variant_names[]` plus `lanes_*`; the road item's `*_template_variant` token picks one |
| `add_parts_left[]`, `add_parts_right[]` | tokens | optional parts of the template model (turn lanes, bus lane) enabled via road data |
| `overlay_schemes[]`, `model_variants[]`, `lane_variants[]` | | allowed values for the road item tokens |
| `template_repeat` | int | repeat length hint of the template pattern |
| `invisible`, `slow_time` | | misc |

### Legacy look keys (D)
`road_size_left/right`, `shoulder_size_left/right`, `tex0_*`/`tex1_*` and `trans_tex*` (textures),
`center_line_*`, `inner_line_style`, `outer_line_style`, `ui_map_median_width`. Legacy roads are a flat
textured strip: width = road_size, paint from the line styles.

### Edges and railings
`road_edge` units: `model` (path), `variant_5`, `variant_15`, `look`, `width`. The two variant keys
hint at two section lengths (5 m and 15 m); see open question 2. A road item stores four edge tokens
(per side, an outer and an inner edge) and per-section overrides in road data.

## 2. Section lengths (rows)

Road item geometry is built from sections along the path. Documented in W and implemented in R
(`geom.rs::road_rows`):

- Normal road: one row every 15 m, rows = ceil(length / 15).
- High-poly road flag (item flag bit 24): 5 m rows, three times as many.
- Superfine (road_flags bit 1, legacy): W says 1 m rows. Unverified in 1.62.
- Terrain item: row size set by terrain flags bits 4-5 (4, 16, 12 or 2 m).
- Minimum road length by mode: 3.75 m, 1.25 m, 0.4 m.

Quad grids (map-sectors.md, quad_info) store `size_y` rows. R matches the stored `size_y` to
`ceil(length/15)` (times 3 for high poly) on stock data; the check passes on the stock 1.62 map.

## 3. Terrain columns (across)

Each road side has `terrain_size` (u16 /10 m, up to 6500 m in the data) and a terrain profile token
(`terrain_profile.sii`, class unit with paired arrays):

- `height[]`: height values at column boundaries, interpreted relative to the road edge.
- `step[]`: width of each column in meters.

R and W agree on this rule (fact for the first, inference for the second): columns start at the road
edge; walk the `step[]` list adding widths until the sum reaches `terrain_size`; if the list ends first
the last step repeats; cap at 63 columns. The result is `quad_info.size_x`. The profile `coef` of the
road item scales the profile heights. `previous_profile`/`previous_coef` (terrain items) let the
transition between two chained items blend.

W's "Default row sizes" for terrain profile 0: 1, 1, 1, 2, 6, 6, 10, 10, 10, 20, 40, 50, 50, 50, 100 m.
That list matches the stock `terrain.profile0` in 1.62 (R checked).

## 4. What each grid cell holds

From map-sectors.md quad word: material index, blend material, blend opacity, four corner colors,
vegetation override. Terrain materials resolve through `/def/world/terrain_material` units to `.mat`
files (materials-textures.md). `offsets` and `normals` lists override single vertices (editor sculpting).

Vertex positions of an unedited grid: x from the road edge outward by column boundary, height from the
profile `height[]` times coef plus the terrain noise (item flags noise bits: 100, 50, 0 percent),
y along the path by row. Whether the game adds random noise per vertex from `random_seed` and how is
not public (open question 4).

## 5. What M0 must generate (summary for the engine)

Per road item, per side: (a) the road surface from the template model, (b) edge models, (c) terrain
quads outward from the edge for `terrain_size`, (d) roadside models (lamps, guard rails, sidewalk) from
road data and railings, (e) vegetation by seed and density, (f) paint and overlay from `overlay_scheme`.
Everything but (a) and (b) is data driven and documented; (a) and (b) rely on the template `.pmd`/`.pmg`
(models.md) being stretched along the Hermite spline.

Resolved 12-05 by M0 (renders right on stock 1.62, `crates/wts-world/src/build.rs` `bend_template`, checked against rw-render): copies = round(length / template span). Each vertex's along-coordinate maps to t on the Hermite curve, whose tangents are the node forward vector times the chord length. Vertex x moves along the frame's right vector. The left side uses x -> -(x + offset), along -> 1 - along, and negated normals.

Template model deformation (inference, from how the editor looks and from R's drive checks, NOT a
documented rule): the template is a short model (one repeat), its vertices are mapped by their distance
along the model's long axis to a position along the spline (arc length), and by lateral offset to
left/right of the path. Heights follow node rotation (superelevation by roll of the node quaternion).
This must be confirmed by the RE flow before M0 relies on it (open question 1).

## Open questions

1. Template deformation: how the game maps a template model onto the spline (arc length vs parameter,
   how lateral offsets interact with `road_offset`, how roll/bank applies, where `template_repeat`
   enters). No public document describes it.
2. Whether `variant_5`/`variant_15` in `road_edge` mean "use for 5 m / 15 m sections", and how the
   3-quad edge-override sections in road data map to rows.
3. Quad grid size for prefab corners (`size_x` x `size_y` of the six grids): unconfirmed.
4. Terrain vertex noise: algorithm and seed use are undocumented; W only gives the three noise levels.
5. Superfine and high-poly row sizes in 1.62 (W says 1 m and 5 m; R only verified 15 m and 5 m).
6. How `lane_offsets` pairs' second value is used.
7. Which of `road_look.sii` legacy looks still appear in 1.62 ATS data (they exist in the defs).
