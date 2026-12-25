//! A top-down drawing of the lanes around a spot, for checking a junction by eye.

use std::fmt::Write as _;

use crate::{Graph, eflag, kind, link};

/// Draws every lane with a point within `radius` meters of `center` (x, z).
/// North is up. Road lanes are blue, prefab curves orange (red when they
/// carry a signal slot), lanes road vehicles do not use gray. Each lane has an
/// arrow at its middle and its edge id; a dot marks where a lane continues
/// into another, a dashed line a lane change.
pub fn draw(g: &Graph, center: [f64; 2], radius: f64) -> String {
    let size = 1400.0;
    let scale = size / (2.0 * radius);
    let px = |p: [f64; 3]| ((p[0] - center[0] + radius) * scale, (p[2] - center[1] + radius) * scale);
    let mut s = String::new();
    let _ = writeln!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}" font-family="sans-serif">"#);
    let _ = writeln!(s, r##"<rect width="100%" height="100%" fill="#fbfbf8"/>"##);
    let _ = writeln!(s, r##"<text x="10" y="20" font-size="14" fill="#333">{} around x {:.1} z {:.1}, radius {radius} m, north up; blue road lanes, orange prefab curves (red: signal slot)</text>"##, g.map, center[0], center[1]);
    let mut shown: Vec<u32> = Vec::new();
    for (id, e) in g.edges.iter().enumerate() {
        if e.kind >= kind::FERRY {
            continue;
        }
        let near = (0..usize::from(e.point_count)).any(|i| {
            let p = g.point(id as u32, i);
            (p[0] - center[0]).abs() <= radius && (p[2] - center[1]).abs() <= radius
        });
        if near {
            shown.push(id as u32);
        }
    }
    let middle = |id: u32| -> ([f64; 3], [f64; 3]) {
        let e = &g.edges[id as usize];
        let n = usize::from(e.point_count);
        let mut left = f64::from(e.length) * 0.5;
        for i in 0..n - 1 {
            let (a, b) = (g.point(id, i), g.point(id, i + 1));
            let len = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            if left <= len || i == n - 2 {
                let t = if len > 0.0 { (left / len).min(1.0) } else { 0.0 };
                return ([a[0] + (b[0] - a[0]) * t, 0.0, a[2] + (b[2] - a[2]) * t], [(b[0] - a[0]) / len.max(1e-9), 0.0, (b[2] - a[2]) / len.max(1e-9)]);
            }
            left -= len;
        }
        (g.point(id, 0), [1.0, 0.0, 0.0])
    };
    for &id in &shown {
        let e = &g.edges[id as usize];
        let color = if e.flags & eflag::NOT_ROAD_LANE != 0 {
            "#999999"
        } else if e.kind == kind::ROAD {
            "#2f6fb5"
        } else if e.semaphore >= 0 {
            "#cc2222"
        } else {
            "#e08a1e"
        };
        let mut d = String::new();
        for i in 0..usize::from(e.point_count) {
            let (x, y) = px(g.point(id, i));
            let _ = write!(d, "{}{x:.1},{y:.1} ", if i == 0 { "M" } else { "L" });
        }
        let _ = writeln!(s, r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{:.1}" stroke-opacity="0.8"/>"#, (scale * 0.5).clamp(1.0, 4.0));
        let (m, t) = middle(id);
        let (x, y) = px(m);
        let a = (scale * 1.6).clamp(4.0, 12.0);
        let (bx, by) = (x - t[0] * a, y - t[2] * a);
        let _ = writeln!(s, r#"<polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{color}"/>"#, x + t[0] * a * 0.6, y + t[2] * a * 0.6, bx - t[2] * a * 0.5, by + t[0] * a * 0.5, bx + t[2] * a * 0.5, by - t[0] * a * 0.5);
        let _ = writeln!(s, r##"<text x="{:.1}" y="{:.1}" font-size="9" fill="#222">{id}</text>"##, x + 4.0, y - 4.0);
        for &v in g.successors(id) {
            let to = link::edge(v);
            if link::kind(v) == link::CONTINUE {
                let (x, y) = px(g.point(to, 0));
                let _ = writeln!(s, r##"<circle cx="{x:.1}" cy="{y:.1}" r="2.2" fill="#1a8f3c"/>"##);
            } else if to > id {
                let ((x0, y0), (x1, y1)) = (px(middle(id).0), px(middle(to).0));
                let _ = writeln!(s, r##"<line x1="{x0:.1}" y1="{y0:.1}" x2="{x1:.1}" y2="{y1:.1}" stroke="#555" stroke-width="1" stroke-dasharray="3 3"/>"##);
            }
        }
        if e.flags & eflag::DEAD_END != 0 {
            let (x, y) = px(g.point(id, usize::from(e.point_count) - 1));
            let _ = writeln!(s, r##"<rect x="{:.1}" y="{:.1}" width="6" height="6" fill="#000"/>"##, x - 3.0, y - 3.0);
        }
    }
    let _ = writeln!(s, "</svg>");
    s
}

/// One line per lane in the drawing: what it is and what follows it.
pub fn listing(g: &Graph, center: [f64; 2], radius: f64) -> String {
    let mut s = String::new();
    for (id, e) in g.edges.iter().enumerate() {
        if e.kind >= kind::FERRY {
            continue;
        }
        let a = g.point(id as u32, 0);
        let b = g.point(id as u32, usize::from(e.point_count) - 1);
        if ((a[0] - center[0]).abs() > radius || (a[2] - center[1]).abs() > radius) && ((b[0] - center[0]).abs() > radius || (b[2] - center[1]).abs() > radius) {
            continue;
        }
        let what = if e.kind == kind::ROAD {
            format!("road {:x} flags {:#x} look {} lane {}{} {}", g.items[e.item as usize].uid, g.items[e.item as usize].aux, g.looks.get(usize::from(e.def)).map_or("?", |l| g.name(l.name)), e.lane, if e.flags & eflag::REVERSE != 0 { " (second to first node)" } else { "" }, g.name(u32::from(e.lane_type)))
        } else {
            format!("prefab {} curve {} flags {:#x} priority {} blinker {} signal {} rule {}", g.name(u32::from(e.def)), e.lane, e.curve_flags, e.priority(), e.blinker(), e.semaphore, if e.traffic_rule == u16::MAX { "-" } else { g.name(u32::from(e.traffic_rule)) })
        };
        let next: Vec<String> = g.successors(id as u32).iter().map(|&v| format!("{}{}", ["", "left:", "right:", ""][link::kind(v) as usize], link::edge(v))).collect();
        let _ = writeln!(s, "{id:>8} {}{}{} {:>7.1} m  ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1})  {what}  next [{}]", if e.flags & eflag::MAIN != 0 { "M" } else if e.flags & eflag::FROM_MAIN != 0 { "f" } else if e.flags & eflag::TO_MAIN != 0 { "t" } else { "-" }, if e.flags & eflag::LEFT_HAND != 0 { "L" } else { "-" }, if e.flags & eflag::OFF_NETWORK != 0 { "X" } else { "-" }, e.length, a[0], a[1], a[2], b[0], b[1], b[2], next.join(" "));
    }
    s
}
