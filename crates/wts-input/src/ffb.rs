//! Force feedback, independent of the device.
//!
//! - [`SteeringFeel`] / [`Feel`]: what the truck side reports each frame.
//!   `wts-drive` will implement it; [`SpeedCentering`] stands in until then.
//! - [`FfbGains`] and [`mix`]: turn a `Feel` into an [`FfbFrame`], the set of
//!   effects a wheel plays (constant force, spring, damper, two rumbles).
//! - [`FfbScheduler`]: runs on the device worker thread at a fixed rate. It
//!   takes the latest frame, limits how fast the constant force may change,
//!   and fades everything to zero on pause, focus loss, exit, or when frames
//!   stop arriving (a hung or crashed frame loop must not leave the rim
//!   pulling).
//!
//! Sign convention: a positive constant force pushes the rim clockwise
//! (towards steering right, the direction of positive `Controls::steer`).

use crate::slot::Words;

/// What the truck reports for force feedback.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Feel {
    /// Torque the front tires put on the steering column, as a fraction of
    /// the largest the truck produces: -1 to 1, positive pushes the rim
    /// clockwise. Self-centering is negative while steering right.
    pub steering_torque: f32,
    /// Road speed, m/s.
    pub speed: f32,
    /// Engine speed, rpm; 0 with the engine off.
    pub engine_rpm: f32,
    /// Engine load, 0 to 1.
    pub engine_load: f32,
    /// Roughness of the surface under the steered wheels: 0 smooth asphalt,
    /// 1 the roughest surface.
    pub surface: f32,
}

/// The truck side of force feedback. `wts-drive` fills this from its tire
/// model; nothing here depends on that crate.
pub trait SteeringFeel {
    fn feel(&self) -> Feel;
}

/// A stand-in `SteeringFeel`: the rim is pushed back towards the centre in
/// proportion to the steering input. [`mix`] then scales it by speed through
/// the two centering gains. No tire model behind it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpeedCentering {
    /// Steering input, -1 to 1.
    pub steer: f32,
    /// m/s.
    pub speed: f32,
    pub engine_rpm: f32,
    /// 0 to 1.
    pub throttle: f32,
}

impl SteeringFeel for SpeedCentering {
    fn feel(&self) -> Feel {
        Feel { steering_torque: -self.steer.clamp(-1.0, 1.0), speed: self.speed.abs(), engine_rpm: self.engine_rpm, engine_load: self.throttle.clamp(0.0, 1.0), surface: 0.0 }
    }
}

/// A vibration: amplitude 0 to 1 and frequency in Hz.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rumble {
    pub amplitude: f32,
    pub hz: f32,
}

/// The effects a wheel plays at one moment. All magnitudes are fractions of
/// what the device can do.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FfbFrame {
    /// Constant force, -1 to 1, positive clockwise.
    pub constant: f32,
    /// Spring towards the rim's centre, 0 to 1 (the device's own position
    /// sensor drives it, so it works between our updates).
    pub spring: f32,
    /// Damper (resistance in proportion to rim speed), 0 to 1.
    pub damper: f32,
    /// Road surface vibration.
    pub road: Rumble,
    /// Engine vibration.
    pub engine: Rumble,
}

impl FfbFrame {
    /// True when the frame asks the device for nothing.
    pub fn is_zero(&self) -> bool {
        self.constant == 0.0 && self.spring == 0.0 && self.damper == 0.0 && self.road.amplitude == 0.0 && self.engine.amplitude == 0.0
    }

    /// Every magnitude times `k`; frequencies stay.
    pub fn scaled(&self, k: f32) -> FfbFrame {
        FfbFrame {
            constant: self.constant * k,
            spring: self.spring * k,
            damper: self.damper * k,
            road: Rumble { amplitude: self.road.amplitude * k, hz: self.road.hz },
            engine: Rumble { amplitude: self.engine.amplitude * k, hz: self.engine.hz },
        }
    }
}

/// An [`FfbFrame`] with the serial number of the write, so the worker can
/// tell a fresh frame from the same one read twice.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FfbCommand {
    pub frame: FfbFrame,
    pub serial: u32,
}

