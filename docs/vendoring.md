# Crates copied from Roadwright

Three crates from Roadwright (same author) live in `crates/` under their original names, so this
repo builds on its own:

| Crate | What we use | Its own dependencies |
|---|---|---|
| `rw-hashfs` | HashFS v2 archive reader, the salted CityHash64 path hash | `flate2`, `thiserror` |
| `rw-scsmap` | `.base`, `.aux` and `.data` sector reader: items, nodes, road and prefab payloads | `rayon`, `serde`, `thiserror` |
| `rw-catalog` | `.sii` unit parser (with includes), `.ppd` prefab descriptor reader | `rw-hashfs`, `serde`, `thiserror` |

- Copied on 2026-12-05 from Roadwright commit `1ddc248`. They keep edition 2021.
- Checked on copy: no decompiled code, no addresses or byte patterns from game binaries, no
  personal details. `cargo check --workspace --all-targets` and their 19 tests pass.
- To resync: `git -C <roadwright> archive <commit> crates/<name> | tar -x`, then put back
  `edition = "2021"` in each `Cargo.toml` and note the new commit here.
- Still to do: `rw-scsmap` also writes maps, and this repo only reads them. Trim the writer when
  convenient.

## Our own readers

These live in `crates/wts-formats`:
- `.pmd` and `.pmg` models;
- `.mat` materials;
- `.tobj` and `.dds` textures;
- `def/world` definitions.

Roadwright's versions live in crates that pull in its map generator (`rw-prefab`) or wgpu
(`rw-render`), so this repo has its own.
