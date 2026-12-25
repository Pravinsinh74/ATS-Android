//! Steering wheels, pedal sets and shifters.
//!
//! A [`WheelRig`] owns one worker thread. The thread asks a [`WheelBackend`]
//! for the state of up to [`MAX_DEVICES`] devices at a fixed rate, publishes
//! each state through a lock-free slot, looks for plugged and unplugged
//! devices about once a second, and sends force feedback through the
//! [`FfbScheduler`]. The frame loop only reads and writes slots: it never
//! waits for a device and never allocates.
//!
//! Backends: Windows.Gaming.Input on Windows (`wgi`, feature `wheel`), and
//! [`SimWheel`], which replays an [`AxisLog`] for tests and for
//! `examples/wheel_probe.rs`.
//!
//! Sources a rig feeds to the bindings (`dev:<name>`):
//!
//! | name | value |
//! |---|---|
//! | `wheel.steer` | -1 left to 1 right, over the wheel's own rotation |
//! | `wheel.throttle` `wheel.brake` `wheel.clutch` `wheel.handbrake` | 0 to 1 |
//! | `wheel.paddle_up` `wheel.paddle_down` | sequential shift buttons |
//! | `wheel.dpad_up` `_down` `_left` `_right`, `wheel.b1` to `wheel.b16` | buttons |
//! | `wheel.gear_r`, `wheel.gear_1` to `wheel.gear_7` | 1 while the H-shifter is in that slot |
//! | `joyN.a1` to `a8` | raw axis of device slot N (1 to 4), 0 to 1 as reported |
//! | `joyN.b1` to `b64` | raw button |
//! | `joyN.h1_up` `_right` `_down` `_left` (h1 to h4) | hat switch directions |
//!
//! Every recognised racing wheel feeds the `wheel.*` names (the largest
//! value wins, as with gamepads). Anything else that is not a gamepad
//! (stand-alone pedals, shifters, button boxes, wheels Windows does not
//! recognise as wheels) is a `joyN` device. When a device goes away its
//! sources report "absent" (NaN), which the mapper treats as not bound, so
//! an unplugged pedal cannot stay pressed.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use crate::ffb::{FfbCommand, FfbFrame, FfbGains, FfbScheduler, FfbTiming, SteeringFeel, mix};
use crate::slot::{Latest, Words};
use crate::{AxisDevice, SourceKind};

pub const MAX_DEVICES: usize = 4;
pub const MAX_AXES: usize = 8;
pub const MAX_BUTTONS: usize = 64;
pub const MAX_SWITCHES: usize = 4;

/// Axis indices of a [`DeviceKind::Wheel`] state.
pub const AXIS_STEER: usize = 0;
pub const AXIS_THROTTLE: usize = 1;
pub const AXIS_BRAKE: usize = 2;
pub const AXIS_CLUTCH: usize = 3;
pub const AXIS_HANDBRAKE: usize = 4;

/// Button bits of a [`DeviceKind::Wheel`] state.
pub const BUTTON_PADDLE_DOWN: u64 = 1;
pub const BUTTON_PADDLE_UP: u64 = 2;

/// Bindings for a recognised racing wheel, in the bindings file format.
/// Append them to a bindings text; they do nothing while no wheel is there.
pub const DEFAULT_WHEEL_BINDINGS: &str = "\
steer = dev:wheel.steer
throttle = dev:wheel.throttle
brake = dev:wheel.brake
clutch = dev:wheel.clutch
gear_up = dev:wheel.paddle_up
gear_down = dev:wheel.paddle_down
gear_r = dev:wheel.gear_r
gear_1 = dev:wheel.gear_1
gear_2 = dev:wheel.gear_2
gear_3 = dev:wheel.gear_3
gear_4 = dev:wheel.gear_4
gear_5 = dev:wheel.gear_5
gear_6 = dev:wheel.gear_6
gear_7 = dev:wheel.gear_7
";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeviceKind {
    /// Nothing in this slot.
    #[default]
    None,
    /// A racing wheel: named axes and buttons (see the `AXIS_*` constants).
    Wheel,
    /// Any other controller: numbered axes (0 to 1), buttons and hat switches.
    Raw,
}

/// The state of one device slot at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DeviceState {
    pub kind: DeviceKind,
    /// The device can play force feedback.
    pub ffb: bool,
    /// A wheel with an H-shifter.
    pub shifter: bool,
    /// H-shifter slot: -1 reverse, 0 neutral, 1 and up.
    pub gear: i8,
    pub axes: [f32; MAX_AXES],
    pub buttons: u64,
    /// Hat switches: 0 centre, then 1 up, 2 up-right, clockwise to 8 up-left.
    pub switches: [u8; MAX_SWITCHES],
    /// A wheel's rotation as the device reports it, degrees; 0 if unknown.
    pub max_angle: f32,
    /// USB vendor id << 16 | product id; 0 if unknown.
    pub id: u32,
}

