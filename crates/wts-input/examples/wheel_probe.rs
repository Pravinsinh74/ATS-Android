//! Prints live wheel, pedal and shifter axes, the controls the bindings make
//! of them, and the force feedback that would be sent. Can record slot 0 to
//! an axis log and replay a log through the simulated wheel.
//!
//! ```text
//! cargo run --release -p wts-input --example wheel_probe -- --sim --seconds 4
//! ```

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use wts_input::ffb::SpeedCentering;
use wts_input::wheel::{AxisLog, DEFAULT_WHEEL_BINDINGS, DeviceKind, MAX_DEVICES, RigConfig, SimWheel, WheelBackend, WheelRig};
use wts_input::{Bindings, DEFAULT_BINDINGS, InputMapper};

const HELP: &str = "\
wheel_probe [--sim | --replay FILE] [--record FILE] [--seconds N] [--hz N] [--bindings FILE]
            [--ffb] [--speed MPS] [--lines N]

Reads the steering wheels, pedal sets and shifters of this PC (Windows.Gaming.Input) and prints,
several times a second, each device's axes, the controls the bindings make of them and the force
feedback frame the worker sent.

  --sim            use a made-up drive instead of real devices (no hardware needed)
  --replay FILE    replay an axis log through the simulated wheel
  --record FILE    save what device slot 1 did, as an axis log, when the run ends
  --seconds N      how long to run (default 10; a replay defaults to the log's length)
  --hz N           worker and recording rate (default 250; a replay uses the log's rate)
  --bindings FILE  bindings file (default: the built-in keyboard, gamepad and wheel bindings)
  --ffb            play force feedback: centering from the steering position at --speed
                   (off by default: with a real wheel the rim will pull)
  --speed MPS      pretend road speed for --ffb, m/s (default 20)
  --lines N        printed lines per second (default 10)
";

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let (mut sim, mut replay, mut record, mut seconds, mut hz, mut bindings, mut ffb, mut speed, mut lines) = (false, None::<PathBuf>, None::<PathBuf>, None::<f32>, 250u32, None::<PathBuf>, false, 20.0f32, 10.0f32);
    while let Some(a) = args.next() {
        let mut value = || args.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "--sim" => sim = true,
            "--replay" => replay = Some(value()?.into()),
            "--record" => record = Some(value()?.into()),
            "--seconds" => seconds = Some(value()?.parse()?),
            "--hz" => hz = value()?.parse()?,
            "--bindings" => bindings = Some(value()?.into()),
            "--ffb" => ffb = true,
            "--speed" => speed = value()?.parse()?,
            "--lines" => lines = value()?.parse()?,
            "--help" | "-h" => {
                print!("{HELP}");
                return Ok(());
            }
            _ => bail!("unknown argument {a}\n{HELP}"),
        }
    }
    let log = match (&replay, sim) {
        (Some(path), _) => Some(AxisLog::load(path)?),
        (None, true) => Some(AxisLog::sweep(hz, seconds.unwrap_or(10.0))),
        (None, false) => None,
    };
    let mut probe = None;
    let mut rig = match log {
        Some(log) => {
            hz = log.hz;
            seconds = seconds.or(Some(log.frames.len() as f32 / hz as f32));
            println!("simulated wheel: {} ticks at {hz} Hz ({:.1} s)", log.frames.len(), log.frames.len() as f32 / hz as f32);
            let (wheel, p) = SimWheel::new(log, false);
            probe = Some(p);
            WheelRig::threaded(move || Box::new(wheel) as Box<dyn WheelBackend>, RigConfig { rate_hz: hz, ..Default::default() })?
        }
        None => {
            println!("real devices through Windows.Gaming.Input (keep this window focused: Windows only reports input to the focused program)");
            WheelRig::start()?
        }
    };
    let seconds = seconds.unwrap_or(10.0);
    let text = match &bindings {
        Some(path) => std::fs::read_to_string(path).with_context(|| path.display().to_string())?,
        None => format!("{DEFAULT_BINDINGS}{DEFAULT_WHEEL_BINDINGS}"),
    };
    let mut mapper = InputMapper::new(Bindings::parse(&text)?);
    let gains = mapper.bindings().ffb;
    rig.set_active(ffb);

    let mut recorded = AxisLog::new(hz);
    let period = Duration::from_secs_f64(1.0 / f64::from(hz));
    let start = Instant::now();
    let (mut due, mut next_line, mut frames) = (start, 0.0f32, 0u64);
    let (mut steer_range, mut peak_force, mut most_devices) = ((0.0f32, 0.0f32), 0.0f32, 0usize);
    let mut line = String::with_capacity(512);
    loop {
        let t = start.elapsed().as_secs_f32();
        if t >= seconds {
            break;
        }
        mapper.poll(&mut rig);
        let c = mapper.sample(period.as_secs_f32());
        let extras = mapper.extras();
        rig.drive(&SpeedCentering { steer: c.steer, speed, engine_rpm: 900.0 + 900.0 * c.throttle, throttle: c.throttle }, &gains);
        let sent = rig.sent();
        frames += 1;
        steer_range = (steer_range.0.min(c.steer), steer_range.1.max(c.steer));
        peak_force = peak_force.max(sent.constant.abs());
        most_devices = most_devices.max(rig.connected());
        if record.is_some() {
            recorded.frames.push(rig.state(0));
        }
        if t >= next_line {
            use std::fmt::Write;
            next_line += 1.0 / lines.max(0.1);
            line.clear();
            let _ = write!(line, "{t:6.2} s |");
            for slot in 0..MAX_DEVICES {
                let s = rig.state(slot);
                match s.kind {
                    DeviceKind::None => {}
                    DeviceKind::Wheel => {
                        let _ = write!(line, " [{}] wheel {:04x}:{:04x} {:.0} deg steer {:+.3} thr {:.2} brk {:.2} clu {:.2} hbk {:.2} gear {} btn {:06x}{} |", slot + 1, s.id >> 16, s.id & 0xffff, s.max_angle, s.axes[0], s.axes[1], s.axes[2], s.axes[3], s.axes[4], s.gear, s.buttons, if s.ffb { " ffb" } else { "" });
                    }
                    DeviceKind::Raw => {
                        let _ = write!(line, " [{}] joy {:04x}:{:04x} axes", slot + 1, s.id >> 16, s.id & 0xffff);
                        for a in s.axes {
                            let _ = write!(line, " {a:.2}");
                        }
                        let _ = write!(line, " btn {:x} hat {:?}{} |", s.buttons, s.switches, if s.ffb { " ffb" } else { "" });
                    }
                }
            }
            if rig.connected() == 0 {
                line.push_str(" no devices |");
            }
            let _ = write!(line, " controls: steer {:+.3} thr {:.2} brk {:.2} clutch {:.2} H {} {}{} | ffb: const {:+.3} spring {:.2} damper {:.2} engine {:.2}@{:.0}Hz", c.steer, c.throttle, c.brake, extras.clutch, extras.h_gear.map_or("-".to_string(), |g| g.to_string()), if c.gear_up { "UP " } else { "" }, if c.gear_down { "DOWN " } else { "" }, sent.constant, sent.spring, sent.damper, sent.engine.amplitude, sent.engine.hz);
            println!("{line}");
        }
        due += period;
        let now = Instant::now();
        if due > now {
            std::thread::sleep(due - now);
        } else {
            due = now;
        }
    }
    let elapsed = start.elapsed().as_secs_f32();
    let ticks = rig.ticks();
    println!("ran {elapsed:.2} s: {frames} polls, {ticks} worker ticks ({:.0} per second, asked {hz}); most devices at once {most_devices}; steer {:+.3} to {:+.3}; peak constant force sent {peak_force:.3}", ticks as f32 / elapsed, steer_range.0, steer_range.1);
    drop(rig);
    if let Some(p) = probe {
        println!("simulated wheel after exit: {} force frames received, last frame zero: {}", p.frames(), p.last().is_zero());
    }
    if let Some(path) = record {
        recorded.save(&path)?;
        println!("recorded {} ticks of device slot 1 to {}", recorded.frames.len(), path.display());
    }
    Ok(())
}
