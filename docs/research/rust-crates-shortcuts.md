# Rust crates and projects that could save us time (2026-12-07)

Source: crates.io and GitHub metadata read on 2026-12-07 plus web searches for gaps. Nothing was built,
linked or benchmarked; "weeks" are rough estimates from system size. Allocation and threading notes come
from documented design. Bevy-specific and SCS-format projects are covered elsewhere; items already in
`internal-surveys.md` are repeated only where the verdict changes.

Our licence is GPL-3.0-only (`Cargo.toml`), so GPL-3 code (Rigs of Rods, VDrift, Slint's GPL option) can be
used with attribution; the clean-room rule in `AGENTS.md` is about SCS code only.


## Ranked by time saved

| # | Crate or project | Replaces or saves | Weeks | Verdict |
|---|---|---|---|---|
| 1 | egui + egui-ash-renderer (+ egui_plot, egui_dock, transform-gizmo-egui) | editor, photo-mode panel, debug and telemetry panels, gizmos | 6-10 | Adopt at M4 (debug panels sooner) |
| 2 | wasmtime (or wasmi) | mod loading: sandbox, ABI, hot swap | 4-8 | Adopt at M4 |
| 3 | iroh (quinn underneath) | two-player transport: NAT traversal, relay, encryption | 4-6 | Adopt at M4 |
| 4 | audionimbus (Steam Audio) | sound occlusion, reflections, HRTF | 4-6 | Adopt at M3 (sound occlusion) |
| 5 | rerun | telemetry and trace viewer (plots, 3D replay of truck state) | 2-4 | Adopt now (dev tool only) |
| 6 | FidelityFX SDK (Vulkan backend) via own bindgen | temporal upscaler and AA, vs writing one | 3-5 | Adopt at M3 or later |
| 7 | rkyv 0.8 | save snapshots, mod state, sim snapshots (zero-copy) | 1-3 | Adopt at M4 |
| 8 | assert_no_alloc + dhat + mimalloc | enforce and find heap use inside a frame | 1-2 | Adopt now |
| 9 | sdl3 (SDL haptic) | wheel force feedback first pass | 1-3 | Adopt at M2 FFB work (trial) |
| 10 | cosmic-text (or parley + swash) | text shaping, fallback fonts, non-Latin menus | 2-3 | Adopt at M4 menus |
| 11 | yakui + yakui-vulkan | in-game HUD and menu layout (ash backend) | 2-4 | Evaluate at M4 (2-day spike) |
| 12 | sebh/UnrealEngineSkyAtmosphere, ebruneton atmosphere | sky, aerial perspective model to port | 2-3 | Reference, port at M3 |
| 13 | zeux/niagara, nvpro vk_lod_clusters, vk-graph | GPU culling and cluster LOD patterns; barrier inference | 2-4 | Reference only |
| 14 | Jolt, VDrift, Rigs of Rods, Project Chrono | tire, suspension, anti-roll, articulated trailer numbers | 2-4 | Reference only (no Rust crate does this) |
| 15 | insta, proptest, criterion | snapshot tests of cooked output, parser fuzz, benches | 1-2 | Adopt now |
| 16 | fdsm (MSDF) | scalable text for signs and far HUD | 1 | Adopt if text scaling is needed |
| 17 | obvhs | fast BVH build and ray queries for audio, AI sight, picking | 1-2 | Evaluate when parry BVH is the limit |
| 18 | hot-lib-reloader, subsecond, notify | code and asset hot reload | 1-2 | Notify now; code reload skip |
| 19 | redb | economy ledger, profile store | 1 | Reference; adopt only if saves outgrow flat files |
| 20 | splines, lyon, geo, FastNoiseLite | road ribbons, lane paint polygons, US data projection, detail noise | 0.5-2 | Adopt as needed, each small |

## Notes by area

### Vehicle dynamics, tires, physics

Finding: there is no usable Rust tire or vehicle-dynamics crate. GitHub and crates.io searches for
Pacejka, tire model, vehicle dynamics and truck simulator in Rust return zero-to-one-star hobby repos
(`tire` 0.1.3 with 3.5k downloads, `oxiphysics-python`, a few single-author Pacejka demos). We write the
tire and drivetrain ourselves from the published formulas and read open C++ for numbers.
- rapier3d (Apache-2.0, pushed 2026-11-01, 2.4M downloads): already ours for collision. It ships a
  ray-cast vehicle controller (arcade-grade: spring and friction per wheel). Fine as a baseline for the
  wheel contact solve, not a truck model. Keep single-threaded for determinism (current choice is right).
- avian3d 0.8 (Apache/MIT): Bevy-bound. Skip.
- Jolt Physics (MIT, 12.8k stars, pushed 2026-12-05): its `WheeledVehicleController` (engine, gearbox,
  differentials, anti-roll bars, tire friction curves) is the cleanest small reference for drivetrain
  structure. Rust bindings (`joltc-sys`/`rolt`, 0.3.1, May 2024, Jolt 5.0.0, repo `jolt-rust` pushed
  2026-11) are stale and would add a second physics world. Skip as a dependency, read as reference.
- VDrift (GPL-3.0, pushed 2026-12-06) and Rigs of Rods (GPL-3.0, pushed 2026-12-06): VDrift has a
  Pacejka-style combined-slip tire, a full drivetrain and suspension in readable C++; Rigs of Rods is the
  one open truck sim with articulated trailers, fifth wheels and soft-body frames. Both fit our GPL, so
  numbers and structure may be ported with attribution. Stunt Rally (VDrift derivative) last pushed
  2024-08. Speed Dreams and TORCS were not checked (no repo reached).
- Broadphase and trimesh: parry3d's BVH is already in use. `obvhs` (MIT/Apache, 0.4.0, pushed
  2026-10-05, 199k recent downloads) builds and traverses fast BVHs (PLOC, ray and box queries); useful
  for audio occlusion rays and AI sight lines if parry's tree shows up in a profile. `bvh` (MIT,
  1.7M downloads) is older and slower; skip.

