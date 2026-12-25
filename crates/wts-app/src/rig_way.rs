//! A way forwards for the truck and its trailer out of a pick-up place on to the first lane's axis:
//! arcs searched over the rear axles' place, the truck's heading and the hitch angle (hybrid A*,
//! as `yard_way`, with the trailer pulled along behind each step). The scripted run's Leave leg
//! (freight.rs) uses it where no turn round of its own fits the lot: Bitumen's lot at Barstow has
//! the lane's start behind a shed, reached by a U-turn and an S between the shed and the next one.
//!
//! Runs on a thread of its own, once or twice per pick-up: it allocates.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::TAU;

use wts_freight::yard::YardGrid;

/// The rig as the search sees it.
#[derive(Clone, Copy)]
pub struct Rig {
    /// Rear axles behind the truck's position, cab ahead of it, wheelbase, metres; full lock, radians.
    pub rear: f64,
    pub front: f64,
    pub wb: f64,
    pub max_steer: f64,
    /// Metres from the rear axles to where the trailer turns about (its tandem).
    pub pivot: f64,
    /// How near the truck's centre line, and the trailer's, anything may stand, metres.
    pub truck_clear: f64,
    pub trailer_clear: f64,
    /// Cosine of the largest hitch angle.
    pub hitch_cos: f64,
}

/// A rig: the truck's position, its heading, the trailer's tail.
pub type Pose = ([f64; 2], [f64; 2], [f64; 2]);

/// Metres from every cell of the grid to the nearest blocked cell (to its square), up to a cap.
pub struct Room {
    origin: [f64; 2],
    step: f64,
    n: usize,
    d: Vec<f32>,
}

impl Room {
    pub fn new(g: &YardGrid, cap: f64) -> Room {
        let (n, k) = (g.n as isize, (cap / g.step).ceil() as isize);
        let mut d = vec![cap as f32; g.n * g.n];
        for bz in 0..n {
            for bx in 0..n {
                if !g.blocked[(bz * n + bx) as usize] {
                    continue;
                }
                for dz in -k..=k {
                    for dx in -k..=k {
                        let (x, z) = (bx + dx, bz + dz);
                        if x < 0 || z < 0 || x >= n || z >= n {
                            continue;
                        }
                        let e = ((dx.abs() as f64 - 0.5).max(0.0)).hypot((dz.abs() as f64 - 0.5).max(0.0)) * g.step;
                        let c = &mut d[(z * n + x) as usize];
                        *c = c.min(e as f32);
                    }
                }
            }
        }
        Room { origin: g.origin_xz, step: g.step, n: g.n, d }
    }

    /// Metres to the nearest blocked cell; none off the grid.
    pub fn at(&self, p: [f64; 2]) -> f64 {
        let (x, z) = (((p[0] - self.origin[0]) / self.step).floor(), ((p[1] - self.origin[1]) / self.step).floor());
        if x < 0.0 || z < 0.0 || x as usize >= self.n || z as usize >= self.n {
            return 0.0;
        }
        f64::from(self.d[z as usize * self.n + x as usize])
    }

    /// Room of at least `clear` m all along the line from `a` to `b`.
    pub fn line(&self, a: [f64; 2], b: [f64; 2], clear: f64) -> bool {
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.5).ceil().max(1.0) as usize;
        (0..=n).all(|i| {
            let t = i as f64 / n as f64;
            self.at([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]) >= clear
        })
    }
}

const SUBS: usize = 4;
/// The search's own cells: metres, headings, hitch angles.
const CELL: f64 = 1.0;
const HEADINGS: usize = 32;
const HITCHES: usize = 8;
/// Search nodes after which there is no way.
const MOST: usize = 600_000;


/// One place of a planned way: the rear axles, the truck's heading, the trailer's tail, and whether the rig
/// gets there backing.
#[derive(Clone, Copy, Debug)]
pub struct WayPt {
    pub q: [f64; 2],
    pub h: [f64; 2],
    pub t: [f64; 2],
    pub reverse: bool,
}

