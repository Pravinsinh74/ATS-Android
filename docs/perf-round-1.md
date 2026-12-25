# Performance round 1: where time is lost at the heaviest spots

2026-12-06, coordinator. Main at 7e43e64. RTX 4090, 1920x1080 frame, view step 2 (medium),
window presenting in mailbox mode, release build. Raw outputs: `run/perf1/<label>/` (not in git);
tables: `bench/perf-round-1/runs.csv`, `render-stats.txt`.

## Method and its limits

- Every run is `ots play --script` (a 60 s scripted drive from the city's start lane, or the Barstow
  spot) inside a `spira-tool heavy --gpu --exclusive-gpu` job, one run at a time, with
  `--thread-report --vram-report`. Night runs add `--time 23:00 --headlights --trailer --traffic`
  (ETS2: no trailer, see finding 5).
- Three day runs per spot give the spread. Old/new comparisons alternate builds inside one job.
- The GPU was never fully quiet: `nvidia-smi` showed 11 to 28% use before runs with nothing in the
  queue (desktop apps outside the queue). Builds of other sessions ran during every job, and from
  the pair passes on nine worker sessions were building. So: per-pass GPU times are repeatable to
  about 5% at a spot; start-up, CPU and the 99th percentiles carry load noise.
- The 20 s `WTS_STATS=1` runs print PLAY FAIL only because 20 s is too short for the script's
  distance check.
- Not done in this round: a cold start, a quiet start-up series, the load-cores scaling curve, a
  per-frame log (so the second of each worst frame is not known), true Tracy captures.

## Frame time by spot (day, three runs)

| Spot | Mean ms | fps | Median | 99th | 99.9th | Worst | GPU ms | CPU ms per frame, all threads | Peak RAM MiB | VRAM MiB | Check |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Duisburg (ETS2) | 6.42 to 6.88 | 145 to 156 | 6.37 to 6.86 | 7.7 to 8.5 | 9.0 to 11.1 | 128 to 138 | 5.69 to 5.75 | 1.8 to 2.1 | 15,710 | 7,993 | FAIL x4: truck stands from 41 s |
| Los Angeles | 4.39 to 4.98 | 201 to 228 | 4.29 to 4.82 | 5.9 to 7.4 | 8.0 to 9.1 | 143 to 170 | 3.69 to 3.80 | 1.0 to 1.9 | 12,560 to 13,850 | 6,419 | PASS, 2 materials missing |
| Dusseldorf (ETS2) | 2.57 to 4.41 | 227 to 389 | 2.47 to 4.36 | 5.0 to 10.3 | 5.7 to 11.3 | 137 to 195 | 1.69 to 3.66 | 0.9 to 1.2 | 17,070 to 18,775 | 8,522 to 8,605 | PASS printed, one sector lost in every run |
| Oakland | 3.40 to 3.74 | 267 to 294 | 2.96 to 3.54 | 5.8 to 6.3 | 6.2 to 13.6 | 137 to 175 | 2.64 to 2.81 | 0.8 to 1.4 | 13,400 to 15,364 | 6,374 | PASS, 2 materials missing |
| Barstow (regression) | 2.43 to 3.66 | 274 to 411 | 2.32 to 2.99 | 4.0 to 13.9 | 4.8 to 38.0 | 135 to 219 | 1.72 to 1.90 | 0.7 to 1.1 | 9,070 | 5,523 | PASS |
| Chicago | 2.31 to 2.41 | 416 to 432 | 1.43 to 1.47 | 6.9 to 7.0 | 7.2 to 8.2 | 130 to 142 | 1.72 | 0.6 to 1.1 | 10,520 to 12,239 | 5,107 | PASS, 1 material missing |

Night with trailer and traffic (one run each; Barstow three): Barstow 3.20 to 4.19 ms (GPU 2.36 to
2.68), Los Angeles 5.53 (4.25), Oakland 3.83 (3.11), Chicago 3.32 (2.36), Dusseldorf 6.63 (4.25, no
trailer), Duisburg 7.24 (6.10, no trailer). Worst frame 378 to 600 ms in every night run.

Every spot holds 33 ms by a wide margin outside its one long frame.

## GPU time per pass (ms per frame, day)

