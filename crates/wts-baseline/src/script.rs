//! Fixed driving scripts, the curve file they are recorded in, and the numbers read
//! from a curve. One copy for both sides: `wts-baseline drive` runs the scripts in the
//! real game, and the `drive_scripts` example of `wts-drive` includes this same file
//! (`#[path]`) and runs them on our truck. A script only sees time, speed and the
//! distance along the strip, so both sides get the same inputs at the same conditions.
//!
//! Depends on `std` and `flate2` only.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;

pub const MPH: f64 = 0.44704;
pub const FT: f64 = 3.28084;
pub const G: f64 = 9.80665;

/// Seconds the truck stands with no pedals before a script starts. No brake at rest: the game's
/// default shifting mode ("simple automatic") selects reverse when the brake is held at a standstill.
pub const SETTLE_S: f64 = 3.0;
/// Speed the brake and coast scripts start their manoeuvre at.
pub const FROM_SPEED: f64 = 60.0 * MPH;
/// Speed of the turn script, the time it holds it before steering, the steering input and how long it is held.
pub const TURN_SPEED: f64 = 20.0 * MPH;
pub const TURN_SETTLE_S: f64 = 25.0;
pub const TURN_STEER: f32 = 0.05;
pub const TURN_HOLD_S: f64 = 4.0;
/// Speed of the second turn script.
pub const TURN_45_SPEED: f64 = 45.0 * MPH;
/// The step steer: its speed, its steering input and how long each side is held.
pub const STEP_SPEED: f64 = 40.0 * MPH;
pub const STEP_STEER: f32 = 0.2;
pub const STEP_HALF_S: f64 = 1.5;
/// The slow neutral coast: the speed it starts at and how long it lasts at most.
pub const COAST_30_SPEED: f64 = 30.0 * MPH;
pub const COAST_30_S: f64 = 120.0;
/// Throttle per m/s of speed error while the turn script holds its speed.
pub const TURN_SPEED_GAIN: f64 = 0.3;
/// The cruise script: full throttle to this speed, then the pedal is let go and cruise control is taken, for this long.
pub const CRUISE_SPEED: f64 = 45.0 * MPH;
pub const CRUISE_S: f64 = 40.0;
/// The loaded brake runs: the speeds the stock game was braked from with the measured trailer (wts-re `specs/runtime-measured.md` section 4).
pub const BRAKE_20_SPEED: f64 = 19.82 * MPH;
pub const BRAKE_16_SPEED: f64 = 15.70 * MPH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    /// Full throttle from rest until the end of the strip.
    Accel,
    /// Full throttle to 60 mph, then full brake to a stop.
    BrakeFull,
    /// Full throttle to 60 mph, then half brake to a stop.
    BrakeHalf,
    /// Full throttle to 60 mph, then no pedals (the transmission stays in gear) to the end of the strip.
    CoastGear,
    /// 20 mph held by a throttle rule, then a fixed steering input to the right for 4 s.
    Turn,
    /// 45 mph held by the same rule, then the same steering input for 4 s.
    Turn45,
    /// 40 mph held, then steering 0.2 right for 1.5 s and 0.2 left for 1.5 s.
    SteerStep,
    /// Full throttle to 60 mph, then neutral and no pedals to the end of the strip.
    CoastNeutral,
    /// Full throttle to 30 mph, then neutral and no pedals for up to 120 s.
    CoastNeutral30,
    /// Full throttle to 45 mph, then the pedal is let go on the tick cruise control is pressed, for 40 s.
    /// Not in [`Script::ALL`]: it needs the cruise button, which only the stock side can press
    /// (`Cmd::press`); ours runs `cruise.rs` of `wts-app`.
    Cruise,
    /// Full throttle to 19.82 mph, then full brake to a stop: the loaded-trailer measurement. Not in [`Script::ALL`].
    Brake20,
    /// Full throttle to 15.70 mph, then full brake to a stop. Not in [`Script::ALL`].
    Brake16,
}

impl Script {
    pub const ALL: [Script; 9] =
        [Script::Accel, Script::BrakeFull, Script::BrakeHalf, Script::CoastGear, Script::Turn, Script::Turn45, Script::SteerStep, Script::CoastNeutral, Script::CoastNeutral30];

