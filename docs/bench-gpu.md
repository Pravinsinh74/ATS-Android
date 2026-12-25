# GPU time per pass, per distance band, and what occlusion culling would remove

Measured 2026-12-05 on the dev PC (RTX 4090, mesh-shader path, 1920x1080, view step 2), on the
gate route `bench/route-ats-gate.json`, at commit `20fd42a` of `claude/m1-gpu-time-9a70c4`.

## Answers

- **The GPU frame is 1.2 to 2.1 ms at the five spots** (p50, GPU alone on the card). The fixed
  cost is the culling pass, 0.14 to 0.21 ms whatever is on screen. The rest is drawing.
- **Hi-Z occlusion culling is absent.** Not one-phase, not two-phase: nothing in the renderer
  tests a draw against depth. See "Occlusion culling" below for the code read.
- **What two-phase Hi-Z would remove**, at the three spots with a sound picture: 35 to 46% of
  camera draws and 16 to 30% of camera triangles, worth 0.22 to 0.28 ms of a 1.2 to 1.3 ms
  frame. It would add about 0.2 to 0.3 ms (second culling pass plus the depth pyramid), so at
  this view step on this card the net gain is about zero at those spots.
- **Buffer switching is not a cost here.** Every frame binds 3 descriptor sets and 6 pipelines,
  0 vertex buffers and 0 index buffers, whatever the sector count. Recording the frame takes
  about 0.05 ms of CPU and the submit about 0.03 ms.
- **Pass timing changes no pixel.** With a fixed draw order, timing on against timing off
  differs by 0 pixels at all 5 spots.
- **Over the whole route** the frame carries 5.8 M camera triangles on average, and 57% of
  them are things other than plants more than 1,500 m away. Route times were taken under load
  (other GPU jobs running) and are not quotable yet; the counts and shares are.
- **Repeat check:** two separate runs of the 5 spots agree within 10% on 58 of 60 rows
  (per-config minimum); the worst row is 13.3%. On medians, 45 of 60 rows agree within 10%;
  the two worst spots were disturbed in run B (see "Repeat check").

Two of the five spots have a broken picture that makes their occlusion numbers too high. They
are marked below and left out of the summary above.

## How it was measured

- `wts fly --gpu-times FILE` turns on `wts_render::timing`: 8 timestamp marks per frame in the
  one command buffer (frame start, uploads, culling, shadows, opaque, cut-out, sky, blend). Off
  by default; when off the renderer holds `None` and writes no mark.
- `--gpu-spots m,m,..` parks the camera at route distances, waits for streaming to go calm,
  then times 240 frames per configuration. The spots are 10%, 30%, 50%, 70% and 90% of the
  49.3 km route: 4,930 m, 14,789 m, 24,648 m, 34,507 m and 44,366 m.
- Distance bands: the culling shader gets a measuring filter (`Frame.band`: min distance, max
  distance, class). Each band is drawn alone, once with plants only and once with everything
  else, so 8 configurations plus "all". The filter also applies to the shadow buckets. "Plants"
  are draws whose material has the vegetation flag.
- Counts come from the culling pass's own per-bucket draw and triangle counters.
- Hidden draws: after a frame, a compute pass writes one record per emitted camera draw
  (bounding sphere, bucket, triangles). The depth buffer is read back and each sphere's screen
  rectangle is tested on the CPU two ways: "exact" against every full-resolution depth texel,
  and "Hi-Z 2x2" against a farthest-depth pyramid at the mip where the rectangle covers at most
  2x2 texels, which is what a GPU Hi-Z test does. Spheres that reach the near plane count as
  visible. The frame is then drawn again with the hidden draws masked out and timed.
- CPU: `cpu_record` is the time to record the frame's command buffer, `cpu_submit` the queue
  submit call. State changes are counted where they are recorded.
