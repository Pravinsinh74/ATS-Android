//! Traffic Area map items, for the density rules and the urban flag (spec
//! `traffic.md` 3.3, 3.4; `train-spawning.md` Answers 1; `hookup-conditions.md` 1).
//!
//! An area covers a ground point that is inside its node polygon, or within
//! `range` of its node when `range` > 0. Ours, not stock: the "replace lane
//! rules" flag is not read (the map reader does not expose it yet).

use wts_formats::map::ItemData;
use wts_formats::map::kdop::node_position;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    /// The rule token, `city_area`.
    pub rule: String,
    /// Node positions `[x, z]`.
    pub poly: Vec<[f64; 2]>,
    pub range: f64,
    /// `[min x, min z, max x, max z]`, grown by `range`.
    pub bounds: [f64; 4],
}

impl Area {
    pub fn new(rule: String, poly: Vec<[f64; 2]>, range: f64) -> Area {
        let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &poly {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        let r = range.max(0.0);
        Area { rule, poly, range, bounds: [b[0] - r, b[1] - r, b[2] + r, b[3] + r] }
    }

    pub fn covers(&self, p: [f64; 2]) -> bool {
        let b = self.bounds;
        if p[0] < b[0] || p[0] > b[2] || p[1] < b[1] || p[1] > b[3] || self.poly.is_empty() {
            return false;
        }
        if self.range > 0.0 {
            let n = self.poly[0];
            return (p[0] - n[0]).hypot(p[1] - n[1]) <= self.range;
        }
        // Even-odd ray test.
        let mut inside = false;
        let mut j = self.poly.len() - 1;
        for i in 0..self.poly.len() {
            let (a, c) = (self.poly[i], self.poly[j]);
            if (a[1] > p[1]) != (c[1] > p[1]) && p[0] < (c[0] - a[0]) * (p[1] - a[1]) / (c[1] - a[1]) + a[0] {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

/// The Traffic Areas of a loaded map part.
pub fn from_items(loaded: &wts_world::map::Loaded) -> Vec<Area> {
    let mut out = Vec::new();
    for item in &loaded.items {
        let ItemData::TrafficArea(t) = &item.data else { continue };
        let poly: Vec<[f64; 2]> = t.node_uids.iter().filter_map(|u| loaded.node(*u)).map(|n| {
            let p = node_position(n);
            [p[0], p[2]]
        }).collect();
        if !poly.is_empty() {
            out.push(Area::new(t.rule.to_string(), poly, f64::from(t.range)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygon_and_range_cover() {
        let a = Area::new("city_area".into(), vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]], 0.0);
        assert!(a.covers([50.0, 50.0]));
        assert!(!a.covers([150.0, 50.0]));
        let r = Area::new("x".into(), vec![[10.0, 10.0]], 30.0);
        assert!(r.covers([30.0, 10.0]));
        assert!(!r.covers([45.0, 10.0]));
    }
}
