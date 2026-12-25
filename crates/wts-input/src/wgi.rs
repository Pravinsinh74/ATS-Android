//! Windows.Gaming.Input backend: racing wheels through `RacingWheel`, every
//! other non-gamepad controller (pedal sets, shifters, button boxes, wheels
//! Windows does not classify) through `RawGameController`, and force
//! feedback through `ForceFeedbackMotor`.
//!
//! Source: Microsoft's API reference for the `Windows.Gaming.Input` and
//! `Windows.Gaming.Input.ForceFeedback` namespaces
//! (learn.microsoft.com/uwp/api/windows.gaming.input), as bound by the
//! `windows` crate.
//!
//! Everything here runs on the `wheel-io` worker thread. `rescan` (about
//! once a second) may allocate and takes a few system calls; `read` and
//! `force` use fixed buffers.
//!
//! Not confirmed on a real wheel yet (none on the development PC), see
//! `docs/input.md`: the sign of the constant force, whether changing the
//! parameters of a running effect takes hold without a restart, and what
//! unit `MaxWheelAngle` reports.

use windows::Foundation::TimeSpan;
use windows::Gaming::Input::ForceFeedback::{ConditionForceEffect, ConditionForceEffectKind, ConstantForceEffect, ForceFeedbackEffectAxes, ForceFeedbackEffectState, ForceFeedbackLoadEffectResult, ForceFeedbackMotor, IForceFeedbackEffect, PeriodicForceEffect, PeriodicForceEffectKind};
use windows::Gaming::Input::{GameControllerSwitchPosition, Gamepad, RacingWheel, RacingWheelButtons, RawGameController};
use windows::core::{HSTRING, Interface};
use windows_future::{AsyncStatus, IAsyncOperation};
use windows_numerics::Vector3;

use crate::ffb::FfbFrame;
use crate::wheel::{AXIS_BRAKE, AXIS_CLUTCH, AXIS_HANDBRAKE, AXIS_STEER, AXIS_THROTTLE, DeviceKind, DeviceState, MAX_AXES, MAX_BUTTONS, MAX_DEVICES, MAX_SWITCHES, WheelBackend};

/// Effects run for this long and are started again when they end, so a
/// force cannot outlive the program by more than this.
const EFFECT_SECONDS: i64 = 600;
/// A magnitude has to change by this much before the device is told.
const EPSILON: f32 = 0.004;

/// Largest device this backend reads: a controller with more buttons, hats
/// or axes than this is skipped.
const SCRATCH_BUTTONS: usize = 256;
const SCRATCH_SWITCHES: usize = 16;
const SCRATCH_AXES: usize = 32;

pub struct Wgi {
    slots: [Option<Device>; MAX_DEVICES],
    buttons: [bool; SCRATCH_BUTTONS],
    switches: [GameControllerSwitchPosition; SCRATCH_SWITCHES],
    axes: [f64; SCRATCH_AXES],
}

struct Device {
    /// `RawGameController.NonRoamableId`: the same for the same device in
    /// the same USB port, so a re-plugged device is recognised.
    id: HSTRING,
    raw: RawGameController,
    wheel: Option<RacingWheel>,
    motors: Vec<Motor>,
    counts: (usize, usize, usize),
    max_angle: f32,
    shifter: bool,
    usb: u32,
}

/// One effect on one motor and where it is in its life.
struct Effect {
    effect: IForceFeedbackEffect,
    stage: Stage,
}

enum Stage {
    /// Not sent to the device yet.
    New,
    Loading(IAsyncOperation<ForceFeedbackLoadEffectResult>),
    Running,
    /// The device refused it; never tried again.
    Refused,
}

struct Motor {
    motor: ForceFeedbackMotor,
    constant: (ConstantForceEffect, Effect),
    spring: (ConditionForceEffect, Effect),
    damper: (ConditionForceEffect, Effect),
    road: (PeriodicForceEffect, Effect),
    engine: (PeriodicForceEffect, Effect),
    /// What the device was last told.
    last: FfbFrame,
}

fn duration() -> TimeSpan {
    TimeSpan { Duration: EFFECT_SECONDS * 10_000_000 }
}

fn x(v: f32) -> Vector3 {
    Vector3 { X: v, Y: 0.0, Z: 0.0 }
}

impl Effect {
    fn new<T: Interface>(effect: &T) -> windows::core::Result<Effect> {
        Ok(Effect { effect: effect.cast()?, stage: Stage::New })
    }

