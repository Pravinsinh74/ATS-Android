# Codex road-engine research, round 2 (outside report)

Received 2026-12-05 from the owner, pasted as chat text. Saved as received; tables arrived
flattened to tab-separated rows and formulas as raw TeX. The two files it links
(`Road_Specialized_Engine_Research.md`, the full designs, and `Candidate_Search_Audit.csv`, the
92 search queries and sources) were not supplied, and source links did not survive the paste.

Every gain in it is the author's assumption (its own "E" mark). Nothing was run on our engine.
Our examination against measured data is in `codex-round2-examination.md`; the ledger is in
`README.md`.

---

The strongest opportunity: compile the road, then render the current view

The most unusual idea worth testing is a reusable library of checked hiding proofs for repeated bridges, buildings and other opaque assemblies. The most practical early experiments are complete first-view startup capsules, exact reuse of generated road/fence geometry, and compressed instance data that the GPU can consume without expanding entire tables.

The research produced 92 raw candidates: eight individual constraints, all 28 pairs, and all 56 triples. Each received a recorded prior-art search. After closer checks, only two complete combinations remain narrowly unlocated; the other thirteen ranked proposals are known mechanisms adapted to this engine. I cannot substantiate fifteen previously undisclosed inventions.

The complete report and searchable audit are here:

* Road_Specialized_Engine_Research.md⁠￼ — the full designs, arithmetic, failure analysis, 92-candidate slate, ranked survey, supplementary novelty searches and verification gaps.
* Candidate_Search_Audit.csv⁠￼ — all 92 original candidates, literal search queries, final verdicts, closest primary-source links and verification qualifications.

Research and source-check date: 5 December 2026.

How to read the claims

* V: Verified on a primary source today. Published benchmarks are the authors’ results, not independently reproduced results.
* U: Supplied by you; not independently verified.
* E: Proposed design, inference, conditional arithmetic or build-cost estimate.
* NV: Not verified.
* N: The specified combination was not found in the recorded searches. This does not establish global novelty.
* K: Known mechanism in this setting. S: Already standard. R: Rejected from the shortlist.

All proposed gains, implementation plans and effort estimates below are E. Source descriptions are V unless explicitly marked NV.

The measurements impose useful limits

Your 0.5 ms medium-distance increment is the most useful rendering number, but it is not an isolated culling timer. A proposal must save:

0.5\text{ ms}\times\text{removable fraction}\times\text{eliminated share}
-\text{new overhead}.

If that increment is mostly shading visible vegetation, sophisticated visibility preprocessing may save very little. At a hypothetical 6 ms frame, removing 0.2 ms raises throughput by about 3.45%.

Your 49 km route already has zero late sectors on 2 GB. Better planning should therefore prove lower memory, greater reach or better latency tails—not claim to solve a demonstrated streaming failure.

The stock game’s 25–36 s load time and 149–451 fps are not this engine’s startup and frame-time baselines. Similarly, the 117 ms cached-sector p95 and 840 ms cold build cannot be subtracted without knowing their stage boundaries.

Two correctness rules apply throughout:

1. The camera domain is a road tube, not a mathematical line. Lane position, suspension, eye height, head movement and actual mirror cameras matter.
2. Invisible in the windshield does not mean irrelevant. Mirrors, shadows, reflections, transparency and in-flight GPU work can keep an object or resource necessary.

A farther-distance mode necessarily adds visible content. Test exact parity at stock distance, then evaluate extended distance using the same stock appearance.

⸻

1. Ranked list: the fifteen best proposed designs

The ranking combines research value and plausible usefulness. Several entries share infrastructure and savings; they are not fifteen additive speedups.

1. Reuse a checked hiding proof wherever the same assembly occurs — N

Plain description. A particular bridge hides a region behind it from a stretch of road. Prove that once, then reuse the proof at identical copies of the bridge. The objects it hides need not themselves be copies.

Construction. Cook a hidden volume in the assembly’s local coordinates. A placed copy can reuse it only when the inverse-transformed road and mirror observer regions fit inside the certified observer region, and the target’s conservative bound fits inside the hidden volume.

The proof must refer to geometry actually drawn at the current stock LOD and pass state. A wall removed by a coarse LOD cannot remain an occluder. The checker must account for clipping, backfaces, opacity, deformation, depth bias, depth ties and justified numerical margins.

Novelty boundary. Conservative hidden volumes from observer regions—including street regions—were published in 2000. Instanced occluder proxies appeared in the 2001 driving-horizon work. Current CullThrottle documentation already describes motion-validity bounds, witnesses and generation invalidation. 

What remains unlocated is the complete combination of canonical proof templates reused across distinct transformed copies, checked road-plus-mirror containment, selective witness invalidation, and an independent rendering-contract checker. Searches included occlusion certificate instancing, visibility proof template instanced, precomputed occlusion volumes instances, and local-coordinate, witness and patent variants.

Conditional gain. If 1,000 placements otherwise require 50 ms each, but only 50 reusable templates are needed, proof work falls from 50 s to 2.5 s plus validation. Runtime example:

0.5\times0.60\times0.70-0.02=\mathbf{0.19\text{ ms}}.

Those fractions are assumptions. This runtime saving overlaps #5.

Defeaters and fallback. Unique bends, broad junctions, high cameras, alpha foliage and changing LODs may leave little reusable hidden volume. Reject the certificate and use ordinary culling. Changed supporting geometry revokes dependent proofs. Boundary screenshots can find failures; they cannot prove continuous correctness.

Cheapest decisive experiment. Census the twenty most repeated opaque assemblies, then implement one analytic box/prism proof over real road and mirror tubes. Stop if useful occlusion rarely repeats or checks cost as much as the removed work.

Cost: 5–10 days for the experiment; 2–4 months for a robust implementation.

2. Give every junction a memory plan covering all reachable exits — N

Plain description. Keep immediately needed scenery ready for whichever turn the driver takes. Keep later branch-only scenery in a smaller exact form until it must be expanded. Mirrors extend how long scenery behind the truck remains necessary.

Construction. Treat each asset as having several states: stored, decoded recipe, expanded CPU geometry, compressed GPU data and expanded GPU data. Charge memory, preparation time and temporary transition storage separately.

The planner minimizes peak RAM/VRAM occupancy while meeting every reachable branch’s first-use deadlines. Plans must make identical decisions until the actual turn is observed. A simulator that secretly knows the chosen exit is only an optimistic lower bound.

Novelty boundary. Known-future variable-size caching, partial readiness, multiple representations and alternative-path map prefetch all have close precedents. The unlocated part is their joint robust optimization across road exits, every required view/pass, and representation-transition deadlines. 

Searches included robust prefetching scenario cache optimization, asset residency route deadline game, prefetch dominator cache graph, and all-path/compressed-state variants.

Conditional gain. Within one hypothetical RAM pool:

* Common/immediate content: 400 MB.
* Three expanded branch groups: 3 × 200 MB.
* Fully expanded total: 1,000 MB.
* Three exact 50 MB preparation states instead: 550 MB before expansion.

That is 450 MB saved at that instant. Expanding one branch while retaining the alternatives raises occupancy to 700 MB, or 750 MB while its compressed source also remains, before other staging. Actual peak savings require replaying transitions.

Defeaters and fallback. If every exit becomes visible immediately, every exit must already be ready. Many exits, insufficient preparation slack and unpredictable I/O can eliminate savings. Wrong turns outside the prepared horizon and free-camera jumps use ordinary loading and may stall.

Experiment. Replay real resource-use traces at 2, 1.75 and 1.5 GB, including deliberate wrong turns. First ask whether even a future-aware oracle saves 10%; then enforce the real all-exit constraints.

Cost: 2–4 days for simulation; 3–6 weeks once demand intervals exist.

3. Prepare the complete first view of the last save before the next launch — K

Plain description. While parked or idle, save ready-to-use immutable scene products for the next startup: geometry, textures, mirror dependencies and draw data. Rebuild changing simulation state at launch.

Use relative offsets and content IDs, never stale process pointers or GPU handles. Relocatable immutable blobs and Vulkan’s newer image/pipeline caching facilities provide the antecedents. 

Conditional gain. If 400 ms of an 840 ms critical path is construction, replacing that construction with 20 ms of fixups saves 380 ms, less additional I/O. The real stage split is NV; this does not predict a whole-save load time.

Defeaters/fallback. Content/schema changes invalidate portable products. Native image snapshots require matching optimalTilingLayoutUUID and image properties; pipeline binaries require the implementation’s global key and exact creation inputs. Keep the portable loader and rebuild traffic, weather and lighting state.

Experiment. Time one cold and warm save, then persist its largest immutable construction product. Kill if construction is under 5% of startup or extra reads erase the gain.

Cost: 2–3 days; 1–3 weeks for a useful implementation.

4. Find different recipes that produce exactly the same geometry — K

Plain description. Some curved road or fence descriptions may generate identical meshes. Generate once and reuse the exact result.

Hash source geometry, curve parameters, UVs, subdivisions, generator version and numeric mode. Different recipes may share only after exact output comparison. Existing mesh deduplication is direct prior art; tolerance-based matching is insufficient here. 

Conditional gain. If expansion occupies 60% of the 840 ms removable critical-path wall time, and half gains previously absent reuse:

840\times0.60\times0.50=\mathbf{252\text{ ms}}

before lookup/read overhead.

Already shared base models count zero. Because your disk format stores recipes, persisting expanded products may increase disk usage; no reduction of the 11–25 GB output is forecast.

Defeaters/fallback. Unique bends, UV seams and origin-dependent rounding defeat equality. Keep those products separate. This optimization otherwise survives arbitrary cameras.

Experiment. Add input/output hashes and expansion timers to one cook. Count duplicate bytes and removable milliseconds, not duplicate filenames.

Cost: 1–2 days; 1–2 weeks.

5. Divide each road interval into proved-irrelevant and uncertain scene work — K