impl Words<8> for FfbCommand {
    fn to_words(&self) -> [u32; 8] {
        let f = &self.frame;
        [f.constant.to_bits(), f.spring.to_bits(), f.damper.to_bits(), f.road.amplitude.to_bits(), f.road.hz.to_bits(), f.engine.amplitude.to_bits(), f.engine.hz.to_bits(), self.serial]
    }
    fn from_words(w: &[u32; 8]) -> Self {
        let f = |i: usize| f32::from_bits(w[i]);
        FfbCommand { frame: FfbFrame { constant: f(0), spring: f(1), damper: f(2), road: Rumble { amplitude: f(3), hz: f(4) }, engine: Rumble { amplitude: f(5), hz: f(6) } }, serial: w[7] }
    }
}

/// Force feedback gains, each 0 to 1 (`docs/input.md` has the stock option
/// each one stands for). Set from the bindings file (`ffb.*`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FfbGains {
    /// Scales every effect.
    pub master: f32,
    /// Centering force gain at a standstill.
    pub centering_low: f32,
    /// Centering force gain at [`CENTERING_FULL_SPEED`] and above.
    pub centering_high: f32,
    /// A fixed spring towards the centre.
    pub spring: f32,
    /// A fixed damper.
    pub damper: f32,
    /// Road surface vibration.
    pub road: f32,
    /// Engine vibration.
    pub engine: f32,
}

impl Default for FfbGains {
    fn default() -> Self {
        FfbGains { master: 0.5, centering_low: 0.2, centering_high: 0.6, spring: 0.0, damper: 0.1, road: 0.1, engine: 0.05 }
    }
}

/// Speed at which the high-speed centering gain is fully in, m/s (90 km/h:
/// the figure SCS gives for "Centering at high speed" in its force feedback
/// FAQ, blog.scssoft.com/2021/10/force-feedback-faq.html).
pub const CENTERING_FULL_SPEED: f32 = 25.0;

/// Turns what the truck reports into the effects to play.
///
/// - constant = steering torque x the centering gain, which runs linearly
///   from `centering_low` at 0 m/s to `centering_high` at 25 m/s;
/// - spring and damper are the fixed gains;
/// - road rumble: amplitude = `road` x surface roughness x min(speed / 10, 1),
///   frequency 8 Hz + 1.5 Hz per m/s, at most 60 Hz;
/// - engine rumble: amplitude = `engine` x (0.3 + 0.7 x load) with the engine
///   running, frequency rpm / 20 (the firing rate of a four-stroke six).
///
/// Everything is then scaled by `master` and clamped. The rumble shapes are
/// ours, not measured from the stock game.
pub fn mix(feel: &Feel, gains: &FfbGains) -> FfbFrame {
    let unit = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    let master = unit(gains.master);
    let speed = if feel.speed.is_finite() { feel.speed.abs() } else { 0.0 };
    let t = (speed / CENTERING_FULL_SPEED).min(1.0);
    let centering = unit(gains.centering_low) * (1.0 - t) + unit(gains.centering_high) * t;
    let torque = if feel.steering_torque.is_finite() { feel.steering_torque.clamp(-1.0, 1.0) } else { 0.0 };
    let running = feel.engine_rpm.is_finite() && feel.engine_rpm > 50.0;
    FfbFrame {
        constant: (torque * centering * master).clamp(-1.0, 1.0),
        spring: unit(gains.spring) * master,
        damper: unit(gains.damper) * master,
        road: Rumble { amplitude: unit(gains.road) * unit(feel.surface) * (speed / 10.0).min(1.0) * master, hz: (8.0 + 1.5 * speed).min(60.0) },
        engine: Rumble { amplitude: if running { unit(gains.engine) * (0.3 + 0.7 * unit(feel.engine_load)) * master } else { 0.0 }, hz: if running { (feel.engine_rpm / 20.0).clamp(5.0, 200.0) } else { 0.0 } },
    }
}

/// Timing of the scheduler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FfbTiming {
    /// Seconds to fade from full to zero (and back up).
    pub fade_s: f32,
    /// Fade out when no fresh frame has arrived for this long, seconds.
    pub stale_s: f32,
    /// Largest change of the constant force per second (2 is full left to
    /// full right in one second, 20 in a tenth of a second).
    pub slew_per_s: f32,
}

impl Default for FfbTiming {
    fn default() -> Self {
        FfbTiming { fade_s: 0.25, stale_s: 0.2, slew_per_s: 20.0 }
    }
}

