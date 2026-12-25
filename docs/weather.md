# Rain and wet roads (`--weather rain`)

Added 2026-12-06 behind `ots play --weather rain` (and `ots parity --weather rain`). Default remains `clear`, leaving dry-weather frames unchanged.

## How to use it

```
ots play --spot barstow --weather rain
ots play --spot barstow --weather rain --time 22:00 --headlights
```

Code:
- `crates/wts-render/src/weather.rs`: `RainConfig` (`def/game_data.sii`), `BadWeather` (`def/climate/default/bad.sii`), `WeatherState`.
- `crates/wts-render/src/daylight.rs`: `Climate::load_file`, `Daylight::at_variant`.
- `crates/wts-render/shaders/rain.vert`, `rain.frag`: tiled camera-relative falling rain streaks sampling `material/environment/rain.tobj`.
- `crates/wts-render/shaders/draw.frag`, `common.glsl`: wet-surface darkening, specular boost, Fresnel sky reflection, overcast sky, and reduced sun-shadow contrast.
- `crates/wts-app/src/weather.rs`: `--weather clear|rain` CLI parsing, start-up rain texture upload, and per-frame state update (zero per-frame heap allocation).

## What is read from the game's files

| Thing | File | Keys |
|---|---|---|
| Overcast/rain sun profiles | `def/climate/default/bad.sii` | `ambient`, `diffuse`, `specular`, `fog_color`, `fog_color2`, `fog_offset`, `fog_density`, `sky_color`, `rain_intensity`, `rain_max_wetness`, `sun_shadow_strength`, `min_scale`, `max_scale`, `target_gray` |
| Wet reflection & specular strengths | `def/game_data.sii` | `rain_cube_strength`, `rain_planar_strength`, `rain_specular_strength` |
| Rain streak texture | `material/environment/rain.tobj` | Base texture of `material/environment/rain.mat` |

`BadWeather` picks the daytime-rain variant (`rain_intensity >= 0.5`, `rain_max_wetness >= 0.6`, highest `ambient + diffuse` luminance — variant 8 in stock `bad.sii`, `rain_intensity` 0.61, `rain_max_wetness` 0.70 scaled to 0.81) rather than the near-dark storm variant 9, matching the stock `g_set_weather 1 f` Barstow daytime capture.

## Stock comparison (Barstow, 13:00, `g_set_weather 1 f`)

Reference stock capture: `A:/dev/wts-parity/gemini-weather/stock/barstow.game.png` (`g_bad_weather_factor 1`, `g_set_weather 1 f`, 30 s settle).

| Pass | dE all | sky | road | terrain | vegetation | buildings | dL | stops | edges missing % | edges extra % |
|---|---|---|---|---|---|---|---|---|---|---|
| Variant 9 (before polish) | 21.2 | 16.1 | 23.7 | 24.5 | 14.1 | 8.6 | -17.6 | -1.37 | 19 | 27 |
| Variant 8 (after polish) | 18.0 | 16.9 | 8.5 | 11.0 | 16.4 | 20.1 | +11.5 | +0.82 | 7 | 22 |

Pictures kept outside the repo in `A:/dev/wts-parity/gemini-weather/`:
- `stock/barstow.game.png`, `stock/barstow.side.png` (and `.jpg` previews)
- `day-rain-after/chase.png`, `day-rain-after/interior.png`, `day-rain-after/chase-brake.png`
- `night-rain-after/chase.png`, `night-rain-after/interior.png`, `night-rain-after/chase-brake.png`

## Verification and performance

- `cargo check --workspace --all-targets`: clean (0 warnings in touched crates).
- `cargo test --release -p wts-render`: 13 passed, 0 failed (`sizes_match_std430`, `default_weather_is_inert`, `picks_rainiest_variant_from_profiles`).
- `just drive-check` (clear default): `PLAY PASS` (mean 2.13 ms, median 2.01 ms, 0 missing assets).
- `ots play --spot barstow --weather rain --script --hidden --mute`: `PLAY PASS` (day: mean 4.72 ms, GPU 3.355 ms; night 22:00 `--headlights`: mean 5.97 ms, GPU 4.470 ms; shared GPU).
- Back-to-back 15 s `--fixed-step` timing pair in one GPU queue job (shared GPU): clear GPU mean 4.770 ms (blended 0.061 ms) vs rain GPU mean 3.415 ms (blended 0.045 ms); run-to-run GPU sharing variance exceeds the rain-pass cost.

## Open gaps

- No windshield rain drops (`blobs_rain.mat`) or animated wipers (`wiper_model` is skipped by `truck_model.rs`).
- Overcast sky uses procedural noise rather than `bad.sii` skybox/cloud textures (`sky dE` 16.9).
- Wet road puddles use procedural world-XZ noise rather than road-surface specular/puddle masks, and `--weather rain` does not alter tire friction (`wts-drive` left untouched).
