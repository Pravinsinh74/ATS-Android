# Codex round 2, examined against our data

Written 2026-12-05 by the coordinator. Subject: `codex-road-engine-research-round2.md`.
Method: each of its 15 designs was compared with the measurements in `../ideas.md`, the ledger in
`README.md` and the first-round Codex report. Its arithmetic was recomputed. Its sources were
not reopened: the links did not survive the paste, and the full report and the search audit
were not supplied.

## Verdict

The report is honest about its own limits. It marks every gain as assumed, admits that 13 of
its 15 designs are known techniques, and names the tests that would kill each one. Its
arithmetic is correct in every case we recomputed, with one misleading baseline (design 6).

It adds little that is new to us:
- Two of its designs were already killed by our measurements (2 at sector level, 4).
- Five repeat rows the ledger already holds (3, 5, 8, 9, 12); one is already being measured (15).
- Four cannot be tested until the renderer, mirrors or visibility proofs exist (6, 7, 10, 11).
- One is a correctness rule we should adopt, not a speedup (14); one is not needed at our cook size (13).
- One is new and cheap to test now: the census for design 1.

Its own framing agrees with ours: the zero-late-sector route means streaming work must show
lower memory or longer reach, and the stock game's load and frame numbers are not our baseline.

## The 15 designs against our numbers

| # | Design | What our data says | Verdict |
|---|---|---|---|
| 1 | Reuse a hiding proof at every copy of the same bridge or building | Not measured. Terrain alone hides 41 to 51% of in-range objects from a 200 m stretch (`ideas.md` C), so hidden work exists; how much sits behind repeated opaque assemblies is unknown. | New. Run its census (below). The proof checker waits for the render contract. |
| 2 | Memory plan per junction covering every exit | Its own gate is "does a future-aware oracle save 10%". Ours saved 1 load of 48 at the tightest budget (`ideas.md` E). That fails the gate at sector level on a one-way drive. The representation half has real leverage: 1,690 MiB stored against 7,868 MiB decoded. GPU bending removes most of that expansion and with it most of the gain. | Killed as an eviction planner. The keep-it-packed half is the existing "separate lifetimes" row; decide after GPU bending. |
| 3 | Save the first view of the last save, ready to use | No stage split of our startup exists. Same idea as Gemini 11. | Existing row. Waits for the first-drivable-frame trace. |
| 4 | Different recipes that produce the same geometry | Measured on outputs: 17 of 81,014 generated meshes are byte-identical, 0.6 of 7,868 MiB (`ideas.md` F). Its 252 ms example assumes half the expansion is reusable; ours is 0.02% of meshes. | Killed. Retest only if GPU bending changes what is stored. |
| 5 | Split each road stretch into proved-hidden and uncertain work | Same as ledger row "terrain hides objects" and our shortlist item 1. | Existing row. Supplies design 1's gain; do not count twice. |
| 6 | Scene-list changes stored along the road like a video stream | Needs conservative sets first. Its 2.4 MB against 200 MB example compares a tape with a per-meter flat list; three paragraphs earlier it samples every 10 m, where flat is 20 MB. The honest ratio in its own example is about 8 to 1. Round 1 had the same idea as design 13. | Not testable yet. Waits for visibility proofs. |
| 7 | Shader variants with road-constant decisions removed | We have no parity materials yet. The report itself warns that recompiling can change rounding, which breaks our parity rule. | Late. Only after side-by-side passes, and only with an image-equality check. |
| 8 | Share mirror vertex work per mesh by cost | Round 1 design 7. No mirrors yet. | Existing row. |
| 9 | Predict instance numbers, store exact corrections | Round 1 design 15 and Gemini 9. Its 64-byte record and 400,000 count are assumed; our real instance table has not been measured for this. | Existing row. Cheap to test now on the densest sector. |
| 10 | Precomputed draw order per road stretch | Stock draws 3,492 times a frame by day (render-frame spec). Our renderer draws indirect; CPU submission cost is unmeasured. | Low. Covered by the buffer-switch profile after `wts fly` merges. |
| 11 | Pick the fastest data layout per PC in idle time | Its own example gain is 0.03 ms. | Low. Not before culling time is measured. |
| 12 | Spend idle proof time where this player loses time | Round 1 design 14, our shortlist item 6. | Existing row. Needs a checker first. |
| 13 | Keep optimization results after a small update | Our full cold cook is 30.7 s. The report says a full rebuild may stay preferable at that size. | Not needed until an offline pass takes minutes. |
| 14 | Release a resource only after every pass is done with it | No measurement needed. Mirrors, shadows and in-flight GPU work can still need what the windshield no longer shows. | Adopt as a rule when mirrors and shadows land. Not a memory gain on its own. |
| 15 | Schedule the whole preparation chain back from first visibility | Gate route: 0 late sectors, smallest head start 5.7 s cold. `wts-stream2` is measuring route-aware prefetch now. | In progress under `wts-stream2`. |

