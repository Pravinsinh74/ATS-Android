# Night Lighting Cost Analysis (Perf Round 1, Item 7)

Date: 2026-12-06  
Branch: `gemini/night-cost` (analysis only — no renderer changes, no timing runs)

## 1. Measured Day vs. Night Costs (`bench/perf-round-1/runs.csv`, `docs/perf-round-1.md`)

Comparing day baselines against `--time 23:00 --headlights --trailer --traffic` (ETS2: no trailer) on RTX 4090 at 1920x1080, view step 2 (medium):

| Spot | Day GPU (ms) | Night GPU (ms) | Night Delta (ms) | Day p99 (ms) | Night p99 (ms) |
|---|---|---|---|---|---|
| Barstow | 1.724 - 1.901 | 2.359 - 2.679 | +0.63 to +0.78 | 3.97 - 13.87 | 4.77 - 14.00 |
| Los Angeles | 3.691 - 3.796 | 4.252 | +0.46 to +0.56 | 5.94 - 7.42 | 11.91 |
| Oakland | 2.635 - 2.812 | 3.108 | +0.30 to +0.47 | 5.78 - 6.26 | 5.95 |
| Chicago | 1.716 - 1.725 | 2.360 | +0.64 | 6.87 - 7.03 | 6.30 |
| Dusseldorf (ETS2) | 1.688 - 3.657 | 4.249 | +0.59 to +2.56 | 5.00 - 10.27 | 13.65 |
| Duisburg (ETS2) | 5.692 - 5.749 | 6.098 | +0.35 to +0.41 | 7.65 - 8.49 | 16.34 |

Per-pass breakdown reported in `docs/perf-round-1.md`:
- **Sun shadows**: `0.15 - 0.20 ms` by day -> `0.30 - 0.35 ms` at night (~2x).
- **Mirrors**: `0.06 - 0.08 ms` by day -> `0.15 - 0.19 ms` at night (~2.5x).
- **Opaque and sky**: rises by `+0.30 to +0.40 ms` at night.
- **99th percentile frame time**: `4 - 8 ms` by day -> `5 - 16 ms` at night (LA `5.94 -> 11.91 ms`, Dusseldorf `5.00-10.27 -> 13.65 ms`, Duisburg `7.65-8.49 -> 16.34 ms`).
- **Worst frame (first frame)**: `128 - 219 ms` by day -> `378 - 600 ms` at night (item 2: sky/night panorama + star-map decoding on the main thread).

---

## 2. Where Time Goes in the Code

### A. Per-pixel 64-light + 2-headlight loop in `draw.frag` (`+0.3 to +0.4 ms` opaque, mirror cost, p99 tail)
- **`crates/wts-render/src/gpu_types.rs:232`**: `MAX_LAMPS = 64`.
- **`crates/wts-render/src/lib.rs:2217`**:
  ```rust
  let lamp_n = (vn + if day.night > 0.0 { self.map_light_n as usize } else { 0 }).min(gpu_types::MAX_LAMPS);
  ```
  By day (`day.night == 0.0` and no traffic/headlights), `F.lamp_n.x` is `0`. At night in cities or lit corridors, `maplights.rs:328` feeds up to `64` nearest street lamps + vehicle lights, saturating `F.lamp_n.x = 64`.
- **`crates/wts-render/shaders/draw.frag:237-301`**: Every shaded fragment (opaque, cut-out, and blended, in **both** the main camera pass and every mirror pass) executes:
  1. `for (int s = 0; s < 2; ++s)` for the 2 headlight spot lights (`draw.frag:237-259`).
  2. `for (uint i = 0u; i < F.lamp_n.x; ++i)` for up to 64 map/vehicle lights (`draw.frag:273-301`), computing `dot(to, to)`, `inversesqrt`, `sqrt(d2)`, two `smoothstep`s, `pow(..., spec_exp)`, and branches on `cut < 0.0` / `cut > 0.0` for **every** light even when the fragment is hundreds of metres outside the light's `range`.
- At 1920x1080 (~2.07M pixels) plus overdraw (4.5 triangles/pixel in Los Angeles, unordered opaque draws with `discard` disabling early-Z) and `768x512` mirror passes (~0.39M pixels), 64 lights/fragment means **>130M light evaluations per frame**.

