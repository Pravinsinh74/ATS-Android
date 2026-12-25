# Census: the most demanding places on both maps

2026-12-06, worker `ots-census`. `ots census [--game ats|ets2] [--radius M] [--top N] [--csv PATH] [--md PATH]`
(`crates/wts-app/src/census.rs`). CPU only: no window, no GPU, no `ots play`. Outputs are in
`bench/census/ats.csv` and `ets2.csv` (every city, the Barstow spot on ATS, and the best grid spots,
with every column below plus item counts by kind).

## What it counts

- Every sector of the map is read as the streamer reads it (the finished sector package) and each
  draw is binned to a 250 m cell by its instance. Generated meshes (roads, terrain, ground) are
  binned by LOD 0 meshlet, because their instance sits at one corner of a mesh that spans a sector.
- A place is the sum of the cells within 5,500 m (the load radius of view step 2). Cities are taken
  at the lane `ots play --city NAME` puts the truck on (`start::city_pose`); the grid is every 500 m.
- **tris LOD0**: sum over draws of the LOD 0 triangles, all content within the radius.
- **tris drawn est**: the culling shader's rules applied at each cell's distance, in all directions
  (no frustum, no occlusion): objects to 4,000 m, vegetation to 1,200 m, the size cut (0.5 px),
  the LOD pick by error in pixels (vegetation 2x), 1080 lines, 55 degrees. Instance scale is
  ignored. This is an estimate: no GPU run checked it.
- **placed inst**: map-placed model instances drawn (vegetation included; `veg_instances` in the CSV).
  Generated road and terrain meshes are not counted as instances.
- **models, materials, textures, tex MiB**: unique within the radius. Texture memory is the cooked
  size with the whole mip chain; the renderer streams 39% of it at Barstow (`docs/vram.md`).
- **lights**: model hookup locators that name a `light_source` unit (`maplights.rs`), flares not counted.
  **sign, prefab**: map items of that kind. **road lanes**: lane-graph edges (roads and prefab curves)
  that start in the radius.
- **loaded MiB mesh / tex**: what the streamer would hold: every sector whose square is within 5,500 m,
  whole: unique model meshes (cooked bytes) plus generated meshes (decoded bytes), and the unique
  texture chains of those sectors.
- **archives**: the archive of the sector file at the spot, then unique models by `dlc_*` archive
  (top 3) and all the rest summed as `base*`.

## Run time

31 workers, release build, 925 sectors on ATS and 1,020 on ETS2. Cold (sector packages built from the
game files into `A:/dev/cache/census-world-<map>`): ATS 343 s for the sector pass, ETS2 476 s.
Warm: ATS 90 s in all (sectors 64 s, map items and lane graph 22 s, 290 cities 4 s, 36,902 grid points
1 s), ETS2 114 s (sectors 77 s). The shared sector cache keys did not match the current build for
almost every sector, so the census built into its own folder and left the shared ones alone.

## Does it track a real run?

Barstow spot against `--vram-report` of `ots play --spot barstow` (`docs/vram.md`, 60 s scripted
drive), census of the 14 sectors within 5,500 m of the spot:

| | real run | census | difference |
|---|---:|---:|---:|
| Mesh bytes in use (MiB) | 3,463.5 | 3,455.8 | -0.2% |
| Meshes | 23,401 | 25,431 | +8.7% |
| Textures (streamed set) | 2,437 | 2,499 | +2.5% |
| Texture full chains (MiB) | 2,218.0 | 2,197.1 | -0.9% |

Los Angeles: mesh bytes 4,998.6 MiB real, 4,994.1 census (-0.1%). The census counts one mesh per unique
model plus one per generated mesh of each package; the renderer holds fewer, so the mesh count is the
loosest figure. Not checked: the drawn-triangle estimate against a measured draw count (no GPU run was
allowed), and what a moving truck loads over 60 s. Known gap: sign board materials (`/font/sign`,
`/material/sign`) are read from the game files, but their textures are not in the cook store, so their
memory counts as 0 (their triangles are in). Materials the renderer hides are left out of every triangle count.

## Reading the result

By drawn triangles the heaviest city starts are big base-map metros: Los Angeles (43 M), Oakland, Chicago,
San Francisco, Fort Worth on ATS; Dusseldorf (51 M), Duisburg, Dortmund, Rotterdam, Eindhoven on ETS2.
State-DLC archives supply only a small share of a city's 3,000 to 4,000 unique models (Chicago: 95 of 2,948
from `dlc_il`; Tirana: 120 of 3,223 from `dlc_balkan_w`), so DLC cities are not the heaviest by this count. By
LOD 0 triangles and by instances the small-town spots lead instead (Show Low 168 M, Watertown 642 k instances):
that is dense vegetation, which the drawn estimate cuts to 1,200 m. The best 15 grid spots by drawn
triangles are all within 4.6 km (ATS) and 3.2 km (ETS2) of a city centre: the grid finds no stand-alone
heavy site (interchange, port) that a city start does not already cover.

# ATS (usa)

## usa cities at their `ots play --city` start, radius 5500 m

### cities by triangles drawn (estimate)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | los_angeles | 147.08 | 43.13 | 362.5 | 3012 | 6798 | 2366 | 2068 | 8453 | 6159 | 939 | 5765 | 4994 / 2616 | map base_map | base*:3012 |
| 2 | oakland | 150.62 | 41.81 | 305.5 | 4725 | 11084 | 3117 | 2789 | 13295 | 11904 | 1699 | 8334 | 4796 / 3056 | map base_map | base*:4725 |
| 3 | chicago | 88.84 | 41.13 | 95.4 | 2948 | 7491 | 2716 | 2034 | 17475 | 4612 | 890 | 3607 | 3516 / 2435 | map dlc_il | dlc_il:95 base*:2853 |
| 4 | san_francisc | 125.75 | 40.25 | 252.9 | 4207 | 9344 | 2730 | 2501 | 10618 | 9986 | 1338 | 7033 | 4361 / 2928 | map base_map | base*:4207 |
| 5 | fort_worth | 130.43 | 38.61 | 281.4 | 3224 | 6626 | 2102 | 1776 | 14416 | 6732 | 1485 | 5897 | 3659 / 2471 | map dlc_tx | dlc_tx:53 base*:3171 |
| 6 | san_jose | 125.69 | 37.99 | 267.8 | 4277 | 9520 | 2831 | 2582 | 10914 | 10278 | 1407 | 6874 | 4272 / 2939 | map base_map | base*:4277 |
| 7 | houston | 120.15 | 33.80 | 268.0 | 3433 | 6218 | 2007 | 1693 | 13382 | 7259 | 1415 | 4726 | 3063 / 2155 | map dlc_tx | dlc_tx:88 base*:3345 |
| 8 | dallas | 139.47 | 30.61 | 313.2 | 3323 | 6578 | 2126 | 1838 | 14056 | 6517 | 1605 | 6343 | 3561 / 2372 | map dlc_tx | dlc_tx:73 base*:3250 |
| 9 | stockton | 154.38 | 30.12 | 328.9 | 4505 | 10204 | 2897 | 2571 | 10900 | 8934 | 1425 | 6587 | 3740 / 2808 | map base_map | base*:4505 |
| 10 | waco | 148.93 | 28.35 | 482.8 | 2736 | 5413 | 1672 | 1637 | 9335 | 4782 | 860 | 3542 | 2641 / 2080 | map dlc_tx | dlc_tx:37 base*:2699 |
| 11 | lake_charles | 120.33 | 28.13 | 225.8 | 4309 | 10696 | 3211 | 2766 | 12665 | 4929 | 1104 | 4798 | 3886 / 3138 | map dlc_la | dlc_la:61 dlc_tx:4 base*:4244 |
| 12 | baton_rouge | 122.55 | 27.53 | 184.1 | 4203 | 10361 | 3262 | 2664 | 11736 | 6011 | 1367 | 5411 | 5044 / 3069 | map dlc_la | dlc_la:115 base*:4088 |
| 13 | modesto | 123.57 | 27.48 | 306.2 | 3543 | 7788 | 2496 | 2270 | 6303 | 5406 | 1004 | 4494 | 4308 / 3030 | map base_map | base*:3543 |
| 14 | las_vegas | 50.48 | 27.42 | 143.0 | 1679 | 2319 | 1188 | 1172 | 2865 | 4275 | 388 | 2566 | 1614 / 1308 | map dlc_nevada | dlc_nevada:28 base*:1651 |
| 15 | salt_lake | 65.23 | 27.02 | 256.1 | 2644 | 5111 | 1502 | 1691 | 3198 | 4978 | 860 | 4742 | 2050 / 2070 | map dlc_ut | dlc_ut:30 base*:2614 |