    /// Moves the effect towards running; true once it runs. Never waits:
    /// loading is asynchronous and checked each tick.
    fn pump(&mut self, motor: &ForceFeedbackMotor) -> bool {
        match &self.stage {
            Stage::New => {
                self.stage = match motor.LoadEffectAsync(&self.effect) {
                    Ok(op) => Stage::Loading(op),
                    Err(_) => Stage::Refused,
                };
                false
            }
            Stage::Loading(op) => {
                match op.Status() {
                    Ok(AsyncStatus::Started) => {}
                    Ok(AsyncStatus::Completed) => {
                        let loaded = op.GetResults().is_ok_and(|r| r == ForceFeedbackLoadEffectResult::Succeeded);
                        self.stage = if loaded && self.effect.Start().is_ok() { Stage::Running } else { Stage::Refused };
                    }
                    _ => self.stage = Stage::Refused,
                }
                matches!(self.stage, Stage::Running)
            }
            Stage::Running => true,
            Stage::Refused => false,
        }
    }

    /// Starts a running effect again after its duration ran out.
    fn keep_running(&self) {
        if matches!(self.stage, Stage::Running) && self.effect.State().is_ok_and(|s| s == ForceFeedbackEffectState::Stopped) {
            let _ = self.effect.Start();
        }
    }
}

impl Motor {
    fn new(motor: ForceFeedbackMotor) -> windows::core::Result<Motor> {
        let constant = ConstantForceEffect::new()?;
        let spring = ConditionForceEffect::CreateInstance(ConditionForceEffectKind::Spring)?;
        let damper = ConditionForceEffect::CreateInstance(ConditionForceEffectKind::Damper)?;
        let road = PeriodicForceEffect::CreateInstance(PeriodicForceEffectKind::SineWave)?;
        let engine = PeriodicForceEffect::CreateInstance(PeriodicForceEffectKind::SineWave)?;
        // Parameters have to be set before an effect is loaded.
        constant.SetParameters(x(0.0), duration())?;
        spring.SetParameters(x(1.0), 0.0, 0.0, 1.0, 1.0, 0.0, 0.0)?;
        damper.SetParameters(x(1.0), 0.0, 0.0, 1.0, 1.0, 0.0, 0.0)?;
        road.SetParameters(x(0.0), 20.0, 0.0, 0.0, duration())?;
        engine.SetParameters(x(0.0), 40.0, 0.0, 0.0, duration())?;
        let _ = motor.SetMasterGain(1.0);
        Ok(Motor {
            constant: (constant.clone(), Effect::new(&constant)?),
            spring: (spring.clone(), Effect::new(&spring)?),
            damper: (damper.clone(), Effect::new(&damper)?),
            road: (road.clone(), Effect::new(&road)?),
            engine: (engine.clone(), Effect::new(&engine)?),
            motor,
            last: FfbFrame::default(),
        })
    }

    /// Sends what changed. An effect is loaded the first time it is wanted.
    fn play(&mut self, f: &FfbFrame) {
        let changed = |a: f32, b: f32| (a - b).abs() > EPSILON || (a == 0.0) != (b == 0.0);
        let wanted = |now: f32, effect: &Effect| now != 0.0 || !matches!(effect.stage, Stage::New);
        if wanted(f.constant, &self.constant.1) && self.constant.1.pump(&self.motor) && changed(f.constant, self.last.constant) && self.constant.0.SetParameters(x(f.constant), duration()).is_ok() {
            self.last.constant = f.constant;
        }
        if wanted(f.spring, &self.spring.1) && self.spring.1.pump(&self.motor) && changed(f.spring, self.last.spring) && self.spring.0.SetParameters(x(1.0), f.spring, f.spring, 1.0, 1.0, 0.0, 0.0).is_ok() {
            self.last.spring = f.spring;
        }
        if wanted(f.damper, &self.damper.1) && self.damper.1.pump(&self.motor) && changed(f.damper, self.last.damper) && self.damper.0.SetParameters(x(1.0), f.damper, f.damper, 1.0, 1.0, 0.0, 0.0).is_ok() {
            self.last.damper = f.damper;
        }
        for (now, (typed, effect), last) in [(f.road, &mut self.road, &mut self.last.road), (f.engine, &mut self.engine, &mut self.last.engine)] {
            // A frequency change under 1 Hz is not worth a call to the device.
            let differs = changed(now.amplitude, last.amplitude) || (now.amplitude != 0.0 && (now.hz - last.hz).abs() > 1.0);
            if wanted(now.amplitude, effect) && effect.pump(&self.motor) && differs && typed.SetParameters(x(now.amplitude), now.hz.max(1.0), 0.0, 0.0, duration()).is_ok() {
                *last = now;
            }
        }
    }

    fn keep_running(&self) {
        for e in [&self.constant.1, &self.spring.1, &self.damper.1, &self.road.1, &self.engine.1] {
            e.keep_running();
        }
    }
}

impl Drop for Motor {
    fn drop(&mut self) {
        let _ = self.motor.StopAllEffects();
    }
}

impl Wgi {
    pub fn new() -> Wgi {
        Wgi { slots: [const { None }; MAX_DEVICES], buttons: [false; SCRATCH_BUTTONS], switches: [GameControllerSwitchPosition::Center; SCRATCH_SWITCHES], axes: [0.0; SCRATCH_AXES] }
    }

