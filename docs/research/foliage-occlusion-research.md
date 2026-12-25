# Foliage as an occluder: research report

Date: 2026-12-05. Our own web research, written for the brief in
`prompt-foliage-occlusion.md`. Nothing in this report was run on our engine or on our data.
Every gain quoted here was measured by the cited authors on their own scenes, or is marked as
assumed.

Claim marks used throughout:

- **V**: read on the primary source today. The link follows the claim.
- **M**: from memory, not opened today.
- **I**: our own inference.

38 sources were opened today. Eight more could not be opened and are listed at the end.

## Short answers

| Question | Answer |
|---|---|
| 1. Prior work | From-region methods with a guarantee exist for opaque polygons, and two of them were run on forests of opaque leaf triangles. Nothing found gives a guarantee for alpha-tested, wind-moved plants. Work since 2015 on foliage visibility is sampled or learned and reports a miss rate. |
| 2. Region-wide guarantee for foliage | None found. The nearest are exact and conservative from-region visibility for opaque polygons (2000 to 2005). Their guarantee stops at the input: they assume each occluder polygon is fully opaque and does not move. |
| 3. Strongest safe design | Cut each plant down to the surface that is certain to pass the alpha test in every state, shrink it by the wind travel and the sampling step, then prove hiding from sample points on the boundary of the road tube. Trunks and far-detail billboards are likely to survive the shrinking. Leaf crowns near the road are not. |
| 4. Fallback with no guarantee | Use plants only to order work. Two-phase Hi-Z culling against the current frame's depth is the exception: it is a per-frame proof that already includes plants. |
| 5. Cheapest experiment | Extend `occluder_census` with a ceiling (plants as filled boxes, fused along the sight line) and a floor (trunks and certain-opaque cells only). Kill line: ceiling under 10% of what terrain leaves visible. |
| 6. Shipped engines | Every engine document read today either requires opaque occluders for baked visibility, or takes occlusion from the depth buffer of a single view. None claims a region-wide guarantee through foliage. |

## 1. Prior work

Only two rows below are from 2015 or later and deal with vegetation directly. The methods that
carry a guarantee are older, so they are included.

### Methods with a guarantee (opaque polygons only)

