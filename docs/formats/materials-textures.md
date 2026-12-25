# Materials and textures: .mat, .tobj, .dds, HashFS v2 image entries

Confidence: **medium**.

## Sources and licenses

| Tag | Source | License |
|---|---|---|
| S | [SCS wiki: Engine/Units](https://modding.scssoft.com/wiki/Documentation/Engine/Units), [Formats](https://modding.scssoft.com/wiki/Documentation/Engine/Formats), [Blender Tools: Supported shaders](https://modding.scssoft.com/wiki/Documentation/Tools/SCS_Blender_Tools) | none stated |
| C | [mwl4/ConverterPIX](https://github.com/mwl4/ConverterPIX) `material/*`, `texture_object.cpp` | LGPL-3.0; own words |
| TM | [TruckLib](https://github.com/sk-zk/TruckLib) / Extractor | GPL-2.0; read only |
| R | Roadwright `rw-hashfs` | ours |

## .mat (text)

A text file with the unit grammar of definitions-sii.md but without `SiiNunit`:

```
effect : "eut2.dif.spec" {
    attribute : value
    ...
    texture : "texture_base" {
        source : "/material/path/name.tobj"
    }
}
```

- Older files start with `material :` instead of `effect :`; and before 1.47 used `texture[n]` and `texture_name[n]`
  keys. A reader must accept both. (S, C)
- `effect` names the shader: `eut2.<family>.<features>` (e.g. `dif`, `dif.spec`, `dif.spec.weight`, `lamp`,
  `window`, `terrain`, `dif.lum`, `sky`). The full list and their attributes (`flags`, `diffuse`,
  `specular`, `shininess`, `add_ambient`, `aux[n]` data) is on the Blender Tools shader page.
- Attributes are float/int/vector arrays; shader reads them by name (`aux[0]`, `aux[1]` etc.).
- A `texture` block can be named `texture_base`, `texture_detail`, `texture_oclu`, `texture_reflection`,
  etc., mapping to samplers of the shader.

## .tobj (texture object, binary)

| Offset | Type | Field |
|---|---|---|
| 0 | u32 | magic 0x70B10A01 |
| 4 | u32 | unknown |
| 8 | u32 | map type (1D, 2D, cube) |
| 12 | u32 | filter: min, mag, mip filter (3 x u32) |
| 24 | u32 | address mode u, v, w (3 x u32, packed 3 x u8 in newer versions) |
| ... | | compression, anisotropic, color space (sRGB or linear), bias (40 byte header total) |
| 40 | entries | per face: u32 path length, u32 unknown, path (UTF-8, no terminator). Cube maps have 6 entries |

The path points to a `.dds` (or `.png` in modded assets). C documents the layout; R reads it only to find
the DDS path. Exact flags positions in the 40-byte header: open question 1.

## HashFS v2 (game since 1.50)

In HashFS v2 archives a texture may be stored as raw image data plus metadata instead of a DDS file.
Entries in the archive for one texture object: (R, TM)

- `img`: two u32 words packing width, height, mip count, DXGI format, cube flag, array count, pitch
  alignment, image alignment.
- `sample`: one u32 packing min/mag/mip filter and address modes (same information as `.tobj`).
- `plain`: compression type, compressed and uncompressed size, offset to the data.
- Variants `mip0`, `mip1`, `miptail`: mip levels are split in separate streams; combine them.

To rebuild a DDS: write the `DDS ` magic, a 124 byte header with DX10 extension carrying the DXGI format,
and the mip chain in order. The block compressed formats seen in game data are BC1, BC3, BC5, BC7 and
uncompressed BGRA/R8 (open question 3). The player's game is read from its own archives only; do not
redistribute.

## .dds

Standard DDS with DX10 header where needed. Pre-1.50 textures can be DXT1/DXT5 only. Normal maps use
BC5 (two channels) or DXT5nm (G, A channels). Color space comes from the .tobj (`color_space` field), not
the DDS.

## Open questions

1. Exact bit packing of the 40-byte `.tobj` header and the `sample` word (3 address modes plus filters).
2. How `img` words pack width/height/mips in 1.62 (R and TM agree on fields, not on bit positions in all
   cases).
3. Partly resolved 12-05: the DXGI number is `(word1 >> 4) & 0xff` of the `img` words. Measured at the Barstow M0 spot: ground and building materials are BC3 sRGB (DXGI 78). M0 also handles BC7 (97/98/99), but which formats occur across 1.62 is not measured; a census is still open.
4. Whether 1.62 still ships `.tobj` + `.dds` for non-HashFS v1 content (mods), and how the engine falls back.
5. Shader attribute semantics per effect (`aux[n]`) for the effects used by roads and terrain.
6. Normal map convention (green channel up or down) per effect.
