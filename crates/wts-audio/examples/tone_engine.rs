//! A synthesized engine tone driven by a `wts-drive` run.
//!
//! ```text
//! tone_engine [--game DIR] [--truck NAME] [--out FILE.wav] [--play]
//! ```
//!
//! 1. Drives a stock truck (its numbers read from the player's install) on a
//!    level strip: idle, full throttle up through the gears, lift, brake to a
//!    stop. Every tick's engine speed, pedal and road speed are kept.
//! 2. Builds three looping sounds by adding sine waves (nothing from the game):
//!    an engine loop at light load, a brighter one for full load, and road
//!    noise. All three are one second long at 1000 rev/min.
//! 3. Plays the run back through the mixer, one tick at a time: each tick sets
//!    the three voices' pitch and gain from that tick's numbers, then renders
//!    one tick of sound. The result goes to a WAV file. With `--play` the same
//!    commands also go to the sound card in real time.
//! 4. Reads the WAV back and measures it: length, peak, and the strongest low
//!    frequency in each half second against the engine's firing frequency.
//!
//! The engine is treated as a four-stroke inline six: three firings per turn.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use wts_audio::mixer::{self, Config, Handle, Sound, VoiceId, VoiceParams};
use wts_drive::collision::{CollisionWorld, SectorCollision};
use wts_drive::{TICK_HZ, Truck, TruckChoice, TruckSpec, TruckState, Tuning};
use wts_formats::vfs::Vfs;
use wts_input::Controls;
use wts_stream::SectorId;

const RATE: u32 = 48_000;
/// Engine speed the loops are made at.
const REF_RPM: f32 = 1000.0;
/// Firings per engine turn.
const FIRINGS: f32 = 3.0;

/// One tick of the run, as the sound needs it.
#[derive(Clone, Copy)]
struct Tick {
    rpm: f32,
    throttle: f32,
    speed: f32,
    gear: i32,
}

/// A deterministic stream of numbers in 0..1 (so the loops are the same every run).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// One second of sine waves at whole-number frequencies: it loops without a seam.
/// `partials` are (frequency in Hz, amplitude, phase in turns). Scaled to `peak`.
fn loop_of(partials: &[(u32, f32, f32)], peak: f32) -> Arc<Sound> {
    let mut data = vec![0.0f32; RATE as usize];
    for &(hz, amp, phase) in partials {
        let w = std::f64::consts::TAU * f64::from(hz) / f64::from(RATE);
        for (i, s) in data.iter_mut().enumerate() {
            *s += amp * (w * i as f64 + f64::from(phase) * std::f64::consts::TAU).sin() as f32;
        }
    }
    let top = data.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-9);
    for s in &mut data {
        *s *= peak / top;
    }
    Arc::new(Sound::new(RATE, 1, data))
}

/// The three loops: light-load engine, full-load engine, road noise.
fn loops() -> [Arc<Sound>; 3] {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    // At 1000 rev/min the engine fires 50 times a second.
    let fire = (REF_RPM / 60.0 * FIRINGS) as u32;
    // Light load: the firing note and a few soft overtones.
    let idle: Vec<_> = (1..=10u32).map(|n| (fire * n, 1.0 / (n * n) as f32, rng.next())).collect();
    // Full load: many strong overtones, and a little of the half-speed
    // rumble an engine has because its cylinders are not alike.
    let mut load: Vec<_> = (1..=40u32).map(|n| (fire * n, 1.0 / (n as f32).powf(1.1) * if n == 1 { 1.6 } else { 1.0 }, rng.next())).collect();
    load.extend((1..=5u32).map(|n| (fire * n + fire / 2, 0.05, rng.next())));
    // Road noise: 600 sine waves at random whole frequencies from 200 to 3000 Hz.
    let road: Vec<_> = (0..600).map(|_| (200 + (rng.next() * 2800.0) as u32, 0.3 + rng.next(), rng.next())).collect();
    [loop_of(&idle, 0.5), loop_of(&load, 0.5), loop_of(&road, 0.5)]
}

/// Pitch and gain of the three voices for one tick.
fn voice_params(t: &Tick, load: f32) -> [VoiceParams; 3] {
    let pitch = (t.rpm / REF_RPM).max(0.05);
    // Louder as it turns faster: half at idle speed, full at 2000 rev/min.
    let level = (0.35 + 0.65 * (t.rpm / 2000.0)).min(1.2);
    let running = (t.rpm / 300.0).clamp(0.0, 1.0);
    let mph = t.speed.abs() * 2.23694;
    [
        VoiceParams { gain: 0.55 * level * (1.0 - 0.6 * load) * running, pitch, ..VoiceParams::default() },
        VoiceParams { gain: 0.75 * level * load * running, pitch, ..VoiceParams::default() },
        VoiceParams { gain: 0.3 * (mph / 65.0).min(1.5), pitch: 0.6 + mph / 100.0, ..VoiceParams::default() },
    ]
}