### Networking and determinism

- iroh 1.6 (MIT/Apache, pushed 2026-12-07, 5.4M downloads): QUIC dialed by public key, with hole punching
  and relay fallback. This is the piece a two-player session needs and we would otherwise build: NAT
  traversal and encrypted reliable plus datagram channels. It is async (tokio, already in the lock); run
  it on its own thread and hand the sim fixed-size packets through an rtrb ring so nothing in the frame
  waits on it. quinn 0.11 (MIT/Apache, 477M downloads) is the layer below if we want raw control.
- Model: our sim is deterministic with a replay hash, so ship inputs with input delay (lockstep) or
  server-authoritative snapshots with interpolation. Trucks are slow and heavy, so input delay hides well.
- ggrs 0.13 (MIT/Apache, pushed 2026-11-30): rollback (GGPO style). It needs a save and load of full sim
  state every frame, which for rapier plus trailers plus traffic is the expensive part. Reference for
  desync detection and input queues; probably not adopted.
- renet 2.0 (MIT/Apache) / renet2: simple UDP channels with netcode.io auth, engine-agnostic. Fallback if
  iroh is too heavy. lightyear and aeronet are Bevy-first, skip. laminar: dead since 2021, skip. naia:
  ECS-replication model, little use. matchbox: WebRTC, only for a browser build, skip.
- Determinism checks: keep rapier `enhanced-determinism`, single thread, `libm` math in sim code (glam has
  a `libm` feature; verify it covers every call we use), no `-march=native` in shipped binaries (the lint
  already bans it in configs), and compare replay hashes across two machines in CI.
- Serialization on the wire: `bitcode` (MIT/Apache, pushed 2026-06) packs snapshots tight and fast;
  `postcard` 2.0 rc is the stable-format choice for small control messages.

### UI, text, editor

- egui 0.38 (MIT/Apache, pushed 2026-12-07, 35M downloads) is the editor and tooling answer. Add-ons
  checked: egui_plot (telemetry graphs), egui_dock 0.23 (docking panels), transform-gizmo-egui 0.11
  (move and rotate gizmos for the editor). Backend: `egui-ash-renderer` 0.13 (MIT, pushed 2026-10, uses
  gpu-allocator 0.28 and ash 0.38, the same as us). It targets egui 0.36 while egui is at 0.38, so expect
  to pin or carry a small patch. `egui-winit-ash-integration` and `egui-ash` are stale (2023-24), skip.
  Fit: egui tessellates into per-frame Vecs; run it on a UI job outside the frame arena and upload one
  vertex buffer per frame. Keep it off the hot path and out of the benchmark route by default.
- yakui 0.3 with `yakui-vulkan` (MIT/Apache, repo pushed 2026-12-06, crate releases Oct 2024): a game-UI
  library with an ash renderer. Better for styled in-game menus and HUD than egui, smaller community.
  Check which ash version its Vulkan crate pins before a spike.
