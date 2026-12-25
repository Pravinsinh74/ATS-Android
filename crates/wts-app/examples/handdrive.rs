//! A closed-loop hand driver for `ots play` with `OTS_DRIVE_PORT` and `--fixed-step` (crates/wts-app/src/drive_port.rs).
//! `cargo run --release -p wts-app --example handdrive -- PLAN`; plan lines: `go X Z [speed]`, `back X Z [speed]`, `stop`, `wait N`,
//! `key KeyT|KeyE|Space|F12`, `route`, `follow [speed]` (the job route to its end). See docs/controls.md.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Clone, Copy, Default)]
struct S { t: f64, x: f64, z: f64, h: f64, v: f64, gear: i32, coupled: bool, tx: f64, tz: f64, th: f64 }

struct G { r: BufReader<TcpStream>, w: TcpStream, s: S, log: f64 }

impl G {
    fn line(&mut self, cmd: &str) -> String {
        writeln!(self.w, "{cmd}").unwrap();
        let mut l = String::new();
        if self.r.read_line(&mut l).unwrap_or(0) == 0 { std::process::exit(0) }
        l
    }
    fn take(&mut self, l: &str) {
        let w: Vec<f64> = l.split_whitespace().skip(1).map(|v| v.parse().unwrap_or(0.0)).collect();
        if w.len() >= 11 {
            self.s = S { t: w[0], x: w[1], z: w[3], h: w[4], v: w[5], gear: w[6] as i32, coupled: w[7] > 0.5, tx: w[8], tz: w[9], th: w[10] };
        }
        if self.s.t >= self.log {
            self.log = self.s.t + 3.0;
            self.print("");
        }
    }
    fn print(&self, tag: &str) {
        let s = self.s;
        println!("t {:6.1} at {:.1},{:.1} h {:.0} v {:.1} g {} c {} trailer {:.1},{:.1} th {:.0} {tag}", s.t, s.x, s.z, s.h, s.v, s.gear, u8::from(s.coupled), s.tx, s.tz, s.th);
    }
    fn d(&mut self, n: u32, steer: f64, thr: f64, brk: f64) {
        let l = self.line(&format!("d {n} {steer:.3} {thr:.3} {brk:.3}"));
        self.take(&l);
    }
    fn stop(&mut self) {
        for _ in 0..200 {
            if self.s.v.abs() < 0.4 { break }
            self.d(6, 0.0, 0.0, 0.6)
        }
        self.d(60, 0.0, 0.0, 0.0);
    }
    /// angle to the point from the direction of travel, positive to the truck's right
    fn alpha(&self, x: f64, z: f64, dir: f64) -> (f64, f64) {
        let h = self.s.h.to_radians();
        let (fx, fz) = (h.sin() * dir, h.cos() * dir);
        let (rx, rz) = (-h.cos(), h.sin());
        let (dx, dz) = (x - self.s.x, z - self.s.z);
        let fwd = dx * fx + dz * fz;
        let right = dx * rx + dz * rz;
        (right.atan2(fwd), (dx * dx + dz * dz).sqrt())
    }
    fn step(&mut self, steer: f64, dir: f64, speed: f64) {
        let along = self.s.v * dir;
        let gas = ((speed - along) * 0.35).clamp(0.0, 0.6);
        let gas = if along < 0.2 { gas.max(0.35) } else { gas };
        let slow = if along > speed + 0.8 { ((along - speed) * 0.2).min(0.6) } else { 0.0 };
        self.d(6, steer, if slow > 0.0 { 0.0 } else { gas }, slow)
    }
    fn range(&mut self, dir: f64) {
        self.stop();
        for _ in 0..4 {
            if (dir < 0.0 && self.s.gear < 0) || (dir > 0.0 && self.s.gear > 0) { break }
            let l = self.line(if dir < 0.0 { "g down" } else { "g up" });
            self.take(&l);
            self.d(40, 0.0, 0.0, 0.5);
        }
        self.print("range");
    }
    /// To a point; true when reached.
    fn to(&mut self, x: f64, z: f64, dir: f64, speed: f64, tol: f64) -> bool {
        if (dir < 0.0 && self.s.gear >= 0) || (dir > 0.0 && self.s.gear < 0) { self.range(dir) }
        let start = self.s.t;
        let mut stuck = 0.0;
        loop {
            let (a, dist) = self.alpha(x, z, dir);
            if dist < tol || (dist < 8.0 && a.abs() > 1.5) { return true }
            let steer = (a * 1.8).clamp(-1.0, 1.0);
            let t0 = self.s.t;
            self.step(steer, dir, speed);
            stuck = if self.s.v.abs() < 0.15 { stuck + self.s.t - t0 } else { 0.0 };
            if stuck > 6.0 { self.print(&format!("STUCK going to {x},{z}")); let l = self.line("k F12"); self.take(&l); self.d(30, 0.0, 0.0, 0.0); return false }
            if self.s.t - start > 90.0 { self.print(&format!("TIMEOUT going to {x},{z}")); return false }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let plan = std::fs::read_to_string(&args[1]).unwrap();
    let stream = (0..900).find_map(|_| TcpStream::connect(("127.0.0.1", std::env::var("OTS_DRIVE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(48711))).ok().or_else(|| { std::thread::sleep(Duration::from_millis(500)); None })).expect("no game");
    let mut g = G { r: BufReader::new(stream.try_clone().unwrap()), w: stream, s: S::default(), log: 0.0 };
    g.d(120, 0.0, 0.0, 0.0);
    g.print("start");
    for cmd in plan.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = cmd.split_whitespace().collect();
        let n = |i: usize, d: f64| w.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
        println!("> {cmd}");
        let ok = match w[0] {
            "go" => g.to(n(1, 0.0), n(2, 0.0), 1.0, n(3, 2.5), 3.0),
            "back" => g.to(n(1, 0.0), n(2, 0.0), -1.0, n(3, 1.2), 1.5),
            "stop" => { g.stop(); true }
            "wait" => { g.d(n(1, 60.0) as u32, 0.0, 0.0, 0.0); true }
            "key" => { let l = g.line(&format!("k {}", w[1])); g.take(&l); g.d(60, 0.0, 0.0, 0.0); true }
            "route" => { println!("{}", g.line("r").trim()); true }
            "follow" => {
                let l = g.line("r");
                let pts: Vec<(f64, f64)> = l.split_whitespace().skip(1).filter_map(|p| p.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).collect();
                let speed = n(1, 8.0);
                let mut i = 0;
                let mut stuck = 0.0;
                let mut ok = true;
                while !pts.is_empty() {
                    // nearest point ahead, then a point one lookahead further on
                    let d = |p: (f64, f64)| ((p.0 - g.s.x).powi(2) + (p.1 - g.s.z).powi(2)).sqrt();
                    while i + 1 < pts.len() && d(pts[i + 1]) <= d(pts[i]) + 0.5 { i += 1 }
                    let look = 7.0 + g.s.v.abs() * 0.8;
                    let mut j = (i + 1).min(pts.len() - 1);
                    while j + 1 < pts.len() && d(pts[j]) < look { j += 1 }
                    if j + 1 == pts.len() && d(pts[j]) < 8.0 { break }
                    let (a, _) = g.alpha(pts[j].0, pts[j].1, 1.0);
                    if g.s.t > g.log - 0.2 { println!("  i {i} j {j} target {:.1},{:.1} alpha {:.2}", pts[j].0, pts[j].1, a); }
                    let slow = if a.abs() > 0.25 { 3.0 } else { speed };
                    let t0 = g.s.t;
                    g.step((a * 1.6).clamp(-1.0, 1.0), 1.0, slow);
                    stuck = if g.s.v.abs() < 0.15 { stuck + g.s.t - t0 } else { 0.0 };
                    if stuck > 6.0 { g.print("STUCK on route"); let l = g.line("k F12"); g.take(&l); g.d(150, 0.0, 0.0, 0.0); ok = false; break }
                    if g.s.t > 520.0 { g.print("TIMEOUT"); ok = false; break }
                }
                ok
            }
            _ => { println!("unknown"); true }
        };
        g.print("done");
        if !ok { break }
    }
    writeln!(g.w, "q").unwrap();
}