/// The scripted run: one `Tick` per simulation tick.
fn drive(game: &str, truck_name: &str) -> Result<Vec<Tick>> {
    let vfs = Vfs::open(Path::new(game)).with_context(|| game.to_string())?;
    let spec = TruckSpec::load(&vfs, &TruckChoice { truck: truck_name, ..TruckChoice::default() })?;
    println!(
        "truck {} / {} / {}: idle {:.0}, limit {:.0} rev/min, {} forward gears",
        spec.truck,
        spec.engine.name,
        spec.gearbox.name,
        spec.engine.rpm_idle,
        spec.engine.rpm_limit,
        spec.gearbox.forward.len()
    );
    // A level strip 4 km wide and 24 km long, far from the map.
    let (pad_x, pad_z) = (200, 195..=200);
    let corners = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 0.0, 4000.0], [0.0, 0.0, 4000.0]];
    let mut world = CollisionWorld::new();
    world.set_known(pad_z.clone().map(|z| SectorId::new(pad_x, z)));
    for z in pad_z {
        let origin = [f64::from(pad_x) * 4000.0, 0.0, f64::from(z) * 4000.0];
        world.insert(SectorCollision::from_triangles(SectorId::new(pad_x, z), origin, &corners, &[[0, 2, 1], [0, 3, 2]]));
    }
    let start = [802_000.0, 0.02, 803_500.0];
    let mut truck = Truck::new(spec, Tuning::default(), start, [0.0, -1.0]);
    let hz = u64::from(TICK_HZ);
    let mut ticks = Vec::new();
    let mut state = TruckState { position: start, ..TruckState::default() };
    // Seconds: 0-3 idle, 3-33 full throttle, 33-37 coast, 37-41 half throttle, then brake to a stop, 3 more at idle.
    let mut stopped_at = None;
    loop {
        let t = state.tick;
        let c = match t / hz {
            0..3 => Controls { brake: 1.0, ..Controls::default() },
            3..33 => Controls { throttle: 1.0, ..Controls::default() },
            33..37 => Controls::default(),
            37..41 => Controls { throttle: 0.5, ..Controls::default() },
            _ => Controls { brake: 0.7, ..Controls::default() },
        };
        let view = world.view(truck.position()).context("the truck left the strip")?;
        state = truck.tick(c, &view);
        ticks.push(Tick { rpm: state.rpm, throttle: state.throttle, speed: state.speed, gear: state.gear });
        if t / hz >= 41 && state.speed.abs() < 0.05 && stopped_at.is_none() {
            stopped_at = Some(t);
        }
        if stopped_at.is_some_and(|s| t >= s + 3 * hz) || t > 120 * hz {
            break;
        }
    }
    Ok(ticks)
}

/// Feeds the run to a mixer. `after_tick` is called once per tick, after its commands.
fn play_run(audio: &mut Handle, ticks: &[Tick], mut after_tick: impl FnMut(usize)) {
    let sounds = loops();
    let mut voices: Option<[VoiceId; 3]> = None;
    // The pedal moves faster than an engine's sound does: follow it with a 0.15 s lag.
    let mut load = 0.0f32;
    for (i, t) in ticks.iter().enumerate() {
        load += (t.throttle - load) * (1.0 - (-1.0 / (0.15 * TICK_HZ as f32)).exp());
        let params = voice_params(t, load);
        match voices {
            None => voices = Some([0, 1, 2].map(|k| audio.play(&sounds[k], params[k], true).expect("a free voice"))),
            Some(v) => {
                for k in 0..3 {
                    audio.set(v[k], params[k]).expect("room in the queue");
                }
            }
        }
        after_tick(i);
        audio.collect();
    }
    if let Some(v) = voices {
        for id in v {
            audio.stop(id, 0.05).ok();
        }
    }
}