## Numbers the report uses that we cannot place

- The "0.5 ms medium-distance increment" that bounds designs 1, 5, 6, 9 and 11 is marked as
  supplied by us. It is not in `bench.md`, `ideas.md` or the ledger. Until our own renderer
  reports GPU time per pass, every culling gain in the report rests on that one figure.
- The 840 ms cold build and 117 ms cached p95 are ours (cold build p95 0.84 s). The report is
  right that they cannot be subtracted from each other without stage timings.

## The survey

Already in our documents: host image copy, pipeline binaries, FastLanes, ALP, S3-FIFO, SIEVE,
the Disocclusion Buffer paper, the route-prefetch application US 2026/0104268.

New to us, ideas or optional paths only:
- Graphics pipeline libraries (2022) and `VK_EXT_device_generated_commands` (2024): both bear
  on the shader-pipeline count and draw submission checks queued behind `wts fly`.
- G-ALP (float decode on the GPU), BtrBlocks: comparison points for the instance-column test.
- FLACK/FURBYS (cache policy with partial hits and fill delay): relevant only if design 2 is
  ever reopened.
- Scion (BVH layout search), Trim Regions, part-aware occluder proxies, compressed meshlet
  rendering, sparse cache updates, NeuralPVS: no usable code or license; several report wrong
  pixels, which our parity rule forbids for anything that removes a draw.
- osgEarth Chonk (MIT) and CullThrottle (MPL-2.0): closest prior work for designs 8 and 1.

Dates and figures for the well-known items (pipeline binaries August 2024, host image copy
2023, S3-FIFO about 6 times LRU throughput at 16 threads, SIEVE up to 63.2% lower miss ratio
than ARC, BtrBlocks 2.2 times faster scans) match what the coordinator knows of the sources.
The 2025 and 2026 papers and both 2026 patent publications were not checked by us.

## Legal flags it adds

- WO2026151632A1 (visible surfaces estimated from camera-accessible space), July 2026.
- A 2000 patent on distance-indexed visibility events along a trajectory and a 2004 patent on
  guarded partial evaluation of shaders. The paste does not carry their numbers.
- No claims read has been done on any of them.

## What to test, and when

Now, with tools we have (`crates/wts-lab-ideas`), about a day each:
1. Design 1 census: on the gate route's 46 sectors, list the 20 most repeated opaque models and
   prefabs, how many copies each has, and what share of the terrain-hidden objects from
   measurement C sit behind one of them. Kill if repeated assemblies cover under 10% of the
   hidden objects.
2. Design 9 columns: take the instance table of the most plant-heavy sector, split it into
   columns, and compare predicted-plus-residual storage with the `wts-cook3` zstd result.
   Every bit must round-trip. Kill under a 1.5 to 1 gain over zstd.

After `wts fly` merges: GPU time per pass by distance band, which replaces the unplaced 0.5 ms
figure and decides whether designs 1, 5, 6 and 11 are worth anything.

After mirrors and shadows: design 14 as a rule, design 8 as a count.