    pub fn name(self) -> &'static str {
        match self {
            Script::Accel => "accel",
            Script::BrakeFull => "brake_full",
            Script::BrakeHalf => "brake_half",
            Script::CoastGear => "coast_gear",
            Script::Turn => "turn",
            Script::Turn45 => "turn_45",
            Script::SteerStep => "steer_step",
            Script::CoastNeutral => "coast_neutral",
            Script::CoastNeutral30 => "coast_neutral_30",
            Script::Cruise => "cruise",
            Script::Brake20 => "brake_20",
            Script::Brake16 => "brake_16",
        }
    }

    pub fn parse(name: &str) -> Option<Script> {
        Script::ALL.into_iter().chain([Script::Cruise, Script::Brake20, Script::Brake16]).find(|s| s.name() == name)
    }

    pub fn inputs(self) -> &'static str {
        match self {
            Script::Accel => "no pedals for 3 s; throttle 1 until the end of the strip; brake 1 until the speed is under 0.05 m/s",
            Script::BrakeFull => "no pedals for 3 s; throttle 1 until 60 mph; brake 1 until the speed is under 0.05 m/s",
            Script::BrakeHalf => "no pedals for 3 s; throttle 1 until 60 mph; brake 0.5 until the speed is under 0.05 m/s",
            Script::CoastGear => "no pedals for 3 s; throttle 1 until 60 mph; no pedals until the end of the strip or 2 m/s; brake 1 until the speed is under 0.05 m/s",
            Script::Turn => "no pedals for 3 s; throttle = 0.3 x (20 mph - speed in m/s), 0 to 1, for 25 s; the same with steering 0.05 right for 4 s; brake 1 until the speed is under 0.05 m/s",
            Script::Turn45 => "no pedals for 3 s; throttle = 0.3 x (45 mph - speed in m/s), 0 to 1, for 25 s; the same with steering 0.05 right for 4 s; brake 1 until the speed is under 0.05 m/s",
            Script::SteerStep => "no pedals for 3 s; throttle = 0.3 x (40 mph - speed in m/s), 0 to 1, for 25 s; the same with steering 0.2 right for 1.5 s, then 0.2 left for 1.5 s; brake 1 until the speed is under 0.05 m/s",
            Script::CoastNeutral => "no pedals for 3 s; throttle 1 until 60 mph; neutral and no pedals until the end of the strip or 2 m/s; brake 1 until the speed is under 0.05 m/s",
            Script::Cruise => "no pedals for 3 s; throttle 1 until 45 mph; then no pedals and the cruise control button pressed once for 40 s; brake 1 until the speed is under 0.05 m/s",
            Script::CoastNeutral30 => "no pedals for 3 s; throttle 1 until 30 mph; neutral and no pedals for 120 s, or until the end of the strip or 2 m/s; brake 1 until the speed is under 0.05 m/s",
            Script::Brake20 => "no pedals for 3 s; throttle 1 until 19.82 mph; brake 1 until the speed is under 0.05 m/s",
            Script::Brake16 => "no pedals for 3 s; throttle 1 until 15.70 mph; brake 1 until the speed is under 0.05 m/s",
        }
    }
}

/// Phases written to the curve.
pub mod phase {
    pub const SETTLE: u8 = 0;
    /// Getting up to speed (the whole run of `accel`).
    pub const RUN: u8 = 1;
    /// The manoeuvre: braking, coasting or the steering input.
    pub const ACT: u8 = 2;
    /// Stopping after the script's own part.
    pub const STOP: u8 = 9;
}

/// What a script sees each tick.
#[derive(Clone, Copy, Debug)]
pub struct Obs {
    /// Seconds of simulated time since the run began.
    pub t: f64,
    /// Forward speed, m/s.
    pub speed: f64,
    /// Metres along the strip from where the truck stood when the run began.
    pub along: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cmd {
    pub throttle: f32,
    pub brake: f32,
    /// Steering input, positive to the right. 0 on a straight (the stock side adds its own lane keeping there).
    pub steer_right: f32,
    /// The gearbox is to be in neutral from this tick on.
    pub neutral: bool,
    /// A bridge button to press on this tick (only the cruise script uses it).
    pub press: Option<&'static str>,
    pub phase: u8,
}

pub struct Runner {
    script: Script,
    /// Metres of strip the script may use before it must stop.
    strip: f64,
    phase: u8,
    phase_start: f64,
    pressed: bool,
}

impl Runner {
    pub fn new(script: Script, strip: f64) -> Runner {
        Runner { script, strip, phase: phase::SETTLE, phase_start: 0.0, pressed: false }
    }

    fn enter(&mut self, p: u8, t: f64) {
        (self.phase, self.phase_start) = (p, t);
    }