### cities by triangles at LOD 0

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | show_low | 168.22 | 17.81 | 586.6 | 2127 | 5059 | 2127 | 2047 | 2160 | 1923 | 217 | 1466 | 1587 / 2391 | map dlc_arizona | dlc_arizona:37 base*:2090 |
| 2 | austin | 160.45 | 21.97 | 475.5 | 3053 | 5389 | 1882 | 1752 | 12755 | 6370 | 1191 | 3980 | 2975 / 2025 | map dlc_tx | dlc_tx:44 base*:3009 |
| 3 | flagstaff | 157.76 | 18.99 | 491.5 | 2696 | 5704 | 2224 | 2159 | 5032 | 3840 | 560 | 2826 | 2084 / 2549 | map dlc_arizona | dlc_arizona:67 base*:2629 |
| 4 | stockton | 154.38 | 30.12 | 328.9 | 4505 | 10204 | 2897 | 2571 | 10900 | 8934 | 1425 | 6587 | 3740 / 2808 | map base_map | base*:4505 |
| 5 | joplin | 152.64 | 23.58 | 316.0 | 3587 | 8090 | 2843 | 2311 | 14617 | 6308 | 1265 | 4303 | 3858 / 2796 | map dlc_mo | base*:3587 |
| 6 | g_canyon_vlg | 151.98 | 26.01 | 459.3 | 2563 | 5252 | 2097 | 2095 | 3695 | 2824 | 439 | 2094 | 1916 / 2593 | map dlc_arizona | dlc_arizona:54 base*:2509 |
| 7 | peoria | 151.28 | 21.75 | 261.3 | 3346 | 7739 | 2837 | 2278 | 22929 | 4878 | 970 | 4278 | 4608 / 3032 | map base_map | dlc_il:42 base*:3304 |
| 8 | oakland | 150.62 | 41.81 | 305.5 | 4725 | 11084 | 3117 | 2789 | 13295 | 11904 | 1699 | 8334 | 4796 / 3056 | map base_map | base*:4725 |
| 9 | rapid_city | 149.98 | 21.36 | 372.3 | 3547 | 9483 | 3201 | 2610 | 8032 | 5134 | 645 | 3547 | 2716 / 3003 | map dlc_sd | dlc_sd:169 base*:3378 |
| 10 | victoria | 148.98 | 21.58 | 394.2 | 2990 | 5446 | 1802 | 1762 | 7640 | 3935 | 724 | 2707 | 2802 / 2024 | map dlc_tx | dlc_tx:29 base*:2961 |
| 11 | waco | 148.93 | 28.35 | 482.8 | 2736 | 5413 | 1672 | 1637 | 9335 | 4782 | 860 | 3542 | 2641 / 2080 | map dlc_tx | dlc_tx:37 base*:2699 |
| 12 | los_angeles | 147.08 | 43.13 | 362.5 | 3012 | 6798 | 2366 | 2068 | 8453 | 6159 | 939 | 5765 | 4994 / 2616 | map base_map | base*:3012 |
| 13 | shreveport | 143.09 | 21.59 | 251.6 | 4175 | 9572 | 2969 | 2623 | 11352 | 6212 | 1167 | 4876 | 3848 / 3125 | map base_map | dlc_ar:14 dlc_tx:5 dlc_la:2 base*:4154 |
| 14 | dallas | 139.47 | 30.61 | 313.2 | 3323 | 6578 | 2126 | 1838 | 14056 | 6517 | 1605 | 6343 | 3561 / 2372 | map dlc_tx | dlc_tx:73 base*:3250 |
| 15 | spearfish | 138.58 | 21.70 | 391.1 | 3725 | 9457 | 3192 | 2657 | 7895 | 4916 | 716 | 3670 | 3144 / 3204 | map dlc_sd | dlc_sd:154 dlc_wy:12 base*:3559 |

