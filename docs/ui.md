# The game's on-screen UI: where it lives and what we can read

Survey of 2026-12-05, from the ATS install through `ots probe ls` and `ots probe cat`. Nothing here
came from the executable. Every file named below is read from the player's install at run time;
none of it is in this repository.

## Where the pieces are

| Piece | Files | Format | Readable today |
|---|---|---|---|
| Screen layouts | `/ui/*.sii` (410 or so; `adviser_gps.sii`, `adviser_tachometer.sii`, `gps.sii`, `map.sii`) | SII text units: `ui::window`, `ui::group`, `ui::linear_layout`, `ui::text`, `ui::text_common`, `ui_map`, `ui_gauge`, `ui::portal` | Yes, with the SII parser we already have |
| Which widgets the route advisor has | `/ui/adviser.sii` | SII: three `adviser_hud_configuration` units (right: GPS panel; left: tachometer and lamp bar; center: bus only) | Yes |
| Text styles | `/ui/template/text.sii`, `text.ats.sii`, `button.sii` | SII: `ui::text_template` with a markup string and `%0 %1 ...` slots | Yes |
| Colors | `/locale/ui_colors.sui` | `key[]` / `val[]` pairs, 8 hex digits in A B G R order (`clr_red` is `FF4C4CFC`) | Yes |
| Fonts | `/font/*.font` plus `<name>_<n>.mat` and `.tobj` | Text file that documents itself in its header comments: distance-field atlases, one line per glyph (atlas rectangle, pen offsets, advance, atlas number; every column in texels of its atlas). The atlases are multi-channel fields: the distance is the median of red, green and blue | Yes |
| Icons | `/material/ui/adviser/*.mat`, `/material/ui/map/*.mat`, `/material/ui/*.mat` | `.mat` text (`effect : "ui.rfx"` or `"ui.sdf.rfx"`, one `texture` with a `.tobj`) | Yes; the texture goes to the GPU in its stored format. A `ui.sdf.rfx` icon with one shape is a multi-channel field like the fonts; one with two shapes keeps them in red and green, colored by `aux[1]` and `aux[2]`; `aux[0]` is the size in design units |
| Map colors, zoom levels, sizes | `/def/map_data.sii` | SII: road and prefab colors (A B G R), `zoom_uplift[0..7]`, `player_size`, `road_size_factor`, camera limits | Yes |
| World map background | `/material/ui/map/map0.mat` to `map3.mat` | Four textures | Loads; where the four tiles sit in the world is not in the data we read (see below) |
| Roads for the map | Map sectors (`/map/usa/*.base`), already read by `wts-nav` | Road items and prefab curves | Yes: the lane graph |
| City names and places | `/def/city/*.sii`, city items in the sectors | SII and sector items | Yes (`ots probe cities`) |
| Truck dashboard screens | `/ui/dashboard/<truck>.sii`, `/ui/template/dashboard_text.<truck>.sii` | Same UI units, drawn onto a texture in the cab | Parses; not drawn yet |
| Strings | `/locale/<lang>/local*.sii`, `localization.sui` | `key[]` / `val[]`; `@@key@@` in markup looks a key up | Yes |

## The layout script

- Coordinates are in a 1440 x 900 design space, y up, origin at the bottom left. Each unit has
  `coords_l/r/t/b`. The values in the shipped files are already laid out, so the linear layouts do
  not have to be solved again to place a widget where stock places it. Some numbers are written as
  `&xxxxxxxx`: the hex bits of a 32-bit float.
- `my_children` gives the tree, `id` is how the game's code finds a unit, `layer` orders drawing.
- A `ui::text_common` has a `look_template` (a `ui::text_template` name) and a `value` whose
  `|`-separated parts fill `%0`, `%1`, ... A `ui::text` carries its markup directly.
- Markup tags seen in the two advisor scripts: `<align hstyle= vstyle=>`, `<font face= xscale=
  yscale=>`, `<color value=>`, `<img src= width= height= color= xscale=stretch yscale=stretch
  left= right= top= bottom=>` (crop: `pN` is pixels, a plain number is a fraction), `<br>`,
  `<ret>` (back to the start, draw over), `<offset hshift= vshift=>`.
- `ui_gauge` is a needle: a material, a pivot (`xref_pos`, `yref_pos`), and `min` / `max` angles in
  degrees for `value_min` / `value_max`.
- `ui_map` is the rectangle the mini-map is drawn in.

## Route advisor ids (from the scripts; what each shows is from playing the game)

GPS panel, `adviser_gps.sii`, group 1000: 1001 background, 1700 map, 1301 speed with the cruise
speed under it, 1302 speed limit sign, 1101 clock, 1108 / 1104 / 1103 fatigue, 1107 / 1106 time to
the next break, 1200 time to the destination, 1401 zoom key.

