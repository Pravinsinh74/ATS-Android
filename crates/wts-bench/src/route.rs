//! The route: a polyline of world positions with a speed per point.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "wts-bench-route";
pub const VERSION: u32 = 1;
pub const METERS_PER_MILE: f64 = 1609.344;
/// Real metres per map metre on the ATS map (see the crate docs for the source).
pub const ATS_MAP_SCALE: f64 = 20.0;
/// Largest allowed distance between neighbouring route points (metres).
pub const MAX_GAP_M: f64 = 25.0;
/// The gate route must fly in at most this many seconds at its speed scale.
pub const GATE_SECONDS: f64 = 600.0;
/// The gate route flies at this multiple of the truck-like speeds in the file.
pub const GATE_SPEED_SCALE: f64 = 4.0;
/// Shortest gate route accepted by `route --check` (kilometres of map).
pub const GATE_MIN_KM: f64 = 40.0;
/// A city route must fly in at most this many seconds at its speed scale.
pub const CITY_SECONDS: f64 = 300.0;
/// City routes fly at this multiple of the truck-like speeds in the file.
pub const CITY_SPEED_SCALE: f64 = 2.0;
/// Shortest city route accepted by the checks (kilometres of map).
pub const CITY_MIN_KM: f64 = 3.0;
/// Names of city routes start with this; `route --check` then uses the city limits.
pub const CITY_PREFIX: &str = "ats-city-";
/// The M0 compare spot at Barstow (x, z).
pub const BARSTOW: [f64; 2] = [-95850.0, 12555.0];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub map: String,
    pub map_scale: f64,
    pub camera_height_m: f64,
    pub look_ahead_m: f64,
    pub max_gap_m: f64,
    /// Polyline length in map metres.
    pub length_m: f64,
    /// `length_m / 1000`: kilometres of map, the unit route targets are set in.
    pub map_length_km: f64,
    /// `length_m / 1609.344`: statute miles of map.
    pub map_length_mi: f64,
    /// `length_m * map_scale / 1609.344`: the miles the game would show.
    pub game_length_mi: f64,
    pub points: Vec<[f64; 3]>,
    pub speed_mps: Vec<f32>,
    /// The camera flies at `speed_mps * speed_scale`. Above 1 the fly-through
    /// loads the map faster than a truck could reach it.
    #[serde(default = "one")]
    pub speed_scale: f64,
    /// Distance along the route at each point (rebuilt on load).
    #[serde(skip)]
    cum: Vec<f64>,
}

fn one() -> f64 {
    1.0
}

pub fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// What `route --check` measures.
#[derive(Debug, Clone)]
pub struct Check {
    pub points: usize,
    pub length_m: f64,
    pub map_km: f64,
    /// Distinct 4 km map sectors the points fall in.
    pub sectors: usize,
    pub max_gap_m: f64,
    pub max_gap_index: usize,
    /// Closest approach to the Barstow spot on the ground plane (metres).
    pub barstow_m: f64,
    pub min_speed: f32,
    pub max_speed: f32,
    pub problems: Vec<String>,
}

impl Route {
    /// Builds a route from points and speeds; lengths are measured here.
    pub fn new(name: &str, map: &str, map_scale: f64, points: Vec<[f64; 3]>, speed_mps: Vec<f32>) -> Self {
        let mut r = Route {
            format: FORMAT.into(),
            version: VERSION,
            name: name.into(),
            map: map.into(),
            map_scale,
            camera_height_m: 3.5,
            look_ahead_m: 40.0,
            max_gap_m: MAX_GAP_M,
            length_m: 0.0,
            map_length_km: 0.0,
            map_length_mi: 0.0,
            game_length_mi: 0.0,
            points,
            speed_mps,
            speed_scale: 1.0,
            cum: Vec::new(),
        };
        r.prepare();
        r.length_m = r.measured_m();
        r.map_length_km = r.length_m / 1000.0;
        r.map_length_mi = r.length_m / METERS_PER_MILE;
        r.game_length_mi = r.length_m * r.map_scale / METERS_PER_MILE;
        r
    }

