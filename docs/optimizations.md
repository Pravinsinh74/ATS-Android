# What made it faster, and what did not

This page lists the performance techniques Open Truck Sim has measured on real American Truck Simulator (ATS) and Euro Truck Simulator 2 (ETS2) content. It is written for SCS engineers, modders and people writing other engines.

Every row was measured on one PC: an NVIDIA RTX 4090 (24 GB) and an AMD Ryzen 9 9950X3D2 (16 cores, 32 threads) with 254 GB of RAM on Windows 11, at 1920x1080 ([bench.md](bench.md)). Each number names the document it comes from. Most numbers compare this engine before a change with this engine after it. Only the next section compares against the stock game.

To reproduce a row, build the engine ([README](../README.md#build-and-run)) and run a scripted drive with the reports on:

```
ots play --spot barstow --script --hidden --mute --thread-report --vram-report
ots play --city los_angeles --script --hidden --mute --thread-report --vram-report
```

Switches the source documents use for old-against-new pairs: `WTS_NO_SPARSE=1` (whole mesh buffers), `--no-overlap` (old frame order), `--workers N` (job pool size), `--view 0 --size 320x180` (lowest GPU cost), `ots fly --gpu-bend` (bend curves on the GPU), and `WTS_STATS=1` (triangle and draw counts).

Terms used below:

- **Sector**: one 4 km square of the game's map. The engine loads and drops the world one sector at a time.
- **View step**: the engine's view-distance setting. Step 2 is medium and is the setting for every number here unless a row says otherwise.
- **Gate route**: a 49 km test route near Barstow, California, that crosses 46 sectors.
- **Under load**: other jobs were using the PC's CPU or GPU during the run. Those timings are less exact, and a rerun on a quiet PC is owed.

## Where we stand against stock

Two direct comparisons with the stock game exist as of 2026-12-06. Both are from [perf-round-1.md](perf-round-1.md), at the Los Angeles start pose, 35 s each.

| | Stock ATS | Open Truck Sim |
|---|---|---|
| Mean frame time | 3.11 ms (322 fps) | 4.21 ms (238 fps) |
| Start-up | 23.5 s of loading | 5.2 s to drawn and solid |

- **Frame time: stock is faster at this pose.** Ours takes 35% longer per frame. Our GPU time alone is 3.53 ms, more than stock's whole frame.
- Limits of that pair: one run each. Stock ran at the quality the game picked for itself, which on this PC has meant render scaling below 100%, while ours rendered at 100%. Stock stood still, and ours drove with traffic. A run at matched settings is owed.
- **Start-up: ours is shorter.** The two end points differ, and stock's time includes loading the player profile.
- Our worst frame in that run was 136.8 ms, one long frame near the start. The stock figure (7.80 ms) is an average over blocks of frames and cannot be compared with it.

Nothing on this page claims a frame-rate win over the stock game.

## What helped most

Ranked by measured effect. "Before and after" means this engine without and with the technique.

| # | Technique | What it does | Measured effect | Measured against | Source | Code |
|---|---|---|---|---|---|---|
| 1 | Store curve geometry as recipes | Roads, fences and guardrails are kept as a straight piece plus the curve to bend it along. The bent mesh is built when needed. | Largest sector package 1,128 MiB to 86 MiB. Gate route cache 12 GiB to 2 GiB. Cold sector build (95th percentile) 8.6 s to 0.84 s. | Before and after | [ledger](research/README.md) | [bent.rs](../crates/wts-world/src/bent.rs) |
| 2 | Bend curve geometry on the GPU | The vertex stage bends the straight piece, so the CPU never builds or stores the bent mesh. | Decode per sector 861 ms to 37 ms. Peak RAM 15.5 GB to 11.9 GB. Mesh arrays 4,625 MiB to 1,220 MiB. Cost: GPU median 0.79 ms to 1.08 ms. Positions within 0.22 mm of the CPU path. | CPU bending in the same build. One pair, view step 0, under load. Still behind a flag. | [bench-gpu-bend.md](bench-gpu-bend.md) | [bent_gpu.rs](../crates/wts-world/src/bent_gpu.rs) |
| 3 | Sparse mesh buffers | The big vertex and index arrays reserve address range only. Memory is bound in 32 MiB pages where meshes sit. | Video memory 9,664 MiB to 5,491 MiB at Barstow and 9,091 MiB to 6,390 MiB at Los Angeles. Frame time unchanged (old 2.97, 2.75, 2.64 ms; new 2.52, 2.77, 2.54 ms). | Old and new back to back in one job. `WTS_NO_SPARSE=1` selects the old path. | [vram.md](vram.md) | [sparse.rs](../crates/wts-render/src/sparse.rs) |
| 4 | Loading on every core | Sector decode, collision shapes and ground build run as jobs on all workers. | Barstow world load 11.2 s on 1 worker, 3.1 s on 4, 1.95 s on 8, 1.71 s on 31. | Same build, `--workers N` | [threads.md](threads.md) | [lib.rs](../crates/wts-jobs/src/lib.rs) |
| 5 | Ground collision in tiles | One sector's ground is a grid of 250 m tiles, each with its own triangle tree, built in parallel. | One sector's ground 6.6 s to 1.3 s. Los Angeles start-up 6.91 s to between 3.99 and 4.61 s. Barstow gained 0.5 to 0.7 s. | Before and after, alternating runs, other builds running | [threads.md](threads.md) | [collision.rs](../crates/wts-drive/src/collision.rs) |
| 6 | Collision shapes built in parallel | Each mesh's obstacle shapes are made on the workers and placed in the stored order, so the bytes match the one-thread result. | Los Angeles sector 8,258 ms to 770 ms, same bytes. | One thread against 31 workers | [threads.md](threads.md) | [collide.rs](../crates/wts-world/src/collide.rs) |
| 7 | Group small files into one read | Thousands of small material blobs are packed together and read in a few requests. | Materials 3,717 reads and 205 ms to 2 reads and 12 ms. First gate sector 602 ms to 400 ms. Read time followed the request count: 1.3 MiB of material blobs took longer than 58 MiB of meshes. | Before and after in the cook bench, busy PC. The engine's own start-up showed no wall-time change under load. | [bench-cook.md](bench-cook.md), [ledger](research/README.md) | [store.rs](../crates/wts-cook/src/store.rs) |
| 8 | Overlap HUD and present with the GPU | The frame submits its draws, then builds the HUD and presents while the GPU works. It used to wait for the GPU first. | Mean frame time 8% lower at Barstow and 2% lower at Los Angeles. At the lowest GPU cost: 14% and 21% lower. | Same binary with `--no-overlap` | [threads.md](threads.md) | [lib.rs](../crates/wts-render/src/lib.rs) |
| 9 | Few draw calls, nothing rebound | The GPU culls objects in a compute pass and each pass is a few indirect draws. | Per frame: 5 to 6 indirect draw calls, 6 pipeline binds, 3 descriptor set binds, 0 vertex or index buffer binds. Recording the frame costs 0.05 to 0.07 ms of CPU. Culling costs 0.14 to 0.21 ms of GPU. | Absolute numbers, no earlier version to compare | [bench-gpu.md](bench-gpu.md) | [cull.comp](../crates/wts-render/shaders/cull.comp) |
| 10 | Texture budget shortens the full-size distance first | When textures exceed the budget, the streamer pulls in the distance at which full size is used. It drops near levels last. | At a 1,024 MiB budget, pixels that differ from the unstreamed picture by more than 2 levels fell from 32% to 2.55%, equal to a 1,400 MiB budget. | Old rule against new rule, Barstow | [parity-streamed.md](parity-streamed.md) | [shared.rs](../crates/wts-render/src/shared.rs) |

Smaller measured gains:

- **Idle workers sleep until woken.** The idle job pool went from 7.03% of a core to 0.00% ([threads.md](threads.md)).
- **Lossless shuffle of block-compressed textures before zstd.** 9.3% smaller on a 500-texture sample ([ledger](research/README.md), [codec.rs](../crates/wts-cook/src/codec.rs)).
- **Collision loaded ahead of the truck.** Loading it on arrival froze the truck for about 1 s at sector borders. It is now fetched 1,200 m around the truck ([ledger](research/README.md)).
- **Sector streaming on a fixed budget.** The gate route streams with 0 late sectors in a 2 GiB budget ([ledger](research/README.md), [streamer.rs](../crates/wts-stream/src/streamer.rs)).

What the measurements say about where time goes:

- Curve geometry is the largest load cost. Bending it was 97.8% of generated-mesh decode time, 426 ms per sector, and grew 1,690 MiB stored into 7,868 MiB decoded ([ideas.md](ideas.md)).
- A steady frame is limited by the GPU. Frame time is GPU time plus 0.6 to 0.8 ms, and the main thread uses about 0.3 ms of CPU per frame ([perf-round-1.md](perf-round-1.md)).
- The opaque color pass is the GPU cost: 2.5 to 2.6 ms at Los Angeles, with 9.41 million triangles in view, or 4.5 triangles per pixel ([perf-round-1.md](perf-round-1.md)).
- The disk is not the load limit. A cold file cache added 491 ms, or 12% ([ledger](research/README.md), under load).

## What did not help

| Idea | What it would do | Measured result | Verdict | Source |
|---|---|---|---|---|
| Eviction that knows the route ahead | Drop the sector needed furthest in the future. | A perfect oracle saved 1 load of 48 at the tightest budget. | Killed at sector size on a one-way drive | [ideas.md](ideas.md) |
| Share identical generated meshes | Store one copy of meshes with the same bytes. | 17 of 81,014 meshes repeat: 0.6 MiB of 7,868 MiB. | Killed | [ideas.md](ideas.md) |
| Bake far scenery from one side | Drop the back of far objects that roads only pass on one side. | 3.4% of objects are seen from half a circle or less. | Killed for this region | [ideas.md](ideas.md) |
| Depth-pyramid occlusion culling (two-phase Hi-Z) | Skip objects hidden behind what was drawn last frame. | Would remove 16 to 30% of camera triangles, 0.22 to 0.28 ms of a 1.2 to 1.3 ms frame, for an added 0.2 to 0.3 ms. The added cost is an estimate. | About zero net at view step 2 on this card. A retest in cities is due. | [bench-gpu.md](bench-gpu.md) |
| Drop top texture levels no road camera can reach | Leave out mip levels a driver can never get close enough to see. | 0.29% of texture bytes (146 of 50,655 MiB). The kill line was 10%. | Small, parked | [ledger](research/README.md) |
| Precomputed hiding by repeated buildings and bridges | Prove once per model what it hides, and reuse the proof at each copy. | Hides 0.77% of the objects that terrain leaves visible. | Small, parked on this desert route | [ledger](research/README.md) |
| Precomputed hiding by vegetation | Treat provably solid plant parts as blockers. | 0.88% hidden. Plants as filled boxes would hide 73.31%, which cannot be proven offline. | Small, parked | [ledger](research/README.md) |
| LZ4 or GDeflate in place of zstd | Faster or GPU-friendly decompression. | Both store more than zstd 9. GDeflate decodes 4 to 5 times slower on the CPU. | Stayed on zstd | [bench-cook.md](bench-cook.md) |
| Stronger lossless coding of uncompressed textures | Shrink the 909 plain textures (406.9 MiB). | 24.2% smaller at a third of the decode speed. They are 0.4% of the cache. | Not taken | [ets2.md](ets2.md) |
| Smaller picture | Render 320x180 to lower GPU time. | Los Angeles GPU time 3.18 ms at full size, 3.19 ms at 320x180. | No gain: the cost is geometry | [threads.md](threads.md) |
| More than 8 load workers | Add cores to loading. | 1.95 s on 8 workers, 1.78 s on 16, 1.71 s on 31. | Flat: one long job set the time. Ground tiles (row 5) came out of this. | [threads.md](threads.md) |
| Moving frame work to more threads | Spread the steady frame over cores. | No thread was over 14% busy in a drive. | Nothing large to move | [threads.md](threads.md) |

## Not yet tested

These have a measured ceiling or a planned test, and no result yet ([ledger](research/README.md), "Ledger: not tested"):

- **Visibility lists per stretch of road.** Terrain alone hides 41 to 51% of in-range objects from a 200 m stretch. That is a sampled upper bound, with no proof behind it.
- **Loading by road ribbon in place of square sectors.** 17 to 20% of everything loaded is ever seen from the gate route. Pruning needs every road checked, and only one route has been.
- **Loading only what the first frames need.** A load trace says at most 1,903 ms (warm) can move off the start path, under load.
- **Mirrors sharing one culling pass with the main view.**
- **A boot snapshot per save point**, and a small root index ahead of the sector data.
- **Cluster level of detail and flat stand-ins for far objects.** Both are in the design ([goal.md](goal.md)) and have no measurement.
- **Depth-pyramid culling in a dense city**, where the opaque pass costs the most.

## Using this

The ideas and measurements on this page are free for anyone to use, SCS included.

The performance code is free to use as well, in open or closed software, without releasing your own source: the renderer (`crates/wts-render`), sector streaming (`crates/wts-stream`), the asset cooker (`crates/wts-cook`) and the timing tools (`crates/wts-trace`, `crates/wts-bench`). Four sky and material shader files are left out because they were written from GPL sources. The exact terms and the file list are in [COPYRIGHT.md](../COPYRIGHT.md).

The rest of the engine is under the GNU GPL version 3 ([LICENSE](../LICENSE)). If the GPL does not fit your use, open an issue and ask.

Numbers as of 2026-12-06.
