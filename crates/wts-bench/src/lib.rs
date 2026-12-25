//! The M1 benchmark: a scripted fly-through route over the map's roads, a runner
//! that steps a camera along it and times every frame, and the gate that fails
//! a run with a slow frame or a regression.
//!
//! It does not depend on the renderer. The caller hands [`runner::fly`] a
//! callback that does one frame of work (stream, cull, draw) for a camera pose.
//!
//! # Route file (`bench/route-ats-gate.json`, format version 1)
//!
//! Our own data: positions only, no game content. One JSON object:
//!
//! | field | meaning |
//! |---|---|
//! | `format` | always `"wts-bench-route"` |
//! | `version` | `1` |
//! | `name`, `map` | route name and the map folder it was walked from (`usa`) |
//! | `map_scale` | real metres per map metre (ATS: 20); only used for `game_length_mi` |
//! | `camera_height_m` | camera height above the road points |
//! | `look_ahead_m` | the camera looks at the route point this far ahead |
//! | `max_gap_m` | no two neighbouring points are further apart than this |
//! | `length_m` | polyline length in map metres |
//! | `map_length_km` | `length_m / 1000`: kilometres of map, the unit route targets are set in |
//! | `map_length_mi` | `length_m / 1609.344`: statute miles of map |
//! | `game_length_mi` | `length_m * map_scale / 1609.344`: the miles the game would show |
//! | `points` | `[[x, y, z], ...]` f64 world metres, on the road surface, in travel order |
//! | `speed_mps` | one truck-like speed per point, map metres per second |
//! | `speed_scale` | the camera flies at `speed_mps * speed_scale` (1 if absent) |
//!
//! Axes are the map's: x east, y up, z south; the unit is the metre. `points`
//! is a connected polyline: consume it as `&[[f64; 3]]` ([`route::Route::points`]).
//!
//! # City set (`bench/cities/`)
//!
//! One short route per dense city centre, each its own run of at most 300 s
//! at `speed_scale` 2 and at least 3 km of map. `index.json` (format
//! `wts-bench-cities`, version 1) lists per city: `rank`, `name`, `file`,
//! `sector` (x, z; 4000 m sectors), `items` in that sector, `map_length_km`,
//! `flight_s`, `speed_scale`, and `start`: a road node on the route with
//! `position`, unit `forward`, `yaw_deg` (0 north = -Z, 90 east = +X) and
//! `route_m`, so the real game and the engine can be measured at one place.
//!
//! # Distances
//!
//! Every length in this crate is map distance: metres as stored in the map
//! files. The gate route is short on purpose (owner, 2026-12-05): the densest
//! sectors around Barstow and the roads between them, flown at 4 times truck
//! speed in at most 10 minutes. `route --check` requires at least 40 km of map
//! and at most 600 s of flight. Route miles printed by the
//! gate are map miles too (`route_m / 1609.344`).
//!
//! Game miles are a different, larger number, kept only as `game_length_mi`:
//! the ATS map is built at 1:20 outside cities, so one map metre stands for 20
//! real metres.
//! Source: SCS Software's statements of the ATS map scale as collected on the
//! Truck Simulator Wiki page "American Truck Simulator" (1:20; ETS2 is 1:19).
//!
//! # Frame log (format version 1)
//!
//! Written by [`runner::FrameLog::save`], read by the gate: `total_ms` and
//! `route_m` hold one value per frame, `systems` one named column of
//! milliseconds per system, `miles_per_m` turns `route_m` into map miles.

pub mod gate;
pub mod generate;
pub mod route;
pub mod runner;