Plain description. Prove that some objects cannot contribute to a particular pass anywhere along a road interval. Continue normal GPU testing for everything uncertain.

This is conservative from-region visibility adapted to road tubes. The broad mechanism, including street-based preprocessing, is old. 

Conditional gain. This supplies the 0.19 ms scenario in #1, rather than adding another 0.19 ms. If visible foliage shading dominates the distance increment, savings may approach zero.

Defeaters/fallback. Open plains, interchanges and elevated cameras weaken proofs. Alpha foliage, uncertain raster boundaries and unproved shadow dependencies remain in the normal path. A free camera selects spatial culling immediately.

Experiment. In one dense sector, admit only simple opaque building/terrain proofs under the actual stock LOD/pass contract. Measure every GPU stage and attack boundaries and narrow visibility holes.

Cost: 3–7 days for a restricted test; 1–3 months for a checked cooker.

6. Store scene-list changes along the road like a lossless video stream — K

Plain description. Save a complete eligible-object list occasionally, then additions and removals as distance changes. Decode scene lists, while rendering current lighting and pixels every frame.

Distance-indexed visibility events, trajectory envelopes and variable camera speed are explicitly described in a 2000 patent. This broad idea is not new. 

Conditional gain. A 400,000-object bitmap takes 50 kB. Six such bitmaps every 10 m over 49 km would consume approximately 1.47 GB before compression.

A toy 4 km tape with 50 changing 32-bit IDs per metre and 50 kB checkpoints every 128 m occupies approximately 2.4 MB per observer, versus 200 MB flat. Runtime scenario:

0.5\times0.30\times0.80-0.015=\mathbf{0.105\text{ ms}}.

Defeaters/fallback. Event bursts, branches and camera-mode combinations can erase the advantage. Use reversible events, junction checkpoints and ordinary compressed sets when smaller. Never interpolate invisibility between samples.

Experiment. Record conservative sets, then compare event count, worst-frame decode and seeking against the current representation.

Cost: 1–2 days; 2–4 weeks after conservative sets exist.

7. Remove shader decisions proved constant over a road interval — K

Plain description. When a shader decision cannot change within the allowed road/mirror domain, prepare a version with that decision settled.

Guarded partial evaluation using numeric ranges and profiling already appears in a 2004 patent. Road-derived ranges are a useful specialization, not a new compiler principle. 

Conditional gain. With a hypothetical 2 ms shading cost, 10% removable decision work and 60% covered by valid variants:

2\times0.10\times0.60-0.02=\mathbf{0.10\text{ ms}}.

Defeaters/fallback. Existing material permutations may already remove everything useful. Weather, FOV or animation can break guards. More subtly, recompiling a constant branch can change floating-point contraction or derivative/helper-lane behavior. Branch constancy alone is not output equivalence. Retain the baseline shader whenever equivalence is unestablished.

Experiment. Inspect the ten most expensive materials; find one expensive, provably constant branch. Stop if no equivalent faster variant survives.

Cost: 3–5 days; 1–3 months for automation.

8. Share mirror geometry work only where its memory cost is lower — K

Plain description. Compute identical deformation or world-space inputs once for several views, then project and shade separately. Choose this per mesh rather than imposing one global strategy.

Multiview shared/per-view organization is established; osgEarth’s Chonk provides a particularly relevant geospatial example. 

Conditional gain. If 0.60 ms total across views, including the first copy, is shareable at average multiplicity two, and extra buffering/barriers cost 0.12 ms:

0.60(1-1/2)-0.12=\mathbf{0.18\text{ ms}}.

Counterexample: two million 32-byte vertices produce 64 MB of intermediates. One write plus three reads moves 256 MB/frame—0.64 ms at an assumed effective 400 GB/s.

Defeaters/fallback. Different LODs, wind inputs, billboarding, rounding or low overlap defeat reuse. Return those meshes to their existing path. On 8 GB cards, use a small transient cache or none.

Experiment. Count repeated instance/LOD/deformation tuples and trial the most expensive repeated mesh.

Cost: 2–4 days; 2–4 weeks.

9. Predict roadside numbers, then store corrections to the original bits — K

Plain description. Repeated spacing, orientation and model IDs make useful predictions. Store exact corrections so decoding recovers the original values.

A safe starting contract is:

r=\operatorname{bits}(x)\oplus p,\qquad
\operatorname{bits}(x)=r\oplus p

where p is produced by specified integer arithmetic or stored predictor bits. A CPU floating-point predictor and a GPU predictor must not silently disagree.

Lossless predictive geometry and fused compressed-data processing have direct prior art. 

Conditional gain. At 64 bytes per instance, 400,000 records occupy 25.6 MB. A genuine 2:1 representation—including predictors, exceptions, ordering data and retained hot expansions—saves 12.8 MB per table. Halving a memory-traffic component equal to 40% of the 0.5 ms increment saves 0.10 ms gross, before decoding.

Defeaters/fallback. Noisy floats, scattered reads and register pressure may lose. Select raw blocks or preexpand hot blocks.

