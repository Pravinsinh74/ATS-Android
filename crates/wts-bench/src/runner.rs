//! The fly-through runner: steps a camera along a route, calls the caller's
//! frame function with the camera pose, and records the time of every frame.
//!
//! Every buffer is sized before the first frame; the loop itself does not
//! allocate.

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::route::{METERS_PER_MILE, Route};

pub const LOG_FORMAT: &str = "wts-bench-log";
pub const LOG_VERSION: u32 = 1;
/// Realtime runs reserve room for this many frames per second of route time.
const REALTIME_FPS_ROOM: f64 = 1000.0;
const MAX_FRAMES: usize = 8_000_000;

/// How the camera's time advances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clock {
    /// Every frame advances by this many seconds: the same poses on every run.
    Fixed(f64),
    /// Every frame advances by the wall time the frame before it took.
    Realtime,
}

/// The camera for one frame, in f64 world metres.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub frame: u32,
    pub time_s: f64,
    pub dt_s: f64,
    /// Distance travelled along the route (map metres).
    pub route_m: f64,
    pub speed_mps: f64,
    /// Eye position: the route point plus the camera height.
    pub position: [f64; 3],
    /// Unit vector toward the route point `look_ahead_m` further on.
    pub forward: [f64; 3],
    /// Heading in radians: 0 looks along -Z, positive turns toward +X.
    pub yaw: f64,
    /// Radians above the horizon.
    pub pitch: f64,
}

/// The frame function's handle for reporting how long each system took.
/// Systems are numbered in the order of the names given to [`fly`].
pub struct Systems<'a> {
    columns: &'a mut [Vec<f32>],
    frame: usize,
}

impl Systems<'_> {
    /// Sets system `system`'s time for this frame, in milliseconds.
    pub fn set(&mut self, system: usize, ms: f64) {
        if let Some(slot) = self.columns[system].get_mut(self.frame) {
            *slot = ms as f32;
        }
    }

    pub fn add(&mut self, system: usize, ms: f64) {
        if let Some(slot) = self.columns[system].get_mut(self.frame) {
            *slot += ms as f32;
        }
    }

    /// Runs `work` and adds its wall time to system `system`.
    pub fn time<R>(&mut self, system: usize, work: impl FnOnce() -> R) -> R {
        let t = Instant::now();
        let r = work();
        self.add(system, t.elapsed().as_secs_f64() * 1e3);
        r
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemLog {
    pub name: String,
    pub ms: Vec<f32>,
}

/// One run: a total and a per-system time for every frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameLog {
    pub format: String,
    pub version: u32,
    pub route: String,
    /// `"fixed"` or `"realtime"`.
    pub clock: String,
    pub dt_s: f64,
    /// Statute miles of map per map metre (1 / 1609.344): turns `route_m` into
    /// the route mile the gate prints. Map distance, not game miles.
    pub miles_per_m: f64,
    pub frames: usize,
    /// Frames that ran after the buffers were full and were not recorded.
    pub dropped: u64,
    pub total_ms: Vec<f32>,
    pub route_m: Vec<f32>,
    pub systems: Vec<SystemLog>,
}

impl FrameLog {
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let file = std::fs::File::create(path).with_context(|| path.display().to_string())?;
        serde_json::to_writer(std::io::BufWriter::new(file), self).with_context(|| path.display().to_string())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| path.display().to_string())?;
        let log: FrameLog = serde_json::from_slice(&bytes).with_context(|| path.display().to_string())?;
        if log.format != LOG_FORMAT || log.version != LOG_VERSION {
            bail!("{}: not a {LOG_FORMAT} version {LOG_VERSION} file", path.display());
        }
        let n = log.total_ms.len();
        if log.route_m.len() != n || log.systems.iter().any(|s| s.ms.len() != n) {
            bail!("{}: columns differ in length", path.display());
        }
        Ok(log)
    }
}

/// Frames a fixed-step run takes: the same stepping as [`fly`], without the work.
pub fn fixed_frames(route: &Route, dt: f64) -> usize {
    let len = route.measured_m();
    let (mut s, mut cursor, mut n) = (0.0, 0, 0);
    while s < len && n < MAX_FRAMES {
        s += route.at(s, &mut cursor).1 * dt;
        n += 1;
    }
    n
}