impl Words<14> for DeviceState {
    fn to_words(&self) -> [u32; 14] {
        let mut w = [0u32; 14];
        let kind = match self.kind {
            DeviceKind::None => 0u32,
            DeviceKind::Wheel => 1,
            DeviceKind::Raw => 2,
        };
        w[0] = kind | u32::from(self.ffb) << 8 | u32::from(self.shifter) << 9 | u32::from(self.gear as u8) << 16;
        for (i, a) in self.axes.iter().enumerate() {
            w[1 + i] = a.to_bits();
        }
        w[9] = self.buttons as u32;
        w[10] = (self.buttons >> 32) as u32;
        w[11] = u32::from_le_bytes(self.switches);
        w[12] = self.max_angle.to_bits();
        w[13] = self.id;
        w
    }
    fn from_words(w: &[u32; 14]) -> Self {
        DeviceState {
            kind: match w[0] & 0xff {
                1 => DeviceKind::Wheel,
                2 => DeviceKind::Raw,
                _ => DeviceKind::None,
            },
            ffb: w[0] & 0x100 != 0,
            shifter: w[0] & 0x200 != 0,
            gear: (w[0] >> 16) as u8 as i8,
            axes: std::array::from_fn(|i| f32::from_bits(w[1 + i])),
            buttons: u64::from(w[9]) | u64::from(w[10]) << 32,
            switches: w[11].to_le_bytes(),
            max_angle: f32::from_bits(w[12]),
            id: w[13],
        }
    }
}

/// Where device states come from and forces go to. Lives on the worker
/// thread; `read` and `force` run every tick and must not block for long.
pub trait WheelBackend {
    /// Looks for plugged and unplugged devices. Called about once a second.
    fn rescan(&mut self) {}
    /// Fills the state of every slot (`DeviceKind::None` for empty ones).
    fn read(&mut self, out: &mut [DeviceState; MAX_DEVICES]);
    /// Plays a frame on every device that has force feedback.
    fn force(&mut self, frame: &FfbFrame);
}

/// Worker settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigConfig {
    /// Ticks per second: device reads and force feedback updates.
    pub rate_hz: u32,
    /// Seconds between looks for plugged and unplugged devices.
    pub rescan_s: f32,
    pub timing: FfbTiming,
}

impl Default for RigConfig {
    fn default() -> Self {
        RigConfig { rate_hz: 250, rescan_s: 1.0, timing: FfbTiming::default() }
    }
}

struct Shared {
    states: [Latest<DeviceState, 14>; MAX_DEVICES],
    /// Frame loop -> worker.
    wanted: Latest<FfbCommand, 8>,
    /// Worker -> anyone: the frame last sent to the devices, serial = tick.
    sent: Latest<FfbCommand, 8>,
    active: AtomicBool,
    exit: AtomicBool,
    ticks: AtomicU64,
}

/// One tick of the worker. Also run directly by a stepped rig in tests.
struct Core {
    backend: Box<dyn WheelBackend>,
    sched: FfbScheduler,
    shared: Arc<Shared>,
    states: [DeviceState; MAX_DEVICES],
    last_serial: u32,
    since_scan: f32,
    rescan_s: f32,
}

impl Core {
    /// Returns true when the rig is exiting and the force has reached zero.
    fn tick(&mut self, dt: f32) -> bool {
        self.since_scan += dt;
        if self.since_scan >= self.rescan_s {
            self.since_scan = 0.0;
            self.backend.rescan();
        }
        self.backend.read(&mut self.states);
        for (slot, state) in self.shared.states.iter().zip(&self.states) {
            slot.write(*state);
        }
        let cmd = self.shared.wanted.read();
        let fresh = (cmd.serial != self.last_serial).then_some(cmd.frame);
        self.last_serial = cmd.serial;
        let exiting = self.shared.exit.load(SeqCst);
        let out = self.sched.step(fresh, self.shared.active.load(SeqCst) && !exiting, dt);
        self.backend.force(&out);
        let tick = self.shared.ticks.fetch_add(1, SeqCst) + 1;
        self.shared.sent.write(FfbCommand { frame: out, serial: tick as u32 });
        exiting && self.sched.silent()
    }
}

/// The frame loop's handle on the devices.
pub struct WheelRig {
    shared: Arc<Shared>,
    join: Option<JoinHandle<()>>,
    /// A stepped rig keeps the core here and has no thread.
    core: Option<Core>,
    period_s: f32,
    serial: u32,
    /// What each slot held at the last `poll`, to report a device going away.
    seen: [DeviceKind; MAX_DEVICES],
    had_wheel: bool,
    /// `joyN.*` names, built once: per slot, axes then buttons then hats.
    joy_names: Vec<String>,
}