Experiment. Compress exact columns from the densest sector, verify every bit, then test one consuming GPU kernel.

Cost: 1–3 days; 2–4 weeks.

10. Precompute legal draw ordering for recurring road views — K

Plain description. Determine which draws may safely stay grouped over a road interval, reducing repeated packet preparation and state changes.

Fixed-camera topological triangle ordering has direct 2016 prior art. Preserve transparent order, coplanar depth behavior and shader side effects; keep uncertain draws dynamically sorted. 

Conditional gain. If CPU packet/binding/submission work is 0.30 ms, grouping removes half and costs 0.02 ms:

0.30\times0.50-0.02=\mathbf{0.13\text{ ms CPU}}.

GPU-bound FPS may not change.

Defeaters/fallback. Rotating the camera, transparent intersections and junctions can invalidate a common order. Return to normal sorting. Existing indirect rendering may already leave little eligible cost.

Experiment. Freeze one provably commutative opaque packet subset and measure CPU submission cost and image equality.

Cost: 2–4 days; 2–5 weeks.

11. Let frequently driven roads choose their best exact data layout — K

Plain description. During idle time, test different arrangements of the same scene data and retain the fastest for the player’s hardware and camera rig.

Scion’s recent work demonstrates layout exploration and workload-dependent tradeoffs; it does not establish a culling gain for this engine. 

Conditional gain. If traversal is 30% of the 0.5 ms increment and a layout reduces it 20%, save 0.03 ms. Reducing a measured 50 MB structure by 25% saves 12.5 MB, but may worsen speed.

Defeaters/fallback. Different camera distributions and drivers can change the winner. Keep a portable baseline and few variants. Idle cores still compete for memory bandwidth.

Experiment. Compare two layouts on three road/mirror traces plus one held-out route. Preserve original object IDs, draw order and conservative bounds.

Cost: 2–4 days; 3–6 weeks.

12. Spend idle proof work where this player repeatedly loses time — K

Plain description. Refine expensive, frequently driven stretches first. Use previous drives to identify wasted work and counterexamples.

Expected-cost and viewpoint-probability weighting already appear in adaptive view-cell research. The player’s history supplies a particularly useful probability distribution. 

Conditional gain. At 120 fps over 100 hours, a recurring 0.1 ms saving avoids 4,320 GPU-seconds. At 20% route coverage, it avoids 864 GPU-seconds. This is aggregate compute, not playtime saved, and cannot directly be equated with CPU cooking time.

Defeaters/fallback. A new favourite route, poor opaque coverage or foreground contention can eliminate value. Cap stored refinements and pause expensive work while driving. Failed proofs retain the previous conservative set.

Experiment. Refine only the ten cells with the highest measured avoidable cost; evaluate on an unseen replay.

Cost: 2–3 days; 2–4 weeks once a checker exists.

13. Preserve expensive optimization after small updates — K; enabling infrastructure

Plain description. Changing one sign should not erase hours of unrelated analysis.

Record exact source, generator, shader and spatial dependencies. Newly inserted objects require region dependencies, since they cannot appear in old object-ID dependency lists. Incremental asset fingerprints are established engine practice. 

Conditional gain. If optional analysis takes six hours and an update invalidates 5%, proportional recooking takes 18 minutes, saving 5.7 hours before discovery overhead. For your current 32-second conversion, full rebuilding may remain preferable.

Defeaters/fallback. Global generator/shader changes can invalidate everything. If dependency completeness is uncertain, rebuild. Retire old generations only after CPU/GPU users finish.

Experiment. Add, remove and modify one asset and sector; compare incremental output against a full recook.

Cost: 2–4 days; 2–4 weeks.

14. Give resources a release contract covering every stock pass — K

Plain description. Compute the final possible use across windshield, mirrors, shadows and other real consumers before unloading a resource.

Union demand at the shared resource level. Then require completion of in-flight GPU and worker uses before reclaiming memory. Vulkan resource lifetime rules remain applicable even after an object becomes visually irrelevant. 

Conditional gain. If 15% of a measured 2 GB working set is unnecessarily retained and the contract removes half that excess, save 150 MB. If current residency is tight, save zero. This supplies #2; it is not an additional independent cache gain.

Defeaters/fallback. Sun changes, animated casters, altered mirrors and reversal can invalidate intervals. Broaden the live set or use ordinary residency. Reverse-direction preparation must precede reverse demand.

Experiment. Log every pass consumer and residency reason; change sun, mirrors and driving direction deliberately.

Cost: 2–4 days; 3–6 weeks, substantially shared with #2/#5.

15. Schedule the whole preparation chain backward from first possible visibility — K

Plain description. Reading bytes is only the start. Schedule decoding, recipe expansion, upload and pipeline preparation early enough to meet the earliest possible main-view or mirror observation.

Streaming task-graph scheduling is established outside games; the road supplies unusually useful deadlines. 

Conditional gain. An 840 ms preparation chain with a verified one-second lead can move off the first-needed frame. Total work may remain unchanged. Your existing zero-late route means success must demonstrate lower memory, longer reach or better tails.

