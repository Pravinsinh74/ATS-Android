# Performance ideas that come from this game's own limits

Written 2026-12-05. Scope: parity and performance only (`AGENTS.md`). Nothing here is scheduled;
it is input for the owner and for whoever plans M1 and later.

A general open-world engine must assume the camera can be anywhere. This one does not have to:

- the player is on a road, so camera positions form a thin network of lines;
- the truck's speed has a hard upper bound;
- the route is usually planned before the drive starts;
- the world is static and all of it is known when we cook;
- the same player drives the same world for hundreds of hours, on a PC with idle cores.

The ideas below ask what each of those facts lets us compute ahead, skip, or move to idle time.

## Short version

- 40 candidates were written down before any was judged. 14 web searches covered 15 of them.
- Nine measurements were run on real data, the 46 sector packages the gate route loads: five test an assumption, and F, G, H and I were added later for the outside reports.
- Two ideas came out well supported: visibility lists per stretch of road, and loading by road
  ribbon in place of square sectors.
- Four ideas were killed by their measurement: baking scenery from one side only, trimming
  assets that no road comes close to, eviction that knows the route ahead, and (G) leaving out
  texture levels no road gets close enough to use: 0.29 % of texture bytes against a 10 % kill line.
- (H) Reusing one hiding proof at every copy of a building or bridge was killed too: solid models
  with 5 or more copies hide 0.77 % of the objects terrain leaves visible (8.40 % if every big
  box counted as a filled wall), against a 10 % kill line.
- (I) Plants as hiders: counted as filled boxes they would hide 73.31 % of the objects terrain
  leaves visible (ceiling), but the parts of a plant that are sure to be opaque hide an estimated
  0.88 % (0.42 % of triangles), under the 2 % line. Small, parked: plants are kept only as a
  guess for draw and load order.
- Nothing below is claimed to be new to the world. Where a search found nothing close, the text
  says "found nothing close" and names the search. That is weaker than "new".

## How the measurements were made

One tool, `crates/wts-lab-ideas/examples/corridor.rs`, reads the sector cache and the cook store
through the public APIs and prints every result. One run takes about 10 s.

```
cargo run --release -p wts-lab-ideas --example corridor -- --cache <scratch dir> --ro A:/dev/cache/wts-world-m1fly/usa
```

Inputs: `bench/route-ats-gate.json` (3,224 points, 49.3 km) and the 46 sectors that lie within
the streamer's 5,500 m load radius of it. All 46 were read from the cache.

```
packages 1690 MiB (largest 86 MiB), generated meshes decoded 7868 MiB; objects 2167525: 1907690 plants,
159473 model items, 19348 prefabs, 4220 curve items, 14601 road, 42238 terrain, 19955 sidewalk; 7165 models, 16341 materials
```

Limits that apply to every number below:

- The gate route is the densest part of the map (Los Angeles to Barstow). Open desert and forest
  will differ. Roads are closer together here than on most of the map.
- "Road" means generated road meshes plus the footprint of every prefab model (junctions,
  company yards). The prefab footprint is its bounding box, which overstates where a truck can
  go, so distances to a road are on the low side.
- 5,236 of the 16,341 material names were not found in the cook store, so texture sizes cover
  the other 11,105 materials only.
- 1,500 m is used as the reference view distance. The engine's five view-distance steps are not
  final, so each table gives several distances.

### A. Content near the route against content the load radius holds

The assumption here: a square-sector load radius holds much more than a drive can show.

```
     R m    objects       %  lod0 Mtri       %    pkg MiB       %   models  model MiB  textures    tex MiB
     250     150892     7.0       60.2     9.0       91.5     9.0     2535       96.5      3115     1870.5
     500     281011    13.0      104.2    15.6      141.2    13.9     3085      122.0      3501     2079.9
    1000     477142    22.0      162.8    24.4      219.7    21.6     3669      148.7      3932     2372.9
    1500     612061    28.2      204.9    30.7      287.1    28.2     4139      170.7      4269     2566.2
    2500     878471    40.5      292.2    43.8      443.9    43.6     5030      221.0      4934     3024.3
    4000    1251324    57.7      398.7    59.8      628.3    61.8     5774      269.2      5517     3419.4
     all    2167525   100.0      666.4   100.0     1017.4   100.0     7165      342.6      6418     4047.7
sectors loaded: 46; of those, wholly farther than 1500 m from the route: 26
```

R is the distance from the object to the route on the ground. "pkg MiB" counts each object's
instance record, draw records and generated mesh as stored; that covers 60 % of the packages'
1,690 MiB (the rest is shared model pieces and names).

Supported. Within 1,500 m of the route lie 28 % of the objects, 31 % of the triangles and
28 % of the package bytes the load radius brings in. 26 of the 46 loaded sectors have nothing
within 1,500 m of the route. Textures gain less: 63 % of the stored texture bytes are used
within 1,500 m, because the same textures repeat everywhere.

### B. How close a road ever comes to an object, a model, a texture

Tested here: much scenery is never seen up close, so its top detail level and largest
texture sizes could be left out of the cooked data.

```
 farther m    objects %   lod0 tri %     models  model MiB %   textures    tex MiB %
        25         75.7         47.3        135          3.5         92          2.2
        50         66.6         38.8         63          1.9         31          0.6
       100         50.9         27.1         23          0.3         19          0.5
       200         28.3         13.4         11          0.1         17          0.5
       400          8.2          3.2          4          0.0          4          0.1
       800          0.4          0.3          0          0.0          0          0.0
of 831949 objects, 3781 models (153 MiB stored) and 4934 textures (3024 MiB stored)
ground within 2500 m of the route that is within D of a road: 100 m 41.9 %, 200 m 56.1 %, 400 m 72.7 %, 800 m 88.3 %, 1600 m 98.0 %
```

Each row reads: this share is farther than the given distance from every road. Models and
textures are judged by their closest use inside the measured region only.

Killed as a disk and memory saver. Half of the placed objects are never within 100 m
of a road, but only 0.3 % of model bytes and 0.5 % of texture bytes belong to assets that are
never used within 100 m. The same tree and the same texture stand next to the road somewhere
else. What survives is small: each placed object could carry a "never needs more than this
detail level" mark, which saves a per-frame decision but no storage.

The last line also corrects the picture of a "thin" network for this region: 88 % of the ground
near the route is within 800 m of some road.

### C. What terrain hides from the road

What was tested: from a given stretch of road, a large share of the objects in range cannot
be seen, and that can be worked out when cooking.

How: a height grid (8 m cells) built from the terrain meshes only. Camera spots every 50 m
along the route, 3.5 m above it. For every fourth plant, model item and curve item within
1,500 m of the route, a sight line from each camera spot within 1,500 m to the top of the
object. Buildings, trees and bridges do not block anything in this test, so the hidden shares
are lower bounds, apart from the grid error discussed below.

```
terrain must be 1 m above the sight line
from route m    objects     never seen %  tris never seen %
       0-250      34787             15.8                4.0
     250-500      31033             29.2               10.6
    500-1000      47510             44.5               18.3
   1000-1500      31474             60.6               35.6
         all     144804             37.8               16.0
objects in range that terrain hides: from one camera spot 64.7 % (mean over all pairs); from a whole 200 m stretch of road: mean 51.1 %, median 57.2 %, 90th percentile 84.7 % (247 stretches)
```

The grid keeps the highest point per cell, which can overstate a ridge on a steep slope. A
second run required terrain to stand 4 m above the sight line:

```
         all     144804             29.2               12.1
objects in range that terrain hides: from one camera spot 53.7 % (mean over all pairs); from a whole 200 m stretch of road: mean 41.0 %, median 43.4 %, 90th percentile 76.7 % (247 stretches)
```

Supported. Terrain alone hides 41 to 51 % of the objects in range from a whole 200 m
stretch of road. 29 to 38 % of the objects within 1,500 m of the route (12 to 16 % of their
triangles) are never visible from anywhere on it. The hidden objects are mostly small ones
(plants), which is why the triangle share is lower. This was measured for the gate route's own
camera spots, not for every road.

### D. From how many compass directions an object can be seen