### B. Sun shadows doubling at night (`0.15-0.20 ms` -> `0.30-0.35 ms`)
- **`crates/wts-app/src/daynight.rs:186-194`**: When `--time` runs, `DayNight::frame` advances `clock` and calls `r.set_daylight(Some(d))` every time 1 game-second elapses (~every 3 real frames at 20x ATS scale).
- **`crates/wts-render/src/daylight.rs:219`**: At night (`el < 0`), `light_dir = dir(az + 180.0, (-el).max(8.0))` changes every game-second as `az` advances.
- **`crates/wts-render/src/lib.rs:2308-2311`**:
  ```rust
  if sun != self.sun {
      self.sun = sun;
      self.casc_valid = 0;
  }
  ```
  Resetting `self.casc_valid = 0` every time `sun` ticks forces `plan_cascades` (`lib.rs:2433`) to mark **all 4 shadow cascades due** instead of staggering the 2 far cascades (`due = k < 2 || !stagger || self.casc_valid >> k & 1 == 0 || (self.frame_no + k) % 2 == 0`). That alone increases shadow cascade draws from 3/frame to 4/frame whenever the clock ticks, and with `--trailer --traffic` more dynamic triangles enter the cascades.
- **`crates/wts-render/shaders/draw.frag:198-199`**: `sun_shadow()` (up to 4 PCF taps + 1 grazing vegetation tap) is still evaluated whenever `dot(n, L) > 0.0`, even when `F.sun_color.rgb` is near zero at night.

### C. Mirrors doubling at night (`0.06-0.08 ms` -> `0.15-0.19 ms`)
- Mirror views (`crates/wts-render/src/lib.rs`, `draw.frag`) run the same `draw.frag` fragment shader as the main camera, including the full 64-light + 2-headlight loop on every mirror fragment (`~0.39 M` mirror pixels on the `768x512` sheet), plus extra geometry from `--trailer` and `--traffic`.

---

## 3. Proposed Fixes (Ordered by Impact / Simplicity)

### 1. Screen-space tiled light culling (compute pass before opaque) — largest win on opaque + p99
- **Change**: Partition the screen into 16x16 px tiles (120x68 = 8,160 tiles at 1920x1080) and run a lightweight compute shader that tests the `<= 64` active lights (`F.lamp_pos[0..F.lamp_n.x]`, bounding spheres `(pos, range)`) against each tile's frustum/min-max depth (or AABB from the Hi-Z / depth prepass once present, or frustum pyramid alone). Store a compact per-tile light index list (e.g. `u16`/`u32` indices, typically 0-6 lights per tile instead of 64).
- **Shader change**: `draw.frag:273` loops only over the tile's active lights instead of `0..F.lamp_n.x`.
- **Expected saving**: Cuts per-pixel light evaluations by **~10x-20x** (most pixels see 0-4 street lamps, not 64), reclaiming almost all of the `+0.30 to +0.40 ms` opaque night cost and reducing the p99 variance (`5-16 ms` -> near day `4-8 ms`).

### 2. Skip / simplify sun shadows when sun/moon contribution is negligible + stop invalidating `casc_valid` on tiny direction steps
- **Change 1 (`lib.rs:2308`)**: Only set `self.casc_valid = 0` when `sun.dot(self.sun)` changes by more than an angular threshold (e.g. `0.5 deg`, or ~2 game minutes) rather than every single game-second (`1/3600` hour), preserving cascade staggering during `--time` runs.
- **Change 2 (`lib.rs` / `draw.frag:198`)**: When `max(F.sun_color.rgb)` is below a small threshold (deep night where direct sun/moon diffuse is effectively zero), skip rendering the shadow cascade pass (`cascade_mask = 0`) and skip `sun_shadow()` in `draw.frag` (`if (max(F.sun_color.r, max(F.sun_color.g, F.sun_color.b)) > 0.002)`).
- **Expected saving**: Eliminates the `0.30 - 0.35 ms` sun shadow pass at night (and restores staggering at dawn/dusk).

### 3. Skip or cap map lights inside mirror views (`draw.frag:273`)
- **Change**: In `draw.frag`, when `pc.bucket >= MIRROR_BUCKET`, skip the 64-light loop (or cap to e.g. the 8 nearest lights / vehicle headlights + ambient `lamp_fill`), since mirrors are small, low-res (`768x512` shared across views), and primarily show vehicle headlights + `lamp_fill` + emissives (`MAT_LIGHT` / `MAT_GLOW`).
- **Expected saving**: Cuts night mirror pass cost by ~50% (`0.15-0.19 ms` -> `~0.08-0.10 ms`).

### 4. Cheap CPU/shader micro-optimizations (orthogonal)
- **Opaque depth pre-pass / remove `discard` on opaque**: Already tracked in item 3 (`ots-lafrag`); eliminates wasted 64-light shading on occluded pixels.
- **Precompute `inv_range2` / `cut` in `lamp_pos`/`lamp_amb`**: Avoids per-pixel `sqrt(d2)` when `d2 >= r2` (already skipped) and lets `smoothstep` use `d2` or precomputed reciprocals.