### cities by placed model instances

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | watertown | 113.13 | 15.96 | 641.6 | 2550 | 6608 | 2458 | 2053 | 6921 | 2830 | 541 | 2048 | 1555 / 2257 | map dlc_sd | dlc_sd:58 base*:2492 |
| 2 | san_angelo | 130.59 | 17.83 | 607.6 | 1912 | 3980 | 1308 | 1424 | 4428 | 2052 | 381 | 1710 | 1764 / 1796 | map dlc_tx | dlc_tx:22 base*:1890 |
| 3 | show_low | 168.22 | 17.81 | 586.6 | 2127 | 5059 | 2127 | 2047 | 2160 | 1923 | 217 | 1466 | 1587 / 2391 | map dlc_arizona | dlc_arizona:37 base*:2090 |
| 4 | gallup | 122.29 | 15.15 | 572.8 | 2018 | 4632 | 1989 | 1853 | 2789 | 2298 | 275 | 1636 | 2206 / 2615 | map dlc_arizona | dlc_nm:21 dlc_arizona:18 base*:1979 |
| 5 | las_cruces | 122.31 | 12.72 | 512.7 | 2291 | 4019 | 1438 | 1348 | 4805 | 2904 | 624 | 3092 | 1160 / 1518 | map base_map | dlc_tx:9 dlc_nm:5 base*:2277 |
| 6 | tucumcari | 86.40 | 13.63 | 511.2 | 2251 | 4337 | 1815 | 1708 | 2938 | 2466 | 345 | 1473 | 1886 / 2273 | map base_map | dlc_tx:4 dlc_nm:3 base*:2244 |
| 7 | el_paso | 136.33 | 20.71 | 502.8 | 2441 | 4785 | 1630 | 1516 | 5856 | 2678 | 615 | 2747 | 1359 / 1728 | map dlc_tx | dlc_tx:17 base*:2424 |
| 8 | brookings | 111.97 | 19.71 | 493.6 | 3220 | 8437 | 3004 | 2428 | 13990 | 4622 | 715 | 2732 | 2177 / 2529 | map dlc_sd | dlc_sd:74 base*:3146 |
| 9 | flagstaff | 157.76 | 18.99 | 491.5 | 2696 | 5704 | 2224 | 2159 | 5032 | 3840 | 560 | 2826 | 2084 / 2549 | map dlc_arizona | dlc_arizona:67 base*:2629 |
| 10 | clovis | 97.71 | 11.90 | 489.5 | 2366 | 4460 | 1732 | 1700 | 2968 | 2696 | 451 | 1709 | 2014 / 2391 | map base_map | dlc_tx:5 dlc_nm:3 base*:2358 |
| 11 | farmington | 101.57 | 14.39 | 486.7 | 2120 | 4101 | 1294 | 1416 | 1713 | 2545 | 332 | 1823 | 1946 / 2364 | map dlc_nm | dlc_nm:9 dlc_co:2 base*:2109 |
| 12 | waco | 148.93 | 28.35 | 482.8 | 2736 | 5413 | 1672 | 1637 | 9335 | 4782 | 860 | 3542 | 2641 / 2080 | map dlc_tx | dlc_tx:37 base*:2699 |
| 13 | winslow | 117.18 | 12.25 | 482.4 | 2594 | 5961 | 2359 | 2180 | 4291 | 3505 | 399 | 2258 | 2378 / 2789 | map dlc_arizona | dlc_arizona:47 base*:2547 |
| 14 | san_diego | 130.84 | 23.23 | 477.8 | 3094 | 6730 | 2304 | 2030 | 7226 | 4632 | 708 | 3917 | 3039 / 2244 | map base_map | base*:3094 |
| 15 | austin | 160.45 | 21.97 | 475.5 | 3053 | 5389 | 1882 | 1752 | 12755 | 6370 | 1191 | 3980 | 2975 / 2025 | map dlc_tx | dlc_tx:44 base*:3009 |

### cities by texture memory (full chains)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | deridder | 128.17 | 20.73 | 223.9 | 4159 | 10316 | 3214 | 2819 | 11810 | 4711 | 982 | 4436 | 4881 / 3374 | map dlc_la | dlc_la:52 dlc_tx:6 base*:4101 |
| 2 | oakland | 150.62 | 41.81 | 305.5 | 4725 | 11084 | 3117 | 2789 | 13295 | 11904 | 1699 | 8334 | 4796 / 3056 | map base_map | base*:4725 |
| 3 | lake_charles | 120.33 | 28.13 | 225.8 | 4309 | 10696 | 3211 | 2766 | 12665 | 4929 | 1104 | 4798 | 3886 / 3138 | map dlc_la | dlc_la:61 dlc_tx:4 base*:4244 |
| 4 | davenport | 120.59 | 23.63 | 198.6 | 4095 | 9936 | 3407 | 2743 | 15993 | 6505 | 1173 | 4564 | 3875 / 3109 | map base_map | dlc_ia:52 base*:4043 |
| 5 | texarkana_ar | 126.01 | 22.65 | 277.3 | 3847 | 10778 | 2967 | 2700 | 11406 | 4830 | 837 | 3780 | 3724 / 3221 | map dlc_ar | dlc_ar:16 base*:3831 |
| 6 | monroe | 121.88 | 22.96 | 218.2 | 3808 | 9272 | 2941 | 2692 | 17846 | 4526 | 1182 | 4331 | 3428 / 3052 | map base_map | dlc_la:19 dlc_ar:6 base*:3783 |
| 7 | natchitoches | 134.01 | 18.22 | 230.4 | 3987 | 9618 | 3021 | 2686 | 13885 | 5361 | 1033 | 4586 | 3864 / 3204 | map dlc_la | dlc_la:43 base*:3944 |
| 8 | baton_rouge | 122.55 | 27.53 | 184.1 | 4203 | 10361 | 3262 | 2664 | 11736 | 6011 | 1367 | 5411 | 5044 / 3069 | map dlc_la | dlc_la:115 base*:4088 |
| 9 | spearfish | 138.58 | 21.70 | 391.1 | 3725 | 9457 | 3192 | 2657 | 7895 | 4916 | 716 | 3670 | 3144 / 3204 | map dlc_sd | dlc_sd:154 dlc_wy:12 base*:3559 |
| 10 | alexandria | 122.75 | 22.69 | 218.9 | 3680 | 8883 | 2881 | 2645 | 9463 | 4159 | 853 | 4089 | 4604 / 3347 | map dlc_la | dlc_la:64 base*:3616 |
| 11 | shreveport | 143.09 | 21.59 | 251.6 | 4175 | 9572 | 2969 | 2623 | 11352 | 6212 | 1167 | 4876 | 3848 / 3125 | map base_map | dlc_ar:14 dlc_tx:5 dlc_la:2 base*:4154 |
| 12 | fort_smith | 118.71 | 17.96 | 354.1 | 3629 | 9813 | 2957 | 2621 | 9733 | 4389 | 1103 | 4011 | 3852 / 3110 | map dlc_ar | dlc_ar:33 base*:3596 |
| 13 | rapid_city | 149.98 | 21.36 | 372.3 | 3547 | 9483 | 3201 | 2610 | 8032 | 5134 | 645 | 3547 | 2716 / 3003 | map dlc_sd | dlc_sd:169 base*:3378 |
| 14 | burlingto_ia | 103.00 | 17.44 | 189.1 | 3897 | 9530 | 3174 | 2604 | 14449 | 5813 | 1077 | 4485 | 4167 / 3140 | map base_map | dlc_ia:13 base*:3884 |
| 15 | moline | 135.13 | 25.69 | 230.6 | 3856 | 9380 | 3206 | 2589 | 17394 | 5591 | 1141 | 4628 | 4669 / 3173 | map base_map | dlc_il:17 dlc_ia:10 base*:3829 |

