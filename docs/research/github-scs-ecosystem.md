# GitHub survey: open-source SCS ecosystem work we can cite, test against or call

Date: 2026-12-07. Method: `gh search repos` and `gh search code` (about 120 queries and topics), the repo lists of the
known authors, then README, tree and FORMAT docs of each candidate over the API. Nothing was cloned, built or run and no
source file was read in full. Stars and dates are from the API today. Where a row says "tree only" the code was not read.

Licence note: this repo is GPL-3.0 with a dual (MIT-style) grant on the listed performance crates
(`COPYRIGHT.md`), not purely permissive. So: MIT, Apache-2.0, CC0 and MPL code may be called or ported (keep notices);
GPL-3.0 code may be copied only into the GPL-only parts, never into the dual-licensed crates; GPL-2.0-only code
(TruckLib, Extractor) is format reference only, as `docs/formats/README.md` already says.
Clean-room rule (`AGENTS.md`): the "Risk" column says what each repo's own provenance allows us to read.

## Ranked table

Use: a = dependency we can call, b = format reference to cite, c = test data or validation. Risk: ok = no sign of
decompiled or copied SCS code; caution = read only the named files; DNR = do not read.

| # | Repo | Lang | Licence | Last push | Stars | What it is | Use | Risk |
|---|---|---|---|---|---|---|---|---|
| 1 | [Wilps93/scs_tools](https://github.com/Wilps93/scs_tools) | Rust | MIT | 2026-07 | 2 | HashFS v2, v1 and ZIP reader and packer, GDeflate, texture to DDS rebuild, all four SII encodings, delivery-log reader. `FORMAT.md` (374 lines) | b, c, maybe a | ok (caution) |
| 2 | [truckermudgeon/maps](https://github.com/truckermudgeon/maps) | TypeScript | GPL-3.0 | 2026-11 | 103 | Parses every ATS and ETS2 DLC map into JSON: sectors, prefabs (.ppd), models (.pmg), DDS, SII, road and prefab graph, routing | b, c | ok |
| 3 | [sk-zk/TruckLib](https://github.com/sk-zk/TruckLib) + [.HashFs](https://github.com/sk-zk/TruckLib.HashFs), [.Models](https://github.com/sk-zk/TruckLib.Models), [.Sii](https://github.com/sk-zk/TruckLib.Sii), [map-docs](https://github.com/sk-zk/map-docs) | C# | GPL-2.0 | 2026-11 | 51 | Map format v907 (1.59 to 1.62) read and write, .pm*, .ppd, binary .tobj, HashFS, .sii and .mat. Wiki item-by-item docs | b (already cited) | ok |
| 4 | [leonlarsson/truck-save-editor](https://github.com/leonlarsson/truck-save-editor) | Rust | MIT | 2026-12-05 | 21 | Save editor with crates `sii`, `hashfs`, `save`, `gamedata`; save modules for jobs, levels, hiring, purchases, garages, drivers, paint, statistics. Says it is checked in the game | b, c | ok |
| 5 | [sk-zk/Extractor](https://github.com/sk-zk/Extractor) | C# | GPL-2.0 | 2026-11 | 124 | Extracts HashFS v1, v2 and ZIP (including "locked" ZIP), path-finding for archives without a directory listing, SII auto-decode | c (oracle) | ok |
| 6 | [dariowouters/ts-map](https://github.com/dariowouters/ts-map) | C# | MIT | 2026-11 | 129 | Map renderer and tile exporter; loads map mods (ProMods, TruckersMP edits, Rusmap, Great Steppe, Paris Rebuild, Scandinavia) | b, c | ok |
| 7 | [RenCloud/scs-sdk-plugin](https://github.com/RenCloud/scs-sdk-plugin), [Funbit/ets2-telemetry-server](https://github.com/Funbit/ets2-telemetry-server), [mike-koch/ets2-mobile-route-advisor](https://github.com/mike-koch/ets2-mobile-route-advisor) | C#, JS | MIT, GPL-3.0, MIT | 2023 to 2026 | 287, 751, 163 | The de facto telemetry JSON schema and dashboard ecosystem built on the official SCS telemetry SDK | b, c | ok |
| 8 | [acesyde/truckpaint](https://github.com/acesyde/truckpaint) | Rust | MIT | 2026-10 | 0 | Paint-job editor; `docs/game-extraction-plan.md` (French) records `paint_job_mask`, `alternate_uvset`, truckpaint shader families and UV choice, checked over a full ETS2 pass | b | ok |
| 9 | [nautofon/*](https://github.com/nautofon): [Archive-SCS](https://github.com/nautofon/Archive-SCS), [scs-crs](https://github.com/nautofon/scs-crs), [ats-towns](https://github.com/nautofon/ats-towns), [ats-cities](https://github.com/nautofon/ats-cities), [cfd](https://github.com/nautofon/cfd), [Data-SCS-DefParser](https://github.com/nautofon/Data-SCS-DefParser) | Perl, data | Perl terms, CC0 (data) | 2026-07 to 12 | 1 to 3 | HashFS reference reader; ATS coordinate reference system; town, city and company directories | b, c | ok |
| 10 | [Trucky/sii-decrypt-ts](https://github.com/Trucky/sii-decrypt-ts), [CoffeSiberian/DecryptTruck](https://github.com/CoffeSiberian/DecryptTruck), [fangyi-zhou/sii-decode-rs](https://github.com/fangyi-zhou/sii-decode-rs), [TheLazyTomcat/SII_Decrypt](https://github.com/TheLazyTomcat/SII_Decrypt) | TS, Rust, Rust, Pascal | MIT, MIT, MIT, MPL-2.0 | 2023 to 2026 | 9, 26, 28, 81 | 3nK, ScsC (AES) and BSII decoders. SII_Decrypt's `Documents/Binary SII` pages are the original format notes | a, b, c | ok |
| 11 | [VietNguyen3095/scs2fbx](https://github.com/VietNguyen3095/scs2fbx) | Rust | MIT | 2026-08 | 0 | Vehicle mod to FBX: `pmd.rs`, `pmg.rs`, `pim.rs`, `pit.rs`, `hashfs.rs`, `sounds.rs`; `docs/FORMATS.md` (88 lines). Ships ConverterPIX (LGPL-3) as a separate exe | c | caution (own provenance unstated) |
| 12 | [doveis99/easy-scsmodmanager-rs](https://github.com/doveis99/easy-scsmodmanager-rs) (port of Switch-Bros/easy-scsmodmanager) | Rust | GPL-3.0 | 2026-11 | 0 | Mod and load-order manager | b | ok |
| 13 | [astral4/fsbex](https://github.com/astral4/fsbex), [Fmod5Sharp](https://github.com/SamboyCoding/Fmod5Sharp), [HearthSim/python-fsb5](https://github.com/HearthSim/python-fsb5) | Rust, C#, Py | Apache-2.0, MIT, MIT | 2021 to 2026 | 8, 48, 162 | FSB5 sample extraction (the container inside `.bank`) | a, c | ok |
| 14 | [ETS2LA/ETS2LA](https://github.com/ETS2LA/ETS2LA), [ETS2LA/data](https://github.com/ETS2LA/data) | Python, C# | GPL-3.0, MIT | 2026-11 | 816 | Self-driving built on telemetry plus map data; `data` is a ts-map fork that exports prefab nav data (archived, points to #2) | c | ok for `data`; DNR for `plugin` and `controller` |
| 15 | [CoffeSiberian/truck-tools](https://github.com/CoffeSiberian/truck-tools), [LIPtoH/TS-SE-Tool](https://github.com/LIPtoH/TS-SE-Tool), [ets666/ets666-tool](https://github.com/ets666/ets666-tool) | TS, C#, JS | GPL-3.0, Apache-2.0, GPL-3.0 | 2024 to 2026 | 385, 671, 59 | Older save editors; field lists for profile, economy and company units | b, c | ok |
| 16 | [MBCustoms/scs-modding-wiki-skill](https://github.com/MBCustoms/scs-modding-wiki-skill) | Markdown | MIT (wiki text is SCS's) | 2026-06 | 1 | Offline mirror of 163 pages of the SCS modding wiki | convenience only | ok; cite the wiki URL, not the mirror |
| 17 | [Koenvh1/ETS2-City-Coordinate-Retriever](https://github.com/Koenvh1/ETS2-City-Coordinate-Retriever), [ets2-local-radio](https://github.com/Koenvh1/ets2-local-radio) | C#, JS | MIT, MPL-2.0 | 2026 | 20, 306 | City coordinate JSON; radio stations written into `live_streams.sii` | c | ok |
| 18 | [simetry](https://github.com/adnanademovic/simetry), [AptS-1547/scs-sdk-crates](https://github.com/AptS-1547/scs-sdk-crates), [drysius/scs-telemetry-rs](https://github.com/drysius/scs-telemetry-rs) | Rust | MIT, Apache-2.0, unstated | 2024 to 2026 | 47, 2, 3 | Rust telemetry readers and typed SDK bindings | a (client side only) | ok |

## DNR: do not read (and why)

Clean room means no SCS code or addresses in any form, and these repos hold either. Do not open, grep, copy from or
ask an agent to summarize their source. Their READMEs say what they do; that is enough.

- [Laakdal/SPecSheet](https://github.com/Laakdal/SPecSheet) (Rust, MIT, 2026-11): its `docs/REVERSE_ENGINEERING.md` says the
  author ran REA with Ghidra on `eurotrucks2.exe` (hash given). DNR: `docs/REVERSE_ENGINEERING.md`, `research/`,
  `crates/specsheet-research`, `parity/`. The truck-assembly idea (accessories, locators, `suitable_for`, `conflict_with`) is
  already in the player's own def files; we read those ourselves.
- [dariowouters/ts-fmod-plugin](https://github.com/dariowouters/ts-fmod-plugin) (C++, MIT; its `memory.h` and
  `memory_structure.h` hold game memory layout), [ts-extra-utilities](https://github.com/dariowouters/ts-extra-utilities),
  [ScsRenderSteeringHookups](https://github.com/dariowouters/ScsRenderSteeringHookups),
  [ScsSaveCacheBuster](https://github.com/dariowouters/ScsSaveCacheBuster),
  [ScsUnitTypeCheckBypass](https://github.com/dariowouters/ScsUnitTypeCheckBypass): in-process hooks, so they carry
  executable signatures and offsets.
- [Baldywaldy09/*](https://github.com/Baldywaldy09) game-side repos (`Prism3D-Cache-Fix`, `x64dbgPrism3DUnitResolver`,
  `PrismTextureStreamer`, `TrailerUtils`, `ETS2MobileCam`, `TruckersMP-DLC-Bypass`): debugger plug-ins and hooks.
  The DLC-bypass repo is also a piracy tool; stay away for that reason too.
- [TrackAndTruckDevs/SPF-Framework](https://github.com/TrackAndTruckDevs/SPF-Framework),
  [Hary309/hry-core](https://github.com/Hary309/hry-core) and `hry-sic`, [ETS2LA/plugin](https://github.com/ETS2LA/plugin),
  [LucianLuu/WestPlay-CN-Vision](https://github.com/LucianLuu/WestPlay-CN-Vision) (`host`, `plugin`, `probe` crates),
  [Mateuslima09/MaxDevMod](https://github.com/Mateuslima09/MaxDevMod), [adamvirtualspace-lab/takeawalk](https://github.com/adamvirtualspace-lab/takeawalk),
  [JRDevo/ETS2-ATS-DLAA-DLSS-Injection-Mod](https://github.com/JRDevo/ETS2-ATS-DLAA-DLSS-Injection-Mod): hook or injection
  frameworks; same reason. (The `mapdata` crates of the last three read the player's files and are not hook code, but they
  sit beside it; if wanted, ask one agent outside the Rust crates to read only `crates/mapdata`.)
- [StidOfficial/truckersmp-server](https://github.com/StidOfficial/truckersmp-server) (C++, no licence, 2020): research on
  the closed TruckersMP wire protocol. We do not want that protocol, and it was reverse-engineered from a closed service.
- `Galetrastronghold/Euro-Truck-Simulator-2-TR` and `Boltwithyells/...-TR`, `Viewovershock24/...-hack-...`: "trainer" and
  "hack" repos with bait descriptions (SEO spam, likely malware). Do not clone or run.
- Provenance unknown, not checked: [StidOfficial/libscs](https://github.com/StidOfficial/libscs) (C++, no licence).

## Notes by rank

**1 Wilps93/scs_tools.** The most useful single find, and it fills three open items.
(a) Mods and old archives: both `rw-hashfs` and `wts-formats/src/vfs.rs` accept only HashFS v2 and refuse everything else
("only 2"). Its `FORMAT.md` sections 8 and 9 give HashFS v1 and ZIP (the format most mod `.scs` files use, and the "locked"
ZIP variant Extractor also handles). That is the "Mod loading: not started" row.
(b) It states a 24-bit wrap of both size fields for texture payloads over 16 MiB (a 44.7 MB sky texture "wraps twice") and
says the GDeflate tile table gives the true sizes. Our `texture::gdeflate_stream` takes the tile counts from the stream, but
`Vfs::packed` first slices `p.stored` bytes; check whether the stars and skybox textures read whole. Not tested here.
(c) Its DXGI table (section 5a) disagrees with ours in one place: it gives BC1 for code (0x8, 4) and BC7 for (0xE, 4) while
our `docs/formats/README.md` (open question 4) measured BC3 sRGB (DXGI 78) for Barstow ground and building materials. Our
measurement stands until a side-by-side says otherwise; run its `info` on the same textures and diff.
Provenance: the authors list ports of NVIDIA libdeflate (Apache-2.0 and MIT), Microsoft DirectStorage headers (Apache-2.0),
Archive::SCS, ConverterPIX (struct layout only) and SII_Decrypt. No decompiled code is claimed. The texture-layout section
says "reverse-engineered"; the method is not stated, so treat that section as a claim to verify, not a source.

**2 truckermudgeon/maps.** Parser files `sector-parser.ts`, `prefab-ppd-parser.ts`, `model-pmg-parser.ts`, `dds-parser.ts`,
`map-files-parser.ts` plus `libs/map` (`roads.ts`, `prefabs.ts`, `routing.ts`). Use as golden data: run `npx parser` on the
install, then compare per-item counts, node positions and prefab nav curves with `rw-scsmap` and `wts-nav`. It would settle
the prefab open questions (Q1 and Q4 in `prefab-descriptor.md`) with an independent reader and a route graph to test
the route advisor against. States that third-party map mods are unsupported, so it does not help the community-maps row.
Vendors NVIDIA libdeflate as a submodule. Last data release tracks current game versions.

**4 truck-save-editor.** Covers the open rows "Saves" and "Economy" from the other side: the real save schema (jobs, levels,
hiring, garages, purchases, statistics, `game_config.rs`) and a `sii` crate that reads text, 3nK, ScsC and BSII. Use it to
decide which fields a loader for the player's existing saves must read, and as a test input generator. The `live-plugin`
uses the official SDK. Our own `docs/saves.md` format (`SaveState` v2) is a private format; an importer needs this.
Treat the editor's idea of economy (payouts, XP) as observation, not a rule: the formulas still need our own
measurements from `/def/economy_data.sii` and delivery logs.

**3 TruckLib and map-docs.** Already the backbone of `docs/formats/*.md`. New since the specs were written: map format
907 now documented for 1.62; HashFs and Models packages split out. Keep citing, never copy (GPL-2.0).

**5 Extractor.** Use as an oracle for archive correctness: extract a DLC archive with it and byte-compare against
`rw-hashfs` output over all 4,674 map files we already round-trip. Its "path-finding mode" is a second source for recovering
names in archives with no directory listing. Not for adding as a dependency (GPL-2.0, C#).

**6 ts-map.** MIT, so we may port logic. Value is its list of tested map mods and a tile exporter: after loading ZIP archives
and a second map root, it is the first check for the "Community maps" and "ATS and ETS2 in one world" rows. Also a second
road-look and prefab renderer to compare lane and road widths.

**7 Telemetry.** Goal.md wants "exact, lossless telemetry" on one bus. Matching the RenCloud/Funbit channel names and units
on a local socket (a compatibility adapter, not a design constraint) would let every existing dashboard, SimHub profile and
overlay run against Open Truck Sim for free, and the M2 check ("same route in real ATS via rw-bridge and in ours") can
reuse these channel definitions. The official SCS SDK headers are the primary source; the plug-ins are the readable map of
them. [Lihis/scs-sdk](https://github.com/Lihis/scs-sdk) is the SDK with CMake (licence "other", check before copying).

**8 truckpaint.** The paint-mask row: its notes say a paint assignment needs `paint_job_mask`, that `alternate_uvset` picks
the UV set, and that the `truckpaint`, `truckpaint.tsnmap` and `truckpaint.tsnmapuv` shader families share rules with flags
`airbrush`, `flipflake`, `altuv`. That is a hypothesis list to test against our `docs/materials.md` and `docs/truck-model.md`
(only the reflection term for truckpaint is covered there today). Check against the SCS Blender Tools shader sources we
already cite. It also names a case with no matching def (`paint_job/accessory/hu_sml_m20_a.sii`) that is a ready test row.

**9 nautofon.** `scs-crs` (CC0) is a defined coordinate reference system for ATS: the missing link for the "whole US at real
scale from open data" end goal and for the lat/lon of the globe row; truckermudgeon's `projections.ts` is the code form.
`ats-towns`, `ats-cities` and `cfd` are CC0 name lists usable as test data for the city and company tables.
Archive::SCS is the community reference reader that HashFS notes by others are built on (Artistic or GPL).

**10 SII decoders.** The text and BSII path for stock 1.62 defs is done (`definitions-sii.md`). The remaining open question
(Q3, ScsC key and 3nK table licence status) only matters for importing a player's encrypted save or profile, since stock
defs need neither. The key and table are published in many MIT and MPL repos; cite MPL-2.0 SII_Decrypt for the format and
keep key bytes out of our source, as the spec already decides; load them from a user-visible config if an importer is built.

**11 scs2fbx.** A third independent `.pmd` and `.pmg` reader plus an audio path (vgmstream for banks). Use to validate our
vertex stride and LOD notes (`models.md` Q4, Q5, Q7) by diffing output geometry, not by reading its code first.

**12 mod manager.** The mod rows: load order, `manifest.sii` and the mod folder layout. The game's own mod manager format is
on the wiki; this is the readable consumer of it. GPL-3.0, so a spec reference.

**13 FSB5.** `wts-audio/src/fsb5.rs` and `fev.rs` already read bank sample tables and event data from the install. Run `fsbex`
or `Fmod5Sharp` over the same banks as a decode oracle (sample counts, rates, loop points); both MIT or Apache-2.0.
For the sound-level items in `docs/sound-levels.md`, nothing here replaces our own listening and measurement.

**14 ETS2LA.** Only a use as a scenario source: it needs lane and nav-curve data to drive, so its `data` fork documents which
prefab fields it needed for lane-follow. Compare with the `wts-nav` and `wts-traffic` inputs, including the Berlin
lane-follow case that fails today (README M5 row).

## Gaps from `docs/slice-defects.md`, the specs and the README, and what covers them

| Our gap | What the survey found |
|---|---|
| Paint masks and livery shader | #8 truckpaint notes (hypotheses); SCS Blender Tools flavors already cited. No other open source |
| Collision | Nothing. No public SCS collision (.pmc) parser beyond TruckLib.Models and ConverterPIX (cited in `collision.md`); keep our own tests |
| Sound | #13 FSB5 oracles only. No open FMOD-event reader for SCS banks; our `audio-bank-format.md` stays the reference |
| Saves | #4, #15, #10: schema, field names, test saves |
| Economy | No open formula source. Data is `/def/economy_data.sii`, cargo and company defs in the install; #4 for what a save stores |
| Mods | #1 (HashFS v1, ZIP, locked ZIP), #5, #6, #12 |
| Two-player | No open SCS multiplayer exists. TruckersMP is closed; its public repos are an API client and a small game-client SDK. Design stays ours on the deterministic sim (goal.md) |
| Physics and truck data | No public physics analysis found. SCS physics lives in the install's `.sii` data (already parsed in `wts-drive`); the stock-behavior traces we recorded remain the only check |
| Community maps | #6 (tested mod list); #2 explicitly does not support them |
| Real-US scale endgame | #9 `scs-crs`; #2 `projections.ts` |

## What was not searched or not verified

- GitLab, Codeberg and Bitbucket (jammerxd's `sii-decryptsharp` is on GitLab), SCS forum threads, Discord.
- Trailer and cargo data dumps as a standalone repo: none with a licence and a recent date turned up (one 0-star HTML
  cargo list was seen and not opened). The install's own `/def` files are the source and are already read.
- Generic Rust netcode crates for the two-player item are outside this survey.
- GitHub search API ran dry twice (30 per minute); the code-search hits for Rust SCS readers are the first 15 per query, so
  small new repos may be missing. The Rust cluster of Nov and Dec 2026 (items 1, 4, 8, 11, 12 and SPecSheet) is new
  and unreviewed by anyone but its authors; trust is lower than for TruckLib and ts-map, which have years of use.
- No licence file was opened; licences are the API's SPDX field. TruckLib and Extractor read "GPL-2.0"; whether that is
  "only" or "or later" was not checked. Treat both as "only".