- `wts gpu-report A.tsv [B.tsv] [--stat p50|mean|min|p95]` prints the tables and the repeat check.
- The two spot runs ran through `spira-tool heavy --gpu --exclusive-gpu` (no other queued job
  on the card). Both route flights ran as plain `--gpu` jobs beside other sessions' GPU work
  and beside each other; every route number is marked "under load". A quiet-PC route run is
  still owed.

Times are p50 over 240 frames unless a column says otherwise. Shadow time swings between two
values from frame to frame because the far cascades take turns (`WTS_SHADOW_STAGGER`), so its
median can land on either value; see the repeat check.

## Per pass at the 5 spots (run A, p50 ms)

| spot | culling | shadows | opaque | cut-out | sky | blend | GPU total | GPU total, min | CPU record | CPU submit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 4,930 m | 0.206 | 0.211 | 0.327 | 0.430 | 0.012 | 0.049 | 1.240 | 1.078 | 0.052 | 0.030 |
| 14,789 m | 0.182 | 0.130 | 0.593 | 0.528 | 0.000 | 0.112 | 1.557 | 1.500 | 0.354 | 0.036 |
| 24,648 m | 0.166 | 0.223 | 0.635 | 0.125 | 0.011 | 0.078 | 1.245 | 1.070 | 0.056 | 0.033 |
| 34,507 m | 0.139 | 0.252 | 0.389 | 0.389 | 0.008 | 0.105 | 1.325 | 1.129 | 0.058 | 0.033 |
| 44,366 m | 0.182 | 0.125 | 0.999 | 0.479 | 0.010 | 0.133 | 2.127 | 1.829 | 0.073 | 0.039 |

Uploads took under 0.001 ms at every parked spot (nothing streams once the spot is calm). There
is no separate depth pass: opaque and cut-out write depth as they draw. The CPU record figure at
14,789 m is 0.354 ms in the first block and 0.056 ms in the repeat block of the same run, so
read it as 0.05 to 0.07 ms with one disturbed block.

Draws and triangles the culling emitted per frame:

| spot | opaque draws | cut-out draws | blend draws | opaque tris | cut-out tris | blend tris | shadow draws | shadow tris |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 4,930 m | 4,314 | 8,705 | 768 | 1,042,273 | 1,441,499 | 146,764 | 1,979 | 1,015,926 |
| 14,789 m | 6,763 | 10,091 | 1,450 | 2,383,791 | 689,201 | 393,513 | 444 | 323,032 |
| 24,648 m | 7,137 | 1,597 | 1,005 | 2,811,138 | 450,222 | 353,162 | 1,738 | 1,352,344 |
| 34,507 m | 4,505 | 5,492 | 1,485 | 1,825,758 | 2,574,496 | 387,597 | 1,769 | 963,574 |
| 44,366 m | 12,196 | 8,430 | 1,692 | 3,311,276 | 1,009,606 | 488,046 | 967 | 399,332 |

## Cost by distance band, plants against the rest

Drawing time (shadows + opaque + cut-out + blend, p50 ms) with only that band and class
enabled. An empty configuration still costs 0.015 ms (clears), which is what the "1,500+ m
plants" row shows: no plant is drawn past 1,500 m at this view step.

| band, class | 4,930 m | 14,789 m | 24,648 m | 34,507 m | 44,366 m |
|---|---:|---:|---:|---:|---:|
| 0 to 250 m, plants | 0.071 | 0.034 | 0.025 | 0.145 | 0.103 |
| 0 to 250 m, rest | 0.162 | 0.187 | 0.225 | 0.210 | 0.120 |
| 250 to 750 m, plants | 0.164 | 0.196 | 0.027 | 0.094 | 0.157 |
| 250 to 750 m, rest | 0.154 | 0.067 | 0.200 | 0.294 | 0.135 |
| 750 to 1,500 m, plants | 0.255 | 0.273 | 0.033 | 0.244 | 0.193 |
| 750 to 1,500 m, rest | 0.060 | 0.052 | 0.228 | 0.288 | 0.242 |
| beyond 1,500 m, plants | 0.015 | 0.015 | 0.015 | 0.015 | 0.015 |
| beyond 1,500 m, rest | 0.246 | 0.657 | 0.400 | 0.020 | 0.924 |

