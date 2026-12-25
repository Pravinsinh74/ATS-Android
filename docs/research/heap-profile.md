# Heap profile: load and driving

2026-12-07, branch `kimi/ots-perf-guard`, release build with `--features dhat-heap` on the Barstow scripted route. `just heap-profile` writes the raw reports to `run/dhat/`. The load profile uses `--seconds 0`; it intentionally prints `PLAY FAIL` because no driving occurs. The 60-second drive printed `PLAY PASS`. These are allocation totals, not wall-time baselines: DHAT made the first drivable frame take 66.66 s and the drive's mean frame 32.05 ms on a shared GPU queue.

Load: 31,570,610,595 bytes in 30,969,726 allocations; peak 11,804,588,720 bytes; 2,014,684,821 bytes remained at exit. Drive: 31,142,672,133 bytes in 24,814,303 allocations; peak 12,020,325,948 bytes; 2,015,318,094 bytes remained at exit. Separate processes explain why the shorter load profile can have more total allocations. Tables rank all allocations in each process by total bytes; they are not a subtraction of one profile from the other.

## Load: top 20 allocation sites

| # | Total MiB | Blocks | Peak MiB | Innermost engine frame |
|---|---:|---:|---:|---|
| 1 | 3670.0 | 37,261 | 1841.5 | `wts-world/src/bent.rs:588` `BentMesh::expand` |
| 2 | 2709.2 | 24,500 | 2692.7 | `wts-app/src/fly.rs:511` texture loading |
| 3 | 1574.6 | 38,351 | 790.1 | `wts-world/src/bent.rs:637` `BentMesh::expand` |
| 4 | 825.5 | 14 | 825.5 | `wts-world/src/loader.rs:100` `Shared::load` |
| 5 | 736.2 | 40,362 | 368.4 | `wts-world/src/bent.rs:649` |
| 6 | 609.3 | 23,854 | 14.4 | `wts-world/src/bent.rs:500` `measure` |
| 7 | 606.2 | 5,849 | 359.8 | `wts-world/src/bent.rs:608` |
| 8 | 579.1 | 12 | 98.3 | `wts-world/src/sector.rs:281` `to_bytes` |
| 9 | 572.7 | 7,943,372 | 0 | `wts-world/src/detail.rs:698` plant collection |
| 10 | 519.5 | 40,268 | 260.0 | `wts-world/src/bent.rs:650` |
| 11 | 466.8 | 4,390 | 466.8 | `wts-app/src/fly.rs:511` texture loading |
| 12 | 453.7 | 5,068 | 227.5 | `wts-world/src/bent.rs:588` |
| 13 | 421.5 | 217 | 210.8 | `wts-world/src/detail.rs:707` plant collection |
| 14 | 405.7 | 2,764 | 6.8 | `wts-formats/src/vfs.rs:59` `inflate` |
| 15 | 240.2 | 12,565 | 6.6 | `wts-world/src/bent.rs:596` |
| 16 | 222.9 | 26,423 | 146.8 | `wts-cook/src/mesh.rs:259` `cook_mesh_ex` |
| 17 | 207.8 | 76 | 125.5 | `wts-cook/src/store.rs:414` `read_many` |
| 18 | 200.3 | 684 | 18.0 | `wts-formats/src/vfs.rs:59` |
| 19 | 198.0 | 167 | 36.4 | `wts-world/src/build.rs:1135` `gather` |
| 20 | 192.9 | 72 | 134.7 | `wts-cook/src/store.rs:269` `decode` |

## Driving run: top 20 allocation sites

| # | Total MiB | Blocks | Peak MiB | Innermost engine frame |
|---|---:|---:|---:|---|
| 1 | 3709.8 | 34,410 | 1861.2 | `wts-world/src/bent.rs:588` |
| 2 | 2877.0 | 26,666 | 2860.3 | `wts-app/src/fly.rs:511` texture loading |
| 3 | 1587.9 | 35,356 | 796.7 | `wts-world/src/bent.rs:637` |
| 4 | 824.4 | 14 | 824.4 | `wts-world/src/loader.rs:100` |
| 5 | 745.5 | 37,366 | 373.0 | `wts-world/src/bent.rs:649` |
| 6 | 621.8 | 5,882 | 368.5 | `wts-world/src/bent.rs:608` |
| 7 | 523.3 | 37,235 | 261.9 | `wts-world/src/bent.rs:650` |
| 8 | 468.3 | 2,726 | 12.4 | `wts-formats/src/vfs.rs:59` |
| 9 | 362.0 | 1,780 | 20.8 | `wts-formats/src/vfs.rs:59` |
| 10 | 345.5 | 4,455 | 173.3 | `wts-world/src/bent.rs:588` |
| 11 | 344.6 | 4,906,981 | 0 | `wts-world/src/detail.rs:698` |
| 12 | 325.5 | 179 | 162.8 | `wts-world/src/detail.rs:707` |
| 13 | 322.5 | 9 | 87.5 | `wts-world/src/sector.rs:281` |
| 14 | 309.1 | 2,353 | 309.1 | `wts-app/src/fly.rs:511` |
| 15 | 289.3 | 2,139 | 6.8 | `wts-formats/src/vfs.rs:59` |
| 16 | 282.6 | 10,800 | 14.4 | `wts-world/src/bent.rs:500` |
| 17 | 255.1 | 12,477 | 6.6 | `wts-world/src/bent.rs:596` |
| 18 | 231.5 | 4 | 86.9 | `wts-world/src/sector.rs:644` |
| 19 | 198.4 | 67 | 118.8 | `wts-cook/src/store.rs:249` |
| 20 | 190.1 | 1 | 190.1 | `wts-nav/src/cache.rs:66` |

The dominant resident allocations are generated bent meshes and decoded textures. The millions of tiny plant-collection allocations have no measured peak of their own because they are short-lived; they are a separate optimization target from resident mesh and texture capacity.