Defeaters/fallback. Immediate junction visibility, I/O tails and shared bandwidth can remove slack. Stop speculative jobs and retain required near content. An unexpected free-camera jump still pays ordinary loading cost.

Experiment. Add stage timestamps to the existing streamer; replay one dense approach with and without early expansion/pipeline work. Kill if no critical tail moves.

Cost: 2–3 days; 2–4 weeks, sharing #2’s planning machinery.

Do not add these estimates

* #1/#5/#6/#11/#12, and sometimes #9, reduce overlapping distance-dependent work.
* #2/#14/#15 form one residency and preparation system.
* #3/#4 may eliminate the same startup construction.
* CPU, GPU, disk, RAM and VRAM improvements are separate measurements.

⸻

2. Full raw candidate list

The original wording, literal queries and individual closest-source links are in the audit. This compact list preserves every candidate and its final judgment.

Constraint codes: 1 road graph; 2 planned route; 3 static cook; 4 instancing/recipes; 5 repeated drives; 6 mirrors; 7 slow distant change; 8 idle capacity.

Each constraint alone

ID	Constraints	Candidate and verdict
1	1	Distance-indexed object eligibility — K: direct visibility-event prior art.
2	2	Solve route residency from future uses — K: variable-size future-aware caching is established.
3	3	Load immutable cooked scene capsules — S: relocatable binary snapshots.
4	4	Exact recipe dictionaries plus residuals — K: retain original bits.
5	5	Specialize execution for favourite drives — K: profile-guided specialization.
6	6	Share view-independent geometry inputs — S: evaluate bandwidth before caching.
7	7	Update distant eligibility at angular events — K: valid for certified discrete state, not unchanged color.
8	8	Spend idle work according to future payback — K: useful policy, established optimization mechanism.

Every pair

ID	Constraints	Candidate and verdict
9	12	Derive readiness deadlines for intended and alternative turns — K: preserve all-branch readiness.
10	13	Continuous road-cell visibility proofs plus uncertain remainder — K: strong application of from-region visibility.
11	14	Exact road-relative instance sequences — K: require deterministic prediction and bit restoration.
12	15	Learn junction choices like a branch predictor — S: navigation prefetch already predicts deviations.
13	16	Camera/mirror visibility bitplanes — K: budget mask storage and independent view semantics.
14	17	Conservative road-horizon events — K: driving-specific horizons are old.
15	18	Spare CPUs prepare future conservative candidates — K: GPU retains exact current tests.
16	23	Route dependency graph for all preparation stages — K: streaming task scheduling.
17	24	Globally pack shared asset lifetimes — K: merge with #2; avoid sector-level duplication.
18	25	Favourite-save and route-prefix startup capsules — K: require critical-path evidence.
19	26	First/last uses include backward mirrors — K: extend lifetimes across all observers.
20	27	Distance-ordered distant eligibility/LOD events — K: direct event-stream precedents.
21	28	Prepare command templates and pipelines ahead — S: route knowledge improves scheduling.
22	34	Hash recipes and reuse identical generated geometry — K: exact equality, not tolerance.
23	35	Dependency hashes for incremental recooking — S: necessary infrastructure.
24	36	Optimize hierarchy for the complete camera rig — K: measure combined traversal cost.
25	37	Certified terrain silhouette envelopes — K: use only as safe occluders, never visual substitutes.
26	38	Idle search over equivalent scene variants — S: admit only proven-equivalent transformations.
27	45	Cache expanded products shared by favourite routes — S: materialized-result caching.
28	46	Share exact deformed vertices among mirrors — S: retain independent projection and sampling.
29	47	Exact repeated vegetation-patch dictionaries — K, low priority: repetition and residual size unmeasured.
30	48	Choose recipes versus expanded GPU products — K: direct multi-representation caching precedents.
31	56	Specialize to personal mirror/camera settings — K: guard actual current settings.
32	57	Replay prior-drive distant color — R: different samples, lighting, wind and parallax.
33	58	Installation-specific idle profile optimization — S: useful workload specialization.
34	67	Share overlapping far mirror images — R for color: retain only exact input/resource sharing.
35	68	Sparse multiview lists with view masks — S: existing merged/union-view organization.
36	78	Refine far acceleration data before need — K: bounded-motion scheduling.

Every triple

