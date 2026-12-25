# Models: .pmg (geometry), .pmd (looks/variants/materials), .pmc (collision), .pma (animation)

Confidence: **medium-high** for pmg/pmd/pmc headers and the vertex layout; **medium** for pma and bones.
Local check: a stock 1.62 cross_temp prefab has pmg 0x15, pmd 4. Roadwright's `rw-catalog/src/models.rs`
reads the stock ATS models.

## Sources and licenses

| Tag | Source | License |
|---|---|---|
| C | [mwl4/ConverterPIX](https://github.com/mwl4/ConverterPIX) `structs/*.h`, `model/*` | LGPL-3.0; structs described in own words, nothing copied |
| TM | [sk-zk/TruckLib.Models](https://github.com/sk-zk/TruckLib) | GPL-2.0; read only |
| S | [SCS wiki, Engine/Formats](https://modding.scssoft.com/wiki/Documentation/Engine/Formats), [Modding guides 1.6](https://modding.scssoft.com/wiki/Games/ATS/Modding_guides/1.6) | none stated |
| B | [SCS Blender Tools wiki](https://modding.scssoft.com/wiki/Documentation/Tools/SCS_Blender_Tools) | none stated |
| R | Roadwright `rw-catalog` | ours |

Files are read through HashFS (`rw-hashfs`; archives `def.scs`, `base.scs`, `core.scs`, `ats...scs`).
A model `name` consists of `name.pmg` + `name.pmd` (+ `name.pmc`, `name.pma`, `name.pmg` for LODs
`name_lod1`... inside one pmg).

## .pmg (geometry), version 0x15 in 1.62; older 0x13 and 0x14 exist

Header, 112 bytes (little endian). Only the size and the leading bytes are verified. The list is the
order common to the public sources: counts first, section offsets last (open question 7).

| Type | Field |
|---|---|
| u8 + 3 char | version (0x15) and ASCII `gmP`, so the bytes are `15 67 6d 50` |
| u32 x N | counts: pieces, parts, locators, bones, total vertices, total indices |
| u32 | skeleton hash |
| float3 x 2 | model bounding box min, max |
| u32 x N | offsets of: pieces, parts, locators, bones, string pool, vertex data, index data |

**Piece header (100 bytes)**: holds vertex and index counts, material index, UV set count, bounding data and offsets into the vertex and index pools. Only one offset is certain: the i32 at +60. The C and TM sources
label the field at offset +60 "skeleton offset", while the SCS 1.6.2 wiki and R treat the field at +60 as the
**vertex stride in bytes**. R reads it as stride and parses all stock models, so use stride (open
question 1). bounding box and sphere per piece follow, then offsets of vertex and index data.

**Vertex** (one record per vertex, order per piece flags, size = stride):
position float3; normal float3; tangent f32 x 4 (optional); color u32 (optional; stored value is
doubled when decoded); color2 u32 (optional); UV f32 x 2 for each of texcoord_width sets; bone indices
u8 x 4 and weights u8 x 4 (rigged only). Which optional fields exist follows from the stride and
the flags (C describes this as `format`).

**Index**: u16 triples, triangles in CCW order. Vertex positions are in meters, model space, +Y up, -Z
forward. (SCS world forward is -Z; Blender export swaps axes.)

**Part (24 bytes)**: token name; u32 piece_count; u32 first_piece; u32 locator_count; u32 first_locator.
**Locator (44 bytes)**: token name; u32 hookup (string offset); float3 position; float3 scale;
quaternion rotation. **Bone (200 bytes)**: token name, parent index, transform and inverse (4x4 floats
each). Hookups name attach points ("lamp", "sign"). Bone semantics and what 1.62 does with
non-skinned pieces: open question 3.

LODs: pieces are grouped per LOD level through the `.pmd` look/part tables and named `lod0..lodN`;
the lod switch distance is in the model's `.sii` or in the prefab/model unit (open question 4).

## .pmd (descriptor), version 4

Header 64 bytes: u32 version (4); u32 look_count; u32 variant_count; u32 part_count; u32
attribute_count; u32 material_count; u32 piece_count; offsets of: looks, variants, parts, attribute
definitions, attribute value blocks, material path offsets, material path block. Records:

- Looks and variants: token name pairs; each look has a name and its materials; each variant picks a
  value for each "attribute" (usually `visible` toggles parts).
- Attribute definition: token name, u32 type, u32 offset to value block.
- Material table: look x material grid of u32 offsets into a null-terminated path block, giving a `.mat`
  path (materials-textures.md) per piece per look.

R lists a prefab's available looks and variants through this table; it matches the editor's menus.

## .pmc (collision), version 6

Header 40 bytes: u32 version (6); counts of pieces, variants, locators; offsets. Locators have types and
sizes: box 64 bytes, sphere 40, cylinder 60, convex 56 (more exist in older versions). Convex pieces store
a hull in the vertex data and a triangle list. One pmc piece set per variant. A model without .pmc has no
collision, which is the usual state of vegetation and distant models.

## .pma (animation), version 5 (3 and 4 older)

Header 84 bytes: u32 version; u32 bone_count; u32 frame_count; f32 frames_per_second; f32 duration; u32
x offsets; token bone names. Frames are 56 bytes per bone per frame: quaternion rotation, float3 translation,
and a scale/orientation block (three 16 byte and one 8 byte). Used for animated models, doors,
windmills, pedestrians. Ordering of bones matches the skeleton in the pmg. Details of the 56-byte
frame are not fully labeled in any public source (open question 5).

## Open questions

1. Resolved 12-05: PMG piece +60 (0x3c) is the vertex stride. M0 reads vertices at base + v*stride and stock models render right; the index offset is at +0x60. (C and TM call it "skeleton offset"; they are wrong for 1.62.)
2. The pmg 0x15 piece header comments in C disagree with its declaration order. Use declaration order
   (index offset last), matching R.
3. Bone and hookup fields in pmg: what the inverse bind matrix and parent index mean for non-skinned
   models.
4. LOD switching rule: where distances are stored.
5. pma 56-byte frame layout inner fields; whether pma 0x06 exists in 1.62.
6. Whether pmg 0x16 or pmd 5 appear in 1.62 DLC models (none in local stock).
7. Exact header fields of pmg 112-byte header beyond the counts above; verify against R before writing a
   loader.