| Spot | Cull | Sun shadows | Mirrors | Opaque and sky | Blended | All | Camera triangles | Camera draws |
|---|---|---|---|---|---|---|---|---|
| Barstow | 0.19 | 0.15 | 0.06 | 1.22 to 1.38 | 0.10 to 0.12 | 1.72 to 1.90 | not taken | not taken |
| Los Angeles | 0.18 to 0.19 | 0.17 | 0.07 | 2.52 to 2.62 | 0.74 to 0.77 | 3.69 to 3.80 | 9.41 M | 29,631 |
| Oakland | 0.19 to 0.20 | 0.16 | 0.07 | 1.85 to 1.97 | 0.36 to 0.41 | 2.64 to 2.81 | 5.30 M | 19,593 |
| Chicago | 0.06 to 0.07 | 0.20 | 0.08 | 1.19 to 1.20 | 0.18 | 1.72 | 1.79 M | 1,893 |
| Dusseldorf (ETS2) | no split printed | | | | | 1.69 to 3.66 | 5.90 M | 17,937 |
| Duisburg (ETS2) | no split printed | | | | | 5.69 to 5.75 | 18.08 M | 54,907 |

At night sun shadows double (0.30 to 0.35) and mirrors double (0.15 to 0.19); opaque rises 0.3 to 0.4.
The ETS2 truck has no mirror set-up, and the per-pass line is printed by the mirror code, so ETS2
runs print only the total: a gap in the tool.

## CPU

- The frame is GPU-bound at every spot: frame time is the GPU time plus 0.6 to 0.8 ms. The main
  thread is 8 to 20% busy and uses about 0.3 ms of CPU per frame; `present` waits 2.3 to 6.3 ms
  for the GPU.
- Whole process: 0.6 to 2.1 ms of CPU per frame over all threads, 0.3 to 0.5 cores busy while
  driving. No thread is over 50% busy.
- Largest main-thread zones by own CPU time (Los Angeles): present 0.22 ms, record commands 0.05,
  truck/trailer/day/camera 0.03, submit 0.03, texture streaming 0.02, HUD 0.02.
- Start-up (program start to everything around the start drawn), under load: Barstow 2.6 to 8.5 s,
  Los Angeles 3.5 to 5.4, Oakland 3.6 to 7.6, Chicago 2.9 to 5.3, Dusseldorf 3.6 to 8.2 (first run
  built its sector cache), Duisburg 3.0 to 3.7. Start-up uses 9.3 cores on average at Barstow;
  worker time is led by `bent expand`, then `cache decode`, `ground tile`, `decode texture`.

## Ranked list: where time is lost

Ranked by what it costs a player today. "Review" marks a cause found by reading code and not yet
confirmed by a run.

1. **One sector is dropped at Dusseldorf, silently.** All six runs printed "scene array vertices is
   full: 179,168,252 elements needed, 178,954,240 fit in the 4 GiB a storage buffer can span"
   (`wts-render/src/lib.rs` near 1148). A different sector is lost each run, once the truck's own,
   and the GPU time of the same drive swings 1.69 to 3.66 ms with it. `ots play` still prints
   "0 failed" and PLAY PASS (`wts-app/src/fly.rs` near 810 counts a failed chunk as drawn). This is
   a hole in the world and a broken check before it is a timing matter. Worker `ots-vertexcap`.
2. **One very long frame in every run.** Worst frame 128 to 219 ms by day and 378 to 600 ms at night
   with trailer and traffic, against a 99.9th percentile of 5 to 38 ms. Main-thread zone
   "play: truck, trailer, day, camera" holds it (worst call 96 to 468 ms). Measured: builds before
   the sky merge (f4a8bcd) have a worst frame of 29 to 32 ms at Los Angeles; every build from it on
   has 130 to 173 ms. Review: sky textures are read and decoded on the main thread on the first
   frame; night adds other panoramas and a stars texture. Worker `ots-firstframe`.
3. **The opaque colour pass.** 1.2 ms at Barstow, 2.5 to 2.6 at Los Angeles, and the bulk of
   Duisburg's 5.7 ms. It grows with triangles in view: 9.4 M at Los Angeles is 4.5 triangles per
   pixel. Review: opaque draws are unordered, no back-face cut, meshlet cone culling off, and the
   opaque shader variant keeps a `discard` that blocks early depth. Ledger rows for two-phase Hi-Z
   and cluster LOD are due their city retest here. Worker `ots-lafrag`.
4. **Blended draws in cities.** 0.10 ms at Barstow, 0.36 to 0.41 at Oakland, 0.74 to 0.77 at Los
   Angeles (7x Barstow). Review: night-light quads are fully shaded by day and then multiplied by
   zero. Worker `ots-lafrag`.
