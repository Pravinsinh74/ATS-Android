# Open Truck Sim: technology plan

Written 2026-12-05. Read `docs/goal.md` first; this file picks the technique, crate and milestone
for each area it lists. Every area has one recommendation, one fallback and one measurement that
proves (or kills) the choice. Crate versions and licenses were read from crates.io and GitHub on
2026-12-05, not from memory. Where a claim comes from a vendor or a talk and I did not measure it,
the text says so.

Target hardware for every measurement below: the owner's dev PC (32 logical cores, the reference
GPU is whatever `vulkaninfo` reports on it) plus one older "floor" GPU (Vulkan 1.3, no mesh shader,
no ray query) so the fallbacks stay honest. Add the real names to `docs/bench.md` when M0 lands.

## 0. Baseline stack (decided once, used by every area)

| Need | Choice | Version, license | Notes |
|---|---|---|---|
| Vulkan bindings | `ash` | 0.38.0+1.3.281, MIT OR Apache-2.0 ([crates.io](https://crates.io/crates/ash)) | Last release is April 2024, so it lacks bindings for newer extensions such as `VK_EXT_descriptor_heap` (Vulkan 1.4.340, Jan 2026, [Phoronix](https://phoronix.com/news/vulkan-1.4.340-descriptor-heap)). Plan: vendor-patch ash (generate from current `vk.xml` with `ash`'s own generator) rather than wait. Vulkan-Headers is at `vulkan-sdk-1.4.363.0` ([tags](https://github.com/KhronosGroup/Vulkan-Headers/tags)). |
| Window and input | `winit` 0.30.13 stable (Apache-2.0); 0.31 is still beta (0.31.0-beta.4). `gilrs` 0.11.2 (Apache-2.0/MIT) for pads. Wheels/FFB need raw HID: `windows` crate DirectInput/HID on Windows, `hidapi` on Linux. | | `ash-window` 0.13.0 for surfaces. |
| GPU memory | `gpu-allocator` 0.28.0 (MIT OR Apache-2.0) | | Pure Rust, supports ash, explicit sub-allocation, handles sparse poorly. Fallback: `vk-mem` 0.5.0 (VMA binding, MIT/Apache-2.0). |
| Shaders | Slang (compiler `v2026.23.1`, Apache-2.0 WITH LLVM-exception, [github](https://github.com/shader-slang/slang)) driven by `shader-slang` 0.1.0 (MIT OR Apache-2.0). | | Slang has mesh/task shaders, bindless, ray query, modules and autodiff-free generics; it compiles to SPIR-V. Fallback: HLSL via `glslang` 0.9.1 / `shaderc` 0.10.1 (Apache-2.0). `naga` 31.0.1 is wgpu's compiler and lacks mesh shaders for our needs: do not use it. Reflection: `rspirv` 0.13.0 (Apache-2.0). |
| Math | `glam` 0.34.3 (MIT OR Apache-2.0) with `f64` types for world code | | `bytemuck` 1.25.2 for GPU structs. |
| ECS | `hecs` 0.11.2 (MIT OR Apache-2.0) | | Small archetype ECS, no scheduler to fight. Fallback: `bevy_ecs` 0.20.1 (MIT OR Apache-2.0), which brings a scheduler we would have to bridge to our job system. |
| Profiling | `tracy-client` 0.19.1 + `tracing-tracy` 0.12.0 (MIT/Apache-2.0); Tracy server `v0.15.0` (BSD-3-Clause) | | `profiling` 1.0.18 is a thin front end if we want to swap. GPU zones through `tracy-client` GPU context API with Vulkan timestamp queries. |
| Serialization of cooked assets | Own flat format read through `memmap2` 0.9.12; `bytemuck`/`zerocopy` casts, no parse step. `rkyv` 0.8.18 (MIT) only for small config blobs. | | `bincode` 3.0.0 and `postcard` 1.2.0 are fine for editor/save data, not for mmap'd GPU data. |
| Compression | `zstd` 0.14.5 (BSD-3-Clause); `lz4_flex` 0.14.2 (MIT) as the fast tier. | | See 2.3. |
| Hash | `xxhash-rust` 0.8.21 (BSL-1.0) for content hashes in the cook cache. | | |

Rule for the hot path: no crate sits between our code and `ash` for draw/dispatch/barrier calls
(goal.md rule 2). Crates above are for memory, shaders, math and tools.

## 1. GPU-driven rendering in Vulkan

### 1.1 Frame architecture

Recommended: **visibility buffer** for opaque geometry, **clustered forward** for transparents,
GPU culling in compute, one indirect dispatch chain per pass.

- Visibility buffer ([Burns and Hunt, JCGT 2013](http://jcgt.org/published/0002/02/04/)): the raster
  pass writes only a 32-bit instance/cluster id plus triangle id (R32G32_UINT). A compute pass
  then fetches vertices, rebuilds barycentrics and evaluates materials bindlessly. Nanite
  uses the same split ([Karis, SIGGRAPH 2021](https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf)).
- Why not classic deferred: SCS content is dense small props, many materials and foliage. A fat
  G-buffer burns bandwidth at 4K and overdraw on foliage is expensive; a vis-buffer pays shading
  once per pixel, and material count does not multiply draw calls.
- Why not clustered forward for opaques: shading is done per overdrawn fragment (no early-out for
  small triangles) unless a depth pre-pass is added, which doubles geometry work.
- Alpha-tested foliage and cut-out signs: a second raster pass into the same vis-buffer with the
  alpha test in the fragment shader (this is the one place that cannot use a pure mesh-only
  pipeline cheaply). Keep these draws in their own bucket so they cannot slow the opaque path.
- Transparents (glass, particles, volumetrics composite): forward with a froxel/cluster light list
  (see 3.7), sorted per object, order-independent for glass only if a measurement shows banding.

Fallback: clustered forward+ with a depth pre-pass. It is simpler, allows MSAA, and is the safe
plan if the vis-buffer material resolve turns out slow on the floor GPU.

Proof: at 4K on the reference GPU, GPU time of (raster + resolve) vs a deferred prototype on the
same M0 scene, using Tracy GPU zones and `VK_KHR_calibrated_timestamps`. Pick vis-buffer if it is
not slower on the floor GPU and uses less bandwidth (Nsight/RGP counters).

Milestone: M0 builds the simple path (single frustum-cull compute, one indirect draw per bucket,
vis-buffer resolve with unlit/simple lit). M1 adds Hi-Z. M3 adds clustered lights, full material
resolve, transparents.

### 1.2 Meshlets and mesh shaders with a compute fallback

Recommended:
- Cook every mesh into meshlets of 64 vertices / 124 triangles with `meshopt_buildMeshlets`
  (`meshopt` 0.7.0, MIT OR Apache-2.0, released 2026-10-17; upstream C lib at
  [zeux/meshoptimizer](https://github.com/zeux/meshoptimizer), MIT). Store per-meshlet bounding
  sphere and normal cone (meshopt computes them) and a compressed vertex stream (meshopt
  vertex/index codecs, then zstd on top).
- Cook a discrete LOD chain per model with `meshopt_simplify` (attribute-aware, with border locked
  for sector seams). SCS models are small authored props, so per-model LODs are enough; a
  Nanite-style cluster DAG is a stretch goal only for terrain and big buildings (M5).
- Path A (default when `VK_EXT_mesh_shader` is present): task shader culls meshlets (frustum,
  cone, Hi-Z) and amplifies; mesh shader outputs triangles. Zeux's measurements show mesh
  shaders win on NVIDIA and AMD only with tuned meshlet sizes and when the cull is in the task
  shader ([zeux, "Mesh shaders in Vulkan / niagara"](https://github.com/zeux/niagara), MIT; AMD guidance
  at [GPUOpen mesh shaders](https://gpuopen.com/learn/mesh_shaders/mesh_shaders-index/)).
- Path B (floor GPUs, or if mesh shaders lose on a vendor): compute cull of meshlets writes
  a compacted index buffer plus one `vkCmdDrawIndexedIndirectCount` per bucket, vertices pulled
  from the same meshlet vertex stream. Same cooked data, same culling code in Slang.
  A runtime switch picks A or B per GPU vendor from a measured table, not from the extension bit alone.

Fallback: Path B only. Path B is the one that must always work; build it first (M0).

Proof: a synthetic scene of 1M instances (8M triangles visible after cull) on each path, frame GPU
ms and triangles/s; require B within 1.3x of A on any GPU where we ship B as the default.

Milestone: B at M0, A at M1, tuning per vendor at M3.

### 1.3 Two-pass Hi-Z occlusion culling

Recommended: the standard two-pass scheme ([Haar and Aaltonen, SIGGRAPH 2015](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf);
walkthrough with code in [vkguide GPU-driven rendering](https://vkguide.dev/docs/gpudriven/compute_culling/);
Nanite uses the same idea at cluster level, see Karis above):

1. Pass 1: cull against last frame's Hi-Z (reprojected with last frame's matrices), draw what
   passed, remember what was culled by occlusion only.
2. Build a new Hi-Z from pass-1 depth (single-pass downsample compute, max-reduce sampler with
   `VK_EXT_sampler_filter_minmax`, or reverse-Z min).
3. Pass 2: re-test only the objects that failed occlusion in pass 1 against the new Hi-Z, draw the
   newly visible ones.

Instance level first, meshlet level inside the task shader/compute stage. Because the world is
huge and camera-relative, the Hi-Z reprojection uses the previous camera offset in f64 converted to f32 once per frame.

Fallback: one pass using last-frame Hi-Z with a conservative bias (visible popping of newly
disoccluded objects for one frame; acceptable only as a debug option), or frustum-only.

Proof: on the M1 gate-route fly-through, count triangles and draws submitted with and without the
Hi-Z; require at least 2x fewer triangles in town scenes, and an automated "no missing object"
test: render the same frame with culling off and compare images (must be pixel-identical in the
vis-buffer, ignoring the pass-2 one-frame case by running a static camera).

Milestone: M1.

### 1.4 Bindless

Recommended today: **descriptor indexing** (Vulkan 1.2 core: `descriptorBindingPartiallyBound`,
`runtimeDescriptorArray`, update-after-bind) with one global set holding sampled-image arrays
(textures) and storage buffers, indexed by a `u32` in the material record. Buffers beyond that use
buffer device address (`bufferDeviceAddress`, core 1.2) so shaders follow raw 64-bit pointers.
This works on every GPU in scope and is already what Path B above needs.

Recommended migration: `VK_EXT_descriptor_heap`, ratified and in Vulkan 1.4.340 (Jan 2026), intended
as a full replacement of descriptor sets and of `VK_EXT_descriptor_buffer` ([Vulkan docs](https://docs.vulkan.org/features/latest/features/proposals/VK_EXT_descriptor_heap.html),
[NVIDIA blog](https://developer.nvidia.com/blog/streamlining-resource-binding-with-end-to-end-support-for-vulkan-descriptor-heaps/));
NVIDIA ships it from driver 610; a KHR version is targeted for end of 2026. Do not build on
`VK_EXT_descriptor_buffer`: it is the extension being replaced. Design the engine's `Bindless`
module with a handle type (`TextureId(u32)`, `BufferId(u32)`) so the backend can switch between
descriptor-indexing sets and descriptor heaps without touching call sites.

Fallback: descriptor indexing only (it is the floor).

Proof: CPU time to bind and submit a 100k-draw frame (CPU should be flat and under 0.2 ms because it
issues a handful of indirect calls), and 16k+ texture handles resident without validation errors.

Milestone: M0 (descriptor indexing), switch to heaps at M3 or when ash bindings exist, whichever is later.

### 1.5 Shadows: virtual shadow maps vs cascades

Recommended: **cascaded shadow maps with cached far cascades** (4 cascades, GPU-culled per
cascade with the same meshlet path, depth-only; far cascades updated incrementally as a
clipmap-style cache so only newly exposed texels re-render), plus screen-space contact shadows
for fine detail. A truck sim has one dominant light (sun/moon), a long view range and a camera
that moves forward in a line, which makes cached clipmap cascades cheap.

Virtual shadow maps (Unreal-style: 16k x 16k virtual page-tiled map, only pages seen by pixels are
rendered and cached, [UE5 docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-shadow-maps-in-unreal-engine))
give uniform quality but need page tables, per-page culling and a sparse allocator; cost and
risk are high. Put them at M5 as a "high" option, only if the cascade cache shows visible blur
at the transition distances.

Local lights (headlights, street lights): shadow-less by default; headlights get one spot
shadow map each for the player truck (and the nearest N AI trucks); street lights use an
atlas of low-res cube/tile maps only within about 60 m (see 3.7).

Fallback: plain 3 to 4 cascade CSM, stable texel snapping, PCF/PCSS.

Proof: GPU ms for shadow passes at noon and at low sun; a shimmer test (fixed camera, rotating
sun, frame-to-frame difference must be below a set threshold); a defect test of shadow
terminator on the cab at M2 against the real ATS screenshot.

Milestone: M0 single cascade; M1 4 cascades; M3 cache, headlight spots; M5 evaluate VSM.

### 1.6 TAA, upscalers, and licensing

Recommended: **own TAA** (Karis-style history clamp with variance clipping, reactive mask for
glass/foliage, motion vectors from the vis-buffer resolve) at M1. It is the baseline all upscalers
share and the only piece with no license risk. Own spatial upscale (TAAU, 0.67 render scale, sharpen)
ships in the same pass. Then integrate vendor upscalers as **optional plugins loaded at run time
by `libloading` 0.9.1 (ISC)**, never linked into the open-source repo:

| Upscaler | What it is | License facts (read 2026-12-05) |
|---|---|---|
| AMD FSR SDK 2.4 "Redstone" | FSR upscaling 4.1.2 (ML), frame generation 4.0.2, Vulkan support new in 2.4 ([repo](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK), [GamingOnLinux](https://www.gamingonlinux.com/2026/10/amd-fsr-sdk-2-4-is-out-with-fsr-upscaling-4-1-2-for-older-hardware-and-vulkan-support/)). The ML path targets Radeon RX 6000/7000/9000 and some APUs; the older analytic FSR 3.x upscaler is the vendor-neutral one. | The repo says its **samples** are MIT. The SDK `docs/license.md` grants redistribution **in binary form only**, with no reverse engineering and the copyright notice reproduced. So: we may ship the AMD binaries, we may not put the SDK source into an MIT repo and call it ours. |
| NVIDIA DLSS (SDK v310.9.1) | Super Resolution, ray reconstruction, frame generation | NVIDIA RTX SDKs LICENSE ([text](https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt)). Distribution of the DLL is allowed as part of an app with "material additional functionality" (2a), but clause 4e forbids using the SDK "in any manner that would cause it to become subject to an open source software license" (disclosure of source, derivative works, free redistribution). 4b forbids redistributing the SDK as a stand-alone product. Needs the "DLSS" attribution and an NVIDIA developer registration. |
| Intel XeSS SDK | Super Resolution, frame gen | Intel Simplified Software License (Oct 2022): binary only, redistribution allowed with notices, no reverse engineering ([LICENSE.txt](https://github.com/intel/xess/blob/main/LICENSE.txt)). |

How to ship an open project without breaking 4e: keep the DLSS/XeSS/FSR binaries **out of the repo
and out of release archives**; the engine detects them in a user-supplied folder (or downloads
from NVIDIA/Intel/AMD at first run after the user accepts the vendor license) and `libloading`
opens them. The wrapper code we write (a thin trait `Upscaler`) is MIT/Apache and contains no SDK code.
`dlss_wgpu` 6.0.1 (MIT OR Apache-2.0, for wgpu) and its README do exactly this: the crate
"cannot redistribute the SDK" and expects the user to clone it ([repo](https://github.com/bevyengine/dlss_wgpu)).
That is a pattern, not legal clearance; see blockers at the end. Streamline (NVIDIA's DLSS
integration layer) has its own license file and routes DLSS through a proxy DLL; use it only if
DLSS frame generation is wanted, and read its license before.

Frame generation is not planned before M5: it adds latency, and a driving sim's input latency is
the first thing a wheel player feels.

Fallback: own TAA + TAAU only (no vendor binary at all).

Proof: image quality at 67% scale against 100% native TAA using SSIM/FLIP ([NVIDIA FLIP](https://github.com/NVlabs/flip), BSD-3) on the scripted route, plus frame time cost of the upscaler in Tracy; shipping bar: upscaled+sharpened is within the FLIP score of the native 100% image on a flat table of 20 reference frames, and the TAA alone has no ghosting on the truck mirrors (manual defect list like `roadwright/docs/defects.md`).

Milestone: own TAA M1; FSR 3.x analytic upscaler (if we want a vendor-neutral higher-quality option) and
the plugin interface M3; DLSS/XeSS/FSR-ML plugins M3-M5 after the legal check.

## 2. Huge-world streaming

### 2.1 64-bit positions, camera-relative rendering

Recommended:
- World positions are `f64` (glam `DVec3`) in a world frame; at Earth scale `f64` has about 1 nm
  resolution at 6.4e6 m (53-bit mantissa), so a connected globe works without i64 fixed point.
  The ECS stores `WorldPos(DVec3)` for anything that moves; static content is stored as
  sector id (`i32,i32` per SCS sector grid, plus a world-origin transform per map) and `f32`
  sector-local transforms in the cooked file.
- Per frame: the camera's `f64` position is subtracted from each sector's `f64` origin, the
  difference is cast to `f32` once per sector, and that offset goes into a per-sector uniform.
  Instances keep only sector-local `f32` matrices. Nothing bigger than ~5 km ever enters a shader,
  so there is no vertex jitter, ever.
- Variable scale and the merged ATS+ETS2 world: each map is registered with an `f64` affine
  (origin, scale, rotation) into the common frame. A globe frame is ECEF (`f64`) with local tangent
  planes (ENU) per sector; flat maps are a degenerate case. Keep one function `to_render_space`
  and test it, since everything else relies on it.
- Physics and AI run in a local f64 frame rebased when the player moves more than 5 km, so
  Rapier/our solver stay in f32 or in `rapier3d-f64`.

Fallback: i64 fixed-point millimeters for static data (exact and bit-reproducible across CPUs,
useful for replays) with `f64` only for dynamics. Costs a conversion per object but nothing else.

Proof: render a reference frame at the origin and again with the entire scene and camera translated by
1e7 m; images must be bit-identical (or differ by less than 1 LSB in a fixed set of pixels). Unit test for the
rebase function across the globe edge (±180° longitude).

Milestone: M0 builds `WorldPos`, sector rebasing and the identity test; M1 proves it on the full map; M5 adds map affines and the globe frame.

### 2.2 Async I/O

Recommended:
- Windows: **IoRing** (Windows 11 build 22000+; `BuildIoRingReadFile` family in
  [`ioringapi.h`](https://learn.microsoft.com/windows/win32/api/ioringapi/nf-ioringapi-buildioringreadfile))
  through the `windows` crate 0.101.0 (MIT OR Apache-2.0, `Win32_Storage_FileSystem` IoRing
  bindings). Submit batches of registered-buffer reads, one ring per I/O thread. IoRing is
  Microsoft's answer to io_uring, but it is newer and thinner (file reads and registered
  files/buffers only; no equivalent of provided buffer groups, see the [comparison](https://veltzer.github.io/2026/03/29/linux-io_uring-vs-windows-io-a-technical-comparison), an opinion piece without benchmarks).
- Linux: **io_uring** through `io-uring` 0.7.17 (MIT OR Apache-2.0).
- One `AsyncRead` trait over both, with a plain `ReadFile` + IOCP thread pool as the guaranteed
  fallback (Windows 10 and old kernels) and `memmap2` 0.9.12 for the cooked metadata that is
  always resident.
- Important finding: ATS itself ships `dstorage.dll` and `dstoragecore.dll` next to `amtrucks.exe`
  (seen in `bin/win_x64` of the local install). DirectStorage is the same idea and is
  D3D12-oriented, so it does not help a Vulkan engine's GPU path. We still read the
  installed SCS archives (`.scs`) with `rw-hashfs`; those reads are bulk and sequential at cook time.

Fallback: IOCP overlapped reads with a thread per drive.

Proof: `fio`-style microbench in-tree: 4 KB and 256 KB random reads, queue depth 1/8/32, MB/s and
CPU% for IoRing vs overlapped vs `std::fs` on the dev NVMe. Do not ship IoRing as the default
unless it beats overlapped reads in CPU use at equal throughput; I found no published
benchmark that says it does ([search](https://learn.microsoft.com/en-us/windows/win32/api/ioringapi/)).

Milestone: M0 a plain async layer (threads + `ReadFile`); M1 IoRing/io_uring backends and the benchmark.

### 2.3 GPU decompression

Decided from measurements (2026-12-05, `docs/bench-cook.md`): **no GPU decompression.** Cooked
blobs are wrapped in `zstd` level 3 and decoded on job threads. Block-compressed textures get
a lossless block-field shuffle first (the lossless step of Microsoft's Game Asset Conditioning
Library, our own code), which takes the ATS cache from 11.24 to 10.39 GiB for no cook time.
`wts-cook all --small` is the opt-in smaller setting (zstd 9; meshes through a meshoptimizer
index filter + zstd 19) at about three times the cold cook time. Loaders should fetch blobs
with `store::read_plan`: grouped reads took the first gate-route sector from 0.6 to 0.4 s.

Why zstd on the CPU is enough:
- Decode runs at about 1 GiB/s of ready bytes per thread and 10 to 19 GiB/s across the job
  threads. Everything the first gate-route sector names (7,336 blobs, 1.87 GiB ready) reads and
  decodes in 0.6 to 0.7 s, of which decode is at most 0.13 s.
- 42,004 of the 42,040 ATS textures arrive block-compressed and pass through untouched. zstd
  only wraps them (ratio 1.4 to 1.8), so the codec has little left to win.
- LZ4 decodes 4 to 6 times faster per thread and stores 22% more texture bytes (ratio 1.315
  against 1.608). Decode is not the limit, so the bytes matter more.
- GDeflate on the CPU stores slightly more than zstd 9 (1.591 against 1.602 at its best level)
  and decodes 4 to 5 times slower (about 0.2 to 0.3 GiB/s per thread). The `gdeflate` crate's
  compressor also crashed on one 1.4 MiB blob.

What GPU GDeflate would need from the renderer, if a later measurement asks for it:
- A compute pipeline built from the HLSL decompressor in Microsoft's GDeflate sample
  ([microsoft/DirectStorage](https://github.com/microsoft/DirectStorage), MIT), compiled for
  Vulkan through Slang. `VK_NV_memory_decompression` is NVIDIA only and can be no more than an
  add-on.
- Cooked streams framed in GDeflate's 64 KiB tiles, with the tile table uploaded next to them.
- Two staging buffers per batch: one for the compressed tiles, one for the decoded bytes,
  followed by a GPU copy into the texture mips or the vertex and index buffers.
- A CPU fallback for meshes, because physics and the sector builder read mesh bytes on the CPU.

Revisit only if Tracy shows decode above 10% of streaming job time on the gate route, or a
stall traced to it. Rate-distortion re-encoding of textures is out: it would change pixels of
textures the game ships already compressed.

Milestone: done at M1 (zstd 3 + texture shuffle, grouped reads); nothing planned after.


### 2.4 Texture streaming and virtual textures

Recommended: **mip streaming with a GPU feedback pass**, not sparse virtual textures. The resolve
pass (1.1) already knows each pixel's material and screen-space derivatives, so it writes the
needed mip per texture id with an atomic min into a feedback buffer; the CPU reads it back 2 frames
later and the streamer promotes or demotes mips against a VRAM budget (tail mips always
resident). Each texture is a Vulkan image with all mips allocated lazily by a pool; use
`gpu-allocator` placed resources and a transfer queue on a separate queue family.

Use real **sparse virtual textures** (`sparseResidencyImage2D`, support is uneven and sparse
binding is slow on some drivers) only for the terrain/aerial colour and splat data at M5.

Fallback: CPU-side priority from object distance and bounding size (no readback).

Proof: VRAM never exceeds the budget on the route; zero full-resolution texture swaps visible in
the gate route and city-center set's frame captures (compare mip level used with required mip from feedback
buffer: "wrong mip pixels < 0.5%" metric computed on the GPU).

Milestone: M0 loads full textures; M1 mip streaming; M5 sparse terrain.

### 2.5 HLOD and impostors

Recommended, all produced by the cooker:
- Per-sector **merged HLOD proxy**: static buildings and props of a sector simplified (meshopt
  simplify with sloppy mode for the far levels) into one mesh with an atlas of baked albedo/normal. Drawn
  from beyond ~600 m; swapped in a dithered cross-fade over the transition.
- **Octahedral impostors** for trees and signs far away ([Brucks, octahedral impostors](https://shaderbits.com/blog/octahedral-impostors)), 12x12 views, parallax
  corrected, normals baked for lighting.
- Terrain: heightfield clipmap/quadtree with morphing; far ring is a lower-res mesh with the
  cooked aerial colour.
- Distance budgets are tunable per "graphics option" (goal.md).
- Fog and aerial perspective (3.1) hide the remaining pop.

Fallback: plain per-object LOD with fade; no merged proxies.

Proof: the gate route and city-center set at "ultra draw distance" holds the 33 ms cap; the same draw distance in
ATS has lower fps (we need ATS's numbers from `rw-runner`/`rw-bridge` first, record in `docs/bench.md`);
count of draws and triangles per frame logged.

Milestone: per-model LOD cooking at M0, HLOD and impostors at M1.

## 3. Sky, weather and lighting

### 3.1 Atmosphere

Recommended: **Hillaire 2020** ([EGSR 2020 paper](https://sebh.github.io/publications/egsr2020.pdf),
[reference code, MIT](https://github.com/sebh/UnrealEngineSkyAtmosphere)):
transmittance LUT, multiple-scattering LUT, sky-view LUT and the aerial-perspective froxel volume,
all from compute passes (a few 0.1 ms total). Parameters (planet radius, Rayleigh/Mie/ozone) are
data so the globe and fictional planets work. Add the sun disc and a moon with phase; sun and moon
positions from the compact analytic ephemeris in Meeus's *Astronomical Algorithms* (own
implementation, public formulas). Aerial perspective from the froxel volume replaces fixed fog.

Fallback: Preetham/Hosek-Wilkie analytic sky + exponential height fog.

Proof: compare against the paper's reference images numerically (the reference code gives images at
set sun angles), and an energy check that the sun-lit white diffuse plane stays in a stated range through dawn
to dusk. Frame cost at 4K under 0.5 ms.

Milestone: M3 (a rough analytic sky at M1 for visibility testing).

### 3.2 Clouds

Recommended: ray-marched volumetric clouds, quarter-resolution with temporal reprojection and
a blue-noise march offset, density from a weather map plus Perlin-Worley shape and detail noise
(Schneider, *Real-time volumetric cloudscapes of Horizon: Zero Dawn* 2015 and the later
[Nubis 2023 talk](https://advances.realtimerendering.com/s2023/) from the same site), with a
cheap 2D high layer for cirrus. Light uses a beer-powder phase with multi-scatter approximation and
the transmittance LUT from 3.1. Cloud shadows on the ground and cloud-driven ambient light are
fed from a low-res top-down transmittance map.

Fallback: layered 2D scrolling cloud textures with fake lighting from the sun direction.

Proof: GPU ms in Tracy at 4K under 1.0 ms; temporal stability test (fixed camera, still weather, frame difference under a set threshold);
visual comparison with ATS's sky at set weather presets (screenshots).

Milestone: M3.

### 3.3 Stars

Recommended: point-sprite stars from the Yale Bright Star Catalogue (about 9,100 stars, public domain
data; Hipparcos subset as alternative, both free) with magnitude to luminance mapping and
twinkle off by default, plus a Milky Way cubemap from NASA's Deep Star Maps ([NASA SVS](https://svs.gsfc.nasa.gov/4851), public domain). Stars sit in the sky-view pass and
fade by atmospheric transmittance so they appear naturally after twilight. Globe correctness:
the star sphere is rotated by sidereal time and latitude, which matches the globe goal.

Fallback: a baked star cubemap.

Proof: Orion and the Big Dipper are where the real sky puts them at a given lat/long/date
(check three known date/location pairs against a planetarium reference).

Milestone: M3.

### 3.4 Rain and wet roads

Recommended: wet-surface model per [Lagarde, "Water drop 3a: physically based wet surfaces"](https://seblagarde.wordpress.com/2013/04/14/water-drop-3a-physically-based-wet-surfaces/):
darken albedo, lower roughness, raise specular where a wetness mask is high, plus puddle fill from a height/noise mask and
animated ripple normals during rain. Wetness is a per-material parameter in the resolve pass, driven by a global rain state and a
slow "dry-out" timer. Rain streaks: GPU-simulated particles in camera space. Windshield: screen-space drops with wiper
mask in the cab only, reflecting the real wiper path. Sound and tire grip (5.1) read the same wetness value.

Fallback: only roughness and darkening change, no puddles.

Proof: side-by-side with ATS rain screenshots at the same spot (M3 criterion); grip trace check that
a wet road lowers peak friction by the design ratio in the physics test.

Milestone: M3.

### 3.5 Water

Recommended: for lakes and rivers a flat or slightly sloped surface with two or three scrolling
normal maps, depth-based absorption and foam from the scene depth, reflections from the reflection
stack in 3.6, refraction from the opaque color copy. For sea use a small FFT ocean (Tessendorf) only if a coast ever needs it (M5).

Fallback: normal-map plane with probe reflections.

Proof: frame cost under 0.5 ms for a full-screen water view; no shoreline seam or sorting error
at 20 comparison camera spots.

Milestone: M3.

### 3.6 Reflections and GI

Recommended ladder, selected by capability and a user option:
1. **Base (all GPUs):** sky-light spherical harmonics projected from the atmosphere each few frames, a
   handful of box/parallax-corrected reflection probes captured at cook or load time for tunnels
   and building interiors, hierarchical **SSR** for roads and water, and **GTAO** ([Jimenez et al. 2016](https://www.activision.com/cdn/research/Practical_Real_Time_Strategies_for_Accurate_Indirect_Occlusion_NEW%20VERSION_COLOR.pdf))
   for ambient occlusion. This is where M3 lands.
2. **Ray query (RT GPUs):** `VK_KHR_ray_query` inline in compute shaders for reflections on wet roads, water and the truck body,
   and for contact shadows. BLAS per cooked meshlet group, TLAS holding only the ~800 m of instances near the camera,
   rebuilt each frame from the GPU-culled instance list. Far field falls back to ladder step 1.
3. **GI option:** a DDGI-style probe volume following the camera ([Majercik et al., JCGT 2019](https://jcgt.org/published/0008/02/01/)) or screen-space radiance
   cascades. A GI technique earns its place only if the side-by-side test at night with street lights shows a visible gain.

Denoising: write our own spatial-temporal filter for the reflection signal. NVIDIA's NRD, RTXGI and
RTXDI are all licensed under the same NVIDIA RTX SDKs LICENSE as DLSS (checked in each repo),
including clause 4e, so we cannot put them into an open-source tree; AMD's FSR Ray Regeneration is DX12 only (SDK 2.4 readme).

Fallback: ladder step 1 only.

Proof: RT reflections vs a path-traced reference (offline, same scene) with FLIP; the GPU cost limit is 2 ms at 4K at the high setting.

Milestone: M3 step 1; M5 steps 2 and 3.

### 3.7 Many lights

Recommended: **clustered (froxel) light culling** in compute (3D grid, 16x9x24 or similar, light list
per cluster, exponential depth slicing) for point/spot lights, evaluated in the resolve pass and
the transparent pass. Street lights are cooked as light records attached to the sector (positions known at cook time, ~100k in the full map); the GPU
culls them with the same instance cull and only those within ~150 m and in view enter the cluster
build. Headlights are spots with a cookie texture (the real beam pattern) and a shadow map for the
player's truck. IES-style intensity from real data (lumens, color temperature) with a global exposure that adapts (eye adaptation, histogram-based).

Fallback: tiled (2D) light culling.

Proof: 5,000 visible lights in a night town scene at under 1.0 ms of light cost at 4K; zero popping when lights enter range
(fade by distance verified by frame differencing).

Milestone: M3.

## 4. Vegetation

Recommended:
- **Trees:** cooked from SCS models and from our own procedural generator (L-system/space-colonisation
  skeleton, with leaf cards), but all trees at runtime are static meshes with 3 to 4 LODs and an
  octahedral impostor at the end (2.5). Leaves are alpha-tested cards (the foliage bucket in 1.1) with a two-sided normal
  trick. No runtime procedural growth.
- **Wind:** vertex animation in the mesh shader (trunk sway, branch flutter) from a per-vertex bend weight baked in the cooker; a single
  global wind vector and gust field texture sampled in world space.
- **Grass:** GPU-generated blades from a terrain density map, in two scales: near (under 25 m) real blade strips
  as small mesh instances created in a compute pass (about 7 vertices per blade, Ghost of Tsushima style: GDC 2021 talk by Eric Wohllaib, title "Procedural Grass in Ghost of Tsushima", search the GDC Vault) and far as terrain-texture detail
  with normal blending. Density, color and height follow the same density mask SCS terrain uses, extracted at cook time.
  Blades cull in the same compute cull pass and draw with one indirect call.
- Alpha-to-coverage plus TAA reduces foliage shimmer; mip bias for alpha mask keeps coverage.

Fallback: billboard cross-quads with no per-blade geometry.

Proof: 200k blades near and 10k trees on screen under 3 ms at 4K; the visual defect list (floating
trunks, popping trees at LOD swap) checked on the gate route and city-center set with frame differencing at LOD boundaries.

Milestone: M0 SCS-style vegetation as static instanced meshes; M1 impostors; M3 wind and grass compute.

## 5. Vehicle physics

### 5.1 Layout and step rate

Recommended: **fixed-step simulation** ([Fiedler, "Fix Your Timestep"](https://gafferongames.com/post/fix_your_timestep/)) at 120 Hz
for the vehicle sim (chassis, suspension, tires, powertrain), with the world rigid-body and AI at 60 Hz and
render interpolating the last two states. Tire slip and the powertrain are stiff at low speed, so the vehicle gets
substeps (up to 4 per physics tick) where needed. The simulation is deterministic: no `HashMap` iteration order in
the sim path, fixed job decomposition, `f32` ops only through our own math for the solver so results do not depend on thread count.

### 5.2 Tires

Recommended: **Pacejka Magic Formula** (MF 5.2 style: longitudinal, lateral and aligning torque with
load and camber dependence, combined slip with friction ellipse or the Pacejka weighting functions) for the trucks, as in Pacejka, *Tire and
Vehicle Dynamics*. Low-speed behavior (below ~2 m/s) swaps to a **brush-model** blend so the tire holds the truck still without the MF
singularity at zero slip velocity. Tire parameters come from our own fits per tire class (steer/drive/trailer, wet/dry factor from 3.4).
Alternative if parameter fitting drags: a TMeasy-like tire or the brush model only.

Fallback: brush model alone (few parameters, exact at low speed, less accurate in the transient).

Proof (M2): same route driven in ATS (rw-bridge telemetry) and in ours; compare speed, braking distance, and yaw-rate
traces. Acceptance, set before tuning: braking distance within 5%, steady-state cornering lateral acceleration within 5%.
Also analytic checks: tire force curves match the published MF coefficients (unit tests).

### 5.3 Suspension and driveline

Recommended: per-axle spring/damper with progressive bump stops, anti-roll bars, air-suspension model for the tractor and trailers
(pressure, leveling valve), and a raycast/shape-cast wheel contact over the terrain heightfield and road mesh. Engine torque curve,
clutch, 10 to 18 speed transmission, differentials and braking (air brakes with lag) are our own small modules
with parameters read from the `.sii` data (that is "data, not SCS code").

### 5.4 Articulated trailers and the solver

Recommended: a **reduced multi-body model**: tractor body, trailer body, connected through a kingpin/fifth-wheel
joint (ball joint with pitch limits and a roll limit) solved with sequential impulses (projected Gauss-Seidel with warm starting)
alongside the wheel contacts, 8 to 16 iterations per substep. Multi-trailer (doubles, triples) uses the same joint. Landing gear and
tipping come from the same solver with extra contacts.

Crate options, honestly:

| Crate | Version, license | Fit |
|---|---|---|
| `rapier3d` | 0.36.1, Apache-2.0 ([crates.io](https://crates.io/crates/rapier3d)); `rapier3d-f64` 0.36.1 | Solid general rigid-body engine with joints, multibody joints, heightfields; good for the world (cargo, debris, crash). Its vehicle controller is a raycast model and does not provide the tire and air-brake detail we need. Parallel solver is islands based. |
| `avian3d` | 0.8.0, MIT OR Apache-2.0 | Bevy-tied (ECS integration); not a fit for our own ECS. |
| `parry3d` | 0.31.1, Apache-2.0 | Collision queries only (ray, shape cast, heightfield). Useful standalone. |
| `nalgebra` | 0.35.0, Apache-2.0 | Dependency of rapier/parry; keep out of our own code (we use `glam`). |

Decision: **use `parry3d` for collision queries and `rapier3d` for the non-vehicle world; write our own vehicle layer
(tires, suspension, powertrain, kingpin constraint) as a separate crate.** The vehicle is the product's core and must
be deterministic, replayable and tunable; the stock vehicle controllers in general engines do not model articulated trailers well.
Fallback: use Rapier's ball joint for the kingpin and its multibody joints, with our tire forces applied as external forces (fastest to get
M2 running; tuning stability of heavy-mass-ratio joints is the risk, so the proof test below).

Proof: stability test at the extreme: 36 t trailer, 8 t tractor, 180° jackknife reversing, 10-minute run with no energy gain and no NaN;
determinism test: same input log produces bit-identical state hash across 1, 8 and 32 threads.

Milestone: M2.

### 5.5 PhysX: match SCS's feel with the engine ATS embeds, or our own model

New fact from the coordinator (local RE, not repeated here in detail): `amtrucks.exe` statically links PhysX 3.4 (145 embedded PhysX source paths), alongside FMOD Studio, DirectStorage and an OpenXR loader. PhysX 3.4 and later are open source under BSD-3 ([NVIDIA-Omniverse/PhysX](https://github.com/NVIDIA-Omniverse/PhysX), license BSD-3-Clause, pushed 2026-12-01, latest tag `ovphysx-0.8.1`; the older [NVIDIAGameWorks/PhysX](https://github.com/NVIDIAGameWorks/PhysX) repo was last pushed 2023-09). Whether ATS uses the PhysX vehicle SDK itself (as opposed to the core rigid-body engine with its own vehicle code) is being checked separately; the decision below depends on that answer, so it is stated both ways.

What exists in Rust, read from crates.io and GitHub on 2026-12-05:

| Item | Version, license | Status |
|---|---|---|
| `physx` | 0.19.0, MIT OR Apache-2.0, last release 2023-10-11 | Safe-ish wrapper by Embark Studios. Repo [EmbarkStudios/physx-rs](https://github.com/EmbarkStudios/physx-rs) is **archived** (last push 2024-02-12). |
| `physx-sys` | 0.11.5, (MIT OR Apache-2.0) AND BSD-3-Clause, 2023-10-11 | C bindings plus a bundled C++ build. Targets **PhysX 4.1.1**, not 3.4 and not 5.x (the README example sets `physx::version(4, 1, 1)`). |
| PhysX C++ SDK | BSD-3-Clause | Current upstream is 5.x. Needs a C++ toolchain and CMake to build. |

Consequences, plainly:
- There is no maintained Rust binding. Using PhysX means either owning a fork of `physx-sys` (rebinding to a chosen PhysX version) or writing our own thin C shim. Both need a C++ compiler in the build, which conflicts with the "Rust only" rule in `AGENTS.md` (the rule is about our tools; a vendored BSD-3 C++ dependency is a decision the owner must make explicitly).
- PhysX 3.4 is not PhysX 4.1 or 5.x. The solver changed (TGS arrived in 4.0), default contact handling and sleeping thresholds changed, and the vehicle SDK changed between 3.4 and 4.x. The binding we can get today is 4.1.1, so it does not reproduce a 3.4 feel exactly. Reproducing 3.4 exactly means building the 3.4 branch from source and writing our own bindings to it.
- Determinism: PhysX is deterministic only on the same binary, same platform, same insertion order, with threading constraints (single-threaded or fixed task decomposition); that makes replay hashes across CPUs fragile. Our own model can be bit-reproducible by construction (5.1).
- Parallel scaling: PhysX uses its own CPU dispatcher; we can feed it our job system through a custom `PxCpuDispatcher`, but its internal task granularity is not ours to tune.
- Clean room: linking the public BSD-3 PhysX is clean. What is not allowed is copying SCS's tuned numbers (tire curves, spring rates, engine tables) read out of the executable. SCS's trucks' physical numbers come from the `.sii` files we are allowed to read at run time; any engine-level constants SCS hard-coded would have to come through the spec-writer pass in `AGENTS.md`.

Cost comparison:

| | PhysX (bound, version to be chosen) | Our own model (5.1-5.4) |
|---|---|---|
| Time to a driving truck (M2) | Short for chassis + wheels if the vehicle SDK is used: weeks | Longer: tires, suspension, solver, trailer joint: a few months |
| Feel match with ATS | Closer for rigid-body contact and joint behavior (same engine family); closer still for vehicle behavior only if ATS uses the PhysX vehicle code AND we bind the same generation. Not exact for 3.4 vs 4.1/5 | Must be tuned to ATS; we get no free match but there is no mystery either, and we can measure against rw-bridge telemetry |
| Determinism/replay | Weak across machines and thread counts | Designed in |
| Perf on 32 cores | Own scheduler, limited control; heavy per-actor overhead | Flat SoA arrays on our job system; but we write the broadphase for traffic ourselves or use Rapier |
| Build and maintenance | C++ toolchain, fork of an archived binding, upstream moves to 5.x | Pure Rust, we own all bugs |
| Moddability and editor | Opaque C++ state | Plain data we can inspect and snapshot |
| Licensing | BSD-3, easy | None |

Recommendation: keep **our own vehicle model as the default** (5.2-5.4). Use PhysX only as an **offline reference oracle**: a small test harness (outside the shipping engine) that runs the same truck and trailer scenarios in PhysX 4.1.1 via `physx-sys` 0.11.5 to compare force and stability results with ours, plus the ATS telemetry traces from rw-bridge that the M2 criterion already uses. If the separate pass shows ATS uses the PhysX vehicle SDK for the wheels, then the M2 telemetry comparison is a direct feel target and the oracle harness becomes more valuable, because the SDK's published tire and suspension equations (public source, BSD-3) can be read legitimately and our model can use the same equation forms. Fallback if the own-model path misses the 5% acceptance after two tuning passes at M2: bind PhysX (fork `physx-sys`, pin one version), accept the C++ build and weaker determinism, and keep our tire/powertrain code as a plugin over PhysX rigid bodies.

Proof: a fixed scenario set (straight-line braking from 60 mph, 45 mph step steer, 90 degree turn at low speed with a loaded trailer, jackknife) run in ATS (telemetry), PhysX 4.1.1 oracle and ours, compared as speed, yaw rate and trailer articulation angle traces. Decision rule: if ours is within 5% on every trace, PhysX never enters the shipping build. If PhysX 4.1.1 is closer to ATS than ours by more than 5% on two or more traces after tuning, the PhysX fallback is triggered.

Milestone: oracle harness at M2 start (days, not weeks); own model decision gate at M2 mid; PhysX shipping path only if the gate fails.

## 6. AI traffic

Recommended: the AI runs on the **lane graph** (cooked from the nav data: lanes as polylines/splines with
speed limit, priority and conflict zones at junctions). Longitudinal control with the **Intelligent Driver Model**
([Treiber, Hennecke, Helbing 2000](https://arxiv.org/abs/cond-mat/0002177)); lane changes with **MOBIL** ([Kesting, Treiber, Helbing 2007](https://www.traffic-simulation.de/info/info_MOBIL.html)); junction logic
with reservation per conflict zone (first-come, first-served with priority) and traffic-light states from the map.
Vehicles are SoA arrays (position along lane `f32`, speed, accel, lane id, route cursor). Each tick, per lane,
vehicles are kept sorted by `s`; leader lookup is O(1) from the sorted neighbor index, so the update is a flat parallel map over lanes
or fixed-size chunks of vehicles on the job system. Simulation tiers:
1. Within ~300 m of the player: full 60 Hz with lane change and the 3D collision body.
2. Out to ~3 km: 5 Hz IDM only (no physics body, snapped to lane).
3. Beyond: statistical density per lane, re-materialised when the player approaches (no persistent cars).
Cost target: 10,000 active tier-2 cars and 500 tier-1 at under 1 ms CPU of 32 cores.
Spawn and despawn density follow SCS-like per-region traffic data from `def` files (read at cook time).

Fallback: simple follow-the-leader with no lane change.

Proof: M3 criterion: traffic runs an hour with no stuck or crashed cars; automated detection of "vehicle speed below 0.5 m/s for over 60 s outside a stop/queue",
collision count = 0, and a sweep scaling test from 1,000 to 20,000 cars with a flat µs/car metric.

Milestone: M3 (tier 1 and 2); M4 trailers/AI trucks tuning; M5 merged-map navigation.

Crate help: `petgraph` 0.8.3 (MIT OR Apache-2.0) for route search (A* over the lane graph, cached results),
`rstar` 0.14.0 (MIT OR Apache-2.0) as the spatial index for cooking, `slotmap` 1.1.1 (Zlib) for ids.

## 7. Audio

Facts on the local ATS install (`F:\Steam\steamapps\common\American Truck Simulator\bin\win_x64`): `fmod.dll` and `fmodstudio.dll`
are present, so ATS's audio is FMOD Studio. Sound events, parameters and mix are in FMOD Studio banks, which
are a proprietary format.

Options:

| Option | Pros | Cons |
|---|---|---|
| A. Own audio engine on `cpal` 0.18.2 (Apache-2.0) with `kira` 0.12.6 (MIT OR Apache-2.0) or our own mixer | Full control, deterministic, occlusion in our own geometry, no EULA | Cannot play SCS's authored events (they are inside banks); we would rebuild the sound design |
| B. Load the player's own installed FMOD via `libloading` and play SCS banks | Exact SCS sound, with our world driving parameters, positions and occlusion filters | FMOD is proprietary: redistribution of the DLL is not ours to grant, and the API version must match what the installed banks were built with. Rust bindings: `libfmod` 2.222.6 (MIT, [crates.io](https://crates.io/crates/libfmod)) tracks FMOD 2.2.x |
| C. Parse banks ourselves | No FMOD runtime | Reverse-engineering a proprietary format; high legal and effort risk |

Recommended: **B for stock content in M3, with the engine's own mixer (A) as the layer for everything else** (UI, new content, mods), and
audio behind one `AudioBackend` trait so the choice can change. B is only started after the clean-room review: the DLL is loaded from the
player's install at run time, never shipped, and we write only against FMOD's public API documentation, not SCS's use of it. If the owner decides that loading the
installed FMOD is not allowed, the fallback is A with the game's raw sample data extracted
(the samples inside the banks can be read only if the bank format is public; otherwise sourced from our own recordings: see Asks in the report).

Engine sound: for **our own** trucks (and the fallback) use **granular synthesis over a looped RPM-sliced recording** (load-dependent crossfade of samples
at several RPM points plus per-cylinder firing pulses, pitch shifted by RPM) rather than a physical modeling synthesis; the physical (pulse-train + exhaust waveguide) approach
sounds good only after months of tuning. `fundsp` 0.23.0 (MIT OR Apache-2.0) is useful for DSP building blocks (filters, reverb); `rubato` 5.1.0 (MIT OR Apache-2.0) for resampling;
decoders `symphonia` 0.6.1 (**MPL-2.0**, file-level copyleft; fine as a dependency) and `hound` 3.5.1 (Apache-2.0) for WAV.

Occlusion and propagation: raycasts against the physics collision world (parry3d) from listener to source, N rays per source,
low-pass and gain from a material table, plus a reverb zone chosen by a cheap "open / street / tunnel / cab interior" classifier from the same
rays. For higher-end: `audionimbus` 0.18.0 (MIT OR Apache-2.0), a Rust binding for Steam Audio (Apache-2.0 core), gives geometry occlusion and
HRTF; the `steam_audio` crate 0.4.0 is under a non-standard license, so avoid it.
Cabin sound: windshield/door/window state controls low-pass amount.

Proof: A/B listening test is not enough; measure audio thread: callback time under 20% of the buffer period at 256-sample buffer and 256 voices with zero underruns in a 1-hour soak,
and occlusion unit tests (source behind a wall attenuates ≥ the table's value). Parity with ATS: record both outputs for a scripted drive and compare spectrograms qualitatively and
loudness (LUFS) numerically.

Milestone: M3 (basic engine+tires+wind with kira/cpal; FMOD backend decision at M3 start); M4 UI/cargo sounds; M5 Steam Audio option.

## 8. Job system

Recommended: a **custom work-stealing job system with a per-frame task graph**, built on `crossbeam-deque` 0.8.8 (MIT OR Apache-2.0)
and plain OS threads pinned one per core, not on `rayon` and not on stackful fibers.

Why:
- Naughty Dog's fiber design ([GDC 2015, "Parallelizing the Naughty Dog Engine Using Fibers"](https://gdcvault.com/play/1022186/Parallelizing-the-Naughty-Dog-Engine)) lets a job wait without blocking its thread by switching stacks.
  Rust has no stable fiber support; stackful context switching needs `unsafe` assembly (the `corosensei` crate or similar) and breaks
  `Send` and thread-local assumptions, and Tracy's tracing across fiber switches is fragile. The same effect is available with *continuation-style* jobs: a job that depends on others is
  scheduled by a counter reaching zero rather than by blocking. We use that.
- `rayon` 1.12.0 (MIT OR Apache-2.0) is great for data-parallel loops (`par_iter`) but its blocking `join`/`scope` model wastes a
  core if a job waits on I/O or the GPU, and it has a global pool with no priority or frame-deadline classes.
  Use it inside tools (cooker) where simplicity wins.
- Design: one deque per worker, global injector queue, 3 priority classes (frame-critical, streaming, background),
  jobs are `FnOnce` boxes allocated from a per-frame arena (no `malloc` per job), dependency counters, `par_for(range, chunk, f)`
  helper, and "main thread only schedules". A pinned I/O thread set is separate. Workers park with `parking_lot`-style futex when idle; a
  wake policy avoids thundering herds.

Frame pipelining: three stages in flight, each with its own arena and its own command pool:
frame N+2 simulation (physics/AI/streaming decisions) -> frame N+1 render prep (culling inputs, upload) -> frame N GPU. Use Vulkan timeline semaphores and
2 to 3 frames in flight; simulation state is double buffered and the renderer reads an immutable snapshot. Async compute queue for culling, Hi-Z, clouds and
decompression where they overlap with raster.

Tracy: `tracy-client` 0.19.1 spans on every job (name from a `&'static str`), plots for queue depth, GPU zones per pass, and
`tracing-tracy` 0.12.0 for log-style events. Tracy server v0.15.0. A "profile on" build feature keeps it compiled out of release if the owner wants (goal.md says it is built in from day one, so the default is on with `on-demand` enabled
so there is no cost without a connected client).

Fallback: `rayon` with a custom thread pool for frame jobs and a separate I/O pool (works, but higher scheduling latency, less control).

Proof: scaling test: M0 cull + animation + streaming workload at 1, 4, 8, 16, 32 threads; require ≥ 0.7 parallel efficiency to 16 threads; idle-time plot in Tracy < 10% per worker in the benchmark route; job overhead below 200 ns median measured by a microbenchmark (`hyperfine` is on PATH but a Rust `criterion` bench is better for ns-scale).

Milestone: M0 (basic deque pool, arenas, Tracy); M1 priorities and pipelining; M2 deterministic physics tasks; M3 AI + audio.

## 9. Tooling

Recommended:
- **MCP server in Rust** with `rmcp` 3.12.1 (Apache-2.0, the official Rust MCP SDK; [crates.io](https://crates.io/crates/rmcp)) over stdio and a local HTTP
  socket. Tools are thin wrappers over the same command bus as the CLI: `screenshot` (returns a cropped/scaled PNG), `camera_set`, `teleport`,
  `time_of_day`, `weather`, `run_benchmark`, `get_frame_stats`, `spawn`, `inspect_entity`, `capture_gpu_frame`.
  Every tool call and its result is appended to a log so a session can be replayed.
- **CLI:** `clap` 4.6.10 (MIT OR Apache-2.0) with subcommands `cook`, `run`, `bench`, `replay`, `capture`, `diff`.
- **Headless deterministic mode:** run the full sim without a window (fixed timestep, seeded RNG, no wall clock in sim code),
  with an optional offscreen Vulkan device for screenshots (`VK_EXT_headless_surface` or just no swapchain). Same binary, same code path,
  flagged `--headless`.
- **Replay:** record the input stream and the RNG seed per fixed tick plus a state hash every N ticks (the determinism check in 5.4); replay
  re-runs the sim and fails at the first hash mismatch. This is also the regression test for physics and AI changes.
- **Perf gate (goal.md rule 7):** `wts bench route.json` flies a scripted route headless, writes per-system ms to a JSON file,
  and a checked-in baseline compares against it; a >5% regression fails. `cargo-nextest` and `just` are already on PATH.
- **GPU debugging:** RenderDoc in-app API (`renderdoc` 0.12.1, MIT OR Apache-2.0) for `capture_gpu_frame`; validation layers on in debug builds; `egui` 0.38.0 (MIT OR Apache-2.0) for the debug UI and
  in-game editor panels.

Fallback: a plain JSON-RPC socket for the MCP server if `rmcp` churn is a problem (its major version is already 3).

Proof: a scripted agent session that cooks, loads a spot, takes a screenshot and runs a 60 s benchmark with no human step;
replay of a recorded 5-minute drive reproduces the same state hash on a second machine.

Milestone: M0 CLI, headless mode, Tracy; M1 benchmark gate and MCP basics; M2 replay; M3 full MCP surface; M5 editor.

## 10. Milestone map (condensed)

| Milestone | Lands |
|---|---|
| M0 | ash + gpu-allocator + Slang pipeline, descriptor-indexing bindless, meshlet cook (Path B compute), frustum cull, vis-buffer basic, single-cascade shadow, job system v1 + Tracy, `WorldPos` + rebase, cooker with zstd, plain async I/O, CLI + headless |
| M1 | Hi-Z two-pass, mesh-shader path A, 4 cascades, own TAA/TAAU, mip streaming with feedback, HLOD + impostors, IoRing/io_uring, GDeflate decision, benchmark gate, MCP basics |
| M2 | Vehicle crate (Pacejka+brush, suspension, driveline), kingpin trailer, replay + determinism hashes, cameras, wheel input |
| M3 | Hillaire atmosphere, clouds, stars, wet roads, water, clustered lights, GTAO/SSR/sky SH, grass/wind, traffic tiers, audio (FMOD-via-install decision), upscaler plugin interface |
| M4 | Trailers/jobs gameplay, economy, saves, UI, AI trucks tuning |
| M5 | Merged ATS/ETS2/community maps, globe frame, VSM option, RT reflections + GI option, sparse virtual textures, DLSS/XeSS/FSR-ML plugins (after legal), editor, photo mode |

## 11. Risks to track

1. `ash` is stuck at 0.38 (Apr 2024). Newer extensions (descriptor heap, new Vulkan 1.4 additions) need regenerated bindings. Budget one week at M0 to set up our own `vk.xml` generator pass.
2. `shader-slang` 0.1.0 is young; fall back to invoking `slangc` as a build step and loading SPIR-V if the crate lags the compiler.
3. Mesh-shader gains differ by vendor; keep Path B maintained, not stale.
4. Cooker input diversity: SCS mod content has malformed models and textures; the cooker must log and skip, never crash.
5. Legal: see below.

## 12. Licensing summary (what the owner must settle before going public)

- **DLSS / NRD / RTXGI / RTXDI:** all under the NVIDIA RTX SDKs LICENSE. Clause 4e forbids use that makes the SDK subject to an open source license; 4b forbids
  stand-alone redistribution; 2a requires "material additional functionality". Never vendor or build these sources into the repo. If DLSS is offered, it
  is a user-supplied binary behind a plugin interface, and the owner should get NVIDIA's written confirmation (the NVIDIA developer program contact) before shipping it in any build we publish.
- **FSR SDK 2.4:** binary-only redistribution with notices and no reverse engineering. Not OSI open. Same plugin approach. The ML path only runs on listed AMD GPUs.
- **XeSS:** binary-only, notices required. Same plugin approach.
- **FMOD:** proprietary EULA; free tier has revenue limits and needs a license acknowledgment; we cannot ship the DLLs. Loading the player's installed copy is a legal question, not a
  technical one. Owner decision.
- **SCS content:** goal.md already says we ship no SCS files; this plan assumes cooked caches are built on the player's machine and never uploaded.
- Crates in the plan are MIT/Apache-2.0 or permissive, with these exceptions to log in `docs/vendoring.md`: `symphonia` (MPL-2.0), `xxhash-rust` (BSL-1.0, permissive), `slotmap` (Zlib), `zstd` (BSD-3-Clause), `libloading` (ISC), `cpal` (Apache-2.0 only), `rapier3d`/`parry3d`/`nalgebra` (Apache-2.0 only),
  `steam_audio` and `fmod` crates (non-standard, do not use).
- **PhysX (if the 5.5 fallback triggers):** BSD-3-Clause, no license blocker. The blocker is practical: the only Rust binding (`physx-sys` 0.11.5, PhysX 4.1.1) is archived, and a C++ build conflicts with the Rust-only rule unless the owner allows it.
