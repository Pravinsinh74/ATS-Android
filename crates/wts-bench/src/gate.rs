//! The gate: fails a run with a frame over the limit, or with a system whose
//! mean or 95th percentile is more than 5% slower than the baseline run.

use std::fmt::Write as _;

use crate::runner::FrameLog;

/// No frame may take longer than this (milliseconds).
pub const FRAME_LIMIT_MS: f64 = 33.0;
/// Mean and p95 may be at most this many times the baseline's.
pub const REGRESSION_LIMIT: f64 = 1.05;
pub const TOTAL: &str = "total";

#[derive(Debug, Clone)]
pub struct Stats {
    pub name: String,
    pub mean: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
    pub worst_frame: usize,
    pub worst_mile: f64,
}

#[derive(Debug, Clone)]
pub struct Verdict {
    /// The whole frame first, then each system.
    pub rows: Vec<Stats>,
    pub failures: Vec<String>,
}

impl Verdict {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }

    pub fn table(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "{:<16} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9} {:>9}", "system (ms)", "mean", "p50", "p95", "p99", "max", "worst_fr", "map_mile");
        for r in &self.rows {
            let _ = writeln!(
                s,
                "{:<16} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>9} {:>9.2}",
                r.name, r.mean, r.p50, r.p95, r.p99, r.max, r.worst_frame, r.worst_mile
            );
        }
        s
    }
}

/// Nearest-rank percentile of a sorted column.
fn percentile(sorted: &[f32], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    f64::from(sorted[rank.clamp(1, sorted.len()) - 1])
}

fn stats(name: &str, ms: &[f32], log: &FrameLog) -> Stats {
    let mut sorted = ms.to_vec();
    sorted.sort_by(f32::total_cmp);
    let worst_frame = ms.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(i, _)| i);
    Stats {
        name: name.to_string(),
        mean: if ms.is_empty() { 0.0 } else { ms.iter().map(|&v| f64::from(v)).sum::<f64>() / ms.len() as f64 },
        p50: percentile(&sorted, 50.0),
        p95: percentile(&sorted, 95.0),
        p99: percentile(&sorted, 99.0),
        max: sorted.last().map_or(0.0, |&v| f64::from(v)),
        worst_frame,
        worst_mile: log.route_m.get(worst_frame).map_or(0.0, |&m| f64::from(m) * log.miles_per_m),
    }
}

pub fn rows(log: &FrameLog) -> Vec<Stats> {
    let mut rows = vec![stats(TOTAL, &log.total_ms, log)];
    rows.extend(log.systems.iter().map(|s| stats(&s.name, &s.ms, log)));
    rows
}

pub fn gate(log: &FrameLog, baseline: Option<&FrameLog>) -> Verdict {
    let rows = rows(log);
    let mut failures = Vec::new();
    if log.total_ms.is_empty() {
        failures.push("the log has no frames".to_string());
    }
    if log.dropped > 0 {
        failures.push(format!("{} frames were not recorded", log.dropped));
    }
    let over = log.total_ms.iter().filter(|&&ms| f64::from(ms) > FRAME_LIMIT_MS).count();
    if over > 0 {
        let t = &rows[0];
        failures.push(format!(
            "{over} frame(s) over {FRAME_LIMIT_MS} ms; worst {:.3} ms at frame {} (mile {:.2})",
            t.max, t.worst_frame, t.worst_mile
        ));
    }
    if let Some(base) = baseline {
        for b in self::rows(base) {
            let Some(r) = rows.iter().find(|r| r.name == b.name) else {
                failures.push(format!("system '{}' is in the baseline but not in this log", b.name));
                continue;
            };
            for (what, now, was) in [("mean", r.mean, b.mean), ("p95", r.p95, b.p95)] {
                if now > was * REGRESSION_LIMIT {
                    let pct = if was > 0.0 { (now / was - 1.0) * 100.0 } else { f64::INFINITY };
                    failures.push(format!("{} {what} {now:.3} ms is {pct:.1}% slower than baseline {was:.3} ms", r.name));
                }
            }
        }
    }
    Verdict { rows, failures }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{LOG_FORMAT, LOG_VERSION, SystemLog};

    /// A log of `n` frames with a small repeating wobble, scaled by `scale`.
    fn synthetic(n: usize, scale: f32) -> FrameLog {
        let wobble = |i: usize, base: f32| (base + (i % 7) as f32 * 0.1) * scale;
        FrameLog {
            format: LOG_FORMAT.into(),
            version: LOG_VERSION,
            route: "synthetic".into(),
            clock: "fixed".into(),
            dt_s: 1.0 / 60.0,
            miles_per_m: 1.0 / 1609.344,
            frames: n,
            dropped: 0,
            total_ms: (0..n).map(|i| wobble(i, 10.0)).collect(),
            route_m: (0..n).map(|i| i as f32 * 0.5).collect(),
            systems: vec![
                SystemLog { name: "stream".into(), ms: (0..n).map(|i| wobble(i, 2.0)).collect() },
                SystemLog { name: "render".into(), ms: (0..n).map(|i| wobble(i, 6.0)).collect() },
            ],
        }
    }

    #[test]
    fn clean_log_passes() {
        let log = synthetic(5000, 1.0);
        let v = gate(&log, None);
        assert!(v.passed(), "{:?}", v.failures);
        assert!(gate(&log, Some(&log)).passed());
        assert_eq!(v.rows.len(), 3);
        assert!((v.rows[0].p50 - 10.3).abs() < 1e-3 && (v.rows[0].max - 10.6).abs() < 1e-3);
        assert!(v.table().contains("stream"));
    }

    #[test]
    fn one_34_ms_frame_fails() {
        let mut log = synthetic(5000, 1.0);
        log.total_ms[4321] = 34.0;
        let v = gate(&log, None);
        assert!(!v.passed());
        assert_eq!(v.rows[0].worst_frame, 4321);
        assert!((v.rows[0].worst_mile - 4321.0 * 0.5 / 1609.344).abs() < 1e-3);
        // Exactly at the limit is allowed.
        log.total_ms[4321] = 33.0;
        assert!(gate(&log, None).passed());
    }

    #[test]
    fn six_percent_regression_fails_and_four_percent_passes() {
        let base = synthetic(5000, 1.0);
        let v = gate(&synthetic(5000, 1.06), Some(&base));
        assert!(!v.passed());
        assert!(v.failures.iter().any(|f| f.contains("mean")) && v.failures.iter().any(|f| f.contains("p95")));
        assert!(gate(&synthetic(5000, 1.04), Some(&base)).passed());
    }

    #[test]
    fn one_slow_system_fails_against_baseline() {
        let base = synthetic(5000, 1.0);
        let mut log = synthetic(5000, 1.0);
        for v in &mut log.systems[0].ms {
            *v *= 1.06;
        }
        let v = gate(&log, Some(&base));
        assert_eq!(v.failures.len(), 2, "{:?}", v.failures);
        assert!(v.failures.iter().all(|f| f.starts_with("stream")));
    }

    #[test]
    fn empty_or_dropped_fails() {
        assert!(!gate(&synthetic(0, 1.0), None).passed());
        let mut log = synthetic(100, 1.0);
        log.dropped = 3;
        assert!(!gate(&log, None).passed());
    }
}
