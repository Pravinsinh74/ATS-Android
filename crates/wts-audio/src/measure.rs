//! Checks of a rendered run that need no ears: level, clipping, gaps, and
//! whether the engine's note sits where the engine speed says it should.

use std::fmt;

/// Engine speed at one moment of the render.
#[derive(Debug, Clone, Copy)]
pub struct RpmPoint {
    /// Output frame this was the state at.
    pub frame: u64,
    pub rpm: f32,
}

/// One pitch check.
#[derive(Debug, Clone, Copy)]
pub struct PitchRow {
    pub seconds: f32,
    /// Mean engine speed over the window, and how far it strayed from that.
    pub rpm: f32,
    pub rpm_moved: f32,
    /// Firing frequency at that speed, and the strongest low frequency in the sound.
    pub expect_hz: f32,
    pub heard_hz: f32,
    /// The largest difference this row accepts.
    pub allowed_hz: f32,
}

impl PitchRow {
    pub fn ok(&self) -> bool {
        (self.heard_hz - self.expect_hz).abs() <= self.allowed_hz
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub seconds: f32,
    pub rate: u32,
    pub peak: f32,
    pub rms: f32,
    /// Samples at or over 0.999 of full scale.
    pub clipped: u64,
    /// Stretches of 5 ms or more of silence while the engine turned, and the longest, ms.
    pub gaps: u32,
    pub longest_gap_ms: f32,
    /// Largest step between two neighbouring samples (a click shows up here).
    pub largest_step: f32,
    pub pitch: Vec<PitchRow>,
}

impl Report {
    pub fn pass(&self) -> bool {
        self.clipped == 0 && self.gaps == 0 && self.peak > 0.01 && self.pitch.iter().all(PitchRow::ok)
    }
}

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-9).log10()
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "sound: {:.2} s at {} Hz; peak {:.3} ({:.1} dBFS), RMS {:.3} ({:.1} dBFS), clipped samples {}, largest step between samples {:.3}", self.seconds, self.rate, self.peak, db(self.peak), self.rms, db(self.rms), self.clipped, self.largest_step)?;
        writeln!(f, "sound: gaps (5 ms or more of silence while the engine turned): {}, longest {:.1} ms", self.gaps, self.longest_gap_ms)?;
        writeln!(f, "sound: engine note against engine speed:")?;
        writeln!(f, "    time  rev/min  (moved)  firing Hz  heard Hz  error  allowed")?;
        for r in &self.pitch {
            writeln!(f, "  {:6.1}  {:7.0}  {:7.0}  {:9.2}  {:8.2}  {:5.2}  {:7.2}  {}", r.seconds, r.rpm, r.rpm_moved, r.expect_hz, r.heard_hz, (r.heard_hz - r.expect_hz).abs(), r.allowed_hz, if r.ok() { "ok" } else { "OFF" })?;
        }
        write!(f, "{}", if self.pass() { "SOUND PASS" } else { "SOUND FAIL" })
    }
}

/// The strongest frequency between `lo` and `hi` Hz in `x` (Hann window, 0.25 Hz steps).
pub fn strongest(x: &[f32], rate: u32, lo: f32, hi: f32) -> f32 {
    let n = x.len() as f32;
    let hann: Vec<f32> = (0..x.len()).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos()).collect();
    let mut best = (0.0f64, lo);
    let mut f = lo;
    while f <= hi {
        // A rotating phasor instead of a sine and cosine per sample.
        let w = std::f64::consts::TAU * f64::from(f) / f64::from(rate);
        let (ws, wc) = w.sin_cos();
        let (mut s, mut c) = (0.0f64, 1.0f64);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (v, h) in x.iter().zip(&hann) {
            let a = f64::from(v * h);
            re += a * c;
            im += a * s;
            (s, c) = (s * wc + c * ws, c * wc - s * ws);
        }
        let power = re * re + im * im;
        if power > best.0 {
            best = (power, f);
        }
        f += 0.25;
    }
    best.1
}