/// The fixed-rate part of force feedback. One `step` per worker tick; the
/// returned frame is what goes to the device.
#[derive(Debug, Clone)]
pub struct FfbScheduler {
    timing: FfbTiming,
    target: FfbFrame,
    /// Seconds since the last fresh frame.
    age: f32,
    /// Fade level, 0 (silent) to 1.
    level: f32,
    /// Constant force last sent, after the slew limit.
    constant: f32,
}

impl FfbScheduler {
    pub fn new(timing: FfbTiming) -> Self {
        FfbScheduler { timing, target: FfbFrame::default(), age: f32::INFINITY, level: 0.0, constant: 0.0 }
    }

    /// One tick of `dt` seconds. `fresh` is the frame that arrived since the
    /// last tick, if any; `active` is false while paused, unfocused or
    /// exiting.
    pub fn step(&mut self, fresh: Option<FfbFrame>, active: bool, dt: f32) -> FfbFrame {
        let dt = dt.max(0.0);
        match fresh {
            Some(f) => {
                self.target = f;
                self.age = 0.0;
            }
            None => self.age += dt,
        }
        let on = active && self.age < self.timing.stale_s;
        let step = if self.timing.fade_s > 0.0 { dt / self.timing.fade_s } else { 1.0 };
        self.level = if on { (self.level + step).min(1.0) } else { (self.level - step).max(0.0) };
        let want = self.target.constant.clamp(-1.0, 1.0) * self.level;
        let max = self.timing.slew_per_s * dt;
        self.constant = if (want - self.constant).abs() <= max { want } else { self.constant + max.copysign(want - self.constant) };
        if self.level == 0.0 {
            // Nothing may outlast the fade, the slew limit included.
            self.constant = 0.0;
        }
        let mut out = self.target.scaled(self.level);
        out.constant = self.constant;
        out
    }

    /// True once the output has reached zero.
    pub fn silent(&self) -> bool {
        self.level == 0.0 && self.constant == 0.0
    }