Tachometer, `adviser_tachometer.sii`, group 2000: 2001 background, 2101 rpm needle, 2110 the
template of a dial mark, 2180 the template of a dial number, 2301 speed, 2302 gear, 2311 / 2312 cruise, 2403 fuel bar. Lamp bar, layout 1000: 1030
parking brake, 1080 hazard, 1090 beacon, 1060 engine, 2401 / 2405 turn signals, 2402 / 2404 beams.

## Not readable from public knowledge, or not found

- Which state shows or hides a unit, and the text a unit gets, is in the game's code. We bind ids
  to our simulation by hand (`crates/wts-app/src/ui/adviser.rs`).
- The placement of the four world-map background tiles in world coordinates.
- The effect files (`ui.rfx`, `ui.sdf.rfx`) are compiled; our shader for them is our own.
- The mini-map's tilted 3D mode. Ours is top-down.
- How opaque the panels are (the script's colors are opaque, the game's panels are see-through):
  62% is measured from a stock picture.
- Which edge of a needle picture `yref_pos` measures to: the near edge matches a stock picture.
- Discovery state (grey roads until driven). Ours draws every road as not driven yet.
- How far a line break moves down in a text: the font's height above the base line fits a stock picture.

## What `ots play` draws (2026-12-05, second pass the same day)

Code: `crates/wts-app/src/ui/` (`mod.rs` scripts, markup, fonts, icons; `adviser.rs` the two
widgets and the id table; `map.rs` roads, mini-map, world map) on `wts_render::overlay`.

- GPS panel, bottom right: speed and unit, speed limit of the lane under the truck (the last
  road's stays up on junction curves; mph rounded to 5 in ATS), the clock, the mini-map and its
  zoom key (F5, three steps).
- The clock is the world's clock (`daynight.rs`), so the hour and the light agree: `--time 23:00`
  reads "Mon 11:00 pm", T and G move it, Y runs it, and the day name steps when it passes midnight.
  Without `--time` the light is the fixed 13:00 frame and the clock stands at "Mon 1:00 pm".
- The script is laid out with the time-to-destination row (1200) under the map. Without a route
  stock hides that row and the map reaches the panel's bottom; ours does the same, and the zoom key
  moves down with it. There is no route in free play, so the row stays blank as in stock. The
  scripted `--route-follow` route is not passed to the overlay yet. A cargo job (`--job N`,
  `docs/jobs.md`) does show the row (time, distance left, company) and the route on both maps as a band over the lane in stock's orange-yellow (255 188 32, measured on a stock frame).
- Mini-map: flat fill in the game's `road_color` (the color of a road not driven yet: there is no
  profile), no outline, widths by `road_size_factor`, truck in the middle, heading up.
- Tachometer, bottom left: rpm needle, a mark and a number every 500 rpm from 0 (the numbers 5, 10,
  15, 20 are hundreds of rpm, as in stock; they are not a speed scale), speed, gear, fuel bar with
  its pump icon (always full: no fuel simulation), turn-signal arrows and beam lamps from the
  button templates (`/ui/template/button.sii`, `btn.adv_*`: `n_pml` unlit, `p_pml` lit). The low
  beam lamp is lit while the lights are on (L); turn signals and high beam have no source and stay
  unlit. The lamp bar shows the parking brake lamp when the brake is on.
- A line break in a text moves down by the font's "max pixels above the line", and the last line
  keeps the whole `vert_span`. That is measured on the two-line speed texts of a stock picture
  (the script and the font file do not say it).
- World map on M: every road, city names from `/def/city.sii` and every `/def/city.<dlc>.sii`, the
  truck's arrow; drag to move, wheel or PageUp / PageDown to zoom.
- Roads are one static GPU line set from the lane graph (2,002,996 segments, 45.8 MiB), with a
  range per sector, so a frame costs no CPU per road.
- Key help (F1), top left, four lines: every key of `ots play` (the list is in `controls.rs`; off until F1
  is pressed). A notice moves under the help when the two would touch.
- `--no-hud` draws no overlay at all, for clean pictures (`OTS_HUD=0` does the same).
  `OTS_HUD=map:EAST,SOUTH,SCALE` opens the world map moved that many metres from the truck at SCALE
  metres per design unit; `OTS_HUD=all` also lights the parking brake lamp. Both are for pictures.
- If the game's files do not load, the plain dashboard of `hud.rs` is drawn instead.

### 2026-12-06 — Advisor parity pass

Code: `crates/wts-app/src/ui/adviser_parity.rs` (plus wiring in `adviser.rs`, `hud.rs`, `daynight.rs`).