/// The strongest frequency between `lo` and `hi` Hz in `x` (Hann window, 0.25 Hz steps).
fn strongest(x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = x.len() as f32;
    let mut best = (0.0f32, lo);
    let mut f = lo;
    while f <= hi {
        let w = std::f32::consts::TAU * f / RATE as f32;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, &s) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
            let (sn, cs) = (w * i as f32).sin_cos();
            re += s * hann * cs;
            im += s * hann * sn;
        }
        let power = re * re + im * im;
        if power > best.0 {
            best = (power, f);
        }
        f += 0.25;
    }
    best.1
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let play = args.iter().position(|a| a == "--play").map(|i| args.remove(i)).is_some();
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        let v = args.get(i + 1).cloned();
        args.drain(i..(i + 2).min(args.len()));
        v
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let truck = take("--truck").unwrap_or_else(|| "kenworth.w900".into());
    let out = take("--out").map_or_else(|| std::env::temp_dir().join("ots_tone_engine.wav"), PathBuf::from);

    let ticks = drive(&game, &truck)?;
    let seconds = ticks.len() as f32 / TICK_HZ as f32;
    println!("run: {} ticks ({seconds:.1} s), top speed {:.1} mph, highest gear {}", ticks.len(), ticks.iter().fold(0.0f32, |m, t| m.max(t.speed)) * 2.23694, ticks.iter().map(|t| t.gear).max().unwrap_or(0));

    // Offline: render exactly one tick of sound after each tick's commands.
    let (mut audio, mut mix) = mixer::new(Config { rate: RATE, ..Config::default() });
    let per_tick = (RATE / TICK_HZ) as usize;
    assert_eq!(per_tick as u32 * TICK_HZ, RATE, "the tick rate divides the sample rate");
    let mut pcm = vec![0.0f32; ticks.len() * per_tick * 2];
    let mut low_gain = 1.0f32;
    let stats = audio.stats().clone();
    play_run(&mut audio, &ticks, |i| {
        mix.render(&mut pcm[i * per_tick * 2..(i + 1) * per_tick * 2]);
        low_gain = low_gain.min(stats.limiter_gain());
    });
    std::fs::write(&out, wts_audio::decode::wav_bytes(RATE, 2, &pcm)).with_context(|| out.display().to_string())?;

    // Measure the file, not the buffer.
    let back = wts_audio::decode::wav(&std::fs::read(&out)?)?;
    let peak = back.data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (back.data.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / back.data.len() as f64).sqrt();
    println!("wrote {}: {:.2} s, {} Hz, {} channels, 16-bit", out.display(), back.seconds(), back.rate, back.channels);
    println!("peak {:.3} ({:.1} dBFS), rms {:.3} ({:.1} dBFS), lowest limiter gain {:.3}", peak, 20.0 * peak.log10(), rms, 20.0 * rms.log10(), low_gain);

    println!("\n time  gear  mph   pedal  rev/min  firing Hz  heard Hz  error");
    let left: Vec<f32> = back.data.chunks_exact(2).map(|f| f[0]).collect();
    let window = 16_384usize;
    let delay = mix.latency_frames();
    let (mut worst, mut worst_steady, mut rows) = (0.0f32, 0.0f32, 0);
    let mut at = 0.5f32;
    while ((at * RATE as f32) as usize + window / 2 + delay) < left.len() {
        let centre = (at * RATE as f32) as usize;
        let x = &left[centre + delay - window / 2..centre + delay + window / 2];
        // The engine speed over the same window: its mean, and how much it moved.
        let t0 = ((centre - window / 2) * TICK_HZ as usize / RATE as usize).min(ticks.len() - 1);
        let t1 = ((centre + window / 2) * TICK_HZ as usize / RATE as usize).min(ticks.len() - 1);
        let span = &ticks[t0..=t1];
        let mean = span.iter().map(|t| t.rpm).sum::<f32>() / span.len() as f32;
        let moved = span.iter().fold(0.0f32, |m, t| m.max((t.rpm - mean).abs()));
        let expect = mean / 60.0 * FIRINGS;
        let heard = strongest(x, 12.0, 160.0);
        let err = (heard - expect).abs();
        let mid = &ticks[(centre * TICK_HZ as usize / RATE as usize).min(ticks.len() - 1)];
        let steady = moved < 25.0;
        println!("{at:5.1}  {:4}  {:5.1}  {:5.2}  {:7.0}  {:9.2}  {:8.2}  {:5.2}{}", mid.gear, mid.speed * 2.23694, mid.throttle, mean, expect, heard, err, if steady { "" } else { "  (engine speed changing)" });
        worst = worst.max(err);
        if steady {
            worst_steady = worst_steady.max(err);
        }
        rows += 1;
        at += 0.5;
    }
    println!("\n{rows} windows: largest error {worst:.2} Hz; {worst_steady:.2} Hz where the engine speed held within 25 rev/min");

    if play {
        let (mut live, output) = wts_audio::device::open(Config::default())?;
        println!("playing on {} ({} Hz, {} channels)", output.device_name, output.rate, output.channels);
        let started = std::time::Instant::now();
        play_run(&mut live, &ticks, |i| {
            let due = std::time::Duration::from_secs_f64((i + 1) as f64 / f64::from(TICK_HZ));
            if let Some(wait) = due.checked_sub(started.elapsed()) {
                std::thread::sleep(wait);
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        live.collect();
    }
    Ok(())
}
