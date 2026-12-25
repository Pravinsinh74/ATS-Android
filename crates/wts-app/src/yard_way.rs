//! A way for the truck alone through a yard to a place and a heading there: arcs driven forwards
//! and backwards, searched over the grid of what stands in the yard (hybrid A*: Dolgov, Thrun,
//! Montemerlo, Diebel 2008, "Practical Search Techniques in Path Planning for Autonomous
//! Driving"). The scripted job menu run (job_menu.rs) uses it to get in front of a trailer.
//!
//! Runs on a thread of its own, once per pick-up: it allocates.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::TAU;

use wts_freight::yard::YardGrid;

/// One stretch of the way, driven in one direction.
pub struct Stretch {
    pub reverse: bool,
    pub pts: Vec<[f64; 2]>,
}

/// Metres driven per search step.
const STEP: f64 = 2.5;
/// The search's own cells: metres and headings.
const CELL: f64 = 1.0;
const HEADINGS: usize = 32;
/// Half the truck's width, and room for the driving to be off the planned way, metres.
const CLEAR_M: f64 = 1.5;

/// The truck as the search sees it.
#[derive(Clone, Copy)]
pub struct Shape {
    /// The body along its heading, from the truck's position: metres behind (negative) and ahead.
    pub body: (f64, f64),
    /// The tightest turn the way may have, metres.
    pub radius: f64,
}
/// Search nodes after which there is no way.
const MOST: usize = 700_000;
/// How near the goal pose the way may end (the backing that follows is steered at the trailer's axis and takes the rest).
const GOAL_M: f64 = 2.0;
const GOAL_RAD: f64 = 0.3;

/// Where the truck's centre line may be.
struct Free {
    origin: [f64; 2],
    step: f64,
    n: usize,
    open: Vec<bool>,
}

impl Free {
    fn new(g: &YardGrid, keep_out: &dyn Fn([f64; 2]) -> bool, known_open: &dyn Fn([f64; 2]) -> bool) -> Free {
        let (r, n) = ((CLEAR_M / g.step).ceil() as isize, g.n as isize);
        let mut open = vec![true; g.n * g.n];
        for z in 0..n {
            for x in 0..n {
                if !g.blocked[(z * n + x) as usize] {
                    continue;
                }
                for dz in -r..=r {
                    for dx in -r..=r {
                        let (a, b) = (x + dx, z + dz);
                        if dx * dx + dz * dz <= r * r && a >= 0 && b >= 0 && a < n && b < n {
                            open[(b * n + a) as usize] = false;
                        }
                    }
                }
            }
        }
        for z in 0..g.n {
            for x in 0..g.n {
                let p = [g.origin_xz[0] + (x as f64 + 0.5) * g.step, g.origin_xz[1] + (z as f64 + 0.5) * g.step];
                if open[z * g.n + x] && keep_out(p) {
                    open[z * g.n + x] = false;
                } else if !open[z * g.n + x] && !g.blocked[z * g.n + x] && known_open(p) {
                    open[z * g.n + x] = true;
                }
            }
        }
        Free { origin: g.origin_xz, step: g.step, n: g.n, open }
    }

    fn at(&self, p: [f64; 2]) -> bool {
        let (x, z) = (((p[0] - self.origin[0]) / self.step).floor(), ((p[1] - self.origin[1]) / self.step).floor());
        x >= 0.0 && z >= 0.0 && (x as usize) < self.n && (z as usize) < self.n && self.open[z as usize * self.n + x as usize]
    }

    /// The whole body is on open ground.
    fn body(&self, p: [f64; 2], a: f64, body: (f64, f64)) -> bool {
        let h = [a.sin(), a.cos()];
        let mut m = body.0;
        while m <= body.1 {
            if !self.at([p[0] + h[0] * m, p[1] + h[1] * m]) {
                return false;
            }
            m += 0.75;
        }
        true
    }
}

struct Node {
    p: [f64; 2],
    a: f64,
    reverse: bool,
    prev: u32,
    cost: f32,
}

