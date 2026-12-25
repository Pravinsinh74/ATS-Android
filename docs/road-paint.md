# Road paint and decals

2026-12-06, worker `ots-roadpaint`, branch `ots-roadpaint`.

## Cause

Road paint lies in the plane of the road under it. Two kinds of materials carry it (counted from
the `.mat` files under `/material/road`): `eut2.dif.decal.over` (blended; arrows, cracks, dirt,
stripes) and `eut2.dif.a.decal` / `eut2.dif.a.decal.over` (alpha-tested; `lines`, `lines1`,
`road_lines`). Before, only the blended pass had a depth bias, and it was 4 units of a float
depth buffer, about 5e-7 of the distance: far below the noise of two meshes in one plane. The
alpha-tested paint had no bias at all. So depth tied and the draw order won. The order comes from
the cull shader's atomic append, which follows the load order of sectors and of GPU threads.
Debug view 15 (`WTS_DEBUG=15`, pass colors) showed the paint of the Los Angeles median as
speckled green (blended, losing the depth test in a noisy pattern).

## Fix

The `decal` flavor of SCS Blender Tools and the supported-shaders wiki page means "drawn after
opaque geometry in the same spot" (`docs/materials.md` section 4); the game's depth offset is not
public. Any effect with `decal` in its name (blended or alpha-tested, and `decalshadow`) gets
`MAT_DECAL`. The vertex stage (`view_clip_mat` in `common.glsl`, classic and mesh path) moves such a vertex
toward the eye by 6e-4 of its distance: 1.2 cm at 20 m, 6 cm at 100 m. Depth moves, the screen
position does not, shading uses the true position. Camera views only (no shadow or mirror
change). The pre-pass and the cut-out pass use the same shader, so the "equal" test holds. No
extra pass, no per-frame work. The old pipeline bias of the blended pass is unchanged.

## Result (Los Angeles, `--stand -103470.9,17331.3,188.6`, `--cam 14,0,5,60` and `9,150,2.2,70`)

Pixels differing between two runs, camera 1 / camera 2 (differences over 2 levels):

| | camera 1 | camera 2 |
|---|---|---|
| before (two runs) | 9,046 (3,472) | 8,382 (623) |
| bias 4096 units only (an earlier try) | 165 (76) | 550 (550) |
| after, vertex pull (two runs) | 451 (399) | 7,898 (72) |

What is left: camera 1 differs in rows 298 to 352 (poles, fences, far parking lines at about 100 m
and grazing angle: edges of opaque coplanar surfaces, not decals; the old doc lists those);
camera 2 is 7,898 pixels by 1 to 2 levels (texture mips) and 72 above 2. Barstow stand
(`-95850.9,12557.4,64.5`): old build against itself 210 / 265 pixels, old against new 737 / 1,299
(106 / 192 above 2), the paint only.

## Not covered

- Two blended decals in one plane (a stripe over a dirt strip, the bike lane over a crack): both
  are pulled the same, the blend order is still the append order. The game orders them by a
  `queue_bias` of the effect preset that the `.mat` files do not carry. A deterministic order
  needs a sort key per material kind; not done.
- Opaque coplanar surfaces (curb against sidewalk, fence panels, prefab ground against terrain)
  keep the tie: they are not decals. Same risk class: signs and wall decals use the same
  `decal` flag and are covered; `eut2.dif.over` terrain layers without `decal` are not.
- Mirror views and the sun shadow keep the unpulled position.
- Parking lot lines at over 150 m were not looked at one by one.