ID	Constraints	Candidate and verdict
37	123	Guarded road visibility program — K: integration of PVS, certificates and events.
38	124	Route strips with model dictionaries and differences — K: test cross-route duplication.
39	125	Shared route prefixes and branch checkpoints — K: component of the junction reserve.
40	126	Joint distance event tape for camera and mirrors — K: multiview trajectory-event specialization.
41	127	Skip tests until proof expiry distance — K: kinetic certificates.
42	128	Schedule the full preparation chain backward — K: p95 is not a hard latency bound.
43	134	Road-specific packets over shared instances — K: preserve exact draw ordering.
44	135	Refine proofs using replay counterexamples — K: samples prioritize/refute; they cannot certify absence.
45	136	Prove complete rig and non-color dependencies — K: correctness closure for #5/#14.
46	137	Continuous hidden intervals behind opaque scenery — K: conservative from-region visibility.
47	138	Subdivide expensive uncertain road cells in idle time — K: adaptive view-cell optimization.
48	145	Discover repeated vegetation patches from routes — K, low priority: exact residuals may erase savings.
49	146	Transform shared instance union once — S: matching LOD and arithmetic required.
50	147	Dense plant membership and LOD event index — K: event bursts may lose.
51	148	Expand bent recipes before arrival — S: already implied by complete route preparation.
52	156	Learn usual rig, guard actual envelope — S: guarded specialization.
53	157	Fully keyed exact prior-route pixel cache — R: likely negligible hit rate; unmeasured.
54	158	Rank idle work by frequency × avoidable cost — K: expected-payback policy.
55	167	Forward/backward far-object intervals — K: certify every observer separately.
56	168	CPU-prepared multiview candidate deltas — K: conservative preparation with exact GPU fallback.
57	178	Longer-lived certificates for slowly changing far objects — K: kinetic lifetime benefit.
58	234	Route-specific mix of shared and expanded assemblies — K: selective materialization.
59	235	Exact first-view resource checkpoint for saves — K: restore immutable products, rebuild mutable state.
60	236	Static multiview submission templates — S: input changes can invalidate preprocessing reuse.
61	237	Remove route-inactive geometry only after all-pass proof — K: route absence does not permit global deletion.
62	238	Compile optimized pipelines by first-use deadlines — K: asynchronous compilation with a better schedule.
63	245	Evict by future use, size and rebuild cost — K: cost-aware caching.
64	246	Union observer lifetimes before residency planning — K: shared-resource accounting.
65	247	Road-event index for stock LOD thresholds — K: retain exact camera dependence; old LOD full text unavailable.
66	248	Deadline-aware compressed/decoded/GPU state selection — K: recent three-tier antecedent.
67	256	Persist rig visibility for repeated route prefixes — S: persistent PVS caching.
68	257	Dependency deltas with distance keyframes — K: road-distance execution also has direct prior art.
69	258	Build next startup capsule while parked — K: changes when known work occurs.
70	267	Union far-view resource footprints — S: residency sharing does not authorize shared pixels.
71	268	Prepare mirror work before its deadline — S: never lower mirror update frequency.
72	278	Use quiet road sections for expensive preparation — K: slack scheduling.
73	345	Preserve recipe equivalence across updates — S: dependency-keyed content reuse.
74	346	Separate immutable instance inputs from view-dependent work — S: invariant extraction.
75	347	Share exact primitives among distant repeated models — S: existing instancing; not a new finding.
76	348	Prelinked immutable packets with relative bindings — S: relocatable loading format.
77	356	Persist static visibility by content/envelope hashes — S: ordinary PVS validation.
78	357	Cache invariant material subexpressions — K: guarded partial evaluation; compiled equivalence still required.
79	358	Publish optimized generations transactionally — S: deferred reclamation and immutable generations.
80	367	Share identical light-space work across views — K, conditional: complete inputs must match.
81	368	Exact static shadow cache in spare VRAM — K, low priority: moving sun/animated casters invalidate it.
82	378	Predict rasterization and repair every changed sample — R: exact repair may cost the original work.
83	456	Cache common transformed-instance subsets — S: moving cameras do not repeat clip-space values.
84	457	Learn exact regional assembly grammars — K, low priority: residual and grammar costs unmeasured.
85	458	Split spare memory across preparation states — K: multi-tier cache allocation.
86	467	Share expansion only for identical stock LODs — S: preserve independent view selection.
87	468	Select mirror reuse per mesh using a cost model — K: strongest refinement of geometry sharing.
88	478	Compressed membership bitmaps plus hot expansions — S: exact set representations.
89	567	Prior-drive far-image cache for mirrors — R: stale complete rendering state.
90	568	Tune personal multiview execution plans in idle time — K: established autotuning with local traces.
91	578	Optimize hierarchy for frequent road-angle distribution — K: layout/view-distribution tuning.
92	678	Reproject far color/depth across mirrors with repair — R: coverage and shading equivalence unestablished.

⸻

3. Recent survey, ranked by value

Mechanisms, dates and numbers below are V unless marked NV. Applications are E. “No figure” means no suitable quantitative result was verified. Licenses apply to the inspected code, not automatically to dependencies or scene assets.