1. **Tachometer vs speedometer verification**: Stock screenshots (`A:/dev/wts-parity/trucklook3/stock-1300-chase.png`, `stock-2200-chase.png`) confirm that the bottom-left circular dial (`/ui/adviser_tachometer.sii`) IS a tachometer whose perimeter marks `0, 5, 10, 15, 20` represent **x100 RPM** (`0..2000 RPM` on the W900 ISX15 550), surrounding the digital `mph` speed and gear readout. It is not a speedometer.
2. **Dial scale and `id: 2110` geometry**: `rpm_dial_scale` rounds the engine limit up to the next 1000 (`2000 -> 2000`, `2100 -> 3000`; specs/hud-driving.md 3, replaces the earlier fit to one picture). `DialTickSpec::from_script` reads `id: 2110`'s `min`/`max` angles (`70..291 deg`), `xref_pos`/`yref_pos` (`3, -65`), and material instead of hardcoding tick angles/pivot.
3. **Dial numbers alignment and color**: `dial_label_origin` vertically centers dial numbers using cap-height `font.ascent` rather than `vert_span`, and draws with the UI template's resolved `@@clr_txt@@` color instead of hardcoded `[236; 4]`.
4. **Live Route Advisor clock**: `AdvisorClock` advances at map time scale (`20.0 / 3600.0` h/s in ATS, `19.0 / 3600.0` h/s in ETS2) when world lighting is fixed without `--time`, tracks midnight day rollovers in both directions, starts advancing immediately when `--time` is paired with explicit `--time-rate`, and `format_clock` adds a `1e-4` rounding guard plus 24-hour formatting (`Mon 13:00`) when `metric == true`.
5. **Panel and speed-box opacity**: Measured `FF1E1E1E` backdrop opacity directly from stock GPS crops (`0.635..0.667`, mean `0.651` -> `MEASURED_PANEL_ALPHA = 166`) and updated `panel_color` so translucent sub-boxes (`9A595959` speed box in `adviser_gps.sii`) keep their script alpha (`154`) instead of being flattened by the backdrop alpha.

Remaining differences in `A:/dev/wts-parity/gemini-advisor/compare-tach.png` and `compare-gps.png`: `"20"` on the dial sits ~2 px closer to the right arc than stock; the inner `tachometer_speed_gear_bg.mat` disk is slightly fainter over bright cab/pavement; fuel bar lights 11/11 vs stock 6/11; GPS panel still omits money/damage bars, rest/fatigue (`14 h`), and tilted yellow-driven mini-map.

Cost, 60 s scripted drive at Barstow (`just drive-check`), 1920x1080 frame, GPU and CPU shared with
other jobs: by day overlay GPU mean 0.0095 ms, CPU build 22.5 us a frame, 268 quads at most,
nothing dropped; at night (`--time 23:00 --headlights`) 0.0077 ms and 30.8 us, 269 quads. The first
pass measured 0.011 ms and 10 to 12 us on 189 quads; the build time moves with what else the PC is
compiling, so only the quad count is a firm change (the indicators, the pump icon, the "0").
World map open: 0.074 ms close in (12 m per unit), 0.98 ms with the whole country in view (150 m
per unit: more than 40 runs of sectors, so the whole line set is drawn).

### Side by side with stock

Stock on the left, ours on the right, GPS panel above the tachometer, both scaled to 1080p and
doubled. Ours is parked at the same Barstow T-junction.

- Day: `out/ui/advisor_day_side.png` (stock `out/ingame/A_chase.png`).
- Night: `out/ui/advisor_night_side.png` (stock `A:/dev/wts-parity/daynight/stock-2300-interior.png`,
  23:00, lights off; ours 23:00 with the lights on).
- Driving, ours only: `out/ui/advisor_driving.png`. Parking brake lamp and key help, ours only:
  `out/ui/advisor_lamps.png`. No overlay: `out/ui/no_hud.png`.

No new stock capture was made: both stock pictures are the existing ones.

What still differs, defects first. It is the same list by day and at night unless a line says so.

GPS panel (bottom right)
1. Mini-map, whole area: stock is a tilted view in perspective (roads lean toward the top middle
   and get larger toward the bottom); ours is flat, seen from straight above. It needs a projection
   in the overlay's line shader (`wts-render`).
2. Mini-map, middle and bottom middle: stock paints the junction and the road the truck stands on
   yellow (driven), as a filled shape; ours is grey everywhere (no discovery state, no prefab
   shapes).
3. Mini-map, bottom middle and bottom right: ours draws a junction's lane curves as bands, so side
   streets show as a loop and stubs under the main road that stock does not draw there.
4. Mini-map, top middle and right of the junction: stock has the interstate shield "15" and a
   photo-spot icon; ours has no icons.
5. Panel, top right: stock has the rest bar and hours ("14 h" by day, "1 h" at night); ours is
   empty there (no fatigue).
6. Above the panel: stock has the money and job bars; ours has none (other widgets, not built).
7. Speed box, top left, by day: stock's box is clearly lighter than the panel; ours is hard to see
   over a bright scene. At night the two match.
8. Truck arrow, middle: stock's arrow and its halo are flattened by the tilt (the halo is an
   ellipse); ours has a round halo and a taller arrow.
9. Clock, top middle: same place and font. By day stock reads 10:01 and runs; ours stands at 1:00 pm
   because the light is fixed without `--time`.
10. Same in both: panel size and place, map rectangle, speed, unit, limit sign "55", zoom key "F5"
    and magnifier, road color, the width of the five-lane road, the arrow's place.

