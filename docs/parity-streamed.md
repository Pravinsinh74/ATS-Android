# Streamed path against the shot path, and against stock (2026-12-05)

`ots fly` and `ots play` draw streamed sectors. `ots shot` draws a static scene. Both always
ran the same shaders (`draw.frag`, `common.glsl`). The streamed path was missing data, so the
shaders fell back to the base layer.

## What the streamed path lacked, and now has

| Missing in the streamed path | Effect in the picture | Now |
|---|---|---|
| Per-vertex extras (colour, second and third UV set) | no baked shade, no vertex alpha blends, every layered effect drew its base layer only | stored in the mesh blob (version 2) after the meshlet triangles, uploaded after the mesh's vertices, flagged per draw |
| Layer textures (`texture_mult`, `texture_iamod`, `texture_over`, `texture_oclu`, `texture_mask`, the `amod` pair) | `mult`, `iamod`, `amod`, `weight`, `over.dif.opac` and `oclu` effects looked like plain `dif` | two layer slots per streamed material, streamed and budgeted like the base texture |
| Effect kind beyond leaves, grass and plain | same | same kind as the shot path |
| `additional_ambient`, specular and shininess taken from a second code path | could drift | one `MaterialInfo` in `wts-render/src/scene.rs` builds the material record for both paths |

Both paths now go through `scene::material_info` and `MaterialInfo::settled`. A change to how
a material file is read lands in both.

The cook store format changed, so the store has a new default folder: `A:/dev/cache/wts-cook-3002`
(was `wts-cook-v3`). Re-cook with `wts-cook all`: 29 s here, 10.92 GiB (was 10.39 GiB).

## Two-path pixel comparison

Pose: `--at -95797.6,28.4,12528.6 --look -10,11 --fov 55`, 1920x1080, view step 2, no
supersampling. Shot with `--radius 2500`. Streamed with `ots fly --max-seconds 0.2 --shots`.
Compared with `ots diff`.

| Streamed build | Pixels that differ | by more than 2 | more than 8 | more than 32 |
|---|---|---|---|---|
| main `8d0673d` | 51.9% | 8.09% | 3.73% | 1.36% |
| this branch, 1024 MiB texture budget | 17.3% | 2.55% | 0.87% | 0.55% |
| this branch, `--texture-mib 1400` (no mip dropped) | 17.3% | 2.55% | 0.87% | 0.55% |

It is not zero. Each region that still differs by more than 2, with its cause:

| Region (1920x1080) | Size | Cause | How it was checked |
|---|---|---|---|
| Desert bushes along the horizon, y 320 to 410, x 0 to 1450 | most of the 0.55% over 32 | The shot path places at most 20,000 plants in its whole area and hits that cap. The streamed path caps per sector and draws them. The streamed picture is the fuller one. | `WTS_VERBOSE=1 ots shot` prints `vegetation: 20000 plants placed, cap 20000` |
| Trees (x 100 to 240, y 240 to 460 and x 1290 to 1430, y 260 to 420), signal heads, fence and wall edges, mast shadow on the road | about 1.6% in the shadow view | The sun shadow term differs by a fraction of a shadow-map texel. Surface colour and normals match there. Why the two shadow maps are offset is not found yet. Candidates: the cascade is snapped from a different origin, or the extra bushes change the caster bounds. | `WTS_DEBUG=4` (shadow) differs there; `WTS_DEBUG=2` (surface colour) and `5` (normals) do not |
| Road under the camera, x 800 to 1300, y 760 to 1080, and the roof at x 1760 to 1920, y 310 to 390 | differences of 3 to 8 levels | The shot path's file cache drops texture levels above 2048 on the long side (`Cache::texture_max`). The store keeps them, so the streamed picture samples a level the shot path does not have. | constant in both caches' code; the region is where the top level is sampled |
| Everything else | 14.8% of pixels differ by 1 or 2 levels | Not examined one by one. Same two causes at lower strength is the likely reading. | none |

## Texture budget

The layer textures raised the textures wanted at this spot from 1020 MiB to about 1230 MiB,
over the 1024 MiB budget of view step 2. The old rule then dropped the top level of every
texture, near ones included, and the picture differed on 32% of pixels by more than 2.
`mip_level` now pulls the full-size distance in first (400, 200, 100, 50 m) and drops a level
next to the camera only after that. With the new rule the 1024 MiB picture equals the
no-drop picture to the numbers above.

## Cost (under load)

Scripted run: `ots play --spot barstow --script --hidden`, 60 s, 1600x900. Every run printed
`PLAY PASS`. Other chats were using the GPU during most runs, so only one pair is clean.