Rank	Work and date	What it does; published numbers	License, requirements and application
1	Vulkan host image copy — 23 Aug 2023	Host copies and native-layout image snapshots; no universal timing figure.	Khronos samples Apache-2.0. Optional feature/format support; native layout UUID and image properties must match. Test repeat-save texture restoration. 
2	Vulkan pipeline binaries — 27 Aug 2024	Explicit ownership, keys and granular binary caching; no universal timing figure.	Optional extension; implementation/configuration-specific. Prepare first-view and route pipelines. Khronos samples Apache-2.0. 
3	FastLanes file format — Sep 2025	Typed-column encodings with small-vector access. Benchmark aggregate decode: 16.32 ms, versus 712.55/731.45 ms Parquet Snappy/Zstd.	MIT. Test instance and recipe columns, not BC textures. C++ integration or Rust port. 
4	G-ALP — June 2025	Single-value fused GPU decode. RTX 4070 float columns: 568.5 GB/s filter, 463.5 GB/s decode, 1.41× compression.	Current integrated FastLanes core MIT; original artifact license NV. CUDA reference needs a Vulkan port. Selected resident columns and Boolean filtering are unlike visibility compaction. 
5	ALP — June 2024	Exact floating-point compression; CityTemp example 10.7 bits per original 64-bit value.	MIT. Test real transform/recipe columns and special values; retain raw blocks. 
6	FLACK/FURBYS — HPCA 2025	Variable sizes, miss costs, partial hits and delayed fills. 30.21%/14.34% average miss reduction for bound/practical policy versus LRU.	Artifact declares Apache-2.0, actual archive license NV: ideas only. Transfer partially prepared asset accounting. 
7	Compression-Aware GPU Buffer Management — 12 Sep 2026	Encoded SSD/RAM/GPU pages and fused operators. 3.76 GiB/s, 15% above GPU-only, at 40% CPU share.	Implementation/license NV: ideas only. RTX A2000/Xeon query workload with known-range integers. Transfer tier accounting and transition decisions. 
8	Scion — June 2026	Separates BVH algorithms from layout. A layout is Pareto-optimal in 35/42 contexts; compact examples use 16-byte versus 32-byte nodes.	Artifact license NV: ideas only. Ray-tracing results motivate route-trace layout experiments, not an FPS forecast. 
9	Graphics pipeline libraries — 29 Mar 2022	Four reusable pipeline components; Valve reports fewer than 40 input/output-interface objects in its application.	Khronos samples Apache-2.0; optional support. Finish optimized linking before route first use. 
10	EXT DGC — announcement 27 Sep 2024	Current NVIDIA 547k-draw test: cached commands 6.9 ms unsorted, 1.5 ms sorted. EXT scratch falls 436 MB→0.2 MB with sorting/binning.	Sample Apache-2.0. Optional; generated execution requires zero active view mask and stable preprocessing inputs. Investigate remaining state costs beyond indirect draws. 
11	S3-FIFO — Aug/SOSP 2023	Simple FIFO queues reduce hit-path manipulation; about 6× optimized-LRU throughput at 16 threads in its evaluation.	libCacheSim Apache-2.0. Candidate fallback for unknown future/mod content; may add little to an already-scalable system. 
12	SIEVE — Apr 2024	Lazy eviction; approximately 2× LRU throughput at 16 threads, up to 63.2% lower miss ratio than ARC.	libCacheSim Apache-2.0. Compare rebuild-cost-weighted misses; the best-case ratio is not an asset forecast. 
13	Disocclusion Buffer PVS — Dec 2025	Over 6× its comparison method; approximately 1.3–8.9 ms total in tested settings. Still reports nonzero wrong pixels.	Supplemental research software MIT, data separate. Use as an offline proposal generator, never an unquestioned omission authority. 
14	Trim Regions — July 2023	Reports 60 Hz on millions of triangles with RTX 4090 and 5–30 cm regions; evaluation includes false negatives.	Code/license NV: ideas only. Study region construction offline. At 35.76 m/s, 30 cm lasts only 8.4 ms—E arithmetic. 
15	Streaming Task Graph Scheduling — Aug 2023	Analyzes streaming task graphs and time/space partitioning. No verified numerical gain used here.	BSD-3-Clause implementation. Research dataflow assumptions; borrow buffer/stage accounting for preparation deadlines. 
16	BtrBlocks — June 2023	Cascaded typed encodings. On five large Public BI datasets: 2.2× faster S3 scans, 1.8× lower scan cost versus its Parquet comparison.	MIT. CPU baseline for instance/recipe columns; measure random access and decode, not cloud economics. 
17	Vulkan maintenance8 — Jan 2025 revision metadata	More precise queue-family transfer scopes and synchronized pipeline-cache merging; no verified timing figure.	Optional API feature. Audit upload/compute/graphics stalls. First public release date NV. 
18	Part-Aware Occlusion Proxy Generation — EG 2025	Shape decomposition and differentiable fitting. Comparison: 99.70% precision, 90.80% recall, about 124 faces.	Code/license NV: ideas only. Candidate occluders require independent safe-interior checks; 99.7% is insufficient for exact omission. 
19	End-to-End Compressed Meshlet Rendering — Jan 2024	One comparison: 981 MB/3.77 ms compact indexed versus 509 MB/8.18 ms laced wires. Smaller can be slower.	Code/license NV: ideas only; mesh shaders and quantized geometry. Only exact topology packing is an immediate parity-compatible lead. 
20	Sparse Cache Updates — SIGGRAPH Asia 2025	Shared surface caches and sparse updates; 6–65× lower inter-GPU transfer in an indexed primary-paper extract.	Full DOI retrieval and code license NV. Distributed GPUs differ from target PCs. Transfer exact record deltas, not unproved shaded-color reuse. 
21	NeuralPVS — SIGGRAPH Asia 2025	Approximately 100 Hz, with less than 1% missing geometry.	Training code MIT; renderer/dependencies NV. Reject as an authoritative runtime culler; optional untrusted offline proposer. 
22	Global-visibility patent WO2026151632A1 — July 2026	Estimates visible surfaces from camera-accessible space, including sampling; no relevant benchmark verified.	Patent disclosure, no reusable code verified. Strong novelty blocker; sampled absence is not a conservative proof. 
23	TomTom path-prefetch patent US20260104268A1 — Apr 2026	Predicts paths and alternative branches for map data; no relevant benchmark verified.	Patent disclosure, no reusable code verified. Blocks broad claims to invent junction prediction or alternative-route prefetch. 