### grid spots by triangles drawn (estimate) (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -101875, 16625 | 156.07 | 50.05 | 450.0 | 3117 | 7077 | 2427 | 2150 | 8658 | 6350 | 975 | 5967 | 5007 / 2685 | los_angeles (1.5 km) |
| 2 | 34625, -17375 | 104.61 | 47.84 | 125.1 | 3148 | 8082 | 2861 | 2130 | 18115 | 5014 | 955 | 3881 | 3619 / 2482 | chicago (1.7 km) |
| 3 | -3875, 34625 | 132.16 | 44.07 | 292.9 | 3387 | 6941 | 2178 | 1902 | 15590 | 7141 | 1619 | 6433 | 3742 / 2399 | fort_worth (2.3 km) |
| 4 | -112875, -10875 | 147.21 | 42.44 | 302.5 | 4543 | 10221 | 2889 | 2611 | 12173 | 11638 | 1673 | 8323 | 4293 / 2948 | oakland (2.7 km) |
| 5 | -104875, 16125 | 141.37 | 41.22 | 294.0 | 3123 | 7120 | 2394 | 2103 | 8948 | 6278 | 960 | 5544 | 5270 / 2653 | los_angeles (2.0 km) |
| 6 | 31625, -18375 | 136.46 | 41.04 | 168.2 | 3674 | 9454 | 3154 | 2392 | 23389 | 6243 | 1224 | 5072 | 4188 / 2652 | chicago (3.2 km) |
| 7 | 28125, 50625 | 94.38 | 39.83 | 121.7 | 3782 | 9619 | 3053 | 2489 | 9448 | 5287 | 837 | 3760 | 3949 / 2813 | new_orleans (2.4 km) |
| 8 | -113375, -7875 | 149.01 | 39.46 | 302.2 | 4732 | 11124 | 3130 | 2775 | 13409 | 12086 | 1751 | 8427 | 4796 / 3056 | oakland (0.4 km) |
| 9 | 7125, 51125 | 117.77 | 38.60 | 252.9 | 3837 | 7809 | 2353 | 2022 | 15675 | 7995 | 1433 | 5071 | 3752 / 2800 | beaumont (2.9 km) |
| 10 | -12375, 54625 | 142.40 | 38.28 | 438.7 | 2767 | 5230 | 1754 | 1658 | 10324 | 5790 | 1186 | 3984 | 3530 / 2153 | san_antonio (3.7 km) |
| 11 | 32125, -15375 | 142.18 | 37.77 | 187.8 | 3828 | 9558 | 3309 | 2525 | 24570 | 6512 | 1278 | 5302 | 4918 / 2808 | chicago (4.6 km) |
| 12 | 26625, 47625 | 110.31 | 37.50 | 140.1 | 4158 | 10132 | 3203 | 2608 | 10716 | 5801 | 1160 | 4782 | 4050 / 2850 | baton_rouge (3.3 km) |
| 13 | -50875, 38625 | 128.50 | 37.24 | 445.5 | 2459 | 4528 | 1579 | 1430 | 6156 | 2989 | 693 | 3036 | 1097 / 1537 | las_cruces (4.0 km) |
| 14 | -101375, 19625 | 171.84 | 35.93 | 446.6 | 3263 | 7728 | 2486 | 2086 | 11149 | 6767 | 1019 | 6024 | 4904 / 2676 | los_angeles (3.1 km) |
| 15 | -5875, 32125 | 125.77 | 35.86 | 275.9 | 3132 | 6397 | 2037 | 1725 | 13860 | 6162 | 1268 | 5624 | 3380 / 2375 | fort_worth (0.9 km) |

### grid spots by triangles at LOD 0 (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -5875, 53125 | 199.96 | 17.87 | 550.9 | 3258 | 5847 | 1957 | 1788 | 12724 | 6783 | 1382 | 4251 | 2645 / 2053 | austin (2.9 km) |
| 2 | -64375, 19625 | 187.23 | 22.73 | 696.9 | 2338 | 5779 | 2298 | 2183 | 3610 | 2476 | 306 | 1763 | 2074 / 2655 | show_low (2.1 km) |
| 3 | -9375, 54625 | 184.74 | 28.33 | 506.1 | 3352 | 6295 | 1997 | 1798 | 14737 | 7700 | 1511 | 5028 | 3236 / 2124 | austin (4.8 km) |
| 4 | -29375, -26875 | 183.01 | 29.51 | 503.3 | 3641 | 9596 | 3260 | 2677 | 9481 | 4847 | 585 | 3257 | 3031 / 3091 | rapid_city (3.1 km) |
| 5 | -99375, 20125 | 181.56 | 25.76 | 535.3 | 3405 | 7623 | 2514 | 2140 | 10068 | 6570 | 1029 | 5759 | 4300 / 2581 | san_diego (2.0 km) |
| 6 | -875, 52125 | 180.62 | 22.43 | 442.0 | 3170 | 5695 | 1914 | 1774 | 10320 | 5620 | 1125 | 4193 | 3307 / 2171 | houston (5.2 km) |
| 7 | -3875, 55625 | 177.61 | 27.22 | 450.3 | 3058 | 5618 | 1822 | 1718 | 8864 | 4658 | 788 | 3152 | 3347 / 2133 | victoria (2.0 km) |
| 8 | -2875, 43625 | 177.35 | 30.73 | 568.9 | 2961 | 5970 | 1836 | 1752 | 10055 | 5696 | 983 | 4105 | 2923 / 2071 | waco (3.7 km) |
| 9 | -3375, 47125 | 177.34 | 20.74 | 554.5 | 3055 | 5812 | 1886 | 1746 | 11614 | 6602 | 1000 | 4183 | 2932 / 2126 | huntsville (4.7 km) |
| 10 | -111875, -7375 | 172.03 | 37.12 | 360.1 | 4882 | 11468 | 3166 | 2808 | 14296 | 12716 | 1932 | 8977 | 5054 / 3045 | oakland (1.5 km) |
| 11 | 28125, -14875 | 170.76 | 19.35 | 278.1 | 3835 | 9366 | 3138 | 2481 | 22433 | 6021 | 1170 | 4862 | 5749 / 3123 | peoria (2.8 km) |
| 12 | -61875, 21625 | 169.99 | 24.73 | 551.7 | 2071 | 5033 | 2111 | 2077 | 2340 | 1790 | 212 | 1339 | 1426 / 2249 | show_low (3.3 km) |
| 13 | -73375, 14625 | 168.70 | 13.65 | 439.7 | 2811 | 5996 | 2367 | 2322 | 5240 | 3918 | 613 | 3175 | 1808 / 2517 | flagstaff (2.9 km) |
| 14 | -23875, 41625 | 168.48 | 11.04 | 739.0 | 2033 | 4464 | 1494 | 1534 | 4798 | 2201 | 640 | 2051 | 2036 / 1835 | san_angelo (3.4 km) |
| 15 | -61875, 17625 | 167.13 | 21.97 | 689.5 | 2586 | 6065 | 2439 | 2239 | 3954 | 2982 | 380 | 1993 | 1875 / 2453 | gallup (2.0 km) |