5. **Duisburg cannot be driven.** The body touches the ground at 39.4 s and the truck stands under
   throttle from 41 s at -13540.8, 59.4, -6076.2 in 5 of 5 runs. ETS2 `--trailer` fails at launch
   (the default trailer is an ATS file). Workers `ots-ets2drive4`, `ots-trailers2`.
6. **Other long frames on the main thread** (each seen as a worst call, not as a mean):
   `record commands` 20 to 43 ms, `present` 17 to 47 ms, events and input up to 7.5 ms, finished
   chunks 1.3 to 2.9 ms. Review: present shares the render thread and queue; `vkAllocateMemory`
   per 32 MiB sparse page on the main thread; scene tables regrow inside a frame ("made 2");
   a 256 MiB staging buffer is freed inline after loading; finished chunks have no per-frame cap.
   Not assigned yet.
7. **Night lighting.** Sun shadows and mirrors double at night and opaque rises 0.3 to 0.4 ms;
   99th percentile at night is 5 to 16 ms against 4 to 8 by day. Review: every pixel loops over up
   to 80 lights. Not assigned yet.
8. **Start-up work.** `bent expand` is the largest worker cost at start, as in the load-cores
   hand-over. No quiet number in this round.
9. **Missing content found on the way.** Two sign font materials are not in the cook store at Los
   Angeles and Oakland, one at Chicago (`/font/lcd_italic_0.mat`; the cook does not follow `.font`
   paths). Worker `ots-signs2`.

Renderer bugs found by review and not yet confirmed by a run (worker `ots-renderbugs`): blended
draw order is a race in the culling shader; mirror command buckets drop draws past 16,384; the
`WTS_PREPASS` shader discards signs; draw counts reach the GPU as 32-bit floats; a swapchain barrier
stage; scene-array grow copies without a barrier.

## Census against a measured draw count

`ots census` ranked Los Angeles, Oakland and Chicago at 43.1, 41.8 and 41.1 M "drawn" triangles.
Measured triangles in the camera view on the scripted drive: 9.41 M, 5.30 M and 1.79 M. The census
counts every direction around the spot with no frustum and no occlusion; a 16:9 view at 55 degrees
covers about a quarter of the circle, which fits Los Angeles (10.4 M predicted) and nothing else.
The city start lanes at Oakland and Chicago do not look at the dense part. Verdict: the census
finds where content is, it does not rank frame cost of a drive. A fixed test map with a loop past
dense pieces (owner 2026-12-06, `docs/goal.md`) replaces city starts for timing; worker `ots-testmap`.

## Owed pairs

Seven builds, one 30 s Los Angeles drive each, oldest to newest, two passes (pass 2 and the Barstow
pass ran while nine workers were building):

| Build | What it added | GPU all, pass 1 | GPU all, pass 2 | Worst frame ms |
|---|---|---|---|---|
| c7ab942 | before sign boards | 3.44 | 3.46 | 32, 31 |
| 0dcdfdf | sign boards | 3.48 | 4.09 | 32, 29 |
| f4a8bcd | game sky, exposure (and sound) | 3.50 | 3.58 | 173, 132 |
| 34b9caa | road-paint decal pull | 3.68 | 3.48 | 145, 131 |
| 3d58812 | sign materials cooked: boards draw | 3.34 | 3.44 | 137, 140 |
| 699d05a | census, cargo jobs 2 (before dash and plates) | 3.25 | 3.39 | 137, 157 |
| 7e43e64 (main) | dash screens, plates | 3.26 | 3.54 | 135, 130 |
| main, `WTS_NO_SPARSE=1` | sparse buffers off | 3.21 | 4.17 | 136, 142 |

- No build is slower than the one before it beyond the spread (about 0.2 ms in pass 1, 0.6 in
  pass 2). Sign boards, road paint, the dash and the plates have no measurable GPU cost at Los
  Angeles. Barstow pass: 1.35 to 1.66 ms for all builds, same verdict.
- Sparse buffers: same speed; video memory held 6,419 MiB against 9,120 MiB without them at Los
  Angeles (5,536 against 9,948 at Barstow, `docs/vram.md`). Sparse page allocation took 27 ms in
  all at Barstow, worst single call 6.0 ms, on the main thread.