    /// The input for this tick, or `None` when the script is over.
    pub fn step(&mut self, o: &Obs) -> Option<Cmd> {
        let in_phase = o.t - self.phase_start;
        let out_of_strip = o.along >= self.strip;
        let held = match self.script {
            Script::Turn45 => TURN_45_SPEED,
            Script::SteerStep => STEP_SPEED,
            _ => TURN_SPEED,
        };
        let hold_20 = (TURN_SPEED_GAIN * (held - o.speed)).clamp(0.0, 1.0) as f32;
        let from = match self.script {
            Script::CoastNeutral30 => COAST_30_SPEED,
            Script::Cruise => CRUISE_SPEED,
            Script::Brake20 => BRAKE_20_SPEED,
            Script::Brake16 => BRAKE_16_SPEED,
            _ => FROM_SPEED,
        };
        let mut cmd = Cmd { phase: self.phase, ..Cmd::default() };
        match (self.phase, self.script) {
            (phase::SETTLE, _) => {
                if in_phase >= SETTLE_S {
                    self.enter(phase::RUN, o.t);
                }
            }
            (phase::RUN, Script::Accel) => {
                cmd.throttle = 1.0;
                if out_of_strip || in_phase >= 400.0 {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::RUN, Script::Turn | Script::Turn45 | Script::SteerStep) => {
                cmd.throttle = hold_20;
                if in_phase >= TURN_SETTLE_S {
                    self.enter(phase::ACT, o.t);
                }
            }
            (phase::RUN, _) => {
                cmd.throttle = 1.0;
                if o.speed >= from {
                    self.enter(phase::ACT, o.t);
                } else if out_of_strip || in_phase >= 200.0 {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::ACT, Script::BrakeFull | Script::BrakeHalf | Script::Brake20 | Script::Brake16) => {
                cmd.brake = if self.script == Script::BrakeHalf { 0.5 } else { 1.0 };
                if o.speed < 0.05 || in_phase >= 120.0 {
                    return None;
                }
            }
            (phase::ACT, Script::Cruise) => {
                if !std::mem::replace(&mut self.pressed, true) {
                    cmd.press = Some("cruiectrl");
                }
                if out_of_strip || in_phase >= CRUISE_S {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::ACT, Script::CoastGear) => {
                if out_of_strip || o.speed < 2.0 || in_phase >= 400.0 {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::ACT, Script::CoastNeutral | Script::CoastNeutral30) => {
                cmd.neutral = true;
                let limit = if self.script == Script::CoastNeutral30 { COAST_30_S } else { 400.0 };
                if out_of_strip || o.speed < 2.0 || in_phase >= limit {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::ACT, Script::Turn | Script::Turn45) => {
                cmd.throttle = hold_20;
                cmd.steer_right = TURN_STEER;
                if in_phase >= TURN_HOLD_S {
                    self.enter(phase::STOP, o.t);
                }
            }
            (phase::ACT, Script::SteerStep) => {
                cmd.throttle = hold_20;
                cmd.steer_right = if in_phase < STEP_HALF_S { STEP_STEER } else { -STEP_STEER };
                if in_phase >= 2.0 * STEP_HALF_S {
                    self.enter(phase::STOP, o.t);
                }
            }
            _ => {
                cmd.brake = 1.0;
                if o.speed < 0.05 || in_phase >= 120.0 {
                    return None;
                }
            }
        }
        Some(cmd)
    }
}

// ---------------------------------------------------------------- curve file

/// One tick of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Seconds of simulated time since the run began.
    pub t: f64,
    pub phase: u8,
    /// Forward speed, m/s.
    pub speed: f64,
    /// Metres along the strip and to the right of it.
    pub along: f64,
    pub side: f64,
    pub gear: i32,
    pub rpm: f64,
    /// Pedals and steering (positive right) as the simulation reports having used them.
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    /// Longitudinal acceleration as the simulation reports it, m/s2 (0 when it has no such value).
    pub accel: f64,
    /// Heading relative to the strip, radians, positive to the right.
    pub yaw: f64,
    /// Nose-up pitch, radians.
    pub pitch: f64,
}

pub const COLUMNS: &str = "t_us,phase,speed_mm_s,along_mm,side_mm,gear,rpm_x10,throttle_pm,brake_pm,steer_right_pm,accel_mm_s2,yaw_urad,pitch_urad";

/// A recorded run: `key: value` header lines and the ticks.
#[derive(Default)]
pub struct Curve {
    pub header: Vec<(String, String)>,
    pub samples: Vec<Sample>,
}

impl Curve {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.header.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Gzip of a text table: `# key: value` lines, the column names, one line of integers per tick.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = flate2::write::GzEncoder::new(std::fs::File::create(path)?, flate2::Compression::best());
        writeln!(out, "# wts drive curve v1")?;
        for (k, v) in &self.header {
            writeln!(out, "# {k}: {v}")?;
        }
        writeln!(out, "{COLUMNS}")?;
        let r = |v: f64| v.round() as i64;
        for s in &self.samples {
            writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{},{}",
                r(s.t * 1e6),
                s.phase,
                r(s.speed * 1e3),
                r(s.along * 1e3),
                r(s.side * 1e3),
                s.gear,
                r(s.rpm * 10.0),
                r(s.throttle * 1e3),
                r(s.brake * 1e3),
                r(s.steer * 1e3),
                r(s.accel * 1e3),
                r(s.yaw * 1e6),
                r(s.pitch * 1e6)
            )?;
        }
        out.finish()?.flush()
    }

    pub fn read(path: &Path) -> std::io::Result<Curve> {
        let bad = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: {what}", path.display()));
        let mut curve = Curve::default();
        for line in BufReader::new(flate2::read::GzDecoder::new(std::fs::File::open(path)?)).lines() {
            let line = line?;
            if let Some(rest) = line.strip_prefix("# ") {
                if let Some((k, v)) = rest.split_once(": ") {
                    curve.header.push((k.to_string(), v.to_string()));
                }
                continue;
            }
            if line.starts_with("t_us") {
                if line != COLUMNS {
                    return Err(bad("unknown columns"));
                }
                continue;
            }
            let v: Vec<f64> = line.split(',').map(|x| x.parse::<f64>()).collect::<Result<_, _>>().map_err(|_| bad("a field is not a number"))?;
            if v.len() != 13 {
                return Err(bad("a line does not have 13 fields"));
            }
            curve.samples.push(Sample {
                t: v[0] / 1e6,
                phase: v[1] as u8,
                speed: v[2] / 1e3,
                along: v[3] / 1e3,
                side: v[4] / 1e3,
                gear: v[5] as i32,
                rpm: v[6] / 10.0,
                throttle: v[7] / 1e3,
                brake: v[8] / 1e3,
                steer: v[9] / 1e3,
                accel: v[10] / 1e3,
                yaw: v[11] / 1e6,
                pitch: v[12] / 1e6,
            });
        }
        Ok(curve)
    }
}

// ---------------------------------------------------------------- numbers

/// One number read from a curve.
#[derive(Clone, Debug, PartialEq)]
pub struct Metric {
    pub name: &'static str,
    pub unit: &'static str,
    pub value: Option<f64>,
    /// Digits after the point when printed.
    pub digits: usize,
}

fn metric(name: &'static str, unit: &'static str, digits: usize, value: Option<f64>) -> Metric {
    Metric { name, unit, value, digits }
}

/// A gear change seen in the run phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    /// Seconds since the throttle went down.
    pub t: f64,
    pub from: i32,
    pub to: i32,
    pub speed_mph: f64,
    /// Engine speed on the last tick in the old gear.
    pub rpm: f64,
}

/// First time `f(sample)` reaches `level`, linearly between ticks; with the sample pair's fraction.
fn crossing(s: &[Sample], f: impl Fn(&Sample) -> f64, level: f64) -> Option<(usize, f64)> {
    if s.first().is_some_and(|a| f(a) >= level) {
        return Some((0, 0.0));
    }
    s.windows(2).enumerate().find(|(_, w)| f(&w[0]) < level && f(&w[1]) >= level).map(|(i, w)| (i, (level - f(&w[0])) / (f(&w[1]) - f(&w[0]))))
}

fn lerp(s: &[Sample], at: (usize, f64), f: impl Fn(&Sample) -> f64) -> f64 {
    let a = f(&s[at.0]);
    match s.get(at.0 + 1) {
        Some(b) => a + (f(b) - a) * at.1,
        None => a,
    }
}

fn of_phase(samples: &[Sample], p: u8) -> &[Sample] {
    let a = samples.iter().position(|s| s.phase == p).unwrap_or(samples.len());
    let b = samples[a..].iter().position(|s| s.phase != p).map_or(samples.len(), |n| a + n);
    &samples[a..b]
}

/// Speed in mph `secs` after the first sample of `s`.
fn speed_after(s: &[Sample], secs: f64) -> Option<f64> {
    let t0 = s.first()?.t;
    let at = crossing(s, |x| x.t - t0, secs)?;
    Some(lerp(s, at, |x| x.speed) / MPH)
}

/// Gear changes while the throttle is down. A pass through neutral counts as one change.
pub fn shifts(samples: &[Sample]) -> Vec<Shift> {
    let run = of_phase(samples, phase::RUN);
    let Some(first) = run.first() else { return Vec::new() };
    let mut out = Vec::new();
    let mut held = run.iter().find(|s| s.gear > 0).map_or(first.gear, |s| s.gear);
    let mut last = *first;
    for s in run {
        if s.gear > 0 && s.gear != held {
            out.push(Shift { t: s.t - first.t, from: held, to: s.gear, speed_mph: s.speed / MPH, rpm: last.rpm });
            held = s.gear;
        }
        if s.gear == held {
            last = *s;
        }
    }
    out
}

/// The numbers of one run. The same names come out for both sides.
pub fn metrics(script: Script, samples: &[Sample]) -> Vec<Metric> {
    let run = of_phase(samples, phase::RUN);
    let act = of_phase(samples, phase::ACT);
    let mut m = Vec::new();
    match script {
        Script::Accel => {
            let t0 = run.first().map_or(0.0, |s| s.t);
            let a0 = run.first().map_or(0.0, |s| s.along);
            let to = |mph: f64| crossing(run, |s| s.speed, mph * MPH);
            m.push(metric("0 to 10 mph", "s", 2, to(10.0).map(|c| lerp(run, c, |s| s.t) - t0)));
            m.push(metric("0 to 20 mph", "s", 2, to(20.0).map(|c| lerp(run, c, |s| s.t) - t0)));
            m.push(metric("0 to 30 mph", "s", 2, to(30.0).map(|c| lerp(run, c, |s| s.t) - t0)));
            m.push(metric("0 to 60 mph", "s", 2, to(60.0).map(|c| lerp(run, c, |s| s.t) - t0)));
            m.push(metric("0 to 60 mph distance", "ft", 0, to(60.0).map(|c| (lerp(run, c, |s| s.along) - a0) * FT)));
            for (name, secs) in [("speed at 10 s", 10.0), ("speed at 20 s", 20.0), ("speed at 30 s", 30.0), ("speed at 45 s", 45.0)] {
                m.push(metric(name, "mph", 2, speed_after(run, secs)));
            }
            for (name, metres) in [("speed at 500 m", 500.0), ("speed at 1000 m", 1000.0), ("speed at 1500 m", 1500.0)] {
                m.push(metric(name, "mph", 2, crossing(run, |s| s.along - a0, metres).map(|c| lerp(run, c, |s| s.speed) / MPH)));
            }
            m.push(metric("speed at the end of the strip", "mph", 2, run.last().map(|s| s.speed / MPH)));
            m.push(metric("time to the end of the strip", "s", 2, run.last().map(|s| s.t - t0)));
            m.push(metric("gear changes to 60 mph", "", 0, to(60.0).map(|c| shifts(samples).iter().filter(|x| x.t <= lerp(run, c, |s| s.t) - t0).count() as f64)));
        }
        Script::Cruise => {
            // Speed when the button goes on; how far over it the truck goes; where it ends up (mean of the last 5 s);
            // seconds after the press until the speed stays within 0.3 mph of that.
            let t0 = act.first().map_or(0.0, |s| s.t);
            let v0 = act.first().map(|s| s.speed / MPH);
            m.push(metric("speed when cruise control is taken", "mph", 2, v0));
            m.push(metric("highest speed after the press", "mph", 2, act.iter().map(|s| s.speed / MPH).fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))))));
            m.push(metric("overshoot", "mph", 2, v0.and_then(|v0| act.iter().map(|s| s.speed / MPH - v0).fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v)))))));
            let tail: Vec<f64> = act.iter().filter(|s| s.t >= t0 + CRUISE_S - 5.0).map(|s| s.speed / MPH).collect();
            let end = (!tail.is_empty()).then(|| tail.iter().sum::<f64>() / tail.len() as f64);
            m.push(metric("speed held at the end", "mph", 2, end));
            m.push(metric("settle to 0.3 mph", "s", 2, end.map(|e| act.iter().rev().find(|s| (s.speed / MPH - e).abs() > 0.3).map_or(0.0, |s| s.t - t0))));
            m.push(metric("speed at 10 s", "mph", 2, act.iter().find(|s| s.t >= t0 + 10.0).map(|s| s.speed / MPH)));
            m.push(metric("speed at 30 s", "mph", 2, act.iter().find(|s| s.t >= t0 + 30.0).map(|s| s.speed / MPH)));
        }
        Script::BrakeFull | Script::BrakeHalf | Script::Brake20 | Script::Brake16 => {
            m.push(metric("0 to 60 mph", "s", 2, (run.len() > 1 && !act.is_empty()).then(|| run[run.len() - 1].t - run[0].t)));
            let v0 = act.first().map(|s| s.speed);
            m.push(metric("speed when the brake goes on", "mph", 2, v0.map(|v| v / MPH)));
            // The stop: where the speed reaches zero, on the line through the last tick of the braking and
            // the tick 0.05 s before it (a recorder may or may not have written the tick that ended it).
            // Not the last two ticks: when the last one is written at a crawl just under the 0.05 m/s that
            // ends the script (51 then 43 mm/s in one of our runs), their slope is near zero and the line
            // reaches zero 0.09 s late, 4 % of a full stop.
            let stop: Option<(f64, f64)> = (act.len() > 2).then(|| {
                let i = act.iter().position(|s| s.speed < 0.05).unwrap_or(act.len() - 1).max(1);
                let back = act[..i].iter().rposition(|s| act[i].t - s.t >= 0.049).unwrap_or(0);
                let (a, b) = (act[back], act[i]);
                let decel = (a.speed - b.speed) / (b.t - a.t).max(1e-9);
                let more = if decel > 1e-6 { b.speed / decel } else { 0.0 };
                (b.along - act[0].along + b.speed * more / 2.0, b.t - act[0].t + more)
            }).filter(|_| act[act.len() - 1].speed < 1.0);
            let d = stop.map(|s| s.0);
            m.push(metric("stopping distance", "ft", 1, d.map(|d| d * FT)));
            m.push(metric("stopping time", "s", 2, stop.map(|s| s.1)));
            // The same stop with the clock started at the frame before the first one whose deceleration
            // passes 1 m/s2 (not at the pedal), spec brakes-shifts-coupling follow-up item 4.
            let origin = act.windows(2).find(|w| (w[0].speed - w[1].speed) / (w[1].t - w[0].t).max(1e-9) > 1.0).map(|w| w[0]);
            m.push(metric("stopping distance from 1 m/s2", "ft", 1, stop.zip(origin).map(|(s, o)| (s.0 - (o.along - act[0].along)) * FT)));
            m.push(metric("stopping time from 1 m/s2", "s", 2, stop.zip(origin).map(|(s, o)| s.1 - (o.t - act[0].t))));
            m.push(metric("time from brake on to 1 m/s2", "s", 2, origin.map(|o| o.t - act[0].t)));
            m.push(metric("mean deceleration (v2 / 2d)", "g", 3, v0.zip(d).map(|(v, d)| v * v / (2.0 * d) / G)));
            // Steepest speed loss over any 0.25 s.
            let peak = act
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let b = act[i..].iter().find(|b| b.t - a.t >= 0.25)?;
                    Some((a.speed - b.speed) / (b.t - a.t))
                })
                .fold(None, |best: Option<f64>, x| Some(best.map_or(x, |b| b.max(x))));
            m.push(metric("peak deceleration over 0.25 s", "g", 3, peak.map(|p| p / G)));
            m.push(metric("time from brake on to 0.5 g", "s", 2, {
                act.iter().enumerate().find_map(|(i, a)| {
                    let b = act[i..].iter().find(|b| b.t - a.t >= 0.1)?;
                    ((a.speed - b.speed) / (b.t - a.t) >= 0.5 * G).then(|| a.t - act[0].t)
                })
            }));
        }
        Script::CoastGear | Script::CoastNeutral => {
            m.push(metric("speed when the pedals are let go", "mph", 2, act.first().map(|s| s.speed / MPH)));
            for (name, secs) in [("speed 5 s later", 5.0), ("speed 10 s later", 10.0), ("speed 20 s later", 20.0), ("speed 30 s later", 30.0), ("speed 45 s later", 45.0)] {
                m.push(metric(name, "mph", 2, speed_after(act, secs)));
            }
            let loss = |secs: f64| Some((act.first()?.speed - speed_after(act, secs)? * MPH) / secs);
            m.push(metric("mean deceleration, first 10 s", "m/s2", 3, loss(10.0)));
            m.push(metric("mean deceleration, first 30 s", "m/s2", 3, loss(30.0)));
            m.push(metric("gear 10 s later", "", 0, act.first().and_then(|a| act.iter().find(|s| s.t - a.t >= 10.0)).map(|s| f64::from(s.gear))));
        }
        Script::CoastNeutral30 => {
            m.push(metric("speed when the pedals are let go", "mph", 2, act.first().map(|s| s.speed / MPH)));
            for (name, secs) in [("speed 10 s later", 10.0), ("speed 30 s later", 30.0), ("speed 60 s later", 60.0), ("speed 90 s later", 90.0), ("speed 115 s later", 115.0)] {
                m.push(metric(name, "mph", 2, speed_after(act, secs)));
            }
            let loss = |secs: f64| Some((act.first()?.speed - speed_after(act, secs)? * MPH) / secs);
            m.push(metric("mean deceleration, first 30 s", "m/s2", 3, loss(30.0)));
            m.push(metric("mean deceleration, first 90 s", "m/s2", 3, loss(90.0)));
            m.push(metric("gear 10 s later", "", 0, act.first().and_then(|a| act.iter().find(|s| s.t - a.t >= 10.0)).map(|s| f64::from(s.gear))));
        }
        Script::SteerStep => {
            let t0 = act.first().map_or(0.0, |s| s.t);
            let at = |secs: f64| crossing(act, |x| x.t - t0, secs);
            m.push(metric("speed before the steering input", "mph", 2, run.last().map(|s| s.speed / MPH)));
            for (name, secs) in [("steering used 0.25 s in", 0.25), ("steering used 0.5 s in", 0.5), ("steering used 1 s in", 1.0), ("steering used 1.5 s in", 1.5), ("steering used 2.75 s in", 2.75)] {
                m.push(metric(name, "", 3, at(secs).map(|c| lerp(act, c, |s| s.steer))));
            }
            // Yaw rate over 0.25 s windows: the most to the right (first half) and to the left (second half).
            let rates: Vec<(f64, f64, f64)> = act
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let b = act[i..].iter().find(|b| b.t - a.t >= 0.25)?;
                    Some((a.t - t0, (b.yaw - a.yaw) / (b.t - a.t), (a.speed + b.speed) / 2.0))
                })
                .collect();
            let right = rates.iter().copied().fold(None, |best: Option<(f64, f64, f64)>, x| if best.is_none_or(|b| x.1 > b.1) { Some(x) } else { best });
            let left = rates.iter().copied().fold(None, |best: Option<(f64, f64, f64)>, x| if best.is_none_or(|b| x.1 < b.1) { Some(x) } else { best });
            m.push(metric("peak yaw rate to the right", "deg/s", 2, right.map(|x| x.1.to_degrees())));
            m.push(metric("time of that peak", "s", 2, right.map(|x| x.0 + 0.125)));
            m.push(metric("peak lateral acceleration to the right", "g", 3, right.map(|x| x.1 * x.2 / G)));
            m.push(metric("peak yaw rate to the left", "deg/s", 2, left.map(|x| -x.1.to_degrees())));
            // Heading and sideways move are taken from the heading the truck had when the steering began.
            let (y0, s0, a0) = act.first().map_or((0.0, 0.0, 0.0), |s| (s.yaw, s.side, s.along));
            let across = |s: &Sample| (s.side - s0) * y0.cos() - (s.along - a0) * y0.sin();
            m.push(metric("heading change 1.5 s in", "deg", 2, at(1.5).map(|c| (lerp(act, c, |s| s.yaw) - y0).to_degrees())));
            m.push(metric("sideways move 1.5 s in", "m", 2, at(1.5).map(|c| lerp(act, c, across))));
            m.push(metric("sideways move at the end", "m", 2, act.last().map(across)));
        }
        Script::Turn | Script::Turn45 => {
            // The last 2 s of the steering input.
            let end = act.last().map_or(0.0, |s| s.t);
            let tail: Vec<&Sample> = act.iter().filter(|s| end - s.t <= 2.0).collect();
            let mean = |f: &dyn Fn(&Sample) -> f64| (!tail.is_empty()).then(|| tail.iter().map(|s| f(s)).sum::<f64>() / tail.len() as f64);
            let speed = mean(&|s| s.speed);
            let rate = (tail.len() > 1).then(|| (tail[tail.len() - 1].yaw - tail[0].yaw) / (tail[tail.len() - 1].t - tail[0].t));
            m.push(metric("speed before the steering input", "mph", 2, run.last().map(|s| s.speed / MPH)));
            m.push(metric("speed, last 2 s of steering", "mph", 2, speed.map(|v| v / MPH)));
            m.push(metric("steering as the simulation used it", "", 3, mean(&|s| s.steer).map(f64::abs)));
            m.push(metric("yaw rate, last 2 s", "deg/s", 2, rate.map(|r| r.abs().to_degrees())));
            let used = mean(&|s| s.steer).map(f64::abs).filter(|u| *u > 1e-4);
            m.push(metric("yaw rate per unit of steering used", "deg/s", 1, rate.zip(used).map(|(r, u)| r.abs().to_degrees() / u)));
            m.push(metric("turn radius (speed / yaw rate)", "m", 1, speed.zip(rate).filter(|(_, r)| r.abs() > 1e-4).map(|(v, r)| v / r.abs())));
            m.push(metric("lateral acceleration (speed x yaw rate)", "g", 3, speed.zip(rate).map(|(v, r)| v * r.abs() / G)));
            m.push(metric("sideways move over the 4 s", "m", 2, (act.len() > 1).then(|| (act[act.len() - 1].side - act[0].side).abs())));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A point mass with fixed acceleration and braking, stepped at 60 Hz through a script.
    fn fake(script: Script, strip: f64) -> Vec<Sample> {
        let mut r = Runner::new(script, strip);
        let (mut t, mut v, mut x) = (0.0f64, 0.0f64, 0.0f64);
        let mut out = Vec::new();
        while let Some(c) = r.step(&Obs { t, speed: v, along: x }) {
            let a = f64::from(c.throttle) * 2.0 - f64::from(c.brake) * 5.0 - if c.throttle == 0.0 && c.brake == 0.0 { 0.2 } else { 0.0 };
            v = (v + a / 60.0).max(0.0);
            x += v / 60.0;
            t += 1.0 / 60.0;
            out.push(Sample { t, phase: c.phase, speed: v, along: x, gear: 1 + (v / 5.0) as i32, rpm: 1000.0, throttle: f64::from(c.throttle), brake: f64::from(c.brake), ..Sample::default() });
            assert!(t < 900.0, "{script:?} never ends");
        }
        out
    }

    fn value(m: &[Metric], name: &str) -> f64 {
        m.iter().find(|x| x.name == name).and_then(|x| x.value).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn brake_script_reads_distance_and_deceleration() {
        let s = fake(Script::BrakeFull, 2000.0);
        let m = metrics(Script::BrakeFull, &s);
        // 2 m/s2 up to 26.82 m/s, then 5 m/s2 down.
        assert!((value(&m, "0 to 60 mph") - 13.41).abs() < 0.05);
        assert!((value(&m, "mean deceleration (v2 / 2d)") - 5.0 / G).abs() < 0.01);
        assert!((value(&m, "stopping distance") - 26.82 * 26.82 / 10.0 * FT).abs() < 2.0);
    }

    #[test]
    fn accel_script_stops_at_the_end_of_the_strip_and_counts_shifts() {
        let s = fake(Script::Accel, 500.0);
        let m = metrics(Script::Accel, &s);
        assert!((value(&m, "0 to 30 mph") - 13.41 / 2.0).abs() < 0.05);
        let run = of_phase(&s, phase::RUN);
        assert!((run.last().unwrap().along - 500.0).abs() < 2.0);
        assert_eq!(value(&m, "gear changes to 60 mph"), 5.0);
        assert_eq!(shifts(&s)[0].from, 1);
    }

    #[test]
    fn every_script_ends_and_a_curve_survives_the_file() {
        let dir = std::env::temp_dir().join(format!("wts-drive-curve-{}", std::process::id()));
        for script in Script::ALL {
            let samples = fake(script, 1500.0);
            assert!(metrics(script, &samples).iter().filter(|m| m.value.is_some()).count() >= 5, "{script:?}");
            let c = Curve { header: vec![("script".into(), script.name().into())], samples };
            let p = dir.join(format!("{}.csv.gz", script.name()));
            c.write(&p).unwrap();
            let back = Curve::read(&p).unwrap();
            assert_eq!(back.get("script"), Some(script.name()));
            assert_eq!(back.samples.len(), c.samples.len());
            let (a, b) = (c.samples[c.samples.len() / 2], back.samples[c.samples.len() / 2]);
            assert!((a.speed - b.speed).abs() < 1e-3 && (a.t - b.t).abs() < 1e-6 && a.gear == b.gear);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