### grid spots by placed model instances (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -38375, 23125 | 163.61 | 11.02 | 803.4 | 2154 | 3974 | 1664 | 1531 | 2634 | 2819 | 397 | 1914 | 1289 / 1805 | tucumcari (4.5 km) |
| 2 | -23375, 40625 | 167.28 | 16.05 | 748.4 | 2108 | 4413 | 1516 | 1542 | 4775 | 2371 | 645 | 2081 | 2141 / 1878 | san_angelo (3.5 km) |
| 3 | -63875, 18125 | 183.12 | 16.16 | 744.3 | 2496 | 6052 | 2365 | 2206 | 3787 | 2752 | 354 | 1966 | 2378 / 2733 | winslow (3.6 km) |
| 4 | -40875, 25125 | 134.22 | 10.64 | 706.7 | 1782 | 3036 | 1345 | 1267 | 1849 | 2317 | 310 | 1768 | 1335 / 1719 | roswell (4.9 km) |
| 5 | -20375, 40625 | 157.33 | 16.86 | 694.6 | 2012 | 4020 | 1426 | 1490 | 5504 | 2741 | 468 | 2053 | 1844 / 1808 | san_angelo (2.3 km) |
| 6 | -25375, 43125 | 156.12 | 15.05 | 689.1 | 2056 | 4413 | 1473 | 1473 | 5754 | 2552 | 683 | 2214 | 1895 / 1885 | fort_stockto (4.1 km) |
| 7 | -6875, -32875 | 125.55 | 12.91 | 678.1 | 2951 | 7683 | 2756 | 2292 | 9472 | 3501 | 664 | 2514 | 2302 / 2579 | watertown (1.9 km) |
| 8 | -35375, 24125 | 138.71 | 10.86 | 673.8 | 2439 | 4713 | 1851 | 1766 | 3568 | 2778 | 461 | 1845 | 1748 / 2253 | clovis (2.1 km) |
| 9 | -41375, 22125 | 116.82 | 12.32 | 673.2 | 1544 | 2805 | 1311 | 1246 | 1427 | 1888 | 198 | 1190 | 1305 / 1836 | tucumcari (6.4 km) |
| 10 | -60875, 17625 | 156.70 | 28.97 | 658.6 | 2291 | 5227 | 2192 | 2030 | 3114 | 2581 | 338 | 1765 | 2074 / 2548 | gallup (1.1 km) |
| 11 | -38875, 20125 | 117.94 | 12.16 | 646.5 | 1922 | 3763 | 1629 | 1516 | 2381 | 2411 | 322 | 1509 | 1652 / 2238 | tucumcari (3.5 km) |
| 12 | -64375, 21125 | 182.47 | 15.76 | 635.2 | 2160 | 5226 | 2158 | 2077 | 2299 | 2052 | 239 | 1561 | 1715 / 2484 | show_low (0.9 km) |
| 13 | -22375, 43625 | 141.39 | 17.85 | 634.2 | 1937 | 4130 | 1348 | 1461 | 4436 | 1907 | 409 | 1753 | 1806 / 1825 | san_angelo (1.8 km) |
| 14 | -26375, 39125 | 129.85 | 17.20 | 625.9 | 2109 | 4361 | 1506 | 1548 | 5098 | 2956 | 761 | 2373 | 1901 / 1861 | odessa (4.6 km) |
| 15 | -61875, 14625 | 115.18 | 9.50 | 624.1 | 2077 | 4660 | 1991 | 1812 | 3048 | 2489 | 306 | 1717 | 1759 / 2156 | gallup (3.0 km) |

### Barstow spot

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | barstow-spot (ots play --spot barstow) | 46.18 | 14.91 | 301.8 | 1726 | 3202 | 1496 | 1483 | 2152 | 2218 | 287 | 1904 | 3456 / 2197 | map base_map | base*:1726 |

# ETS2 (europe)

## europe cities at their `ots play --city` start, radius 5500 m

### cities by triangles drawn (estimate)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | dusseldorf | 133.34 | 50.98 | 218.7 | 3938 | 9859 | 3321 | 3171 | 16299 | 10876 | 1317 | 7191 | 7282 / 3750 | map base_map | base*:3938 |
| 2 | duisburg | 132.22 | 50.30 | 226.8 | 3812 | 9380 | 3303 | 3168 | 18038 | 11689 | 1367 | 7335 | 6363 / 3545 | map base_map | base*:3812 |
| 3 | dortmund | 118.27 | 44.65 | 197.5 | 3542 | 8940 | 3066 | 2944 | 12343 | 9889 | 1213 | 6563 | 6620 / 3594 | map base_map | base*:3542 |
| 4 | rotterdam | 123.11 | 43.87 | 195.8 | 3308 | 8728 | 3189 | 3136 | 24658 | 12397 | 1291 | 6593 | 7200 / 3619 | map base_map | base*:3308 |
| 5 | eindhoven | 140.36 | 41.93 | 219.0 | 3850 | 9698 | 3409 | 3206 | 25485 | 13886 | 1453 | 8144 | 8929 / 3862 | map base_map | base*:3850 |
| 6 | bern | 100.84 | 41.45 | 225.6 | 3079 | 8205 | 2717 | 2728 | 7272 | 5262 | 774 | 4782 | 5502 / 3114 | map base_map | base*:3079 |
| 7 | tirana | 96.77 | 40.51 | 250.9 | 3223 | 8351 | 2657 | 2684 | 16654 | 6790 | 484 | 2445 | 4829 / 3238 | map dlc_balkan_w | dlc_balkan_w:120 base*:3103 |
| 8 | durres | 90.25 | 38.30 | 225.3 | 3113 | 8065 | 2623 | 2641 | 16114 | 6252 | 454 | 2251 | 4827 / 3223 | map dlc_balkan_w | dlc_balkan_w:114 base*:2999 |
| 9 | zenica | 117.02 | 37.76 | 311.3 | 3152 | 10016 | 2616 | 2635 | 15023 | 7131 | 723 | 3558 | 5790 / 3248 | map dlc_balkan_w | dlc_balkan_w:83 base*:3069 |
| 10 | koln | 121.96 | 36.71 | 220.1 | 3705 | 9126 | 3161 | 3008 | 11231 | 8528 | 1104 | 6046 | 6103 / 3612 | map base_map | base*:3705 |
| 11 | novo_mesto | 116.04 | 35.24 | 285.0 | 3890 | 9623 | 2882 | 2777 | 16595 | 11360 | 1060 | 5023 | 5740 / 3224 | map dlc_balkan_w | dlc_balkan_w:39 base*:3851 |
| 12 | antwerp | 93.05 | 34.28 | 145.2 | 2944 | 7100 | 2862 | 2705 | 17850 | 9255 | 1099 | 5376 | 5442 / 3246 | map base_map | base*:2944 |
| 13 | rijeka | 91.55 | 33.87 | 198.9 | 3228 | 8860 | 2604 | 2513 | 10676 | 8402 | 661 | 3508 | 3781 / 2750 | map base_map | dlc_balkan_w:18 base*:3210 |
| 14 | beograd | 91.63 | 33.38 | 206.2 | 3555 | 8195 | 2392 | 2442 | 17087 | 8151 | 1058 | 4402 | 4725 / 3095 | map dlc_balkan_w | dlc_balkan_e:87 dlc_balkan_w:61 base*:3407 |
| 15 | ljubljana | 122.94 | 31.65 | 276.3 | 4156 | 10582 | 3008 | 2786 | 16828 | 11960 | 1102 | 5285 | 5442 / 3132 | map base_map | dlc_balkan_w:23 base*:4133 |

