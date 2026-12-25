# Our own web surveys, 2026-12-05

Three passes by research agents. V = license or fact checked on the source page that day.
S = memory or a secondary source. Nothing here was run on our engine; see `README.md` for what
has been tested.

## Pass 1: libraries and projects to borrow from

| Item | License | Use |
|---|---|---|
| rapier3d / parry3d | Apache-2.0 | Rigid bodies and collision; in use in `wts-drive` |
| winit, gilrs | MIT / Apache-2.0 | Window and gamepad input |
| Project Chrono | BSD-3 | Tire models (TMeasy, Pacejka, Fiala), tractor model: reference for tuning |
| Jolt Physics | MIT | Vehicle layer, anti-roll bar: reference |
| truckermudgeon/maps | GPL-3.0 | Map data reading reference |
| ConverterPIX | LGPL-3.0 | Model format reference |
| ts-map | MIT | Map format reference |
| SCS Telemetry SDK | MIT | Channel names for `wts-bus` |
| SCS Blender Tools | GPL-2.0-or-later | Material effect graphs; public source by owner decision, see `AGENTS.md` |
| Rigs of Rods | GPL-3.0 | Vehicle sim reference |
| engine-sim | MIT | Engine sound reference |
| kira, cpal | MIT / Apache-2.0 | Audio |
| egui, yakui, quinn, renet | MIT / Apache-2.0 | UI and networking |
| meshoptimizer, Tracy | MIT, BSD-3 | Mesh processing, profiling |

Local-only or reference-only: TruckLib and sk-zk Extractor (GPL-2.0 with no "or later"), the
map-docs wiki (no license, facts only), the FMOD runtime (proprietary).
Gaps: FMOD bank event data, air brakes, open multiplayer, a Rust vehicle crate.

## Pass 2: rendering and world sources

| # | Item | License | What we would port |
|---|---|---|---|
| 1 | WickedEngine | MIT (V) | Volumetric clouds, aerial perspective, wet map, impostors, light culling, SSR, DDGI, terrain virtual texture |
| 2 | Godot `renderer_rd/shaders` | MIT (V) | Clustered lights, decals; volumetric fog and SDFGI (S) |
| 3 | FidelityFX SDK v1.1.4 tag | MIT (V) | FSR 1 to 3 upscaler, CAS, SSSR, CACAO, denoiser, SPD. Pin to this tag. |
| 4 | XeGTAO | MIT (V) | Ambient occlusion with bent normals |
| 5 | meshoptimizer cluster LOD, nvpro `vk_lod_clusters` | MIT / Apache-2.0 (V) | Cluster hierarchy, runtime LOD selection, geometry streaming |
| 6 | Frogfood | MIT (V) | Virtual shadow maps, meshlets without mesh shaders, visibility buffer |
| 7 | Granite | MIT (V) | Meshlet and multi-draw-indirect shaders, motion vectors |
| 8 | SMAA | MIT (V) | Anti-aliasing for the lowest setting |
| 9 | Khronos PBR Neutral | Apache-2.0 (V) | Tonemapper |
| 10 | GDeflate reference | Apache-2.0 (V) | CPU codec and compute decompressor |
| 11 | bc7enc_rdo, `intel_tex_2` | MIT / Apache-2.0 (V) | BC7 and BC5 encoding in the cooker |
| 12 | Terrain3D, CDLOD | MIT (V) | Clipmap terrain, detiling, instancer |
| 13 | Bevy | MIT + Apache (V) | Meshlet pipeline, TAA, SMAA: reference only (wgpu) |
| 14 | Hashed alpha (Wyman and McGuire 2017) | Paper | Stable alpha for foliage: reimplement |

Upscalers: the FSR SDK 2.x top license is binary-only (V), so port from the MIT v1.1.4 tag and
never bundle its DLLs. DLSS (V) and XeSS (V) are proprietary and cannot ship with a GPLv3
binary; the only route is a plugin the user installs, after a legal opinion.

Rust crates (V): `meshopt` 0.7.0, `ktx2` 0.5.0, `ctt` 0.6.1, `block_compression` 0.11.0,
`gpu-allocator` 0.28, `obvhs` 0.4.0, `offset-allocator` 0.2.0, `solar-positioning` 0.8.0.

Rejected: RTXGI-DDGI and NRD (proprietary), kajiya (archived), Meteoros (stale), Hipparcos
(non-commercial terms), sobotka/AgX (no license file).
Gaps: cheap truck mirrors, rain and wet-road shading, power-line anti-aliasing, a standalone
octahedral impostor baker.

Under the parity rule most of the lighting items above wait; see `AGENTS.md`.

## Pass 3: newest techniques, 2023 to December 2026

| # | Item | What it gives us | License or status |
|---|---|---|---|
| 1 | meshoptimizer 1.1 to 1.3 | Per-meshlet codec (published 7 to 10 GB/s CPU decode), `clodBuildHierarchy`, foliage-aware simplification | MIT (V) |
| 2 | Nanite Assemblies (UE 5.7) | Plants as instanced parts in one cluster hierarchy; Epic reports one tree 3.5 GB to 29 MB | Idea only |
| 3 | Ghost of Yotei data layout | Cook so each tile needs a few reads and each asset one read | Idea only |
| 4 | Fast Geometry Streaming (UE 5.6 to 5.8) | Lean streamable form for static geometry | Idea only; read from abstracts |
| 5 | DirectStorage 1.4 Zstd and Game Asset Conditioning Library | Lossless BCn byte shuffle before Zstd, up to about 10% over Zstd alone | MIT (V). DirectStorage itself is D3D12-only. |
| 6 | `VK_EXT_descriptor_heap` (2026) | Successor to descriptor buffers for bindless | Needs new drivers; `ash` support unchecked |
| 7 | Vulkan Roadmap 2026 host image copies | Texture upload without a staging buffer | S |
| 8 | Nanite Voxels (UE 5.7) | Far foliage as voxel bricks | Changes the picture; only beyond stock range |
| 9 | `VK_EXT_memory_decompression` | GPU decompression without our own shader | Driver support unverified |
| 10 | Basis Universal 2.5 XUBC7 | Lossless supercompressed BC7 | Apache-2.0 (V) |

Rejected: NVIDIA NTC and Intel TSNC (lossy, and NVIDIA's license does not fit GPLv3), Vulkan
work graphs (AMD-only, provisional), Gaussian-splat LOD (cannot match stock shading).
Not found: published work on route-based or learned prefetch, Flight Simulator 2024 streaming
detail. Vulkan has no sampler feedback, so texture streaming is driven from distance and route
position.
Not searched: Unity 6, Decima, Snowdrop, Northlight, Frostbite, RE Engine, StarEngine.