const JOY_PER_SLOT: usize = MAX_AXES + MAX_BUTTONS + MAX_SWITCHES * 4;
const WHEEL_AXES: [&str; 5] = ["wheel.steer", "wheel.throttle", "wheel.brake", "wheel.clutch", "wheel.handbrake"];
const WHEEL_BUTTONS: [&str; 22] = [
    "wheel.paddle_down",
    "wheel.paddle_up",
    "wheel.dpad_up",
    "wheel.dpad_down",
    "wheel.dpad_left",
    "wheel.dpad_right",
    "wheel.b1",
    "wheel.b2",
    "wheel.b3",
    "wheel.b4",
    "wheel.b5",
    "wheel.b6",
    "wheel.b7",
    "wheel.b8",
    "wheel.b9",
    "wheel.b10",
    "wheel.b11",
    "wheel.b12",
    "wheel.b13",
    "wheel.b14",
    "wheel.b15",
    "wheel.b16",
];
/// H-shifter slots and the gear number each stands for.
const WHEEL_GEARS: [(&str, i8); 8] = [("wheel.gear_r", -1), ("wheel.gear_1", 1), ("wheel.gear_2", 2), ("wheel.gear_3", 3), ("wheel.gear_4", 4), ("wheel.gear_5", 5), ("wheel.gear_6", 6), ("wheel.gear_7", 7)];
/// The pseudo source a rig uses to tell the mapper the wheel's rotation.
pub const SOURCE_WHEEL_ROTATION: &str = "wheel.rotation";
/// Hat directions as (suffix, the positions that count as that direction).
const HAT_DIRECTIONS: [(&str, [u8; 3]); 4] = [("up", [8, 1, 2]), ("right", [2, 3, 4]), ("down", [4, 5, 6]), ("left", [6, 7, 8])];

impl WheelRig {
    /// The devices of this computer: Windows.Gaming.Input on Windows with
    /// the `wheel` feature, otherwise a rig that never has a device.
    pub fn start() -> Result<WheelRig> {
        #[cfg(all(windows, feature = "wheel"))]
        {
            Self::threaded(|| Box::new(crate::wgi::Wgi::new()) as Box<dyn WheelBackend>, RigConfig::default())
        }
        #[cfg(not(all(windows, feature = "wheel")))]
        {
            Ok(Self::stepped(Box::new(NoDevices), RigConfig::default()))
        }
    }

    /// A rig with a worker thread. The backend is built on that thread, so
    /// it does not have to be `Send`.
    pub fn threaded<F>(make: F, config: RigConfig) -> Result<WheelRig>
    where
        F: FnOnce() -> Box<dyn WheelBackend> + Send + 'static,
    {
        let shared = new_shared();
        let period = Duration::from_secs_f64(1.0 / f64::from(config.rate_hz.clamp(10, 2000)));
        let worker = shared.clone();
        let join = std::thread::Builder::new()
            .name("wheel-io".into())
            .spawn(move || {
                let mut core = Core { backend: make(), sched: FfbScheduler::new(config.timing), shared: worker, states: [DeviceState::default(); MAX_DEVICES], last_serial: 0, since_scan: f32::INFINITY, rescan_s: config.rescan_s };
                let mut due = Instant::now();
                let mut last = due;
                loop {
                    let now = Instant::now();
                    let dt = now.duration_since(last).as_secs_f32().min(0.1);
                    last = now;
                    if core.tick(dt) {
                        break;
                    }
                    due += period;
                    let now = Instant::now();
                    if due > now {
                        std::thread::sleep(due - now);
                    } else if now - due > period * 8 {
                        // Fell far behind (the PC slept, a debugger stopped us): do not catch up.
                        due = now;
                    }
                }
                // The last word to every device is silence.
                core.backend.force(&FfbFrame::default());
            })
            .context("wheel thread")?;
        Ok(Self::assemble(shared, Some(join), None, period.as_secs_f32()))
    }

    /// A rig without a thread: the caller runs each tick with [`step`].
    /// For tests and for a backend that needs no thread.
    ///
    /// [`step`]: WheelRig::step
    pub fn stepped(backend: Box<dyn WheelBackend>, config: RigConfig) -> WheelRig {
        let shared = new_shared();
        let core = Core { backend, sched: FfbScheduler::new(config.timing), shared: shared.clone(), states: [DeviceState::default(); MAX_DEVICES], last_serial: 0, since_scan: f32::INFINITY, rescan_s: config.rescan_s };
        Self::assemble(shared, None, Some(core), 1.0 / config.rate_hz.clamp(10, 2000) as f32)
    }