### cities by triangles at LOD 0

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | eindhoven | 140.36 | 41.93 | 219.0 | 3850 | 9698 | 3409 | 3206 | 25485 | 13886 | 1453 | 8144 | 8929 / 3862 | map base_map | base*:3850 |
| 2 | dusseldorf | 133.34 | 50.98 | 218.7 | 3938 | 9859 | 3321 | 3171 | 16299 | 10876 | 1317 | 7191 | 7282 / 3750 | map base_map | base*:3938 |
| 3 | duisburg | 132.22 | 50.30 | 226.8 | 3812 | 9380 | 3303 | 3168 | 18038 | 11689 | 1367 | 7335 | 6363 / 3545 | map base_map | base*:3812 |
| 4 | rotterdam | 123.11 | 43.87 | 195.8 | 3308 | 8728 | 3189 | 3136 | 24658 | 12397 | 1291 | 6593 | 7200 / 3619 | map base_map | base*:3308 |
| 5 | ljubljana | 122.94 | 31.65 | 276.3 | 4156 | 10582 | 3008 | 2786 | 16828 | 11960 | 1102 | 5285 | 5442 / 3132 | map base_map | dlc_balkan_w:23 base*:4133 |
| 6 | koln | 121.96 | 36.71 | 220.1 | 3705 | 9126 | 3161 | 3008 | 11231 | 8528 | 1104 | 6046 | 6103 / 3612 | map base_map | base*:3705 |
| 7 | dortmund | 118.27 | 44.65 | 197.5 | 3542 | 8940 | 3066 | 2944 | 12343 | 9889 | 1213 | 6563 | 6620 / 3594 | map base_map | base*:3542 |
| 8 | zenica | 117.02 | 37.76 | 311.3 | 3152 | 10016 | 2616 | 2635 | 15023 | 7131 | 723 | 3558 | 5790 / 3248 | map dlc_balkan_w | dlc_balkan_w:83 base*:3069 |
| 9 | novo_mesto | 116.04 | 35.24 | 285.0 | 3890 | 9623 | 2882 | 2777 | 16595 | 11360 | 1060 | 5023 | 5740 / 3224 | map dlc_balkan_w | dlc_balkan_w:39 base*:3851 |
| 10 | klagenfurt | 114.61 | 24.49 | 253.7 | 3854 | 8764 | 2731 | 2584 | 11436 | 8934 | 929 | 4788 | 5441 / 3030 | map base_map | dlc_balkan_w:6 base*:3848 |
| 11 | maribor | 108.75 | 26.20 | 275.4 | 3721 | 8212 | 2639 | 2549 | 14945 | 9996 | 1040 | 4769 | 5192 / 3076 | map base_map | dlc_balkan_w:28 base*:3693 |
| 12 | sarajevo | 106.26 | 27.21 | 298.3 | 3092 | 9626 | 2589 | 2665 | 13263 | 5696 | 585 | 2916 | 5067 / 3157 | map dlc_balkan_w | dlc_balkan_w:82 base*:3010 |
| 13 | karakaj | 106.16 | 21.45 | 220.8 | 3398 | 9304 | 2713 | 2754 | 16466 | 8147 | 874 | 4027 | 4675 / 3034 | map dlc_balkan_w | dlc_balkan_w:87 base*:3311 |
| 14 | zurich | 104.45 | 30.57 | 217.7 | 3244 | 7388 | 2674 | 2642 | 6230 | 5161 | 712 | 4292 | 4892 / 3093 | map base_map | base*:3244 |
| 15 | liege | 104.40 | 23.00 | 176.7 | 3670 | 8628 | 3272 | 3156 | 18843 | 8963 | 1130 | 5665 | 6969 / 3756 | map base_map | base*:3670 |

### cities by placed model instances

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | zenica | 117.02 | 37.76 | 311.3 | 3152 | 10016 | 2616 | 2635 | 15023 | 7131 | 723 | 3558 | 5790 / 3248 | map dlc_balkan_w | dlc_balkan_w:83 base*:3069 |
| 2 | sarajevo | 106.26 | 27.21 | 298.3 | 3092 | 9626 | 2589 | 2665 | 13263 | 5696 | 585 | 2916 | 5067 / 3157 | map dlc_balkan_w | dlc_balkan_w:82 base*:3010 |
| 3 | mostar | 101.21 | 25.03 | 296.1 | 3022 | 8437 | 2487 | 2493 | 11724 | 5709 | 555 | 2750 | 5421 / 3151 | map dlc_balkan_w | dlc_balkan_w:90 base*:2932 |
| 4 | novo_mesto | 116.04 | 35.24 | 285.0 | 3890 | 9623 | 2882 | 2777 | 16595 | 11360 | 1060 | 5023 | 5740 / 3224 | map dlc_balkan_w | dlc_balkan_w:39 base*:3851 |
| 5 | bihac | 102.28 | 17.86 | 282.8 | 3175 | 8045 | 2529 | 2641 | 8988 | 7103 | 793 | 3297 | 5046 / 3120 | map dlc_balkan_w | dlc_balkan_w:59 base*:3116 |
| 6 | ljubljana | 122.94 | 31.65 | 276.3 | 4156 | 10582 | 3008 | 2786 | 16828 | 11960 | 1102 | 5285 | 5442 / 3132 | map base_map | dlc_balkan_w:23 base*:4133 |
| 7 | maribor | 108.75 | 26.20 | 275.4 | 3721 | 8212 | 2639 | 2549 | 14945 | 9996 | 1040 | 4769 | 5192 / 3076 | map base_map | dlc_balkan_w:28 base*:3693 |
| 8 | klagenfurt | 114.61 | 24.49 | 253.7 | 3854 | 8764 | 2731 | 2584 | 11436 | 8934 | 929 | 4788 | 5441 / 3030 | map base_map | dlc_balkan_w:6 base*:3848 |
| 9 | salzburg | 94.45 | 19.65 | 253.1 | 2716 | 5164 | 1936 | 1932 | 4589 | 4569 | 630 | 3792 | 4149 / 2562 | map base_map | base*:2716 |
| 10 | tirana | 96.77 | 40.51 | 250.9 | 3223 | 8351 | 2657 | 2684 | 16654 | 6790 | 484 | 2445 | 4829 / 3238 | map dlc_balkan_w | dlc_balkan_w:120 base*:3103 |
| 11 | geneve | 85.95 | 26.83 | 243.4 | 2866 | 6420 | 2450 | 2454 | 8554 | 5852 | 732 | 4076 | 4226 / 2898 | map base_map | base*:2866 |
| 12 | nis | 74.28 | 20.17 | 239.3 | 3428 | 7323 | 2410 | 2487 | 8444 | 5405 | 767 | 3359 | 4394 / 2945 | map base_map | dlc_balkan_e:149 dlc_balkan_w:50 base*:3229 |
| 13 | niksic | 86.39 | 29.44 | 239.2 | 3223 | 9222 | 2666 | 2772 | 9131 | 4768 | 411 | 2844 | 4975 / 3267 | map dlc_balkan_w | dlc_balkan_w:115 base*:3108 |
| 14 | hamburg | 102.11 | 25.89 | 233.6 | 2337 | 5697 | 2024 | 2000 | 5579 | 4553 | 748 | 4319 | 3740 / 2473 | map base_map | base*:2337 |
| 15 | skopje | 79.18 | 24.64 | 231.7 | 3218 | 8794 | 2536 | 2647 | 12833 | 7014 | 671 | 3267 | 5751 / 3371 | map dlc_balkan_w | dlc_balkan_w:76 dlc_balkan_e:4 base*:3138 |