The bands add up: at 4,930 m the eight rows minus their clears sum to 1.007 ms against 1.017 ms
for the four drawing passes of the full frame.

What stands out:

- **Beyond 1,500 m, not plants, is the largest single cell at three spots** (0.40 to 0.92 ms,
  up to 43% of the frame). At 44,366 m that band is 9,203 opaque draws and 2.5 M triangles.
  Nearly all of it is hidden or tiny (78% of its draws fail the Hi-Z test there).
- **Plants 750 to 1,500 m away cost 0.19 to 0.27 ms where there are plants**, more than the
  plants in the nearest 750 m together at two spots. At 4,930 m that band is 4,874 draws and
  877,390 cut-out triangles.
- The nearest 250 m never costs more than 0.37 ms for both classes together, most of it
  shadows (0.07 to 0.16 ms for the near "rest" band).

Triangle and draw counts per band and class are in the hidden-draw tables below.

## CPU side and state changes

| spot | descriptor set binds | pipeline binds | index buffer binds | vertex buffer binds | push constants | indirect draw calls | direct draw calls | compute dispatches |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 4,930 m | 3 | 6 | 0 | 0 | 6 | 6 | 1 | 1 |
| 14,789 m | 3 | 6 | 0 | 0 | 6 | 6 | 1 | 1 |
| 24,648 m | 3 | 6 | 0 | 0 | 6 | 6 | 1 | 1 |
| 34,507 m | 3 | 6 | 0 | 0 | 5 | 5 | 1 | 1 |
| 44,366 m | 3 | 6 | 0 | 0 | 6 | 6 | 1 | 1 |

This closes the ledger's "buffer-switch cost" item for the current renderer: geometry is pulled
from storage buffers through one descriptor set, each bucket is one indirect call, and nothing
is rebound per sector or per draw. The 3 descriptor binds are the same one set bound once each for
culling, shadows and the main pass. Recording takes 0.05 to 0.07 ms and the submit 0.03 to 0.04 ms.

## Occlusion culling: what the code does

Read in `crates/wts-render/shaders/cull.comp`, `draw.task` and `src/lib.rs`.

- `cull.comp` runs once per frame over every draw slot. Per draw it checks: slot in use, chunk
  visible, LOD pick, view distance (objects and vegetation separately), smallest size in
  pixels, and a bounding-sphere test against 5 frustum planes. Survivors are appended to their
  bucket's indirect command list.
- `draw.task` (mesh-shader path) culls meshlets by frustum only. Cone culling is switched off.
- No depth pyramid is built, no pass samples depth, and the culling pass has no input from the
  previous frame. The renderer keeps no per-draw visibility between frames.

So there is no Hi-Z culling of any kind. Two-phase would mean: draw what was visible last
frame, build the pyramid from that depth, test everything else against it, draw the newly
visible ones, and store the result for next frame.

## Draws hidden behind the final depth buffer

Camera buckets only (shadows are not tested). "Hi-Z 2x2" is what a real implementation could
reach; "exact" is the upper bound.

| spot | camera draws | camera triangles | hidden draws, Hi-Z | hidden triangles, Hi-Z | hidden draws, exact | hidden triangles, exact | picture |
|---|---:|---:|---:|---:|---:|---:|---|
| 4,930 m | 13,787 | 2,630,536 | 6,312 (45.8%) | 800,746 (30.4%) | 7,842 (56.9%) | 1,095,913 (41.7%) | sound |
| 14,789 m | 18,304 | 3,466,505 | 16,574 (90.5%) | 3,226,214 (93.1%) | 17,051 (93.2%) | 3,267,851 (94.3%) | **broken** |
| 24,648 m | 9,739 | 3,614,522 | 3,755 (38.6%) | 855,005 (23.7%) | 4,839 (49.7%) | 1,204,363 (33.3%) | sound |
| 34,507 m | 11,482 | 4,787,851 | 3,994 (34.8%) | 778,701 (16.3%) | 6,977 (60.8%) | 2,225,206 (46.5%) | sound |
| 44,366 m | 22,318 | 4,808,928 | 14,712 (65.9%) | 1,899,354 (39.5%) | 16,909 (75.8%) | 2,819,140 (58.6%) | **broken** |

