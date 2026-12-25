# Research prompt: provably safe hiding behind foliage

Drafted 2026-12-05 for an outside research round. The report it produces gets saved next to
this file and gets a ledger row in `README.md`.

---

I am building a clean-room open-source engine (Rust, Vulkan 1.3, GPLv3) that plays the content
of a truck driving game from the player's own install. The picture must match the original game
at stock settings, so nothing that is visible may ever be removed, not even for one frame.

Research question: can dense vegetation be used as an occluder with a guarantee, and if so how?

What I know about my data, measured on a 49 km desert highway route (46 map sectors):
- 1.9 million plant placements, against about 23,000 placements of large opaque models.
- Plants are drawn with alpha test at 0.05 plus a dithered fade between detail levels. They
  move in wind. The game also runs SMAA and a temporal pass.
- Terrain alone hides about 61% of in-range objects from a 200 m stretch of road.
- Single solid buildings and walls hide only 0.8% to 8% of what terrain leaves visible.
- The camera is bound to roads: a tube around each lane, about 2.2 to 3 m eye height, plus two
  side mirrors looking backward. Top speed about 36 m/s. All world content is static and known
  at build time, so hours of offline work per map are acceptable.
- No measurement yet of how much vegetation hides. Every test so far counts it as hiding nothing.

Please answer these, in this order:
1. Prior work, 2015 to today, on occlusion by partly transparent or alpha-tested geometry:
   opacity or coverage accumulation, aggregate occluders, "occluder fusion" for foliage,
   voxel or volumetric occluders, hashed-alpha coverage bounds, forest or hedge proxies. For
   each: what is guaranteed, what is only likely, and its measured error if published.
2. Is there any method that gives a true guarantee (zero missing pixels) for a camera region,
   not a single viewpoint? If none, say so plainly and describe the nearest method and exactly
   where its guarantee fails.
3. Design the strongest conservative method you can for my case. It must handle wind
   movement, detail-level fades, gaps between leaves, the low alpha threshold, mirrors, and
   anti-aliasing that reads neighboring pixels. State the proof obligation in plain words: what
   must be shown, offline, for an object behind a tree line to be skipped for a whole road
   stretch.
4. A cheaper fallback with no guarantee needed: using vegetation only to order or delay work
   (draw order, loading priority, detail-level choice within stock rules) so that a wrong guess
   costs time and never a pixel.
5. The cheapest experiment that decides whether this is worth building: what to count offline
   on my data, with a kill line.
6. How shipped engines treat foliage in occlusion culling (Unreal, Unity, Frostbite, Decima,
   REDengine, id Tech, Snowdrop, flight and driving simulators), with sources.

Rules for the report:
- Mark every claim as one of: verified on a primary source today, from memory, or your own
  inference. Give the link for each verified claim.
- Mark every gain as measured by the authors, or assumed by you. Do not present assumed gains
  as results.
- For code: name the license from the repository's license file. Only MIT, Apache-2.0, BSD,
  zlib, MPL-2.0, LGPL and GPL-compatible sources can be used; others are ideas only.
- List patents you find that cover the methods, with numbers.
- End with a section "What I could not verify".
- Plain language. Tables for comparisons. No marketing words.