### cities by texture memory (full chains)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | eindhoven | 140.36 | 41.93 | 219.0 | 3850 | 9698 | 3409 | 3206 | 25485 | 13886 | 1453 | 8144 | 8929 / 3862 | map base_map | base*:3850 |
| 2 | dusseldorf | 133.34 | 50.98 | 218.7 | 3938 | 9859 | 3321 | 3171 | 16299 | 10876 | 1317 | 7191 | 7282 / 3750 | map base_map | base*:3938 |
| 3 | duisburg | 132.22 | 50.30 | 226.8 | 3812 | 9380 | 3303 | 3168 | 18038 | 11689 | 1367 | 7335 | 6363 / 3545 | map base_map | base*:3812 |
| 4 | liege | 104.40 | 23.00 | 176.7 | 3670 | 8628 | 3272 | 3156 | 18843 | 8963 | 1130 | 5665 | 6969 / 3756 | map base_map | base*:3670 |
| 5 | rotterdam | 123.11 | 43.87 | 195.8 | 3308 | 8728 | 3189 | 3136 | 24658 | 12397 | 1291 | 6593 | 7200 / 3619 | map base_map | base*:3308 |
| 6 | koln | 121.96 | 36.71 | 220.1 | 3705 | 9126 | 3161 | 3008 | 11231 | 8528 | 1104 | 6046 | 6103 / 3612 | map base_map | base*:3705 |
| 7 | dortmund | 118.27 | 44.65 | 197.5 | 3542 | 8940 | 3066 | 2944 | 12343 | 9889 | 1213 | 6563 | 6620 / 3594 | map base_map | base*:3542 |
| 8 | brussel | 93.09 | 29.28 | 185.4 | 3203 | 7482 | 3051 | 2896 | 17175 | 8859 | 1124 | 5448 | 4563 / 3200 | map base_map | base*:3203 |
| 9 | ljubljana | 122.94 | 31.65 | 276.3 | 4156 | 10582 | 3008 | 2786 | 16828 | 11960 | 1102 | 5285 | 5442 / 3132 | map base_map | dlc_balkan_w:23 base*:4133 |
| 10 | novo_mesto | 116.04 | 35.24 | 285.0 | 3890 | 9623 | 2882 | 2777 | 16595 | 11360 | 1060 | 5023 | 5740 / 3224 | map dlc_balkan_w | dlc_balkan_w:39 base*:3851 |
| 11 | niksic | 86.39 | 29.44 | 239.2 | 3223 | 9222 | 2666 | 2772 | 9131 | 4768 | 411 | 2844 | 4975 / 3267 | map dlc_balkan_w | dlc_balkan_w:115 base*:3108 |
| 12 | bijelo_polje | 79.22 | 24.98 | 206.6 | 3048 | 9305 | 2591 | 2758 | 7664 | 4811 | 439 | 2992 | 5597 / 3343 | map dlc_balkan_w | dlc_balkan_w:89 base*:2959 |
| 13 | karakaj | 106.16 | 21.45 | 220.8 | 3398 | 9304 | 2713 | 2754 | 16466 | 8147 | 874 | 4027 | 4675 / 3034 | map dlc_balkan_w | dlc_balkan_w:87 base*:3311 |
| 14 | tuzla | 103.48 | 26.34 | 223.0 | 3438 | 9938 | 2692 | 2734 | 16068 | 7752 | 823 | 3487 | 5620 / 3162 | map dlc_balkan_w | dlc_balkan_w:83 base*:3355 |
| 15 | bern | 100.84 | 41.45 | 225.6 | 3079 | 8205 | 2717 | 2728 | 7272 | 5262 | 774 | 4782 | 5502 / 3114 | map base_map | base*:3079 |

### grid spots by triangles drawn (estimate) (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -13875, -5375 | 132.31 | 52.64 | 225.2 | 3847 | 9561 | 3310 | 3195 | 17081 | 11432 | 1368 | 7355 | 6472 / 3581 | dusseldorf (0.8 km) |
| 2 | -20375, -8875 | 110.20 | 49.08 | 176.1 | 2897 | 7659 | 2941 | 2870 | 22512 | 11395 | 1203 | 6239 | 7874 / 3691 | rotterdam (1.5 km) |
| 3 | -16875, -9875 | 119.22 | 45.80 | 209.2 | 3494 | 8922 | 3302 | 3206 | 21288 | 11417 | 1245 | 6427 | 7258 / 3689 | rotterdam (2.2 km) |
| 4 | -10875, -3875 | 113.85 | 44.92 | 212.4 | 3263 | 7916 | 2792 | 2663 | 8957 | 7994 | 1025 | 5766 | 6228 / 3571 | koln (2.2 km) |
| 5 | -20375, -5875 | 120.89 | 44.74 | 192.6 | 3132 | 8097 | 3057 | 2932 | 24344 | 11833 | 1357 | 6820 | 7556 / 3644 | antwerp (2.5 km) |
| 6 | 38625, 54125 | 91.72 | 42.96 | 242.4 | 3123 | 7818 | 2651 | 2679 | 15567 | 5664 | 458 | 2439 | 3225 / 2958 | fier (0.9 km) |
| 7 | 31125, 36125 | 101.82 | 42.68 | 258.9 | 3138 | 9701 | 2594 | 2664 | 14463 | 6284 | 681 | 3219 | 5929 / 3281 | sarajevo (2.2 km) |
| 8 | -11875, 20125 | 101.29 | 42.52 | 226.6 | 3085 | 8207 | 2722 | 2748 | 7297 | 5264 | 793 | 4840 | 5242 / 3092 | bern (0.5 km) |
| 9 | 38125, 50625 | 95.74 | 42.47 | 246.0 | 3193 | 8425 | 2622 | 2651 | 16577 | 6727 | 499 | 2460 | 4826 / 3223 | tirana (0.7 km) |
| 10 | 14125, 27625 | 102.56 | 42.02 | 223.6 | 3805 | 10087 | 2892 | 2731 | 12556 | 9877 | 774 | 4046 | 5026 / 3042 | ljubljana (2.1 km) |
| 11 | -16875, -6875 | 140.46 | 41.92 | 218.0 | 3864 | 9629 | 3374 | 3174 | 25154 | 13813 | 1465 | 8243 | 8929 / 3862 | eindhoven (0.2 km) |
| 12 | -10875, -6875 | 112.61 | 39.84 | 191.5 | 3379 | 8431 | 2930 | 2830 | 10829 | 9215 | 1118 | 6255 | 6844 / 3632 | dortmund (0.5 km) |
| 13 | -8875, 19625 | 105.34 | 38.86 | 241.4 | 3199 | 8073 | 2736 | 2753 | 7150 | 5441 | 777 | 4878 | 4950 / 3030 | zurich (2.0 km) |
| 14 | -13875, -8375 | 124.05 | 38.46 | 216.5 | 3704 | 9275 | 3293 | 3194 | 18165 | 11494 | 1328 | 7110 | 7634 / 3797 | duisburg (1.9 km) |
| 15 | 36125, 48125 | 95.10 | 37.99 | 220.5 | 3355 | 9236 | 2745 | 2777 | 16953 | 7310 | 554 | 2963 | 5328 / 3200 | podgorica (3.2 km) |

