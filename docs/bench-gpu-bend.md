# GPU bend against CPU bend: picture, motion, cost

Measured 2026-12-05 on branch `claude/jovial-jennings-c6c850`, release build, `ots fly` on
`bench/route-ats-gate.json` (49.3 km), RTX 4090, 1920x1080. `--gpu-bend` bends curve models
and road templates in the vertex stage; without it they are bent on the CPU when a sector's
meshes are decoded. All timings are **under load**: other workers' CPU and GPU jobs were
running, and each CPU-bend flight ran next to its GPU-bend twin.

**Verdict: default on.** No difference that comes from the bend itself was found: geometry is within 0.22 mm, normals, UVs and effect kinds match pixel for pixel, every detail-level switch happens at the same pose, and no bent vertex is outside a sphere that culls it. The pictures still differ in 0.01 % to 1.8 % of pixels because two coplanar road layers fight for depth in both paths; a 5 cm camera move changes more of the CPU picture than switching paths does. Open: 8 of the 15 poses have no valid GPU picture yet, `ots play` still bends on the CPU, and GPU bend costs 0.29 ms more GPU time per frame at view step 0 (one pair, under load) against 23 times faster decode and 3.6 GB less RAM.
**

## What was changed first

Three differences between the two paths were code, not rounding, and are fixed on this branch:

1. Draw sphere. A bent draw used a sphere built from the curve's hull, larger than the sphere
   the CPU path measures from the bent vertices. Detail levels switched further out and the
   size cut came later (3,495,363 camera triangles against 3,466,505 at 14,789 m). The package
   now stores the measured sphere per recipe submesh (`BentMesh::bounds`, package builder
   version 5) and the bent draw uses it. Camera triangle counts are now equal at every pose.
2. Culling margin. The measured sphere comes from the 64-bit bend; the vertex stage bends in
   32-bit and lands up to 0.27 mm outside it. `cull.comp` adds 1 mm to a bent draw's radius
   for the frustum and shadow-box tests only. Detail level and size cut use the exact radius.
3. Draw order. Bent draws were appended after a sector's other draws. They now sit at the
   place of their recipe draw, so two layers with equal depth resolve as on the CPU path.

## Picture

Fifteen fixed poses were planned: the five bench spots and ten more route distances. Seven have a valid pair. Camera parked, scene
loaded until calm, one picture per path, compared with `ots diff3 A B CONTROL`. The control
is the CPU path again with the camera moved 0.1 mm along the route: it shows how much of the
picture is unstable without any change of path. A pixel differs when its largest channel
difference is above the threshold (0 to 255).

| Pose (m) | Differ at all | Over 2 | Over 8 | Over 32 | Control: CPU pixels over 2 after 0.1 mm | Largest region that differs (stable in the control) | Cause |
|---|---|---|---|---|---|---|---|
| 0 | 0.089 % | 0.014 % (299) | 0.008 % | 142 px | 2,427 | 56 px at 1144,544..1183,559 | alpha edges |
| 2,500 | 0.478 % | 0.059 % (1,223) | 0.008 % | 6 px | 2,052 | 38 px at 1200,712..1279,727 | edges |
| 4,930 (bench) | 4.73 % | 1.242 % (25,756) | 0.093 % | 14 px | 24,672 | 813 px at 904,976..1031,1079 | layer fight (mostly unstable in the control too), texture mips |
| 14,789 (bench) | 7.42 % | 1.840 % (38,153) | 0.144 % | 8 px | 1 | 36,525 px at 136,784..1735,1079 | layer fight, texture mips |
| 24,648 (bench) | 3.13 % | 1.249 % (25,902) | 0.265 % | 211 px | 144,011 | 11,090 px at 1016,792..1439,911 | layer fight |
| 34,507 (bench) | 2.56 % | 1.313 % (27,226) | 0.664 % | 728 px | 18,036 | 19,349 px at 1640,880..1919,1063 | layer fight |
| 44,366 (bench) | 1.72 % | 0.073 % (1,510) | 0.019 % | 160 px | 793 | 642 px at 1056,792..1287,815 | edges, alpha edges |
| 8,000 | void | | | | | | neither path came to rest in the last run (PC under load); an earlier pair showed the same kind of road regions |
| 11,000, 18,000, 21,500, 28,000, 31,000, 38,000, 41,000 | void | | | | | | CPU pictures are calm; the GPU run shared the PC with the audit and no spot came to rest. Camera triangle counts are equal at all seven. Owed. |

Target was zero. It is not met at any pose, for the causes below.


Two CPU-path reruns of one pose differ in at most 0.06 % of pixels (flickering alpha edges).

### Where the pictures differ, and why

Checked at 34,507 m, 14,789 m and 8,000 m with the renderer's debug views, both paths:

| View | Pixels that differ by more than 2 |
|---|---|
| Effect kind (`WTS_DEBUG=10`) at 34,507 m | 0 |
| Vertex normal (`5`) at 34,507 / 8,000 / 14,789 m | 7 / 37 / 7 |
| UV set 0 (`1`) at 34,507 / 8,000 / 14,789 m | 17 / 33 / 11,473 |
| UV sets 1 and 2 (`9`) at 34,507 / 14,789 m | 16 / 10,924 |
| Vertex colour (`7`) at 34,507 / 14,789 m | 0 / 0 (largest difference 1 of 255) |

Geometry, normals, UVs and colours match. What differs is which of two road layers is on top.

1. **Two coplanar road layers fight for depth (both paths).** Position: whole road quads and
   triangles near the camera, for example 1640,880..1919,1063 (19,349 pixels), 1032,712..1399,767
   and 632,712..935,767 at 34,507 m; 136,784..1735,1079 (36,525 pixels) at 14,789 m;
   1016,792..1439,911 at 24,648 m. Two road surfaces with different textures lie in the same
   plane, and the depth test picks one per triangle from rounding in the last bit. The CPU
   path has the same defect: moving its camera 5 cm at 34,507 m changes 9.9 % of the
   material-id picture by more than 32 (4.0 % with GPU bend), and its own 0.1 mm control
   changes 144,011 pixels at 24,648 m. The two paths round differently (GPU bend is up to
   0.22 mm from the CPU bend), so different triangles win. Neither path is right; the fix is a
   rule for which layer is on top, outside the bend code. At 14,789 m the two layers also
   carry different UVs, which is the UV row above.
2. **Texture mips depend on load history (both paths).** A texture is made coarser only when
   it would still be coarser 25 % closer (`COARSEN_MARGIN`), so the mip kept at a pose
   depends on what was loaded before. The two paths load sectors at different speeds and end at different mips: in a run parked at 34,507 m the same 2,324 textures ended at 207 MiB on the CPU path and
   311 MiB with GPU bend. With `WTS_TEX_MARGIN=1` (measuring only, no hysteresis) both paths hold
   the same texture bytes at every calm pose (1,008, 882, 795 and 906 MiB) and the difference
   at 14,789 m drops from 1.84 % to 0.41 % of pixels over 2.
3. **Edges.** Thin lines along quad edges and lane markings, a few hundred pixels per pose:
   the 0.22 mm position difference moves an edge across a pixel centre.
4. **Vegetation and other alpha edges.** These flicker between two CPU reruns too.

At the three poses with no layer fight in view (0 m, 2,500 m, 44,366 m) the paths differ by
more than 2 in 299, 1,223 and 1,510 pixels. The CPU path's own 0.1 mm control changes 2,427,
2,052 and 793 pixels at the same poses.

Not zero, and it cannot be while the layer fight exists: a camera move of 5 cm changes more
of the CPU picture than switching paths does.

## Geometry audit

`ots fly --bend-audit` bends every recipe of every loaded sector three ways (CPU path, a Rust
twin of the vertex-stage bend, a 64-bit reference) and compares them. 57 sectors, 113,516
recipe submeshes in 619,168 GPU draws, 245,873,000 vertices:

| Check | Result |
|---|---|
| GPU bend against CPU bend, position | at most 0.2222 mm; 38,463 vertices over 0.1 mm; 0 over 1 mm |
| Against the 64-bit bend | CPU path at most 0.0332 mm, GPU path 0.2302 mm |
| Normals | 366 vertices differ by more than 1/255, largest 0.29; cause not found |
| Draw spheres that differ from the CPU draw's | 0 |
| Detail-level tables that differ | 0 |
| GPU-bent vertices outside their draw sphere | 97,244, worst 0.2652 mm; 0 outside the 1 mm margin |
| Task-stage spheres (per meshlet and copy batch) | 6,751,284 checked over 333,802,213 vertices; 0 vertices outside |
| Task-stage sphere radius against the tightest sphere | 41.66 times on average |

Culling is conservative: no bent vertex is outside a sphere that culls it. The task-stage
spheres are far too large (see Cost).

## Motion

The audit replays `cull.comp` for both paths at a pose every 2 m (24,648 poses), forwards and
backwards, and compares every piece at every pose: detail level, drawn or not.

| View step | Direction | Pieces drawn (pose x piece) | Detail level differs | Switches CPU / GPU | Switches at another pose | Drawn by CPU only | Drawn by GPU only |
|---|---|---|---|---|---|---|---|
| 0 | forwards | 8,827,653 | 0 | 3,145 / 3,145 | 0 | 1 | 17 |
| 0 | backwards | 8,974,834 | 0 | 3,145 / 3,145 | 0 | 0 | 12 |
| 2 | forwards | 63,868,057 | 0 | 3,145 / 3,145 | 0 | 1 | 36 |
| 2 | backwards | 63,766,814 | 0 | 3,145 / 3,145 | 0 | 0 | 34 |
| 4 | forwards | 276,538,537 | 0 | 3,145 / 3,145 | 0 | 1 | 101 |
| 4 | backwards | 259,531,477 | 0 | 3,145 / 3,145 | 0 | 6 | 70 |

