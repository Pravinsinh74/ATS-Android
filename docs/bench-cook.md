# Cooked cache: size, codecs and load numbers (ATS)

Measured 2026-12-05 with `crates/wts-cook/examples/loadbench.rs` and `wts-cook all`, release
builds, BelowNormal priority, on the owner's PC while other sessions were building. Sizes are
exact. Timings moved by up to 3x between single runs, so each timing below is the median of 7
passes inside one run, and differences under about 20% are noise.

- Baseline: the cooker at commit 5e3ffa4 (every blob zstd level 3), cooked into a scratch cache.
- After (round 1): cooker version 2 (textures and materials zstd 9, meshes index filter + zstd 19).
- Both cooks cover the same scope: every model, material and texture the ATS sector files name.
- Read backend: `wts-jobs` unbuffered reads, "overlapped + completion port", 31 job threads.
- "Ready" means decoded cooked bytes: the form the renderer copies to the GPU without more work.

## Round 2: cooker version 3, the current default

Measured later on 2026-12-05, same tools, with two to three other heavy jobs running on the PC
the whole time. The sections after this one are round 1 and stay as measured; their "after"
setting (zstd 9, mesh index filter + zstd 19) is now the opt-in `wts-cook all --small`.

What changed against the baseline cook (commit 5e3ffa4):

- zstd stays at level 3 for everything (cold cook time counts for more than disk, owner decision).
- Block-compressed textures go through a lossless block-field shuffle before zstd (below).
- Textures that are not block-compressed are stored exactly as the game ships them, every
  level, no BC7. Two-channel 16-bit normals keep their 16 bits (`Format::Rg16`).
- Materials and every blob of at most 4 KiB go to their own pack, `packs/pack-small.wtsp`
  (51 MiB for ATS), and `store::read_plan` groups nearby blobs into one read.

### Cook

| | Baseline | Version 3 default |
|---|---|---|
| Cold cook (empty cache), every run | 30.7 s | 34.0 s, 47.5 s (and 37.0 s, 51.2 s before the shuffle was on) |
| of which models / textures, fastest run | 13.0 s / 14.2 s | 17.3 s / 13.6 s |
| Warm cook (nothing changed) | 2.3, 2.5, 5.2 s | 2.4, 2.9 s |
| Cache size | 11.238 GiB | 10.390 GiB (7.5% smaller) |
| Textures stored | 9.203 GiB | 8.359 GiB |
| Entries / failed / missing | 146,874 / 0 / 2 | 146,874 / 0 / 2 (the same two) |
| `wts-cook verify` | not run | 0 bad, 21.87 GiB decoded in 3.69 s |

The cooker does no more work than the baseline did: the shuffle is one pass over the bytes
(0.07 s against 0.08 s for the 500-texture sample on all cores) and the exact textures skip the
BC7 encoder. The cold cook times above still came out 3 to 20 s over the baseline's 30.7 s. The
same build gave 34.0 and 47.5 s for the same work, so the spread is the load on the PC, and
this session cannot show the cook is within noise of 31 s more tightly than "34 s on its best
run". The models stage does the same work as the baseline (same 1.990 GiB stored) and ran
13.0 to 23.3 s.

### Block-field shuffle against plain zstd (500 textures, 190.8 MiB ready)

Inside each mip level the fields of the BC blocks are regrouped: all first endpoints, then all
second endpoints, then all index bits. Same bytes in another order, undone after zstd on load.
The idea and groupings follow the lossless "shuffle" step of Microsoft's Game Asset
Conditioning Library (MIT), whose README gives "up to a relative 10% reduction"; the code is
our own (`codec::tex_shuffle`). Every blob of the sample was checked to come back byte for byte.

| zstd level | Format | Textures | zstd MiB | shuffle + zstd MiB | Change |
|---|---|---|---|---|---|
| 3 | BC1 | 163 | 13.68 | 12.51 | -8.6% |
| 3 | BC3 | 219 | 68.28 | 58.95 | -13.7% |
| 3 | BC4 | 48 | 2.46 | 2.45 | -0.3% |
| 3 | BC5 | 68 | 37.19 | 36.34 | -2.3% |
| 3 | all 500 | 500 | 121.62 | 110.26 | -9.3% |
| 9 | all 500 | 500 | 117.25 | 108.15 | -7.8% |