### grid spots by triangles at LOD 0 (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -17875, -6375 | 145.52 | 39.82 | 221.0 | 3964 | 10088 | 3473 | 3270 | 27617 | 14099 | 1528 | 8105 | 7040 / 3561 | eindhoven (1.2 km) |
| 2 | -14375, -3875 | 139.35 | 46.62 | 227.1 | 4126 | 10270 | 3419 | 3290 | 18192 | 11759 | 1388 | 7477 | 7282 / 3750 | dusseldorf (1.1 km) |
| 3 | -14875, -6875 | 134.79 | 46.66 | 221.9 | 3848 | 9613 | 3346 | 3194 | 20317 | 12303 | 1389 | 7335 | 8743 / 3889 | duisburg (1.1 km) |
| 4 | -17375, -9375 | 128.61 | 44.53 | 211.7 | 3598 | 9212 | 3317 | 3209 | 23528 | 12527 | 1347 | 6897 | 7105 / 3671 | rotterdam (1.6 km) |
| 5 | -17375, -3375 | 127.55 | 31.11 | 206.3 | 4088 | 9984 | 3480 | 3315 | 23240 | 12160 | 1361 | 7166 | 8971 / 3898 | liege (2.5 km) |
| 6 | 27625, 37125 | 126.89 | 31.45 | 330.0 | 3373 | 10007 | 2695 | 2695 | 16052 | 8062 | 827 | 4038 | 5695 / 3219 | zenica (1.4 km) |
| 7 | 15625, 26625 | 125.97 | 34.71 | 287.5 | 4160 | 10825 | 3018 | 2809 | 16813 | 12201 | 1082 | 5240 | 5825 / 3206 | ljubljana (0.7 km) |
| 8 | -11875, -5875 | 124.07 | 46.23 | 208.8 | 3645 | 9259 | 3179 | 3034 | 13179 | 10140 | 1253 | 6789 | 6620 / 3594 | dortmund (1.1 km) |
| 9 | 29625, 33625 | 122.40 | 31.15 | 277.4 | 3552 | 10519 | 2763 | 2794 | 17986 | 9070 | 973 | 4157 | 4217 / 2954 | tuzla (2.5 km) |
| 10 | -20375, -3875 | 120.98 | 34.24 | 209.4 | 3308 | 8439 | 3168 | 3044 | 24052 | 11823 | 1383 | 6778 | 7877 / 3775 | brussel (2.2 km) |
| 11 | 38625, 47125 | 119.21 | 27.00 | 283.9 | 3687 | 10896 | 2916 | 2870 | 20497 | 9261 | 769 | 4221 | 6384 / 3321 | tirana (4.2 km) |
| 12 | -14375, -9875 | 117.63 | 29.10 | 209.6 | 3665 | 9075 | 3290 | 3160 | 20012 | 11951 | 1294 | 6889 | 5885 / 3513 | duisburg (3.4 km) |
| 13 | 14125, 23125 | 117.20 | 24.09 | 262.9 | 3824 | 8628 | 2711 | 2560 | 11602 | 8761 | 919 | 4812 | 5441 / 3030 | klagenfurt (0.2 km) |
| 14 | -20875, -7875 | 115.47 | 42.98 | 162.0 | 3042 | 7960 | 3032 | 2930 | 23048 | 11793 | 1304 | 6489 | 7411 / 3668 | rotterdam (2.5 km) |
| 15 | 11625, 19125 | 114.67 | 19.03 | 292.5 | 2972 | 6688 | 2050 | 2057 | 5859 | 6062 | 723 | 4472 | 5326 / 2864 | salzburg (4.0 km) |

### grid spots by placed model instances (3 km apart)

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | nearest city |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 29125, 39625 | 112.85 | 29.01 | 338.0 | 3028 | 8855 | 2556 | 2573 | 11593 | 5781 | 543 | 2790 | 5823 / 3195 | mostar (1.5 km) |
| 2 | 27125, 37125 | 126.53 | 31.32 | 328.8 | 3414 | 10024 | 2720 | 2692 | 15837 | 8248 | 868 | 4175 | 5347 / 3106 | zenica (1.8 km) |
| 3 | 2125, -54375 | 70.73 | 14.89 | 305.0 | 2467 | 5945 | 2135 | 2121 | 8318 | 5118 | 709 | 3682 | 2329 / 2242 | oslo (3.7 km) |
| 4 | 32625, 41125 | 112.57 | 23.25 | 300.6 | 3410 | 10630 | 2756 | 2819 | 11384 | 5861 | 612 | 3406 | 5735 / 3255 | niksic (2.4 km) |
| 5 | 22625, 34625 | 103.58 | 21.56 | 300.2 | 2992 | 7225 | 2425 | 2554 | 8934 | 6014 | 682 | 3168 | 4468 / 2961 | bihac (2.4 km) |
| 6 | 29125, 34625 | 118.36 | 35.47 | 299.3 | 3326 | 10159 | 2677 | 2726 | 16420 | 7807 | 868 | 3898 | 5443 / 3139 | zenica (1.6 km) |
| 7 | 19125, 29625 | 106.55 | 29.78 | 297.8 | 3492 | 8769 | 2730 | 2721 | 13402 | 9658 | 950 | 3940 | 4682 / 3060 | novo_mesto (3.0 km) |
| 8 | 11625, 19125 | 114.67 | 19.03 | 292.5 | 2972 | 6688 | 2050 | 2057 | 5859 | 6062 | 723 | 4472 | 5326 / 2864 | salzburg (4.0 km) |
| 9 | 17125, 26625 | 119.85 | 32.39 | 291.6 | 4026 | 9829 | 2917 | 2779 | 17123 | 11673 | 1139 | 5251 | 5470 / 3118 | novo_mesto (1.2 km) |
| 10 | -12375, 24125 | 98.72 | 22.87 | 288.1 | 3025 | 7563 | 2626 | 2645 | 7686 | 4777 | 676 | 4553 | 5485 / 3128 | bern (3.7 km) |
| 11 | 38625, 46625 | 117.65 | 26.92 | 287.1 | 3652 | 10800 | 2897 | 2879 | 19332 | 8688 | 744 | 4181 | 5934 / 3232 | podgorica (4.4 km) |
| 12 | 2125, -57375 | 61.22 | 13.66 | 286.9 | 2557 | 6590 | 2297 | 2308 | 7627 | 4215 | 563 | 2736 | 2236 / 2415 | lillehammer (2.9 km) |
| 13 | 18625, 22625 | 111.76 | 24.05 | 283.1 | 3641 | 7937 | 2596 | 2524 | 14182 | 9503 | 998 | 4680 | 4524 / 2888 | maribor (0.6 km) |
| 14 | 20125, 32625 | 96.37 | 21.46 | 280.3 | 3146 | 7758 | 2520 | 2621 | 8540 | 6758 | 777 | 3132 | 5046 / 3120 | bihac (0.9 km) |
| 15 | 24125, 38125 | 106.23 | 20.91 | 279.5 | 2974 | 7878 | 2481 | 2537 | 10898 | 6461 | 638 | 3232 | 5088 / 2988 | split (3.2 km) |

### Barstow spot

| # | place | tris LOD0 (M) | tris drawn est (M) | placed inst (k) | models | materials | textures | tex MiB | lights | sign | prefab | road lanes | loaded MiB mesh / tex | archives (unique models) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | barstow-spot (ots play --spot barstow) | 0.00 | 0.00 | 0.0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 | map - | base*:0 |

