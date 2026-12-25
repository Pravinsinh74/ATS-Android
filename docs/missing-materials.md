# Missing materials and the two start spots that fall through the map

Measured 2026-12-05 on the gate route (`bench/route-ats-gate.json`, 46 sectors within 5,500 m),
cook store `A:/dev/cache/wts-cook` (59,122 materials, cook report complete), ATS install as of
that day. Every number below is from a run of the tools named here.

## 1. The 5,236 material names "not in the cook store"

### Result

All 5,236 names have one cause, and it is not in the cook or in the archives: they are terrain
material names that carry a paint colour. No material file is missing.

| Cause | Names | Draws | Triangles (level 0) | Fix |
|---|---|---|---|---|
| Name is `<path>.mat#rrggbb`: a terrain paint colour appended by `wts_world::terrain::keyed`; the lab tools looked the whole string up in the store | 5,236 | 64,341 | 2,638,478 | `wts_world::terrain::split_tint`; the four lab tools look up the path part (commit `b8e1678`) |
| Lives in an archive that is not mounted (DLC, base share) | 0 | 0 | 0 | none needed |
| Path case or separator mismatch | 0 | 0 | 0 | none needed |
| Look or variant resolved wrongly | 0 | 0 | 0 | none needed |
| Material format the cook skips | 0 | 0 | 0 | none needed |
| Absent from the install | 0 | 0 | 0 | none needed |
| **Total** | **5,236** | **64,341** | **2,638,478** | |

| | Before | After |
|---|---|---|
| Material names asked for by the 46 sector packages | 16,341 | 16,341 |
| Names not found in the store | 5,236 | 0 |
| Distinct `.mat` paths behind the names | not counted | 11,115 |
| Distinct `.mat` paths not in the store | not counted | 0 |
| Draws with a name not found (of 3,010,786) | 64,341 (2.14 %) | 0 |
| Triangles with a name not found (of 666,433,455) | 2,638,478 (0.40 %) | 0 |

### How it was found

- `missing_mats` (new, `crates/wts-lab-ideas/examples/missing_mats.rs`) reads the same 46
  packages as `mipceil` and writes one row per material name: found or not, draws, triangles,
  what draws it. With `--whole-name` it looks names up the old way and gives 5,236 again.
- All 5,236 rows end in `#` plus six hex digits. 5,226 are drawn by generated terrain, 7 by
  bezier patches, 3 by sidewalks; none by a model, a curve item or a road surface.
- The suffix is written in one place, `terrain::keyed`: a painted vertex picks a material and a
  colour, and a colour that is not white becomes part of the name so that each colour is its own
  draw. The renderer already cut the suffix off before reading the material
  (`wts-render/src/scene.rs`, `resolve`). The lab tools did not.
- The 5,236 names share 511 `.mat` paths. 501 of those paths were already found under an
  untinted name; 10 paths appear only tinted.

### What it changes in earlier measurements

- The picture: nothing. The renderer never missed these materials.
- `docs/ideas.md` sections G to I say "5,236 of the 16,341 material names are not in the cook
  store". With the fix that number is 0. The texture totals there missed the textures of 10
  material paths at most; the draw-class counts treated 64,341 ground draws (2.14 % of draws,
  0.40 % of triangles) as "unknown". The sections were not rerun here.
- `occluder_census` and `foliage_census` now class those draws by their real effect.

### Share of the picture, and the top 20

The names that were not found carry 2.14 % of the draws and 0.40 % of the level-0 triangles on
the gate route, all of it painted ground. Top 20 by draw count:

| # | Name | Draws | Triangles |
|---|---|---|---|
| 1 | `/umatlib/legacy/terrain/ca_sand_height.mat#fffef8` | 2463 | 150864 |
| 2 | `/umatlib/legacy/terrain/washington/wa_sandy_dirt_rough1_height.mat#efd6bc` | 2256 | 205142 |
| 3 | `/umatlib/ground/ground/generic_chalky_soil_dry_gravel_01_01_w_tg0_height.mat#dcd5c3` | 2106 | 147684 |
| 4 | `/umatlib/ground/ground/generic_chalky_soil_dry_gravel_01_01_w_tg0_height.mat#f1f1f1` | 1363 | 68744 |
| 5 | `/umatlib/legacy/terrain/washington/wa_sandy_dirt_soft1_height.mat#ffe5ca` | 1250 | 81104 |
| 6 | `/umatlib/legacy/terrain/washington/wa_sand_gravel_height.mat#d7cebf` | 1216 | 96680 |
| 7 | `/umatlib/legacy/terrain/new_mexico/nm_sand_far_height.mat#fff6e8` | 935 | 149504 |
| 8 | `/umatlib/ground/ground/grass_plain_semigreen_far_w_tg0.mat#c6ddc0` | 885 | 57334 |
| 9 | `/umatlib/ground/artificial/organic_mulch_w_tg0_height.mat#f9d7d7` | 618 | 4226 |
| 10 | `/umatlib/ground/ground/grassland_clay_soil_grass_semidry_01_debris_01_w_tg0_height.mat#fefefe` | 561 | 47440 |
| 11 | `/umatlib/ground/ground/grass_plain_semigreen_far_w_tg0.mat#e7f1d8` | 468 | 45066 |
| 12 | `/umatlib/legacy/terrain/washington/wa_sandy_dirt_rough1_height.mat#e8e5dd` | 423 | 32646 |
| 13 | `/umatlib/legacy/terrain/grass_tall1_height.mat#dcdcdc` | 421 | 17418 |
| 14 | `/umatlib/ground/ground/grass_plain_semigreen_w_tg0_height.mat#efd6bc` | 406 | 2512 |
| 15 | `/umatlib/legacy/terrain/idaho/id_desert_shrubs_dense1_height.mat#f0e4d7` | 379 | 18796 |
| 16 | `/umatlib/legacy/terrain/concrete_white_height.mat#cccac5` | 378 | 12862 |
| 17 | `/umatlib/ground/ground/grassland_grass_semidry_shrubs_01_stones_02_w_tg0_height.mat#fefefe` | 368 | 15962 |
| 18 | `/umatlib/ground/ground/grass_plain_semigreen_mid_w_tg0_height.mat#e7f1d8` | 366 | 16624 |
| 19 | `/umatlib/legacy/terrain/utah/ut_stones_sharp_height.mat#fbf2da` | 360 | 10562 |
| 20 | `/umatlib/ground/ground/tx_grass_city_semidry_low_sparse_w_tg0_height.mat#feffff` | 329 | 4894 |