Under test: far scenery is only ever seen from one side, so its far stand-in could be
baked for a few directions and its back side dropped.

For every 64th object within 1,500 m of the route, the tool collects the compass directions (5 degree
bins) of all road cells 300 to 2,000 m away. No occlusion, so the arcs are upper bounds.

```
                     all:    9096 objects, seen-from arc mean 299 deg, median 310, 90th percentile 360; arc of 90 deg or less 0.0 %, 180 or less 3.4 %, 270 or less 29.7 %
              over 300 m:    1353 objects, seen-from arc mean 271 deg, median 265, 90th percentile 355; arc of 90 deg or less 0.0 %, 180 or less 6.2 %, 270 or less 52.7 %
```

Killed for this region. Only 3.4 % of the objects are seen from half a circle or less.
Roads here surround nearly everything. The test has no occlusion, so real arcs are smaller, and
open country was not measured; the idea could be retested there, but it is not worth building on.

### E. Eviction that knows the route ahead

Last assumption: with the route known, the engine could keep exactly the sectors it will need
again and reload less (the textbook best policy, Belady 1966).

The tool replays the route. A sector's size is its package plus its decoded generated meshes.
Three eviction rules at budgets from 1 to 2 times the worst-case need.

```
needed at once at the worst spot: 4017 MiB. Unload radius 7500 m, no budget: 48 loads, 10253 MiB read, peak held 4388 MiB (46 sectors, 9558 MiB if each loads once)
        budget     evict least recent         evict farthest    evict needed latest
    4017 MiB x1        48 loads, 9956 MiB     47 loads, 9757 MiB     47 loads, 9757 MiB
    4419 MiB x1.1      46 loads, 9558 MiB     46 loads, 9558 MiB     46 loads, 9558 MiB
```

Killed. A road trip almost never comes back to a sector it has left, so the simple
rules reload one or two sectors out of 46 at the tightest budget and none above it. Knowing the
future saves one load.

A side finding matters more than the test: the generated meshes are 1,690 MiB in the packages
and 7,868 MiB once decoded, and the worst spot needs 4,017 MiB at once. See "Found on the way".

### G. Texture levels no road ever gets close enough to use

Tested here: the "mip ceiling" from the Gemini report
(`docs/research/gemini-1d-road-research.md`, idea 3). Scenery that no drivable road comes close
to can never be sampled at its sharpest texture levels, so a sector could ship without them.
The report expects a 15 to 30 % cut and sets its own kill line: under 10 % of texture bytes,
drop the idea.

A second tool, `crates/wts-lab-ideas/examples/mipceil.rs`, takes the same arguments and
inputs as `corridor` and runs in about 20 s. It uses the formula from the report's addendum
unchanged: `theta_px = (pi/3)/2160` rad (3840x2160, 60 degree vertical view), and
`ceiling = max(0, floor(log2(rho * d_min * theta_px)) - 1)`, which keeps one full level of margin.

- `d_min`: ground distance from the bounding sphere of each drawn submesh to the nearest
  drivable cell on a 5 m grid, less 7.1 m for the grid. Drivable cells are every road mesh
  triangle, the whole footprint of every prefab, the route, and every sector outside the 46
  (its roads were not read, so all of it counts as road).
- `rho`: texels per meter along the least stretched direction of the texture on each
  triangle, from the first UV set and the cooked texture's size. A submesh takes its lowest
  triangle; a scaled placement divides by its largest scale.
- A texture's ceiling in a sector is the lowest ceiling of any draw in that sector that uses it.
- Bytes are the cooked GPU bytes of every level, read from the texture headers.

```
46 sectors read; 7165 models, 16341 materials, 3010786 draws
textures named by the materials: 6418 (5701 MiB, all levels; level 0 is 75.0 %); materials not in the store: 5236

draws by distance from the nearest drivable cell
kind              draws    0-25 m     25-50    50-100   100-200   200-400   400-800      800+
model            681876     83.6%      8.4%      5.1%      2.3%      0.5%      0.1%      0.0%
plant model     2040733     18.1%      8.9%     14.9%     22.2%     21.9%     12.3%      1.7%
curve item        50462     92.2%      3.0%      2.3%      1.6%      0.6%      0.2%      0.0%
ground           237713     84.3%      4.7%      4.2%      3.4%      2.2%      1.1%      0.2%

texture bytes by the distance of the texture's closest placement
                0-25 m     25-50    50-100   100-200   200-400   400-800      800+
per sector       94.3%      2.1%      1.5%      1.3%      0.5%      0.2%      0.1%
one copy         95.6%      1.2%      1.4%      1.3%      0.4%      0.1%      0.0%

variant                                                per-sector MiB  saved MiB        %   one-copy MiB  saved MiB        %
report formula: 4K, 1 level margin, smallest stretch            50655        146     0.29           5701          4     0.07
no margin                                                       50655        352     0.69           5701         10     0.17
2 levels margin                                                 50655         59     0.12           5701          0     0.00
corner pixel angle, 1 level margin                              50655         53     0.10           5701          0     0.00
5 % stretch in place of smallest, 1 level margin                50655        235     0.46           5701          8     0.14
1080p, 1 level margin                                           50655        352     0.69           5701         10     0.17

sector share saved: min 0.00 %, median 0.25 %, max 1.93 %
levels lost, per (sector, texture) pair:  0: 47687 (50480 MiB)  1: 168 (101 MiB)  2: 78 (62 MiB)  3+: 49 (13 MiB)
levels lost, per texture (one shared copy): 0: 6403 (5696 MiB)  1: 10 (5 MiB)  2: 5 (0 MiB)  3+: 0 (0 MiB)
ground meshes (road, terrain, sidewalk) hold 25.5 % of per-sector bytes at level 0; saved share of the rest: 0.39 %
```

"Per-sector" gives every sector its own copy of each texture it uses, cut to that sector's
ceiling; this is the report's proposal. "One copy" keeps one shared copy cut to the lowest
ceiling of any of the 46 sectors. The full output also lists all 46 sectors: the best one
saves 1.93 %, 13.1 MiB is the most any sector saves, and 6 sectors save nothing (2 of them draw
no textures).

Top ten textures by bytes saved, summed over the sectors that use them. None of them loses a
level in the one-copy case.

| saved MiB | size | sectors using it | levels lost | texture |
|---|---|---|---|---|
| 9.0 | 2048x2048 | 19 | 0 to 2 | `tx_ad_muster` (billboard ads) |
| 5.2 | 1024x2048 | 7 | 0 to 4 | `grass_new_mexico` |
| 5.0 | 2048x2048 | 3 | 0 to 2 | `road_template/1_it` |
| 5.0 | 1024x4096 | 17 | 0 to 2 | `softdecal/softdecal_set_01_difspec` |
| 4.0 | 1024x4096 | 25 | 0 to 1 | `decal/softdecal_set_01_difspec` |
| 2.5 | 1024x4096 | 22 | 0 to 2 | `softdecal_set_01_opa` |
| 2.5 | 1024x2048 | 3 | 0 to 2 | `dirtroad2_nrm` |
| 2.5 | 1024x2048 | 3 | 0 to 2 | `dirtroad2` |
| 2.5 | 1024x2048 | 19 | 0 to 2 | `decalset_wood_vertical_01_difspec` |
| 2.5 | 2048x2048 | 12 | 0 to 2 | `softdecal_metal_01_for_metal_13_opa` |

Killed. The report formula strips 0.29 % of the texture bytes with a copy per sector and
0.07 % with one shared copy, against a kill line of 10 %. No variant reaches 2 %.

The cause is the same as in B, and it does not depend on texel density. A ceiling is set by
the closest placement, and 94 % of the per-sector texture bytes belong to a texture that has
a placement within 25 m of a drivable cell in that same sector. Plants show it best: 82 % of
plant draws are farther than 25 m from any road, yet plant textures save 0.2 %, because the
same species also grows on the shoulder.

Which way the number is off:

- 0.29 % is a lower bound on what the idea could strip. Every measuring choice keeps
  levels: the lowest-density triangle sets a whole submesh, the bounding sphere and the grid
  allowance shorten every distance, a prefab's whole footprint counts as road, height
  differences are ignored, and textures a ground mesh uses are never cut.
