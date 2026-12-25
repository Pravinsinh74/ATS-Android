Exploiting a 1D Static World: Original Optimizations and 2022–2026 Research Survey for a Clean-Room ATS/ETS2 Vulkan Engine
Four architectural shifts let your Rust/Vulkan 1.3 engine load faster, run faster, and draw much farther than stock American Truck Simulator and Euro Truck Simulator 2 without altering a single pixel of the stock image: moving visibility, horizon masking, and mip-level ceilings off the per-frame loop onto a 1D road-distance index ⁠s⁠; turning streaming eviction into exact online Belady MIN augmented by a driving-intent junction predictor; fusing your two to five mirrors into a single-scan GPU cull with articulated-trailer inner-hull Hi-Z seeding and paired ⁠VK_KHR_multiview⁠ draws; and replacing both your 723 ms CPU cold-build penalty (840 ms cold minus 117 ms cached p95) and stock's 25–36 s save load with GPU Bezier evaluation, save-point contiguous snapshots using ⁠VK_KHR_pipeline_binary⁠, and whole-map OpenZL/GACL-compressed RAM mirroring on 32–64 GB machines ⁠(U: modeled from user baseline)⁠. [1][2][3]
A general-purpose open-world engine must assume the camera can fly anywhere, turn unpredictably, and inspect any polygon from centimeters away. Your engine runs inside a much tighter domain: a static 1:20-scale continental map traversed along a 1D road graph at ≤80 mph (35.76 m/s) along a known GPS route, driven repeatedly for hundreds of hours by one player on a desktop PC with spare cores, 16–64 GB of RAM, and hours of idle recook time ⁠(U: user baseline)⁠. The highest-leverage 2022–2026 advances you are likely to have missed sit mostly outside game-engine talks—specifically in database compression (Meta OpenZL v0.3.0, FastLanes, and G-ALP), systems caching (SIEVE, S3-FIFO, and Baleen), geospatial archives (PMTiles v3 and OGC 3D Tiles 1.1), CPU prefetching (Triangel and Berti), GPU visibility (SIGGRAPH Asia 2025 Disocclusion Buffer), and recent Vulkan 1.3/1.4 and DirectStorage 1.4 shader releases ⁠(V)⁠. Several directly outperform items on your already-known list, led by Microsoft's December 1, 2026 MIT-licensed GACL 1.2 lossless BC7 Split/EX unshuffle shaders over basic BCn byte shuffling, OpenZL v0.3.0's 144% faster CPU decode over Zstd on structured data, and AMD's May 2026 DGF SuperCompression (DGFS) for dual-target meshlets ⁠(V)⁠. [1][2][3]
Every factual claim below is tagged as of December 5, 2026: ⁠(V)⁠ denotes verification directly on a primary source (official specs, peer-reviewed papers, or upstream repositories); ⁠(S)⁠ denotes a secondary report, press benchmark, or community/forum source; and ⁠(U)⁠ denotes user-supplied baselines, engineering estimates, or modeled arithmetic. All code recommendations are screened for GPLv3 compatibility (MIT, BSD, Apache-2.0, Zlib); anything whose license is proprietary, incompatible, or unverified is marked ideas-only.
1. The 15 Best Original Ideas
Every idea below strictly preserves the stock ATS/ETS2 image at stock settings (no changed lighting, no lossy geometry or texture shortcuts, no half-rate mirrors). Six candidate ideas that would visibly alter the stock picture were excluded from this list and documented in Section 2.
Rank
Original Idea
Constraints Exploited
Primary Metric Moved
Modeled Gain (U)
Build Cost
1
1D Road-Tube Visibility Intervals & I-Post/Delta PVS
C1, C3, C4
Frame time / View distance
Dense GPU step 0.50 ms → 0.22–0.30 ms, or 1.7×–2.5× view distance
6–10 weeks
2
Exact Online Belady MIN Eviction + Mirror-Tail Retention
C1, C2, C6, C8
RAM/VRAM / View distance
Frees 0.8–1.0 GB of 2 GB budget (1.29×–1.41× view radius)
1–2 weeks
3
Road-Clamped Analytic Minimum-Distance Mip Ceiling
C1, C3, C4, C7
VRAM / Sector size / Load
15–30% texture VRAM cut (75–98% stripped on far-only assets)
2–3 weeks
4
Cab & Articulated-Trailer Conservative Inner-Hull Mirror Hi-Z
C6, C1
Mirror GPU frame time
Saves 0.20–0.45 ms/frame (kills 25–45% mirror overdraw)
1–2 weeks
5
Unified 6-View Cull + Nested Mirror Multiview + 20 m Curb Bypass
C6, C1, C4
Mirror GPU frame time
5–6× lower cull bandwidth; 45–65% mirror cull+draw cut (with #4)
2–3 weeks
6
FDIP Junction Branch Predictor + Driving-Intent Early Resolution
C1, C2, C5, C8
Off-route tail load latency
840 ms off-route cold stutter → 0 ms on signaled exits
2–3 weeks
7
1D Road Terrain Horizon Profile H(s, θ) + Far-Vista Shell Split
C1, C3, C7, C8
Ultra-long view distance
10 km radius in ~50 MB vs 1.2–2.1 GB naive (24×–42× memory cut)
3–4 weeks
8
Idle-Time Personal Hot-Corridor LSM Compaction ("Corridor Tape")
C1, C3, C5, C8
Cached sector load p95
117 ms p95 → ~17–22 ms (5×–6× faster) on repeat highways
3–5 weeks
9
Bit-Exact FastLanes/G-ALP Plant Buffers Decoded In-Register on GPU
C4, C3, C7
Plant VRAM / Extended cull
400k plants: 18.3 → 3.8–5.3 MiB; 9-sector cull 0.43 → ~0.08 ms
2–3 weeks
10
Zero-Expansion GPU Spline Pipeline (Async Compute + Vertex Pull)
C4, C3, C8
Cold sector load time
Cold build 840 ms → ~125–150 ms (5.5×–6.5× faster); >60× less fence VRAM
3–4 weeks
11
Save-Point Contiguous Boot-Snapshot + VK_KHR_pipeline_binary
C2, C3, C5, C8
Cold save load time
25–36 s stock save load → 0.25–0.50 s (50×–100× faster)
3–4 weeks
12
Whole-Map Compressed RAM-Mirror (OpenZL + GACL-EX + vmcache)
C3, C8
Cached sector load / Jitter
117 ms p95 → 8–10 ms; zero runtime NVMe reads on 32–64 GB PCs
3–4 weeks
13
Temporal Multi-Rate Conservative Culling Rings + Persistent Indirect
C1, C3, C7
Extended-range GPU cull
65–75% fewer GPU cull invocations at 3× view distance
1–2 weeks
14
Global Road-Reachable Dead-Geometry Stripping + Free-Cam Sidecar
C1, C3, C4
Disk / VRAM / Vertex load
Largest sector 86 MB → 55–65 MB (25–40% static cull cut)
3–4 weeks
15
Sun-Trajectory × 1D Road-Tube Pruned Static Shadow Bitmasks
C1, C3, C4, C8
Shadow-pass GPU time
Cuts static CSM shadow casters 40–65% via 1-instruction test
3–4 weeks

The unifying structural shift behind Ideas #1, #2, #7, #8, #14, and #15 is replacing 2D/3D spatial grid coordinates with a 1D road-graph linear reference ⁠(road_edge_id, s)⁠ as the primary runtime index for static visibility, horizon masking, cache eviction deadlines, and sequential corridor storage.
1. 1D Road-Tube Arc-Length Visibility Intervals & I-Post/Delta Sweep-Line PVS
How it works. Picture every drivable highway and city street as a railway track marked every 25 meters. Offline, the engine wraps each 25 m stretch of road in a conservative 3D "tube" covering every legal lane, shoulder, truck cab height, and head-lean offset, and records every static cluster of trees, rocks, and buildings that can ever be seen from anywhere inside that tube. Rather than duplicating a full visibility list at every marker, the engine stores one full keyframe list ("I-post") every 200 m and tiny "+enter / -exit" change lists every 25 m—like a video codec stores keyframes and motion deltas. While driving, the engine tracks your arc-length position ⁠s⁠ along the current road edge, steps the active visible set incrementally, and feeds only that pre-culled set into your GPU frustum and Hi-Z pass.
Why this world makes it possible. A general open-world game has a 2D or 3D camera domain; covering a 4 km × 4 km sector at 25 m resolution takes 25,600 viewcells per sector (millions continent-wide). Because your camera is bound to a 1D road graph (C1) and the world is static and cooked offline or in idle time (C3), a whole continent's road network collapses to a few hundred thousand 1D intervals—and heavily instanced roadside forests of 400,000 plants/sector (C4) have heavy static occlusion behind hills, highway cuts, sound walls, and dense tree rows.
Novelty and prior art. Known technique in a new setting, with an original encoding/pipeline combination. Searches run: ⁠"potentially visible set" along road OR path OR curve "interval" OR "delta" game engine OR SIGGRAPH⁠ and ⁠"sweep line" OR "enter" "exit" visibility PVS 1D path OR rail game rendering patent⁠. Volumetric delta-PVS storage is classic (Schaufler et al., SIGGRAPH 2000 ⁠(V)⁠; Mattausch PhD, 2010 ⁠(V)⁠), path-based ΔG polygon streaming appeared in architectural walkthroughs ⁠(V)⁠, and modern GPU from-region PVS generation saw major speedups in Trim Regions (SIGGRAPH 2023 ⁠(V)⁠) and Künzel et al.'s Disocclusion Buffer (SIGGRAPH Asia 2025, reported as >6× faster on standard GPU shaders ⁠(V)⁠). However, indexing a continental driving-sim PVS strictly as 1D road-edge I-posts plus 25 m sweep-line enter/exit events—baked progressively in player idle time via the 2025 Disocclusion Buffer and prioritized by the player's route heat map—was not found in prior art. [1][2][3][4][5][6][7][8][9][10][11][12][13]
Estimated gain and arithmetic. Moves GPU frame time and view distance at equal frame time. Assuming an ~8,000 km in-engine road graph ⁠(U)⁠ (representing 160,000 km at 1:20 scale) yields 40,000 I-posts (200 m spacing) and 320,000 25 m delta steps. Clustering 400,000 plants into 256-plant spatial blocks plus ~500 prop/road clusters gives ~2,063 cullable static clusters per dense sector ⁠(U)⁠. At ~1,500 visible cluster IDs (⁠u16⁠ sector-local) per I-post (~3 KB raw, ~1 KB compressed) plus ~60 enter/exit IDs per 25 m delta (~120 B), continent-wide PVS storage totals ~78 MB (0.3–0.7% of your 11–25 GB cooked output) ⁠(U)⁠. Dropping 50–75% of road-occluded clusters before GPU Hi-Z culling reduces the densest medium-step GPU cost from 0.50 ms → ~0.22–0.30 ms, or funds 1.7×–2.5× longer view distance at the same 0.50 ms budget ⁠(U)⁠. Assumption required: Terrain cuts, forests, and city blocks must occlude ≥50% of surrounding 360° clusters from the road tube; on flat open desert plains (e.g., Nevada), culling drops to ~10–25%.
Failure cases and fallbacks. Leaving the road tube in Photo Mode or Free Cam immediately bypasses the PVS table and reverts to full-sector GPU frustum + Hi-Z culling (cost: +0.20–0.30 ms GPU, equal to today's baseline). Looking sideways or backward is inherently safe because road-tube PVS covers all 360° (with an optional rear-cone bit for mirrors). Junction prefabs with many exits use a single convex junction-footprint viewcell whose PVS is the conservative union across the intersection. If a map mod or game patch modifies any sector, content-hash mismatches flag intersecting road edges dirty and fall back to full GPU Hi-Z until the idle recooker refreshes them.
Cheapest decisive experiment and build cost. At your densest forested/urban spot and one flat desert spot, rasterize conservative ID buffers from 20 road-tube sample boxes along a 500 m road stretch, compute the union PVS, and measure surviving cluster percentage and GPU render time against your 0.50 ms baseline. Kill the idea if <30% of static clusters are culled in hilly/urban spots. Build cost: 6–10 weeks (2 engineers: GPU Disocclusion-Buffer baker, I-post/delta packer, hash-based dirty fallback).
2. Exact Online Clairvoyant Belady MIN Eviction with Asymmetric Mirror-Tail Retention
How it works. In 1966, László Bélády proved the optimal cache eviction rule: when memory is full, always evict whichever item will not be needed again until farthest in the future ⁠(V)⁠. General-purpose software cannot run Belady's algorithm online because it does not know future requests ⁠(V)⁠. Your engine does, because the GPS route specifies the exact sequence of sectors, models, and textures you will encounter over the next minutes to hours. Every resident asset gets a single forward key: its next arc-length appearance ⁠next_use_s⁠ along the active route. Any behind-the-truck asset that has cleared your rearview mirror's range (⁠s_now - D_mirror⁠) and has ⁠next_use_s = ∞⁠ is evicted immediately instead of occupying half of your 2 GB budget waiting to age out of LRU. Meanwhile, a shared tree or road-sign texture needed again 15 km ahead stays pinned, avoiding pointless re-reads. [1][2][3][4][5][6][7][8][9][10][11][12][13]
Why this world makes it possible. Planned routes (C2) turn an offline theoretical oracle into an exact O(log N) online priority queue, the 1D road graph (C1) makes reuse distances exact scalars along ⁠s⁠, and rearview mirrors (C6) create a precise asymmetric trailing boundary (⁠D_mirror⁠ behind, full view distance ahead) that symmetric radial caches ignore.
Novelty and prior art. Known theoretical algorithm made online-realizable in a new setting. Searches run: ⁠"Belady" optimal eviction "planned route" OR "navigation" OR "known path" streaming cache game OR map⁠ and ⁠"Belady" OR "farthest-in-future" eviction "route" OR "navigation" OR "HD map" OR "tile" caching⁠. Systems literature contains many approximations of Belady—Hawkeye ⁠(V)⁠, Mockingjay ⁠(V)⁠, and Tail-Optimized Belady for LLM KV caches ⁠(V)⁠—all emphasizing that exact Belady requires unattainable clairvoyance ⁠(V)⁠. Baleen (FAST 2024) showed via episode analysis that eliminating "dead time" after an item's last access could cut mean disk-head time by up to 11% ⁠(V)⁠. No game streamer or HD-map engine was found implementing exact Belady MIN over a GPS route with an asymmetric mirror-tail retention pin. [1][2][3][4][5][6][7][8][9][10][11][12][13]
Estimated gain and arithmetic. Moves effective RAM/VRAM capacity, view distance at equal 2 GB budget, and asset reload traffic. At 80 mph (35.76 m/s), a 400 m mirror distance expires 11.2 seconds behind the cab ⁠(U)⁠. Under LRU on a 2 GB streaming budget, 40–50% (~0.80–1.00 GB) of capacity is commonly stranded holding recently passed one-off roadside sectors, terrain chunks, and unique city textures waiting to age out ⁠(U)⁠. Immediately evicting dead post-mirror items frees 0.80–1.00 GB, expanding usable forward streaming memory by 1.67×–2.00×—which funds a 1.29×–1.41× longer view radius (since ground area scales as R²) inside the exact same 2 GB budget ⁠(U)⁠. Assumption required: Non-recurring per-sector data (unique buildings, terrain, splines, local textures) must comprise ≥35% of the streaming working set.
Failure cases and fallbacks. If the player drives off-route or disables GPS navigation, the cache instantly falls back to SIEVE (NSDI 2024—a 16-line drop-in for ⁠lru-rs⁠ that achieves 13–18% fewer misses than LRU on Zipf workloads ⁠(V)⁠) while pinning a small 1-sector trailing buffer to absorb U-turns. When the GPS reroutes after a missed turn, a linear scan over ~200 remaining route edges recomputes ⁠next_use_s⁠ in ~0.2 ms. Free Cam flying backward switches smoothly to spatial-distance SIEVE (cost: ~117 ms cached reload if flying >500 m behind the cab). Gains are sharpest on 8 GB GPUs, where dropping dead trailing VRAM directly prevents texture thrashing. [1][2][3][4][5][6][7][8][9][10][11][12][13]
Cheapest decisive experiment and build cost. Dump the exact asset-access trace from your 49 km test route and replay it in a 200-line offline Rust cache simulator comparing current eviction, LRU, SIEVE, and Exact Belady MIN + ⁠D_mirror⁠ pin across 1 GB, 1.5 GB, and 2 GB budgets. Kill the idea if Belady beats LRU/SIEVE by <15% in miss rate or usable forward headroom. Build cost: 1–2 weeks (1 engineer).
3. Road-Clamped Analytic Minimum-Distance Mip-Level Ceiling
How it works. Hundreds of barns, water towers, distant factories, and cliff faces in ATS/ETS2 sit 60 to 300 meters away from the nearest drivable road. Because a truck cannot leave the road network, rest stops, and delivery yards, those surfaces can never fill enough screen pixels—even at 4K—for the GPU to sample Mip 0 or Mip 1. During offline cooking, the engine computes the shortest distance ⁠d_min⁠ from every static model placement to the entire drivable road graph, combines it with that mesh's physical texels-per-meter density ⁠ρ⁠, and computes the sharpest mip level reachable from any legal driving camera (keeping a 1-full-mip safety margin for trilinear and anisotropic filtering). Every unreachable top mip level is stripped from the active driving package and moved to a Cold Free-Cam Sidecar.
Why this world makes it possible. In a general open-world game, the player can walk up to any cliff or hilltop barn, so every texture must ship Mip 0 in the active stream. The 1D road constraint (C1), static cooked world (C3), and 1:20-scale backdrop scenery (C7) let us establish hard geometric lower bounds on camera-to-surface distance offline.
Novelty and prior art. New as far as we can find as an automated cook-time per-placement road-distance mip bound. Searches run: ⁠"minimum distance" road OR camera path "mip" level strip OR clamp texture cook game engine patent⁠ and ⁠"mip" strip OR discard "playable area" OR "camera bounds" OR "minimum distance" texture cook game engine⁠. Unity provides static global ⁠PlayerSettings.mipStripping⁠ tied to quality tiers ⁠(V)⁠, and runtime mip streaming adjusts mips dynamically per frame, but no prior engine or patent was found that uses minimum Euclidean distance to a 1D road network during offline cooking to divert unreachable per-sector top mips into a cold photo-mode sidecar. [1][2][3][4][5][6][7][8][9][10][11][12][13]
Estimated gain and arithmetic. Moves VRAM, RAM, active disk size, and sector load time. At 4K (2160p) and 60° vertical FOV, one screen pixel subtends ￼ ⁠(V: geometry)⁠. For a placement with texel density ￼ at minimum road distance d_{\min}, the conservative sharpest mip floor with a 1-mip safety buffer is:
Because Mip 0 accounts for 75% of a full mip chain (1 / 1.333), clamping a texture to Mip 1 strips 75.0% of its bytes, Mip 2 strips 93.8%, and Mip 3 strips 98.4% ⁠(V: mip chain math)⁠. Shared textures used both next to the highway (⁠d_min = 5 m⁠) and on a distant hill only drop Mip 0 inside sectors where every local placement is far; across an entire sector, this yields an estimated 15–30% texture VRAM and sector-package reduction (trimming an 86 MB sector by ~13–26 MB, pulling cached load toward ~85–100 ms, and saving 1–2 GB VRAM on 8 GB GPUs) ⁠(U)⁠. Assumption required: ≥25% of sector texture bytes belong to backdrops, cliffs, distant farms, or off-road buildings not simultaneously placed curb-side in the same sector.
Failure cases and fallbacks. Entering Photo Mode or Free Cam triggers an immediate distance-envelope check and streams the stripped Mip 0/1 from the Cold Free-Cam Sidecar (~10–30 ms on NVMe; zero impact while driving). If the player enables 400% internal resolution scaling (8K effective) or uses cab zoom, the engine computes the mip ceiling against ⁠max_configured_render_height⁠ (or steps the ceiling down 1 level during zoom). To preserve bit-exactness under 16× anisotropic filtering at grazing angles, ⁠ρ⁠ uses the minimum singular value of the UV-to-world Jacobian plus the 1-mip safety margin. Map mods adding a road next to a previously distant building invalidate that sector's distance table and load full mip chains until idle recook.
Cheapest decisive experiment and build cost. Write a 150-line offline Rust tool over one cooked base map: compute ⁠d_min⁠ from every static mesh placement to the road-node KD-tree and extract ⁠ρ⁠ from mesh UVs, then sum total unreachable BCn bytes per sector at 4K with a 1-mip margin. Takes 2 days; kill if total savable texture bytes are <10%. Build cost: 2–3 weeks (1 engineer).
4. Cab & Articulated-Trailer Conservative Inner-Hull Early-Z + Hi-Z Seed for All Mirrors
How it works. Glance into a semi-truck's side mirrors and 25% to 45% of the glass is solidly blocked by your own cab side and the 13–16 m box trailer behind you. Naive mirror passes still cull, transform, and shade buildings and forests behind that trailer before depth-testing them away. At cook time, our engine builds a tiny, guaranteed-inside ("conservative inner hull") watertight prism shell—just 16 to 32 triangles—for every truck cab and solid trailer body, shrunk inward by 2 cm along normals so it can never poke outside the real mesh. At the start of each frame, using the truck's live fifth-wheel trailer hinge angle, the GPU stamps that tiny hull into each mirror's depth buffer and builds a small Hi-Z mip pyramid before world culling runs. Every pixel and every world cluster falling inside the occlusion wedge cast behind your trailer is rejected upfront.
Why this world makes it possible. Standard games rarely render 2–5 extra views every frame (C6) where a giant, solid, near-camera articulated occluder sits in a fixed kinematic relationship to every mirror lens. In stock ETS2/ATS, mirrors are widely documented by players and tuning guides as the single heaviest interior-camera FPS drain ⁠(S)⁠. [1][2][3][4][5]
Novelty and prior art. Known hardware mechanism (Early-Z / Hi-Z occluder pre-pass) in a specific, apparently unused driving-simulator application. Searches run: ⁠"mirror" rendering "early-z" OR "Hi-Z" OR "occluder" truck OR trailer OR vehicle cabin game engine patent⁠ and ⁠"cockpit" OR "mirror" rendering optimization "racing" OR "driving" OR "truck" simulator GDC OR blog⁠. Early-Z and Hi-Z occlusion culling are standard, and VHCD (2023) surveys driving simulator mirrors (focusing on ⁠SceneCapture2D⁠, wider FOV, and VR eye-tracked resolution drops) ⁠(V)⁠, but no paper, talk, or patent was found baking a conservative inner hull of an articulated truck+trailer specifically to pre-seed mirror Hi-Z pyramids prior to GPU indirect culling.
Estimated gain and arithmetic. Moves GPU frame time. Rasterizing 16–32 depth-only triangles into four side mirrors takes <0.005 ms, and downsampling four small mirror depth targets (typically 256×512 to 512×1024) into Hi-Z pyramids takes ~0.015 ms—total seed overhead ~0.02 ms ⁠(U)⁠. If five mirrors consume 0.75–1.50 ms of GPU time in dense cities (modeled proportionally to your 0.50 ms main medium step ⁠(U: user baseline)⁠), rejecting 25–45% of mirror pixel overdraw and occluded world clusters saves ~0.20–0.45 ms per frame (roughly +10–18% FPS at 250+ FPS, or funds longer mirror draw distance at zero net cost) ⁠(U)⁠. Assumption required: Interior cab camera with an opaque box, curtainsider, or reefer trailer attached; bobtail or flatbed runs reduce occlusion to the cab/fender (~10–15%).
Failure cases and fallbacks. Open-frame trailers (flatbeds, empty log carriers, glass/mesh cargo) or modded trailers without closed volumes have zero opaque inner volume: the cook-time voxel-erosion hull builder automatically shrinks non-watertight sections to 0 triangles, cleanly disabling the seed with zero artifacts. Depth-fighting between the inner hull and actual trailer skin is avoided because the hull is inset by ≥2 cm and used strictly for Hi-Z occlusion and Early-Z rejection, while the real stock trailer draws normally on top. B-double / multi-articulated trailers simply stamp 2–3 hinged inner hulls (<64 triangles total). Virtual HUD mirrors (F2) whose cameras float clear of the cab naturally project the hull out of frame or skip it.
Cheapest decisive experiment and build cost. At your densest city spot with a box trailer in cab view, stamp a manually inset 12-triangle box inside the trailer as a depth pre-pass + Hi-Z seed for the 4 side mirrors, and measure mirror GPU timestamps before/after. Takes 2 days; kill if mirror savings are <0.08 ms. Build cost: 1–2 weeks (1 engineer: cook-time eroded inner-hull builder + mirror depth/Hi-Z pre-pass).
5. Unified 6-View Single-Scan GPU Culling + Nested Mirror-Pair ⁠VK_KHR_multiview⁠ + 20 m Curb-Mirror Bypass
How it works. European cab-over trucks routinely run five active mirrors: Left Main, Left Wide, Right Main, Right Wide, and a Front/Curb mirror aimed downward at the front bumper and curb. Naive renderers run five separate culling sweeps and five separate draw loops per frame. Stacking directly on Idea #4's trailer Hi-Z occlusion wedges, we collapse the remaining mirror geometry work three ways: (1) Front and curb mirrors see only a compact ~20 m bubble around the cab nose, so they bypass the global scene and test only the single 64 m spatial cell under the truck. (2) Left Main's narrow cone sits almost completely nested inside Left Wide's wider cone (sharing 85–95% of visible geometry, and likewise on the right); a single GPU compute pass reads each static cluster's bounding box once from VRAM, tests the main forward view plus all four rear mirrors in registers to emit a 6-bit visibility mask, and routes clusters visible in both Left Main and Left Wide into a single ⁠VK_KHR_multiview⁠ 2-view render pass (⁠viewMask = 0b11⁠) so vertex buffers, index buffers, and texture cache lines stay hot across both views. (3) Rear mirrors additionally apply a precomputed rear-cone road-tube filter, dropping forward-only clusters before bounds testing.
Why this world makes it possible. Few games render 2–5 simultaneous extra views every frame (C6) where two pairs are physically co-located narrow/wide nested cones mounted on one rigid cab, one mirror is strictly a 20 m downward bubble, and 400,000 instanced plants/sector (C4) make repeated culling-buffer reads expensive.
Novelty and prior art. Known techniques (⁠VK_KHR_multiview⁠ ⁠(V)⁠ and shared-scan multi-frustum culling) combined in a novel truck-mirror architecture. Searches run: ⁠"rearview mirror" OR "side mirror" "multiview" OR "nested frustum" culling racing OR driving game GDC patent⁠ and ⁠"Vulkan" "VK_KHR_multiview" "mirror" OR "rearview" OR "planar reflection" rendering benchmark⁠. Unterguggenberger et al.'s FastMVR (EGPGV 2020) analyzed ⁠VK_KHR_multiview⁠ for VR stereo and shadow cascades ⁠(V)⁠, and VHCD (2023) reviewed driving-sim mirror pipelines ⁠(V)⁠, but neither paired nested Main⊂Wide side mirrors via multiview nor isolated curb mirrors to a 64 m cell alongside unified 6-view single-scan culling. [1][2][3][4][5]
Estimated gain and arithmetic. Moves GPU frame time and mirror view distance. Scanning cluster/instance bounds once instead of 6 times cuts culling VRAM bandwidth by 5×–6× ⁠(U)⁠. Isolating the front/curb mirror to one 64 m cell cuts its GPU cost to ~0.01–0.03 ms ⁠(U)⁠. Pairing Main+Wide halves mirror indirect draw dispatch overhead and boosts vertex/texture L2 cache locality across shared geometry. Combined with Idea #4, total 5-mirror GPU cost drops 45–65%, reclaiming ~0.35–0.90 ms/frame in dense urban spots (or allowing ~2× longer stock mirror distance at equal frame time) ⁠(U)⁠. Assumption required: Main and Wide mirror targets on the same side can share a 2-layer ⁠VkImage⁠ array (matching layer dimensions, using ⁠VkViewport⁠ to clip to each mirror's exact stock pixel dimensions). Note: Vulkan 1.4.351 restricts ⁠VK_EXT_device_generated_commands⁠ with ⁠viewMask⁠ when using ⁠indirectExecutionSet⁠ ⁠(V)⁠, so keep paired multiview on standard ⁠vkCmdDrawIndexedIndirectCount⁠. [1][2][3][4][5]
Failure cases and fallbacks. If a player manually rotates Left Main and Left Wide mirrors far apart so frustum overlap drops below 40%, a per-frame dot-product check dynamically splits them back into independent single-view passes (cost: ~0.05 ms). On older GPUs where the driver emulates ⁠VK_KHR_multiview⁠ via internal looping without vertex-cache reuse, a vendor quirk flag disables multiview pairing while preserving the 5–6× single-scan culling and 20 m curb-bypass wins. Exterior chase cameras automatically clear mirror bits in the 6-bit mask (zero mirror cost).
Cheapest decisive experiment and build cost. Extend your existing GPU cull compute shader to emit a 6-bit mask for Main + 4 rear mirrors in one scan vs. 5 sequential scans at your densest test spot, and benchmark paired ⁠VK_KHR_multiview⁠ mirror passes vs. separate passes on both NVIDIA and AMD cards. Takes 3–4 days; drop multiview pairing if hardware vertex amplification adds latency, while keeping single-scan culling and 20 m curb bypass. Build cost: 2–3 weeks (1 engineer).
6. FDIP-Style Decoupled Junction Branch Predictor with Driving-Intent Early Resolution
How it works. High-performance CPUs stay stall-free using Front-End Decoupled Instruction Prefetching (FDIP): a branch predictor races ahead of execution to fill a fetch queue, learns per-branch habits, and recovers cleanly on mispredictions ⁠(V)⁠. Your road network is an instruction stream where highways are basic blocks and junctions are conditional branches—except you get a signal CPUs lack: early driver telemetry before the branch resolves. Players almost never teleport onto an off-route highway exit; 3 to 10 seconds before the fork, they flip a turn signal, drift into the outer exit lane, or lift off the throttle and brake. Our background Junction Branch Predictor normally prefetches the planned GPS path, tracks the player's personal turn history at repeat junctions with compact 2-bit saturating counters, and—the instant a blinker clicks, lateral lane offset drifts toward an exit ramp, or braking begins approaching a fork—promotes that exit's corridor head to top-priority async NVMe load and background expansion into a small probationary buffer. [1][2][3][4][5]
Why this world makes it possible. Turns happen only at discrete junctions (C1), routes are planned (C2), players drive the same favorite hubs for hundreds of hours (C5), and spare CPU cores + RAM (C8) can speculatively stage one alternate exit without hurting frame time.
Novelty and prior art. New as far as we can find. Searches run: ⁠"turn signal" OR "blinker" OR "steering" OR "lane" speculative prefetch streaming game engine patent⁠, ⁠"branch predictor" game asset streaming OR map tile prefetching junction history⁠, and ⁠"HD map" OR "tile" prefetch "turn signal" OR "lane change" OR "steering" vehicular OR driving⁠. Automotive ADAS uses turn signals and HD maps to execute lane changes ⁠(V)⁠, Ma (2017) analyzed road-network intersections for vehicle map-tile prefetching ⁠(V)⁠, and CPU architecture established FDIP ⁠(V)⁠ and Triangel's confidence-gated prefetching (ISCA 2024 ⁠(V)⁠). No game engine, simulator, or patent was found fusing CPU branch-history prediction, live driving-intent telemetry (blinker, lane position, deceleration), and S3-FIFO probationary staging to erase off-route streaming hitches. [1][2][3][4][5]
Estimated gain and arithmetic. Moves off-route tail load latency / hitch rate and speculative memory waste. At 80 mph (35.76 m/s), a 3-second early driving-intent cue arrives 107.3 m before the fork ⁠(V: kinematics)⁠. That 3,000 ms warning provides a 25.6× margin over your 117 ms p95 cached sector load and a 3.6× margin over even an 840 ms cold build—turning signaled off-route exits from an 840 ms freeze into 0 ms late sectors ⁠(U)⁠. Staging 1–2 speculative exit heads (~30–86 MB each) sits inside a 10% S3-FIFO probationary Small queue (~200 MB of your 2 GB budget) and is dropped instantly if the driver stays on the main highway, protecting the main Belady cache from pollution ⁠(U)⁠. Assumption required: Drivers signal, change lanes, or slow down ≥1 s before high-speed off-route exits (realistic truck braking from 80 mph to 45 mph ramp speed naturally adds 4–8 seconds of extra lead time).
Failure cases and fallbacks. If a player swerves across three lanes onto an exit at 80 mph with zero blinker and zero braking (true branch misprediction), the engine immediately cancels queued GPS reads via priority cancellation, issues an urgent read for the taken branch, and renders the already-resident Far-Vista Shell (Idea #7) for ~117 ms while near-ribbon detail streams in (zero freeze). At complex 5-way roundabouts or dense city grids, low urban speeds (25–35 mph) and Triangel-style confidence gating automatically switch off multi-branch speculation and load a compact 300 m hub ring instead. When driving free-roam without a GPS route, per-junction history counters plus straight-through road-class continuation and Berti-style latency-calibrated lead distances predict the default path.
Cheapest decisive experiment and build cost. Record blinker, lateral lane offset, steering wheel angle, throttle/brake, and GPS-route deviation over 20 test drives with deliberate unannounced off-route turns; measure empirical lead time (p5, p50, p95 ms) from first cue to junction entry against 117 ms and 840 ms. Takes 3 days; kill the telemetry trigger if p5 lead time <400 ms (retain distance-based top-1 exit speculation). Build cost: 2–3 weeks (1 engineer).
7. 1D Road-Indexed 360° Terrain Horizon Profile H(s, θ) + Concentric Near-Ribbon / Far-Vista Shell Split
How it works. Simply tripling view distance in a sector-based engine multiplies ground area by 9×, forcing 20–25 full 4 km sectors (1.2–2.1 GB of close-up plants, signs, and high-res textures) into RAM just to show a distant mountain range. We break that scaling wall by splitting every cooked 4 km sector into two separate packages: a tiny Far-Vista Shell (~1.5–2.5 MB) holding only terrain height/meshes, distant stock-LOD landmarks, and low mips (Mip ≥3), and a Near-Ribbon package holding plants, fences, and close detail. Simultaneously, at every 25 m along the 1D road graph, we precompute a 256-bin 360° terrain-horizon elevation profile H(s, θ)—the minimum guaranteed elevation angle of surrounding opaque hills and mountains. Before streaming or drawing a Far-Vista Shell 6 km away, a single O(1) lookup checks whether its tallest bounding point peeks above H(s, θ). Anything hidden behind a mountain ridge is neither loaded from NVMe nor drawn.
Why this world makes it possible. The 1:20 map scale (C7) makes distant mountain silhouettes and skylines visually prominent yet geometrically sparse, the 1D road graph (C1) makes precomputing a full 360° terrain viewshed every 25 m compact, and offline cooking (C3) lets us split Near vs. Far payloads cleanly once.
Novelty and prior art. Known techniques (terrain horizon culling and coarse proxy separation) combined into a 1D road-indexed precomputed streaming gate. Searches run: ⁠"horizon map" OR "horizon" elevation profile occlusion culling terrain 1D path OR road SIGGRAPH OR I3D⁠. Classic horizon occlusion culling (Lloyd & Egbert, VIS 2002 ⁠(V)⁠; Downs et al., I3D 2001 ⁠(V)⁠) builds horizons dynamically on the CPU every frame—which production developers report can actually hurt FPS on open hilltops ⁠(S)⁠. LidarScout (HPG 2025) retains refined coarse heightmaps after unloading dense terrain ⁠(V)⁠. Precomputing H(s, θ) strictly along a 1D road network drops runtime horizon-build cost to zero, embeds a per-post "open-vista" skip flag for hilltops, and uses H(s, θ) to cull disk I/O for Far-Vista Shells before streaming. [1][2][3][4][5]
Estimated gain and arithmetic. Moves view distance at equal 2 GB RAM and frame time. Storage for 256 azimuth bins × ⁠u16⁠ elevation (512 B/post) across 320,000 road posts (8,000 km @ 25 m) is 156.25 MiB raw (~163.8 MB), or ~55–70 MB delta-compressed (~0.4% of cooked install) ⁠(U)⁠. Covering a 10 km view radius (~25 intersecting 4 km sectors) naively requires 1.2–2.1 GB at 50–86 MB/sector (exhausting your 2 GB streaming budget). As ~2 MB Far-Vista Shells, all 25 sectors take ~50 MB total (24×–42× memory reduction for the far horizon), and in mountainous areas (Rockies, Alps, Pyrenees) H(s, θ) skips 40–80% of far shells before disk read or GPU draw ⁠(U)⁠. Stock draw distance renders pixel-identically; extending draw distance to 3×–5× simply reveals genuine stock distant terrain and landmarks without blowing memory. Assumption required: Terrain + far stock-LOD landmarks + mip ≥3 per 4 km sector fit within ~2–3 MB compressed once near-only props and 400k plants are stripped out.
Failure cases and fallbacks. On an open desert plain or mountain summit where H(s, θ) blocks <10%, a precomputed per-post ⁠skip_horizon_test⁠ bit bypasses the check (zero wasted work), and all 25 Far-Vista Shells still occupy only ~50 MB. In Free Cam rising above road elevation ⁠y_max⁠, the engine automatically bypasses H(s, θ) and streams all Far-Vista Shells in radius (~50 MB, ~15 ms on NVMe). Tall radio masts or skyscrapers peeking over ridges are never clipped because the test compares each far-shell cluster's exact ⁠y_max⁠ against the conservative minimum terrain elevation over the 25 m road tube. Map mods modifying terrain invalidate affected H(s, θ) edges and safely stream all Far-Vista Shells until idle recook.
Cheapest decisive experiment and build cost. Extract terrain + far-LOD landmarks (mip ≥3, no plants/fences) for 10 varied 4 km sectors (mountain, city, forest, desert) and measure compressed Far-Vista Shell size; ray-sample H(s, θ) at 50 road posts to measure culling rate. Takes 3 days; kill H(s, θ) if mountain culling <25% (keep the Far-Vista Shell split either way). Build cost: 3–4 weeks (1–2 engineers).
8. Idle-Time Personal Hot-Corridor LSM Compaction ("Corridor Tape")
How it works. Crossing near the corner of a 4 km × 4 km square sector forces an engine to load up to four squares at once—64 square kilometers of world—even though your truck stays on a narrow highway ribbon and never sees 85% of those squares. Borrowing Log-Structured Merge-Tree (LSM) compaction from databases and contiguous clustering from PMTiles v3 ⁠(V)⁠, our engine logs which highway stretches this player drives most often. Whenever the PC sits idle, a background compactor extracts only the road-visible Near-Ribbon assets along the player's top favorite highways (excluding globally pinned core models) and repacks them into a single, sequentially ordered, forward-streaming Corridor Tape file. Driving those favorite highways turns multi-sector streaming into one continuous sequential NVMe read. [1][2][3][4][5]
Why this world makes it possible. Players repeat favorite routes across hundreds of hours (C5), cooking runs locally on the player's PC and can re-run in idle time (C3, C8), and the 1D road graph (C1) makes a 4 km highway swath 5×–10× smaller in area than four 4 km grid squares.
Novelty and prior art. Known concept in a new setting (upgrades generic read-order disk layout—already known to you—with per-player idle-time 1D corridor LSM compaction). Searches run: ⁠"LSM" compaction OR idle time "repack" disk layout player favorite routes game streaming patent⁠ and ⁠patent "repack" OR "reorder" OR "defragment" game asset disk layout "player" OR "idle" OR "telemetry"⁠. Valve's US11123634B1 tracks file read sequences for client prefetching and storage ordering ⁠(V)⁠, and console games traditionally duplicated per-room assets into sequential packs ⁠(S)⁠. Combining 1D road-visible ribbon extraction + per-player heat-ranked idle-time LSM compaction + bounded SSD write-wear budgeting (inspired by Baleen FAST 2024 ⁠(V)⁠) was not found in prior art. [1][2][3][4][5]
Estimated gain and arithmetic. Moves cached sector load p95 (117 ms) and streaming RAM churn. Crossing a corner of four dense sectors naively touches up to 4 × 86 MB = 344 MB (~150–200 MB typical) ⁠(U)⁠. Extracting only the ~800 m road-visible Near-Ribbon swath along 4 km of highway (3.2 km², deduplicated against globally pinned core assets) yields roughly ~25 MB of unique corridor payload ⁠(U)⁠. Reading 25 MB sequentially on PCIe 4.0 NVMe at 3,500 MB/s (vs. your current 735 MB/s effective cached rate) takes 7.1 ms I/O + ~10 ms 16-thread OpenZL/Zstd decode = ~17–22 ms total—a 5×–6× cut from 117 ms p95 ⁠(U)⁠. Assumption required: ≥50% of a player's driving occurs on their top 10–20% of highway corridors, and the player opts into a bounded 2–4 GB Corridor Tape disk cache. [1][2][3][4][5]
Failure cases and fallbacks. Driving a never-compacted corridor seamlessly streams standard 4 km sector packages (117 ms p95, zero stutter). Exiting a Corridor Tape onto an uncompacted side road switches cleanly to standard sector streaming (hidden by Idea #6's junction predictor). SSD endurance is protected by a strict Baleen-style write cap (e.g., compact only corridors driven ≥3 times, max 2 GB/week writes) ⁠(V)⁠. Map mods or game updates bump source-sector hashes; mismatched tapes invalidate atomically in <1 ms and fall back to base sectors until idle compaction refreshes them.
Cheapest decisive experiment and build cost. Extract only road-visible Near-Ribbon assets along your 49 km test route (excluding shared core assets) into one sequential tape file, and benchmark streaming the 49 km route from the tape vs. standard 4 km sectors. Takes 4–5 days; kill if tape size exceeds 70% of standard sector bytes or load p95 stays >40 ms. Build cost: 3–5 weeks (1–2 engineers). [1][2][3][4][5]
9. Bit-Exact FastLanes/G-ALP Columnar-Compressed Plant Instance Buffers Decoded In-Register on GPU
How it works. One dense 4 km forest sector holds up to 400,000 plants; at extended view distances (9 visible sectors = 3.6 million plants), scanning uncompressed 48-byte interleaved transforms every frame burns ~165 MiB of VRAM and ~0.43 ms of GPU memory bandwidth just to read positions for culling. In 2025, database researchers solved this memory-bandwidth wall with G-ALP and FastLanes ⁠(V)⁠: store floating-point and integer columns in 1,024-element transposed blocks so every thread in a GPU warp decodes its own bit-exact values directly inside GPU registers at 463.5–568.5 GB/s of uncompressed float throughput—outpacing uncompressed memory reads. We group plants by 64 m tile and species into 1,024-plant columnar blocks (factoring out the repeated 4-byte ⁠species_id⁠ into the block header), compress tile-local positions, yaw, and scale with bit-exact FastLanes FFOR/delta/G-ALP, and decode only the compressed ⁠(x, y, z)⁠ columns in-register during GPU frustum culling—skipping yaw and scale columns entirely for culled plants. [1][2][3][4][5]
Why this world makes it possible. Extreme static instancing of up to 400,000 plants/sector from a few thousand species (C4), offline cooking (C3), and the goal of much longer view distance without changing stock plant placement (bit-exact IEEE-754 reconstruction, zero quantization jitter).
Novelty and prior art. New as far as we can find in real-time rendering (direct transfer of DaMoN 2025 GPU database compression). Searches run: ⁠"compressed instance" OR "FastLanes" OR "G-ALP" GPU culling shader game engine foliage⁠. Game engines routinely pack foliage into lossy 16-bit quantized transforms, but no game engine or graphics paper was found using FastLanes' 1,024-element Unified Transposed Layout (VLDB 2023/2025 ⁠(V)⁠) and bit-exact G-ALP (DaMoN 2025 ⁠(V)⁠) decoded in-register inside a Vulkan GPU culling shader. [1][2][3][4][5]
Estimated gain and arithmetic. Moves VRAM, extended-distance GPU cull time, and sector package size. Uncompressed AoS 400k plants @ 48 B = 18.31 MiB/sector (9 sectors = 164.8 MiB / 172.8 MB, taking 0.43 ms to scan at 400 GB/s; even uncompressed SOA ⁠(x, y, z)⁠ alone is 43.2 MB = 0.11 ms) ⁠(U)⁠. Factoring ⁠species_id⁠ (4 B) into 1,024-plant headers and encoding tile-relative positions/yaw/scale via bit-exact FastLanes FFOR/G-ALP compresses 48 B → ~10–14 B/plant (3.5×–4.8× lossless, shrinking 400k plants to 3.8–5.3 MiB/sector, 9 sectors to ~34–48 MiB, saving ~117–130 MiB VRAM) ⁠(U)⁠. Inside the culling pass, reading only the compressed ⁠(x, y, z)⁠ columns (~14.4–21.6 MB) and decoding 43.2 MB of uncompressed floats at G-ALP's verified RTX 4070 Ti Super filter throughput of 568.5 GB/s ⁠(V)⁠ takes ~0.08 ms (saving ~0.35 ms/frame vs. AoS while reconstructing every stock plant coordinate bit-for-bit) ⁠(U)⁠. Assumption required: Plant transforms inside 64 m tiles exhibit spatial/decimal coherence; if arbitrary random float mantissas dominate, G-ALP falls back to bit-split ⁠ALP_RD⁠, narrowing VRAM savings to ~2×–2.5×. [1][2][3][4][5]
Failure cases and fallbacks. Rare plant species with <1,024 instances per sector pack into a small unfactored residual block (<2% of instances). Blocks with high-entropy float noise (>10% exceptions) automatically select FastLanes bit-split or uncompressed storage per block during cooking (never expanding >1×). Register pressure on older 8 GB GPUs is kept low by G-ALP's single-value-per-thread streaming API ⁠(V)⁠. Fully compatible with Free Cam, mirrors, and mods (per-sector cook). [1][2][3][4][5]
Cheapest decisive experiment and build cost. Export all 400,000 plant transforms from your densest sector as columnar arrays, encode them with CWI's MIT-licensed ⁠FastLanes⁠/⁠ALP⁠ encoder to measure exact lossless compression ratio, and time a 100-line SPIR-V G-ALP frustum-cull compute shader vs. your current uncompressed instance cull pass. Takes 3 days; kill G-ALP if ratio <2.0× (keep tile-local SOA ⁠(x, y, z)⁠ separation regardless). Build cost: 2–3 weeks (1 engineer).
10. Zero-Expansion GPU Spline Pipeline: Async Compute Expansion + On-GPU Vertex-Pulling Bezier Evaluation
How it works. Your own measurements pinpoint a major streaming bottleneck: a cached sector loads in 117 ms p95, whereas a cold build takes 840 ms—meaning 723 ms (86.1% of cold build time) goes into CPU-side expansion of road, fence, and guardrail curve recipes ⁠(U: user baseline)⁠. Modern GPUs evaluate cubic Bezier curves at tens of billions of vertices per second. We move recipe expansion off the CPU using a two-tier GPU path that reproduces exact stock geometry: (1) Fences, guardrails, curbs, and >250 m road strips are never expanded into stored vertex buffers at all—their tiny base tile (~2 KB) and 64-byte cubic Bezier recipe are read directly in the vertex shader via programmable vertex pulling, bending each vertex to its exact stock world coordinate on the fly. (2) Complex near roadbeds (<250 m, seen by main + 4 mirrors) are expanded once on sector entry by an async Vulkan compute shader in ~1–5 ms into a compact ring buffer that stays alive until past ⁠s - D_mirror⁠, avoiding redundant Bezier ALU work across all six views.
Why this world makes it possible. Roads, fences, and barriers are already stored as compact bend-along-curve recipes (C4), the world is static (C3), and GPUs have idle async-compute cycles during driving (C8).
Novelty and prior art. Known technique in a new setting. Unreal Engine deforms ⁠SplineMeshComponent⁠ (and UE 5.3/5.4 Nanite Spline Meshes) in shaders ⁠(V/S)⁠, and Unterguggenberger et al. (EGPGV 2024 Best Paper / IEEE TVCG 2026) demonstrated GPU parametric curve/surface evaluation hitting 98–349 FPS on an RTX 3070 with near-zero geometry storage ⁠(V)⁠. Applying a hybrid near async-compute ring bake + far zero-memory vertex pulling pipeline directly to ATS/ETS2's Bezier recipe system specifically eliminates your measured 723 ms cold-build cliff. [1][2][3][4][5]
Estimated gain and arithmetic. Moves cold sector load time (840 ms → ~125–150 ms), VRAM, and cached disk footprint. Expanding 500,000 road/fence vertices in an async Vulkan compute shader takes ~1–5 ms vs. 723 ms on CPU—cutting cold load by 5.5×–6.5× and nearly erasing the gap between cold and cached sectors ⁠(U)⁠. For fences and guardrails kept purely in vertex-pulling mode, 10,000 bent segments shrink from ~40 MB of expanded vertex buffers to ~640 KB of Bezier control recipes (>60× VRAM reduction) ⁠(U)⁠. Assumption required: Stock road/fence bending is a pure per-vertex function of cubic Bezier control points, node roll/pitch, and base-mesh local Z (consistent with reverse-engineered SCS curve data in TruckLib ⁠(S)⁠); any topology-mutating junction stitches stay on a small pre-baked fallback. [1][2][3][4][5]
Failure cases and fallbacks. Complex prefab intersections or terrain-stitched seams needing sequential vertex welding are tagged at cook time to use pre-baked meshes rather than forcing divergent branches in the GPU expander. Because vertex pulling skips re-evaluating near segments 6 times per frame (via the <250 m async-compute ring cache), 5-mirror vertex ALU overhead stays negligible. Physics road collision queries the exact analytic cubic Bezier directly (faster and smoother than triangulated meshes). Works identically in Free Cam, 8 GB GPUs (saves massive VRAM), and modded maps.
Cheapest decisive experiment and build cost. Instrument your 840 ms cold build to confirm how many milliseconds are spent specifically in spline/road/fence expansion; then write a 120-line Vulkan compute shader expanding one sector's road/fence Bezier recipes, measure GPU time, and verify vertex-position match within ≤1e-5 m against your CPU expander. Takes 3–4 days; kill if spline expansion is <30% of the 723 ms cold build. Build cost: 3–4 weeks (1–2 engineers).
11. Save-Point & Rest-Stop Contiguous Boot-Snapshot Blob + Exhaustive ⁠VK_KHR_pipeline_binary⁠ Store
How it works. Stock ATS/ETS2 takes 25 to 36 seconds to load a save ⁠(U: user baseline)⁠ because it parses thousands of scattered definitions, opens archives, compiles/validates shaders, expands curves, and builds surrounding sectors from scratch. Whenever the player saves or exits (and in idle time for their home garage and top 10 rest stops), our engine writes one contiguous, read-ordered Boot-Snapshot Blob (~250–350 MB) containing the already-expanded starting scene, the first 4 km of the saved GPS route, and the exact GPU machine-code shaders retrieved via Vulkan's ⁠VK_KHR_pipeline_binary⁠ extension (bypassing SPIR-V compilation and opaque driver caches ⁠(V)⁠). On next launch, a single sequential NVMe read pulls the entire starting cab view into memory in ~75 ms, uploads buffers/textures over PCIe, restores compiled pipelines directly from binary, and drops the player onto the road in under half a second. [1][2][3][4][5]
Why this world makes it possible. Save states anchor to known static road locations and active GPS routes (C2, C3), players repeatedly resume from their last save or favorite garages (C5), and NVMe drives + idle recook time (C8) make maintaining a 3-slot rolling snapshot free.
Novelty and prior art. Known OS/console snapshot pattern updated with Vulkan's 2024 ⁠VK_KHR_pipeline_binary⁠ API and GPS route-head baking. Searches run: ⁠"boot snapshot" OR "save snapshot" contiguous sequential read game load time patent OR GDC⁠ and ⁠"VK_KHR_pipeline_binary" Vulkan specification benchmark 2024 2025⁠. Console Quick Resume hibernates raw hypervisor RAM, and Valve's US11123634B1 optimizes file-read ordering ⁠(V)⁠; assembling a clean-room, application-level, pipeline-binary-bundled save snapshot with the pre-expanded 4 km route head is not used in any stock PC driving simulator. [1][2][3][4][5]
Estimated gain and arithmetic. Moves save load time dramatically: 25–36 s (stock) → ~0.25–0.50 s (50×–100× faster) ⁠(U)⁠. Arithmetic: 300 MB contiguous read at 4,000 MB/s NVMe sequential = 75 ms; PCIe 4.0 x16 upload (~15–20 GB/s) = 15–25 ms; ⁠VK_KHR_pipeline_binary⁠ pipeline restore = ~50–150 ms; ECS/physics/audio state init = ~100 ms; total ~0.24–0.35 s (up to ~0.50 s on slower Gen3 NVMe) ⁠(U)⁠. Assumption required: Engine startup outside asset loading (Rust init, Vulkan device creation, audio device open) is kept under ~200 ms, and driver/mod hashes match the snapshot header.
Failure cases and fallbacks. Loading an older autosave or teleporting to an unsnapshotted city falls back cleanly to standard GPU-spline + binary-pipeline streaming (~1–2 s, still >15× faster than stock). A GPU driver update changes the driver pipeline binary key; a <0.1 ms header check detects the mismatch, drops the stale binaries, recompiles from cached SPIR-V across 16 CPU threads (~1–2 s once), and rewrites the binary store. Adding or reordering mods changes the content hash and invalidates the snapshot cleanly. Disk footprint is capped at ~1 GB (3 rolling save slots overwritten in-place). Note on ⁠ash⁠: ⁠VK_KHR_pipeline_binary⁠ (Vulkan 1.3.294 ⁠(V)⁠) is still open in ⁠ash⁠ milestone #2 (⁠#944⁠ ⁠(V)⁠); until ⁠ash⁠ 0.39 ships it, load its 4 C function pointers cleanly via ⁠Device::load_with⁠ or adopt the ⁠jay-ash⁠ fork ⁠(V)⁠. [1][2][3][4][5]
Cheapest decisive experiment and build cost. Dump the resident GPU buffers, textures, and pipeline binaries of one test spot into a single sequential file, flush the OS file cache, and time cold process launch to first rendered frame from that blob. Takes 3 days; shifts priority if non-asset Vulkan/OS startup alone takes >2 seconds (exposing the true boot bottleneck first). Build cost: 3–4 weeks (1–2 engineers).
12. Whole-Map Compressed RAM-Mirror (OpenZL + GACL-EX + ⁠vmcache⁠ Fixed-VA Arena) on 32–64 GB PCs
How it works. Your entire cooked base map is only 11 to 25 GB ⁠(U: user baseline)⁠. Once structured sector tables are compressed with Meta's OpenZL v0.3.0 (reported 35% smaller than ⁠zstd -19⁠ on numeric streams, 144% faster decode than Zstd ⁠(V)⁠), BC1–BC7 textures are losslessly shuffled with Microsoft's MIT-licensed GACL 1.2 (reported up to 10% smaller than Zstd alone ⁠(V)⁠), and unreachable off-road mips are stripped (Idea #3), the entire driving-active continent shrinks to roughly 7.7–17.5 GB ⁠(U)⁠. On 32 GB and 64 GB desktop PCs, that entire compressed map fits inside spare RAM at once. Using a ⁠vmcache⁠-style fixed virtual-address arena (SIGMOD 2023 ⁠(V)⁠), a low-priority background reader quietly mirrors the whole compressed archive into RAM within 2–4.5 seconds of launching the game. From that moment onward, runtime NVMe disk I/O drops to zero: "loading" a sector becomes a pure RAM-to-RAM parallel OpenZL decode across 16 CPU threads plus an async GPU GACL unshuffle. [1][2][3][4][5]
Why this world makes it possible. The entire static world is pre-cooked locally into an unusually compact 11–25 GB footprint (C3), and target desktop PCs routinely sit on 16–48 GB of unused RAM while driving (C8).
Novelty and prior art. Known database pattern (⁠vmcache⁠ in-memory buffer pool) combined with 2025–2026 codecs (OpenZL v0.3.0 + GACL 1.2) in an open-world game engine. Searches run: ⁠"entire world" OR "compressed assets" resident in RAM zero disk I/O streaming game engine⁠. Dedicated game servers occasionally run RAMDisks ⁠(S)⁠, and tiny in-memory ECS worlds stay resident ⁠(S)⁠, but no desktop open-world simulator was found progressively mirroring its entire compressed continent into a fixed-VA ⁠vmcache⁠ RAM arena with automatic memory-pressure ballooning and graceful SIEVE fallback for 16 GB PCs. [1][2][3][4][5]
Estimated gain and arithmetic. Moves cached sector load latency (117 ms p95 → ~8–10 ms) and eliminates 100% of runtime NVMe I/O jitter on 32–64 GB PCs. Arithmetic: 11–25 GB × ~0.70 combined lossless reduction (OpenZL + GACL-EX + mip ceiling) = 7.7–17.5 GB ⁠(U)⁠. Background sequential NVMe fill at 4,000 MB/s completes in ~1.9–4.4 seconds post-launch. Decoding a ~55 MB compressed dense sector from RAM via OpenZL v0.3.0 (3,062 MB/s single-core ⁠(V)⁠; conservatively ~10 GB/s aggregate across 8–16 cores factoring DRAM bandwidth and GACL prep) takes ~5.5 ms, plus ~2–4 ms PCIe upload and GPU unshuffle = ~8–10 ms total vs. 117 ms p95 (>10× faster) ⁠(U)⁠. Assumption required: Player has ≥32 GB RAM for full-continent mirroring (or 16 GB RAM for ~6–8 GB hot-region mirroring), and the engine yields pages instantly under OS memory pressure. [1][2][3][4][5]
Failure cases and fallbacks. On 16 GB PCs or Steam Deck (16 GB unified RAM), the RAM-Mirror sizes itself dynamically to ⁠max(0, free_RAM - 6 GB)⁠ and runs SIEVE (or Belady MIN on the active route) over compressed chunks, reading misses via ⁠IoRing⁠ (graceful fallback: 117 ms p95). If heavy map DLC + ProMods grows the cooked archive to 35–45 GB on a 32 GB PC, the mirror pins the active GPS route plus the player's top-heat 16 GB of corridors in RAM and spills cold regions to NVMe seamlessly. Windows ⁠CreateMemoryResourceNotification⁠ triggers immediate ⁠<1 ms⁠ ⁠VirtualFree(..., MEM_DECOMMIT)⁠ on cold read-only compressed pages if the user opens Chrome or OBS—preventing swap-file thrashing. Note: OpenZL recommends ⁠clang-cl⁠ on Windows and advises pinning release-tagged commits while its format evolves ⁠(V)⁠; Zstd remains an instant fallback codec. [1][2][3][4][5]
Cheapest decisive experiment and build cost. Recompress your largest 86 MB sector package with OpenZL v0.3.0 (structured tables) + GACL 1.2 lossless Shuffle+Zstd (BCn textures), then time 16-thread RAM-to-RAM decode + GPU unshuffle vs. your 117 ms p95 baseline. Takes 2 days; drop OpenZL if speedup over Zstd on real sector data is <1.4× (keep RAM-mirroring with Zstd regardless). Build cost: 3–4 weeks (1–2 engineers).
13. Temporal Multi-Rate Conservative Culling Rings & Persistent Distant Indirect-Draw Buffers
How it works. At 80 mph and 144 FPS, your truck moves only 25 centimeters per frame, and a mountain or city skyline 2 km away drifts across a 1080p screen by 0.195 pixels per frame (just 0.049 pixels/frame at 8 km) ⁠(V: kinematics from baseline)⁠. Re-running GPU frustum culling on distant static objects 144 to 450 times per second is almost pure wasted work. We split static clusters into three distance rings governed by distance traveled: Ring 0 (0–400 m) culls every frame; Ring 1 (400–1,500 m) re-culls every 1.0 m of travel (~4 frames at 144 Hz) using a frustum conservatively padded by 1.5 m and 2° yaw; Ring 2 (1,500–8,000 m) re-culls every 4.0 m of travel (~16 frames at 144 Hz, staggered 1/16th per frame round-robin) with a 5.0 m / 4° pad. Rings 1 and 2 write into persistent GPU indirect-draw buffers that subsequent frames simply replay with zero culling dispatch.
Why this world makes it possible. Hard-capped truck speed (C1), 100% static environment geometry (C3), and 1:20 map scale (C7) let us compute mathematically conservative frustum pads with zero pop-in.
Novelty and prior art. Known temporal-amortization concept (CHC++ query intervals ⁠(V)⁠) turned into an exact, zero-pop-in speed-capped GPU persistent indirect-ring pipeline. Searches run: ⁠"amortized" OR "multi-rate" OR "every N frames" frustum culling distant objects game engine⁠. CHC++ amortizes occlusion queries heuristically (which can miss newly disoccluded geometry on fast motion ⁠(V)⁠), and engines like Unreal amortize animation ticks (⁠a.URO.ForceAnimRate⁠) ⁠(V)⁠. Pairing hard-capped speed pads with round-robin staggered persistent GPU indirect-draw replay preserves stock pixel parity while eliminating distant culling churn. [1][2][3][4][5]
Estimated gain and arithmetic. Moves GPU culling time and view distance at equal frame time. At 80 mph (35.76 m/s) and 144 Hz, 4-frame maximum displacement is 0.99 m (padded to 1.5 m) and 16-frame displacement is 3.97 m (padded to 5.0 m) ⁠(V: kinematics)⁠. At 3× stock view distance, >75% of world area lies in Ring 1 + Ring 2, slashing total culling compute invocations by ~65–75% (turning a 0.60 ms extended-distance cull pass into ~0.18 ms) at the cost of <2% extra edge-frustum over-inclusion ⁠(U)⁠. Round-robin staggering (updating 1/4 of Ring 1 and 1/16 of Ring 2 each frame) keeps frame times flat. Assumption required: Dynamic AI traffic remains in Ring 0 (or its own small dynamic buffer), and Ring 1/2 persistent buffers use frustum + road-PVS + horizon H(s, θ) rather than frame-stale Hi-Z so corners never cause disocclusion pop-in.
Failure cases and fallbacks. If the player whips the mouse sideways or presses "look right / look back" (instant 90°–180° yaw jump), a single angle/position delta check (⁠Δyaw > pad_angle⁠ or ⁠Δpos > pad_pos⁠) flips ⁠force_recull_all = true⁠ for that frame (cost: one normal 0.3–0.6 ms full-cull frame; zero missing pixels). Fast Free Cam movement automatically exceeds the distance pad and falls back to every-frame culling. Driving the refresh threshold by meters traveled rather than frame count makes it behave consistently at 60 Hz, 144 Hz, and 450 Hz.
Cheapest decisive experiment and build cost. Wrap your existing GPU culling pass for >400 m clusters in a distance/angle dirty gate with a 5 m / 4° padded frustum, replay the prior frame's indirect buffer, and run an automated pixel-diff test around a tight highway curve plus sudden 90° camera snap. Takes 2 days; kill if padded over-inclusion adds more rasterization time than the compute culling time saved. Build cost: 1–2 weeks (1 engineer).
14. Global Road-Reachable Dead-Geometry & Backface Normal-Cone Stripping + Cold Free-Cam Sidecar
How it works. Artists populate ATS/ETS2 towns and hillsides with full 3D buildings and dense brush patches, even though drivers stay locked to the road network. Back walls of perimeter buildings facing away from every road, trees buried deep behind opaque slopes, and hillside triangles whose outward surface normals point away from every point on the entire 1D road graph can never be seen by any driving camera or mirror. During an idle deep cook, the engine determines which whole static instances and unique terrain/building triangles are both (a) invisible across the entire continental road-tube PVS (Idea #1) and (b) incapable of casting a visible shadow onto any road-visible surface (checked via Idea #15). Those unreachable instances and triangles are stripped from active driving packages and stored in a Cold Free-Cam Sidecar that is only opened if the player invokes Photo Mode or Free Cam.
Why this world makes it possible. Camera confinement to a 1D road graph (C1), offline/idle cooking (C3), and heavy roadside instancing (C4) make global dead-geometry elimination conservative and exact for every drivable view.
Novelty and prior art. Known studio optimization (Simplygon visibility-based hidden-geometry removal ⁠(V)⁠) extended into player-side road-graph + shadow-reachability checks with a lossless Cold Free-Cam Sidecar. Searches run: ⁠"strip" OR "remove" invisible geometry OR backfaces from road OR track offline cook game engine⁠ and ⁠"Umbra" OR "Simplygon" OR "Forza" OR "Gran Turismo" strip invisible geometry road OR track offline⁠. Studio bakers like Simplygon discard hidden faces permanently (breaking free-camera/photo modes); preserving them in an on-demand Cold Sidecar while guarding shadow casters via Idea #15 keeps both driving and photo modes exact. [1][2][3][4][5]
Estimated gain and arithmetic. Moves active disk size, RAM/VRAM, cached load time, and vertex/cull throughput. In dense urban and forested sectors, ~30–50% of perimeter building back-faces and ~25–45% of deep-forest/back-slope plants (out of 400,000/sector) are unreachable from any drivable road ⁠(U)⁠. Stripping 25–40% of road-unreachable instances and unique geometry reduces your largest 86 MB sector package to ~55–65 MB (saving ~20–30 ms cached load and ~25–40% of static geometry VRAM/cull workload) ⁠(U)⁠. Assumption required: Shared instanced mesh assets are never triangle-stripped (only whole dead instances and unique baked terrain/prefab/building meshes are stripped, preventing model duplication).
Failure cases and fallbacks. Shadow holes—stripping a hidden tree or rear wall that casts a visible shadow onto the asphalt—are prevented by requiring both ⁠road_PVS == empty⁠ AND ⁠road_shadow_PVS == empty⁠ (Idea #15) before stripping. Entering Photo Mode or Free Cam streams the current sector's ~15–25 MB Cold Free-Cam Sidecar from NVMe in ~10 ms before the camera leaves the road, restoring 100% of hidden backsides. If a map mod adds a new road behind formerly dead geometry, sector hash invalidation immediately merges the Cold Sidecar back into the active stream until idle recook finishes.
Cheapest decisive experiment and build cost. On 3 diverse sectors (city, mountain forest, flat rural), run a road-graph visibility + normal-cone + sun-shadow pass to measure the exact percentage of dead plant instances and unique mesh triangles. Takes 3 days; kill triangle-stripping if <15% of unique triangles are dead (keep whole-instance plant stripping if ≥20% of plants are unreachable). Build cost: 3–4 weeks (1 engineer).
15. Sun-Trajectory × 1D Road-Tube Pruned Static Shadow-Caster Bitmasks
How it works. Cascaded shadow maps force the GPU to rasterize thousands of static trees and buildings from the sun's perspective every frame—even when their shadows land behind a hill, on the far side of a warehouse, or in a ditch no driver can see. In ATS/ETS2, the sun follows a single predictable 1D arc across the sky. During idle cooking, we slice the sun's daily path into 16 conservative angular bins (~22.5° azimuth wedges spanning the full declination band). For each 200 m road I-post and nearby static cluster, we sweep the cluster's bounding box along each sun wedge and check whether its shadow volume intersects any geometry in that post's 360° road-tube visible set (Idea #1). The answer packs into a single 16-bit bitmask (⁠u16⁠, 2 bytes) per ⁠(post, cluster)⁠. At runtime, the shadow-cull compute shader tests ⁠(mask & current_sun_bin_bit) != 0⁠ in one instruction—discarding 40–65% of static shadow casters without changing any visible shadow pixel.
Why this world makes it possible. Confining receivers to the 1D road-tube PVS (C1), a 100% static world (C3), massive static foliage caster counts (C4), and idle recook time (C8) compress 4D shadow visibility into a tiny 16-bit table.
Novelty and prior art. New as far as we can find. Searches run: ⁠"shadow caster" prune OR precompute "sun" trajectory OR "time of day" static world game engine⁠. Engines routinely cull casters against the frustum-extruded shadow hull or cache static cascades (toroidal / VSM ⁠(V)⁠), but no engine or paper was found precomputing a 16-bit ⁠(road_post × sun_arc_bin)⁠ static shadow-caster bitmask by intersecting swept shadow volumes against a 1D road-tube PVS. [1][2][3][4][5]
Estimated gain and arithmetic. Moves GPU shadow-pass frame time and shadow draw distance. Storing 2 bytes per nearby candidate caster (~500–1,000 casters per 200 m I-post × 40,000 I-posts across 8,000 km) takes ~40–80 MB raw (~20 MB compressed) continent-wide ⁠(U)⁠. Runtime culling overhead is 1 bitwise AND per cluster. In dense forests, highway cuts, and cities, 40–65% of frustum-passing static casters throw shadows solely onto road-occluded ground or behind opaque walls—cutting static CSM vertex/raster work by ~40–60% (~0.15–0.35 ms/frame saved in dense spots) ⁠(U)⁠. Assumption required: Sun path stays within the baked declination wedges; dynamic vehicles/trucks bypass the static mask and always cast shadows normally.
Failure cases and fallbacks. If a weather or lighting mod alters sun elevation/azimuth outside the baked envelope, a config-hash check disables the bitmask and falls back to standard frustum-extruded shadow culling (zero visual error; costs only the ~0.2 ms savings). Entering Free Cam / Photo Mode immediately disables the bitmask via one shader uniform bit. Mirror-visible shadows remain exact because the road-tube PVS receiver set covers all 360°. Nighttime headlights are dynamic short-range lights outside this mask and remain untouched.
Cheapest decisive experiment and build cost. At one urban spot and one forested highway spot across 3 sun angles (dawn, noon, dusk), sweep static cluster AABBs along the sun ray against the road-visible geometry set and measure what % of frustum-passing static shadow casters never hit a visible receiver. Takes 2–3 days; kill if <25% extra casters are pruned beyond frustum-extruded culling. Build cost: 3–4 weeks (1 engineer).
2. Full Raw Candidate List (72 Candidates)
All 72 raw candidates were generated systematically before judging—across single constraints (C1–C8), pairs/triples, mechanical transfers from all eleven outside-games domains, and 1D road-indexed restructuring—and then filtered against strict stock-picture parity, novelty, and measured impact ⁠(U)⁠.
#
Raw Candidate Idea
Constraints / Transfer
Verdict
1
1D Road-Tube Arc-Length Visibility Intervals & I-Post/Delta PVS
C1+C3+C4 / Video I/P + Sweep-Line
TOP #1 — Highest GPU & view-distance win; ~78 MB continent-wide.
2
1D Road-Indexed 360° Static Terrain Horizon Profile H(s, θ)
C1+C3+C7 / Geospatial Viewshed
TOP #7 (merged with #6) — O(1) mountain culling gates far streaming.
3
Global Road-Reachable Dead-Geometry Stripping + Free-Cam Sidecar
C1+C3+C4 / Compiler DCE + Robotics
TOP #14 — Strips 25–40% dead instances/backsides safely with sidecar.
4
Road-Graph Exact Backface Normal-Cone Pruning for Roadside Meshes
C1+C3 / Computational Geometry
MERGED into TOP #14 — Strong sub-mechanism for unique terrain/buildings.
5
Road-Clamped Conservative Mip-Level Ceiling per Texture Placement
C1+C3+C4+C7 / Range Analysis
TOP #3 — Bounds unreachable top mips at 4K; saves 15–30% VRAM losslessly.
6
1D Near-Ribbon Packaging + Concentric Far-Vista Shells
C1+C3+C7 / Geospatial Strip Tiling
TOP #7 (merged with #2) — 10 km horizon in ~50 MB vs 1.2–2.1 GB naive.
7
Road-Tube Conservative Inner-Hull Occluder Synthesis per Segment
C1+C3+C8 / PVS Occluder Fusion
RUNNER-UP — Good for Hi-Z seeding in cities, but #1 PVS already removes hidden items.
8
Linear-Referenced (edge_id, s) Clustered Primary Index for Static Instances
C1+C4 / Database Clustered B-Tree + GIS LRS
FOUNDATION — Underlying index adopted by #1, #2, #7, #8, #15.
9
Road-Tangent-Aligned 1D Curvilinear Frenet (s, d) Frustum Culling
C1+C7 / Autonomous Driving Frenet Frame
REJECTED (LOW GAIN) — Standard 3D frustum plane math is already faster on GPU.
10
Sun-Trajectory × Road-Tube Pruned Static Shadow-Caster Bitmasks
C1+C3 / Ephemeris + Static Visibility
TOP #15 — 1-instruction u16 test cuts static CSM casters 40–65%.
11
Road-Graph Exact Draw-Distance Cutoff Event Table (Zero Distance Checks)
C1+C3+C4 / Range-Interval Indexing
MERGED into TOP #1 — Exact distance cutoffs fold cleanly into I-post/delta events.
12
Road-Corridor Audio/Traffic/Weather Trigger Linear Sweep Table
C1+C3 / Sweep-Line Event Queue
RUNNER-UP — Clean CPU win (~0.05 ms), but small vs rendering/streaming bottlenecks.
13
FDIP Decoupled Junction Branch Predictor + Driving-Intent Early Resolution
C1+C2+C5+C8 / CPU FDIP + ADAS
TOP #6 — Blinker/lane/brake telemetry eliminates 840 ms off-route hitches.
14
Earliest-Deadline-First (EDF) Idle-Core Spline Recipe Pre-Expander
C2+C4+C8 / RTOS EDF Scheduling
SUPERSEDED by TOP #10 — GPU expansion (<5 ms) beats CPU EDF scheduling (~723 ms).
15
Route-Compiled Single-Pass VK_KHR_pipeline_binary Warm-Up Queue
C2+C3+C8 / AOT Binary Caching
MERGED into TOP #11 — Core pillar of sub-0.5 s boot and zero shader hitching.
16
Exact Online Clairvoyant Belady MIN Eviction Along Planned Route
C1+C2+C6+C8 / Belady OPT + Baleen
TOP #2 — Optimal cache eviction; frees 0.8–1.0 GB of 2 GB budget.
17
Asymmetric Trailing Retention Window for Rearview Mirrors (s - D_mirror)
C1+C2+C6 / Sliding Window Cache
MERGED into TOP #2 — Essential mirror-correctness rule for Belady eviction.
18
Route-Graph Contraction-Hierarchy Prefetch Skeleton for Multi-Hour Trips
C2+C3 / Valhalla / Contraction Hierarchies
RUNNER-UP — Useful for instant GPS rerouting (<1 ms), minor asset-streaming gain.
19
Baleen Episode-Based Persistent Cache Admission (Skip One-Hit Detours)
C2+C5+C8 / Baleen FAST 2024
MERGED into TOP #8 — Protects SSD endurance during idle Corridor Tape compaction.
20
Multi-Branch Speculative VRAM Staging at Junctions with S3-FIFO Probation
C1+C2+C8 / CPU Speculation + S3-FIFO
MERGED into TOP #6 — Prevents unchosen exits from polluting the main Belady pool.
21
Speed-Capped Deterministic I/O Pacing Over 112 s Sector Window
C1+C2 / CDN Traffic Shaping
RUNNER-UP — Smooths NVMe/PCIe bursts; easy 1-week polish after #8/#12.
22
Route-Scoped Texture Mip Promotion Schedule (Exact Milepost Events)
C1+C2+C3 / CDN ABR Event Scheduling
RUNNER-UP — Clean complement to #3; replaces reactive mip feedback with proactive mips.
23
Save-Point & Rest-Stop Contiguous Boot-Snapshot Blob
C2+C3+C5+C8 / OS Hibernation
TOP #11 — Cuts stock 25–36 s save load down to 0.25–0.50 s.
24
Cab & Articulated-Trailer Conservative Inner-Hull Early-Z + Hi-Z Seed
C6+C1 / Early-Z + Articulated Kinematics
TOP #4 — 32-tri inner hull kills 25–45% mirror overdraw (~0.20–0.45 ms saved).
25
Nested Mirror-Pair Hierarchical Culling + VK_KHR_multiview Pairing
C6+C4 / VR Multiview (FastMVR)
TOP #5 (merged with #26, #28) — Pairs Main⊂Wide mirrors into shared cache pass.
26
Unified 6-View Single-Pass GPU Culling Bitmask (Main + 5 Mirrors)
C6+C4 / Database Shared Scan
TOP #5 — 5–6× lower culling VRAM bandwidth across all views.
27
Precomputed Rear-Cone 1D Road-Tube Mirror PVS
C1+C3+C6 / Directional Visibility Cones
MERGED into TOP #1 & #5 — Drops forward-only clusters before mirror culling.
28
Front & Curb Mirror Local-Cell Isolation (20 m Radius Global Bypass)
C6+C1 / Spatial Cell Partitioning
MERGED into TOP #5 — Drops curb mirror GPU cost to ~0.01–0.03 ms.
29
Temporal Half-Rate / Alternating Mirror Updates for Secondary Mirrors
C6+C7 / Video Frame Decimation
REJECTED (VISUAL CHANGE) — Alters mirror temporal smoothness vs stock picture.
30
Main-View-to-Mirror Warped Pixel Reprojection for Road/Background
C1+C6+C7 / Light Field / IBR / Amulet
REJECTED (VISUAL CHANGE) — Parallax/disocclusion artifacts violate exact-picture rule.
31
Mirror-to-Main Shared Vertex/Spline Expansion Ring Buffer Behind Cab
C1+C4+C6 / Ring Buffer
MERGED into TOP #10 — Keeps near spline buffers alive until past s - D_mirror.
32
Shared Multi-View Shadow-Map Cascade Pass (Eliminate Mirror Shadow Pass)
C6+C3 / Multi-Viewer Sharing
ALREADY STANDARD — Sharing main CSM cascades with mirrors is standard practice.
33
Articulated-Trailer Mirror Occlusion Lookup Table Indexed by Hinge Angle
C6+C3 / Robotics Kinematics LUT
SUPERSEDED by TOP #4 — Live 32-tri rasterization (<0.005 ms) is exact and simpler than a LUT.
34
Zero-Expansion On-GPU Vertex-Pulling Spline Bending for Roads & Fences
C4+C3 / Parametric GPU (EGPGV 2024)
TOP #10 (merged with #40) — >60× less fence VRAM; zero CPU expansion.
35
Bit-Exact G-ALP / FastLanes Columnar Plant Buffers Decoded In-Register
C4+C3 / Database GPU (DaMoN 2025)
TOP #9 — 400k plants shrink 3.5–4.8× in VRAM; positions decoded at 568.5 GB/s on GPU.
36
OpenZL Format-Aware Sector Packaging + GACL-EX Lossless BCn
C3+C4+C8 / Meta OpenZL + GACL 1.2
MERGED into TOP #12 — Shrinks base map ~30% and decodes 2.4× faster than Zstd.
37
Bucketed Species-Factored 64/1024-Plant Micro-Clusters Sorted by Road s
C4+C1+C3 / Sci-Vis Compact Instancing
MERGED into TOP #9 — Key structural prerequisite for FastLanes/G-ALP compression.
38
Global Frequency-Pinned Resident Core Asset Atlas + Delta-Only Sectors
C4+C3+C8 / CDN Zipf Origin Pinning
RUNNER-UP — High practical value (cuts duplicate sector loads); complements #2 & #8.
39
Content-Addressable Cross-Sector Deduplication (FastCDC) for Cooked Blobs
C3+C4 / CDN / Backup Dedup
RUNNER-UP — Shrinks disk install ~10–20%, though core asset atlas (#38) handles most reuse.
40
GPU Compute Spline Expansion Pass (Replace 723 ms CPU Cold Build)
C4+C8 / GPU Async Compute
TOP #10 (merged with #34) — Slashes 840 ms cold build to ~125–150 ms.
41
Visibility-Interval-Equivalence Static Mega-Batching (Jaccard on [s_in, s_out])
C1+C3+C4+C8 / Compiler Block Merge
STRONG RUNNER-UP (#16) — Merges same-material co-visible props (3–6× fewer draws, <10% cull waste).
42
Procedural Foliage Instance Dropping / Density Thinning Beyond 500 m
C4+C7 / LOD Thinning
REJECTED (VISUAL CHANGE) — Changes stock foliage density/silhouette.
43
Lossless Bit-Exact BC1/3/4/5/7 GACL-EX Space-Curve GPU Compute Unshuffle
C3+C4+C8 / GACL 1.2 + bc_packed
MERGED into TOP #12 & Survey #1 — Directly upgrades known BCn byte-shuffling.
44
Procedural Spline Cross-Sections via Vulkan Work Graphs Mesh Nodes
C4+C8 / GPU Work Graphs (HPG 2024)
DEFERRED (API IMMATURE) — VK_AMDX_shader_enqueue is AMD-only beta without validation layers (V).
45
Deterministic Seed-Only Foliage Regeneration for Procedural Brush Patches
C4+C3 / Procedural Generation
CONDITIONAL / RUNNER-UP — Only lossless if ATS/ETS2 brush clusters are PRNG-generated rather than artist-placed.
46
Idle-Time Personal Hot-Corridor LSM Compaction ("Corridor Tape")
C1+C3+C5+C8 / Database LSM + PMTiles
TOP #8 — 117 ms p95 → 17–22 ms sequential stream on repeat highways.
47
Cook/Idle Pre-Swizzled Textures via Vulkan 1.4 VK_HOST_IMAGE_COPY_MEMCPY_BIT
C3+C8+C5 / Console Pre-Swizzle + Vk 1.4
RUNNER-UP — Great on UMA/Steam Deck & ReBAR PCs; CPU-bound vs DMA queue on non-ReBAR desktops (S).
48
Idle-Time Exhaustive VK_KHR_pipeline_binary Store
C3+C8 / Vulkan 1.3/1.4 Pipeline Binary
MERGED into TOP #11 — Eliminates SPIR-V startup/streaming shader hitching.
49
Idle-Time Progressive PVS Tightening Prioritized by Player Route Heat Map
C1+C3+C5+C8 / Profile-Guided Opt (PGO)
MERGED into TOP #1 — Lets base cook finish in 32 s while idle PVS refines favorite routes first.
50
Player-History Persistent Hot-Highway RAM Pre-Warming Across Sessions
C5+C8 / OS SuperFetch / CDN Warm
MERGED into TOP #12 — On 16 GB PCs, mirrors top-heat corridors into spare RAM first.
51
Idle-Time Custom OpenZL/Zstd Dictionary Training per Asset Class
C3+C4+C8 / OpenZL Offline Trainer
RUNNER-UP — Easy +5–15% extra ratio on small prop/sign/recipe chunks using OpenZL's trainer (V).
52
Two-Tier Fast-Cook (32 s) → Idle-Time Deep-Cook (Hours) Atomic Overlay
C3+C8 / Multi-Tier JIT (Tier 0 → Tier 2)
FOUNDATION — Deployment architecture carrying #1, #3, #7, #8, #14, #15 without hurting 32 s install UX.
53
Idle-Time Static Texture Atlas Repacking for Non-Wrapping Roadside Signs/Props
C3+C4+C8 / Texture Atlasing
RUNNER-UP (GUARDED) — Valid only for strictly clamped non-wrapping UVs with border padding; bindless already handles draws well.
54
Player-Hub-Ranked Speculative Pre-Cook of Cold Sectors Near Garages
C5+C4+C8 / CDN Popularity Warm
SUPERSEDED by TOP #10 & #11 — GPU spline expansion removes cold-build pain everywhere.
55
Idle-Time H-PLOC High-Quality Static Scene BVH Baking for Exact Ray PVS
C3+C8 / H-PLOC (HPG 2024)
RUNNER-UP / TOOLING — Fast 0.8–1.0 Gtri/s BVH builder (V) for baking #1/#15 or future RT queries.
56
Temporal Multi-Rate Conservative Culling Rings (4-Frame / 16-Frame)
C7+C1+C3 / Multi-Rate Control
TOP #13 — Cuts extended-distance GPU cull work 65–75% with zero pop-in.
57
Distance-Banded Epipolar-Plane Panoramic Impostors Along 1D Rail (EPI)
C1+C7+C3 / Light Field / EPI
REJECTED (VISUAL CHANGE) — Resampling/lighting/parallax mismatch vs stock shaders.
58
Static World-Space Merged Far-Vista Stock-LOD Macro-Chunks
C1+C3+C4+C7 / Exact Static Batching
MERGED into TOP #7 — Reduces far-shell draw count while preserving exact stock LOD meshes.
59
Exact Slow-Sun Toroidal Static Shadow-Map Scrolling + Dynamic Overlay
C1+C3+C7 / Flight Sim Cached Shadows
RUNNER-UP (GUARDED) — Valid only if texel-snapped and invalidated whenever sun moves ≥0.5 shadow texel; harder to keep pixel-exact than #15.
60
1D Road-Indexed Far-Mip Virtual-Page Availability Bitstream
C1+C3+C7 / OGC 3D Tiles 1.1 Implicit
MERGED into TOP #7 — Makes far-shell presence checks O(1) L1 bit-tests.
61
Distant-Ring Persistent Indirect-Draw GPU Buffers (No Rebuild >1.5 km)
C1+C3+C7+C8 / Persistent Indirect
MERGED into TOP #13 — Core execution mechanism for Ring 2 multi-rate culling.
62
Variable Rate Shading (VRS) on Distant 1:20 Scenery & Mirror Periphery
C6+C7 / Vulkan Roadmap 2026 VRS
REJECTED (VISUAL CHANGE) — 2×2 shading alters sub-pixel specular and alpha-tested foliage vs stock.
63
vmcache Fixed-VA Asset Arena with Lock-Free SIEVE Eviction
C3+C8 / vmcache (2023) + SIEVE (2024)
MERGED into TOP #2 & #12 — Zero handle indirection + lock-free scan-resistant eviction.
64
Windows 11 IORING Registered-Buffer Zero-Copy NVMe to ReBAR Staging
C8+C3 / Win11 CreateIoRing
RUNNER-UP / INFRASTRUCTURE — Low-overhead async I/O path ready for Win11 native nvmedisk.sys (secondary bench: +64.9% 4K reads (S)).
65
Spare-RAM Whole-Map Compressed Mirror Cache (Zero Runtime NVMe I/O)
C3+C8 / In-Memory DB Buffer Pool
TOP #12 — Whole 11–25 GB map (shrunk to ~7.7–17.5 GB) stays in RAM on 32–64 GB PCs.
66
Spare-Core Speculative CPU Pre-Decompression Ring into Pinned Memory
C2+C8 / Hardware Prefetching
RUNNER-UP — Easy 1-week win on 16 GB PCs that cannot hold the full RAM-mirror (#12).
67
Single-Archive PMTiles-Style Hilbert + Corridor Asset Store
C3+C1 / PMTiles v3 (2022–2026)
RUNNER-UP — Eliminates OS file-open latency and packs root index into 16 KiB (V).
68
GPU-Resident Compressed Geometry via AMD DGF / DGFS Exact-Exponent
C4+C3+C8 / AMD DGF (2024) + DGFS (2026)
CONDITIONAL / RUNNER-UP — 2.9–3.73 B/tri (V), but integer quantization & up to 12 B/tri sideband UVs (V) need pixel-diff testing.
69
Berti-Style Local-Delta Asset Prefetcher for Unplanned Free-Roam Driving
C1+C5 / Berti Prefetcher (MICRO 2022)
MERGED into TOP #6 — Measures live load latency to pick timely free-roam lead distances.
70
Idle-Time GPU VRAM Defragmentation via vkCopyImageToImage (Vk 1.4)
C8+C3 / DB Compaction + Vk 1.4 HIC
RUNNER-UP — Zero-GPU-stall VRAM defrag during pause menus on 8 GB GPUs (V).
71
Pre-Cooked Per-Road-Segment Quadrant Draw Buckets (Left/Right/Front/Rear)
C1+C3+C6 / Spatial Pre-Binning
SUPERSEDED by TOP #1 & #5 — Unified 6-view GPU cull over road-tube PVS is tighter and simpler.
72
Neural PVS Estimation (NeuralPVS, Sep 2025) for Online Culling
C1+C3 / NeuralPVS (2025)
REJECTED (VISUAL CHANGE) — Learned PVS is approximate/non-conservative and can drop visible stock triangles (V).

3. Research Survey (2022–2026), Ranked by Value to This Engine
The nineteen items below prioritize primary papers, specifications, and open-source repositories published from 2022 through December 2026 that are missing from—or measurably beat—your already-known toolkit. Two cross-cutting ecosystem checks are essential before adopting any Vulkan item: first, ⁠ash⁠ 0.38 already includes ⁠VK_EXT_host_image_copy⁠ and ⁠VK_NV_memory_decompression⁠ (⁠#779⁠, ⁠#761⁠), while the in-progress ⁠ash⁠ 0.39 milestone (⁠master⁠) adds Vulkan 1.4 core helpers, ⁠VK_EXT_device_generated_commands⁠, ⁠VK_EXT_descriptor_heap⁠, and ⁠VK_KHR_device_address_commands⁠, with ⁠VK_KHR_pipeline_binary⁠ tracked in PR ⁠#944⁠ (or via the ⁠jay-ash⁠ crates.io fork) ⁠(V)⁠; second, several newly shipped Vulkan extensions (⁠VK_EXT_device_generated_commands⁠ and ⁠VK_EXT_descriptor_heap⁠) have reported vendor-specific driver regressions requiring runtime quirk gating ⁠(S)⁠. [1][2][3][4]
The three largest verified quantitative speedups in 2023–2026 come from database compression and systems caching rather than game-engine papers—specifically GPU-native columnar float decoding (⁠G-ALP⁠), format-aware lossless CPU decompression (⁠OpenZL v0.3.0⁠), and lock-free multi-threaded cache eviction (⁠S3-FIFO⁠ / ⁠SIEVE⁠).
Rank
Work & Primary Link
Date
What It Does
Published Numbers
License & GPLv3 Fit
Requirements
Application to This Engine (vs. Known Baseline)
1
Microsoft DirectStorage 1.4 + GACL 1.2 (DirectX Blog, GACL GitHub, DS GitHub)
Dec 1, 2026 GA (Mar 11, 2026 preview) (V)
Adds Zstd CPU/GPU decompression to DirectStorage alongside GACL's BC1–BC7 texture conditioning, including lossless 16 KiB Z-order space-curve shuffling, duplicate-block removal, index prediction (EX transforms), and standalone HLSL unshuffle shaders usable outside DirectStorage (V).
Microsoft reports lossless Shuffle cuts size up to 10% vs Zstd alone (256 KB window clamp (V)); GACL repo reports per-format EX unshuffle shaders on RTX 5080 run in 0.57–0.86× unified time for BC4 EX, 0.8–1.0× other EX, 0.75–1.0× headerless, 0.98× BC7 Join (V). (Lossy BLER up to 50% at ≥40 dB PSNR—skip for stock-exact rule (V).)
MIT (GACL & DS GitHub repos; GPLv3 compatible); DStorage.dll binary is proprietary—compile MIT GACL HLSL shaders to SPIR-V directly (V). Note: DS repo README still flags its Zstd GPU shader as under active dev (V).
DXC compile of HLSL to SPIR-V; Vulkan 1.3 compute; 256 KB chunking; AMD RX 9000 users need latest driver (press cites Adrenalin ≥26.11.2 (S)).
Beats your known "Zstd + BCn byte shuffling": adds lossless BC7 Split/EX, Z-order micro-tiling, and index prediction decoded asynchronously on Vulkan compute (Idea #12).
2
Meta OpenZL v0.3.0 (GitHub, Releases, Meta Blog, Paper)
Oct 6, 2025 v0.1; Sep 28, 2026 v0.3.0 (V)
Format-aware lossless compression DAG framework with a self-describing wire format, one universal C decoder, offline graph trainer, PivCo Huffman native LZ engine, and a v0.3.0 Compression Transformer that builds numeric codec graphs automatically (V).
Meta release benchmarks: Native LZ v0.3.0 decodes at 3,062 MB/s (2.73× ratio, +144% faster than Zstd L1 64 KB at 1,254 MB/s, 2.74×); Compression Transformer averages 35% better ratio than zstd -19 across 868 numeric stream families (34,737 files, 17.9 GB) (V).
BSD (GPLv3 compatible; exact 2- vs 3-clause text noted in Section 4) (V).
C11/C++17 (clang-cl recommended on Windows), CMake ≥3.20.2, pin release tags while format evolves (V).
Beats your known Zstd on structured non-texture sector data (instances, splines, PVS tables, indices): shrinks 11–25 GB cook size and cuts RAM-to-decode time >2× (Idea #12).
3
FastLanes (VLDB 2023/2025) & G-ALP (DaMoN 2025) (FastLanes GitHub, VLDB 2023, VLDB 2025, G-ALP PDF)
May 2023 – Jul 2025 (V)
1,024-value Unified Transposed Layout enabling scalar auto-vectorized CPU decoding and single-value-per-thread lossless GPU float/int decompression (G-ALP) with data-parallel exception patching (V).
CPU: >100B ints/s (>40 vals/cycle); 44× faster decode & 414× faster random single-row access than Parquet+Zstd (V). GPU G-ALP (RTX 4070 Ti Super): float32 463.5 GB/s decode / 568.5 GB/s filter (CR 1.41×, 72.4× faster than nv-Zstd); float64 321.3 / 504.3 GB/s (CR 3.25×) (V).
FastLanes & ALP MIT (GPLv3 compatible, includes Rust fls-rs bindings (V)); FastLanesGpu-Damon2025 repo license unverified (ideas only; implement clean-room from CC-BY-4.0 paper (V)).
1,024-element columnar batches; Vulkan 1.3 compute shaders.
Powers Idea #9: keep 400,000 plant transforms/sector compressed losslessly in VRAM and decode (x, y, z) in GPU registers during culling.
4
PVS Generation with the Disocclusion Buffer (SIGGRAPH Asia 2025) & Trim Regions (SIGGRAPH 2023) (TU Graz 2025, TU Wien 2023)
Aug 2023 & Dec 14, 2025 (V)
Replaces sequential front-to-back from-region occlusion propagation with order-independent parallel GPU disocclusion computation on a sparse quantized-depth layered scene representation (V).
Trim Regions runs at 60 Hz on realistic game scenes with millions of triangles (V); Disocclusion Buffer runs >6× faster than prior SOTA PVS generation at comparable accuracy with wider camera motion (V).
No public code verified (ideas only).
Standard GPU raster/compute shaders; no ray-tracing hardware required (V).
Makes offline/idle baking of continent-scale 1D road-tube PVS intervals (Idea #1) practical on consumer GPUs without taking days.
5
SIEVE (NSDI 2024) & S3-FIFO (SOSP 2023) (SIEVE Site, SIEVE Rust, S3-FIFO Site, S3-FIFO Paper)
Oct 2023 (S3-FIFO); Apr 2024 (SIEVE); Nov 2026 crate (V)
Scan-resistant, lock-free-hit cache eviction: SIEVE uses 1 queue, 1 hand, and 1 bit/item without moving survivors on hits; S3-FIFO uses a 10% Small probationary FIFO + 90% Main + Ghost FIFO to eject one-hit wonders fast (V).
S3-FIFO (6,594 traces): up to 72% lower miss ratio than LRU, up to 46% less cache at equal 10% miss ratio, 28M vs 6M ops/s at 16 threads (6× in Cachelib) (V). SIEVE (1,559 traces, 247B reqs): beats all prior SOTA on >45% of traces, 13–18% fewer misses than LRU (Zipf α=1), 16 LOC in lru-rs (V). 
NSDI24-SIEVE Apache-2.0; rust-sieve-cache & senba-cache MIT (GPLv3 compatible) (V).
Pure Rust CPU code (~20 lines); zero GPU/OS dependencies.
Replaces LRU in free-roam/unrouted fallback caches (Idea #2), partial-RAM mirrors (Idea #12), and speculative junction probation queues (Idea #6).
6
Vulkan 1.4 VK_EXT_host_image_copy & VK_KHR_pipeline_binary (Vulkan 1.4 Press, HIC Blog, Pipeline Binary Proposal, ash Milestone #2)
Aug 2024 (pipeline_binary); Jan 2025 (Vk 1.4 SDK); 2026 drivers (V)
VK_KHR_pipeline_binary retrieves/loads raw per-pipeline machine code bypassing opaque VkPipelineCache; Host Image Copy writes pre-swizzled textures via CPU memcpy (VK_HOST_IMAGE_COPY_MEMCPY_BIT, keyed by optimalTilingLayoutUUID) and defragments VRAM via vkCopyImageToImage (V).
HIC removes staging buffer copies (halves peak upload memory, removes GPU transfer-queue stalls on UMA/ReBAR (V)); pipeline_binary removes SPIR-V recompile hitches (V).
Khronos specs / MIT or Apache-2.0 headers (since Jun 2026 (V)); ash MIT/Apache-2.0.
VK_EXT_host_image_copy works today on Vulkan 1.3 in ash 0.38; pipeline_binary needs Device::load_with, ash 0.39, or jay-ash (V). ReBAR needed for large desktop HIC (S).
VK_KHR_pipeline_binary powers sub-0.5 s save snapshots (Idea #11); HIC MEMCPY speeds Steam Deck/UMA texture streaming and enables zero-stall VRAM defrag (#70).
7
VK_KHR_device_address_commands, VK_EXT_descriptor_heap, & VK_EXT_device_generated_commands (DGC Proposal, Descriptor Heap, Granite Blog, BDA Commands)
Sep 2024 (DGC); Jan 2026 (Heap); Mar 2026 (BDA Cmds) (V)
Device-side shader/pipeline/draw generation (DGC), direct VkDeviceAddress indirect/draw commands (no VkBuffer handle plumbing), and unified ~1M-resource + 4K-sampler portable heaps replacing VkDescriptorSetLayout/VkPipelineLayout (V).
Granite developer blog (Mar 2026) reports Descriptor Heap writes 4,096 real 32B descriptors in 11 µs vs 17.6 µs legacy and cuts micro-bind tests 693–726 ns → 389–405 ns (S/V). Caution: NVIDIA forum users reported DGC slowdowns (15 ms → 90 ms; compute DGC → ~170 ms) (S), and VideoCardz reported DXVK 3.2 disabled Descriptor Heap on AMD Windows (S).
Open Vulkan specs; already merged in ash master for 0.39 (V).
Recent drivers (NVIDIA 553.19+ DGC, 595.92+ BDA Cmds, 610+ Heap; Intel ANV Mesa 26.2+) (V).
Updates your known indirect/descriptor-heap baseline: adopt VK_KHR_device_address_commands; gate Descriptor Heap & DGC behind vendor quirk checks and benchmark DGC against vkCmdDrawIndexedIndirectCount.
8
Fast Rendering of Parametric Objects with Adaptive LOD (EGPGV 2024 / IEEE TVCG 2026) (GitHub, EGPGV 2024, TVCG 2026 PDF)
May 2024 (EGPGV); Dec 2025 / Jul 2026 (TVCG) (V)
Evaluates parametrically defined curves and surfaces dynamically on the GPU via compute-driven adaptive subdivision and hardware tessellation or point rasterization with near-zero geometry storage (V).
98–349 FPS on an RTX 3070 (1440×1440 or 1080p 4×SSAA+8×MSAA; e.g., 358k opaque fiber curves) with virtually zero geometry storage and no CPU preprocessing (demo pre-allocates ~3 GB scratch buffers) (V).
MIT (GPLv3 compatible) (V).
Vulkan 1.3/1.4 compute + tessellation/vertex pipelines (V).
Directly informs Idea #10: eliminates your 723 ms CPU cold-build penalty by bending stock road/fence Bezier recipes directly on the GPU.
9
AMD DGF (HPG 2024) & DGF SuperCompression (DGFS, May 2026) (DGF Page, HPG 2024 PDF, DGFS Blog, RX 7900 XT Blog)
Jul 2024 (HPG); May 7, 2026 (SDK v1.2 DGFS) (V)
Block-based 128-byte meshlet compression (≤64 verts/tris on a 24-bit global signed integer grid); DGFS deduplicates boundary vertices to shrink disk size and decodes to either DGF blocks or standard meshlets (V).
HPG 2024 paper: 2.9–3.73 B/tri (Reef Crab 2.9, Powerplant 3.05, Bicycle 3.73 (V)). AMD's Feb 2025 blog reports 12.7M-tri mesh: 271 MB → 41.3 MB (3.39 B/tri, encode 5.14 s, 1.33 ms on RX 7900 XT (V)). DGFS cuts GDeflate-compressed size 18.6–22.2% and decodes 10M tris to meshlets in 0.15 s on 1 Ryzen 9 7950X core (V). Caveat: sideband vertex attributes add up to 12 B/tri (V).
License unverified (LICENSE.md exists on GitHub but text could not be read; ideas only until inspected for GPLv3 compatibility) (V).
Vulkan compute/mesh decode today; provisional AMD+Samsung Vulkan extension for future hardware (V).
Beats your known meshoptimizer/cluster LOD for geometry storage density—worth benchmarking on your few thousand repeated models once LICENSE.md and 16-bit integer grid pixel-parity are verified.
10
VK_EXT_memory_decompression (Oct 2025), AMD Brotli-G v1.1 (2024), & bc_packed (2026) (Vk Proposal, Brotli-G GitHub, Brotli-G BCn Blog, bc_packed GitHub)
Jan–May 2024 (Brotli-G); Oct 2025 (Vk EXT); ~Oct 2026 (bc_packed) (V)
Cross-vendor Vulkan GPU GDeflate (VK_EXT_memory_decompression, ≤64 KiB regions), GPU-parallel Brotli with lossless BC1–BC5 pre-conditioning (Brotli-G), and byte-exact 64-tile Rice-Golomb + endpoint-dictionary GPU BC1/4/5 compression (bc_packed) (V).
AMD reports Brotli-G v1.1 BC1–BC5 pre-conditioning adds +10–15% avg (up to +20%) ratio (V). bc_packed (single-author project) reports lossless 1.49:1 BC1 at 15,300 MiB/s GPU (M5 Pro) / 11,850 MiB/s (M2 Max), 1.36:1 BC4 at 14,540 MiB/s, 4.44:1 BC3 (CPU, 2-image suite), 1.10:1 BC5 at 7,868 MiB/s (V).
Brotli-G MIT/BCP-78 (V); bc_packed Zlib (V) (both GPLv3 compatible); Vulkan EXT open.
Vulkan 1.2+ BDA (EXT); porting bc_packed Metal kernel (single .c/.h) to SPIR-V compute (no desktop NVIDIA/AMD benchmarks yet) (V).
Beats your known Windows/D3D12-only DirectStorage GDeflate: gives portable cross-vendor Windows + Linux/Steam Deck GPU lossless BCn decompression.
11
PMTiles v3 & OGC 3D Tiles 1.1 Implicit Tiling (PMTiles Spec, Compression Blog, OGC 3D Tiles 1.1)
Aug 2022–2026 (PMTiles v3.3); Jan 12, 2023 (3D Tiles 1.1) (V)
PMTiles v3 packs massive tile pyramids into one static archive using Hilbert TileIDs, RLE, delta + columnar transpose, and a ≤16 KiB root index; 3D Tiles 1.1 replaces huge JSON manifests with Morton-ordered binary availability bitstreams (V).
Protomaps reports PMTiles v3 shrinks a 357.9M-tile global directory from 981.2 MB raw → 91.6 MB (9.3%, 3.3× smaller than gzip) (V). Secondary industry blog estimates 3D Tiles 1.1 cuts 200k-tile manifest loads from 5–10 s to ~0 ms (S).
PMTiles spec Public Domain, reference code BSD 3-Clause; OGC standard open (GPLv3 compatible) (V).
~200 lines of pure Rust binary parsing.
Ideal container for our cooked map archive & Corridor Tapes (Idea #8) plus O(1) Far-Vista Shell presence bitstreams (Idea #7).
12
Windows 11 CreateIoRing & Native NVMe Stack (nvmedisk.sys) (MSDN BuildIoRingReadFile, Tom's Hardware Bench, Igor's Lab)
2022+ (IoRing); Mar 2026 (nvmedisk.sys preview) (V/S)
Batched user/kernel ring-buffer async file reads with pre-registered buffers (CreateIoRing), paired with Microsoft's new Windows 11 25H2 native NVMe driver replacing the legacy SCSI translation stack (V/S).
StorageReview benchmarks (reported by Tom's Hardware) show nvmedisk.sys delivers +64.89% 4K random reads, +22.71% 64K random reads, -38.46% 4K latency, and -7.78% to -12% CPU on sequential reads (S). (Opt-in preview; Microsoft blocked unofficial consumer registry hacks (S).)
Win32 OS API (windows-sys MIT/Apache-2.0, GPLv3 compatible).
Windows 11 22H2+ (Linux uses io_uring later).
Stacks atop your measured 281,000 4 KB reads/s (1.07 GiB/s) to cut syscall overhead now and automatically inherit random IOPS gains when Microsoft enables nvmedisk.sys by default.
13
Triangel (ISCA 2024) & Berti (MICRO 2022) Hardware Prefetchers (Triangel arXiv, Berti PDF)
Oct 2022 (Berti); Jun 2024 (Triangel) (V)
Berti measures actual fetch latency to prefetch only timely high-coverage local deltas; Triangel uses History Samplers, Metadata Reuse Buffers, and a Set-Dueller to gate high-degree temporal prefetching and dynamically size metadata vs. cache (V).
Triangel: +26.4% geomean speedup over stride baseline with only +10% memory traffic (vs Triage deg-4: +14.2% speedup at +43.8% traffic) (V). Berti: almost 90% accuracy, +8.5% average speedup over IP-stride (+3.5% vs IPCP), -33.6% energy in 2.55 KB (V).
Triangel MIT cited in secondary table (S); Berti academic artifact (ideas only; reimplement ~150 lines clean-room in Rust).
Pure CPU scheduler logic in Rust.
Supplies the latency-calibrated lead distance (Berti) and confidence-gated multi-exit throttling (Triangel) for Idea #6 (free-roam & junction speculation).
14
Baleen: ML Admission & Prefetching for Flash Caches (FAST 2024) (USENIX Paper, BCacheSim GitHub)
Feb 2024 (V)
Episode-based flash cache model that jointly optimizes admission, prefetching, and dead-time eviction under a strict SSD write-endurance budget (V).
Across 7 Meta traces: -12% to -16% Peak Disk-head Time, -17% TCO, -14% IO miss rate, 55% smaller cache at equal Peak DT vs RejectX; episode analysis shows early dead-time eviction can cut mean DT up to 11% (V).
BCacheSim Apache-2.0 (GPLv3 compatible) (V).
Pure Rust admission controller.
Governs SSD write-rate caps for idle Corridor Tape compaction (Idea #8) and supports Belady post-mirror dead-time eviction (Idea #2).
15
vmcache (SIGMOD 2023) & cache_ext (SOSP 2025) (vmcache GitHub, vmcache PDF, cache_ext PDF)
Jun 2023 (vmcache); Oct 2025 (cache_ext); May 2026 (vmcache_n) (V)
vmcache assigns every disk page a fixed virtual memory address while keeping eviction/I/O in user space (zero hash-table lookups); cache_ext lets applications inject custom eBPF Linux page-cache eviction policies (V).
vmcache: ~90M lookups/s in-memory; exmap boosts page-table ops ~190× vs madvise (standard Linux spends 79% CPU in TLB shootdowns) (V). cache_ext: up to +70% throughput & -58% P99 latency with app-informed eviction (V).
vmcache MIT (GPLv3 compatible) (V); cache_ext requires custom Linux 6.6.8 kernel (ideas only) (V).
64-bit VirtualAlloc (Win11) / mmap (Linux) VA reservation.
Underpins Idea #12's fixed-VA whole-map RAM mirror and explains why managing your own read-only user-space arena beats relying on default OS LRU page cache.
16
H-PLOC: Hierarchical Parallel Locally-Ordered Clustering BVH (HPG 2024) (Paper PDF, MIT Slang Gist)
Jul 2024 (V)
Single-pass wave-level GPU BVH builder combining LBVH speed with PLOC++ SAH quality via hierarchical locally-ordered merging (V).
0.8–1.0 billion tris/s (1.1 ms for 0.5M instances, 2.2 ms for 1.0M); 1.6–4.4× faster binary build and up to 1.8× faster total build than PLOC++, only ~15% slower than LBVH at 1.04–1.12× PRBVH SAH cost (V).
Independent Slang compute code MIT (GPLv3 compatible) (V).
Vulkan 1.3 compute + subgroup ops + parallel radix sort.
Builds tight GPU culling trees for 400,000+ sector instances in <1 ms on load, or bakes continent-wide BVHs for idle exact ray-verified PVS/shadow baking (Ideas #1, #15).
17
UltraMeshRenderer (SIGGRAPH 2025) & LidarScout (HPG 2025) (UltraMeshRenderer, LidarScout GitHub, TU Wien Data)
Jul–Sep 2025 (V)
UltraMeshRenderer manages GPU out-of-core mesh pools via parallel in-place GPU allocation; LidarScout renders multi-TB compressed point clouds directly from NVMe chunk headers while retaining coarse height proxies after unloading detail (V).
UltraMeshRenderer: real-time billions of triangles (V); LidarScout: instant out-of-core exploration of 262B points / 2.4 TB compressed LAZ with zero preprocessing (V).
LidarScout MIT (CUDA/C++; ideas transferable, GPLv3 compatible) (V); UltraMeshRenderer unverified (ideas only).
GPU compute slot allocator; NVMe random reads.
LidarScout's "retain coarse proxy on unload" directly reinforces Idea #7 (Far-Vista Shells); UltraMeshRenderer's in-place GPU pool management prevents fragmentation on 8 GB GPUs.
18
Driving-Simulator Mirror Rendering Survey (VHCD 2023) & Multi-Viewer Surface Sharing (HPG 2023 / SA 2025) (VHCD Mirrors, Surface Light Cones, Sparse OSC SA 2025)
Mar 2023 – Dec 2025 (V)
VHCD documents outdoor multi-mirror bottlenecks (SceneCapture2D vs cube, wider capture FOV, VR eye-tracked mirror foveation); Surface Light Cones & Sparse On-Surface Caches decouple direct lighting/shading across multiple viewers (V).
Surface Light Cones: 2–3× faster than random sampling (1.5–2× vs reservoir sampling) (V); Sparse OSC VBuffer 4 B/pixel (8 MB) (V).
Academic papers (ideas only).
Multi-view raster/visibility pipeline.
Confirms driving simulators still brute-force per-mirror passes (leaving headroom for Ideas #4 & #5); VR eye-tracked mirror throttling is rejected for desktop stock parity, while OSC concepts are future-relevant if lighting ever expands beyond stock.
19
GPU Work Graphs with Mesh Nodes (HPG 2024 / SIGGRAPH 2025) & Linux MGLRU (2022–2026) (Work Graphs Course, Vulkan Mesh Nodes, LWN MGLRU 2026, Linux 7.2 MGLRU)
Jul 2024 – Jul 2026 (V/S)
Work Graphs Mesh Nodes let GPU compute dynamically emit and coalesce mesh-shader draws without pre-allocating worst-case buffers; MGLRU replaces Linux's classic 2-list page cache with multi-generational scanning (V).
Work Graphs DrawAssetCoalescer (≤256 records) qualitatively eliminates overview draw-call explosion (V); MGLRU v14 patches showed +5.24% to +25.97% MariaDB TPM (V), and a blog reported >100% gain on slow-IO MongoDB in Linux 7.2 (S) (though LWN Mar 2026 noted upstream maintenance debate (S)).
Specs/experimental drivers; Linux kernel GPL-2.0 (watchlist / design guidance only).
VK_AMDX_shader_enqueue is AMD-only beta with no validation layers (V).
Do not ship VK_AMDX_shader_enqueue today, but keep GPU spline/plant expansion decoupled into producer → coalescer → draw stages for future VK_KHR_shader_enqueue; for your later Linux/Steam Deck port, manage your own user-space buffer pool (vmcache + SIEVE) rather than trusting OS MGLRU defaults.

Two notable 2025–2026 papers were also evaluated and intentionally excluded from adoption: Amulet (Künzel et al., Aug 2026, ⁠arXiv:2608.10423⁠, non-neural multi-frame extrapolation via sparse layered caches ⁠(V/S)⁠) and NeuralPVS (Wang et al., Sep 2025, ⁠arXiv:2509.24677⁠, learned neural PVS estimation ⁠(V)⁠), because frame extrapolation and non-conservative neural visibility cannot preserve exact stock pixels. [1][2][3][4][5]
4. What we could not verify
Every item below rests on a secondary source ⁠(S)⁠, an incomplete primary excerpt, a user-provided measurement, or modeled engineering arithmetic ⁠(U)⁠ rather than direct verification of a complete primary document on December 5, 2026:

1. https://devblogs.microsoft.com/directx/directstorage-1-4-and-the-game-asset-conditioning-library-1-2-are-now-available/ (DirectStorage 1.4 and the Game Asset Conditioning Library 1.2 are)
2. https://docs.vulkan.org/features/latest/features/proposals/VK_KHR_pipeline_binary.html (VK_KHR_pipeline_binary :: Vulkan Documentation Project)
3. https://github.com/meta/openzl/releases (Releases · meta/openzl - GitHub)
4. https://protomaps.com/blog/pmtiles-v3-layout-compression/ (PMTiles version 3: Disk Layout and Compressed Directories)
5. https://swyvl.io/blog/3d-tiles-1-1-whats-new/ (3D Tiles 1.1: What's New for Surveyors - Swyvl)
6. https://fis.uni-stuttgart.de/converis/portal/detail/Publication/55599480;jsessionid=aOrhE9GHCteGolCQRloEY_XDpYfZUBSe7GRmn7gq.fis-app-prod?lang=de_DE (Potentially Visible Set Generation with the Disocclusion Buffer)
7. https://s3fifo.com/ (Home - S3-FIFO: Simple, scalable and efficient caching)
8. https://www.usenix.org/system/files/fast24-wong.pdf (Baleen: ML Admission & Prefetching for Flash Caches - USENIX)
9. https://azimafroozeh.org/assets/papers/g-alp.pdf (G-ALP: Rethinking Light-weight Encodings for GPUs - Azim Afroozeh)
10. https://devblogs.microsoft.com/directx/directstorage-1-4-and-the-game-asset-conditioning-library-1-2-are-now-available/ (DirectStorage 1.4 and the Game Asset Conditioning Library 1.2 are)
11. https://github.com/meta/openzl/releases (Releases · meta/openzl - GitHub)
12. https://github.com/microsoft/Game-Asset-Conditioning-Library/blob/main/Shaders/Shuffle/readme.md (Game-Asset-Conditioning-Library/Shaders/Shuffle/readme.md at main)
13. https://gpuopen.com/learn/introducing-amd-dgf-supercompression/ (Introducing AMD DGF SuperCompression - AMD GPUOpen)


---

## Addendum: parts missing from the pasted text

Recovered 2026-12-05 from the shared page, https://share.gemini.google/L1nRe0cj3z7Y. The page also has the
tables in their original layout.

### Formula missing from idea 3 (mip ceiling)

At 4K (2160 rows) and 60° vertical FOV, one screen pixel subtends θ_px = (π/3) / 2160 = 0.0004848 rad.
For a placement with texel density ρ (texels per meter) at minimum road distance d_min:

    mip_floor = max(0, floor(log2(ρ · d_min · θ_px)) − 1)

### Section 4: What we could not verify (full text)

- **User-supplied engine and stock baselines (U).** Stock ATS/ETS2 frame rates (149–451 FPS across 11 spots), stock save load times (25–36 s), engine dense medium-step GPU time (~0.5 ms), sector sizes (4 km, 86 MB max), cached/cold load latencies (117 ms p95 / 840 ms cold), 400,000 plants/sector, 32 s / 11–25 GB cook output, 16× job scaling, and 281,000 4 KB IOPS come solely from your project brief; all derived arithmetic in Section 1 depends directly on those measurements.
- **All Part B modeled gain assumptions (U).** Continental road length (~8,000 km in-engine), average cluster count (~2,063/sector), hilly/urban road-tube PVS culling ratios (50–75%), LRU dead-trailing occupancy (40–50%), net sector-wide mip-ceiling VRAM savings (15–30%), trailer mirror occlusion coverage (25–45%), 5-mirror GPU baseline cost (0.75–1.50 ms), Far-Vista Shell compressed byte size (~1.5–2.5 MB/sector), Near-Ribbon 4 km tape size (~25 MB), FastLanes/G-ALP real-world plant compression ratio (3.5×–4.8×), and dead road-unreachable geometry percentages (25–40%) are engineering estimates requiring the 2-to-5-day decisive experiments under each idea before committing build weeks.
- **Windows 11 native NVMe driver (nvmedisk.sys) benchmarks (S).** The +64.89% 4K random read, +22.71% 64K random read, -38.46% 4K latency, and -7.78% to -12% CPU figures come from secondary press reporting (Tom's Hardware citing StorageReview, March 9, 2026; Igor's Lab; PC Gamer; Windows Central), not a primary Microsoft benchmark publication.
- **DirectStorage 1.4 / GACL 1.2 GPU Zstd throughput, BLER baseline, and RX 9000 driver version (V/S).** Microsoft's December 1, 2026 primary blog reports "up to 10%" lossless shuffle and "up to 50%" lossy BLER at ≥40 dB PSNR without publishing absolute GB/s GPU Zstd decode throughput or specifying the texture corpus baseline; the specific AMD fix version (Adrenalin 26.11.2) and some CPU-fallback details come from secondary coverage (Tom's Hardware, TweakTown, WindowsForum).
- **VK_EXT_device_generated_commands and VK_EXT_descriptor_heap real-world driver pitfalls (S).** The NVIDIA DGC slowdowns (15 ms → 90 ms; compute DGC → ~170 ms) come from a developer forum report (Feb 2025), DXVK 3.2 disabling VK_EXT_descriptor_heap on AMD Windows drivers comes from VideoCardz, and Granite's March 29, 2026 microbenchmark timings (11 µs vs 17.6 µs; 389–405 ns vs 693–726 ns) were verified from a blog search excerpt without the tested GPU model visible in the fetched full text.
- **AMD DGF-SDK exact LICENSE.md text and HPG 2024 Section 5 render tables (V/U).** Although GPUOpen-LibrariesAndSDKs/DGF-SDK contains a LICENSE.md file and AMD's February 2025 GPUOpen blog reports RX 7900 XT frame times (0.26–1.33 ms), we could not inspect the raw text of LICENSE.md or Section 5 of the HPG 2024 PDF—do not reuse DGF-SDK source code until LICENSE.md is confirmed GPLv3-compatible.
- **G-ALP (cwida/FastLanesGpu-Damon2025) repository license (U).** While cwida/FastLanes and cwida/ALP are verified MIT and the DaMoN 2025 paper is CC-BY-4.0, no license file was readable in cwida/FastLanesGpu-Damon2025—treat that CUDA repo as ideas-only and write clean-room SPIR-V compute kernels from the paper.
- **Meta OpenZL exact BSD clause variant (V/S).** Upstream meta/openzl states "BSD licensed", and third-party bindings cite BSD-3-Clause, but we did not inspect the raw meta/openzl/LICENSE file text directly to distinguish 2-clause vs. 3-clause BSD (both are GPLv3-compatible).
- **Brotli-G GPU decompression throughput (GB/s) (U).** Primary GPUOpen docs and GitHub confirm MIT/BCP-78 licensing and +10–20% BC1–BC5 pre-conditioning ratio gains, but no primary GB/s GPU decompression benchmark comparing Brotli-G against GDeflate or Zstd was published in the accessed docs.
- **Unavailable full PDFs / paywalled papers (V: abstract/metadata only).** For Disocclusion Buffer (SIGGRAPH Asia 2025), Trim Regions (SIGGRAPH 2023), UltraMeshRenderer (ACM TOG 2025), Amulet (arXiv:2608.10423, Aug 2026), and Real-Time Procedural Generation with GPU Work Graphs (HPG 2024 preprint), full paper tables/code links were inaccessible or behind paywalls; claims are strictly restricted to what appeared in verified abstracts, university repository entries, SIGGRAPH schedules, or course slides.
- **Academic artifact repository licenses (S/U).** Triangel's MIT license was verified only from a secondary HPCA 2026 citation table rather than SamAinsworth/gem5-triangel/LICENSE; Berti (casper-iitb/Berti-MICRO2022) and FastMVR (cg-tuwien/FastMVR) had no license visible in their README excerpts—treat all three as ideas-only and implement clean-room in Rust.
- **Stock ATS/ETS2 Prism3D internals and TruckLib (S).** Community observations on ETS2/ATS r_mirror_view_distance city FPS drops (up to 40%), 5-mirror draw costs, and SCS Bezier road/sector structures come from player forums, tuning guides, and reverse-engineered tooling (TruckLib, map format v907), not SCS Software primary engineering docs. Note also that TruckLib is licensed GPL-2.0 (potentially GPL-2.0-only, which is incompatible with GPLv3 unless explicitly GPL-2.0-or-later)—do not reuse TruckLib code.
- **Linux MGLRU 7.2 performance and upstream status (S).** Both the >100% slow-IO MongoDB gain in Linux 7.2 and the March 2026 LSFMM+BPF debate over MGLRU maintenance rest on secondary/editorial reporting (Alessandro Miliucci blog; LWN).
- **Scope of prior-art novelty verdicts (U).** Every "new as far as we can find" verdict reflects targeted searches across graphics/systems conferences (SIGGRAPH, HPG, I3D, Eurographics, SOSP, NSDI, FAST, VLDB, SIGMOD, ISCA, MICRO), developer blogs, and Google Patents on December 5, 2026—not a formal patent-clearance search or inspection of closed-source proprietary simulators or unreleased SCS Software source code.