/// Flies the route. `frame` is called once per frame with the camera pose and
/// does the frame's work; its wall time is the frame's total. Inside it, report
/// each system's share through [`Systems`] (index = position in `systems`).
pub fn fly(route: &Route, clock: Clock, systems: &[&str], mut frame: impl FnMut(&Pose, &mut Systems)) -> FrameLog {
    let len = route.measured_m();
    let (capacity, first_dt) = match clock {
        Clock::Fixed(dt) => {
            assert!(dt > 0.0, "fixed step must be positive");
            (fixed_frames(route, dt), dt)
        }
        Clock::Realtime => (((route.duration_s() * REALTIME_FPS_ROOM) as usize + 1024).min(MAX_FRAMES), 1.0 / 60.0),
    };
    let mut total_ms: Vec<f32> = Vec::with_capacity(capacity);
    let mut route_m: Vec<f32> = Vec::with_capacity(capacity);
    let mut columns: Vec<Vec<f32>> = systems.iter().map(|_| vec![0.0; capacity]).collect();
    let mut dropped = 0u64;

    let (mut s, mut time_s, mut dt) = (0.0f64, 0.0f64, first_dt);
    let (mut cursor, mut look_cursor) = (0usize, 0usize);
    let mut forward = [0.0, 0.0, -1.0];
    let mut n = 0usize;
    while s < len {
        let (p, speed) = route.at(s, &mut cursor);
        let (ahead, _) = route.at(s + route.look_ahead_m, &mut look_cursor);
        let d = [ahead[0] - p[0], ahead[1] - p[1], ahead[2] - p[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        // At the very end there is nothing ahead: keep the last heading.
        if l > 0.5 {
            forward = [d[0] / l, d[1] / l, d[2] / l];
        }
        let pose = Pose {
            frame: n as u32,
            time_s,
            dt_s: dt,
            route_m: s,
            speed_mps: speed,
            position: [p[0], p[1] + route.camera_height_m, p[2]],
            forward,
            yaw: forward[0].atan2(-forward[2]),
            pitch: forward[1].clamp(-1.0, 1.0).asin(),
        };
        let start = Instant::now();
        {
            wts_trace::span!("bench frame");
            frame(&pose, &mut Systems { columns: &mut columns, frame: n });
        }
        let took = start.elapsed().as_secs_f64();
        if n < capacity {
            total_ms.push((took * 1e3) as f32);
            route_m.push(s as f32);
        } else {
            dropped += 1;
        }
        n += 1;
        if let Clock::Realtime = clock {
            dt = took.max(1e-6);
        }
        time_s += dt;
        s += speed * dt;
    }

    let frames = total_ms.len();
    let (clock_name, dt_s) = match clock {
        Clock::Fixed(dt) => ("fixed", dt),
        Clock::Realtime => ("realtime", 0.0),
    };
    FrameLog {
        format: LOG_FORMAT.into(),
        version: LOG_VERSION,
        route: route.name.clone(),
        clock: clock_name.into(),
        dt_s,
        miles_per_m: 1.0 / METERS_PER_MILE,
        frames,
        dropped,
        total_ms,
        route_m,
        systems: systems
            .iter()
            .zip(columns)
            .map(|(name, mut ms)| {
                ms.truncate(frames);
                SystemLog { name: (*name).to_string(), ms }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::tests::straight;

    #[test]
    fn fixed_run_covers_the_route_and_records_every_frame() {
        let route = straight(101, 20.0); // 2000 m at 30 m/s
        let mut last = -1.0;
        let mut calls = 0;
        let log = fly(&route, Clock::Fixed(0.1), &["a", "b"], |pose, sys| {
            assert!(pose.route_m > last);
            last = pose.route_m;
            assert!((pose.position[1] - (10.0 + route.camera_height_m)).abs() < 1e-9);
            assert!((pose.forward[0] - 1.0).abs() < 1e-9);
            assert!((pose.yaw - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
            sys.set(0, 1.5);
            sys.add(1, 0.25);
            sys.add(1, 0.25);
            calls += 1;
        });
        assert_eq!(log.frames, calls);
        assert_eq!(log.frames, fixed_frames(&route, 0.1));
        assert_eq!(log.frames, 667); // 2000 m / (30 m/s * 0.1 s), rounded up
        assert_eq!(log.dropped, 0);
        assert!(log.systems[0].ms.iter().all(|&v| v == 1.5));
        assert!(log.systems[1].ms.iter().all(|&v| v == 0.5));
        assert_eq!(log.route_m.len(), log.frames);
    }

    #[test]
    fn buffers_do_not_grow_during_the_run() {
        let route = straight(11, 20.0);
        let mut caps = Vec::new();
        let log = fly(&route, Clock::Fixed(0.05), &["a"], |_, sys| caps.push(sys.columns[0].capacity()));
        assert!(caps.windows(2).all(|w| w[0] == w[1]));
        assert_eq!(log.total_ms.capacity(), log.frames);
    }

    #[test]
    fn realtime_run_finishes() {
        let route = straight(3, 20.0);
        let log = fly(&route, Clock::Realtime, &[], |_, _| std::thread::sleep(std::time::Duration::from_millis(2)));
        assert!(log.frames > 10 && log.dropped == 0);
        assert!(log.total_ms.iter().all(|&ms| ms >= 2.0));
    }

    #[test]
    fn log_round_trips() {
        let route = straight(11, 20.0);
        let log = fly(&route, Clock::Fixed(0.1), &["a"], |_, sys| sys.set(0, 2.0));
        let path = std::env::temp_dir().join(format!("wts-bench-log-{}.json", std::process::id()));
        log.save(&path).unwrap();
        let back = FrameLog::load(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(back.frames, log.frames);
        assert_eq!(back.systems[0].ms, log.systems[0].ms);
    }
}