    fn assemble(shared: Arc<Shared>, join: Option<JoinHandle<()>>, core: Option<Core>, period_s: f32) -> WheelRig {
        let mut joy_names = Vec::with_capacity(MAX_DEVICES * JOY_PER_SLOT);
        for slot in 1..=MAX_DEVICES {
            joy_names.extend((1..=MAX_AXES).map(|a| format!("joy{slot}.a{a}")));
            joy_names.extend((1..=MAX_BUTTONS).map(|b| format!("joy{slot}.b{b}")));
            for hat in 1..=MAX_SWITCHES {
                joy_names.extend(HAT_DIRECTIONS.iter().map(|(dir, _)| format!("joy{slot}.h{hat}_{dir}")));
            }
        }
        WheelRig { shared, join, core, period_s, serial: 0, seen: [DeviceKind::None; MAX_DEVICES], had_wheel: false, joy_names }
    }

    /// Runs one worker tick of a stepped rig. Does nothing on a threaded one.
    pub fn step(&mut self) {
        if let Some(core) = self.core.as_mut() {
            core.tick(self.period_s);
        }
    }

    /// The latest state of a device slot. Never waits.
    pub fn state(&self, slot: usize) -> DeviceState {
        self.shared.states.get(slot).map_or_else(DeviceState::default, Latest::read)
    }

    /// Devices connected right now.
    pub fn connected(&self) -> usize {
        (0..MAX_DEVICES).filter(|&i| self.state(i).kind != DeviceKind::None).count()
    }

    /// True if a connected device can play force feedback.
    pub fn has_ffb(&self) -> bool {
        (0..MAX_DEVICES).any(|i| self.state(i).ffb)
    }

    /// The frame to play from now on. Call it every frame: the worker fades
    /// to zero when frames stop arriving. Never waits.
    pub fn set_force(&mut self, frame: FfbFrame) {
        self.serial = self.serial.wrapping_add(1);
        self.shared.wanted.write(FfbCommand { frame, serial: self.serial });
    }

    /// `set_force` from what the truck reports.
    pub fn drive(&mut self, truck: &dyn SteeringFeel, gains: &FfbGains) {
        self.set_force(mix(&truck.feel(), gains));
    }

    /// False fades the force to zero and holds it there: paused, the window
    /// lost focus, a menu is up. True fades it back in. Starts false.
    pub fn set_active(&self, active: bool) {
        self.shared.active.store(active, SeqCst);
    }

    /// The frame the worker last sent to the devices, after fade and slew.
    pub fn sent(&self) -> FfbFrame {
        self.shared.sent.read().frame
    }

    /// Worker ticks so far.
    pub fn ticks(&self) -> u64 {
        self.shared.ticks.load(SeqCst)
    }
}

fn new_shared() -> Arc<Shared> {
    Arc::new(Shared {
        states: std::array::from_fn(|_| Latest::new(DeviceState::default())),
        wanted: Latest::new(FfbCommand::default()),
        sent: Latest::new(FfbCommand::default()),
        active: AtomicBool::new(false),
        exit: AtomicBool::new(false),
        ticks: AtomicU64::new(0),
    })
}

impl Drop for WheelRig {
    /// Fades the force to zero, then stops the worker. Takes at most the
    /// fade time (a quarter of a second by default).
    fn drop(&mut self) {
        self.shared.exit.store(true, SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        if let Some(mut core) = self.core.take() {
            for _ in 0..100_000 {
                if core.tick(self.period_s) {
                    break;
                }
            }
            core.backend.force(&FfbFrame::default());
        }
    }
}

impl AxisDevice for WheelRig {
    /// Reads the slots and reports every source. Does not wait or allocate.
    fn poll(&mut self, sink: &mut dyn FnMut(SourceKind, &str, f32)) {
        const DEV: SourceKind = SourceKind::Dev;
        let states: [DeviceState; MAX_DEVICES] = std::array::from_fn(|i| self.shared.states[i].read());
        let wheels = || states.iter().filter(|s| s.kind == DeviceKind::Wheel);
        if wheels().next().is_some() {
            for (i, name) in WHEEL_AXES.iter().enumerate() {
                let v = wheels().map(|s| s.axes[i]).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
                sink(DEV, name, v);
            }
            let buttons = wheels().fold(0u64, |a, s| a | s.buttons);
            for (i, name) in WHEEL_BUTTONS.iter().enumerate() {
                sink(DEV, name, f32::from(u8::from(buttons >> i & 1 != 0)));
            }
            let shifter = wheels().find(|s| s.shifter);
            for (name, gear) in WHEEL_GEARS {
                sink(DEV, name, shifter.map_or(f32::NAN, |s| f32::from(u8::from(s.gear == gear))));
            }
            sink(DEV, SOURCE_WHEEL_ROTATION, wheels().map(|s| s.max_angle).fold(0.0, f32::max));
        } else if self.had_wheel {
            for name in WHEEL_AXES.iter().chain(&WHEEL_BUTTONS).chain(WHEEL_GEARS.iter().map(|(n, _)| n)) {
                sink(DEV, name, f32::NAN);
            }
        }
        self.had_wheel = wheels().next().is_some();
        for (slot, s) in states.iter().enumerate() {
            let names = &self.joy_names[slot * JOY_PER_SLOT..(slot + 1) * JOY_PER_SLOT];
            if s.kind == DeviceKind::Raw {
                for (i, name) in names[..MAX_AXES].iter().enumerate() {
                    sink(DEV, name, s.axes[i]);
                }
                for (i, name) in names[MAX_AXES..MAX_AXES + MAX_BUTTONS].iter().enumerate() {
                    sink(DEV, name, f32::from(u8::from(s.buttons >> i & 1 != 0)));
                }
                for (i, name) in names[MAX_AXES + MAX_BUTTONS..].iter().enumerate() {
                    let held = HAT_DIRECTIONS[i % 4].1.contains(&s.switches[i / 4]);
                    sink(DEV, name, f32::from(u8::from(held)));
                }
            } else if self.seen[slot] == DeviceKind::Raw {
                for name in names {
                    sink(DEV, name, f32::NAN);
                }
            }
            self.seen[slot] = s.kind;
        }
    }
}

/// A backend with no devices.
pub struct NoDevices;

impl WheelBackend for NoDevices {
    fn read(&mut self, out: &mut [DeviceState; MAX_DEVICES]) {
        *out = [DeviceState::default(); MAX_DEVICES];
    }
    fn force(&mut self, _frame: &FfbFrame) {}
}

/// A recording of one device slot: one state per tick.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AxisLog {
    pub hz: u32,
    pub frames: Vec<DeviceState>,
}

