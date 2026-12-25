//! `wts-baseline straights`: the longest straight, level lane runs of a map.
//!
//! A run is a chain of lane edges of the nav graph (`wts-nav`), each followed by its
//! first continuation. It grows while every point stays within `--lat` metres of the
//! chord from its first to its last point and the heights stay within `--dy` metres.

use std::path::Path;

use anyhow::{Context, Result};
use wts_nav::{Graph, cache, eflag, kind};

pub struct Run {
    pub length: f64,
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub y_min: f64,
    pub y_max: f64,
    pub lateral: f64,
    pub edges: usize,
    pub prefab_edges: usize,
    pub signals: usize,
    pub speed_kph: u8,
    pub first_edge: u32,
    pub last_edge: u32,
}

fn lateral(points: &[[f64; 3]], end: [f64; 3]) -> f64 {
    let a = points[0];
    let (dx, dz) = (end[0] - a[0], end[2] - a[2]);
    let len = (dx * dx + dz * dz).sqrt();
    if len < 1.0 {
        return 0.0;
    }
    points.iter().map(|p| (((p[0] - a[0]) * dz - (p[2] - a[2]) * dx) / len).abs()).fold(0.0, f64::max)
}

fn run_from(g: &Graph, first: u32, lat: f64, dy: f64, radius: f64) -> Run {
    // With a radius: the chord test is off and the turn between chords of 25 m or more is limited.
    let mut visited: Vec<u32> = Vec::new();
    let mut chord: Option<([f64; 3], Option<f64>)> = None;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let (mut y_min, mut y_max) = (f64::MAX, f64::MIN);
    let (mut edges, mut prefab_edges, mut signals) = (0, 0, 0);
    let mut speed = g.edges[first as usize].speed_kph;
    let (mut edge, mut last_edge) = (first, first);
    let mut length = 0.0;
    'walk: loop {
        let e = &g.edges[edge as usize];
        if e.kind > kind::PREFAB || e.flags & eflag::NOT_ROAD_LANE != 0 {
            break;
        }
        let mark = (points.len(), y_min, y_max, length);
        for i in 0..e.point_count as usize {
            let p = g.point(edge, i);
            let (lo, hi) = (y_min.min(p[1]), y_max.max(p[1]));
            let mut bent = false;
            if radius > 0.0 {
                match &mut chord {
                    None => chord = Some((p, None)),
                    Some((from, heading)) => {
                        let (dx, dz) = (p[0] - from[0], p[2] - from[2]);
                        let d = (dx * dx + dz * dz).sqrt();
                        if d >= 25.0 {
                            let h = dx.atan2(dz);
                            if let Some(h0) = *heading {
                                let turn = (h - h0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                                bent = turn.abs() > d / radius;
                            }
                            (*from, *heading) = (p, Some(h));
                        }
                    }
                }
            } else {
                bent = !points.is_empty() && lateral(&points, p) > lat;
            }
            if hi - lo > dy || bent {
                // A run ends on a whole edge.
                points.truncate(mark.0);
                (y_min, y_max, length) = (mark.1, mark.2, mark.3);
                break 'walk;
            }
            if let Some(q) = points.last() {
                length += ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            }
            (y_min, y_max) = (lo, hi);
            points.push(p);
        }
        edges += 1;
        prefab_edges += usize::from(e.kind == kind::PREFAB);
        signals += usize::from(e.has_signal());
        if e.speed_kph != 0 {
            speed = if speed == 0 { e.speed_kph } else { speed.min(e.speed_kph) };
        }
        last_edge = edge;
        visited.push(edge);
        match g.first_continuation(edge) {
            Some(n) if edges < 4000 && !visited.contains(&n) => edge = n,
            _ => break,
        }
    }
    let start = points.first().copied().unwrap_or_default();
    let end = points.last().copied().unwrap_or_default();
    let lateral = if points.len() > 2 { lateral(&points, end) } else { 0.0 };
    Run { length, start, end, y_min, y_max, lateral, edges, prefab_edges, signals, speed_kph: speed, first_edge: first, last_edge }
}

pub fn find(g: &Graph, lat: f64, dy: f64, radius: f64, keep: usize) -> Vec<Run> {
    let mut runs: Vec<Run> = (0..g.edges.len() as u32)
        .filter(|&e| {
            let x = &g.edges[e as usize];
            x.kind == kind::ROAD && x.flags & (eflag::NOT_ROAD_LANE | eflag::OFF_NETWORK) == 0 && x.flags & eflag::MAIN != 0
        })
        .map(|e| run_from(g, e, lat, dy, radius))
        .filter(|r| r.length > 500.0)
        .collect();
    runs.sort_by(|a, b| b.length.total_cmp(&a.length));
    // The same stretch is found again from each of its later edges: keep the longest per end.
    let mut seen = std::collections::HashSet::new();
    runs.retain(|r| seen.insert(r.last_edge));
    runs.truncate(keep);
    runs
}

pub fn main(game: &Path, lat: f64, dy: f64, radius: f64, keep: usize) -> Result<()> {
    let path = cache::path_for(game)?;
    let g = cache::load(&path).with_context(|| format!("{}: build it with `wts-nav build`", path.display()))?;
    println!("map {}, {} edges; runs within {lat} m of their chord and {dy} m of height", g.map, g.edges.len());
    println!("length m | start x,y,z | forward x,z | end x,z | height range m | lateral m | edges (prefab, signals) | limit km/h | first edge");
    for r in find(&g, lat, dy, radius, keep) {
        let (dx, dz) = (r.end[0] - r.start[0], r.end[2] - r.start[2]);
        let l = (dx * dx + dz * dz).sqrt();
        println!(
            "{:8.0} | {:.1},{:.2},{:.1} | {:.4},{:.4} | {:.1},{:.1} | {:.2}..{:.2} | {:.2} | {} ({}, {}) | {} | {}",
            r.length, r.start[0], r.start[1], r.start[2], dx / l, dz / l, r.end[0], r.end[2], r.y_min, r.y_max, r.lateral, r.edges, r.prefab_edges, r.signals, r.speed_kph, r.first_edge
        );
    }
    Ok(())
}