| Run | Frame mean | Median | 99th percentile | GPU mean | GPU state |
|---|---|---|---|---|---|
| main `8d0673d` | 2.23 ms | 2.02 ms | 5.62 ms | 1.42 ms | idle (11% before) |
| this branch | 3.19 ms | 1.99 ms | 20.51 ms | 2.01 ms | idle at the start, another job started during the run (99% after) |
| this branch, both loaded | 79.8 ms | 70.8 ms | 146.0 ms | 66.1 ms | 100%, other jobs |
| main, both loaded | 106.4 ms | 107.0 ms | 170.8 ms | 95.0 ms | 100%, other jobs |

The median matches main (1.99 against 2.02 ms). The mean and 99th percentile of this branch
have no clean measurement: rerun both builds on an idle GPU before taking them as a result.

Memory, measured on the fly run at this spot:

- Vertex array in use: 1242 MiB before, 1528 MiB after (+286 MiB, the extras at 24 bytes a vertex).
- Scene arrays in use: 2281 MiB before, 2568 MiB after.
- Textures wanted with no level dropped: about 1020 MiB before, about 1230 MiB after. The budget holds them at 1024 MiB.
- Store on disk: 10.39 GiB before, 10.92 GiB after.

None of this is behind a flag.

## Against stock, ranked by how visible it is

Stock picture: `out/ingame/B_chase.png` (1280x720, 10:01 am). Ours: streamed, matched camera
`--at -95859.92,28.33,12559.27 --look 66.5,19.9 --fov 55`. Patch means from `ots px`, linear
luma. The streamed picture was taken while the GPU was loaded and its textures had not
settled (plants are blurred), so the leaf number is rough.

| Rank | What differs | Stock | Ours | State |
|---|---|---|---|---|
| 1 | Sunlit asphalt in front of the truck | 0.50 (sRGB 199 185 167) | 0.28 (148 139 129) | Open. Ours is 1.8 times darker and greyer. Largest area of the frame. No cause yet; start with the road effect's highlight and the sun colour at this hour. |
| 2 | Sky above the junction | 0.80 (215 233 255) | 0.43 (134 176 246) | Open. Ours is a saturated blue; stock is pale. Waits for the stock sky model (new looks are out of scope until parity). |
| 3 | Tree leaves, top left | 0.12 (76 77 58) | 0.27 (124 127 108) | Open. Ours is about twice as bright and flatter. Rough number, see above. |
| 4 | Fast food building left of the T-junction (`co_fastfood1`) | red walls and roof | white walls, grey roof | Open, narrowed. Vertex colour is neutral 0.5 on its walls and roof (`WTS_DEBUG=7`), so it is not the colour stream. Its 22 materials all have `diffuse` 1,1,1; the wall and roof materials are grey tiled textures (`*_gs_*`) with `mult` and `iamod` layers. The red has to come from which parts or look the item picks (`default`, `var1`). Next: dump the parts each variant shows. |
| 5 | Signal lamps | lit red | black | Open. Needs lamp state, not a shading fix. |
| 6 | Pink gravel bed, left | 0.38 (171 155 141) | 0.46 (192 169 157) | Open. Ours 1.2 times brighter. |
| 7 | Traffic, parked cars, the truck model | present | absent or placeholder | Other workers. |

Nothing in this list was fixed in this pass. None had a fix that was small and backed by a
public source for the math, and a guessed constant would move the picture away from stock
somewhere else.

## Defects in the after pictures (picture rule)

Streamed picture at the two-path pose (`out/ps/fly_full/B_stream.png`, not kept):

- All three signal heads are black, x 760 to 1350, y 60 to 240.
- The building at the right edge is white, x 1740 to 1920, y 310 to 470.
- The road ahead turns pale at a straight line, y 440 (listed as the stock look in `docs/defects-barstow.md`).
- The truck is a red box on a grey beam (play chase picture).
- No traffic and no parked cars.
- Tree leaves are lighter and flatter than stock, x 90 to 420, y 240 to 460 and x 1250 to 1440, y 200 to 420.
- Sky is a more saturated blue than stock.

Streamed picture at the stock pose (`out/ps/fly_m0/B_stream.png`, not kept), in addition:

- Palm and tree textures are blurred and blocky, x 0 to 230, y 270 to 650 and x 1280 to 1500, y 0 to 350. The run timed out before textures settled on a loaded GPU. Retake on an idle GPU.
- The asphalt is darker and greyer than stock over the whole lower half.

## After merging main (materials from the cooked cache)

Main now reads streamed materials from the cook store. The merge keeps that load and adds the
two layer slots to it. Checked after the merge:

- `cargo check --workspace --all-targets` passes.
- The shot picture is the same as before the merge (40 of 2,073,600 pixels differ, none by more than 13).
- The streamed run loads with 0 models, textures or materials missing from the store.
- Not checked: the streamed picture and the play frame times on the merged build. The GPU was at 97 to 100% from other chats and the run timed out before textures settled (215 frames in 30 s). Retake both on an idle GPU: the two-path numbers above should repeat.

The store must be cooked by this build (`wts-cook all`); a store from main at `wts-cook-v3`
has no vertex extras.
