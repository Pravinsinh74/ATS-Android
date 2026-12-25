# Colour passes at Los Angeles: what was tried, what stayed (2026-12-06)

Worker `ots-lafrag`, branch `claude/ots-lafrag-89031a`. Follows the ranked list of
`perf-round-1.md` (item 3, the opaque pass, and the blended rise in cities).

## Method and its limits

- RTX 4090, 1920x1080, view step 2, `ots play --city los_angeles --script --hidden --mute
  --seconds 20`, mean GPU ms per frame from the "GPU parts a frame" line.
- One build, six settings of the measuring switch `WTS_AB`, run one after another and then all
  again, inside one `spira-tool heavy --gpu --exclusive-gpu` job. Two rounds, not three.
- 20 s runs, not the 60 s of round 1, so the numbers are lower than round 1's (the truck is still
  near its start) and the script prints PLAY FAIL ("moved only 95 m"); that is the short run, not
  the renderer.
- Los Angeles by day only. Barstow and the night frame were not timed: the rule that workers
  never pass `--exclusive-gpu` landed while the second job waited, and the job was withdrawn.
  The commands are under "Owed".

## Result (GPU ms per frame, Los Angeles, day; round 1 / round 2)

| Setting | Opaque and sky | Blended | Mirrors | All | Camera draws |
|---|---|---|---|---|---|
| Before (`WTS_AB=17`) | 2.304 / 2.327 | 0.469 / 0.469 | 0.072 / 0.073 | 3.190 / 3.220 | 29,599 |
| Night-light quads left out by day (`WTS_AB=16`) | 2.304 / 2.299 | 0.414 / 0.414 | 0.072 / 0.072 | 3.133 / 3.128 | 28,868 |
| The same, and the opaque shader without discard, early depth (`WTS_AB=0`, kept) | 2.255 / 2.246 | 0.416 / 0.415 | 0.051 / 0.051 | 3.068 / 3.056 | 28,862 |
| Test: opaque in two halves, nearer than 150 m first | 3.515 / 3.516 | 0.414 / 0.415 | 0.048 / 0.048 | 4.321 / 4.324 | - |
| Test: meshlet cone culling, cooked axis | 2.250 / 2.239 | 0.412 / 0.409 | 0.051 / 0.051 | 3.058 / 3.042 | 28,868 |
| Test: meshlet cone culling, axis flipped | 2.249 / 2.238 | 0.411 / 0.409 | 0.051 / 0.051 | 3.056 / 3.043 | 28,867 |

Culling stayed at 0.174 to 0.177 ms and sun shadows at 0.168 to 0.173 in every run.

Kept: 3.19 to 3.22 ms becomes 3.06 to 3.07, a cut of 0.12 to 0.16 ms (4 to 5%).

## What each change is

1. **Night-light quads by day.** `light.tex` and `lightmap.night` materials are blended quads
   whose alpha is the texture times the night factor. By day the factor is 0 and every pixel was
   shaded and then thrown away. The culling pass now leaves these draws out when the factor is
   under 0.02 (the shader's own cut), and the shader leaves for these materials before the
   lighting. About 730 of 29,600 camera draws; blended 0.469 to 0.414 ms. The review expected
   most of the blended rise in cities to be these quads; it is 0.055 of about 0.35 ms. The rest
   is still unexplained (decals, glass and sign text are the other blended kinds).
2. **Opaque shader without discard.** The two discards that could run in the opaque variant are
   for vehicle glass and night-light quads, neither of which is ever opaque (glass is blended or
   cut-out by its effect name, night lights are forced to blended in `scene.rs`). They are now
   compiled out of the opaque pass, which also declares early fragment tests. Opaque 2.30 to 2.33
   becomes 2.25, mirrors 0.072 becomes 0.051.
3. **Near-first halves (parked).** One threshold at 150 m, far draws in the second half of the
   opaque bucket and drawn by a second indirect call. Opaque went from 2.25 to 3.52 ms. The cause
   was not isolated: the run that would have told the order apart from the second call (threshold
   at 0 and at infinity) was in the withdrawn job. Code in commit 7162f81.
4. **Meshlet cone culling (parked).** No time either way (2.24 to 2.25 against 2.25) and the
   picture changes with either sign of the axis: Los Angeles by day 10,649 pixels (cooked axis)
   and 9,403 (flipped), largest difference 186 and 197 of 255. Code in commit 7162f81.
5. **Cut-out depth pre-pass.** Not measured: it was in the withdrawn job, and its shader is not
   fixed on main yet (it discards sign pixels, has no plant fade).

The opaque pass is not bound by shading: three ways of shading fewer pixels moved it by 0.05 ms
at most. That points at geometry (9.4 M triangles through the mesh stages), which is the ledger's
cluster LOD and two-phase Hi-Z rows, not at fragment work. A half-resolution run would confirm it
and is owed.

## Picture check

`ots parity --ours-only` stills (static scene, 3840x2160 down to 1920x1080) at a Los Angeles
street and the Barstow junction, 1:00 pm and 10:00 pm, `ots diff` against the old build:

| Pose | Old against old again | Old against kept |
|---|---|---|
| Los Angeles, day | 0 pixels | 0 pixels |
| Barstow, day | 4 pixels, by 1 | 1 pixel, by 1 |
| Los Angeles, night | 39,145 pixels, largest 9 | 4,384 pixels, largest 7 |
| Barstow, night | 1,765 pixels, largest 26 at 470,364 | 1,422 pixels, largest 26 at 470,364 |

By day the picture is the same. At night the old build does not repeat itself (blended draws
come out of the culling pass in a different order each frame and night-light quads overlap), and
the kept build differs from it by less than the old build differs from itself. That shows no
change larger than the noise; it does not show zero. An ordered-culling still (`cull_ordered`)
would.

Limits of the stills: the Los Angeles pose is a street of houses with few night-light quads in
view, and `ots parity` draws no map lights or flares.

## Owed (for the coordinator's quiet window)

One build of this branch; `WTS_AB=17` is the old path, unset is the new one.

- Barstow, day: `WTS_AB=17`, `WTS_AB=16`, unset, alternating:
  `ots play --spot barstow --script --hidden --mute --view 2 --size 1920x1080`
- Night, Los Angeles and Barstow: the same with `--time 22:00`, `WTS_AB=17` against unset. This
  times the early exit for night-light quads, which by day never runs.
- Half resolution at Los Angeles (`--size 960x540`, unset): how much of the opaque pass is shading.
- Then delete `WTS_AB`, `draw_old.frag` and the `WTS_OLD` blocks of `draw.frag`.
