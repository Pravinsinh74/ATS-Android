# Picture defects at the Barstow spot (2026-12-05)

Reported on main at `b3add4d` in `chase.png` of
`ots play --spot barstow --script --hidden --deadline 200 --shots <dir>`.
Three are fixed, one was the stock look, and three smaller ones are written down with what
is known.

## How each was checked

- Our pictures: `ots shot` stills at fixed poses (the chase pose
  `--at "-95797.6,28.4,12528.6" --look "-10,11"`, top views from 45 m and 95 m), the
  renderer's debug views (`WTS_DEBUG` 2, 3, 7, 8, 10), and `chase.png` from the scripted play.
- Stock: one in-game chase picture from the junction looking north-west along the through
  road, taken with `rw-run launch --bridge --preview usa --start ... --press cam2@50 --shot`
  in its own home under `run/`, plus the two older pictures in `out/ingame/`.
- None of the defects is a regression from the 2026-12-05 merges. Defects 1, 2 and 4 are in
  the older `ots shot` path too, and defect 3 is a gap the streamed path has had since the
  shading work, so no bisect was run.

## 1. Sky-colored area on the ground at the right: fixed

- Where: before, a blue band about 5 m wide ran from the middle right of the chase picture
  to the bottom right corner, with the signal mast base standing in it.
- Cause: the T-junction prefab `2k00q` has three corners. The one on its straight east edge
  has no model token, only a variant (`2m`) and a look (`fire`). `prefab_corners` skipped
  every corner without a model token, so the sidewalk strip along that edge was never built
  and the clear color showed.
- Stock shows a 2 m sidewalk with a red kerb there, and the mast stands on it.
- Fix (`crates/wts-world/src/sidewalk.rs`, `listed_corner`): a corner with a variant but no
  model takes the first model in the prefab definition's `corner<node>` list that has that
  variant and look. For this corner the list is `sh501, kb50, sw50` and the pick is `sw50`.
  This is our own rule, checked against the stock picture at this junction only.
- After: sidewalk and red kerb along the whole east edge, mast base on the sidewalk, no blue.
- Left over: a blue triangle about 1 m across at the junction's west corner, seen only from
  above (top view from 95 m, near the yellow grass patch). Cause not looked into.

## 2. Road turns pale beyond a straight line about 60 m ahead: stock look, no change

- The road beyond the junction (`us_tmpl321`) has the template look `asph_con`, which uses
  `/material/road/road_template/us/asphalt_concrete.tobj`. The near road (`us_tmpla33`) has
  the look `asp_gr_drk`. The straight line is the end of the junction prefab.
- The stock picture shows the same pale concrete road beyond the same line.
- Not measured: whether our concrete is brighter than stock. That belongs to the side by side
  color check, not to this list.

## 3. Hard horizontal line through the trees: fixed

- Where: before, every tree in the chase picture was darker above the horizon row and
  lighter below it. `ots shot` at the same pose did not show it.
- Cause: the streamed path (`fly`, `play`) drew every material as plain `dif`. Leaves missed
  the leaves formula, and the two-sided normal flip then darkened every leaf seen from below.
- Fix (`crates/wts-render/src/shared.rs`, `scene.rs`, `crates/wts-app/src/fly.rs`): streamed
  materials carry the effect kind (leaves, grass, plain), the leaves mask texture, and the
  ambient, specular and shininess attributes (`SharedShading`).
- After: trees are evenly lit top to bottom in `chase.png`.
- Still missing in the streamed path: the other texture layers (`mult`, `iamod`, `over`,
  `oclu`) and the extra vertex data they need. The shot path has them.

## 4a. White specks on the parking lot: fixed

- Where: before, white and yellow dashes covered bands of the lot right of the sidewalk, in
  rows where the stall lines are.
- Cause: curve definitions list start and end parts per variation, as
  `start_part[0]: "start1 | start2 | start3 | start4"`. The code read each line as one part
  name, so no start or end part counted as named and all of them, for all 15 variations of
  `wa_stencil_keepclear_used` and all 7 of `parking_motel_curve`, were drawn in every copy.
  The copy length was also measured over every variation in the file.
- Fix (`crates/wts-world/src/items.rs`): `start_part[i]` and `end_part[i]` are lists that
  belong to `variation[i]`. The first copy shows one start part of its own variation, the
  last copy one end part, picked by the item's seed. A copy is as long as the parts its own
  variation can show. `BUILDER_VERSION` is now 4 so cached sectors are rebuilt.
- After: the lot shows thin white stall lines, wheel stops and the two blue wheelchair
  stencils. No specks in the chase picture or the top view.
- Not checked against stock: which of a variation's start parts the game picks (we pick by
  seed), and how worn the lines look. The stock picture shows the stall lines fainter.
- Seen while testing: measuring a copy over the centre parts alone closed the wooden fence
  box at the lot's north-west corner, as stock has it, but it also laid four large driveway
  slabs on the road. It was not kept. The fence box is still open with a gate, crates and
  two hedge columns showing, where stock has a closed fence and one long hedge. One small
  slab of `us_sidewalk_driveway_curve` still lies on the road by the kerb.

## 4b. White building left of the T-junction: cause unknown

- `/model/building/shop/co_fastfood1.pmd`, look `default`, variant `var1`, at
  -95760.8, 23.9, 12482.8. Stock shows red walls and a red roof. Ours is white.
- Known: with lighting off (`WTS_DEBUG=2`) the walls and roof are still white and grey, so
  the base texture `co_dircks.tobj` holds no red. The material's `diffuse` is applied. The
  effect is `eut2.building.lvcol.day`. The far model has 11 baked diffuse textures.
- A fix needs: where the red comes from. Candidates are the vertex color stream of the
  `lvcol` effect and a part or look choice tied to `var1`. Check with `WTS_DEBUG=7` on this
  building and a dump of its looks and variants.
- 2026-12-05, later: `WTS_DEBUG=7` shows neutral vertex colour (0.5) on the walls and roof, so the
  colour stream is ruled out. What is left is the part or look choice. See `docs/parity-streamed.md`.

## 4c. Faded lane markings: not measured

- In the after pictures the lane lines are close to white. Stock paint looks a little
  whiter and sharper. No cause was looked for. It belongs to the side by side color check.

## Other defects in the after chase picture

- All three signal heads are black. Stock shows lit red and green lamps.
- No traffic and no parked cars. Stock has both.
- The truck is a placeholder box.

## Frame times (scripted play, 60 s, exclusive GPU, under load)

| build | mean | 99th percentile | worst | GPU mean | result |
|---|---|---|---|---|---|
| main `b3add4d`, before | 2.19 ms | 4.72 ms | 19.85 ms | 1.423 ms | PLAY PASS |
| fixes, before merging main | 2.04 ms | 4.45 ms | 9.87 ms | 1.299 ms | PLAY PASS |
| fixes with main `94f58d3` merged | 2.12 ms | 4.64 ms | 32.10 ms | 1.376 ms | PLAY PASS |

Each "after" row is the second run after the sector cache was rebuilt. The 32 ms worst frame
is one frame in a single run and was not repeated.