impl AxisLog {
    pub fn new(hz: u32) -> Self {
        AxisLog { hz, frames: Vec::new() }
    }

    /// A made-up drive for trying things without a wheel: the rim swings
    /// left and right once every 4 s over a 900-degree wheel, the throttle
    /// rises over the first half and the brake over the second, the clutch
    /// dips once, the up paddle is tapped every 2 s, and the H-shifter walks
    /// through its slots.
    pub fn sweep(hz: u32, seconds: f32) -> AxisLog {
        let n = (seconds * hz as f32) as usize;
        let frames = (0..n)
            .map(|i| {
                let t = i as f32 / hz as f32;
                let u = t / seconds.max(1e-6);
                let mut s = DeviceState { kind: DeviceKind::Wheel, ffb: true, shifter: true, max_angle: 900.0, id: 0x0000_0001, ..Default::default() };
                s.axes[AXIS_STEER] = (t * std::f32::consts::TAU / 4.0).sin();
                s.axes[AXIS_THROTTLE] = (1.0 - (u * 4.0 - 1.0).abs()).clamp(0.0, 1.0);
                s.axes[AXIS_BRAKE] = (1.0 - (u * 4.0 - 3.0).abs()).clamp(0.0, 1.0);
                s.axes[AXIS_CLUTCH] = (1.0 - (u * 10.0 - 5.0).abs()).clamp(0.0, 1.0);
                if t.rem_euclid(2.0) < 0.1 {
                    s.buttons |= BUTTON_PADDLE_UP;
                }
                s.gear = [0, 1, 2, 3, 0, -1][(u * 6.0) as usize % 6];
                s
            })
            .collect();
        AxisLog { hz, frames }
    }

    /// Text form: a header line `wtsaxis 1 <hz>`, then one line per tick:
    /// kind (0 none, 1 wheel, 2 raw), force feedback (0/1), shifter (0/1),
    /// gear, buttons (hex), hat switches (hex), rotation in degrees, device
    /// id (hex), then the eight axes. `#` starts a comment.
    pub fn to_text(&self) -> String {
        use std::fmt::Write;
        let mut out = String::with_capacity(32 + self.frames.len() * 96);
        let _ = writeln!(out, "wtsaxis 1 {}", self.hz);
        let _ = writeln!(out, "# kind ffb shifter gear buttons hats rotation id axes[8]");
        for f in &self.frames {
            let kind = match f.kind {
                DeviceKind::None => 0,
                DeviceKind::Wheel => 1,
                DeviceKind::Raw => 2,
            };
            let _ = write!(out, "{kind} {} {} {} {:x} {:x} {} {:x}", u8::from(f.ffb), u8::from(f.shifter), f.gear, f.buttons, u32::from_le_bytes(f.switches), f.max_angle, f.id);
            for a in f.axes {
                let _ = write!(out, " {a}");
            }
            out.push('\n');
        }
        out
    }