Why two spots are marked broken:

- 14,789 m: a terrain sheet hangs over the road and covers the whole sky (top two thirds of
  the picture). It hides everything behind it, so 100% of the draws beyond 1,500 m test hidden.
- 44,366 m: a huge blurred plant card stands as a wall on the right (x 1080 to 1920, y 250 to
  700) and hides the far scene behind it.

Fix those two models and measure again before trusting their numbers. They are still useful as
a rough stand-in for "over a crest": when something big really does fill the view, 66 to 90% of
draws are removable.

Hidden share by band and class at the three sound spots (Hi-Z 2x2, share of that cell's triangles):

| band, class | 4,930 m | 24,648 m | 34,507 m |
|---|---:|---:|---:|
| 0 to 250 m, plants | 4.7% of 15,011 | 0% of 563 | 0% of 51,886 |
| 0 to 250 m, rest | 0.1% of 383,403 | 0.9% of 454,563 | 0.1% of 193,695 |
| 250 to 750 m, plants | 18.6% of 325,861 | 57.6% of 4,233 | 1.2% of 435,879 |
| 250 to 750 m, rest | 0.5% of 167,406 | 4.6% of 444,572 | 4.7% of 1,097,479 |
| 750 to 1,500 m, plants | 60.8% of 877,390 | 14.1% of 27,623 | 23.0% of 1,908,843 |
| 750 to 1,500 m, rest | 5.9% of 171,327 | 16.8% of 763,522 | 25.9% of 1,089,823 |
| beyond 1,500 m, rest | 28.2% of 690,138 | 36.3% of 1,919,446 | 0% of 10,246 |

The gap between Hi-Z and exact is widest for plants (34,507 m: 18.5% against 61.5% of plant
triangles). Tree bounding spheres are large, and a 2x2 test on a coarse mip lets them through.
Tighter bounds (boxes, or per-meshlet tests in the task shader) would close part of that gap.

Frame time with the hidden draws masked out (p50 ms, same run):

| spot | all | without Hi-Z-hidden | saved | without exact-hidden | saved |
|---|---:|---:|---:|---:|---:|
| 4,930 m | 1.240 | 0.963 | 0.277 | 0.873 | 0.367 |
| 14,789 m (broken) | 1.557 | 0.497 | 1.060 | 0.469 | 1.088 |
| 24,648 m | 1.245 | 0.981 | 0.264 | 0.889 | 0.356 |
| 34,507 m | 1.325 | 1.101 | 0.224 | 0.896 | 0.429 |
| 44,366 m (broken) | 2.127 | 1.000 | 1.127 | 0.813 | 1.314 |

Only camera passes shrink; shadows are untouched. The masked culling pass itself costs 0.01 to
0.04 ms more than the plain one, and that is inside these figures.

### Size and cost to build two-phase Hi-Z

It is not built. Building it would take:

1. A per-draw "visible last frame" bit buffer, keyed by draw slot (slots are stable).
2. Culling split in two dispatches. Phase 1 emits the draws visible last frame. Phase 2 tests
   the rest, and re-tests phase 1's, against the pyramid and writes the bits for next frame.
3. A depth pyramid pass (farthest depth, about 11 mips at 1080p) between the two.
4. Each camera bucket drawn twice (phase 1 list, phase 2 list), so the main render pass is
   split around the pyramid build with depth kept. Indirect calls go from 6 to about 10.
5. Optional: the same test per meshlet in `draw.task`.

Runtime cost, from these measurements: one culling dispatch over the whole draw list is 0.14
to 0.21 ms, and phase 2 is about that again. The pyramid is not measured; a 1080p pyramid is
usually 0.05 to 0.1 ms on this class of card, so call the added cost 0.2 to 0.3 ms. Against a
gross saving of 0.22 to 0.28 ms at the sound spots, the net is about zero here, and positive
(0.7 to 0.9 ms) only where something large fills the view.

Work: about 600 to 900 lines across `cull.comp`, a new pyramid shader, `lib.rs` (pass split,
buffers, pipelines) and tests, with the fixed-order mode and the hidden-draw test from this
branch as the correctness check (masked frames must stay at 0 differing pixels, and no draw may
pop in a frame late when the camera turns). Estimate 2 to 3 working sessions.

When it would pay: higher view steps, slower cards, or more expensive pixels, because the
saving scales with what is drawn and the 0.2 to 0.3 ms cost does not. Cheaper first steps this
data points at: a tighter far cut or smaller-than-N-pixels cut for the "beyond 1,500 m, rest"
band, and LOD or distance tuning for plants at 750 to 1,500 m. Both bands are where the time
and the hidden triangles are.

## Whole route

**Every time in this section is "under load".** The owner stopped exclusive GPU runs for the
night, so both route flights ran outside the queue beside other sessions' GPU and game jobs.
Whole stretches show it: in the plain flight the culling pass, which costs 0.14 to 0.25 ms
everywhere else, reads 7 to 10 ms from 70% of the route on, and that flight logged 3,055
frames over 33 ms (the band-split flight 732). Those are not gate verdicts. The draw and
triangle counts do not depend on load; the times need a quiet-PC run before anyone builds on
them.

Plain flight (`wts fly --gpu-times`, 52,984 frames in 539.2 s, 49.3 km at 4x speed), under load:

| stretch | culling | shadows | opaque | cut-out | sky | blend | GPU total p50 | GPU total min | opaque draws | cut-out draws | blend draws | camera tris | shadow tris |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| whole route | 0.222 | 0.152 | 2.354 | 1.157 | 0.011 | 0.278 | 4.777 | 0.736 | 10,420 | 7,803 | 2,479 | 5,775,012 | 915,274 |
| 0 to 10% | 0.227 | 0.393 | 2.381 | 1.180 | 0.010 | 0.630 | 5.383 | 1.549 | 11,904 | 11,980 | 3,250 | 6,975,633 | 1,465,101 |
| 10 to 20% | 0.245 | 0.117 | 2.263 | 1.339 | 0.011 | 0.166 | 4.502 | 1.349 | 7,009 | 10,885 | 1,523 | 5,942,286 | 408,813 |
| 20 to 30% | 0.218 | 0.165 | 1.967 | 1.253 | 0.011 | 0.138 | 4.345 | 1.188 | 6,083 | 9,300 | 1,319 | 4,874,093 | 1,442,739 |
| 30 to 40% | 0.225 | 0.131 | 2.851 | 1.135 | 0.009 | 0.249 | 5.241 | 1.701 | 11,477 | 9,662 | 2,367 | 4,821,053 | 379,695 |
| 40 to 50% | 0.210 | 0.479 | 5.038 | 0.936 | 0.002 | 0.822 | 7.763 | 2.065 | 17,264 | 4,479 | 3,340 | 7,516,741 | 1,099,502 |
| 50 to 60% | 0.208 | 0.129 | 1.759 | 0.261 | 0.011 | 0.122 | 2.902 | 0.736 | 7,192 | 2,542 | 1,778 | 3,584,674 | 596,650 |
| 60 to 70% | 0.218 | 0.106 | 2.587 | 0.386 | 0.010 | 0.504 | 4.248 | 1.883 | 17,703 | 4,591 | 5,529 | 8,195,491 | 750,979 |
| 70 to 80% | 7.410 | 13.419 | 11.845 | 9.219 | 0.312 | 1.103 | 55.130 | 16.695 | 8,101 | 5,425 | 2,323 | 5,347,768 | 997,349 |
| 80 to 90% | 8.174 | 7.972 | 10.387 | 3.311 | 0.014 | 1.108 | 41.675 | 16.233 | 11,479 | 5,811 | 2,735 | 5,401,122 | 578,084 |
| 90 to 100% | 9.705 | 14.670 | 15.773 | 9.486 | 0.256 | 1.417 | 59.715 | 24.760 | 28,747 | 9,296 | 4,580 | 9,296,311 | 511,354 |

Times are p50 ms; counts are means per frame. The pass times in the 70 to 100% rows are another
job's GPU time, not ours: 8,101 opaque draws cannot cost 11.8 ms where 17,703 cost 2.6 ms.

Read with that caution:

- In motion the frame carries more than at the parked spots: 5.8 M camera triangles on
  average against 2.6 to 4.8 M at the spots, and up to 9.3 M in the last tenth (28,747 opaque
  draws per frame).
- Opaque is the largest pass on every stretch, then cut-out. Culling stays flat.
- CPU: recording the frame took 0.087 ms (p50) and the submit 0.038 ms over the whole route,
  under load. State changes per frame were the same as at the spots: 3 descriptor set binds, 6
  pipeline binds, 0 vertex and 0 index buffer binds.
- Uploads (streaming new sectors into GPU buffers) are 0.000 ms at p50 and 0.041 ms at p95.

Band split over the whole route (`--gpu-bands`: each frame draws one band and class, taking
turns, 153,649 frames in 539.5 s), under load:

| band, class | drawing time p50 ms | opaque draws | cut-out draws | blend draws | camera tris | share of camera tris | shadow tris |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0 to 250 m, plants | 0.073 | 1 | 213 | 0 | 48,794 | 0.8% | 114,279 |
| 0 to 250 m, rest | 0.141 | 263 | 36 | 68 | 266,837 | 4.2% | 633,473 |
| 250 to 750 m, plants | 0.135 | 5 | 2,327 | 0 | 469,599 | 7.5% | 0 |
| 250 to 750 m, rest | 0.104 | 874 | 113 | 266 | 430,449 | 6.8% | 208,184 |
| 750 to 1,500 m, plants | 0.638 | 6 | 3,911 | 0 | 736,653 | 11.7% | 0 |
| 750 to 1,500 m, rest | 0.158 | 1,729 | 229 | 452 | 739,720 | 11.7% | 16,783 |
| beyond 1,500 m, plants | 0.018 | 0 | 0 | 0 | 0 | 0% | 0 |
| beyond 1,500 m, rest | 1.687 | 9,059 | 1,358 | 2,067 | 3,608,629 | 57.3% | 4,250 |
| all | 3.665 | 11,937 | 8,188 | 2,854 | 6,300,742 | 100% | 976,895 |

Drawing time is shadows + opaque + cut-out + blend; an empty band costs about 0.018 ms here.
Because of the load the band times do not sum to the "all" row, so use the shares, not the
milliseconds.

- **57% of all camera triangles and 54% of camera draws over the route are "beyond 1,500 m,
  not plants".** It is also the most expensive band by a wide margin. This agrees with the
  parked spots and is the first place to look for time.
- **Plants at 750 to 1,500 m are the second cost** (0.64 ms under load, 3,911 cut-out draws per
  frame), three times what the plants in the nearer 750 m cost together.
- Everything within 250 m is 5% of the camera triangles; it carries most of the shadow
  triangles (748,000 of 977,000).


## Picture check

One frame per spot was saved with pass timing off, with it on, and with the hidden draws
masked. Pixels differing (any channel, any amount) out of 2,073,600:

| spot | same settings twice (normal order) | fixed order: off against off | fixed order: timing on against off | fixed order: Hi-Z-hidden removed | fixed order: exact-hidden removed |
|---|---:|---:|---:|---:|---:|
| 4,930 m | 382 | 0 | 0 | 0 | 0 |
| 14,789 m | 1,181 | 0 | 0 | 0 | 0 |
| 24,648 m | 50,878 | 0 | 0 | 0 | 0 |
| 34,507 m | 25 | 0 | 0 | 0 | 0 |
| 44,366 m | 227 | 0 | 0 | 0 | 1 |

- **Two frames with identical settings are not identical in the normal renderer.** The culling
  pass appends draws in whatever order its threads finish, and where two surfaces share a depth
  the winner changes from frame to frame. At 24,648 m that is 2.5% of the picture. A player
  would see it as shimmer on those surfaces. This was there before this work.
- To compare exactly, the branch adds a fixed-order culling mode for measuring
  (`Renderer::set_ordered_culling`): every draw goes to its own slot. In that mode timing on or
  off changes 0 pixels, and so does removing the Hi-Z-hidden draws.
- The "exact" hidden test removed one draw that owned 1 pixel at 44,366 m, in both runs. The
  Hi-Z 2x2 test made no such error. Treat "exact" as an upper bound that is off by about one
  draw in 22,000.

Defects seen in the saved pictures (all present with timing on and off alike):

- 14,789 m: terrain sheet across the sky, top two thirds of the frame; a floating terrain
  slab at the left edge (x 0 to 660, y 0 to 300).
- 44,366 m: blurred plant card as a wall on the right; a second flat tree card above it
  (x 1230 to 1920, y 250 to 440).
- 24,648 m and 44,366 m: bright flat green strips along both road edges where a verge texture
  should be; pale blue flat patches beside the rails and at the junction (x 0 to 1100, y 590 to 720).
- 34,507 m: flat green patches on the median (x 360 to 720, y 600 to 640) and at the lower
  right (x 1640 to 1800, y 840 to 900); leaf edges are hard and aliased.
- 4,930 m: green strips where verge textures should be, dark untextured overpass decks,
  hard-edged terrain tint patches, aliased lamp posts.

## Repeat check

Runs A and B are two separate processes, same binary, same 5 spots, 240 frames per
configuration, both with the GPU to themselves. Draw and triangle counts are identical in both.

Tolerance: 10% of the larger value, or 0.02 ms for small values, on the GPU frame total of each
of the 60 spot-and-configuration rows.

| statistic | rows within tolerance | worst row |
|---|---:|---|
| minimum over 240 frames | 58 of 60 | 13.3% (34,507 m, 0 to 250 m rest: shadows 0.105 against 0.067 ms) |
| median (p50) | 45 of 60 | 44.2% (4,930 m, 750 to 1,500 m plants) |

Full-frame rows:

| spot | min A | min B | p50 A | p50 B |
|---|---:|---:|---:|---:|
| 4,930 m | 1.078 | 1.158 | 1.240 | 1.915 |
| 14,789 m | 1.500 | 1.506 | 1.557 | 1.614 |
| 24,648 m | 1.070 | 1.092 | 1.245 | 1.284 |
| 34,507 m | 1.129 | 1.130 | 1.325 | 1.309 |
| 44,366 m | 1.829 | 1.971 | 2.127 | 2.709 |

Three spots repeat within 3.5% on the median. The other two were disturbed in run B: at 4,930 m
B's cut-out pass ranged from 0.45 to 2.0 ms within one 240-frame block (A: 0.42 to 1.0), the
spot took 10.8 s to settle against 5.4 s, and CPU record time was 4 times higher, all of which
point at other work on the PC (builds and games from other sessions still run; only the GPU
queue is exclusive). The minimums agree because they are the frames nothing interrupted. Use
the minimum for comparing builds and the median for what a player gets on a quiet PC.

Inside one run, the "all" block measured twice (several seconds apart) agrees within 4.2% on
the median at every spot in run A.

## Limits

- One card, one resolution, one view step. Absolute times will not carry to another GPU; the
  shares and counts will.
- Band costs are measured one band at a time, so they leave out any overdraw one band saves
  another. The sum check above says that effect is small at 4,930 m.
- The hidden test uses bounding spheres, the same data the culling pass has. Shadow cascades
  were not tested for occlusion.
- The pyramid cost in the build estimate is not measured.