| | zstd 3 | shuffle + zstd 3 |
|---|---|---|
| Encode, 500 textures, all cores | 0.07 s | 0.08 s |
| Decode, 1 thread (level 3 run / level 9 run) | 924 / 942 MiB/s | 735 / 922 MiB/s |
| Decode, job threads, 190.8 MiB (level 3 run / level 9 run) | 33.0 / 21.8 ms | 35.9 / 23.6 ms |
| Whole ATS cache | 11.235 GiB | 10.390 GiB |

Shuffle + zstd 3 stores less than plain zstd 9 (110.26 against 117.25 MiB) at the cook speed
of level 3. The decode costs 2 to 20% more per thread. Adopted as the default because the
sector load below is not slower with it; `--no-tex-shuffle` turns it off. BC4 and BC5 gain
little; BC7 has no layout here and is left alone (ATS has no BC7 sources).

### First sector of the gate route, per-blob against grouped reads

The same sector set as in round 1 (7,337 blobs, 1,877 MiB ready). "Per blob" is the round 1
method: one 4 KiB-aligned read per blob. "Grouped" merges blobs of one pack that lie within
256 KiB of each other into one read of at most 16 MiB. Each cell is the median of 7 passes;
the plain and the shuffled cache were run alternately, two runs each with two rows each, so
every variant has four medians (28 passes).

Read + decode, whole sector in one batch, ms:

| Cache | Reads | Requests | Read MiB | Four medians | Median of those | Fastest and slowest single pass |
|---|---|---|---|---|---|---|
| plain zstd 3 | per blob | 7,338 | 1,197 | 773, 809, 834, 719 | 791 | 612 to 2,004 |
| plain zstd 3 | grouped | 2,355 | 1,268 | 409, 566, 625, 359 | 487 | 342 to 1,530 |
| shuffle + zstd 3 (default) | per blob | 7,337 | 1,080 | 738, 802, 661, 805 | 770 | 552 to 1,794 |
| shuffle + zstd 3 (default) | grouped | 2,297 | 1,149 | 373, 417, 392, 408 | **400** | 335 to 2,346 |

The load number is 0.40 s (four medians 0.37 to 0.42 s) against 0.60 s for the round 1
baseline and against 0.66 to 0.83 s for per-blob reads in these same runs. The PC was busier
than in round 1: per-blob reads of the plain cache took 0.72 to 0.83 s here and 0.60 s then.
Single passes still spike to 1 to 2 s when another job takes the disk or the cores.

By class, shuffled cache, one run (median, fastest to slowest pass, ms):

| Set | Reads | Requests | Read ms | Read + decode ms |
|---|---|---|---|---|
| meshes | per blob | 1,468 | 139.5 | 143.8 (123.0 to 160.5) |
| meshes | grouped | 750 | 91.0 | 100.9 (89.6 to 106.9) |
| materials | per blob | 3,717 | 200.6 | 207.6 (176.3 to 244.3) |
| materials | grouped | 2 | 4.7 | 12.3 (12.0 to 33.6) |
| textures | per blob | 2,152 | 369.8 | 438.3 (324.8 to 1,452.6) |
| textures | grouped | 1,545 | 323.2 | 764.9 (455.2 to 1,055.4) |

Materials were the cost: 3,717 requests for 1.3 MiB became 2 requests of 20 MiB and went from
about 205 ms to 12 ms. The texture rows of this run are too noisy to rank (the other run had
grouped textures at 297 ms against 401 ms per blob on the plain cache).

The number still includes and leaves out what round 1 lists. The grouped read plan lives in
`wts-cook` (`store::read_plan`) and the bench; the engine's loader uses it since 2026-12-05 for materials, models and textures (`Store::read_many`; numbers in `docs/bench-load.md`).

### Exact textures

ATS: the 36 textures that are not block-compressed are now stored as BGRA8 with every source
level: 0.035 GiB ready and 0.004 GiB on disk, where the BC7 versions took 0.009 and 0.002.
Their error is zero by construction (the source bytes are copied).

ETS2, counted from the game files against its existing cache (cooker version 1, 24.965 GiB):