Two useful undated current-source supplements:

* osgEarth Chonk multiview: per-view, union and merged organization for up to eight views; current code is MIT. Its OpenGL/NVGL backend and common reference-camera LOD policy require adaptation. Introduction date NV. 
* CullThrottle: motion-validity bounds, occluder witnesses and generation invalidation. Its stale-result budget fallback is unsuitable for strict omission guarantees. MPL-2.0 code is ideas only under your specified license list; introduction date NV. 

The current integrated G-ALP MIT source was checked at commit 916286313e0c0a43ee6f990a098b1727b36e1a76. That does not establish the original research artifact’s license or relicense CUDA, Thrust, nvcomp or other dependencies.

⸻

4. What we could not verify

1. Actual engine bottlenecks. No source code, captures or resource traces were supplied. Construction fractions, duplicate rates, instance stride, mirror overlap and excess residency remain unmeasured. Every gain above is conditional.
2. Global novelty. The two N verdicts mean the complete combinations were not located in the recorded searches. Unindexed publications, differently named systems and unpublished engines may contain them.
3. Stock equivalence. The clean-room baseline’s full equivalence to the original renderer was not inspected. Exact mirror transforms, stock shaders, LODs, wind, temporal history and pass dependencies remain implementation inputs.
4. A complete proof checker. The rendering contract is a proposed requirement. Geometric containment and replay tests alone do not establish exact raster coverage over continuous camera domains.
5. Real travel deadlines. The relationship between game speed, road coordinates and 1:20 scale was not measured. The 80 mph conversion must not be multiplied or divided by twenty without establishing the engine’s conventions. A p95 load time is not a deadline bound.
6. Optional Vulkan coverage. The target’s actual Windows drivers, enabled extensions, ash version and feature interactions were not checked. Every optional path needs a Vulkan 1.3 fallback.
7. Some publication dates. Chonk and CullThrottle introduction dates remain unknown. Maintenance8 revision dates are not first-publication dates. DGC’s announcement was 27 September 2024; its linked specification update was dated the previous day.
8. Some full texts. The old event-driven LOD paper was verified bibliographically, not read in full. The 2016 camera-path sorting paper was accessible through indexed primary extracts, while direct full opening failed. No uninspected performance figures from either were used.
9. Sparse-cache retrieval. The 6–65× transfer number was accessible in an indexed primary-paper extract; complete DOI-page retrieval failed. This limitation accompanies the survey entry.
10. Secondary-only scheduling numbers. A 1.3–2× StreamingSched speedup appeared in a secondary summary but was not verified in the full primary paper. It is excluded from the recommendations and estimates.
11. Unresolved implementation licenses. Scion, Trim Regions, the occlusion-proxy implementation, GPU buffer manager, compressed-meshlet implementation and sparse-cache implementation remain ideas only. FURBYS’s appendix declares Apache-2.0, but its actual artifact license file was not inspected.
12. Dependency and asset licensing. Verified root licenses do not automatically cover bundled datasets or dependencies. NeuralPVS’s training code and Unity renderer have different verification status. Older Unity, Unreal and CGAL sources are cited as antecedents, not approved here for copying.
13. Worst-case benefit. Useful proof coverage on plains, repeatable envelopes at complex interchanges, exact vegetation grammars and stable layout winners after driver changes are unestablished. Unprepared free-camera jumps may require blocking loads. No proposed engine gain rests solely on memory or an unattributed secondary claim.

What I would build first

Run three cheap experiments in parallel: the recipe-output census, a first-view startup capsule slice, and exact instance-column compression. Instrument the 0.5 ms distance increment by stage while those run.

Then prototype one repeated opaque assembly’s hiding proof, with the actual mirror rig and stock LOD/pass contract. That is the unusual research bet.

Before building the larger road planner, replay a future-aware residency oracle. If even that optimistic bound cannot materially improve the existing 2 GB result, defer the all-exit optimizer. If it can, require the real planner to demonstrate the saving while preserving identical pre-turn decisions, transition memory, every view’s readiness and GPU retirement.