    pub fn parse(text: &str) -> Result<AxisLog> {
        let mut lines = text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty());
        let head: Vec<&str> = lines.next().context("empty axis log")?.split_whitespace().collect();
        ensure!(head.len() == 3 && head[0] == "wtsaxis", "not an axis log");
        ensure!(head[1] == "1", "axis log version {}", head[1]);
        let hz: u32 = head[2].parse().context("axis log rate")?;
        ensure!((1..=10_000).contains(&hz), "axis log rate {hz}");
        let mut frames = Vec::new();
        for (n, line) in lines.enumerate() {
            let w: Vec<&str> = line.split_whitespace().collect();
            ensure!(w.len() == 8 + MAX_AXES, "axis log tick {n}: {} fields", w.len());
            let bad = || format!("axis log tick {n}");
            let mut s = DeviceState {
                kind: match w[0] {
                    "0" => DeviceKind::None,
                    "1" => DeviceKind::Wheel,
                    "2" => DeviceKind::Raw,
                    k => bail!("axis log tick {n}: kind {k}"),
                },
                ffb: w[1] == "1",
                shifter: w[2] == "1",
                gear: w[3].parse().with_context(bad)?,
                buttons: u64::from_str_radix(w[4], 16).with_context(bad)?,
                switches: u32::from_str_radix(w[5], 16).with_context(bad)?.to_le_bytes(),
                max_angle: w[6].parse().with_context(bad)?,
                id: u32::from_str_radix(w[7], 16).with_context(bad)?,
                ..Default::default()
            };
            for (a, text) in s.axes.iter_mut().zip(&w[8..]) {
                *a = text.parse().with_context(bad)?;
            }
            frames.push(s);
        }
        Ok(AxisLog { hz, frames })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.to_text()).with_context(|| path.display().to_string())
    }

    pub fn load(path: &Path) -> Result<AxisLog> {
        Self::parse(&std::fs::read_to_string(path).with_context(|| path.display().to_string())?)
    }
}

/// What a [`SimWheel`] was told to play, readable from the test.
pub struct SimProbe {
    last: Latest<FfbCommand, 8>,
    frames: AtomicU64,
    rescans: AtomicU64,
    /// Largest |constant| since the last `take_peak`, as f32 bits.
    peak: std::sync::atomic::AtomicU32,
}

impl SimProbe {
    /// The frame the device was last told to play.
    pub fn last(&self) -> FfbFrame {
        self.last.read().frame
    }
    /// Frames the device has been sent.
    pub fn frames(&self) -> u64 {
        self.frames.load(SeqCst)
    }
    pub fn rescans(&self) -> u64 {
        self.rescans.load(SeqCst)
    }
    /// The largest constant force magnitude since the last call.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, SeqCst))
    }
}

/// A simulated device in slot 0: replays an [`AxisLog`], one frame per
/// read, and records the force feedback it is sent.
pub struct SimWheel {
    log: AxisLog,
    at: usize,
    looped: bool,
    /// Reads during which the device is unplugged.
    unplugged: std::ops::Range<usize>,
    reads: usize,
    probe: Arc<SimProbe>,
}

impl SimWheel {
    /// Plays the log once and then holds its last frame, or loops.
    pub fn new(log: AxisLog, looped: bool) -> (SimWheel, Arc<SimProbe>) {
        let probe = Arc::new(SimProbe { last: Latest::new(FfbCommand::default()), frames: AtomicU64::new(0), rescans: AtomicU64::new(0), peak: std::sync::atomic::AtomicU32::new(0) });
        (SimWheel { log, at: 0, looped, unplugged: 0..0, reads: 0, probe: probe.clone() }, probe)
    }

    /// The device is absent during these reads (hot-plug tests).
    pub fn unplugged_during(mut self, reads: std::ops::Range<usize>) -> SimWheel {
        self.unplugged = reads;
        self
    }
}

impl WheelBackend for SimWheel {
    fn rescan(&mut self) {
        self.probe.rescans.fetch_add(1, SeqCst);
    }

    fn read(&mut self, out: &mut [DeviceState; MAX_DEVICES]) {
        *out = [DeviceState::default(); MAX_DEVICES];
        let n = self.log.frames.len();
        if n > 0 && !self.unplugged.contains(&self.reads) {
            out[0] = self.log.frames[self.at.min(n - 1)];
        }
        self.reads += 1;
        self.at = if self.looped && n > 0 { (self.at + 1) % n } else { (self.at + 1).min(n) };
    }