| Textures not block-compressed | Source pixels | In the cache now as BC7 (ready / stored) | Stored exactly with zstd 3 | Extra on disk |
|---|---|---|---|---|
| 909 | 3,361.2 MiB | 840.4 / 177.7 MiB | 393.9 MiB | +216.1 MiB (0.85% of the cache) |

6 of the 909 are the two-channel 16-bit truck normals (31.0 MiB of 16-bit levels). The ETS2
cache itself was not re-cooked in this session.

## Cook (round 1)

| | Baseline | After |
|---|---|---|
| Cold cook (empty cache) | 30.7 s | 98.2 s |
| of which models / textures | 13.0 s / 14.2 s | 55.0 s / 40.7 s |
| Warm cook (nothing changed), three runs | 2.3, 2.5, 5.2 s | 2.6, 5.0, 6.2 s |
| Cache size | 11.238 GiB | 10.257 GiB (8.7% smaller) |
| Entries / failed / missing | 146,874 / 0 / 2 | 146,874 / 0 / 2 |
| `wts-cook verify` (decode every blob) | not run | 0 bad, 21.84 GiB in 2.71 s |

The 2 missing sources are the same in both: `/model/rock/hills/ut_hill_eroded1_gs.tobj` and
`/prefab/corners/kerb_change_us_divide_0_3_freeway_0_4_freeway_0_2_freeway_in_right_120m.pmd`.

## Cache bytes by class

| Class | Blobs | Ready GiB | Baseline GiB | After GiB | After ratio |
|---|---|---|---|---|---|
| meshes | 44,607 | 6.172 | 1.990 | 1.355 | 4.55 |
| materials | 59,122 | 0.035 | 0.019 | 0.019 | 1.87 |
| textures BC1 linear (passed through) | 2,278 | 0.138 | 0.060 | 0.056 | 2.47 |
| textures BC1 sRGB (passed through) | 12,532 | 1.666 | 1.157 | 1.092 | 1.53 |
| textures BC2 sRGB (passed through) | 13 | 0.003 | 0.001 | 0.001 | 3.20 |
| textures BC3 linear (passed through) | 6,645 | 0.844 | 0.163 | 0.152 | 5.55 |
| textures BC3 sRGB (passed through) | 11,314 | 7.836 | 4.673 | 4.445 | 1.76 |
| textures BC4 (passed through) | 3,888 | 0.755 | 0.542 | 0.538 | 1.40 |
| textures BC5 (passed through) | 5,334 | 3.626 | 2.607 | 2.575 | 1.41 |
| textures BGRA8 -> BC7 (encoded) | 36 | 0.009 | 0.002 | 0.002 | 5.0 |
| other (index, report, pack padding) | | | 0.023 | 0.021 | |
| total | 145,769 | 21.084 | 11.238 | 10.257 | 2.06 |

Textures are 86% of the cache and 42,004 of 42,040 are already block-compressed by SCS. Those
pass through byte for byte; only the zstd wrapper around them changed.

## Read sample: 500 textures and 500 meshes

The same 500 + 500 paths in both caches (every 84th texture and every 89th mesh by path hash).

| Set | Cache | On disk MiB | Ready MiB | Read ms | Decode ms (job threads) | Decode MiB/s ready (job threads) | Decode MiB/s ready (1 thread) | Read+decode ms | Ready for upload MiB/s |
|---|---|---|---|---|---|---|---|---|---|
| textures | baseline | 121.6 | 190.8 | 54.3 | 13.0 | 14,661 | 1,256 | 59.1 | 3,230 |
| textures | after | 117.2 | 190.8 | 52.9 | 15.2 | 12,522 | 1,229 | 58.4 | 3,264 |
| meshes | baseline | 24.7 | 78.3 | 44.2 | 5.6 | 14,033 | 1,025 | 46.1 | 1,698 |
| meshes | after | 16.6 | 78.3 | 44.5 | 7.6 | 10,270 | 852 | 46.0 | 1,702 |

Read and decode overlap in the last two columns: each blob is decoded on a job thread as its
read completes. The read time does not follow the byte count (meshes: a third fewer bytes, same
44 ms), so at this sample size the cost is per request, not per byte.

