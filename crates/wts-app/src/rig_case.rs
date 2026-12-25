//! A delivery place's case for the way planned with the trailer, written when `OTS_RIG_DUMP` names a folder: the
//! place, the rig's pose and shape, and the delivery yard's grid. The ignored test `replay_rig_case` plans it again
//! from the file `OTS_RIG_CASE` names, so a change to the planner is tried in seconds instead of a run of the job.

use std::fmt::Write as _;

use wts_freight::yard::YardGrid;

use super::{Pose, RigShape};

pub fn text(n: [f64; 2], ax: [f64; 2], (me, f, tail): Pose, rig: RigShape, g: &YardGrid) -> String {
    let mut s = String::new();
    let head = [n[0], n[1], ax[0], ax[1], me[0], me[1], f[0], f[1], tail[0], tail[1], rig.rear, rig.front, rig.wb, rig.max_steer, rig.turn];
    let _ = writeln!(s, "{}", head.map(|v| v.to_string()).join(" "));
    let _ = writeln!(s, "{} {} {} {}", g.origin_xz[0], g.origin_xz[1], g.step, g.n);
    s.extend(g.blocked.iter().map(|&b| if b { '1' } else { '0' }));
    s
}

#[cfg(test)]
pub struct Case {
    pub n: [f64; 2],
    pub ax: [f64; 2],
    pub at: Pose,
    pub rig: RigShape,
    pub g: YardGrid,
}

#[cfg(test)]
pub fn parse(s: &str) -> Option<Case> {
    let mut lines = s.lines();
    let h: Vec<f64> = lines.next()?.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let o: Vec<f64> = lines.next()?.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    let blocked = lines.next()?.bytes().map(|b| b == b'1').collect();
    Some(Case {
        n: [h[0], h[1]],
        ax: [h[2], h[3]],
        at: ([h[4], h[5]], [h[6], h[7]], [h[8], h[9]]),
        rig: RigShape { rear: h[10], front: h[11], wb: h[12], max_steer: h[13], turn: h.get(14).copied().unwrap_or(0.0) },
        g: YardGrid::new([o[0], o[1]], o[2], o[3] as usize, blocked),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{HITCH_COS, TRAILER_CLEAR_M, TRAILER_OVERHANG_M, TURN_CLEAR_M, parked, rig_way};
    use super::*;

    /// The grid a metre a character within 50 m of the middle of the place and the truck (z down the page), the place
    /// `P`, its axis 10 m out `a`, the truck's start `T` and its tail `s`, rear axles the search reached `,`, and a
    /// found way's rear axles (`>` forwards, `<` backing) and last tail `t`.
    fn picture(c: &Case, way: &[rig_way::WayPt], seen: &[[f64; 2]]) -> String {
        let (half, n) = (50.0, 101);
        let mid = [(c.n[0] + c.at.0[0]) / 2.0, (c.n[1] + c.at.0[1]) / 2.0];
        let mut rows = vec![vec![b'.'; n]; n];
        let cell = |p: [f64; 2]| {
            let (x, z) = ((p[0] - mid[0] + half).round(), (p[1] - mid[1] + half).round());
            (x >= 0.0 && z >= 0.0 && (x as usize) < n && (z as usize) < n).then_some((x as usize, z as usize))
        };
        for (i, &b) in c.g.blocked.iter().enumerate() {
            let p = [c.g.origin_xz[0] + ((i % c.g.n) as f64 + 0.5) * c.g.step, c.g.origin_xz[1] + ((i / c.g.n) as f64 + 0.5) * c.g.step];
            if b && let Some((x, z)) = cell(p) {
                rows[z][x] = b'#';
            }
        }
        let mut mark = |p: [f64; 2], ch: u8| {
            if let Some((x, z)) = cell(p) {
                rows[z][x] = ch;
            }
        };
        for &p in seen {
            mark(p, b',');
        }
        for w in way {
            mark(w.q, if w.reverse { b'<' } else { b'>' });
        }
        if let Some(w) = way.last() {
            mark(w.t, b't');
        }
        mark(c.at.0, b'T');
        mark(c.at.2, b's');
        mark(c.n, b'P');
        mark([c.n[0] + c.ax[0] * 10.0, c.n[1] + c.ax[1] * 10.0], b'a');
        rows.into_iter().map(|r| String::from_utf8(r).unwrap_or_default() + "\n").collect()
    }

    #[test]
    #[ignore = "needs a case file written by a run with OTS_RIG_DUMP"]
    fn replay_rig_case() {
        let path = std::env::var("OTS_RIG_CASE").expect("OTS_RIG_CASE names a case file");
        let c = parse(&std::fs::read_to_string(path).expect("the case file reads")).expect("the case file parses");
        let (me, f, tail) = c.at;
        let axle = [me[0] - f[0] * c.rig.rear, me[1] - f[1] * c.rig.rear];
        let len = (axle[0] - tail[0]).hypot(axle[1] - tail[1]).max(1.0);
        let pivot = if c.rig.turn > 0.0 { c.rig.turn.min(len) } else { (len - TRAILER_OVERHANG_M).max(len * 0.6) };
        // `OTS_RIG_CLEARS` tries other clearances, "truck/trailer,truck/trailer" (default the driver's own).
        let clears = std::env::var("OTS_RIG_CLEARS").unwrap_or_else(|_| format!("{TURN_CLEAR_M}/{TRAILER_CLEAR_M}"));
        let mut found = Vec::new();
        for pair in clears.split(',') {
            let (truck_clear, trailer_clear) = pair.split_once('/').map(|(a, b)| (a.parse().unwrap_or(TURN_CLEAR_M), b.parse().unwrap_or(TRAILER_CLEAR_M))).unwrap_or((TURN_CLEAR_M, TRAILER_CLEAR_M));
            let r = rig_way::Rig { rear: c.rig.rear, front: c.rig.front, wb: c.rig.wb, max_steer: c.rig.max_steer, pivot, truck_clear, trailer_clear, hitch_cos: HITCH_COS };
            let t0 = std::time::Instant::now();
            let way = rig_way::plan_in(&c.g, r, c.at, parked(c.n, c.ax, c.rig.rear, len));
            print!("clearances {truck_clear}/{trailer_clear}: searched in {:.0} ms; ", t0.elapsed().as_secs_f64() * 1000.0);
            match way {
                Ok(w) => {
                    println!("a way of {} steps, {} backing", w.len() - 1, w.iter().skip(1).filter(|p| p.reverse).count());
                    found = w;
                }
                Err(e) => println!("no way: {e}"),
            }
        }
        print!("{}", picture(&c, &found, &rig_way::SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))));
    }
}