/// The rig's motion over `SUB` m at a wheel angle (radians, right positive) from rear axles `q`, heading `h`, tail
/// `t`; `len` from the axles to the tail, `pivot` to the trailer's tandem. Forwards as `pursuit_path`: the truck turns
/// about its rear axles, the trailer about its tandem, pulled after the hitch. Backing, the tandem moves only along
/// the trailer's own line (its tyres do not slide), by as much as the hitch moves along it.
pub fn advance(len: f64, pivot: f64, wb: f64, angle: f64, reverse: bool, (q, h, t): ([f64; 2], [f64; 2], [f64; 2])) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let sign = if reverse { -1.0 } else { 1.0 };
    let (sin, cos) = (sign * SUB * angle.tan() / wb).sin_cos();
    let h = [h[0] * cos - h[1] * sin, h[1] * cos + h[0] * sin];
    if !reverse {
        let b = [q[0] + (t[0] - q[0]) / len * pivot, q[1] + (t[1] - q[1]) / len * pivot];
        let q = [q[0] + h[0] * SUB, q[1] + h[1] * SUB];
        let (bx, bz) = (b[0] - q[0], b[1] - q[1]);
        let bl = bx.hypot(bz).max(1e-6);
        return (q, h, [q[0] + bx / bl * len, q[1] + bz / bl * len]);
    }
    // The trailer's line, from its tandem towards the hitch.
    let psi = [(q[0] - t[0]) / len, (q[1] - t[1]) / len];
    let b = [q[0] - psi[0] * pivot, q[1] - psi[1] * pivot];
    let nq = [q[0] - h[0] * SUB, q[1] - h[1] * SUB];
    let along = (nq[0] - q[0]) * psi[0] + (nq[1] - q[1]) * psi[1];
    let nb = [b[0] + psi[0] * along, b[1] + psi[1] * along];
    let (px, pz) = (nq[0] - nb[0], nq[1] - nb[1]);
    let pl = px.hypot(pz).max(1e-6);
    (nq, h, [nq[0] - px / pl * len, nq[1] - pz / pl * len])
}

/// Metres per substep, substeps per search step.
pub const SUB: f64 = 0.5;

struct Node {
    q: [f64; 2],
    h: [f64; 2],
    t: [f64; 2],
    steer: i8,
    reverse: bool,
    prev: u32,
    cost: f32,
}

