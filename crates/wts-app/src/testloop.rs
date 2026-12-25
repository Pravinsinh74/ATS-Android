//! Test map loop hook (testloop.rs, docs/testmap.md): `ots play --script --route-loop FILE [--laps N]`
//! drives the closed loop of the test map; `--loop-part FROM:LEGS` drives only LEGS legs of it
//! starting at pose FROM (1 is the first), so a lap can be split into runs that each fit a job. FILE is the `testmap.json` that `wts-testmap build`
//! writes; its poses, one per piece, are the points the route goes through in order.

use anyhow::{Context, Result, bail};
use wts_nav::Graph;

/// The lane route through every pose and back to the first, `laps` times, and a note for the log.
pub fn plan(graph: &Graph, file: &str, laps: usize, part: Option<&str>) -> Result<(Vec<u32>, String)> {
    let text = std::fs::read_to_string(file).with_context(|| file.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).with_context(|| file.to_string())?;
    let poses: Vec<[f64; 3]> = v["poses"]
        .as_array()
        .context("testmap.json has no poses")?
        .iter()
        .filter_map(|p| {
            let a = p["position"].as_array()?;
            let f = p["facing"].as_array()?;
            // A few metres ahead of the node and half a lane to the right of the centre line, so the
            // point lies on the lane of the piece's own road that runs the loop's way.
            let (fx, fz) = (f[0].as_f64()?, f[1].as_f64()?);
            Some([a[0].as_f64()? + fx * 4.0 - fz * 2.25, a[1].as_f64()?, a[2].as_f64()? + fz * 4.0 + fx * 2.25])
        })
        .collect();
    if poses.len() < 2 {
        bail!("{file}: a loop needs at least two poses");
    }
    let hits: Vec<wts_nav::query::Hit> = poses
        .iter()
        // Any lane: the loop is its own small network beside the city piece's street grid.
        .map(|p| graph.nearest(*p, 1.0).with_context(|| format!("no lane at loop pose {p:?}")))
        .collect::<Result<_>>()?;
    let mut scratch = wts_nav::query::RouteScratch::default();
    let mut path = Vec::new();
    let mut lap: Vec<u32> = Vec::new();
    let mut length = 0.0;
    let (first, legs) = match part {
        Some(p) => {
            let (a, b) = p.split_once(':').context("--loop-part FROM:LEGS")?;
            let (a, b): (usize, usize) = (a.parse().context("--loop-part FROM")?, b.parse().context("--loop-part LEGS")?);
            if a == 0 || a > hits.len() || b == 0 || b > hits.len() {
                bail!("--loop-part {p}: the loop has {} poses", hits.len());
            }
            (a - 1, b)
        }
        None => (0, hits.len()),
    };
    for i in (first..first + legs).map(|i| i % hits.len()) {
        let (from, to) = (hits[i], hits[(i + 1) % hits.len()]);
        let info = graph.route(from, to, &mut scratch, &mut path).with_context(|| format!("no lane route from loop pose {} to the next", i + 1))?;
        length += info.length;
        for &e in &path {
            if lap.last() != Some(&e) {
                lap.push(e);
            }
        }
    }
    let mut route = Vec::with_capacity(lap.len() * laps);
    for _ in 0..if part.is_some() { 1 } else { laps.max(1) } {
        for &e in &lap {
            if route.last() != Some(&e) {
                route.push(e);
            }
        }
    }
    let note = match part {
        Some(p) => format!("part {p} of the loop: {:.2} km over {} lanes", length / 1000.0, lap.len()),
        None => format!("loop of {:.2} km over {} lanes, {} laps", length / 1000.0, lap.len(), laps.max(1)),
    };
    Ok((route, note))
}