    fn prepare(&mut self) {
        self.cum.clear();
        self.cum.reserve(self.points.len());
        let mut s = 0.0;
        for (i, p) in self.points.iter().enumerate() {
            if i > 0 {
                s += dist(self.points[i - 1], *p);
            }
            self.cum.push(s);
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        let mut r: Route = serde_json::from_str(&text).with_context(|| path.display().to_string())?;
        if r.format != FORMAT || r.version != VERSION {
            bail!("{}: not a {FORMAT} version {VERSION} file", path.display());
        }
        if r.points.len() < 2 || r.speed_mps.len() != r.points.len() {
            bail!("{}: needs at least 2 points and one speed per point", path.display());
        }
        r.prepare();
        Ok(r)
    }

    /// Writes the file by hand: one point per line, millimetre precision.
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut s = String::with_capacity(self.points.len() * 40 + 1024);
        let _ = writeln!(s, "{{");
        let _ = writeln!(s, "  \"format\": \"{}\",", self.format);
        let _ = writeln!(s, "  \"version\": {},", self.version);
        let _ = writeln!(s, "  \"name\": {},", serde_json::to_string(&self.name)?);
        let _ = writeln!(s, "  \"map\": {},", serde_json::to_string(&self.map)?);
        let _ = writeln!(s, "  \"map_scale\": {:?},", self.map_scale);
        let _ = writeln!(s, "  \"camera_height_m\": {:?},", self.camera_height_m);
        let _ = writeln!(s, "  \"look_ahead_m\": {:?},", self.look_ahead_m);
        let _ = writeln!(s, "  \"max_gap_m\": {:?},", self.max_gap_m);
        let _ = writeln!(s, "  \"speed_scale\": {:?},", self.speed_scale);
        let _ = writeln!(s, "  \"length_m\": {:.3},", self.length_m);
        let _ = writeln!(s, "  \"map_length_km\": {:.3},", self.map_length_km);
        let _ = writeln!(s, "  \"map_length_mi\": {:.3},", self.map_length_mi);
        let _ = writeln!(s, "  \"game_length_mi\": {:.3},", self.game_length_mi);
        let _ = writeln!(s, "  \"points\": [");
        for (i, p) in self.points.iter().enumerate() {
            let comma = if i + 1 < self.points.len() { "," } else { "" };
            let _ = writeln!(s, "    [{:.3},{:.3},{:.3}]{comma}", p[0], p[1], p[2]);
        }
        let _ = writeln!(s, "  ],");
        let _ = write!(s, "  \"speed_mps\": [");
        for (i, v) in self.speed_mps.iter().enumerate() {
            if i % 16 == 0 {
                let _ = write!(s, "\n    ");
            }
            let comma = if i + 1 < self.speed_mps.len() { "," } else { "" };
            let _ = write!(s, "{v:.1}{comma}");
        }
        let _ = writeln!(s, "\n  ]\n}}");
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        std::fs::write(path, s).with_context(|| path.display().to_string())
    }

    /// Distance along the route at point `i` (map metres).
    pub fn distance_at(&self, i: usize) -> f64 {
        self.cum[i]
    }