- A second run with prefab footprints not counted as road (`--no-prefab`), which is too
  generous because prefabs hold lanes and yards, gives 0.83 % (1.80 % with no margin, best
  sector 5.83 %).
- A cap that needs no density at all: if every texture whose closest placement is beyond
  25 m were removed outright, the cut would be 5.7 % (8.9 % without prefab footprints). Both
  are under the kill line.

Not included, and the effect:

- Road, terrain and sidewalk meshes: their textures are held at level 0 in every sector that
  draws them (25.5 % of the per-sector bytes). Roads and shoulders are driven on. Far
  terrain could lose levels, so this lowers the result. Leaving these textures out of the
  count altogether gives 0.39 %.
- Curve models are included: their bent meshes were decoded and measured like models.
- 5,236 of the 16,341 material names are not in the cook store. Their textures are in neither
  the saved bytes nor the total, so the direction is unknown.
- Only the first UV set is read. Detail, overlay and lightmap slots are treated as if they
  used it. A shader that tiles a texture raises its density, which would allow more cutting
  (the result is low for those); one that maps by a second UV set or by world position is not
  measured.
- 6.2 % of submeshes have a triangle with collapsed or missing UVs and can never lose a level under the
  smallest-stretch rule. The 5 % stretch row shows what a looser rule buys: 0.46 %.
- The report's pixel angle is the average over the screen height. A pixel in the screen
  corner covers less than half of it, so strict safety needs the "corner pixel angle" row
  (0.10 %). Zoom, photo mode and resolution scaling above 4K were not modeled.
- Only the 46 gate-route sectors near Barstow were read, not the whole map. Open desert with
  one road could do better; B's ground figures (88 % of the ground within 800 m of a road)
  say this region is not thin.

What survives is the same small thing as in B: a per-placement "never needs a sharper level
than this" mark could cap texture streaming requests, but it removes almost nothing from the
data.

### H. What repeated buildings, walls and bridges hide from the road

Under test: design 1 of the second Codex report
(`docs/research/codex-road-engine-research-round2.md`): prove once what a bridge or building
hides, then reuse that proof at every copy of the same model. That only pays if copies of big
solid models hide a real share of what terrain leaves visible. Kill line, set before the run:
models with 5 or more copies hide under 10 % of the objects terrain leaves visible.

A third tool, `crates/wts-lab-ideas/examples/occluder_census.rs`, takes the same arguments
and inputs as `corridor` and runs in 11 s (one run). It repeats C exactly (same camera spots
every 50 m, same every-fourth-object sample, same terrain test) and prints C's own numbers as
a check; they match. Then it adds boxes:

- Occluder: one box per placement of a model or prefab, around the submeshes drawn with an
  opaque material only. The box must be at least 4 m tall and 8 m wide. Material kind comes from
  the effect name, by the engine's own rule (alpha-tested, blended, shadow-only and water
  materials are not opaque).
- Solid check: the opaque triangles are drawn into the two side views of the box (0.25 m
  cells). A box is "solid" when they cover 90 % or more of both views, "half solid" at 50 %.
  This removes boxes that are mostly air: traffic-light gantries, bridge spans, yards.
- Shrink: the box keeps 70 % of its width and depth and loses the top 15 % of its height.
- Hidden from a camera spot: the sight lines to six points (top and bottom of the object, at
  its center and one bounding radius to each side) all pass through the same single box, with
  the camera and the object both outside it. Boxes never add up.
- Hidden from a 200 m stretch: at each of its camera spots the object is behind terrain or
  behind a box, and terrain alone does not hide it from the stretch.
- Unit: (object, 200 m stretch) pairs with the object within 1,500 m. Terrain hides 60.9 % of
  the 2,216,659 pairs; the other 866,110 are the 100 % below.

```
materials: 6901 opaque, 2008 alpha-tested, 1991 blended, 205 not drawn (shadow, light, water), 5236 not in the cook store
placements whose whole drawn box is big enough: 28775; with a big enough opaque box: 22849 (79.4 %); their draws with an unknown material: 0.0 %
silhouette not checked: 22849 placements of 1683 models; 778 models have 5+ copies (21233 placements, 92.9 %); 253 have 20+ (16076 placements, 70.4 %)
half solid (50 %): 17611 placements of 1200 models; 611 models have 5+ copies (16547 placements, 94.0 %); 199 have 20+ (12458 placements, 70.7 %)
solid (90 %): 5156 placements of 250 models; 145 models have 5+ copies (4959 placements, 96.2 %); 49 have 20+ (4010 placements, 77.8 %)

The 20 most repeated, solid silhouette
  #  copies   wide m   deep m   tall m solid %  model
  1     556     10.1      0.5      5.1     100  /model/barrier/concrete/wall_concrete_brown1.pmd
  2     469     10.1      0.5      5.1     100  /model/barrier/brick/wall_brick1.pmd
  3     327     17.8      9.0     10.3      95  /model/railing/bridge/us_bridge_abutment_03.pmd
  4     249     15.0      0.4     17.6     100  /model/railing/wall/waterfront_narrow.pmd
  5     170     19.8     12.8     14.4      97  /model/railing/bridge/us_bridge_abutment_02.pmd
  6     154     10.1      0.5      5.1     100  /model/barrier/concrete/wall_concrete_white1.pmd
  7     145     26.0     11.3     19.5     100  /model/building/flat/co_apartment2.pmd
  8     125     36.5      7.3     10.3      94  /asset/props/logistics/containers/iso_container_stack_04.pmd
  9     107     15.7     10.2      6.1      87  /model/building/house/ca_mediterranean_house1.pmd
 10     105     10.1      0.5      5.1     100  /model/barrier/stone/wall_stone1.pmd
 11      80     20.3      3.4      4.7      82  /prefab/depots/scrapyard/or_flat_cars_01.pmd
 12      72     18.4      9.8      6.0      96  /model/building/garage/ok_garage_double.pmd
 13      69     30.1     12.8     13.0      96  /model/building/flat/ca_apartments3.pmd
 14      69     18.8     18.8     14.9     100  /prefab/depots/glass_plant/tx_glass_plant_silo_2.pmd
 15      68     36.4     12.2     13.0      89  /asset/props/logistics/containers/iso_container_stack_06.pmd
 16      68     15.0      0.9      7.4     100  /model/barrier/metal/or_shipyard_pier.pmd
 17      63     44.7     40.8      8.5      88  /asset/rock/granite/rock_granite_02_medium_01.pmd
 18      59     12.0     12.0     10.2     100  /prefab/depots/glass_plant/tx_glass_plant_silo_1.pmd
 19      57     15.5     13.5      5.2      86  /model/building/house/or_house4.pmd
 20      53     37.9     37.9     11.4     100  /prefab/depots/glass_plant/tx_glass_plant_silo_3.pmd
```

Copies count the placements that pass the solid rule. Size and "solid %" are the mean over
all big placements of the model, which is why a few rows read under 90 %: the same model is
solid with one set of materials and not with another. Without the solid rule the list is led by
the same walls plus houses (510 and 348 copies, 78 to 83 % solid), traffic-light gantries (383
and 314 copies, 11 % solid) and ground rocks; the tool prints that list too.