#[cfg(test)]
thread_local! {
    /// In tests: the rear axles of every place the search reached, for a picture of where it went.
    pub static SEEN: std::cell::RefCell<Vec<[f64; 2]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The way from `from` until `goal` holds for the rig's pose, as places every 2 m (the first is where the rig
/// stands), or why there is none. Forwards only, or with `reverse` backing too (at 2.5 times the cost of a metre
/// forwards and 6 m for each change of direction). `toward` is where the search heads first, and with `face` the heading it heads for there (a heading off it counts as the arc at full lock that turns it). Ground within 1.5 m
/// of where the trailer stands at the start does not count for it, nor ground within 1 m of the truck's start.
pub fn plan(g: &YardGrid, rig: Rig, from: Pose, toward: [f64; 2], face: Option<[f64; 2]>, reverse: bool, goal: &dyn Fn(&Room, Pose) -> bool) -> Result<Vec<WayPt>, String> {
    let room = Room::new(g, 4.0);
    let (me, f, tail) = from;
    let q0 = [me[0] - f[0] * rig.rear, me[1] - f[1] * rig.rear];
    let len = (q0[0] - tail[0]).hypot(q0[1] - tail[1]).max(1.0);
    let pivot = rig.pivot.min(len);
    let at_start = |s: [f64; 2]| {
        let (sx, sz) = (tail[0] - q0[0], tail[1] - q0[1]);
        let k = (((s[0] - q0[0]) * sx + (s[1] - q0[1]) * sz) / (len * len)).clamp(0.0, 1.0);
        (s[0] - q0[0] - sx * k).hypot(s[1] - q0[1] - sz * k) < 1.5
    };
    // A rig the yard driver left against a post moves off it.
    let nose0 = [q0[0] + f[0] * (rig.rear + rig.front), q0[1] + f[1] * (rig.rear + rig.front)];
    let truck_start = |s: [f64; 2]| {
        let (sx, sz) = (nose0[0] - q0[0], nose0[1] - q0[1]);
        let l2 = (sx * sx + sz * sz).max(1e-6);
        let k = (((s[0] - q0[0]) * sx + (s[1] - q0[1]) * sz) / l2).clamp(-0.2, 1.0);
        (s[0] - q0[0] - sx * k).hypot(s[1] - q0[1] - sz * k) < 1.0
    };
    let fits = |q: [f64; 2], h: [f64; 2], t: [f64; 2]| {
        let mut m = -1.0;
        while m <= rig.rear + rig.front {
            let s = [q[0] + h[0] * m, q[1] + h[1] * m];
            if room.at(s) < rig.truck_clear && !truck_start(s) {
                return false;
            }
            m += 0.75;
        }
        let n = len.ceil() as usize;
        (0..=n).all(|k| {
            let s = [q[0] + (t[0] - q[0]) * k as f64 / n as f64, q[1] + (t[1] - q[1]) * k as f64 / n as f64];
            at_start(s) || room.at(s) >= rig.trailer_clear
        })
    };
    let width = (g.n as f64 * g.step / CELL).ceil() as usize;
    let hitch_max = rig.hitch_cos.acos();
    let key = |q: [f64; 2], h: [f64; 2], t: [f64; 2]| {
        let (x, z) = (((q[0] - g.origin_xz[0]) / CELL).floor(), ((q[1] - g.origin_xz[1]) / CELL).floor());
        (x >= 0.0 && z >= 0.0 && (x as usize) < width && (z as usize) < width).then(|| {
            let a = h[0].atan2(h[1]).rem_euclid(TAU);
            let hd = (a / TAU * HEADINGS as f64).floor() as usize % HEADINGS;
            let (bx, bz) = (q[0] - t[0], q[1] - t[1]);
            let hitch = (h[0] * bz - h[1] * bx).atan2(h[0] * bx + h[1] * bz);
            let hb = (((hitch + hitch_max) / (2.0 * hitch_max)).clamp(0.0, 0.999) * HITCHES as f64) as usize;
            ((z as usize * width + x as usize) * HEADINGS + hd) * HITCHES + hb
        })
    };
    let pos = |q: [f64; 2], h: [f64; 2]| [q[0] + h[0] * rig.rear, q[1] + h[1] * rig.rear];
    let turn_r = rig.wb / (rig.max_steer * 0.9).tan().max(0.05);
    let left = |q: [f64; 2], h: [f64; 2]| {
        let p = pos(q, h);
        let off = face.map_or(0.0, |d| (h[0] * d[0] + h[1] * d[1]).clamp(-1.0, 1.0).acos() * turn_r);
        (p[0] - toward[0]).hypot(p[1] - toward[1]) + off
    };
    let mut best = vec![f32::MAX; width * width * HEADINGS * HITCHES];
    let mut nodes = vec![Node { q: q0, h: f, t: tail, steer: 0, reverse: false, prev: u32::MAX, cost: 0.0 }];
    let mut heap = BinaryHeap::new();
    heap.push((Reverse((left(q0, f) * 100.0) as u64), 0u32));
    let lock = rig.max_steer * 0.9;
    let dirs: &[bool] = if reverse { &[false, true] } else { &[false] };
    while let Some((_, i)) = heap.pop() {
        let (q, h, t, steer, was_reverse, first, cost) = {
            let n = &nodes[i as usize];
            (n.q, n.h, n.t, n.steer, n.reverse, n.prev == u32::MAX, n.cost)
        };
        if key(q, h, t).is_some_and(|k| best[k] < cost) {
            continue;
        }
        if goal(&room, (pos(q, h), h, t)) {
            let mut chain = Vec::new();
            let mut at = i;
            while at != u32::MAX {
                let n = &nodes[at as usize];
                chain.push(WayPt { q: n.q, h: n.h, t: n.t, reverse: n.reverse });
                at = n.prev;
            }
            chain.reverse();
            return Ok(chain);
        }
        if nodes.len() > MOST {
            return Err(format!("the search stopped after {MOST} places"));
        }
        for &back in dirs {
            'turn: for s in -2i8..=2 {
                let angle = lock * f64::from(s) / 2.0;
                let (mut q, mut h, mut t) = (q, h, t);
                for _ in 0..SUBS {
                    // Past the largest hitch angle only while it opens out (a rig the yard driver left folded).
                    let was = h[0] * (q[0] - t[0]) + h[1] * (q[1] - t[1]);
                    (q, h, t) = advance(len, pivot, rig.wb, angle, back, (q, h, t));
                    let now = h[0] * (q[0] - t[0]) + h[1] * (q[1] - t[1]);
                    if (now < rig.hitch_cos * len && now <= was) || !fits(q, h, t) {
                        continue 'turn;
                    }
                }
                let Some(k) = key(q, h, t) else { continue };
                let metres = SUB * SUBS as f64 * if back { 2.5 } else { 1.0 };
                let g = cost + (metres + if s != steer { 0.4 } else { 0.0 } + 0.1 * f64::from(s.abs()) + if !first && back != was_reverse { 6.0 } else { 0.0 }) as f32;
                if g < best[k] {
                    best[k] = g;
                    #[cfg(test)]
                    SEEN.with(|s| s.borrow_mut().push(q));
                    nodes.push(Node { q, h, t, steer: s, reverse: back, prev: i, cost: g });
                    heap.push((Reverse(((f64::from(g) + 1.3 * left(q, h)) * 100.0) as u64), (nodes.len() - 1) as u32));
                }
            }
        }
    }
    Err(format!("the search ran out after {} places{}", nodes.len(), if fits(q0, f, tail) { "" } else { " (the rig starts closer to something than the way may come)" }))
}