    fn force(&mut self, frame: &FfbFrame) {
        let n = self.probe.frames.fetch_add(1, SeqCst) + 1;
        self.probe.last.write(FfbCommand { frame: *frame, serial: n as u32 });
        let peak = f32::from_bits(self.probe.peak.load(SeqCst)).max(frame.constant.abs());
        self.probe.peak.store(peak.to_bits(), SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffb::{Rumble, SpeedCentering};
    use crate::{Bindings, InputMapper};

    fn wheel(steer: f32, throttle: f32) -> DeviceState {
        let mut s = DeviceState { kind: DeviceKind::Wheel, ffb: true, max_angle: 900.0, ..Default::default() };
        s.axes[AXIS_STEER] = steer;
        s.axes[AXIS_THROTTLE] = throttle;
        s
    }

    fn mapper() -> InputMapper {
        InputMapper::new(Bindings::parse(DEFAULT_WHEEL_BINDINGS).unwrap())
    }

    #[test]
    fn state_round_trips_through_the_slot_words() {
        let mut s = DeviceState { kind: DeviceKind::Raw, ffb: true, shifter: true, gear: -1, buttons: 0x8000_0001_0000_0003, switches: [1, 0, 8, 5], max_angle: 1080.0, id: 0x046d_c24f, ..Default::default() };
        s.axes = [0.1, -0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 1.0];
        assert_eq!(DeviceState::from_words(&s.to_words()), s);
        assert_eq!(DeviceState::from_words(&DeviceState::default().to_words()), DeviceState::default());
    }

    #[test]
    fn log_text_round_trip() {
        let log = AxisLog::sweep(50, 3.0);
        assert_eq!(log.frames.len(), 150);
        assert_eq!(AxisLog::parse(&log.to_text()).unwrap(), log);
        assert!(AxisLog::parse("hello").is_err());
        assert!(AxisLog::parse("wtsaxis 1 50\n1 1 0").is_err());
        assert!(AxisLog::parse("wtsaxis 2 50\n").is_err());
    }

    #[test]
    fn a_replayed_wheel_drives_the_controls() {
        let log = AxisLog { hz: 100, frames: vec![wheel(0.5, 0.25), wheel(-1.0, 1.0)] };
        let (sim, _) = SimWheel::new(log, false);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig { rate_hz: 100, ..Default::default() });
        let mut m = mapper();
        assert_eq!(rig.connected(), 0);
        rig.step();
        assert_eq!(rig.connected(), 1);
        assert!(rig.has_ffb());
        m.poll(&mut rig);
        let c = m.sample(0.01);
        assert!((c.steer - 0.5).abs() < 1e-6 && (c.throttle - 0.25).abs() < 1e-6 && c.brake == 0.0);
        rig.step();
        m.poll(&mut rig);
        let c = m.sample(0.01);
        assert!((c.steer + 1.0).abs() < 1e-6 && (c.throttle - 1.0).abs() < 1e-6);
        // Past the end the last frame holds.
        rig.step();
        assert_eq!(rig.state(0), wheel(-1.0, 1.0));
    }

    #[test]
    fn paddles_shifter_and_clutch_reach_the_mapper() {
        let mut a = wheel(0.0, 0.0);
        a.buttons = BUTTON_PADDLE_UP;
        a.shifter = true;
        a.gear = 3;
        a.axes[AXIS_CLUTCH] = 0.8;
        let mut b = a;
        b.buttons = BUTTON_PADDLE_DOWN;
        b.gear = -1;
        let (sim, _) = SimWheel::new(AxisLog { hz: 100, frames: vec![a, a, b, wheel(0.0, 0.0)] }, false);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig::default());
        let mut m = mapper();
        rig.step();
        m.poll(&mut rig);
        let c = m.sample(0.01);
        assert!(c.gear_up && !c.gear_down);
        assert_eq!(m.extras().h_gear, Some(3));
        assert!((m.extras().clutch - 0.8).abs() < 1e-6);
        rig.step();
        m.poll(&mut rig);
        assert!(!m.sample(0.01).gear_up, "a held paddle shifts once");
        rig.step();
        m.poll(&mut rig);
        assert!(m.sample(0.01).gear_down);
        assert_eq!(m.extras().h_gear, Some(-1));
        // A wheel without an H-shifter reports no H gear at all.
        rig.step();
        m.poll(&mut rig);
        m.sample(0.01);
        assert_eq!(m.extras().h_gear, None);
    }