Tachometer (bottom left)
1. Needle: stock's engine is off (needle at 0); ours idles near 600 rpm. The angle cannot be
   compared in these pairs.
2. Fuel bar, bottom middle: stock lights 6 of 11 marks (the tank's level); ours lights all.
3. Low beam lamp, bottom left: lit green in our night picture; the stock picture has the lights
   off, so the lit look has no stock picture to compare with.
4. Same in both: ring, the five marks, numbers 0 to 20, speed, "mph", gear "N", turn arrows, beam
   icons, pump icon.

Lamp bar (right of the tachometer): the parking brake lamp is drawn; no stock picture has it on, so
it is not compared.

Ours also has the key help box at the top left, which stock does not.

World map, ours only (`out/ui/world_map_near.png` at Barstow, 12 m per unit;
`out/ui/world_map_far.png` moved 60 km east and 40 km north, 150 m per unit). No stock picture was
taken. Defects: no terrain or country background; one grey and one width class for every road; no
shields; no route; a city's name sits at the middle of its map items, which is 4 km north of
Barstow's streets; in the far view names cover roads in the east where cities are dense.

### Cab gauges

Done 2026-12-05 for the speedometer, tachometer, brake gauge and parking brake; the other dials
show fixed placeholders. See "Cab instruments" in `docs/truck-model.md`.

## Sources

- SCS modding wiki, "Documentation/Engine/Units" (SII syntax) and "Documentation/Engine/Game data".
- The header comments of the game's own `.font` files (the glyph table columns).
- `def/map_data.sii` comments (what each color is for).

## `ots worldmap`: both games on one picture (2026-12-05)

`crates/wts-app/src/worldmap.rs`. A CPU picture, off the frame loop, from the two lane-graph
caches (`wts-nav build` must have run for each game), the City items, `/def/city*.sii`,
`/def/country*.sii`, the road color of `/def/map_data.sii` and the letters of `/font/normal.font`
(every glyph, sampled on the CPU from the distance-field atlases).

```
ots worldmap --out run/teaser/worldmap_geo_7680.png                                   # 7680 x 3479
ots worldmap --out run/teaser/worldmap_geo_reddit_3840x2160.png --width 3840 --height 2160
ots worldmap --layout side --out run/teaser/worldmap_side_7680.png                    # 7680 x 4896
ots worldmap --layout side --out run/teaser/worldmap_side_reddit_3840x2160.png --width 3840 --height 2160
```

Other flags: `--ats DIR`, `--ets2 DIR`, `--proj conic` (geo layout on a Lambert cone centered on
40 W, not looked at yet), `--caption-at FX,FY`, `--no-caption`, `--fit-report` (error of every
reference city). Each run writes its report beside the picture as `.txt`.

Layout `geo` places each game by latitude and longitude. Each game's map is fitted as a Lambert
conformal conic projection with one searched tangent parallel plus a scale, turn and shift solved
by least squares from reference cities (48 for ATS, 80 for ETS2; coordinates in the source file):

| Grid | Tangent parallel | Scale | Turn | Cities | Error rms | Worst |
|---|---|---|---|---|---|---|
| ATS | 39.00 N | 1:19.70 | +0.25 deg | 48 | 21.0 mi | 60.4 mi (San Antonio) |
| ETS2 main | 51.75 N | 1:19.69 | +0.29 deg | 67 | 12.2 mi | 29.3 mi (Bucuresti) |
| ETS2 United Kingdom | same cone | 1:14.74 | -0.17 deg | 8 | 3.7 mi | 5.2 mi (Newcastle) |
| ETS2 Iceland | same cone | 1:19.18 | +0.57 deg | 5 | 10.6 mi | 17.4 mi (Reykjavik) |

Errors are real miles: how far the game puts a city from where the fit expects it. The United
Kingdom would be 105 mi rms off on the main grid, which is why it has its own; Iceland would be
17 mi off, so its own grid changes little.

Layout `side` draws both maps in game metres at one scale (48.0 m a pixel at 7680 wide) with an
ocean gap of a fifth of the wider map.

Counts on the owner's installs: ATS 162,990 road items, 65,783 junction prefabs, 15,654 km of
road centerline, 290 cities, 21 of 21 states in the files have a city. ETS2 142,532 road items,
54,579 junction prefabs, 12,734 km, 344 cities, 124 ferry and train links, 34 of 36 countries
have a city; Spain and Portugal are defined but have no city on this install's map and stay
blank. Render time at 7680 wide: 2.8 s in all (load 0.4 s, roads 1.4 s, land and borders 0.3 s,
png 0.5 s).

What the data does not hold, and what the picture does about it:
- No coastline and no border lines are in the files we read. Land is a tint that reaches about
  65 real miles (geo) from the nearest road; a border is drawn where the nearest road changes
  country or state. Both are right where a road crosses and approximate elsewhere.
- Road class is our guess from lanes, divider and speed limit (highway, main, local), not the
  game's own map class.

Faults seen in the pictures (positions in `worldmap_geo_reddit_3840x2160.png`):
1. Two thirds of the geo picture is empty ocean (x 1050-2350); the maps are small in it.
2. Ferry and train links are straight dashed chords and cross land: Iceland to Denmark and
   Scotland (x 2530-3100, y 540-850), the Baltic fan (x 3150-3500, y 700-900), Adriatic and
   Aegean (x 3200-3500, y 1150-1500).
3. Land edge is a rounded halo, not a coast: the Baltic, Adriatic and English Channel are partly
   filled; unroaded areas inland show as water holes (Nevada x 420, y 1420; Utah x 1080, y 1130
   in the 7680 picture's crop; northern Sweden).
4. Borders wander between roads (US state lines are not straight).
5. Country and state names sit under the roads and are partly covered (Deutschland, Österreich,
   Italia, Colorado, Arizona). Not written at all where too wide: Bosna i Hercegovina, España,
   Lëtzebuerg, Црна Гора (7680); also Magyarország, Nederland, Slovenija (3840).
6. City names with no free place, dot only: Duisburg, Manchester (7680); plus Beaumont,
   Cernavodă, Eindhoven, Kassel, Oakland, Osnabrück, Пирдоп (3840). Names overlap roads
   everywhere; in the Ruhr and Benelux they crowd each other.
7. Highway, main and local roads differ little in the picture: most roads read as one bright
   weight.
8. Country names are in the game's native spelling and script (Ελληνική Δημοκρατία, България);
   city names likewise.
9. No road numbers, no stock background picture, no scale bar, no graticule labels.

### Sea links between the two games and a routed trip (2026-12-05)

`worldmap.rs` holds four sea links of our own (neither game has them), each an ATS port city
and an ETS2 port city: New Orleans - Brest (3,912 nautical miles on the globe), Galveston -
Southampton (4,192), Port Fourchon - Reykjavik (3,298), Houston - Le Havre (4,271). They are
drawn as dashed great circles (straight lines in the side layout) with a ring on each port.

`--route FROM,TO` (an ATS and an ETS2 city token; default `los_angeles,berlin`; `--no-route`
turns it off) plans a trip across them: a lane-graph route to each ATS port, one from each ETS2
port, and the link with the least real distance (road at each game's scale plus the sea) wins.
It is drawn in the color of the game's navigation line. Default trip: Los Angeles to Houston,
135.7 km of game road (84 mi), Houston - Le Havre by sea, Le Havre to Berlin 62.5 km (39 mi);
the eight road routes take 86 ms in all.

This is a planner and a picture only. `ots play` cannot board these links: it loads one game's
world, and a port is the city's place, not a harbor item.

Faults: the Houston and Galveston great circles leave over land (Louisiana and Arkansas, x
1040-1250, y 2350-2900 in the 7680 geo picture) and arrive across southern England and Brittany;
the trip line is thin beside the roads at 3840; the caption line of the trip is the smallest
text on the picture.

### Coastlines from Natural Earth (2026-12-05)

The games' files hold no coast, so the picture reads one from outside them: Natural Earth 1:10m
land and lake polygons (public domain, naturalearthdata.com; GeoJSON from
`github.com/nvkelso/natural-earth-vector`, files `ne_10m_land.geojson` and
`ne_10m_lakes.geojson`). They are not game data and are not in the repo; `--coast DIR` says where
they are (default `A:/dev/cache/natural-earth`), `--no-coast` or a missing file falls back to the
road reach alone and the report says so. 6,837 land and 1,090 lake polygons (lakes under a fifth
of a degree across are left out) cost 0.2 s at 7680 wide; the whole picture takes 2.7 s.

How it is drawn: real land with no game roads near it is a dim shade, game land (the lighter
shade, within the road reach) stops at the coast, lakes are cut out, and the coast gets a thin
line. A road that sits off the coast keeps a sleeve of land about 5 pixels wide. In the geo
layout the coast is placed by latitude and longitude. In the side layout each game's fitted
projection carries the coast into its own map (the United Kingdom, Ireland and Iceland through
their own zones) and fades out across the half of the gap that faces the other game.

This replaces fault 3 above (no more filled Baltic, Adriatic or Channel) and makes fault 2 mostly
right: ferry lines now cross open water. Faults seen with the coast on (positions in the
3840 x 2160 pictures):
1. Geo: three sea links cross land. Houston - Le Havre and Galveston - Southampton run over the
   eastern US and Newfoundland (x 900-1750, y 950-1650); Port Fourchon - Reykjavik crosses
   Labrador and the tip of Greenland (x 1500-2000, y 650-1100). They are great circles between
   city positions, not shipping lanes.
2. Geo: where the fit is off, roads sit in the sea in a sleeve of land: the Louisiana coast south
   of New Orleans (x 900-940, y 1680-1710), the Norwegian coast (x 3100-3300, y 380-700), Greek
   islands (x 3450-3560, y 1400-1530).
3. Side: Ireland is drawn through the United Kingdom's zone and has no roads; North Africa shows
   under Europe (y 1900-2160) and Mexico and Canada around the US as dim land, so the two maps
   no longer read as two separate sheets.
4. Side: the coast fades to water in the gap (x 1800-1950); Greenland is cut off there.
5. Small lakes in Canada and Finland show as specks of coast line (geo x 300-1100, y 150-700).
6. The game compresses seas (the Channel, the Kattegat), so in the side layout Great Britain
   sits closer to France than its coast shape suggests; coast lines of the two zones do not
   overlap in the picture but the gap between them is not to scale.

### Poster look (2026-12-05)

`--poster` draws the same data with fewer, heavier marks so the picture still reads when shown
small: highways 1.4 times wider with a soft light around them, local roads fainter, names only
for the 24 largest cities of each game plus the trip's ends and the sea-link ports (at twice the
size), small dots for the other cities, no country or state names, a title almost twice as
large, a thicker trip line with a glow, larger port rings, fainter borders and grid, and no
lakes under 0.6 degrees. 2.6 s at 3840 x 2160.

```
ots worldmap --poster --out run/teaser/worldmap_poster_3840x2160.png --width 3840 --height 2160
ots worldmap --poster --out run/teaser/worldmap_poster_7680.png
```

Faults seen (positions in the 3840 x 2160 picture):
1. The trip and two sea links still cross the eastern US and Newfoundland (x 800-1750,
   y 950-1650); the Reykjavik link crosses Labrador and the tip of Greenland.
2. Houston and Galveston port rings touch (x 795-810, y 1690-1700) and Galveston has no name;
   nine other large cities have a dot and no name where names would collide (Amsterdam,
   Brussel, București, Colorado Springs, Fort Worth, Kansas City, Oklahoma City,
   Санкт-Петербург, София).
3. In the Ruhr, Benelux and the US Midwest the highway glow merges into one bright patch
   (x 3050-3250, y 950-1100; x 750-950, y 1250-1450).
4. The maps still fill under half of the width; the Atlantic takes the middle third.
5. In-game ferry lines are faint next to the heavier roads (Iceland to Denmark, the Baltic).
6. The caption's trip line gives road distance in game miles (84 mi, 39 mi) next to real
   nautical miles, which reads as a mismatch.

### Designs: maps close together, large type (2026-12-05)

The owner found the geo poster's text too small and the two lands too far apart. `--design`
draws a whole look instead: both maps side by side at one in-game scale with a gap of 6% of the
wider map, poster-weight roads, names for the 9 largest cities of each game plus the trip's ends
and the ports at three times the old size, and a band of type across the bottom quarter (title
165 px tall at 3840 x 2160, three figures on the right). Height defaults to 16:9.

```
ots worldmap --design close --out run/teaser/design_close_3840x2160.png --width 3840   # dark map with coast
ots worldmap --design night --out run/teaser/design_night_3840x2160.png --width 3840   # roads as lights on black, no land
ots worldmap --design paper --out run/teaser/design_paper_3840x2160.png --width 3840   # light map, dark roads, red trip
```

Land with no game roads now fades out 2.5 to 6 road-reaches from the maps in every side-by-side
picture, so the two sheets do not meet in a seam. 1.8 to 2.3 s each.

Faults seen (positions in the 3840 x 2160 pictures):
1. A faint vertical edge remains between the two maps' faded land at x 1900-1930, y 100-750
   (close and paper).
2. City names sit on roads and on the trip line: Houston, Le Havre, Berlin, Los Angeles and
   Phoenix cover part of the red line; London and Southampton sit over the Channel ferries.
3. Galveston's name sits directly under Houston's and reads as one label (x 1550-1790, y 1130-1250).
4. Night: Great Britain and northern Scandinavia nearly vanish, because they have few roads we
   class as highways; in-game ferry lines are barely visible.
5. Paper: highway knots in the Ruhr, Benelux and around Dallas clot into black patches.
6. Names are in the game's own spelling (Санкт-Петербург, București, Wien, Roma).
7. The trip line of the caption still mixes game miles of road with real nautical miles.
8. The maps are not placed by geography here: Europe sits level with the US and Iceland floats
   above the gap.

### Logo, icon and typeface (2026-12-05)

`ots logo --out DIR` (`crates/wts-app/src/logo.rs`) draws the project's mark by code: a map pin
with a road running to the horizon inside its head, amber on near-black. The shapes are defined
once in a unit square and written as SVG (`ots_icon.svg`, `ots_mark.svg`) and as PNGs sampled
4 x 4 per pixel (icon at 1024, 256, 64 and 32; the bare mark at 1024 with alpha; a lockup with
the name on dark and on light). Nothing in it comes from the games.

The typeface is Barlow and Barlow Condensed (The Barlow Project Authors, SIL Open Font License
1.1; files and license in `crates/wts-app/assets/fonts/`), drawn after California road signs
and plates, rasterized with `fontdue`. The designs use it for the band and for city names; a
name with letters the face lacks (Cyrillic) falls back to the game's font.

The band of every `--design` now reads: icon, OPEN TRUCK SIM, "ETS2 and ATS together in one
world, on a new engine", "Better performance. More features.", and an IN PROGRESS NOW tag. The
road count, city count and trip text are gone from the picture (they stay in the report file).

Faults seen (positions in `design_close_3840x2160.png`):
1. The right half of the band is empty apart from the tag (x 2300-3200, y 1700-2100).
2. Санкт-Петербург is set in the game's font, lighter and wider than the other names (x 2950-3370, y 520-560).
3. City names still cover the trip line at Houston, Le Havre, Berlin and Phoenix, and Hamburg
   touches Berlin (x 2500-2720, y 800-900).
4. The descenders of the claim line come within 20 px of the line under it (x 520-2290, y 1960-1990).
5. At 32 px the road in the icon is a pale wedge; the dashes do not show.
6. Paper: the tag and claim use a darker amber than the icon beside them.
7. The lockup SVGs hold the mark only; the name is not in them as outlines.

### Window and program icon (2026-12-05)

`ots.exe` carries the icon (`crates/wts-app/build.rs` compiles `assets/ots.ico` in with
`winresource`; without a resource compiler the build warns and goes on), and the `ots play`
window sets it for the title bar and taskbar (`logo::with_icon`). Sizes of 48 px and under use
a second drawing of the pin. After changing the shapes, run `ots logo --out docs/brand` and
copy `ots.ico` to `crates/wts-app/assets/`.

Faults seen:
1. At 16 px the road is a pale blob with no center line.
2. `ots worldmap --design close --height N` with a height other than 16:9 draws the roads gray,
   not amber. The 2:1 link-preview map was made by widening the 16:9 picture instead.
3. The title bar and taskbar icons were not looked at on screen; the icon read back from
   `ots.exe` shows the pin.

## Driving display against stock, pass of 2026-12-06 (route band)

Stock and ours at 1920x1080, Barstow spot and the start of job 9: `A:/dev/wts-parity/hud1/route2.jpg` (stock left).
Changed: the job route is a band over the lane it follows in stock's color (was a thin red line); a gap between the
flag and the time in the job row. Still different from stock, by position in the route advisor:
- Above the panel: stock has a money row and a percent bar; ours has neither (no economy behind them).
- Top right inside the panel: stock has the rest indicator (bed, bar, parking minutes); ours has none (no fatigue).
- Map: stock's view is tilted (roads narrow towards the top); ours is top-down. The tilt needs a projective
  `LineView` in `wts-render/src/overlay.rs` and `overlay_lines.vert` (a row for w in the transform).
- Map: stock fills junctions as wide bands from the prefabs' map points; ours draws each lane curve, so a yard
  shows thin separate lines and the route band is one lane wide where stock's is the whole road.
- Map: no road shields or icons (I-15, camera) in ours.
- Clock: the weekday differs only because the stock frames were taken after a time jump.
Same in both: panel place and size, speed box, speed limit sign, player arrow, zoom key, dial place and size.

## Route advisor against stock, pass of 2026-12-06 (tilted map, money, damage, rest)

Pair at the Barstow spot, stock left, 1920x1080, doubled: `A:/dev/wts-parity/hud2/advisor-spot.jpg` (stock
`A:/dev/wts-parity/trucklook3/stock-1300-chase.png`). Ours with a job's route, start and under way:
`A:/dev/wts-parity/hud2/advisor-job.jpg`. No stock picture with a route exists yet.

What changed:
- The mini-map is the game's 3D map: an eye pitched `map_3d_camera_pitch` (40 degrees) down, looking at the truck
  from `zoom_uplift[0]` to `[1]` metres up (50 to 220; F5 steps 50, 135, 220, starting on 135), all from
  `/def/map_data.sii`. The focal length is not in the files: 162 design units puts the horizon where the stock frame
  has it, 163 pixels above the truck. With these the crossroad 59 m ahead lands on stock's row (900 of 1080) and the
  interstate ramps on the left meet where stock's do. The line set's vertex shader builds each band on the ground and
  projects its corners (`overlay_lines.vert`); the flat world map uses the same shader with the tilt at 0.
- Roads are 2.45 times as wide as their lanes. Measured: the two-lane road under the truck is 22 m wide in stock, the
  four-lane road across 45 m. The file's `road_size_factor` for these zooms is 1; what the game adds is not in it.
  At that width a junction's lane curves close into one band.
- The road or junction under the truck turns to `road_discovered_color` (255 188 32) and stays so for the run
  (`ui/driven.rs`; a second, growing line set in the overlay). The world map shows it too.
- The route is `navigation_color` (207 12 12, the red line of the game's GPS). The orange-yellow it had was the driven
  color: the stock frame it was measured on has no route.
- Money row (units 4001, 4010, 4020) and damage row (5001 to 5014) above the panel, at stock's place: the script
  stacks them over the job box, which is not drawn, so they sit 5 units over the panel as in stock. The balance is
  what this run's delivered jobs paid (`ui/status.rs`); the damage is 0% because nothing wears yet. The percent's box
  is as wide as its text and the bar runs from 4 units after it to 1410, as measured on the stock frame.
- Rest indicator (1108 bed, 1103 / 1104 bar) and time to the break (1107, 1106): `maximum_driving_time` (840 min,
  `/def/economy_data.sii`) counting down on the advisor's clock; red at zero.
- The truck's arrow and halo are flattened by the tilt (the halo is an ellipse, as in stock).

Still different from stock, by position in the pair (ours right):
1. Money row, left: stock's amount is about 7% larger than the other texts (digits 10.75 against 10 pixels); ours is
   the plain normal font. The amount and the sign differ by state (the stock frame's test profile has 500,000 with a
   euro sign; ours starts at "$0").
2. Panel, top right: stock's bed, "P" and "0 min" are red and its bar is empty, because that profile's driver is
   spent; ours is rested (white, full bar, "14 h"). The red state exists in ours but has no picture. There is no
   sleeping, so the time cannot be filled again.
3. Map, middle: stock paints the whole T-junction ahead of the truck and the road down to 55 pixels under the arrow;
   ours paints only the road piece the truck stands on (62 pixels long). The rule stock uses for what counts as
   driven around a parked truck is not known.
4. Map, right of the truck's road: ours draws a road from the crossroad down to the bottom right corner; stock has
   only a short stub under the crossroad there. Bottom left: stock's road under the truck bends left in one wide
   sweep to the left edge; ours shows a narrower branch that leaves the map at the bottom. Both are roads or junction
   parts the game keeps off its map or draws from the prefabs' map points; the lane graph has neither.
5. Map, top middle and above the junction: stock has the interstate shield "15" and a camera icon; ours has none.
6. Map, the crossroad's left half: ours is 2 to 3 pixels thinner than stock's and its upper edge has small steps where
   the junction's lane curves end.
7. Route band (job pictures): edges are stepped on diagonals (plain quads, no smoothing), and it covers one lane
   where the road band is several lanes wide. Stock's width is unknown without a stock picture.
8. Damage row with a trailer: stock adds the trailer's and the cargo's icon, percent and bar; ours always shows the
   truck's alone.
9. Clock: the weekday differs by state (stock's frame was taken after a time jump).

Same in both: panel, speed box, limit sign, clock place, zoom key, the two rows' place and size, the damage row's
icon, text and bar, the arrow's place and shape, the crossroad's row, the ramps' place and width.

Cost, 6 s at the Barstow spot on a shared GPU: overlay GPU mean 0.0097 ms, CPU build 19 us, 100 quads (before this
pass 0.0095 ms and 68 quads in the same kind of run). With a route: 0.0118 ms, 299 quads.

## Front end (`ots menu`, `ui/screen.rs`, `menu_*.rs`)

`ots menu [--continue] [--shot FILE] [--size WxH] [--do click:ID|type:TEXT|key:Enter|Left|Right,...] [--pause ROW]` opens the
stock front end in its own window (no world loaded). "Continue Career" hands over to `ots play` with the same flags
(`--continue` says a profile exists and skips the new-career steps). `--shot` renders one frame headless, after the
scripted clicks; `--pause ROW` renders the in-game pause menu over a flat colour.

- `screen.rs`: one `/ui/*.sii` layout script into items drawn with the game's own button and text templates
  (`/ui/template/*.sii`), strings from `/locale`. Design space 1440 x 900, scaled to fit and centred.
- `menu_main.rs`: `/ui/launchpad.sii`. Extras list, news panel and World of Trucks notices are hidden.
- `menu_profile.rs`: name (`profile_create.sii`), company (`profile_company.sii`), home garage (`hq_selection.sii`),
  truck (`truck_preference.sii`), "Ready to start your first job?" (`message_box.sii`) into `NewCareer`, which the saves
  lane writes (`NewCareer::save` is a stub).
- `menu_pause.rs`: Escape in `ots play` (hooks in `controls.rs`, `play.rs`): top bar and Menu popup over the frozen world.
  Mouse and keyboard; the clock stops.

Defects against stock (positions in design units, y up): the 3D backdrops (main menu truck, garage, HQ map, 3D truck)
are missing, so every screen is on black or the frozen world; window and popup backgrounds (`txt.window.bcg_rect4`,
`txt.burger_menu.bcg`) draw as thin lines or not at all; the avatar slot (605..835 x 649..349) is a grey placeholder;
the top bar's values and the main menu's profile and news widgets are empty; the pause menu lacks the bottom bar and
the system popup's icons; Options, Load Game, Title Screen, Driving Academy, DLC Browser, Mods and Extras are not built;
settings screens are not built. Open stock-behaviour questions: `run/lanes/re-questions.md` (menus).