### For the cook worker (`wts-cook`, not edited here)

Nothing to cook: every path is in the store. One thing to keep in mind when the streamed renderer
reads materials from the store by package name: `Store::material` must be given
`wts_world::terrain::split_tint(name).0`, never the whole name. If `wts-cook` should not depend
on `wts-world`, the same rule can live in `wts_cook::blob::normalize` (cut a tail of `#` plus six
hex digits before hashing); that is a two-line change in `crates/wts-cook/src/blob.rs` and would
make every `Store` lookup accept both forms. Not done here because the cook worker owns the file.

The cook's own report lists two files that really are missing (not on the gate route's list):
`/model/rock/hills/ut_hill_eroded1_gs.tobj` (folder present, file absent) and
`/prefab/corners/kerb_change_us_divide_0_3_freeway_0_4_freeway_0_2_freeway_in_right_120m.pmd`.

### Rerun

```
cargo run --release -p wts-lab-ideas --example missing_mats -- --cache <scratch dir> --ro A:/dev/cache/wts-world-m1fly/usa,A:/dev/cache/wts-world/usa --out <file.tsv> [--whole-name]
```

9 to 14 s for the 46 sectors.

## 2. The two start spots where the truck fell through the map (Billings, Nampa)

### Result

Both spots sat on the last node of the road graph: the road ends under the middle of the truck,
so the truck starts half off the end of the driving surface and drops. The fall happens in the
real game (`wts-baseline run`, start pose passed to `rw-run`), not in our engine. Nothing is
missing from the map there: sectors, terrain and the road item are all present, and neither road
has the "no collision" header bit.

| Spot | Old start (x, y, z) | What is there (from `spot_probe`) | New start | Height in the game after 40 s |
|---|---|---|---|---|
| Billings | -49719.324, 50.012, -42026.316 | last node of a Road item, look `rl_tmpl3` (rail track, low-poly, one rail lane), nothing connected past it | -49691.747, 50.012, -42079.776 (60 m along the route) | 50.06 m (start 50.01), 343.9 fps |
| Nampa | -82334.082, 44.438, -34147.801 | last node of a Road item, look `us_tmpl62` (1+1 country road, low-poly), nothing connected past it | -82293.581, 44.886, -34196.39 (63 m back along the route) | 44.88 m (start 44.89), 606 fps |

The game screenshots at the new starts show the truck standing on the surface: on rail ballast
beside trees and buildings at Billings, on a plain low-poly road in flat ground at Nampa.

### Fix

`crates/wts-bench/src/generate.rs`: the city generator picks the road node nearest the sector
centre as the start. When that node has fewer than two neighbours in the road graph, the start
now moves along the route until it is at least 50 m (`START_CLEAR_M`) from it, forward if the
route allows and back otherwise. Routes are not changed: all ten route files came out
byte-identical. `bench/cities/index.json` and `bench/ats-spots.json` carry the new starts.

The rule also moved Beaumont's start 50 m (its old start is a graph end too). The truck did hold
at Beaumont's old spot, so its row in `docs/bench.md` stays valid for the old spot; the spot list
says so.

### What this does not prove, and what is left

- The two game checks were short captures (15 s after a 25 s warm-up) to see the truck hold. The
  `docs/bench.md` rows for Billings and Nampa still need the normal full baseline run by whoever
  owns the baseline.
- "Road graph end" is the one thing the two failing spots share and the working spots (other
  than Beaumont) do not, and moving off it fixed both. Why Beaumont's graph end holds was not
  found; the 50 m rule covers it either way.
- Both starts are on scenery, not city streets: Billings on a rail track, Nampa on a low-poly
  road. The generator's road graph takes every Road item, so city routes can run along rail and
  far-scenery roads. An attempt to keep only drivable roads (look lanes plus header bits) changed
  all ten routes and the city set, and the "hide in UI map" bit is set on 31 % of real roads, so
  it was reverted. A filter by look lane type (`traffic_lane.road*` only) is the likely rule; it
  would change the bench set, so it is the bench owner's call.

### Rerun

```
cargo run --release -p wts-lab-ideas --example spot_probe -- <x> <z>       # map items at a position
cargo run --release -p wts-bench -- cities --generate --out-dir <scratch dir>   # city index and routes
```
