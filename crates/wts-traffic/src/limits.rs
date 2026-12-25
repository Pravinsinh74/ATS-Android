//! Country speed limits for the lane speed band (spec `traffic.md` 4, part B 2.1).
//!
//! `def/country/<state>/speed_limits.sii` gives, per vehicle speed class and
//! lane speed class, `limit` (rural), `urban_limit` and `max_limit`. A value
//! that is missing or <= 0 means "none" (`f32::INFINITY` here). The file's
//! values are mph in ATS (the caller says which) and are kept in m/s.
//!
//! The file layout is the one `wts-nav` already reads (`build.rs`
//! `load_limits`): one unit per vehicle class, named `*.car` or `*.truck`,
//! with parallel `lane_speed_class[]` and limit arrays.

use std::collections::HashMap;

use wts_formats::defs::units;
use wts_formats::vfs::Vfs;

/// One (vehicle class, lane class) entry, m/s; `INFINITY` = none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub rural: f32,
    pub urban: f32,
    pub max: f32,
}

impl Limit {
    pub const NONE: Limit = Limit { rural: f32::INFINITY, urban: f32::INFINITY, max: f32::INFINITY };

    /// The posted value P: `urban_limit` on urban lanes, else `limit`.
    pub fn posted(&self, urban: bool) -> f32 {
        if urban { self.urban } else { self.rural }
    }
}

/// The speed limits of every country, by country id and lane speed class.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    /// (country id, lane speed class) -> (car, truck).
    by: HashMap<(u8, String), (Limit, Limit)>,
}

fn value(v: Option<&str>, to_ms: f32) -> f32 {
    match v.and_then(|s| s.trim().parse::<f32>().ok()) {
        Some(x) if x > 0.0 => x * to_ms,
        _ => f32::INFINITY,
    }
}

impl Limits {
    /// Reads every country's table. `miles`: the files give mph (ATS), else km/h.
    pub fn load(vfs: &Vfs, miles: bool) -> Limits {
        let to_ms = if miles { 0.447_04 } else { 1.0 / 3.6 };
        let mut out = Limits::default();
        let (files, _) = vfs.list("def/country");
        for f in files.iter().filter(|f| f.ends_with(".sii") || f.ends_with(".sui")) {
            let stem = f.rsplit_once('.').map_or(f.as_str(), |x| x.0);
            let Some(id) = units(vfs, &format!("def/country/{f}")).iter().find_map(|u| u.get("country_id").and_then(|v| v.trim().parse::<u32>().ok())) else { continue };
            for u in units(vfs, &format!("def/country/{stem}/speed_limits.sii")) {
                let truck = u.name.ends_with(".truck");
                if !truck && !u.name.ends_with(".car") {
                    continue;
                }
                let rural: Vec<&str> = u.all("limit").collect();
                let urban: Vec<&str> = u.all("urban_limit").collect();
                let max: Vec<&str> = u.all("max_limit").collect();
                for (i, class) in u.all("lane_speed_class").enumerate() {
                    let l = Limit { rural: value(rural.get(i).copied(), to_ms), urban: value(urban.get(i).copied(), to_ms), max: value(max.get(i).copied(), to_ms) };
                    let slot = out.by.entry((id as u8, class.trim().to_string())).or_insert((Limit::NONE, Limit::NONE));
                    if truck {
                        slot.1 = l;
                    } else {
                        slot.0 = l;
                    }
                }
            }
        }
        out
    }

    pub fn insert(&mut self, country: u8, lane_class: &str, car: Limit, truck: Limit) {
        self.by.insert((country, lane_class.to_string()), (car, truck));
    }

    /// (car, truck) for a country and lane speed class; none when the table has no entry.
    pub fn get(&self, country: u8, lane_class: &str) -> (Limit, Limit) {
        self.by.get(&(country, lane_class.to_string())).copied().unwrap_or((Limit::NONE, Limit::NONE))
    }

    pub fn is_empty(&self) -> bool {
        self.by.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_zero_is_none_and_mph_converts() {
        assert_eq!(value(None, 1.0), f32::INFINITY);
        assert_eq!(value(Some("0"), 1.0), f32::INFINITY);
        assert!((value(Some("70"), 0.447_04) - 31.2928).abs() < 1e-3);
    }

    #[test]
    fn posted_picks_urban_on_urban_lanes() {
        let l = Limit { rural: 30.0, urban: 13.0, max: f32::INFINITY };
        assert_eq!((l.posted(false), l.posted(true)), (30.0, 13.0));
        let mut t = Limits::default();
        t.insert(3, "freeway", l, Limit::NONE);
        assert_eq!(t.get(3, "freeway").0, l);
        assert_eq!(t.get(4, "freeway").0, Limit::NONE);
    }
}