/// The way from a place and heading to another, or none. Headings are unit vectors on the
/// ground (x, z). `keep_out` is ground the grid does not know of (the trailer). `known_open` is
/// ground the truck's centre line may be on though something stands within the usual room of it
/// (a way that is known to be driven: a place's own way out past a gate post).
pub fn plan(grid: &YardGrid, shape: Shape, from: ([f64; 2], [f64; 2]), to: ([f64; 2], [f64; 2]), keep_out: &dyn Fn([f64; 2]) -> bool, known_open: &dyn Fn([f64; 2]) -> bool) -> Result<Vec<Stretch>, String> {
    let free = Free::new(grid, keep_out, known_open);
    if !free.body(to.0, to.1[0].atan2(to.1[1]), shape.body) {
        return Err("something stands where the way would end".into());
    }
    let width = (free.n as f64 * free.step / CELL).ceil() as usize;
    let key = |p: [f64; 2], a: f64| {
        let (x, z) = (((p[0] - free.origin[0]) / CELL).floor(), ((p[1] - free.origin[1]) / CELL).floor());
        (x >= 0.0 && z >= 0.0 && (x as usize) < width && (z as usize) < width).then(|| {
            let h = (a.rem_euclid(TAU) / TAU * HEADINGS as f64).floor() as usize % HEADINGS;
            (z as usize * width + x as usize) * HEADINGS + h
        })
    };
    let goal_a = to.1[0].atan2(to.1[1]);
    let left = |p: [f64; 2]| (p[0] - to.0[0]).hypot(p[1] - to.0[1]);
    let mut best = vec![f32::MAX; width * width * HEADINGS];
    let mut nodes = vec![Node { p: from.0, a: from.1[0].atan2(from.1[1]), reverse: false, prev: u32::MAX, cost: 0.0 }];
    let mut heap = BinaryHeap::new();
    heap.push((Reverse((left(from.0) * 100.0) as u64), 0u32));
    while let Some((_, i)) = heap.pop() {
        let (p, a, reverse, cost, first) = {
            let n = &nodes[i as usize];
            (n.p, n.a, n.reverse, n.cost, n.prev == u32::MAX)
        };
        if key(p, a).is_some_and(|k| best[k] < cost) {
            continue;
        }
        let turned = (a - goal_a).rem_euclid(TAU);
        if left(p) < GOAL_M && turned.min(TAU - turned) < GOAL_RAD {
            // Back over the nodes, then cut where the direction changes.
            let mut chain = Vec::new();
            let mut at = i;
            while at != u32::MAX {
                chain.push(at);
                at = nodes[at as usize].prev;
            }
            chain.reverse();
            let mut out: Vec<Stretch> = Vec::new();
            for w in chain.windows(2) {
                let (a, b) = (&nodes[w[0] as usize], &nodes[w[1] as usize]);
                if out.last().is_none_or(|s| s.reverse != b.reverse) {
                    out.push(Stretch { reverse: b.reverse, pts: vec![a.p] });
                }
                if let Some(s) = out.last_mut() {
                    s.pts.push(b.p);
                }
            }
            return Ok(out);
        }
        if nodes.len() > MOST {
            return Err(format!("the search stopped after {MOST} places"));
        }
        for back in [false, true] {
            for turn in [-1.0, 0.0, 1.0] {
                let sign = if back { -1.0 } else { 1.0 };
                let da = turn * STEP / shape.radius * sign;
                let mid = a + da * 0.5;
                let q = [p[0] + sign * STEP * mid.sin(), p[1] + sign * STEP * mid.cos()];
                let half = [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5];
                if !free.body(q, a + da, shape.body) || !free.body(half, mid, shape.body) {
                    continue;
                }
                let Some(k) = key(q, a + da) else { continue };
                let g = cost + (STEP * if back { 3.0 } else { 1.0 } + if !first && back != reverse { 8.0 } else { 0.0 } + if turn != 0.0 { 0.2 } else { 0.0 }) as f32;
                if g < best[k] {
                    best[k] = g;
                    nodes.push(Node { p: q, a: a + da, reverse: back, prev: i, cost: g });
                    heap.push((Reverse(((f64::from(g) + left(q)) * 100.0) as u64), (nodes.len() - 1) as u32));
                }
            }
        }
    }
    Err(format!("the search ran out after {} places{}", nodes.len(), if free.body(from.0, from.1[0].atan2(from.1[1]), shape.body) { "" } else { " (the truck starts closer to something than the way may come)" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRUCK: Shape = Shape { body: (-5.0, 4.5), radius: 10.0 };

    fn grid(blocked: impl Fn(f64, f64) -> bool) -> YardGrid {
        let n = 160;
        let cells = (0..n * n).map(|i| blocked((i % n) as f64 * 0.5 + 0.25, (i / n) as f64 * 0.5 + 0.25)).collect();
        YardGrid::new([0.0, 0.0], 0.5, n, cells)
    }

    #[test]
    fn turns_around_on_open_ground() {
        // Facing +z at the goal's place, to stand there facing -z: it has to turn around.
        let way = plan(&grid(|_, _| false), TRUCK, ([40.0, 30.0], [0.0, 1.0]), ([40.0, 30.0], [0.0, -1.0]), &|_| false, &|_| false).expect("a way");
        let end = way.last().and_then(|s| s.pts.last()).copied().unwrap();
        assert!((end[0] - 40.0).hypot(end[1] - 30.0) < 2.1);
        assert!(way.iter().all(|s| s.pts.len() >= 2));
    }

    #[test]
    fn goes_around_a_wall_and_finds_none_through_one() {
        // A wall across x = 40 with a gap at z 60..70.
        let gap = grid(|x, z| (x - 40.0).abs() < 1.0 && !(60.0..70.0).contains(&z));
        let way = plan(&gap, TRUCK, ([20.0, 20.0], [1.0, 0.0]), ([60.0, 20.0], [1.0, 0.0]), &|_| false, &|_| false).expect("a way through the gap");
        assert!(way.iter().flat_map(|s| &s.pts).any(|p| (p[0] - 40.0).abs() < 3.0 && (58.0..72.0).contains(&p[1])));
        let shut = grid(|x, _| (x - 40.0).abs() < 1.0);
        assert!(plan(&shut, TRUCK, ([20.0, 20.0], [1.0, 0.0]), ([60.0, 20.0], [1.0, 0.0]), &|_| false, &|_| false).is_err());
    }
}