    /// Polyline length measured from the points (not the stored field).
    pub fn measured_m(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0)
    }

    /// Flight time at `speed_mps * speed_scale` (seconds).
    pub fn duration_s(&self) -> f64 {
        let truck: f64 = (1..self.points.len())
            .map(|i| {
                let v = f64::from(self.speed_mps[i - 1] + self.speed_mps[i]) * 0.5;
                (self.cum[i] - self.cum[i - 1]) / v.max(MIN_SPEED)
            })
            .sum();
        truck / self.speed_scale
    }

    /// Position and flight speed (scale applied) at distance `s` along the route. `cursor` is the
    /// caller's segment index from the last call (start it at 0); it only moves
    /// forward, so walking the route costs O(1) per call and never allocates.
    pub fn at(&self, s: f64, cursor: &mut usize) -> ([f64; 3], f64) {
        let last = self.points.len() - 1;
        let s = s.clamp(0.0, self.cum[last]);
        let mut i = (*cursor).min(last - 1);
        if self.cum[i] > s {
            i = 0;
        }
        while i + 1 < last && self.cum[i + 1] < s {
            i += 1;
        }
        *cursor = i;
        let seg = self.cum[i + 1] - self.cum[i];
        let t = if seg > 0.0 { (s - self.cum[i]) / seg } else { 0.0 };
        let (a, b) = (self.points[i], self.points[i + 1]);
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        let v = f64::from(self.speed_mps[i]) + f64::from(self.speed_mps[i + 1] - self.speed_mps[i]) * t;
        (p, v.max(MIN_SPEED) * self.speed_scale)
    }

    /// Measures the route and lists what is wrong with it.
    pub fn check(&self, min_map_km: f64, max_seconds: f64) -> Check {
        let mut c = Check {
            points: self.points.len(),
            length_m: self.measured_m(),
            map_km: self.measured_m() / 1000.0,
            sectors: 0,
            max_gap_m: 0.0,
            max_gap_index: 0,
            barstow_m: f64::INFINITY,
            min_speed: f32::INFINITY,
            max_speed: 0.0,
            problems: Vec::new(),
        };
        for (i, p) in self.points.iter().enumerate() {
            if !p.iter().all(|v| v.is_finite()) {
                c.problems.push(format!("point {i} is not finite"));
            }
            if i > 0 {
                let g = dist(self.points[i - 1], *p);
                if g > c.max_gap_m {
                    (c.max_gap_m, c.max_gap_index) = (g, i);
                }
            }
            c.barstow_m = c.barstow_m.min(((p[0] - BARSTOW[0]).powi(2) + (p[2] - BARSTOW[1]).powi(2)).sqrt());
        }
        for &v in &self.speed_mps {
            c.min_speed = c.min_speed.min(v);
            c.max_speed = c.max_speed.max(v);
        }
        let mut sectors: Vec<(i32, i32)> = self.points.iter().map(|p| ((p[0] / 4000.0).floor() as i32, (p[2] / 4000.0).floor() as i32)).collect();
        sectors.sort_unstable();
        sectors.dedup();
        c.sectors = sectors.len();
        if c.map_km < min_map_km {
            c.problems.push(format!("length {:.2} km of map is under {min_map_km} km", c.map_km));
        }
        if self.duration_s() > max_seconds {
            c.problems.push(format!("flight time {:.0} s is over {max_seconds} s", self.duration_s()));
        }
        if !(self.speed_scale > 0.0) {
            c.problems.push("speed_scale must be positive".into());
        }
        if c.max_gap_m > self.max_gap_m {
            c.problems.push(format!("gap {:.2} m before point {} is over {} m", c.max_gap_m, c.max_gap_index, self.max_gap_m));
        }
        if self.speed_mps.len() != self.points.len() {
            c.problems.push("speed_mps and points differ in length".into());
        }
        if !(c.min_speed > 0.0) {
            c.problems.push("a speed is zero, negative or not a number".into());
        }
        if (self.length_m - c.length_m).abs() > 1.0 {
            c.problems.push(format!("stored length_m {:.1} differs from measured {:.1}", self.length_m, c.length_m));
        }
        c
    }
}

/// Floor on the camera speed so a fly-through always ends (m/s).
pub const MIN_SPEED: f64 = 1.0;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn straight(n: usize, step: f64) -> Route {
        let pts = (0..n).map(|i| [i as f64 * step, 10.0, 0.0]).collect();
        Route::new("test", "none", ATS_MAP_SCALE, pts, vec![30.0; n])
    }

    #[test]
    fn length_gap_and_sampling() {
        let r = straight(101, 20.0);
        assert!((r.length_m - 2000.0).abs() < 1e-9);
        assert!((r.map_length_km - 2.0).abs() < 1e-9 && (r.map_length_mi - 2000.0 / METERS_PER_MILE).abs() < 1e-9);
        assert!((r.game_length_mi - 2000.0 * 20.0 / METERS_PER_MILE).abs() < 1e-9);
        let c = r.check(1.0, 100.0);
        assert!(c.problems.is_empty(), "{:?}", c.problems);
        assert!((c.max_gap_m - 20.0).abs() < 1e-9);
        let mut cur = 0;
        let (p, v) = r.at(1010.0, &mut cur);
        assert!((p[0] - 1010.0).abs() < 1e-9 && cur == 50 && (v - 30.0).abs() < 1e-9);
        let mut fast = r.clone();
        fast.speed_scale = 4.0;
        assert!((fast.at(1010.0, &mut 0).1 - 120.0).abs() < 1e-9);
        assert!((fast.duration_s() - r.duration_s() / 4.0).abs() < 1e-9);
        assert!(!fast.check(1.0, 10.0).problems.is_empty());
    }

    #[test]
    fn check_flags_short_and_gappy() {
        let mut r = straight(11, 20.0);
        assert!(!r.check(804.7, f64::INFINITY).problems.is_empty());
        r.points[5][0] += 400.0;
        r.prepare();
        assert!(r.check(0.0, f64::INFINITY).problems.iter().any(|p| p.contains("gap")));
    }

    #[test]
    fn save_load_round_trip() {
        let r = straight(40, 19.5);
        let path = std::env::temp_dir().join(format!("wts-bench-route-{}.json", std::process::id()));
        r.save(&path).unwrap();
        let back = Route::load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back.points, r.points);
        assert_eq!(back.speed_mps, r.speed_mps);
        assert!((back.measured_m() - r.length_m).abs() < 1e-6);
    }
}