```
share of the pairs terrain leaves visible that a box hides from the whole stretch
boxes allowed                             all % models % plants % curves %   tris % box only % median %   90th % 1 spot %     boxes
any big box, silhouette not checked       10.84    29.19     8.81     0.95     7.50       9.32     8.26    25.39    20.88     22849
solid (90 %): any model                    1.01     4.02     0.67     0.00     0.61       0.74     0.17     3.15     2.48      5156
solid (90 %): models with 5+ copies        0.77     3.11     0.51     0.00     0.49       0.57     0.13     2.61     1.93      4959
solid (90 %): models with 20+ copies       0.23     0.92     0.15     0.00     0.15       0.12     0.04     0.78     0.63      4010
solid (90 %): the 20 most repeated         0.09     0.49     0.05     0.00     0.07       0.05     0.00     0.25     0.28      3065
silhouette not checked: 5+ copies          8.40    22.56     6.83     0.68     5.49       6.97     6.20    18.33    17.90     21233
half solid (50 %): any model               8.11    23.99     6.35     0.63     5.94       7.13     5.13    19.35    14.58     17611
half solid (50 %): 5+ copies               6.30    18.74     4.92     0.49     4.39       5.43     3.82    13.82    12.25     16547

by distance of the object from the route (all kinds)
from route m      visible  any big box %     solid, any %      solid, 5+ %
       0-250       343103           9.50             0.95             0.56
     250-500       245973           8.57             0.84             0.67
    500-1000       224092          13.67             1.22             1.10
   1000-1500        52942          18.13             1.25             1.15

solid, any model: 8751 hidden pairs credited to 98 models; 10 models cover 50 %, 29 cover 80 %
solid, models with 5+ copies: 6668 hidden pairs credited to 82 models; 11 models cover 50 %, 27 cover 80 %
```

"all %" lets terrain help at some camera spots of the stretch; "box only %" needs a box at
every spot. "tris %" weights each pair by the object's triangles. "1 spot %" is single camera
spots, not whole stretches.

Killed. Solid models with 5 or more copies hide 0.77 % of what terrain leaves visible
(0.49 % of the triangles) against a 10 % line. With 20 or more copies it is 0.23 %, and the 20
most repeated models hide 0.09 %. Repetition is not the weak part: the 5-copy models do 76 % of
all the hiding by solid boxes (0.77 of 1.01 %). There is just very little such hiding. The
most repeated solid models are 10 m wall segments and bridge abutments, which sit beside the
road and cover little; the models that hide the most are warehouses with 8 to 33 copies each.
One oil tank model with 2 copies does 17 % of the solid hiding alone. 27 models account for
80 % of the repeated-model share, 29 for all models.

Which way each number is off:

- 0.77 % is closer to a lower bound for single solid models. The shrunk box, the six-point
  rule, the one-box rule and the 90 % solid rule all remove real hiding. Four camera spots
  stand in for a 200 m stretch, which adds a little (an object can show between spots).
- 8.40 % (5+ copies, silhouette not checked) is the upper bound for one model hiding things
  by itself: every big box counts as a filled wall, including gantries and bridge spans.
  It is still under the line. The half-solid row, 6.30 %, lies between.
- 10.84 % is that same upper bound for any big model, repeated or not.
- Not an upper bound for scenery as a whole: boxes never add up, so a row of houses or a
  run of wall segments hides nothing through its joins, and trees hide nothing. That
  combined hiding is real, but it belongs to one place and cannot be reused at another copy,
  so it is outside this idea.
- The denominator follows C: terrain test to the top of the object only, 8 m height grid,
  terrain 1 m above the sight line.

Left out, and what could not be told:

- Plants (1,907,690 placements, by model path) never hide anything here. They are 89 % of the
  visible pairs as targets.
- Curve items (4,220 meshes bent along a curve) are not
  boxes. Road and terrain meshes act only through the terrain grid.
- Models that are solid only in part (a house under a see-through porch) fail the 90 % rule
  as a whole; no inner box was fitted.
- Windows drawn with an opaque effect count as solid wall, which is how they render.
- 5,236 of the 16,341 material names are not in the cook store. None is drawn by a big
  placement (0.0 % of their draws), so this does not touch the result.
- Whether a box stands on the ground was not checked beyond the bottom sight lines: an
  object counts as hidden only if the lines to its bottom also pass through the box.
- Only the 46 gate-route sectors and the route's own camera spots. A dense city street
  could do better; it was not measured.

What survives: nothing for reuse. Terrain (C) remains the hider worth baking.

### I. What vegetation could hide from the road

Under test: the experiment in section 5 of `docs/research/foliage-occlusion-research.md`. H left
plants out as hiders. This run asks how much they could hide, with a ceiling (B) and a floor
estimate (C). Decision lines, set before the run:

- B under 10 %: parked for this desert route.
- B at 10 % or more and C under 2 %: small, parked, ordering uses only.
- C at 10 % or more: a checker for one stretch is worth building.

A fourth tool, `crates/wts-lab-ideas/examples/foliage_census.rs`, takes the same arguments as
`occluder_census` and runs in 23 to 33 s (two runs; the sight-line pass takes 13 to 22 s on 24
threads). Cameras, the every-fourth-object sample, the terrain test, the six sight lines per
object and the unit are H's. The denominator is the same 866,110 (object, 200 m stretch) pairs
that terrain leaves visible, and the tool reproduces H's 1.01 % row for solid models as a check.

- A, height census: a plant placement counts as tall when the top of its box is more than
  3.5 m (the camera height) above the point it is placed at.
- B, ceiling: every plant placement is a filled box, the box of its model file. A sight line is
  blocked when it passes through any plant box between the camera and the object. Each of the
  six lines may be blocked by a different plant. A plant never hides itself.
- C, floor estimate: each plant model is drawn into two side views in 0.25 m cells, top detail
  level only. A cell is kept when all 16 sample points in it lie behind a trunk triangle or
  behind a leaf-card texel whose alpha is above 0.05 at every mip level. The kept set is then
  shrunk by one cell, which stands in for wind and sampling. A sight line is blocked by a plant
  when it crosses a kept cell of the side view that faces it. Lines add up as in B.
- Hidden from a 200 m stretch, as in H: at each of its camera spots the object is behind terrain
  or behind the hider, and terrain alone does not hide it from the stretch.
- A 16 m grid over the 1,864,722 plant boxes keeps the pass fast: 1.9 billion grid cells
  walked, 6.8 billion cheap plant tests, 1.7 billion box tests.

```
box top above  2.2 m:  1404688 placements,  75.3 %
box top above  3.5 m:   933508 placements,  50.1 %
box top above  8.0 m:   601574 placements,  32.3 %
by distance from the route:
       0-250 m:   122956 placements,  45.9 % above 3.5 m
     250-500 m:   117879 placements,  56.3 % above 3.5 m
    500-1000 m:   179506 placements,  48.9 % above 3.5 m
   1000-1500 m:   120093 placements,  48.6 % above 3.5 m
   over 1500 m:  1324288 placements,  50.2 % above 3.5 m

  #   placed  wide m  deep m  tall m    top m >3.5 m %  model
  1    42660     2.6     3.6     3.1      2.7      3.9  /model/vegetation/desert/bush_group_small1_far.pmd
  2    37783     3.8     5.1     4.1      2.9     14.1  /model/vegetation/coniferous/salt_cedar/salt_cedar_semidry_2.pmd
  3    37708     4.4     7.0     5.8      4.4     85.6  /model/vegetation/coniferous/salt_cedar/salt_cedar_semidry_3.pmd
  4    37571     3.5     4.0     4.1      3.1     21.7  /model/vegetation/coniferous/salt_cedar/salt_cedar_semidry_1.pmd
  5    37530     6.6     8.3     5.4      4.8     90.1  /model/vegetation/coniferous/salt_cedar/salt_cedar_semidry_4.pmd
  6    33784     0.0     0.0     3.1      2.5      0.2  /model/vegetation/desert/bush_juniper_small_far.pmd
  7    33427     0.0     0.0     3.5      3.3     22.9  /model/vegetation/desert/bush_juniper2_small_far.pmd
  8    33305     0.0     0.0     1.6      1.4      0.0  /model/vegetation/desert/bush_juniper1_small2_far.pmd
  9    32868     3.3     3.1     2.0      1.8      0.0  /model/vegetation/bushes/dry/shrub_dry2_dark.pmd
 10    32826     4.8     2.6     2.6      2.3      0.0  /model/vegetation/bushes/dry/shrub_dry1_dark.pmd
 11    31592    16.7    19.6    17.0     15.7    100.0  /asset/vegetation/deciduous/cottonwood/cottonwood_medium_2.pmd
 12    31419    16.3    15.9    16.7     15.9    100.0  /asset/vegetation/deciduous/cottonwood/cottonwood_medium_1.pmd
 13    30744     3.3     3.1     2.0      1.8      0.0  /model/vegetation/bushes/dry/shrub_dry2_bright.pmd
 14    30721     4.8     2.6     2.6      2.3      0.0  /model/vegetation/bushes/dry/shrub_dry1_bright.pmd
 15    29664    19.5    19.8    20.5     17.6    100.0  /asset/vegetation/deciduous/cottonwood/cottonwood_medium_3.pmd
 16    25682     5.5     4.3     6.3      6.0    100.0  /model/vegetation/desert/bush_group_big1_far.pmd
 17    25653     4.6     4.6     6.9      6.4    100.0  /asset/vegetation/coniferous/fir/fir_small2.pmd
 18    25584     0.0     0.0     3.2      3.0     16.9  /model/vegetation/desert/bush1b_far.pmd
 19    25464     2.6     2.6     3.6      3.3     38.6  /asset/vegetation/coniferous/fir/fir_small1.pmd
 20    25447     0.0     0.0     4.1      3.8     68.6  /model/vegetation/desert/bush1_far.pmd
```

