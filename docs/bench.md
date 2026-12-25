# Real-game frame-time baseline (ATS)

Written by `wts-baseline report`; do not edit by hand. Every number here is measured.

## Method and what the numbers are

- The game runs through Roadwright's `rw-run` (preview of the stock map, `--start` on a road, hidden desktop, muted, its own home). The truck stands still; the view is the chase camera (bridge button `cam2`).
- Time source: the `rw-bridge` telemetry frame counter, polled about 10,000 times a second and stamped with the tool's own clock. That counter steps once per 1/60 s of game time, not once per rendered frame. With `t_locked_fps 1000` each rendered frame is exactly 1/1000 s of game time, so one step is exactly 16.67 rendered frames.
- So **Mean ms and Mean fps are exact** (capture time / rendered frames), while **p50, p95, p99 and Max are of 16.67-frame block averages**, not of single frames. A single slow frame is diluted inside its block. **Worst block ms** is the whole time of the slowest block: no single frame took longer than that.
- Not a per-frame log. The present-level tool for that (PresentMon 2.3.0, already on this PC) fails without an elevated shell (`failed to start trace session: access denied`), and the game has no per-frame log of its own. The bridge counter is per frame only with `t_locked_fps 60`, which also caps the game at 60 fps (measured 59.8).
- Uncapped: `r_vsync 0`, `t_limit_fps 1000`, `t_limit_fps_inactive 1000` and the lock at 1000, all far above the rates measured. Side effect of the lock: game time runs slower than the clock (rate / 1000), so traffic and animation move in slow motion.
- Load s: from the game process start (`rw-run`'s pid line) to the first telemetry frame with the truck placed, state polled every 0.1 s. Every launch was a warm start (the game had already run on this PC the same day, files in the OS cache).
- Heading: 0 north (-Z), 90 east (+X). Positions are world metres (x east, y up, z south).

## Main table: the game's automatic settings, 1920x1080

| Spot | Position (x, y, z) | Heading | Load s | Secs | Frames | Mean ms | Mean fps | p50 ms | p95 ms | p99 ms | Max ms | Worst block ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| I-15 east of Barstow, CA (open desert) (`desert_i15`) | -91561.2, 22.3, 10763.9 | 85.4 | 26.0 | 35.0 | 15767 | 2.219 | 450.6 | 2.132 | 2.908 | 3.487 | 4.925 | 82.08 |
| Truckee, CA (Sierra Nevada forest) (`truckee`) | -106059.7, 68.2, -16139.2 | 111.8 | 30.8 | 35.0 | 5217 | 6.701 | 149.2 | 6.321 | 10.113 | 11.965 | 14.138 | 235.64 |
| Barstow, CA downtown T-junction (`barstow`) | -95851.8, 23.3, 12555.4 | 64.5 | 25.7 | 35.0 | 10000 | 3.496 | 286.1 | 3.250 | 4.894 | 6.505 | 8.830 | 147.17 |
| chicago city centre (bench/cities rank 1) (`chicago`) | 34121.6, 13.1, -18011.3 | 180.0 | 24.9 | 35.0 | 13950 | 2.508 | 398.8 | 2.473 | 2.950 | 3.259 | 3.489 | 58.15 |
| san_francisc city centre (bench/cities rank 2) (`san_francisc`) | -114487.2, 6.4, -10018.0 | 133.1 | 27.1 | 35.0 | 13967 | 2.504 | 399.3 | 2.439 | 3.042 | 3.517 | 3.967 | 66.12 |
| waco city centre (bench/cities rank 3) (`waco`) | -6035.6, 18.3, 41977.9 | 117.3 | 28.5 | 35.0 | 10983 | 3.186 | 313.9 | 3.108 | 3.783 | 4.611 | 6.267 | 104.45 |
| springfield city centre (bench/cities rank 4) (`springfield`) | 13905.8, 29.7, 9948.7 | 85.2 | 27.3 | 35.0 | 11300 | 3.096 | 323.0 | 2.942 | 4.213 | 5.519 | 7.936 | 132.26 |
| los_angeles city centre (bench/cities rank 5) (`los_angeles`) | -101968.8, 8.0, 17996.0 | 319.2 | 36.0 | 35.0 | 5917 | 5.913 | 169.1 | 5.082 | 10.118 | 20.544 | 22.835 | 380.58 |
| redding city centre (bench/cities rank 6) (`redding`) | -109963.6, 16.5, -25959.1 | 269.8 | 28.8 | 35.0 | 5850 | 5.977 | 167.3 | 5.799 | 7.700 | 8.704 | 9.346 | 155.78 |
| beaumont city centre (bench/cities rank 7) (`beaumont`) | 9977.8, 6.1, 49984.5 | 339.9 | 32.9 | 35.0 | 10517 | 3.328 | 300.5 | 3.103 | 4.884 | 6.426 | 7.729 | 128.82 |
| new_orleans city centre (bench/cities rank 8) (`new_orleans`) | 29974.6, 7.0, 49997.9 | 266.2 | 30.1 | 34.9 | 7133 | 4.893 | 204.4 | 4.645 | 6.914 | 8.046 | 10.778 | 179.64 |

Polled once per 102 us on average: each block time is good to that, which is under 1 % of a block.

Notes:

- `billings` and `nampa` (ranks 9 and 10 of `bench/cities/index.json`) are not measured: the truck fell through the map at both starts, also 2 m higher. No map DLC was missing (the minimap named Billings).
- `desert_i15` and `truckee` are two extra road spots outside the city set (open desert, mountain forest).
- Weather is the game's own and differs between launches (Los Angeles was clear in one launch and overcast in another), so expect some run-to-run spread; each spot was measured once.
- Redding and Beaumont: the truck ended 2.1 m and 1.3 m from the start; everywhere else within 0.3 m.

Settings:

- GPU: NVIDIA GeForce RTX 4090 (24 GB), driver 621.24 (Windows driver 32.0.16.2124), renderer dx11
- CPU: AMD Ryzen 9 9950X3D2 16-core, 254 GB RAM, Windows 11 Pro 10.0.26300
- Display: primary 3840x2160 at 60 Hz; the game window is 1920x1080 on a hidden desktop, not fullscreen
- Game: American Truck Simulator, stock `usa` map with the owner's map DLCs, started by rw-run at Normal priority, through `spira-tool heavy --game --exclusive-gpu` (no other GPU or game job at the same time; cargo builds of other sessions could run beside it)
- Graphics preset: the game's own automatic choice. rw-run writes a fresh config each launch without `r_setup_done`, so the game detects the hardware and sets the quality values itself; it ignores quality overrides in that state (a first try at low settings came back unchanged). Overrides that did apply: `r_mode_width=1920 r_mode_height=1080 r_vsync=0 t_limit_fps=1000 t_limit_fps_inactive=1000 t_locked_fps=1000`
- Scaling: 83 % (`r_scale_x/y 0.833333`, set by the game; the requested 1 was ignored)

Lines of `run/baseline/config.cfg` as the game left it after the last run:

```
uset r_mode_width "1920"
uset r_mode_height "1080"
uset r_mode_refresh "0"
uset r_fullscreen "0"
uset r_vsync "0"
uset r_scale_x "0.833333"
uset r_scale_y "0.833333"
uset r_aa "0"
uset r_ssao "1"
uset r_dof "1"
uset r_sunshafts "1"
uset r_normal_maps "1"
uset r_texture_detail "0"
uset r_anisotropy_factor "0.2"
uset r_sun_shadow_quality "1"
uset r_sun_shadow_texture_size "4096"
uset r_fake_shadows "2"
uset r_interior_shadow "0"
uset r_cloud_shadows "1"
uset r_light_flares "1"
uset r_color_correction "1"
uset r_mirror_group "3"
uset r_mirror_view_distance "80"
uset r_mirror_scale_x "1"
uset r_mirror_scale_y "1"
uset r_deferred_mirrors "1"
uset g_reflection "1"
uset g_reflection_scale "0"
uset g_grass_density "2"
uset g_veg_detail "2"
uset g_traffic "1.0"
uset g_pedestrian "1"
uset g_lod_factor_traffic "1.0"
uset g_lod_factor_parked "1.0"
uset g_lod_factor_pedestrian "1.0"
uset g_light_distance_factor "1"
uset g_light_span_factor "1"
uset g_hq_3d_scale "0.0"
uset g_fps "0"
uset t_limit_fps_inactive "1000"
uset t_limit_fps "1000"
uset t_locked_fps "1000"
```

Raw logs (gitignored, on this PC only; `wts-baseline summarize <log>` prints the same numbers):

- `run/baseline/logs/desert_i15.frames.csv`, picture `run/baseline/shots/desert_i15.png`
- `run/baseline/logs/truckee.frames.csv`, picture `run/baseline/shots/truckee.png`
- `run/baseline/logs/barstow.frames.csv`, picture `run/baseline/shots/barstow.png`
- `run/baseline/logs/chicago.frames.csv`, picture `run/baseline/shots/chicago.png`
- `run/baseline/logs/san_francisc.frames.csv`, picture `run/baseline/shots/san_francisc.png`
- `run/baseline/logs/waco.frames.csv`, picture `run/baseline/shots/waco.png`
- `run/baseline/logs/springfield.frames.csv`, picture `run/baseline/shots/springfield.png`
- `run/baseline/logs/los_angeles.frames.csv`, picture `run/baseline/shots/los_angeles.png`
- `run/baseline/logs/redding.frames.csv`, picture `run/baseline/shots/redding.png`
- `run/baseline/logs/beaumont.frames.csv`, picture `run/baseline/shots/beaumont.png`
- `run/baseline/logs/new_orleans.frames.csv`, picture `run/baseline/shots/new_orleans.png`

## Minimum settings (three spots)

| Spot | Position (x, y, z) | Heading | Load s | Secs | Frames | Mean ms | Mean fps | p50 ms | p95 ms | p99 ms | Max ms | Worst block ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Barstow, CA downtown T-junction (`barstow`) | -95851.8, 23.3, 12555.4 | 64.5 | 29.1 | 35.0 | 14967 | 2.337 | 427.9 | 2.114 | 3.590 | 4.927 | 6.203 | 103.39 |
| chicago city centre (bench/cities rank 1) (`chicago`) | 34121.6, 13.1, -18011.3 | 180.0 | 26.8 | 35.0 | 26033 | 1.344 | 744.2 | 1.333 | 1.573 | 1.795 | 2.200 | 36.66 |
| los_angeles city centre (bench/cities rank 5) (`los_angeles`) | -101968.8, 8.0, 17996.0 | 319.2 | 37.4 | 35.0 | 12883 | 2.715 | 368.4 | 2.681 | 3.097 | 3.532 | 5.581 | 93.02 |

Polled once per 101 us on average: each block time is good to that, which is under 1 % of a block.

Notes:

- One launch per spot. Barstow loaded in 29.1 s here against 25.7 s in the main table: load times vary by several seconds between warm launches.

Settings:

- GPU: NVIDIA GeForce RTX 4090 (24 GB), driver 621.24 (Windows driver 32.0.16.2124), renderer dx11
- CPU: AMD Ryzen 9 9950X3D2 16-core, 254 GB RAM, Windows 11 Pro 10.0.26300
- Display: primary 3840x2160 at 60 Hz; the game window is 1920x1080 on a hidden desktop, not fullscreen
- Game: American Truck Simulator, stock `usa` map with the owner's map DLCs, started by rw-run at Normal priority, through `spira-tool heavy --game --exclusive-gpu` (no other GPU or game job at the same time; cargo builds of other sessions could run beside it)
- Graphics preset: every quality setting forced to its lowest value by hand, with `r_setup_done=1` so the game keeps them. The list is from memory of the options screen, not the preset button; the quoted lines show what the game kept. Overrides: `r_setup_done=1 r_scale_x=0.25 r_scale_y=0.25 r_aa=0 r_ssao=0 r_dof=0 r_sunshafts=0 r_normal_maps=0 r_texture_detail=2 r_anisotropy_factor=0 r_sun_shadow_quality=0 r_sun_shadow_texture_size=1024 r_fake_shadows=0 r_interior_shadow=0 r_cloud_shadows=0 r_light_flares=0 r_color_correction=0 r_mirror_view_distance=40 r_mirror_scale_x=0.25 r_mirror_scale_y=0.25 r_deferred_mirrors=0 g_reflection=0 g_grass_density=0 g_veg_detail=0 g_pedestrian=0 g_lod_factor_traffic=0.5 g_lod_factor_parked=0.5 g_lod_factor_pedestrian=0.5 g_light_distance_factor=0.5 g_light_span_factor=0.5` plus the display and cap overrides of the main table
- Scaling: 25 % (`r_scale_x/y 0.25`)

Lines of `run/baseline-min/config.cfg` as the game left it after the last run:

```
uset r_mode_width "1920"
uset r_mode_height "1080"
uset r_mode_refresh "0"
uset r_fullscreen "0"
uset r_vsync "0"
uset r_scale_x "0.25"
uset r_scale_y "0.25"
uset r_aa "0"
uset r_ssao "0"
uset r_dof "0"
uset r_sunshafts "0"
uset r_normal_maps "0"
uset r_texture_detail "2"
uset r_anisotropy_factor "0"
uset r_sun_shadow_quality "0"
uset r_sun_shadow_texture_size "1024"
uset r_fake_shadows "0"
uset r_interior_shadow "0"
uset r_cloud_shadows "0"
uset r_light_flares "0"
uset r_color_correction "0"
uset r_mirror_group "3"
uset r_mirror_view_distance "40"
uset r_mirror_scale_x "1.0"
uset r_mirror_scale_y "1.0"
uset r_deferred_mirrors "0"
uset g_reflection "0"
uset g_reflection_scale "0"
uset g_grass_density "0"
uset g_veg_detail "0"
uset g_traffic "1.0"
uset g_pedestrian "0"
uset g_lod_factor_traffic "0.5"
uset g_lod_factor_parked "0.5"
uset g_lod_factor_pedestrian "0.5"
uset g_light_distance_factor "0.5"
uset g_light_span_factor "0.5"
uset g_hq_3d_scale "0.0"
uset g_fps "0"
uset t_limit_fps_inactive "1000"
uset t_limit_fps "1000"
uset t_locked_fps "1000"
```

Raw logs (gitignored, on this PC only; `wts-baseline summarize <log>` prints the same numbers):

- `run/baseline-min/logs/barstow.frames.csv`, picture `run/baseline-min/shots/barstow.png`
- `run/baseline-min/logs/chicago.frames.csv`, picture `run/baseline-min/shots/chicago.png`
- `run/baseline-min/logs/los_angeles.frames.csv`, picture `run/baseline-min/shots/los_angeles.png`