    /// Seconds a full fade takes: the longest an exit has to wait.
    pub fn fade_s(&self) -> f32 {
        self.timing.fade_s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.004;

    fn full() -> FfbFrame {
        FfbFrame { constant: 0.8, spring: 0.5, damper: 0.4, road: Rumble { amplitude: 0.3, hz: 30.0 }, engine: Rumble { amplitude: 0.2, hz: 75.0 } }
    }

    fn run(s: &mut FfbScheduler, frame: Option<FfbFrame>, active: bool, seconds: f32) -> FfbFrame {
        let mut out = FfbFrame::default();
        for _ in 0..(seconds / DT).round() as usize {
            out = s.step(frame, active, DT);
        }
        out
    }

    #[test]
    fn command_round_trips_through_the_slot_words() {
        let c = FfbCommand { frame: full(), serial: 77 };
        assert_eq!(FfbCommand::from_words(&c.to_words()), c);
    }

    #[test]
    fn centering_follows_speed_between_the_two_gains() {
        let g = FfbGains { master: 1.0, centering_low: 0.2, centering_high: 0.8, spring: 0.0, damper: 0.0, road: 0.0, engine: 0.0 };
        let at = |speed: f32| mix(&SpeedCentering { steer: 1.0, speed, ..Default::default() }.feel(), &g).constant;
        assert!((at(0.0) + 0.2).abs() < 1e-6);
        assert!((at(12.5) + 0.5).abs() < 1e-6);
        assert!((at(25.0) + 0.8).abs() < 1e-6);
        assert!((at(60.0) + 0.8).abs() < 1e-6);
        // Steering left is pushed right, the centre is left alone.
        assert!(mix(&SpeedCentering { steer: -1.0, speed: 25.0, ..Default::default() }.feel(), &g).constant > 0.0);
        assert_eq!(mix(&SpeedCentering { steer: 0.0, speed: 25.0, ..Default::default() }.feel(), &g).constant, 0.0);
    }

    #[test]
    fn master_gain_scales_everything_and_zero_silences() {
        let feel = Feel { steering_torque: -1.0, speed: 20.0, engine_rpm: 1200.0, engine_load: 1.0, surface: 1.0 };
        let g = FfbGains { master: 1.0, centering_low: 1.0, centering_high: 1.0, spring: 0.6, damper: 0.4, road: 0.5, engine: 0.5 };
        let a = mix(&feel, &g);
        let b = mix(&feel, &FfbGains { master: 0.5, ..g });
        assert!((b.constant - a.constant * 0.5).abs() < 1e-6 && (b.spring - 0.3).abs() < 1e-6 && (b.damper - 0.2).abs() < 1e-6);
        assert!((b.road.amplitude - a.road.amplitude * 0.5).abs() < 1e-6 && (b.engine.amplitude - a.engine.amplitude * 0.5).abs() < 1e-6);
        assert!((a.engine.hz - 60.0).abs() < 1e-4 && (a.road.hz - 38.0).abs() < 1e-4);
        assert!(mix(&feel, &FfbGains { master: 0.0, ..g }).is_zero());
        // Engine off: no engine rumble. Bad numbers from the truck: no force.
        assert_eq!(mix(&Feel { engine_rpm: 0.0, ..feel }, &g).engine.amplitude, 0.0);
        assert_eq!(mix(&Feel { steering_torque: f32::NAN, ..feel }, &g).constant, 0.0);
        assert!(mix(&Feel { steering_torque: -9.0, ..feel }, &g).constant >= -1.0);
    }

    #[test]
    fn starts_silent_and_fades_in() {
        let mut s = FfbScheduler::new(FfbTiming::default());
        assert!(s.silent());
        let first = s.step(Some(full()), true, DT);
        assert!(first.constant > 0.0 && first.constant < 0.1, "the first tick is not a kick: {}", first.constant);
        let out = run(&mut s, Some(full()), true, 0.5);
        assert!((out.constant - 0.8).abs() < 1e-4 && (out.spring - 0.5).abs() < 1e-4 && (out.road.amplitude - 0.3).abs() < 1e-4);
        assert_eq!(out.road.hz, 30.0);
    }

    #[test]
    fn pause_fades_to_exactly_zero_within_the_fade_time() {
        let mut s = FfbScheduler::new(FfbTiming::default());
        run(&mut s, Some(full()), true, 0.5);
        // Frames keep arriving; only `active` went false (pause, focus loss, exit).
        let mut last = 1.0f32;
        let mut ticks = 0;
        loop {
            let out = s.step(Some(full()), false, DT);
            assert!(out.constant <= last + 1e-6, "the fade never rises");
            last = out.constant;
            ticks += 1;
            if s.silent() {
                assert!(out.is_zero());
                break;
            }
            assert!(ticks < 1000);
        }
        assert!(ticks as f32 * DT <= 0.25 + 2.0 * DT, "faded in {} s", ticks as f32 * DT);
        // And back in when play resumes.
        assert!(run(&mut s, Some(full()), true, 0.5).constant > 0.79);
    }

    #[test]
    fn frames_that_stop_arriving_fade_out() {
        let mut s = FfbScheduler::new(FfbTiming::default());
        run(&mut s, Some(full()), true, 0.5);
        // Still within the stale time: the last frame holds.
        assert!(run(&mut s, None, true, 0.1).constant > 0.79);
        let out = run(&mut s, None, true, 0.6);
        assert!(out.is_zero() && s.silent());
    }

    #[test]
    fn the_constant_force_is_slew_limited() {
        let mut s = FfbScheduler::new(FfbTiming { slew_per_s: 10.0, ..FfbTiming::default() });
        let right = FfbFrame { constant: 1.0, ..Default::default() };
        let left = FfbFrame { constant: -1.0, ..Default::default() };
        run(&mut s, Some(right), true, 0.5);
        let mut prev = 1.0f32;
        for _ in 0..100 {
            let out = s.step(Some(left), true, DT);
            assert!((out.constant - prev).abs() <= 10.0 * DT + 1e-5);
            prev = out.constant;
        }
        assert!((prev + 1.0).abs() < 1e-4);
    }

    #[test]
    fn output_is_always_within_the_device_range() {
        let mut s = FfbScheduler::new(FfbTiming::default());
        let wild = FfbFrame { constant: 40.0, ..full() };
        for _ in 0..500 {
            let out = s.step(Some(wild), true, DT);
            assert!(out.constant.abs() <= 1.0);
        }
    }
}