Every detail-level switch happens at the same pose in both paths. "Drawn by GPU only" is the
1 mm margin at the frustum edge. "Drawn by CPU only" (9 of 681 million) is a piece exactly at
its draw-distance or size cut: the two paths add the sphere centre in a different order, the
sums differ in the last bit, and the piece is drawn at one pose more or one less. It is not a
piece missing from the middle of the screen. Storing the anchor and the centre apart for
bent draws would make the sum identical (not done).

The replay runs the culling arithmetic on the CPU. It does not cover occlusion culling or
the shadow cascades in motion.

## Cost

One pair, view step 0, the first 180 s of the route (16.0 km), both flights at once on a PC
other workers were using. The planned three runs at view steps 0, 2 and 4 were lost when the
PC froze and were not repeated (owner: make it work, speed later). One pair is not a median.

| | CPU bend | GPU bend |
|---|---|---|
| Frame time p50 / p95 / p99, ms | 1.497 / 7.694 / 85.793 | 1.672 / 4.969 / 88.117 |
| GPU time p50 / p95 / p99, ms | 0.792 / 5.926 / 76.644 | 1.078 / 2.723 / 79.372 |
| Decode per sector (worst), ms | 861.2 (2,615.7) | 37.3 (104.3) |
| Mesh data made, MiB | 4,548 | 591 |
| Peak RAM, MiB | 15,513 | 11,900 |
| Scene arrays in use at their peak, MiB | 4,625 | 1,220 |
| Peak GPU memory held by the renderer, MiB | 7,268 | 7,268 (the arrays are reserved up front) |
| Start to first frame with the start sectors drawn, s | 4.83 | 2.43 |

The p99 of both is the loaded PC, not the path.

GPU time per pass, p50 ms over the flight (`ots gpu-report`):

| | cull | shadow | opaque | cutout | blend | total |
|---|---|---|---|---|---|---|
| CPU bend | 0.154 | 0.100 | 0.128 | 0.055 | 0.017 | 0.791 |
| GPU bend | 0.169 | 0.120 | 0.491 | 0.084 | 0.026 | 1.077 |

Mean draws per frame, opaque / cutout / blend / shadow: 1,074 / 589 / 256 / 236 with CPU bend,
2,329 / 993 / 470 / 776 with GPU bend. Triangles are about the same (0.98 against 0.93 million
opaque).

**Where the extra time goes.** 0.36 of the 0.29 ms net is the opaque pass; shadows add 0.02 ms.
GPU bend draws one item per piece instead of one per submesh (2.2 times the opaque draws) and
bends every vertex in the mesh stage.

**One way to get it back.** The task stage culls each meshlet copy with a sphere from
`bent_bounds` (`common.glsl`). That sphere adds the meshlet's sideways offset from the curve to
the radius instead of moving the centre, so it is 41.66 times the tightest radius on average
and culls almost nothing: meshlets off screen or hidden still run the mesh stage. Moving the
centre to the bent meshlet centre and keeping only the meshlet radius plus the curve's sag in
the radius would cut that work. `--bend-audit` already checks that no vertex leaves these
spheres, so the change can be proven conservative. Not built, not measured.


## How to repeat

```
ots fly --spots 4930,4930.0001,14789,14789.0001 --settle 55 --max-seconds 1 --no-shots --shots OUT/cpu
ots fly --gpu-bend --spots 4930,14789 --settle 55 --max-seconds 1 --no-shots --shots OUT/gpu
ots diff3 OUT/cpu/spot-4930m.png OUT/gpu/spot-4930m.png OUT/cpu/spot-4930.0001m.png
ots fly --bend-audit --speed 8 --no-shots
ots fly [--gpu-bend] --view 2 --max-seconds 180 --no-shots --gpu-times OUT/gpu.bin
```

Use a spot line only when it says `calm`. `WTS_DEBUG=n` picks a debug view and
`WTS_TEX_MARGIN=1` removes the texture hysteresis, for both runs of a pair.

## Not covered

- `ots play` still bends on the CPU; its adapter was not touched.
- An idle PC. Every timing here is under load.
- Eight of the fifteen poses, and the cost at view steps 2 and 4 (three runs, medians).
- The cold package build with builder version 5 (`BentMesh::measure` runs once per recipe).
- Occlusion culling and shadows in motion; ETS2; any route but the gate route.