- Text: our HUD uses fontdue. cosmic-text 0.19 (MIT/Apache, pop-os) does shaping, bidi, line breaking and
  font fallback; parley 0.14 (Linebender, pushed 2026-12-07) plus swash is the newer stack. Either gives
  correct ETS2 languages (Cyrillic, Greek, CJK fallback). Allocates during layout: shape on text change,
  cache glyphs in an atlas, never per frame.
- MSDF: `fdsm` 0.8 (MIT, pure Rust, GitLab) generates MSDF atlases for text readable at any scale
  (street signs, far HUD). `msdfgen` 0.2 is stale.

### Save, serialization, mods, hot reload

- rkyv 0.8 (MIT, 196M downloads): zero-copy archives with an arena-based serializer, so saves and sim
  snapshots can be written to a preallocated buffer. bincode is archived (repo read-only, 2025-08, no
  licence field returned by the GitHub API): skip. serde stays for config (toml, json already in use).
- wasmtime 52 (Apache-2.0 with LLVM exception, pushed 2026-12-07): fastest and most complete runtime;
  fuel metering and epoch interruption bound a mod's cost per tick, the component model gives a typed
  mod API. Cost: large build (Cranelift), tens of MB. wasmi 2.0 (MIT/Apache, pushed 2026-12-04, 8M
  recent downloads) is a small interpreter with deterministic execution, which matters if a mod runs
  inside the sim step and must agree across two players. Recommendation: wasmi for sim-side mods,
  wasmtime for tools and heavy mods, behind one trait. wasmer 7 (MIT) and extism (BSD-3, wraps wasmtime
  and adds a plugin ABI) are alternatives; extism saves ABI work but hides the runtime knobs we want.
- mlua 0.12 (MIT, Luau and LuaJIT, pushed 2026-11-22): script mods for non-programmers. Luau is
  sandboxed by design. rhai 1.27 (MIT/Apache, pure Rust, 5M recent downloads) is simpler to embed and
  slower. rune 0.14 skip. Pick one scripting language after the wasm ABI exists.
- Hot reload: `notify` 9 (CC0) for asset and shader file watching when the editor lands.  `hot-lib-reloader` 0.8 (needs a dylib split) and `subsecond` 0.8 alpha (Dioxus) are reference only.

### Rendering helpers on ash

- ash 0.38 (April 2024) is the latest release on crates.io; the repo is active (pushed 2026-12-04) but
  every helper below pins 0.38, so an ash bump has to move gpu-allocator and egui-ash-renderer with it.
- Render graph: `vk-graph` 0.15 (attackgoat, Apache-2.0/MIT, pushed 2026-12-05) and its predecessor
  screen-13 do automatic barriers, pass merging and aliasing on ash, but own device and resource
  management and would fight our bindless, hand-rolled renderer. Read its barrier-inference code; do not
  adopt. `vir` (MIT, nightly, zero stars) skip. kajiya (Embark, archived 2025-07): best ash GI and
  ReSTIR reference, not a dependency.
- Culling and meshlets: `meshopt` 0.7 is already used. GPU culling patterns: zeux/niagara (MIT, pushed
  2026-12-05; two-phase Hi-Z, mesh shaders, cluster culling, written for Vulkan from scratch) and
  nvpro-samples/vk_lod_clusters (Apache-2.0, pushed 2026-12-04) are the cleanest references. Both are
  already in `internal-surveys.md`; niagara is the first one to read.
- Shaders: we compile GLSL with `glslc` from `build.rs`, which works. `shaderc` crate is archived
  (2025-09) and `naga` is wgpu-centric: skip both. `slang-rs` (FloatyMonkey, Apache-2.0, pushed
  2026-05) with Slang (pushed 2026-12-07) gives modules, generics and reflection; worth a spike only if
  the shader count outgrows GLSL includes. `rspirv-reflect` (Embark/Traverse, stale 2025-01) can derive
  descriptor layouts, not needed with bindless. rust-gpu is archived; skip.
- Upscalers: `fsr` crate (Embark, FSR2, stale 2024-04) skip. FidelityFX SDK (MIT, pushed 2026-10) has
  the Vulkan backend; plan an own `bindgen` wrapper and run it as a compute job after TAA inputs
  (motion vectors, depth) exist. DLSS: NVIDIA's DLSS repo has its own licence; `dlss_wgpu` 6.0 (Apache,
  bevyengine org, pushed 2026-12-06) shows the NGX-on-Vulkan init sequence; check whether its sys layer
  is separable from wgpu before reusing it. Both are late work (after parity, per `AGENTS.md`).
