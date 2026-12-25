# File format specs (public sources only)

Clean-room specs for the game data Open Truck Sim reads. Built from public documents and open parsers
plus our own Roadwright crates (`rw-scsmap`, `rw-hashfs`, `rw-catalog`), which round-trip all 4,674 map
files of ATS 1.62 byte for byte. No decompiled game code was read. GPL sources (TruckLib) were read for
understanding only; nothing is copied and keys or tables are not embedded. Each spec lists its sources and
licenses and ends with "Open questions" for the RE flow.

| Spec | Covers | Confidence |
|---|---|---|
| [map-sectors.md](map-sectors.md) | .mbd, .base, .aux, .snd, .data, .desc, .layer, nodes, every item type, map version 907 | high |
| [road-terrain-generation.md](road-terrain-generation.md) | road_look / template defs, rows and columns, terrain profiles, quad data, what M0 must generate | medium-low (template deformation undocumented) |
| [models.md](models.md) | .pmg .pmd .pmc .pma | medium-high (pma, bones medium) |
| [materials-textures.md](materials-textures.md) | .mat, .tobj, .dds, HashFS v2 image entries | medium |
| [definitions-sii.md](definitions-sii.md) | .sii/.sui text, BSII, ScsC, 3nK | high text, medium binary |
| [prefab-descriptor.md](prefab-descriptor.md) | .ppd 0x19: nodes, nav curves, signs, spawn, map/trigger points | medium-high |

## Open questions, ranked

1. ~~Road template deformation along the spline~~ Resolved 12-05 by M0 (`crates/wts-world/src/build.rs` `bend_template`, matches rw-render; renders right on stock 1.62). See road-terrain-generation.md.
2. ~~PMG piece +60 field~~ Resolved 12-05: vertex stride. M0 (`wts-formats/src/model.rs`) reads positions, normals and UVs at base + v*stride and stock models render right. Index offset is at +0x60.
3. Quad grid columns for prefab corners, and quad nibble order (map-sectors.md Q1, Q2).
4. HashFS v2 `img`/`sample` bit packing (DXGI number found 12-05: `(word1 >> 4) & 0xff`; measured at the Barstow spot: ground and building materials are BC3 sRGB (DXGI 78); M0 also maps BC7 97/98/99 but has not seen which occur; no census yet) (materials-textures.md Q1-Q3).
5. Map point, trigger point, nav node and semaphore inner fields in .ppd (prefab-descriptor.md Q1, Q4).
6. Wiki flag-bit conflicts: road_flags bits 5/6, model flag bit 12 (map-sectors.md Q3).
7. ScsC key and 3nK table license status; stock 1.62 defs need neither (definitions-sii.md Q3).
8. .mbd start_position fourth float, Hinge/Camera flags, prefab vegetation unknown 16 bytes (map-sectors.md Q4, Q6).
9. pmg 112-byte header exact fields, LOD switch distances, pma frame layout (models.md Q4, Q5, Q7).

## For M0 right away

- Stock 1.62 defs are plain text; a text SII parser suffices.
- Map items are not length-prefixed; fail loudly on an unknown item type or version above 907.
- Item sector = sector of the node center; .data entries need the matching .base item to decode.