Wide, deep and tall are the box of the model file. "top m" is the mean height of the box top
above the placement point. These 20 models are 34.4 % of the plant placements; there are 1,021
plant models in all, and the mean top is above 3.5 m for 639 of them. A (50.1 %) is exact for
what it counts. The research report expected mostly low shrubs here. That holds for the
commonest models, but cottonwoods 16 to 20 m tall are in the top 20 too.

```
plant draws by material: opaque (trunks) 0.1 %, alpha-tested 99.8 %, blended 0.1 %
leaf textures read: 174 (0 could not be read)
  Bc1: 2 textures; texels above 0.05 at the top level 100.0 %, at every level 100.0 %
  Bc3: 172 textures; texels above 0.05 at the top level 36.9 %, at every level 19.9 %
models and placements with at least one kept cell, and kept share of the side-view box area
  trunks + sure leaf cells, shrunk       289 models,  24.8 % of placements,   1.00 % of box side area
  trunks only, shrunk                     10 models,   0.1 % of placements,   0.02 % of box side area
  trunks + sure leaf cells, no shrink    642 models,  45.3 % of placements,   3.79 % of box side area
  trunks only, no shrink                  19 models,   0.1 % of placements,   0.02 % of box side area

share of the pairs terrain leaves visible that are hidden from the whole stretch
hider                                     all % models % plants % curves %   tris % no terr. % median %   90th % 1 spot %  plants in plant tris
B  plants as filled boxes                 73.31    56.46    75.36    41.11    65.48      72.13    77.79    93.28    79.22       92.0       75.4
C  trunks + sure leaf cells, shrunk        0.88     0.49     0.93     0.08     0.42       0.54     0.03     1.37     2.03       94.4       92.3
C  trunks only, shrunk                     0.01     0.00     0.01     0.00     0.01       0.00     0.00     0.00     0.03       97.1       99.0
   trunks + sure leaf cells, no shrink     6.28     4.12     6.55     1.01     4.74       5.29     0.84    12.19    11.62       93.3       88.3
   trunks only, no shrink                  0.02     0.00     0.02     0.00     0.01       0.01     0.00     0.00     0.04       97.0       98.9
H' solid model boxes, added up             1.06     4.41     0.69     0.03     0.71       0.79     0.18     3.35     2.55       57.9       26.5
B + H' together                           73.89    58.84    75.74    41.60    66.06      72.72    77.79    93.42    79.96       91.7       74.9
C + H' together                            1.99     5.01     1.66     0.11     1.17       1.38     0.52     4.22     4.67       74.5       50.8
H  solid model, one box (H's rule)         1.01     4.02     0.67     0.00     0.61       0.74     0.17     3.15     2.48       59.8       30.0

by distance of the object from the route (all kinds)
from route m      visible      B %        C %   C trunks %  C no shrink %   B + H' %
       0-250       343103    67.46      0.548        0.000          4.012      68.11
     250-500       245973    79.67      0.661        0.001          7.325      80.03
    500-1000       224092    73.98      1.444        0.025          7.808      74.71
   1000-1500        52942    78.76      1.702        0.021          9.709      79.30
```

"all %" lets terrain help at some camera spots of the stretch; "no terr. %" needs the hider at
every spot. "tris %" weights each pair by the object's triangles. "1 spot %" is single camera
spots. "plants in" is the share of the hidden pairs whose object is itself a plant, and "plant
tris" is the same share by triangles. H' is H's solid boxes with lines adding up, so that they
can be joined with plants line by line.

Result: small, parked, ordering uses only. B is 73.31 % of the pairs (65.48 % of the
triangles), far over the 10 % line, so plants do stand between the road and what is drawn.
C is 0.88 % of the pairs (0.42 % of the triangles), under the 2 % line. Size and cost:

- The gain a proof could reach here is about 0.9 % of the visible pairs and 0.4 % of their
  triangles. 94.4 % of those pairs are plants hidden behind other plants, which are cheap
  instanced draws.
- The cost is the step 5 checker of the research report, a wind bound taken from a behavior
  spec, a pass per detail level and a proof store keyed by content hashes. None of it is built.
- The one-cell shrink decides the size. Without it C would be 6.28 % (4.74 % of triangles),
  still under 10 %. A plant model keeps 3.79 % of its side-view area before the shrink and
  1.00 % after.
- Trunks give nothing: 0.01 %. Only 0.1 % of plant draws use an opaque material, because bark
  is drawn with the same alpha-tested materials as leaves. The trunk rows also count the 3
  textures that are solid at every texel and level. Bark that shares a texture with leaves is
  in the "sure leaf cells" rows.
- With H's solid models added, B goes from 73.31 to 73.89 % and C from 0.88 to 1.99 %.
- For the ordering uses (section 4 of the research report, no proof needed) the single-spot
  column is the guide: a per-frame depth test could find at most 79.22 % of terrain-visible
  pairs hidden behind plants at one camera spot (B), and this estimate puts 2.03 % there (C).
  The real figure lies between and was not measured.

Which way each number is off:

- B is meant as an upper bound, and four things push it up. Boxes are far more solid than
  plants. Six lines stand in for the whole object, and each may be blocked by a different
  plant. Four camera spots stand in for a stretch. Plants hide at any distance, with no plant
  draw range and no fade.
- Two things push B down, so it is not a strict bound. 269,726 placements (14.5 % of plant
  boxes, 95 models) are flat models, far-distance cards by their names; their model box is
  under 0.25 m wide and blocks almost nothing here. 42,968 plant placements have no box at all
  and hide nothing. Neither can move B near the 10 % line.
- C is an estimate, not a bound. Pushing it up: the six lines and four spots as in B; each
  side view flattens cards at different depths into one plane; only the top detail level is
  drawn, where a proof must hold for every level; one cell of shrink is a guess for wind; alpha
  is taken from the texture alone, with no vertex alpha or distance fade; no plant draw range.
- Pushing C down: the flat card models and the plants with no box add nothing; a cell must be
  covered at all 16 sample points; a line is tested at one plane per plant.
