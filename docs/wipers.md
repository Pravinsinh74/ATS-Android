# Windshield rain droplets and animated wipers (`--weather rain`, `P`)

Added 2026-12-06 on `gemini/wipers` (branched from `gemini/weather`). Renders animated exterior and interior wipers plus windshield rain droplets that are wiped clean along each blade's swept arc in `ots play --weather rain` (or whenever wipers are cycled manually). Default clear weather draws zero droplets and leaves dry-weather runs unchanged.

## Controls & usage

```
ots play --spot barstow --weather rain
ots play --spot barstow --weather rain --orbit 180 --script --seconds 11 --shots run/wipers-orbit
```

- `--weather rain` automatically starts wipers in mode 2 (slow continuous sweep).
- `P` cycles wiper modes: `off -> intermittent (2.0 s sweep, 2.0 s pause) -> slow (2.0 s) -> fast (1.0 s) -> off` (finishing any in-progress sweep back to the parked rest pose). Space is the parking brake.

## Code

- `crates/wts-render/src/glass_drops.rs`: `MAX_GLASS_DROPS` (`1024`) and 64-byte `#[repr(C)]` `GlassDrop` instance struct.
- `crates/wts-render/shaders/glass_drops.vert`, `glass_drops.frag`: curved glass-tangent droplet quads sampling the 4x4 `blobs_rain.tobj` atlas with Fresnel/refraction/specular shading and a thin meniscus rim, rendered inside the camera pass after `rain` and before `flares` so interior wiper blades and A-pillars naturally depth-occlude droplets.
- `crates/wts-render/shaders/common.glsl`, `crates/wts-render/src/lib.rs`: `GlassDrops` storage buffer at descriptor `binding = 13` (moving the variable `textures[]` array to `binding = 14`), `glass_drops` alpha-blended pipeline, and `set_glass_drops`.
- `crates/wts-app/src/wipers.rs`: `WiperState`, `ExteriorWipers`, `DropSim` (fixed 1024-slot pool, zero per-frame heap allocation), `Wipers`, and unit tests.
- `crates/wts-app/src/cab_anim.rs`, `truck_model.rs`, `weather.rs`, `play.rs`: `Source::Wiper` (`wiper_anim.pma`), `Source::WiperStick`, `Cab::bone_index` / `Cab::bone_truck_pose`, loading `wiper_model`, and per-frame hooks (`wipers hook`).

## Game assets & public sources

Public sources cited in `crates/wts-app/src/wipers.rs`:
- **SCS Modding Wiki**: `accessory_cabin_data`, `accessory_interior_data`, `glass_pane_data`, `wiper_data`, `core_interior_glass_config`.
- **SCS Blender Tools**: `eut2.glassdrops.rain.rfx` (`material/environment/blobs_rain.mat`).

| Asset | Purpose | Data read |
|---|---|---|
| `def/vehicle/truck/kenworth.w900/cabin/s72.sii` | Exterior wipers | `wiper_model` (`wipers.pmd`), `wiper_anim` (`wipers_anim.pma`), `look` |
| `def/vehicle/truck/kenworth.w900/interior/s72_splendor_gray.sii` (`animations.sui`, `glass.sui`) | Interior timings & pane geometry | `wiper_duration_and_delay[]`, `front_glass` `glass_pane_data` (`locator`, `size`, `edge_angle`), `wiper_data` (`center_bone`, `length`) |
| `def/vehicle/interior_glass_config_rain.sii` | Drop lifetime, fade, distortion | `core_interior_glass_config` |
| `material/environment/blobs_rain.mat`, `material/environment/blobs_rain.tobj` | Raindrop shading & atlas | `distortion_strength`, `128x128` `Bgra8` 4x4 atlas (`R/G` tangent perturbation centered near `0.39`, `A` peak `164/255`) |

## Verification

- `cargo test --release -p wts-render`: 17 passed, 0 failed (includes `glass_drops::tests::glass_drop_matches_std430`).
- `cargo test --release -p wts-app wipers`: 3 passed, 0 failed (`parses_sii_timings_and_glass_panes`, `swept_blade_clears_only_drops_under_arc`, `wiper_mode_cycle_and_park_round_trip`).
- `cargo check --workspace --all-targets`: clean (0 warnings in touched crates).
- `just drive-check "--vsync"` (on merged `67870de`): `PLAY PASS` (`60.0 s, 8624 frames`, `0` missing sectors, `0` missing models, `0` missing textures, `0` missing materials).
- Visual rain capture (`ots play --spot barstow --weather rain --orbit 180 --script --seconds 11 --shots run/wipers-orbit --hidden --mute --vsync`):
  - Previews in `A:/dev/wts-parity/gemini-wipers/`: `after-interior-1280.jpg`, `after-front-1280.jpg`, `after-front-brake-1280.jpg`.
  - Defects observed: droplets read faintly against bright upper-windshield clouds (`x ~ 350..1150, y ~ 150..240`) and slightly gray-opaque at larger radii over dark right-side foliage (`x ~ 950..1240, y ~ 300..550`); `after-front-1280.jpg` caught exterior wipers in their `t = 0.1 s` parked rest pose (mid-sweep exterior shot was not captured separately); right interior blade tip reaches near the right viewport border (`x ~ 1150..1280, y ~ 290..460`).

## Open gaps

- Only front windshield panes are simulated (`is_front_windshield`: `front_glass`, `frnt_glass*`, `f_glasspane`); side glass panes are not populated with drops.
- Night rain check (`freightliner.cascadia2019 --spot barstow --weather rain --time 23:00 --headlights --script --seconds 12`):
  - Previews in `A:/dev/wts-parity/gemini-wipers-all-trucks/`: `chase.jpg`, `interior.jpg`, `chase-brake.jpg`.
  - Both interior wiper blades animate mid-sweep and droplets appear on the windshield over the headlight-lit road (`x ~ 500..1050, y ~ 430..610`).
  - Defects: droplets against the dark upper night sky (`y ~ 150..420`) are nearly invisible without streetlight/headlight backlighting; lower-right droplets (`x ~ 720..920, y ~ 460..580`) read as faint dark spots; `chase-brake.jpg` was captured from the interior camera after the truck stopped at `t = 5.0 s` (`PLAY FAIL: the truck moved only 2 m` in the 12 s script).
  - Note: `ots play --truck peterbilt.389` fails on launch with `no wheel locator set with 3 axles` (unrelated to wipers).
- `scan_all_trucks_wipers` (`#[ignore]` integration test) verified all 19 ATS + 26 ETS2 trucks (`ext_ok=true`, `front_panes >= 1`, `2` on `peterbilt.389`, `timings = 3`, `miss_bones = []`). No stock rain interior screenshot comparison or quiet-PC GPU frame-time diff was run.