- Mirrors: 0.06 to 0.08 ms by day, 0.15 to 0.19 at night, from the per-pass line.
- The sky merge is the one that shows: it added the long first frame (item 2).

## Hitches

Runs added after the first write-up, each alone on the GPU inside one exclusive job (other
sessions' use before each run: 18, 23 and 67%, so the cargo run is the least trustworthy).

| Run | Mean ms | 99th | 99.9th | Worst ms | Result |
|---|---|---|---|---|---|
| City hop, Los Angeles start, a move every 12 s, 60 s (4 moves) | 1.26 | 4.70 | 6.94 | 135.2 | PLAY PASS |
| Fast drive, Los Angeles, route follow at 80 mph, 120 s | 4.40 | 5.76 | 12.05 | 135.3 | PLAY FAIL: drove 991 m |
| Cargo job 1, 60 s | 3.45 | 12.97 | 23.40 | 149.8 | PLAY FAIL: job not delivered in 60 s |

- The worst frame is the same one long frame as everywhere else (item 2): 135 to 150 ms, once.
  Past it, the 99.9th percentile is 7 to 23 ms.
- City moves do not hitch beyond that: worst main-thread streaming step over 4 moves was
  "finished chunks" at 6.3 ms; streamer update 0.16 to 0.28 ms; sectors in and out 0.02 to 0.32 ms.
  No `vkFreeMemory` frame like the 59 ms one seen before frees left the main thread.
- Sparse buffer page allocation is the largest allocation cost seen: worst 19.4 ms for one index
  page and 5.8 ms for a vertex page, 86 ms in all for vertices over the hop run. This is the
  `vkAllocateMemory` work still done on the main thread (item 6).
- The fast drive is not a valid sector-crossing test: the scripted truck covered 991 m in 120 s,
  so it crossed almost no sector borders. Finding: `--route-follow --cruise 80` does not hold
  speed at Los Angeles. A fast crossing is still owed.
- The cargo run failing at 60 s is the run length, not a fault: the job was in its road leg.
- The hop run's low mean (0.61 ms GPU) says most of the 60 s was spent at light spots after the
  moves; only its worst frame and streaming steps are used here.

## Stock ATS at Los Angeles

One pair at the `ots play` Los Angeles start pose (-103267.8, 12.0, 17303.8), 35 s each, the game
through `rw-runner` in an exclusive job, ours right after it (8% other GPU use before the run).

| | Mean ms | fps | 99th ms | Worst ms | Load |
|---|---|---|---|---|---|
| Stock ATS | 3.11 | 322 | 6.14 (blocks) | 7.80 (blocks) | 23.5 s |
| Ours (`ots play --at ... --traffic`) | 4.21 | 238 | 5.00 | 136.8 | 5.2 s to drawn and solid |

- At this pose stock is faster: 3.11 against 4.21 ms mean, so ours takes 35% longer per frame.
  Our GPU time alone is 3.53 ms (opaque and sky 2.54, blended 0.55), more than stock's whole frame.
- Limits, so this is one data point and not a verdict:
  - Stock quality was the game's automatic choice (`r_setup_done` not set); on this PC that has
    meant render scaling below 100% before. Ours renders 1920x1080 at 100%. Same-settings run owed.
  - Stock stood at the start pose; ours ran the scripted drive from it with traffic.
  - Stock percentiles and worst are averages over 16.67-frame blocks (telemetry counter), so they
    hide single long frames. Only the means compare.
  - One run each, no spread.
- Start-up is ours: 5.2 s to drawn and solid against 23.5 s of stock loading (different end
  points; stock's includes the profile load).
- The second stock spot (city centre, `docs/bench.md` pose) did not run: the second game launch
  failed with "file is being used by another process" in `rw-run`. Ours there: 2.92 ms mean
  (342 fps), GPU 2.34 ms. `docs/bench.md` has stock at 5.91 ms for that spot, measured under load
  on 2026-12-05; that pair is still not like-for-like.

## Not checked

- Sign boards facing the camera in `ots play` (no picture taken; worker `ots-signs2`).
- Cargo route line and dash texture swaps as isolated costs: only the whole-build pairs above.
- Second-by-second position of the long frame (no per-frame log in `ots play`).
- Anything at view steps other than 2, and any resolution other than 1920x1080.
- Stock ATS at the same quality settings as ours (`--cfg r_setup_done=1` with scaling 100%), three
  runs, and the city-centre spot.
- A fast drive that really crosses sectors (the route follower stalled at Los Angeles).
