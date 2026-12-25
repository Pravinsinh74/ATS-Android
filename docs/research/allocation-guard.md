# Allocation guard results

2026-12-07, `kimi/ots-perf-guard`, release `alloc-guard` build. Command: `ots play --city barstow --job 3 --seed 1 --script --seconds 60 --hidden --mute` through the GPU queue. The run reached 60.0 simulated seconds and 346 m, but intentionally ended in `PLAY FAIL` because a 7.13 km job cannot finish in 60 seconds. Guarded stack walks are instrumented; its 33.87 ms mean frame time is not a release performance baseline.

The counting global allocator covers each frame-loop iteration on the frame thread and each fixed tick on the simulation thread. It counts allocation, reallocation and deallocation, hashes the unsymbolized stack, and prints a symbolized backtrace once per unique stack. `just alloc-check` returns nonzero when any are found. No hot-path allocation fixes are claimed in this lane: the sites below belong to shared systems outside the guard implementation.

Project frames found, grouped by file:

- `wts-app`: `cab_anim.rs:435`; `collide_view.rs:315`; `dash.rs:178,179`; `fly.rs:1038,1053,1056,1066`; `freight.rs:979,984,1428,1430`; `gps.rs:225,230`; `hud.rs:332,385,389`; `hud_notice.rs:51,52`; `lift_axle.rs:24`; `maplights.rs:275,284,294`; `mirrors.rs:168`; `spikes.rs:113`; `stall.rs:68`; `truck_lights.rs:126,155`.
- `wts-app/ui`: `adviser.rs:291,294`; `mod.rs:210,215,382,437,441`; `route.rs:335,352,353,355,366,367`; `status.rs:38,52`.
- `wts-cook`: `blob.rs:52,53,54,58`.
- `wts-formats`: `texture.rs:146,156,158,159,261,268`; `vfs.rs:59,60,135,299,408`.
- `wts-freight`: `route.rs:35,39,40`.
- `wts-jobs`: `lib.rs:937`.
- `wts-render`: `chunks.rs:68`; `ctx.rs:254,319,326,353,361`; `dynamic.rs:99`; `lib.rs:1380,1414,2090,2168,2765,2809,2812,2823,2861,2879,3026,3047,3057,3062,3068,3073,3112`; `overlay.rs:707,708,1029`; `present.rs:162,193`; `shared.rs:57,927`; `ssao.rs:199,204,209,214`.
- `wts-stream`: `route.rs:125,126,135,136`.
- `wts-trace`: `lib.rs:55` (first insertion of a zone into the recorder).

Dependency frames also included `winit` event pumping and first-use Tracy span-location creation. The raw run logs remain under `run/alloc-guard/` on the development machine and are not committed.