/// How near a rig must come to a place of the way out for the backing in along it to start there: rear axles,
/// tail (metres) and the truck's heading (cosine of 12 degrees).
const JOIN_Q_M: f64 = 1.0;
const JOIN_T_M: f64 = 1.5;
const JOIN_COS: f64 = 0.978;

/// The way backing into a place: the way out of it forwards from the rig parked there (`parked`), at least 20 m
/// long and to within 10 m of the rig `from` (more when the rig stands nearer the place than that; the motion
/// model runs the same either way, so that way run backwards is a way in), then a way from `from`, forwards and
/// backing, onto any place of it, then backing along it into the place. A tight place is a narrow target for a
/// search from outside; its way out is found at once, and joining it is a search in the open.
pub fn plan_in(g: &YardGrid, rig: Rig, from: Pose, parked: Pose) -> Result<Vec<WayPt>, String> {
    // The way out runs at least OUT_M from where the truck stands parked, so a rig already near the place has a
    // stretch to join and not only the parked pose itself.
    const OUT_M: f64 = 20.0;
    let (me, home) = (from.0, parked.0);
    let reach = 10.0 + (OUT_M - (me[0] - home[0]).hypot(me[1] - home[1])).max(0.0);
    let near = move |_: &Room, (p, _, _): Pose| (p[0] - me[0]).hypot(p[1] - me[1]) < reach && (p[0] - home[0]).hypot(p[1] - home[1]) >= OUT_M;
    let out = plan(g, rig, parked, me, None, false, &near).map_err(|e| format!("no way out of the place towards the rig: {e}"))?;
    let rear = rig.rear;
    let joins = |(p, h, t): Pose, w: &WayPt| {
        let q = [p[0] - h[0] * rear, p[1] - h[1] * rear];
        (q[0] - w.q[0]).hypot(q[1] - w.q[1]) < JOIN_Q_M && (t[0] - w.t[0]).hypot(t[1] - w.t[1]) < JOIN_T_M && h[0] * w.h[0] + h[1] * w.h[1] > JOIN_COS
    };
    let end = out[out.len() - 1];
    let toward = [end.q[0] + end.h[0] * rear, end.q[1] + end.h[1] * rear];
    let join = plan(g, rig, from, toward, Some(end.h), true, &|_, pose| out.iter().any(|w| joins(pose, w))).map_err(|e| format!("no way onto the way out ({} m): {e}", (out.len() - 1) * 2))?;
    let last = join[join.len() - 1];
    let pose = ([last.q[0] + last.h[0] * rear, last.q[1] + last.h[1] * rear], last.h, last.t);
    let k = out.iter().position(|w| joins(pose, w)).unwrap_or(out.len() - 1);
    Ok(join.into_iter().chain(out[..k].iter().rev().map(|w| WayPt { reverse: true, ..*w })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIG: Rig = Rig { rear: 3.5, front: 2.5, wb: 5.5, max_steer: 0.6, pivot: 9.0, truck_clear: 1.0, trailer_clear: 1.3, hitch_cos: 0.57 };

    fn grid(blocked: impl Fn(f64, f64) -> bool) -> YardGrid {
        let n = 240;
        let cells = (0..n * n).map(|i| blocked((i % n) as f64 * 0.5 + 0.25, (i / n) as f64 * 0.5 + 0.25)).collect();
        YardGrid::new([0.0, 0.0], 0.5, n, cells)
    }

    /// The rig at x 40 facing +z, its trailer behind; the goal on the axis x 40 facing -z.
    fn turned_round(room: &Room, (p, h, t): Pose) -> bool {
        let _ = room;
        (p[0] - 40.0).abs() < 1.0 && (t[0] - 40.0).abs() < 1.5 && h[1] < -0.95 && p[1] < 50.0
    }

    #[test]
    fn turns_round_with_the_trailer_on_open_ground() {
        let from = ([40.0, 60.0], [0.0, 1.0], [40.0, 60.0 - 3.5 - 12.0]);
        let way = plan(&grid(|_, _| false), RIG, from, [40.0, 30.0], None, false, &turned_round).expect("a way");
        assert!(way.len() > 10);
    }

    #[test]
    fn finds_no_way_round_in_a_narrow_lane() {
        // Walls at x 33 and 47: 14 m between them, too narrow for the turn.
        let from = ([40.0, 60.0], [0.0, 1.0], [40.0, 60.0 - 3.5 - 12.0]);
        assert!(plan(&grid(|x, _| !(33.0..47.0).contains(&x)), RIG, from, [40.0, 30.0], None, false, &turned_round).is_err());
    }

    #[test]
    fn backs_straight_down_a_lane_only_with_reverse() {
        // The same lane; the rig to stand 20 m further back, still facing +z, in line.
        let lane = grid(|x, z| !(33.0..47.0).contains(&x) || z > 75.0);
        let from = ([40.0, 60.0], [0.0, 1.0], [40.0, 60.0 - 3.5 - 12.0]);
        let back = |_: &Room, (p, h, t): Pose| p[1] < 41.0 && (p[0] - 40.0).abs() < 0.5 && (t[0] - 40.0).abs() < 0.5 && h[1] > 0.99;
        assert!(plan(&lane, RIG, from, [40.0, 40.0], None, false, &back).is_err());
        let way = plan(&lane, RIG, from, [40.0, 40.0], None, true, &back).expect("a way backing");
        assert!(way.iter().skip(1).all(|w| w.reverse));
    }

    #[test]
    fn backs_into_a_bay_from_the_open() {
        // A bay 8 m wide between walls at x 36 and 44, closed at z 15, open past z 35; its place at x 40, z 20,
        // facing out along +z. The rig stands in the open facing +x, its trailer behind.
        let g = grid(|x, z| z < 15.0 || z < 35.0 && !(36.0..44.0).contains(&x));
        let from = ([60.0, 70.0], [1.0, 0.0], [60.0 - 3.5 - 12.0, 70.0]);
        let parked = ([40.0, 20.5 + 12.0 + 3.5], [0.0, 1.0], [40.0, 20.5]);
        let way = plan_in(&g, RIG, from, parked).expect("a way in");
        let end = way[way.len() - 1];
        assert!(end.reverse && (end.t[0] - 40.0).abs() < 0.5 && (end.t[1] - 20.5).abs() < 0.5 && (end.q[0] - 40.0).abs() < 0.5, "{end:?}");
    }

    #[test]
    fn backing_straight_keeps_the_rig_in_line() {
        let (mut q, mut h, mut t) = ([40.0, 56.5], [0.0, 1.0], [40.0, 44.5]);
        for _ in 0..40 {
            (q, h, t) = advance(12.0, 9.0, 5.5, 0.0, true, (q, h, t));
        }
        assert!((q[1] - 36.5).abs() < 1e-9 && (t[1] - 24.5).abs() < 1e-9 && q[0] == 40.0 && t[0] == 40.0 && h == [0.0, 1.0]);
    }
}