## First sector of the Barstow gate route (the "load" number)

Sector (-26, 4), the one holding the first point of `bench/route-ats-gate.json`. The set is
every cooked mesh the sector package names (1,468), the materials of every look of those
meshes (3,717) and the textures those materials name (2,151): 7,336 blobs, 1,872 MiB ready.

| Set | Cache | On disk MiB | Read ms | Decode ms (job threads) | Read+decode ms | Ready for upload MiB/s |
|---|---|---|---|---|---|---|
| meshes | baseline | 58.0 | 123.4 | 12.9 | 133.0 | 1,504 |
| meshes | after | 38.8 | 114.5 | 16.6 | 127.4 | 1,570 |
| materials | baseline | 1.3 | 156.4 | 1.6 | 153.5 | 15 |
| materials | after | 1.2 | 186.9 | 1.7 | 203.8 | 11 |
| textures | baseline | 1,107.3 | 315.9 | 108.0 | 328.3 | 5,086 |
| textures | after | 1,064.9 | 316.0 | 89.5 | 332.7 | 5,018 |
| all, one batch | baseline | 1,166.5 | 565.9 | 92.3 | **602.1** | 3,109 |
| all, one batch | after | 1,104.9 | 659.5 | 132.0 | **703.1** | 2,663 |

The load number is 0.60 s on the baseline cache and 0.70 s on the new one. The new cache is
not faster here. The gap sits in the read phase (566 against 660 ms for 5% fewer bytes), which
the codec cannot cause, so it is run-to-run noise from the shared PC; the per-class rows go both
ways. The decode side costs at most 0.13 s of job-thread wall time either way.

What the number includes: unbuffered reads of every blob (they bypass the OS file cache, so a warm cache does not help) and decoding them to ready bytes on job threads, as one batch.
What it leaves out: opening the game archives and definitions, building the sector package
(0.73 to 0.77 s cold in the same run, cached afterwards), GPU upload, shader and pipeline
creation, neighbor sectors, the truck, UI and all game logic. The game's 25 to 36 s
(`docs/bench.md`) covers all of those, so the two are not the same measurement.

One finding for the streaming side: 3,717 material blobs totaling 1.3 MiB take 150 to 200 ms to
read, longer than 58 MiB of meshes. Small blobs pay a fixed cost per request.

## Codec comparison (sample of 500 + 500 from the first cache)

Ratio is ready bytes over stored bytes. Encode speed is per core. Decode speeds are in ready
bytes; the 1-thread column moved between 0.6 and 1.4 GiB/s for zstd from run to run.

Textures, 227.1 MiB ready:

| Codec | Ratio | Encode MiB/s | Decode 1 thread | Decode job threads |
|---|---|---|---|---|
| zstd 1 | 1.480 | about 200 | 0.6 to 1.4 GiB/s | 9 to 19 GiB/s |
| zstd 3 (baseline) | 1.532 | 70 to 108 | same | same |
| zstd 9 (chosen) | 1.608 | 16 | same | same |
| zstd 12 | 1.614 | 6 | same | same |
| zstd 15 | 1.622 | 4 | same | same |
| zstd 19 | 1.698 | 2 to 3 | same, lower end | same, lower end |
| LZ4 | 1.315 | about 340 | 4.5 to 6.5 GiB/s | not measured apart |

Meshes, 70.3 MiB ready (vertices 35.3, indices 18.0, meshlet vertices 8.2, meshlet triangles
6.0, meshlets 1.7):

| Codec | Ratio |
|---|---|
| zstd 1 / 3 (baseline) / 9 / 12 / 15 / 19 | 2.764 / 3.040 / 3.239 / 3.249 / 3.373 / 3.730 |
| LZ4 | 1.827 |
| meshopt vertex + index + sequence codecs, then zstd 3 / 9 / 19 | 3.204 / 3.318 / 3.505 |
| meshopt vertex codec only, then zstd 19 | 3.041 |
| meshopt index codec only, then zstd 19 | 4.194 |
| meshopt index + sequence codecs, then zstd 9 | 3.993 (encode 30 MiB/s; decode 1.26 GiB/s on 1 thread, 17 GiB/s on job threads) |
| meshopt index + sequence codecs, then zstd 19 (chosen) | 4.464 (encode 6 MiB/s; decode 0.9 GiB/s on 1 thread, 17 GiB/s on job threads) |