    #[test]
    fn unplugging_releases_the_pedals_and_replugging_brings_them_back() {
        let (sim, probe) = SimWheel::new(AxisLog { hz: 100, frames: vec![wheel(0.7, 1.0)] }, true);
        let sim = sim.unplugged_during(3..6);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig { rate_hz: 100, rescan_s: 0.02, ..Default::default() });
        let mut m = mapper();
        let mut seen = Vec::new();
        for _ in 0..8 {
            rig.step();
            m.poll(&mut rig);
            let c = m.sample(0.01);
            seen.push((rig.connected(), c.throttle, c.steer));
        }
        assert_eq!(seen[2], (1, 1.0, 0.7));
        assert_eq!(seen[3], (0, 0.0, 0.0), "an unplugged wheel leaves no stuck throttle");
        assert_eq!(seen[5], (0, 0.0, 0.0));
        assert_eq!(seen[6], (1, 1.0, 0.7));
        assert!(probe.rescans() >= 3, "the worker keeps looking for devices");
    }

    #[test]
    fn raw_devices_get_numbered_sources() {
        let mut pedals = DeviceState { kind: DeviceKind::Raw, ..Default::default() };
        pedals.axes[1] = 0.9; // rests at 0.9, pressed 0.1
        pedals.axes[0] = 0.75;
        pedals.buttons = 1 << 4;
        pedals.switches[0] = 3;
        let (sim, _) = SimWheel::new(AxisLog { hz: 100, frames: vec![pedals] }, true);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig::default());
        let text = "throttle = dev:joy1.a2\nthrottle.range = 0.9 0.1\nsteer = dev:joy1.a1 centered\ngear_up = dev:joy1.b5\ngear_down = dev:joy1.h1_right\nbrake = dev:joy2.a1\n";
        let mut m = InputMapper::new(Bindings::parse(text).unwrap());
        rig.step();
        m.poll(&mut rig);
        let c = m.sample(0.01);
        assert_eq!(c.throttle, 0.0);
        assert!((c.steer - 0.5).abs() < 1e-6);
        assert!(c.gear_up && c.gear_down);
        assert_eq!(c.brake, 0.0, "slot 2 is empty");
    }

    #[test]
    fn rotation_range_comes_from_the_device() {
        let (sim, _) = SimWheel::new(AxisLog { hz: 100, frames: vec![wheel(0.3, 0.0)] }, true);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig::default());
        let mut m = InputMapper::new(Bindings::parse(&format!("{DEFAULT_WHEEL_BINDINGS}wheel.rotation = 540\n")).unwrap());
        rig.step();
        m.poll(&mut rig);
        // 0.3 of a 900-degree wheel is 0.5 of 540 degrees.
        assert!((m.sample(0.01).steer - 0.5).abs() < 1e-5);
    }

    #[test]
    fn force_fades_in_follows_and_ends_at_zero_stepped() {
        let (sim, probe) = SimWheel::new(AxisLog { hz: 250, frames: vec![wheel(0.0, 0.0)] }, true);
        let mut rig = WheelRig::stepped(Box::new(sim), RigConfig::default());
        let frame = FfbFrame { constant: -0.6, damper: 0.2, engine: Rumble { amplitude: 0.1, hz: 40.0 }, ..Default::default() };
        // Not active yet: nothing reaches the device.
        for _ in 0..50 {
            rig.set_force(frame);
            rig.step();
        }
        assert!(probe.last().is_zero());
        rig.set_active(true);
        for _ in 0..125 {
            rig.set_force(frame);
            rig.step();
        }
        assert!((probe.last().constant + 0.6).abs() < 1e-4 && (rig.sent().damper - 0.2).abs() < 1e-4);
        assert_eq!(probe.frames(), 175, "one frame per tick: a fixed rate");
        // Focus lost.
        rig.set_active(false);
        for _ in 0..70 {
            rig.set_force(frame);
            rig.step();
        }
        assert!(probe.last().is_zero());
        rig.set_active(true);
        for _ in 0..125 {
            rig.set_force(frame);
            rig.step();
        }
        assert!(probe.last().constant < -0.59);
        drop(rig);
        assert!(probe.last().is_zero(), "exit leaves the device silent");
    }

    #[test]
    fn worker_thread_sends_at_its_rate_and_exits_silent() {
        let (sim, probe) = SimWheel::new(AxisLog::sweep(200, 2.0), true);
        let mut rig = WheelRig::threaded(move || Box::new(sim) as Box<dyn WheelBackend>, RigConfig { rate_hz: 200, ..Default::default() }).unwrap();
        rig.set_active(true);
        let gains = FfbGains { master: 1.0, centering_low: 1.0, centering_high: 1.0, ..Default::default() };
        let start = Instant::now();
        let mut m = mapper();
        let mut moved = false;
        while start.elapsed() < Duration::from_millis(600) {
            m.poll(&mut rig);
            let c = m.sample(0.005);
            moved |= c.steer.abs() > 0.2;
            rig.drive(&SpeedCentering { steer: c.steer, speed: 20.0, ..Default::default() }, &gains);
            std::thread::sleep(Duration::from_millis(5));
        }
        let ticks = rig.ticks();
        assert!(moved, "the frame loop saw the simulated wheel move");
        assert!((30..=140).contains(&ticks), "about 120 ticks in 0.6 s at 200 Hz, got {ticks}");
        assert!(probe.take_peak() > 0.2, "centering force reached the device");
        // The frame loop hangs: frames stop, the worker fades out by itself.
        std::thread::sleep(Duration::from_millis(700));
        assert!(probe.last().is_zero(), "no frames for 0.7 s: silent");
        // And it comes back.
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(400) {
            rig.set_force(FfbFrame { constant: 0.5, ..Default::default() });
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(probe.last().constant > 0.45);
        let t = Instant::now();
        drop(rig);
        assert!(probe.last().is_zero(), "exit leaves the device silent");
        assert!(t.elapsed() < Duration::from_millis(600), "exit took {:?}", t.elapsed());
    }
}