    fn open(raw: RawGameController, id: HSTRING) -> Option<Device> {
        // Gamepads belong to the gamepad path (gilrs).
        if Gamepad::FromGameController(&raw).is_ok() {
            return None;
        }
        let count = |n: windows::core::Result<i32>| n.map_or(0, |n| n.max(0) as usize);
        let counts = (count(raw.ButtonCount()), count(raw.SwitchCount()), count(raw.AxisCount()));
        if counts.0 > SCRATCH_BUTTONS || counts.1 > SCRATCH_SWITCHES || counts.2 > SCRATCH_AXES || counts.0 + counts.2 == 0 {
            return None;
        }
        let wheel = RacingWheel::FromGameController(&raw).ok();
        let mut motors = Vec::new();
        match &wheel {
            Some(w) => motors.extend(w.WheelMotor().ok()),
            None => motors.extend(raw.ForceFeedbackMotors().into_iter().flatten()),
        }
        // Only motors that push along X (the rim) are driven.
        let motors = motors.into_iter().filter(|m| m.SupportedAxes().is_ok_and(|a| a.contains(ForceFeedbackEffectAxes::X))).filter_map(|m| Motor::new(m).ok()).collect();
        let usb = u32::from(raw.HardwareVendorId().unwrap_or(0)) << 16 | u32::from(raw.HardwareProductId().unwrap_or(0));
        Some(Device {
            id,
            max_angle: wheel.as_ref().and_then(|w| w.MaxWheelAngle().ok()).unwrap_or(0.0) as f32,
            shifter: wheel.as_ref().is_some_and(|w| w.HasPatternShifter().unwrap_or(false)),
            raw,
            wheel,
            motors,
            counts,
            usb,
        })
    }
}

impl WheelBackend for Wgi {
    fn rescan(&mut self) {
        // The first call starts Windows' own device watcher; the list fills in shortly after.
        let Ok(list) = RawGameController::RawGameControllers() else { return };
        let mut present = [false; MAX_DEVICES];
        for raw in &list {
            let Ok(id) = raw.NonRoamableId() else { continue };
            if let Some(i) = self.slots.iter().position(|s| s.as_ref().is_some_and(|d| d.id == id)) {
                present[i] = true;
            } else if let Some(i) = (0..MAX_DEVICES).find(|&i| self.slots[i].is_none() && !present[i])
                && let Some(device) = Wgi::open(raw, id)
            {
                self.slots[i] = Some(device);
                present[i] = true;
            }
        }
        for (slot, here) in self.slots.iter_mut().zip(present) {
            if !here {
                // Dropping the device stops its effects.
                *slot = None;
            } else if let Some(d) = slot {
                d.motors.iter().for_each(Motor::keep_running);
            }
        }
    }

    fn read(&mut self, out: &mut [DeviceState; MAX_DEVICES]) {
        for (slot, state) in self.slots.iter().zip(out.iter_mut()) {
            *state = DeviceState::default();
            let Some(d) = slot else { continue };
            state.ffb = !d.motors.is_empty();
            state.id = d.usb;
            if let Some(wheel) = &d.wheel {
                // A failed read (the device just went away) leaves the slot empty until the next rescan.
                let Ok(r) = wheel.GetCurrentReading() else { continue };
                state.kind = DeviceKind::Wheel;
                state.shifter = d.shifter;
                state.gear = r.PatternShifterGear.clamp(-1, 127) as i8;
                state.max_angle = d.max_angle;
                state.axes[AXIS_STEER] = r.Wheel as f32;
                state.axes[AXIS_THROTTLE] = r.Throttle as f32;
                state.axes[AXIS_BRAKE] = r.Brake as f32;
                state.axes[AXIS_CLUTCH] = r.Clutch as f32;
                state.axes[AXIS_HANDBRAKE] = r.Handbrake as f32;
                // PreviousGear, NextGear, the D-pad and Button1 to Button16 are bits 0 to 21.
                state.buttons = u64::from(r.Buttons.0 & (RacingWheelButtons::Button16.0 * 2 - 1));
            } else {
                let (nb, ns, na) = d.counts;
                if d.raw.GetCurrentReading(&mut self.buttons[..nb], &mut self.switches[..ns], &mut self.axes[..na]).is_err() {
                    continue;
                }
                state.kind = DeviceKind::Raw;
                for (i, a) in self.axes[..na.min(MAX_AXES)].iter().enumerate() {
                    state.axes[i] = *a as f32;
                }
                for (i, _) in self.buttons[..nb.min(MAX_BUTTONS)].iter().enumerate().filter(|(_, b)| **b) {
                    state.buttons |= 1 << i;
                }
                for (i, s) in self.switches[..ns.min(MAX_SWITCHES)].iter().enumerate() {
                    state.switches[i] = s.0.clamp(0, 8) as u8;
                }
            }
        }
    }

    fn force(&mut self, frame: &FfbFrame) {
        for d in self.slots.iter_mut().flatten() {
            for m in &mut d.motors {
                m.play(frame);
            }
        }
    }
}