The meshopt vertex codec makes the result larger than plain zstd 19 on these vertices, so the
mesh filter leaves vertices alone.

GDeflate, CPU decode (`gdeflate` crate 0.4.1), on a smaller sample of 150 + 150 because the
crate's compressor crashes on one 1.4 MiB texture blob of the larger sample:

| Data | Codec | Ratio | Decode 1 thread | Decode job threads |
|---|---|---|---|---|
| textures, 50.4 MiB | GDeflate 6 / 12 | 1.560 / 1.591 | 197 to 258 MiB/s | 2.8 to 3.8 GiB/s |
| textures, 50.4 MiB | zstd 3 / 9 | 1.506 / 1.602 | about 1 GiB/s | about 10 GiB/s |
| meshes, 18.2 MiB | GDeflate 6 / 12 | 2.840 / 2.942 | about 318 MiB/s | |
| meshes, 18.2 MiB | zstd 3 | 3.058 | about 1 GiB/s | |

Choice: zstd 9 for textures and materials, index filter + zstd 19 for meshes. LZ4 and GDeflate
both store more bytes than zstd 9, and decode is not what limits the load (0.13 s of 0.7 s).

## Texture encoding and error

ATS: 42,040 cooked textures; 42,004 block-compressed sources pass through, 36 uncompressed
BGRA8 sources (37 .tobj entries) are encoded to BC7. Error is measured on the top level against
the source pixels, decoded with `bcdec_rs`.

| Set | Textures | Source pixels | Cooked | PSNR | Largest channel error |
|---|---|---|---|---|---|
| ATS BGRA8 -> BC7 | 37 | 37.61 MiB | 9.40 MiB | lowest 37.41 dB (`/material/sign/atlas/police_star.tobj`) | 51 of 255 (`/material/sign/logo/is_90.tobj`, 40.67 dB) |
| ETS2 BGRA8 -> BC7, first 871 by path (run stopped at its time limit) | 871 | 3,132.8 MiB | 783.2 MiB | median 52.86 dB, lowest 31.71 dB (`/material/environment/blobs_snow_distort.tobj`) | 106 of 255 (same texture) |

Neither cook generates mip levels. A cooked texture keeps the source's levels down to the last
size that is a whole number of 4x4 blocks; 11 of the 37 ATS textures ship a single level (lookup
tables, sign logos, a tire track) and stay that way, because a lookup table must not get mips.

ETS2's two-channel 16-bit normals (R16G16), against the 16-bit source:

| Texture | Size | BC5 PSNR dB | BC5 largest error (of 255) | BC7 PSNR dB |
|---|---|---|---|---|
| `/vehicle/truck/daf_xf_euro6/carpaint_n.tobj` | 2048 x 1024 | 49.04 | 16.46 | 50.79 |
| `/vehicle/truck/iveco_hiway/carpaint_normal_16.tobj` | 1024 x 1024 | 45.68 | 18.49 | 47.06 |
| `/vehicle/truck/iveco_hiway/chrom_normal_16.tobj` | 1024 x 512 | 48.73 | 16.84 | 48.06 |
| `/vehicle/truck/mercedes_actros_2014/carpaint_normal.tobj` | 2048 x 1024 | 44.33 | 18.50 | 46.54 |
| `/vehicle/truck/mercedes_actros_2014/lights_normal.tobj` | 512 x 512 | 46.55 | 17.12 | 49.37 |
| `/vehicle/truck/upgrade/doorhandle/mercedes_actros_2014/doorhandle_normal.tobj` | 256 x 256 | 46.51 | 17.45 | 48.91 |

BC5 and BC7 store the same bytes (a quarter of the 16-bit source) and BC7 has the smaller error
on 5 of the 6, so the cooker keeps BC7 for these and BC5 stays a measured function
(`texture::cook_rg16_bc5`). Neither holds the 16-bit source exactly. The case stays open until
the renderer takes an uncompressed two-channel 16-bit format; the reader now keeps those levels
(`Texture::rg16`) for that.
