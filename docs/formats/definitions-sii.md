# Definitions: .sii / .sui text, BSII binary, ScsC and 3nK encoding

Confidence: **high** for the text format and for the local 1.62 state; **medium-high** for BSII (MIT-licensed
reference decoder available); **medium** for encrypted forms.

Local finding (checked 2026-12-05 with a text search over the ATS 1.62 extracted `def` tree): every `.sii`
and `.sui` file starts with `SiiNunit`; no `BSII`, `3nK` or `ScsC` magic occurs. So M0 can read stock
1.62 definitions with a text parser alone. Binary and encrypted forms matter for mods and saves.

## Sources and licenses

| Tag | Source | License |
|---|---|---|
| S | [SCS wiki: Engine/Units](https://modding.scssoft.com/wiki/Documentation/Engine/Units) | none stated |
| DT | [CoffeSiberian/DecryptTruck, crate decrypt_truck](https://github.com/CoffeSiberian/DecryptTruck) | MIT; BSII layout described from it |
| TS | [TruckLib.Sii](https://github.com/sk-zk/TruckLib) | GPL-2.0; read only. Do NOT embed its key or tables |
| LZ | [Luzifer/sii](https://github.com/Luzifer/sii) | no license stated; not used |
| ID | [idma88/sii_decode](https://github.com/idma88/sii_decode) | MPL-2.0; not used beyond confirming the ScsC layout |

## Text format

```
SiiNunit
{
class_name : unit.name {
 attribute: value
 array_attr[]: value
 array_attr[]: value
}
}
```

- First token `SiiNunit`, then a `{ ... }` block of units. A unit is `class : name { attributes }`. Names are
  dotted identifiers (`road_look.us.2lane`) or `_nameless.xxxx.xxxx.xxxx` for unnamed.
- Comments: `#` and `//` to end of line, `/* ... */` blocks.
- `@include "path.sui"` pulls a file in place (paths absolute inside the archive, e.g. `/def/...`). `.sui` is the
  extension for include fragments with no `SiiNunit` wrapper.
- Arrays: either `name[]: v` per element (appended), or `name: N` followed by `name[0]: ...`, `name[1]: ...`.
- Value types: string (quoted, may contain escapes), float, hex float `&3f800000`, `float2..float4`
  as `(a, b, c)`, fixed, quaternion `(w; x, y, z)`, int, uint, bool (`true`/`false`), token (unquoted word),
  `owner_ptr`/`link_ptr` (unit names), resource tie. Numbers may be decimal or `&hex` raw floats.
  (S)
- Attributes may repeat the class name in a derived unit via `: .parent_unit` inheritance in some files; the
  stock 1.62 map defs do not use it.

## BSII (binary form, signature `BSII`)

| Type | Field |
|---|---|
| u32 | signature: the four bytes B S I I |
| u32 | version: 1, 2 or 3 |
| blocks until EOF | see below |

Block: u32 type. Type 0 defines a structure: u8 validity, u32 structure_id, string name (u32 length +
UTF-8), then segments {u32 value_type, string name, and for value_type 0x37 an ordinal string table (u32
count, then entries {u32 value, string name})} ending with a segment of value_type 0. Any other type
number is the structure id for a data block: an ID (below), then one value per segment of that structure
in order. 

- ID: u8 part_count, then that many u64 encoded tokens (dotted name); 0xFF means a nameless unit followed by a
  u64 address form.
- Encoded string (u64): base-38, lowest digit first, same as the map token (map-sectors.md).
- Value types: 0x01 string, 0x03 encoded string, 0x05 float, 0x07 float2, 0x09 float3, 0x17 float4 or
  quaternion, 0x19 vec8 (vec7 in version 1), 0x25 int32, 0x27 uint32, 0x29 int16, 0x2B uint16, 0x31 int64,
  0x33 uint64, 0x35 bool, 0x37 ordinal string, 0x39 / 0x3B / 0x3D id forms. The array form of a type is the next
  odd/even code (u32 count first).
- Version differences: vec8 is vec7 in version 1. Other differences between versions 1 to 3 are in the MIT source (DT) and not summarized here (open question 2).

## Encrypted forms

- **ScsC**: u32 magic `ScsC`; 32 byte HMAC; 16 byte IV; u32 decrypted size; then the payload encrypted with
  AES-256-CBC and compressed with zlib. The AES key is a fixed 32 byte constant. It is published in the GPL
  source TS (symbol: the key array in the SII decryptor, file `SiiFile`/`Decryptor`). This spec does NOT print it.
  Before using it, the key must be taken from a source whose license allows it or rederived by the RE flow.
- **3nK**: magic `3nK`, u16 version, u8 seed, then the payload XORed with a 256 byte table indexed by
  `(seed + i) mod 256` (TS, also in the MIT DT crate). The table is not reproduced here either.
- Saves and profile files (`game.sii`, `info.sii`) are usually ScsC. Game archive defs are plain text.

## Units that matter for map data (stock 1.62, all text)

`def/world/*.sii`: `road_look.template.sii`, `road_look.sii`, `road_edge.sii`, `terrain_profile.sii`,
`prefab.sii`, `model.sii`, `sign.sii`, `semaphore_profile.sii`, `terrain_material.sii`, `vegetation.sii`,
`mover.sii`, `traffic_lane.sii`. `def/city/*.sii`, `def/company/*.sii`, `def/country.sii`, `def/climate.sii`.
Other defs: `def/cargo`, `def/vehicle`, `def/economy_data.sii`. The files are `@include` heavy: each directory has
a master file with `@include` lines for pieces.

## Open questions

1. Which BSII version (if any) the game still writes in 1.62 (no BSII in stock defs; mods may use it).
2. BSII value type codes 0x17 and 0x3D, and per-version differences: confirm against a binary sample before a writer relies on them.
3. The license status of the ScsC AES key and the 3nK XOR table: published in GPL code; treat as not safely
   embeddable until clarified.
4. Whether `@include` has path rules relative to the including file (stock uses absolute paths only).
5. Exact escape rules inside quoted strings.
6. Whether derived-unit inheritance (`.parent`) is ever used by 1.62 ATS DLC defs.