- Sky and clouds: no Rust implementation worth taking. Hillaire's reference (sebh, MIT, HLSL, stable
  since 2022) and Bruneton's precomputed scattering (BSD-3, pushed 2025-10) are the sources to port; our
  `sky.rs` and `daylight.rs` exist already. Volumetric clouds: WickedEngine (in survey) and the
  Horizon-style Bevy plugin are the readable references; no Vulkan Rust one found.

### Audio

- audionimbus 0.18 (MIT/Apache, pushed 2026-11-19, 22k downloads, Steam Audio Apache-2.0): occlusion,
  transmission, reflections and HRTF from scene geometry. It matches the "sound with occlusion" goal and
  would take weeks to approximate with our own rays. Needs the Steam Audio native library shipped with
  the game. Run the simulator on its own thread and feed results to the mixer through an rtrb ring; the
  mixer thread then stays allocation-free. `steam-audio` 0.4 (non-standard licence, stale) skip.
- Our own `wts-audio` already has the mixer, FSB5 decode and FMOD event playback. kira 0.12
  (MIT/Apache, pushed 2026-10): reference for clocks, tweens and effect sends, not a replacement.
  rodio 0.23 (high-level, allocates) skip. oddio (dead since 2023) skip. fundsp 0.23 (MIT/Apache):
  reference for filters and reverb DSP. `fsbex` 0.3 (stale 2023) is redundant with `fsb5.rs`.
  symphonia 0.6 is MPL-2.0, only needed for formats we do not yet read.

### Terrain, roads, procedural

- No Rust road-meshing or heightfield-LOD crate matches our needs; the road work (`codex-road-engine-*`)
  stays ours. Helpers: `splines` 5.0 (BSD-3) for spline evaluation, `lyon` 1.0 (MIT/Apache, pushed
  2026-12-02) for tessellating lane-paint and decal polygons, `spade` already in (constrained Delaunay),
  `geo` 0.34 (georust, pushed 2026-11-30) for projections and polygon operations on the real-US-data
  goal, `FastNoiseLite` (MIT, Rust port) or `noise` 0.9 (stale 2024-03) for detail noise.

### Input and force feedback

- Wheels: `sdl3` 0.23 (MIT, pushed 2026-11-28, 163k recent downloads) wraps SDL3's haptic API, which uses
  DirectInput on Windows and supports constant force, spring and damper effects on many wheels. Reports
  on the SDL forum say some Fanatec devices expose only part of the range, so treat it as a first pass and
  measure on the owner's hardware (`docs/input.md` says only a simulated device has been tested).
  `sdl2` 0.39 is the older equivalent. `hidapi` 2.6 for vendor-specific protocols as a fallback.

### Profiling, testing, allocation

- `assert_no_alloc` 1.1.2 (BSD-1, stale since 2021 but tiny): a global-allocator wrapper that aborts or
  logs when code inside a marked region allocates. This enforces "no heap allocation inside a frame"
  directly, in debug and test builds. `dhat` 0.3 (heap profiler by call site) finds where allocations
  come from. Try `mimalloc` 0.1.52 (MIT, 88M downloads) as the global allocator on the benchmark route,
  a half-day experiment; Windows' default allocator is a known slow path for many small blocks.
- `insta` 1.49 (Apache-2.0): snapshot tests for cooked output, parser results and telemetry traces.
  `proptest` 1.12: fuzz the parsers and the replay hash. `criterion` 0.8 (Apache/MIT) or `divan` 0.1
  (stale since 2025-04) for microbenches next to `wts-bench`; `hyperfine` is already on PATH.
- rerun 0.45 (MIT/Apache, pushed 2026-12-07): logs time series, 3D transforms, images and events from
  our fixed-tick telemetry, and replays them in a separate viewer process. Replaces a bespoke telemetry
  viewer and fits the data-bus goal. Keep the SDK in a dev tool crate fed by a bus subscriber thread,
  because its dependency tree is large.

## Gaps worth stating

- No Rust crate exists for tire models, articulated trailers, road meshing, heightfield LOD, virtual
  texturing or Hillaire sky on ash. Those stay our work; the references above shorten them.
- Not checked: Speed Dreams, TORCS, Godot Jolt integration, oxiphysics internals, proj and gdal for the
  US data goal, steam-audio build size, whether yakui-vulkan and egui-ash-renderer build against our
  exact ash and gpu-allocator versions.