| Work | What is guaranteed | What is only likely, or assumed | Measured by the authors |
|---|---|---|---|
| Durand, Drettakis, Thollot, Puech 2000, extended projections | Conservative from a viewing cell, with occluder fusion. An occlusion sweep re-projects onto a series of planes so many small blockers add up. **V** [paper](https://people.csail.mit.edu/fredo/PUBLI/Sig2000/occluext.pdf) | Leaves are opaque triangles. The authors say their trees are "coarse and made of large triangles" and call the scene "half-way" to a high-quality forest. No alpha, no wind. **V** same | Forest of about 7,750 trees with 1,000 leaves each (7.8 M triangles): 95.5% of geometry culled, about 23 s per cell, 15 sweep planes, 158 cells in 59 minutes on 2000 hardware. **V** same |
| Schaufler, Dorsey, Decoret, Sillion 2000, volumetric visibility | Conservative from a view cell. Occluders are the opaque interior voxels of solid objects. **V** [paper](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/schaufler00.pdf) | Needs water-tight solids. "Objects with holes have no defined interior and therefore are not used as occluders." A leaf card has no interior. **V** same | Not extracted today |
| Wonka, Wimmer, Schmalstieg 2000, occluder shrinking | Shrink each occluder by a distance e. An object hidden by the shrunk occluder from a sample point stays hidden by the real occluder while the viewpoint moves no more than e. Cover the view cell boundary with samples and the result is conservative for the cell. **V** [paper](https://www.cg.tuwien.ac.at/research/vr/occfusion/wonka_EGWR2000.pdf) | Built for 2.5D city models. An occluder thinner than 2e disappears. **I** | Not extracted today |
| Nirenstein, Blake, Gain 2002, exact from-region visibility | Exact: no visible polygon missed, no hidden polygon kept. Works in a 5-D space derived from Plucker coordinates. **V** [paper](https://people.cs.uct.ac.za/~edwin/MyBib/2002-egwr.pdf) | Floating-point robustness. The paper names "combinatorial complexity and robustness issues" for earlier exact methods. **V** same | Forest of 1,450 trees with 1,000 triangles each: 99.12% culled, 10 min 30 s per cell, 2 days 22 hours for the full solution on 2002 hardware. The authors call it "an extreme case, since occlusion only occurs as the aggregate of a large number of triangles". **V** same |
| Haumont, Makinen, Nirenstein 2005, and the `visilib` library | Exact polygon-to-polygon occlusion queries. The library states that results are "computed in an exact way, without making any simplification". **V** [paper](https://pubs.cs.uct.ac.za/id/eprint/207/1/rw2005_electronic_version.pdf), [repo](https://github.com/dhaumont/visilib/blob/main/README.md) | The library is "partially unit tested". Exact arithmetic is an optional dependency. **V** repo | No forest numbers found. **V** (searched the text) |
| Hasselgren, Andersson, Akenine-Moller 2016, masked software occlusion culling | From one viewpoint, per frame. "Always conservative in that occluded objects may be classified as visible, but not the other way around." **V** [repo](https://github.com/GameTechDev/MaskedOcclusionCulling), [paper](https://diglib.eg.org/bitstream/handle/10.2312/hpg20161189/023-031.pdf) | True only if every occluder triangle handed to it is opaque. Nothing on alpha-tested input. **V** (searched both) | Culls 98% of the triangles a full-resolution depth buffer would cull. **V** paper |

### Methods without a guarantee

| Work | What it does with foliage | Guarantee | Measured error |
|---|---|---|---|
| Zhang, Manocha, Hudson, Hoff 1997, hierarchical occlusion maps | Stores opacity per pixel. At an opacity threshold below 1.0 it "ignores objects only visible through small holes in or among the occluders". **V** [paper](https://www.cs.princeton.edu/courses/archive/spr01/cs598b/papers/zhang97.pdf) | None below threshold 1.0. One viewpoint. | Not extracted today |
| Hall-Holt and Rusinkiewicz, visible zone maintenance (year not confirmed) | Gives each tree a "partial occlusion" value and adds values along a row of trees. The paper says three trees in a row may block every ray even when each has open areas, and that this "could be precomputed". **V** [paper](https://www.cs.princeton.edu/~smr/papers/viszone/viszone.pdf) | Conservative only when each object's occluder is a simplification "that lies completely inside the object". The partial values are an approximation. **V** same | Forest of 1,000,000 trees, 7.2 billion polygons; one frame drew 817,059 of them. No miss rate given. **V** same |
| Nirenstein and Blake 2004, aggressive sampling with graphics hardware | Samples visibility from a cell. Written for scenes where "conservative algorithms tend to overestimate visibility sets excessively", shown on a forest. **V** [paper](https://people.cs.uct.ac.za/~edwin/MyBib/2004-nirenstein.pdf) | None. It returns a subset of the visible set. | 5 M triangle forest: 8.68% of geometry kept; 0.337% of pixels wrong in the average frame; 6.293% wrong in the worst frame. **V** same |
| Nirenstein, Gain, Blake 2001, technical report | "At the expense of a small error in visibility classification, we remove all invisible polygons." **V** [report](https://people.cs.uct.ac.za/~edwin/MyBib/2001-aggressive.pdf) | None. | Numbers not extracted today |
| Bittner and others 2009, adaptive global visibility sampling | Ray sampling with a running estimate of the pixel error. **V** [paper](https://dcgi.fel.cvut.cz/home/bittner/publications/agvs/agvs.pdf) | None. | Not extracted today |
| Koch and Wimmer 2021, Guided Visibility Sampling++ | Ray sampling from a view cell. The paper and the repository both call it "aggressive". **V** [paper](https://www.cg.tuwien.ac.at/research/publications/2021/KOCH-2021-GVS/KOCH-2021-GVS-author%20version.pdf), [repo](https://github.com/einthomas/GVSPP) | None. Triangles "can be missed". | Reports average and maximum pixel error per scene. Figures not extracted today. |
| Popescu, Sacks, Zhang, Vazquez 2025, from-segment visibility | Finds every triangle seen at a pixel center while the camera slides along a segment. Includes a grass scene with 55 M triangles. **V** [paper](https://cs.purdue.edu/xrlab/assets/pdf/cr_ready_1D_Visibility_VR_2025.pdf) | Exact only at the pixel centers of one image size, along one segment. Region results come from running it on the region's perimeter and are called "a quality approximation". The paper states: "Given a 3D view region, there is no exact visibility computation algorithm with a practical implementation." **V** same | Pixel error 0.02% (town) and 0.10% (grass). Grass visibility took 5.6 s. **V** same |
| Wang and others 2025, NeuralPVS | A network predicts the visible set on a voxel grid. **V** [abstract](https://arxiv.org/abs/2509.24677) | None. | "Less than 1% missing geometry." **V** same |
| Lacewell, Burley, Boulos 2008, prefiltered occlusion | Stores a directional opacity per node of a bounding volume tree for "foliage or hair" and composites it along a ray. **V** [page](https://disneyanimation.com/publications/raytracing-prefiltered-occlusion-for-aggregate-geometry) | None. It is a filter for shadow rays. **I** | Not on the page |
| Silvennoinen and others 2014, occluder simplification | Voxelizes a triangle soup and builds a small occluder from planar slices. "Every 2D interior slice of a solid object is a conservatively correct occluder." **V** [paper](https://users.aalto.fi/~laines9/publications/silvennoinen2014cgf_paper.pdf) | The slice claim needs a solid interior. Its hard example is "a complex tree without leaves". Leaves are not treated. **V** same | Not extracted today |
| Umbra 3 (vendor article) | Voxelizes the scene into solid and empty voxels and builds cells and portals. **V** [article](https://www.gamedeveloper.com/programming/sponsored-feature-next-generation-occlusion-culling) | The vendor says "conservatively correct". The same article says "a hole in the mesh data smaller than the selected voxel size will not be captured". That closes small gaps, which is the opposite of safe for leaves. **V** same, conclusion **I** | None published there |
| Wyman and McGuire 2017, hashed alpha testing | Replaces the fixed alpha threshold with a stable random one. **V** [paper](https://research.nvidia.com/sites/default/files/pubs/2017-02_Hashed-Alpha-Testing/Wyman2017Hashed.pdf) | No coverage bound per pixel. It keeps the expected coverage. **I** | None as a bound |
| Lang, Vennik, Poldma, Nilson 2020, forest sight lines | Probability of a free sight line of length l through tree stems: P = exp(-(pi D^2/4 + D l) N), with stem diameter D and N stems per square meter, assuming randomly placed stems. **V** [paper](https://reference-global.com/article/10.2478/fsmu-2020-0019?tab=article) | A probability. Never zero. | Against field measurements in 100 stands: R squared 0.53 to 0.69, residual error 21 to 28 m. **V** same |

What the 2017 hashed-alpha paper says about fixed thresholds matters for our case. Mip levels
average alpha. With a common threshold near 0.5, "a decreasing percentage of texels pass the
alpha test in coarser mips", so plants thin out with distance. **V** same paper. At the stock
threshold of 0.05 the same averaging works the other way: a coarse texel that averages 20% leaf
still passes, so cards fill in with distance. **I**, not measured.

No work was found on "hashed-alpha coverage bounds", on hedge or forest proxies with a proof,
or on opacity accumulation with a stated error bound.

## 2. Is there a true region-wide guarantee for foliage?

No. Nothing found gives zero missing pixels over a camera region for alpha-tested plants that
move in wind and fade between detail levels.

The nearest methods are the exact one (Nirenstein 2002, Haumont 2005) and the conservative ones
(Durand 2000, Wonka 2000). Both families were shown on forests, and both culled most of the
forest: 99.12% and 95.5%. Their guarantee covers what they were given, and it fails for our
plants at four points:

1. **Opaque input.** Each occluder is a polygon that blocks every ray through it. A leaf card
   blocks only where its texture passes the alpha test. None of the papers reads a texture.
2. **Static input.** Wind moves every leaf each frame. A proof made for one pose says nothing
   about the next.
3. **One detail level.** The proof is for one mesh. The game swaps meshes with distance and
   dithers between them.
4. **Arithmetic.** The exact method needs exact arithmetic to count as a proof. The library
   offers it as an option, and its tests are partial.

One method does give zero missing pixels through foliage, but for one viewpoint and one frame:
occlusion culling against the depth buffer of the frame being drawn. See section 4. It saves
draw work. It cannot save loading, because the object must be in memory to be tested.

## 3. The strongest conservative design we can state

Rule kept throughout: only a proof may remove a draw.

### A fact that shrinks the problem

If no fragment of an object passes the depth test in a frame, removing its draw leaves the
color, depth and motion buffers bit-identical. SMAA and the temporal pass read only those
buffers, so their output is identical too. **I**. The widest stock SMAA preset searches 32 steps
per side, and its header says the reach in pixels is double the step count, so it does read far
neighbors. **V** [SMAA.hlsl](https://raw.githubusercontent.com/iryoku/smaa/master/SMAA.hlsl).
That reach does not matter when the buffers it reads are unchanged.

So anti-aliasing adds no margin of its own. The margin comes from a different place: the game
can render at any resolution, so a pixel center can lie on any ray. The proof must hold for
every ray from the camera region, not for the pixels of one test image.

Three things stay outside this argument and must be kept separately: the shadow pass (a hidden
object can cast a visible shadow), light from a hidden lamp, and any reflection view.

### The proof obligation in plain words

An object may be skipped for a road stretch when this has been shown offline:

> From every camera position in the stretch, in every wind state, at every detail level and
> fade state the stock rules can select from that position, every straight line from the camera
> to any point of the object's drawn bounds meets, before it reaches the object, a surface
> point that is certain to pass the alpha test and write depth.

"Camera position" covers the eye tube and the positions the mirror views are rendered from.
View direction does not appear in the statement, so a mirror that looks backward needs no
separate case. It only widens the set of positions. **I**

### Steps

| Step | What is built | Why it is safe | What would break it |
|---|---|---|---|
| 1. Certain-opaque texels | For each plant texture, the texels where alpha exceeds 0.05 plus a margin at every mip level, with all neighbors also above it. | Bilinear, trilinear and anisotropic filters are weighted averages with non-negative weights. An average of values above the threshold is above the threshold. **I** | A material factor that multiplies alpha (vertex alpha, a fade factor) and is not bounded from below. A texture mod. A texture-quality setting is covered by the all-mips rule. |
| 2. Certain-opaque polygons | Each card triangle clipped to its certain texels. Trunk and branch meshes with an opaque material go in whole. | Every point of these polygons writes depth when drawn. | A material kind read wrongly. The census already classifies materials by effect name. |
| 3. Wind | Each polygon shrunk inward by the largest distance its vertices can travel under the stock wind formula. | A ray blocked by the shrunk polygon is blocked by the real one wherever the wind has put it. **I** | No bound on wind travel. This needs the stock wind formula from a behavior spec. Leaves whose travel exceeds their half-width vanish from the set. |
| 4. Detail levels | A ray counts as blocked by a plant only if every detail level selectable from the stretch blocks it. | During a dithered swap each pixel shows one of the two levels. If both block the ray, the pixel is covered either way. **I** | A fade to nothing at the end of the plant draw range, or a dither where the two levels do not cover every pixel between them. In either case the plant is not an occluder while fading. Needs the stock fade rule. |
| 5. Fusion over the stretch | Sample points on the boundary of a convex piece of the camera tube, spaced so every boundary point is within e of a sample. All polygons shrunk by a further e. At each sample, an inner-conservative raster of the occluders and an outer-conservative raster of the object's bounds grown by e. | Wonka 2000: hidden behind an occluder shrunk by e stays hidden within e of the sample. **V**. A sight line from inside a convex cell leaves through the boundary, and the rest of the line is a sight line from that boundary point, so the boundary is enough when no occluder is inside the cell. **I** | An occluder inside the cell. A curved stretch treated as one convex piece. A raster that is not conservative. Rounding in the depth compare. |
| 6. Settings and content | Each proof stored with the content hashes of every plant model and texture it used and the settings it assumed. | A proof is void when any input changes. | A vegetation setting that removes plants. An outside camera that leaves the tube. A truck with a taller cab than the tube allows. |

### The three ideas the brief asked about

**Per-plant opaque cores found by rendering each plant from many directions.** As described
(render at all detail levels and wind extremes, keep texels opaque in every sample, erode for
the footprint) this is a measurement, not a proof. It breaks in three ways:

1. A gap between two cards can open at a direction between two samples. The repair is step 5's
   rule applied per plant: shrink every polygon by the plant's diameter times the angular step.
   For a 4 m crown and a 1 cm shrink that is a 2.5 mrad step, about 500,000 small renders per
   model and detail level. **I**, arithmetic only. That is affordable offline.
2. Wind extremes are not the worst case. Vertices do not reach their extremes together, and a
   gap can open in a middle pose that neither extreme shows. Step 3's shrink is needed.
3. Near the plant the rays are not parallel, so a core proven with parallel rays does not hold.
   The proof has to run in the scene, from the tube, as in step 5.

After the wind shrink, we expect leaf crowns close to the road to have no core left: a leaf a
few centimeters wide loses to a few centimeters of sway. **I**, not measured. Expected
survivors:

- trunks and thick limbs, which use opaque bark and move little;
- plant cards with large continuous opaque areas, such as hedges and dense conifers;
- far detail levels, where a whole tree is a few crossed cards with a painted silhouette.
  Crossed cards always show at least 0.7 of a card's width to any horizontal direction.

That last group suggests distant plants may be easier to prove than near ones. **I**

**Fusing cores along a tree line.** This is what step 5 does, and it is the part with
published support: the 2000 and 2002 papers show that many small opaque blockers add up to
near-total hiding in a forest. What breaks it for us is thin survivors. A trunk 0.4 m wide
allows e up to about 0.1 m after the wind shrink, which means about 100,000 boundary samples
for a 200 m stretch (about 1,900 square meters of tube boundary at 0.14 m spacing). **I**,
arithmetic only. A 1 cm leaf core would need about 10 million samples per stretch. Trunks fuse
only when the stand is deep: the forestry formula gives the chance of a free line through
stems as exp(-D l N), which reaches small values over tens of meters in a dense stand and never
in a sparse one. **V** for the formula (Lang 2020), **I** for the application.

**Whether the 0.05 threshold makes cores large.** At the texel level, yes. Nearly every texel
that holds any leaf passes, including the soft fringe, and coarse mips fill in. **I**. It does
not close the gaps that matter: texels with zero alpha between leaves at the finest mip, and
the air between cards. The threshold makes each card closer to its drawn outline. It does not
join cards.

### Honest size of what this could give

Unknown. No measurement exists. Our expectation for the desert gate route is small, because
most plants there are low shrubs and the camera is 2.2 to 3 m up. **I**. A forested or
hedge-lined route could differ. Section 5 is the test.

## 4. Fallback: plants order the work, a wrong guess costs time

| Use | How | Cost of a wrong guess | Source |
|---|---|---|---|
| Two-phase Hi-Z culling | Phase 1 draws what was visible last frame. Phase 2 tests everything else against a depth pyramid built from this frame's depth and draws what passes. Plants are in that depth as drawn, with wind, fades and the alpha test already applied. | None in pixels. An object wrongly held back in phase 1 is drawn in phase 2 the same frame. | Assassin's Creed Unity slides: "Precise WYSIWYG occlusion", "based on depth buffer data". **V** [slides](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf). The zero-pixel claim is **I**: it needs a farthest-depth pyramid, bounds that include wind travel, and a test at full coverage of the bound's footprint. |
| Phase assignment | An offline "probably hidden behind plants" flag sends an object straight to phase 2. | A late draw in the same frame. | **I** |
| Draw order | Draw probable blockers first and probably-hidden objects last, so early depth rejection discards their fragments. Opaque and alpha-tested draws give the same picture in any order. | Overdraw time. | **I** |
| Loading order | Among loads that all meet a deadline set by proof-only rules (terrain), load probably-visible objects first. | Time inside the slack. The deadline must not move, or a wrong guess costs a pixel. | **I** |
| Detail data order | Stream the fine detail levels and top mips of probably-hidden objects last. The stock rule still picks the level that is drawn. | A later upload, never a wrong level, as long as the deadline rule above holds. | **I** |
| Swap while hidden | Time uploads and level swaps for objects the phase 2 test reports hidden. | None if the test is the per-frame proof. | `ideas.md` idea 4 |

Reusing last frame's depth without a second phase is not on this list. Decima's own slides
describe that approach as "not perfect, but good enough". **V**
[slides](https://www.slideshare.net/guerrillagames/decima-engine-visibility-in-horizon-zero-dawn).
The 2016 Intel paper says such reprojection methods "may erroneously cull visible objects".
**V** [paper](https://diglib.eg.org/bitstream/handle/10.2312/hpg20161189/023-031.pdf)

The "probably hidden" estimate can be the forestry formula or a per-plant coverage fraction
multiplied along the sight line. Either is cheap and neither needs to be right.

## 5. The cheapest deciding experiment

Extend `crates/wts-lab-ideas/examples/occluder_census.rs`. It already has the camera spots,
the every-fourth-object sample, the terrain test, the six-point sight-line rule, material
kinds by effect name, and a 0.25 m side-view raster. It runs in 11 s. Three counts, cheapest
first:

| Count | What it measures | How | Direction of error |
|---|---|---|---|
| A. Height census | Whether plants stand between the eye and anything. | Share of plant placements whose drawn box top is above 3.5 m (the camera height in test C), by distance band from the route. | Exact for what it counts. |
| B. Ceiling | The most that vegetation could ever hide, by any method. | Every plant placement is a filled box. A sight line is blocked when it crosses any plant box. Boxes add up along a line and across the six lines. Hidden from a stretch as in H: terrain or plants at every camera spot. Unit: share of the (object, 200 m stretch) pairs that terrain leaves visible. | Upper bound. Boxes are far more solid than plants. |
| C. Floor estimate | What a proof might reach. | Per plant model and detail level, draw into the two side views only opaque-material triangles and card texels above 0.05 at every mip. Keep cells fully covered, erode one cell (0.25 m, standing in for wind and the sampling shrink). A sight line is blocked by a plant only when it crosses a kept cell in the view facing it. | An estimate, not a bound. Four camera spots stand in for a stretch. |

Also print, for B and C: the single-spot share (what two-phase Hi-Z would get at runtime
with no offline work), the triangle-weighted share, and the split by target kind. Plants are
89% of the visible pairs as targets and are cheap instanced draws, so the triangle-weighted
number is the one that prices the gain.

Kill lines, set before the run, in the ledger's terms:

1. **B under 10%** of the pairs terrain leaves visible: the premise is false on this route,
   plants do not stand between the road and what is drawn. Killed for the desert gate route.
   Rerun on one forested or hedge-lined route before killing it everywhere.
2. **B at 10% or more and C under 2%**: the proof route is "Small, parked". Keep only the
   section 4 uses, which need no proof. The gap between the stretch share and the single-spot
   share says how much two-phase Hi-Z already covers.
3. **C at 10% or more**: build the step 5 checker for one stretch and fuzz the camera tube. One
   false negative kills it, as the ledger row for road-interval visibility already says.

Assumed cost: about a day of tool work and a run of under a minute. **I**

This idea belongs to ledger group (a), what to skip drawing. It competes with per-stretch
visibility lists and two-phase Hi-Z on the same pairs and must be scored against them, not
added to them.

## 6. How shipped engines treat foliage

| Engine | What the source says | Mark |
|---|---|---|
| Unreal Engine (page titles read "5.9") | Dynamic occlusion uses the scene depth buffer, and occluders include "those using materials with opaque or masked blend modes". The Hi-Z path "is more conservative in the way that it culls objects, meaning fewer objects are culled". Queries are read back "one frame later". [docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/visibility-and-occlusion-culling-in-unreal-engine) | **V** |
| Unreal Engine, Nanite | "Foliage using WPO is less problematic because the foliage is filled with holes and cannot really occlude itself." [docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-virtualized-geometry-in-unreal-engine) | **V** |
| Unreal Engine, Nanite Foliage (experimental) | Alpha masking is discouraged: Nanite "doesn't work well with it since it introduces a lot of overdraw". Far foliage becomes voxel clusters, drawn "from front to back to gain some benefits of early Z testing". Wind through vertex offset gives "overly conservative bounds". Nothing on baked or region-wide occlusion. [docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-foliage) | **V** |
| Unity (baked occlusion, built on Umbra) | A static occluder must have a Terrain or Mesh Renderer, "be opaque" and not move. Transparent objects are named only as occludees. The page does not mention trees or cutout materials. [docs](https://docs.unity.com/en-us/engine/current/manual/cameras/occlusion-culling/getting-started) | **V**; "built on Umbra" is **M** |
| Godot 4 | "Occluder baking only takes meshes with opaque materials into account." Multi-mesh instances, the usual way to place plants, are not baked. Alpha-scissor materials are not mentioned. [docs](https://docs.godotengine.org/en/stable/tutorials/3d/occlusion_culling.html) | **V** |
| Decima (Horizon Zero Dawn) | Tests bounding boxes against the previous frame's depth, reprojected, with a conservative mip chain. "Not perfect, but good enough." Used for the player camera only. Occluders are whatever is in the depth buffer. [slides](https://www.slideshare.net/guerrillagames/decima-engine-visibility-in-horizon-zero-dawn) | **V** |
| id Tech 7 (Doom Eternal) | GPU culling uses a "depth mip chain generated from Umbra's SW buffer" and "removes about 70% of submitted triangles in a typical scene" (measured by the authors). Nothing on foliage. [slides](https://advances.realtimerendering.com/s2020/RenderingDoomEternal.pdf) | **V** |
| Anvil (Assassin's Creed Unity) | A depth pre-pass with the "300 best occluders", then two-phase occlusion culling from the frame's own depth. [slides](https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf) | **V** |
| REDengine 3 (The Witcher 3) | Uses Umbra 3. The deck lists "smarter LOD occluders" as a problem and has no slide text on foliage. [slides](https://www.slideshare.net/slideshow/solving-visibility-and-streaming-in-the-the-witcher-3-wild-hunt-with-umbra-3/46721002) | **V** for what the deck shows; foliage handling not found |
| Frostbite | Software-rasterized occluder meshes at low resolution, made "inner-conservative" to compensate. The 2016 Intel paper notes this "can lead to false negatives or erroneous culling". [paper](https://diglib.eg.org/bitstream/handle/10.2312/hpg20161189/023-031.pdf) | **V** on a secondary source; the DICE talk was not opened |
| X-Plane 12 | Trees are culled with compute "down to just the ones that are actually visible by the camera", with detail level chosen per tree on the GPU. No occlusion by trees is described. [blog](https://developer.x-plane.com/2021/08/next-generation-trees-and-opengl/) | **V** |
| Snowdrop, Far Cry (Dunia), Forza, Gran Turismo, BeamNG, Microsoft Flight Simulator | No primary source found on foliage in occlusion culling. | Not found |

Pattern across all of them: baked or precomputed visibility takes opaque geometry only, and
foliage enters occlusion only through a depth buffer for the current or previous view. **I**
from the rows above. No engine document claims that plants hide anything for a region.

## Code and licenses

| Code | License as read today | Usable |
|---|---|---|
| [MaskedOcclusionCulling](https://github.com/GameTechDev/MaskedOcclusionCulling) | Apache-2.0 (repository page names the license file). **V** | Yes |
| [visilib](https://github.com/dhaumont/visilib/blob/main/README.md) | GPL v3, stated in the README. License file not opened. **V** for the README | Yes with a GPLv3 engine, after checking the license file. C++; our tools are Rust, so it is a reference. |
| [GVSPP](https://github.com/einthomas/GVSPP) | MIT (repository page; `LICENSE.md` linked, text not read). **V** for the page | Yes, but it is a sampled method and cannot remove a draw here. |
| [SMAA](https://raw.githubusercontent.com/iryoku/smaa/master/SMAA.hlsl) | Permission notice in the file header, MIT style. **V** | Yes |

No public code was found for extended projections or for occluder shrinking.

## Patents found

No claims read was done for any of these. Status and dates are as shown by Google Patents,
which labels them as assumptions.

| Number | Title, holder | Why it is listed | Mark |
|---|---|---|---|
| [US 9,472,019](https://patents.google.com/patent/US9472019B2/en) | From-region visibility and delta-PVS streaming using conservative linearized umbral event surfaces. Jenkins; Primal Space Systems, now listed under Augmented Dynamics. Priority 2010-06-30, shown active to 2032-12-23. | Conservative from-region visibility with polygon occluders. Already in the ledger's legal flags. | **V** |
| [US 9,691,177](https://patents.google.com/patent/US9691177B2/en) | Automatic occluder simplification using planar sections. Silvennoinen, Saransaari, Makinen; Umbra, now listed under Amazon. Priority 2014-12-12, shown active to 2035-07-13. | Claim 1 covers voxelizing objects, slicing with planes and building an occluder from the selected slices. Avoid that recipe for plant cores. | **V** |
| [US 10,417,813](https://patents.google.com/patent/US10417813B2/en) | Generating temporally stable hashed values. Wyman, McGuire; NVIDIA. Priority 2016-12-05, shown active to 2037-11-10. | Hashed alpha testing. Not needed by this design; stock uses a fixed threshold. | **V** |
| US 10,504,253 | Conservative cell and portal graph generation. Umbra. | Seen in a search summary only. | Not opened |
| US 8,988,431 | Umbra, cell and portal graphs. | Seen in a search summary only. | Not opened |

No patent was found that claims foliage, alpha-tested geometry or accumulated opacity as an
occluder. Two patent searches were run; that is not a clearance.

## What I could not verify

- **Sources that would not open:** Decoret, Debunne and Sillion 2003 (erosion-based visibility,
  the 3D follow-up to occluder shrinking), Llobera 2007 (visibility through vegetation with
  Beer-Lambert), the 2021 Remote Sensing paper on forest visibility, the Epic article on Nanite
  in Fortnite, the DICE "Culling the Battlefield" page, Guerrilla's own page for the Decima
  deck, the Unigine culling page, and the 1990s opacity-map paper from Hong Kong. Nothing in
  this report rests on them.
- **Read in part:** the Cohen-Or survey, Haumont 2005, the 2009 and 2021 sampling papers and
  the 2001 technical report were searched for specific passages, not read end to end.
- **Nanite internals:** how its Hi-Z treats masked clusters. The 2021 course notes were not
  opened.
- **Stock behavior this design depends on:** the wind formula and its largest vertex travel;
  whether the detail-level dither is complementary; whether plants fade to nothing at the end
  of their range; which settings remove plants; which factors multiply alpha before the test;
  where the mirror views are rendered from. All of these need a behavior spec. None was looked
  up here.
- **The 0.05 threshold filling in cards at coarse mips** is our inference from how mips average
  alpha. It was not measured on any texture.
- **The convex-cell boundary argument and the weighted-average filter argument** are ours. The
  Wonka paper states the boundary rule for 2.5D city scenes; we did not find it stated for a 3D
  tube with free-form occluders.
- **All sample counts, render counts and the one-day cost** are our arithmetic, not
  measurements.
- **Every culling percentage in section 1** comes from the authors' own scenes on hardware from
  2000 to 2025, with opaque triangles. None transfers to our data without the section 5 run.
- **Patents:** status, expiry and holders are Google Patents' assumptions. No claims were read
  in full; two of the five were not opened.
- **Engines with nothing found:** Snowdrop, Dunia, Forza, Gran Turismo, BeamNG and Microsoft
  Flight Simulator. Absence of a source is not evidence that they ignore foliage.
- **Publication year** of the visible zone paper was not confirmed.