- Placement scale is ignored in C (cells are 0.25 m in the model's own units), which can go
  either way.
- The denominator follows C and H: terrain test to the top of the object only, 8 m height
  grid, terrain 1 m above the sight line.

Left out:

- Only the first placement of each plant model per sector supplied the material list for its
  side views. Other looks of the same model were not drawn.
- Texture alpha was read exactly: all 174 plant textures are BC1 or BC3. The tool's coarser
  BC7 path (lowest endpoint per block) was not used by any of them.
- Shadows, lamps and mirror views of hidden objects, which a real skip must still handle.
- Only the 46 gate-route sectors and the route's own camera spots. A forest or hedge-lined
  route was not measured, and half the plants on this route are already taller than the camera.

What survives: plants as a guess for draw order, load order and phase assignment, where a
wrong guess costs time and never a pixel. A proof that removes draws behind plants is parked.

## Ranked shortlist

### 1. Visibility lists per stretch of road

For each short stretch of road (about 200 m), the cooker works out which objects can be seen
from anywhere on that stretch, looking in any direction, and stores the list. While driving,
the engine takes the list for the stretch it is on. Objects not on the list are not tested, not
drawn and need not be loaded. The player can still look around freely, because the list covers
every direction.

- Novelty: known technique, and the road-bound use is not new either. Closest work:
  [a Tencent patent](https://patents.google.com/patent/US11798223B2) that builds a visible set
  per area of a race track, and
  [Republique's rail-camera culling](https://developers.meta.com/horizon/blog/occlusion-culling-for-mobile-vr-part-2-moving-cameras-and-other-insights/),
  which bakes visibility at points along a camera rail and uses the union of two neighbors.
  General background: [Durand et al. 2000](https://people.csail.mit.edu/fredo/PUBLI/Sig2000/occluext.pdf).
  The outside research report lists more direct prior art (see "Against the outside research report").
  What we would add: lists over a whole road graph with junctions, stored as changes from one
  stretch to the next, and used to decide loading as well as drawing. The patent claims were
  read on 2026-12-05 and the bake below was chosen with them in mind (owner's legal notes).
- Measurement: C. Terrain alone hides 41 to 51 % of in-range objects per stretch.
- Number that moves: frame time (fewer objects enter GPU culling) and memory when combined with
  idea 2. The GPU's own occlusion culling already removes most hidden objects from drawing, so
  the frame-time gain is the culling work itself, not the drawing. Rough size: half the
  instance tests at 1,500 m, more at longer view distances, where the hidden share rises
  (61 % of objects at 1,000 to 1,500 m are never seen at all).
- Cost: medium. A cook step that casts sight lines from spots along each road to each object's
  bounds through the packages' own triangles, on idle cores, plus a table lookup at run time.
  The bake does not render the scene with one color per object and read the colors back.
- Risk to the stock look: an object missing from a list is an object missing on screen. The
  bake must be conservative (several heights and lane positions per spot), and the free camera
  and photo mode must fall back to plain culling.
- Could fail if: the lists are large (cities, where little is hidden), or the bake is too slow
  for a cold cook measured in seconds. The lists can be baked after the first cook, in idle time.
- Smallest experiment: bake lists for the gate route only, from the existing packages. Fly the
  route twice, once with lists and once without, and compare every frame's set of drawn objects.
  Pass means no object drawn without lists is missing with them, and the count of culling
  tests drops by the measured share.
- Crate: bake in `wts-world` (or a new `wts-vis`), lookup in `wts-render`.

### 2. Load by road ribbon, not by square sector

Today the engine loads every 4 km square that touches a circle around the truck. Most of what
is in those squares lies beside other roads, or beside no road. A ribbon is the content that
can be seen from one piece of road, stored in the order a drive along that road meets it. The
engine would load the ribbons of the road ahead, chosen by distance along the road network and
not by distance on the map. Content shared by two nearby roads is stored once and named by both.

- Novelty: found nothing close for the road-edge unit. Laying data out in play order is old
  practice ([Microsoft's disc layout guidance](https://learn.microsoft.com/en-us/windows/desktop/DxTechArts/optimizing-dvd-performance-for-windows-games)),
  and Burnout Paradise streamed square zones. Searches tried: racing track streaming in driving
  order, asset layout by play order, Burnout Paradise streaming. Old console games may have done
  this without publishing it.
- Measurement: A. 28 % of the loaded objects and bytes lie within 1,500 m of the route. With
  the never-seen share from C removed as well, about 17 to 20 % of the objects remain.
- Number that moves: memory and bytes read per kilometer, about 3.5 times less at a 1,500 m view
  distance. Or view distance at the same memory: the content within 4,000 m of the route is
  still only 58 % of what the load radius holds today. Load time for "teleport to a city" drops
  the same way.
- Cost: high. It changes the package format, the streamer's notion of "near", and needs the
  road graph that `wts-nav` is building.
- Risk to the stock look: none when the ribbon holds everything visible. The free camera needs
  the square packages as a fallback.
- Could fail if: in cities the ribbons of many close roads overlap so much that the saving
  goes away (88 % of the ground here is within 800 m of a road), or the bookkeeping of shared
  content costs more than it saves. The measured route passes through Los Angeles and Barstow
  and still shows the gain.
- Smallest experiment: no format change. Filter each cached package to the objects within R of
  the gate route at load time, run `stream_fly`, and compare peak memory, bytes read and late
  sectors with the unfiltered run.
- Crate: `wts-world` (package cut), `wts-stream` (need set from the road graph).

### 3. Far scenery drawn once and reused for several frames, with a guaranteed error bound

A truck cannot exceed a known speed. So for anything far away there is a hard limit on how far
it can move on screen between two frames. At 25 m/s (56 mph), 60 frames a second and 1080p,
everything beyond about 760 m moves less than one pixel per frame from the truck's own motion.
The engine could draw the far part of the scene into its own layer, keep it, shift it for
head and camera turns (which is exact for a layer drawn all around), and redraw it only when
the truck has moved far enough to matter. Farther rings are redrawn less often.

- Novelty: known technique. Image caching is from 1996
  ([Shade et al.](https://graphics.pixar.com/people/derose/publications/Walkthrough/index.html),
  [Schaufler and Stürzlinger](https://diglib.eg.org/items/5bc40462-6ee5-4276-b6b6-1478afba7552/full),
  [Lengyel and Snyder](https://www.microsoft.com/en-us/research/publication/rendering-with-coherent-layers/)).
  Those decide when to redraw by measuring error at run time. Setting the redraw rate ahead of
  time from a speed limit was not found; only the abstracts were read.
- Measurement: none run. Derived from table A: of the triangles within 4,000 m of the route, 59 %
  are farther than 1,000 m from it.
- Number that moves: frame time at long view distances, and with it the reachable view distance.
  If the ring beyond 1 km is redrawn every fourth frame, the cost of that 59 % falls to a
  quarter, minus the cost of the layer itself.
- Cost: high. A second render path, depth-aware composition with the near scene, and separate
  handling of everything that moves in the far ring (traffic, clouds, lights at dusk).
- Risk to the stock look: the largest on this list. Thin things (wires, bare branches, distant
  alpha-tested trees) can shimmer when a layer is shifted. This needs a side-by-side check.
- Could fail if: the layer's own cost and memory eat the gain at 150 to 450 fps, where a frame
  is already 2 to 7 ms. It pays only if far scenery is a large part of the frame at "ultra".
- Smallest experiment: in the fly-through, render objects beyond 1 km to an off-screen cube map
  every fourth frame, composite, and report frame time and the pixel difference against the
  normal frame over the gate route.
- Crate: `wts-render`.

### 4. Swap detail levels and bring objects in while they are hidden

Pop-in is visible when an object changes while the player can see it. With the visibility lists
of idea 1 the engine knows, for each stretch of road, which objects are behind a hill. It can
plan each change of detail level, and each newly loaded object, for a stretch where that object
is hidden. Cross-fades are then needed only for objects that are never hidden on the approach.

- Novelty: found nothing close. Related work hides changes behind eye movements and passing
  objects ([Cater, Chalmers and Dalton](https://research-information.bris.ac.uk/en/publications/change-blindness-with-varying-rendering-fidelity-looking-but-not-/));
  engines hide them with cross-fades ([Cesium](https://cesium.com/blog/2022/10/20/smoother-lod-transitions-in-cesium-for-unreal/)).
  Searches tried: occluded LOD switch, precomputed LOD schedule, pop when not visible, on-rails LOD.
  The search was short, so this is unproven.
- Measurement: C gives the raw material. 54 to 65 % of all object and camera-spot pairs are
  hidden by terrain. How many objects have a hidden stretch at the right distance was not
  measured.
- Number that moves: the streaming rule "no visible pop-in", and frame time, since fewer
  cross-fades means fewer objects drawn twice.
- Cost: low once idea 1 exists: one more column in the per-stretch table.
- Risk to the stock look: low. A swap that is planned while hidden cannot be seen; the fallback
  is today's cross-fade.
- Could fail if: few objects are hidden at the distance where their swap is due (flat desert).
- Smallest experiment: from the idea 1 bake, count the objects on the gate route whose
  detail-level distance falls inside a hidden stretch.
- Crate: `wts-world` (table), `wts-render` (use).

### 5. A cost map learned on the player's own PC

The engine records how long frames take at each place on each road, on this PC, at these
settings. After a few drives it knows where the heavy places are before the truck reaches them.
It uses that to place its own background work: uploads to the graphics card and the unpacking
of meshes go into stretches known to be light, and are finished before a heavy city arrives.
Picture settings are not touched.

- Novelty: found nothing close for frame cost by position used ahead of time. Closest:
  [prefetching 3D world data along a predicted route](https://arxiv.org/pdf/2610.28827) and a
  [patent that schedules downloads against predicted network quality along a route](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/10630803).
  The searches were thin on dynamic-resolution work, so this verdict is weak.
- Measurement: none run.
- Number that moves: the worst frame (the 33 ms rule), not the average.
- Cost: low. A small table per road stretch, written by the tracing we already have.
- Risk to the stock look: none; only the timing of background work changes.
- Could fail if: frame cost at a place varies too much between drives (weather, traffic) for the
  map to predict it.
- Smallest experiment: fly the gate route three times, record frame time per 50 m, and check how
  well run 1 predicts runs 2 and 3. If it does, move uploads by the map and compare the worst
  frames.
- Crate: `wts-trace` (record), `wts-stream` (use).

### 6. Idle-time work for the roads this player drives

Two related uses of idle cores and idle hours. First, the engine notes which roads the player
drives most and rewrites its cache files so that those roads' data sits together and in drive
order. Second, the cooker keeps a quick first version of everything (the 32 s cold cook) and,
while the game is paused or closed, redoes the player's most-driven roads with slower, better
settings: tighter visibility lists, better simplified far models, better texture encoding at
the same quality target.

- Novelty: known technique, this use looks new. Windows does the first for program files
  ([boot prefetch and Layout.ini](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/xperf/the-boot-prefetch-action)),
  and Steam compiles shaders on the player's PC in idle time
  ([report](https://www.gamingonlinux.com/2020/05/steam-beta-adds-vulkan-shader-processing/page=1)).
  No game was found that re-packs or re-cooks its data from one player's habits.
- Measurement: none run. Table A says how much a habit-ordered layout could matter: a drive
  touches under a third of what sits in the sectors it crosses.
- Number that moves: load time and bytes read, mostly on hard disks and SATA drives. On a fast
  NVMe drive the layout gain is small; the re-cook gain is the same on any drive.
- Cost: medium. It needs a cook that can be redone piece by piece, which the cache keys
  already allow.
- Risk to the stock look: a re-cook must hold the same quality target, checked by the same
  side-by-side as the first cook.
- Could fail if: players' routes are too spread out for a "hot" set to exist, or the rewritten
  cache doubles disk use during the rewrite.
- Smallest experiment: log sector and model reads over a few real drives and measure how
  concentrated they are before building anything.
- Crate: `wts-cook`.

## Found on the way (not original, but the data points at it)

- **Bend curve models on the graphics card.** Packages hold 1,690 MiB of generated meshes that
  become 7,868 MiB when decoded, and the worst spot on the route needs 4,017 MiB at once. Per
  the world-shrink hand-over, nearly all the decode time goes to curve models. Bending them in
  the vertex shader from the stored recipe would keep them near their stored size. This is
  standard practice (spline meshes in Unreal). It likely beats every idea above for memory.
- **Material names missing from the store (solved 2026-12-05, `docs/missing-materials.md`:
  a lookup error in these tools, nothing is missing).** 5,236 of 16,341 material paths named by the
  packages were not found in `A:/dev/cache/wts-cook`. Not looked into; it may be look or variant
  names that never get drawn, or a gap in the cook.

## Against the outside research report

Added 2026-12-05, after `docs/research/dot-performance-research.md` landed on main (78
candidates, 15 ranked). This section says where the two documents overlap, what that report's
prior art does to the verdicts above, and what our numbers say about its estimates and kill
tests. Its entries are named by its own rank ("report 4") or code ("V01").

### Overlap

| This document | The report | Note |
|---|---|---|
| Shortlist 1, visibility lists per road stretch | Report 4 (V01, V23) and report 9 (V02, V10) | Same idea. The report asks for a proof ("certificate"); our lists should meet that bar. Use the report's design and failure policy. |
| Candidate 6, hard deadlines from the speed limit | Report 6 (V03, S03, S09, S27) | Covered there in more depth. |
| Candidate 28, eviction that knows the route | Report 7 (S07, S08, S17, C13) | Covered there; measurement E answers part of its kill test. |
| Candidate 10, one culling pass for main view and mirrors | Report 5 (C11, V15) and 13 (V05, V20) | Covered there. |
| Shortlist 6, idle-time re-cook of driven roads | Report 2 (C04, S10, S14) | The report's version is narrower and better aimed: bake exact pages only where expansion blocks arrival. |
| "Found on the way", bend curve models on the GPU | Report 2, 3 and 11 | The report bakes or pages the bent geometry on the CPU side; bending in the vertex shader is the other way to remove the same cost. |

Not in the report, by keyword search of its text: road ribbons as the loading unit
(shortlist 2), far layers redrawn at a rate set by the speed limit (shortlist 3), detail-level
swaps timed to hidden moments (shortlist 4), and a frame-cost map learned per PC (shortlist 5).
Those four are where this document adds something.

### Prior art the report adds

- Shortlist 1 is direct prior art, not a new use. Beyond the patent and the Republique articles
  the report cites [Occlusion Horizons for Driving through Urban Scenery](https://people.eecs.berkeley.edu/~sequin/PAPERS/I3D01_HorizonCull.pdf)
  (2001), [continuous from-segment visibility](https://cs.purdue.edu/cgvlab/www/publications/voicu2025vr/)
  (Voicu et al. 2025), [camera-path event packets](https://patents.google.com/patent/US10109103B2/en)
  (a patent on visibility changes sent along a camera path) and
  [Epok's path-based optimization](https://epokengine.github.io/docs/world-optimization/).
  Candidate 12 (lists stored as changes between stretches) falls under the camera-path patent's
  subject and needs the same kind of claim reading before it is built. These links were taken
  from the report and not opened here.
- Candidate 6: the report cites route-prefetch patents
  ([US9916763B2](https://patents.google.com/patent/US9916763B2/en),
  [US20260104268A1](https://patents.google.com/patent/US20260104268A1/en)).
- Candidate 28: the report cites [Seer](https://www.usenix.org/conference/nsdi24/presentation/lei)
  and [Baleen](https://www.usenix.org/conference/fast24/presentation/wong) for caches that use
  known future requests.

### Our numbers against its estimates

| Report item | Its assumption or kill test | Measured here | Reading |
|---|---|---|---|
| Report 4, interval certificate | "a certificate removes 40% of comparable work" | Terrain alone hides 41 to 51 % of in-range objects from a whole 200 m stretch (C) | The 40 % assumption holds on the gate route with terrain as the only blocker. Our test is not a proof and gives no credit rule for what GPU occlusion already rejects. |
| Coordinator's question: share of a sector's instances ever visible from the road | none given | Of the objects within 1,500 m of the route, 62 to 71 % are seen from some spot on it; of everything in the 46 loaded sectors, 28 % is within 1,500 m at all (A, C) | Counting both, about 17 to 20 % of the loaded objects are ever seen on this drive. |
| Report 2, exact prebaked pages | "if road expansion is 220 ms on the blocking path" | Decoding recipes takes 19,586 ms summed over the 46 sectors, 426 ms per sector on average, 97.8 % of all generated-mesh decode time (F) | Supported, and the cost sits in curve models, not roads: 4,220 curve-model meshes are 38 MiB stored and 6,557 MiB decoded; 14,601 road meshes are 9 MiB stored and 672 MiB decoded. |
| Coordinator's question: share of cold build time spent expanding recipes | none given | Not measured as asked. Since package version 2 the cold build stores recipes and does not expand them; expansion happens at decode | The decode figure above is the number that matters now. Build stage shares can be read with `sector_probe`. |
| Report 12, reuse identical bytes | "if 8% of a measured 20 GB install is truly duplicate payload"; kill test: a histogram by class | 17 of 81,014 generated meshes repeat an earlier one byte for byte: 0.6 of 7,868 MiB decoded, 0.1 of 872 MiB stored (F) | Killed for generated meshes. By the report's own rule, "focus on the recipe cache instead". Models and textures are already shared by path and were not hashed. |
| Report 7, next-use eviction | Kill test: compare least-recent, a perfect oracle and the policy at the same budget | Sector level, one drive: the oracle saves 1 load of 48 at the tightest budget, none above it (E) | No gain at sector size on a one-way drive. The report's test also asks for a repeated drive and page-level sizes, which were not run. |
| Report 10, junction packing | Kill test: distinct page intersections at ten forks | Not measured | The report's "only if the baseline physically duplicates" matters here: packages name models by path, so models are stored once already. |

Output of measurement F:

```
decode, summed over meshes (6 sectors at a time): baked 431 ms, recipes 19586 ms (97.8 % of decode time)
class     kept as   meshes  decoded MiB  stored MiB   repeats  rep. dec. MiB       %  rep. st. MiB       %
Road      recipe     14601        672.2         8.6        10            0.5     0.1           0.0     0.1
Terrain   baked      42158        499.1       642.1         0            0.0     0.0           0.0     0.0
Patch     baked         80          1.0         1.2         0            0.0     0.0           0.0     0.0
Item      recipe      4220       6557.1        38.4         0            0.0     0.0           0.0     0.0
Sidewalk  baked      19955        138.9       181.8         7            0.1     0.1           0.1     0.1
all                  81014       7868.3       872.2        17            0.6     0.0           0.1     0.0
```

"Repeats" compares decoded vertices and indices exactly, so two meshes that differ in the last
bit count as different. Stored sizes of baked meshes include their meshlet data, which is why
they exceed the decoded size counted here (vertices and indices only).

## Full candidate list

Verdict words: "standard" means engines already do it; "known, new use" means the technique is
published and this use of it was not found; "nothing close" means a search found nothing, with
the caution given above. "Not searched" means no web search was run for that line, and the
label is from general knowledge only.

| # | Idea | Prior work | Outcome |
|---|---|---|---|
| 1 | Visibility lists per road stretch | Known; road-bound use exists (patent, Republique) | Shortlist 1, measured (C) |
| 2 | Ribbon packs per road edge in drive order | Nothing close for the unit; play-order layout is old | Shortlist 2, measured (A) |
| 3 | "Near" decided by distance along the road graph, not on the map | Not searched | Merged into 2 |
| 4 | Bake far scenery only for the sides it is seen from | Known ([Seurat](https://github.com/googlevr/seurat), [Simplygon](https://simplygon.com/features/geometryculling)); corridor use not found | Killed by D |
| 5 | Per-stretch baked far panorama, relit at run time | Known (Seurat, baked vistas) | Rejected: relighting changes the look |
| 6 | Hard deadlines for every load from the speed limit and road distance | Standard next to route-aware prefetch | Dropped as standard |
| 7 | Re-order cache files by the player's driving habits | Known, new use | Shortlist 6 |
| 8 | Idle-time re-cook of the most-driven roads | Known, new use | Shortlist 6 |
| 9 | Mirror view reuses what the main view computed seconds earlier | Nothing close | Rejected: stock mirror range is 80 m, little to save |
| 10 | One culling pass for main view and mirrors, a mask per view | Standard ([Blender multi-view](https://projects.blender.org/archive/blender-archive/commit/bfb6ea898bf10a445cd331024e8e3abcb8bba1c5)) | Dropped as standard; worth doing |
| 11 | Draw lists and detail levels looked up by position along the road | Known for visibility; detail tables not found | Folded into 1 and 4 |
| 12 | Store visibility as changes from one stretch to the next | Known ([delta-PVS patent](https://patents.google.com/patent/US9489762)) | Part of 1 |
| 13 | Far layers redrawn at a rate set by the speed limit | Known; fixed-ahead rate not found | Shortlist 3 |
| 14 | Distance rings, each with its own redraw rate | Same as 13 | Merged into 13 |
| 15 | Store plants as seeds and rules, place them on the GPU | Standard (not searched) | Dropped as standard |
| 16 | Bend curve models in the vertex shader | Standard (not searched) | "Found on the way" |
| 17 | Share identical bent pieces across sectors | Standard (not searched) | Dropped as standard |
| 18 | Leave out detail levels and texture sizes no road comes close to | Partly known ([Unreal streaming build](https://dev.epicgames.com/documentation/en-us/unreal-engine/building-texture-streaming-data-in-unreal-engine), [Unity mip stripping](https://docs.unity3d.com/ScriptReference/PlayerSettings-mipStripping.html)) | Killed by B |
| 19 | No sectors at all, only ribbons that name shared content | Not searched | Merged into 2 |
| 20 | Split prefetch at a junction by learned turn odds | Standard (not searched) | Dropped as standard |
| 21 | Frame-cost map by road position, learned per PC | Nothing close | Shortlist 5 |
| 22 | Put uploads into stretches known to be light | Same as 21 | Merged into 21 |
| 23 | Cache static sun shadows and scroll them | Standard (not searched) | Dropped as standard |
| 24 | Pick occluders at cook time by what they hide from roads | Known (not searched) | Part of 1 |
| 25 | Terrain horizon per road spot and compass direction | Known ([Stewart](https://www.dgp.toronto.edu/public_user/jstewart/papers/tvcg97.html), [Cesium](https://cesium.com/blog/2013/04/25/horizon-culling/)); road use not found | Cheap first form of 1 |
| 26 | Draw order fixed ahead for each of the two travel directions | Known for camera paths ([Weber and Stamminger 2016](https://diglib.eg.org:443/bitstream/handle/10.2312/vmv20161354/153-160.pdf), [Nehab 2006](https://pixl.cs.princeton.edu/gfx/pubs/Nehab_2006_TOO/index.php)) | Rejected: the planned visibility buffer removes most overdraw cost |
| 27 | Drop back-facing triangle groups per stretch and direction | Known (not searched) | Rejected: the player can look around |
| 28 | Eviction that knows the route ahead | Nothing close in games ([Belady on GPU caches](https://digitum.um.es/digitum/bitstream/10201/138323/1/TCOR-HPCA2022-preprint.pdf)) | Killed by E |
| 29 | Load only what is visible from the road ahead | Same as 1 plus 2 | Merged |
| 30 | Compile every shader the route needs before the drive | Standard (not searched) | Dropped as standard |
| 31 | Warm the file cache for the next job while in the menu | Standard (not searched) | Dropped as standard |
| 32 | Simulate traffic only where the lists say it can be seen | Not searched | Out of scope (not rendering); note for M3 |
| 33 | Texture sizes needed per road stretch worked out at cook time | Partly known (Unreal streaming build) | Follow-up to 1; B shows no disk saving |
| 34 | Compression dictionary per road type | Standard (not searched) | Dropped as standard |
| 35 | Keep the ribbon in memory for the return trip | Not searched | Trivial once 2 exists |
| 36 | Sun below the baked horizon means no shadow pass | Known (horizon mapping, not searched) | Rejected: changes shadow look |
| 37 | Per-object "never needs more than this detail level" mark | Not searched | Small; B supports it at object level only |
| 38 | Swap detail levels while the object is hidden | Nothing close | Shortlist 4 |
| 39 | Reuse last frame's depth for culling | Standard | Already planned |
| 40 | Visibility lists for the forward view only | Not searched | Rejected for drawing (look-around); usable to order loads |

## Notes on the searches

- 14 searches covered 15 ideas (1, 2, 4, 7, 8, 9, 10, 11, 13, 18, 21, 25, 26, 28, 38), three or more
  phrasings each, web search only. Papers were not read in full. Old console post-mortems and
  conference talks are poorly indexed, so ideas 2 and 28 in particular may have unpublished or
  unfound prior use.
- Six links were opened and checked against the claim made for them: the Tencent patent, the
  Republique article, Simplygon, Seurat, Stewart, and the Popescu paper (which did not load:
  [visible triangles along a camera segment](https://cs.purdue.edu/cgvlab/www/resources/papers/Popescu-TVCG-2025-1DVisibility.pdf),
  unverified). The other links are as the search returned them.