/// Measures `pcm` (interleaved stereo).
///
/// - `rpm`: the engine speed log, in frame order.
/// - `firings`: firings per engine turn.
/// - `delay`: frames the output lags the log by (the limiter's look-ahead).
/// - `checks`: how many pitch checks, spread evenly over the run.
pub fn analyze(pcm: &[f32], rate: u32, rpm: &[RpmPoint], firings: f32, delay: usize, checks: usize) -> Report {
    let frames = pcm.len() / 2;
    let (mut peak, mut sum, mut clipped, mut step) = (0.0f32, 0.0f64, 0u64, 0.0f32);
    let mut last = [0.0f32; 2];
    for f in pcm.chunks_exact(2) {
        for (k, s) in f.iter().enumerate() {
            peak = peak.max(s.abs());
            sum += f64::from(*s) * f64::from(*s);
            clipped += u64::from(s.abs() >= 0.999);
            step = step.max((s - last[k]).abs());
            last[k] = *s;
        }
    }
    // The engine speed at a frame: the last log entry at or before it.
    let rpm_at = |frame: usize| -> f32 {
        let i = rpm.partition_point(|p| p.frame <= frame as u64);
        if i == 0 { rpm.first().map_or(0.0, |p| p.rpm) } else { rpm[i - 1].rpm }
    };
    // Gaps: both channels within one 16-bit step of zero for 5 ms or more,
    // after the first 50 ms, while the engine turned.
    let need = rate as usize / 200;
    let (mut gaps, mut longest, mut run) = (0u32, 0usize, 0usize);
    let close = |run: usize, end: usize, gaps: &mut u32, longest: &mut usize| {
        if run >= need && rpm_at(end.saturating_sub(delay + run / 2)) > 300.0 {
            *gaps += 1;
            *longest = (*longest).max(run);
        }
    };
    for (i, f) in pcm.chunks_exact(2).enumerate().skip(rate as usize / 20 + delay) {
        if f[0].abs() < 1.0 / 16384.0 && f[1].abs() < 1.0 / 16384.0 {
            run += 1;
        } else {
            close(run, i, &mut gaps, &mut longest);
            run = 0;
        }
    }
    close(run, frames, &mut gaps, &mut longest);

    let window = 16_384usize;
    let left: Vec<f32> = pcm.chunks_exact(2).map(|f| f[0]).collect();
    let mut pitch = Vec::new();
    for k in 0..checks {
        let centre = (frames as f64 * (k as f64 + 0.5) / checks as f64) as usize;
        if centre < window / 2 || centre + delay + window / 2 > frames {
            continue;
        }
        let from = centre - window / 2;
        let span: Vec<f32> = rpm.iter().filter(|p| (from as u64..(from + window) as u64).contains(&p.frame)).map(|p| p.rpm).collect();
        if span.is_empty() {
            continue;
        }
        let mean = span.iter().sum::<f32>() / span.len() as f32;
        let moved = span.iter().fold(0.0f32, |m, r| m.max((r - mean).abs()));
        let expect = mean / 60.0 * firings;
        let heard = strongest(&left[from + delay..from + delay + window], rate, 10.0, (expect * 1.6).max(60.0));
        // The window's own resolution, plus what the engine speed moved inside it.
        let allowed = 1.5 + moved / 60.0 * firings;
        pitch.push(PitchRow { seconds: centre as f32 / rate as f32, rpm: mean, rpm_moved: moved, expect_hz: expect, heard_hz: heard, allowed_hz: allowed });
    }
    Report { seconds: frames as f32 / rate as f32, rate, peak, rms: (sum / pcm.len().max(1) as f64).sqrt() as f32, clipped, gaps, longest_gap_ms: longest as f32 * 1000.0 / rate as f32, largest_step: step, pitch }
}
