//! Plays a truck's engine event straight from the game's FMOD bank, driven by
//! the rev/min and pedal of a `wts-drive` acceleration run, and writes a WAV.
//! Then measures the result: which sample carries the sound at each moment, the
//! pitch heard against the pitch the bank's auto-pitch numbers predict, and
//! whether the level jumps or drops out where one sample hands over to the next.
//!
//! `cargo run --release -p wts-audio --example fev_engine -- [--game DIR] [--out FILE.wav]`
//! Reads the player's install. Nothing from the game is written except the mixed WAV.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use wts_audio::fev_play::{self, EventInstance};
use wts_audio::mixer::{self, Config, VoiceParams};
use wts_drive::collision::{CollisionWorld, SectorCollision};
use wts_drive::{TICK_HZ, Truck, TruckChoice, TruckSpec, TruckState, Tuning};
use wts_formats::vfs::Vfs;
use wts_input::Controls;
use wts_stream::SectorId;

const RATE: u32 = 48_000;

#[derive(Clone, Copy)]
struct Tick {
    rpm: f32,
    throttle: f32,
}

/// The scripted run of `tone_engine`: idle, 30 s of full throttle, coast, half throttle, brake to a stop.
fn drive(vfs: &Vfs, truck_name: &str) -> Result<Vec<Tick>> {
    let spec = TruckSpec::load(vfs, &TruckChoice { truck: truck_name, ..TruckChoice::default() })?;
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
        ticks.push(Tick { rpm: state.rpm, throttle: state.throttle });
        if t / hz >= 41 && state.speed.abs() < 0.05 && stopped_at.is_none() {
            stopped_at = Some(t);
        }
        if stopped_at.is_some_and(|s| t >= s + 3 * hz) || t > 120 * hz {
            break;
        }
    }
    Ok(ticks)
}

/// The strongest frequency between `lo` and `hi` Hz in `x` (Hann window, steps of 0.2 %).
fn strongest(x: &[f32], rate: u32, lo: f32, hi: f32) -> f32 {
    let n = x.len() as f32;
    let mut best = (0.0f32, lo);
    let mut f = lo;
    while f <= hi {
        let w = std::f32::consts::TAU * f / rate as f32;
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
        f *= 1.002;
    }
    best.1
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
}

/// What the player said at one tick: the loudest sample, its pitch factor, how many sounded.
#[derive(Clone, Copy, Default)]
struct Heard {
    sample: u32,
    pitch: f32,
    voices: usize,
    /// Sum of squared gains of everything sounding.
    power: f32,
}

/// Renders the event with `feed` setting the parameters before each tick. Returns left-channel-plus-right mono and the per-tick state.
fn render(inst: &mut EventInstance, ticks: usize, mut feed: impl FnMut(usize, &mut EventInstance)) -> (Vec<f32>, Vec<Heard>, usize) {
    let (mut audio, mut mix) = mixer::new(Config { rate: RATE, ..Config::default() });
    let per_tick = (RATE / TICK_HZ) as usize;
    let mut pcm = vec![0.0f32; ticks * per_tick * 2];
    let mut heard = Vec::with_capacity(ticks);
    for i in 0..ticks {
        feed(i, inst);
        inst.advance(1.0 / TICK_HZ as f32);
        inst.apply(&mut audio, &|gain, pitch| VoiceParams { gain: gain * 0.5, pitch, ..VoiceParams::default() });
        let mut h = Heard::default();
        let mut top = 0.0f32;
        for s in inst.sounding() {
            h.voices += 1;
            h.power += s.gain * s.gain;
            if s.gain > top {
                top = s.gain;
                h.sample = s.sample;
                h.pitch = s.pitch;
            }
        }
        heard.push(h);
        mix.render(&mut pcm[i * per_tick * 2..(i + 1) * per_tick * 2]);
        audio.collect();
    }
    (pcm, heard, mix.latency_frames())
}

/// Level of `pcm` (interleaved stereo) in blocks of `block` frames, in dB.
fn levels(pcm: &[f32], block: usize) -> Vec<f64> {
    pcm.chunks_exact(block * 2).map(|c| db((c.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / c.len() as f64).sqrt())).collect()
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        let v = args.get(i + 1).cloned();
        args.drain(i..(i + 2).min(args.len()));
        v
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let truck = take("--truck").unwrap_or_else(|| "kenworth.w900".into());
    let bank_path = take("--bank").unwrap_or_else(|| "sound/truck/kenworth_w900.bank".into());
    let event = take("--event").unwrap_or_else(|| "event:/engine/engine".into());
    let out = take("--out").map_or_else(|| std::env::temp_dir().join("ots_fev_engine.wav"), PathBuf::from);

    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;
    let bytes = vfs.read(&bank_path)?;
    let guids = String::from_utf8_lossy(&vfs.read(&format!("{bank_path}.guids"))?).into_owned();
    let (bank, mut inst) = fev_play::load_event(&bytes, &guids, &event)?;
    let image = wts_audio::fsb5::bank_fsb5(&bytes)?.into_iter().next().context("the bank has no samples")?;
    let fsb = wts_audio::fsb5::Fsb5::parse(&bytes[image.clone()])?;
    let name = |i: u32| fsb.samples.get(i as usize).and_then(|s| s.name.clone()).unwrap_or_else(|| format!("#{i}"));
    println!("{bank_path} {event}: {} layout problems in the bank", bank.problems.len());
    for (n, lo, hi, v) in inst.parameters() {
        println!("  parameter {n}: {lo}..{hi}, starts at {v}");
    }

    // 1. The acceleration run.
    let ticks = drive(&vfs, &truck)?;
    let mut load = 0.0f32;
    let (pcm, heard, delay) = render(&mut inst, ticks.len(), |i, inst| {
        let t = ticks[i];
        // The pedal moves faster than an engine's sound does: follow it with a 0.15 s lag.
        load += (t.throttle - load) * (1.0 - (-1.0 / (0.15 * TICK_HZ as f32)).exp());
        inst.set_parameter("rpm", t.rpm);
        inst.set_parameter("load", load);
        inst.set_parameter("play", 1.0);
    });
    std::fs::write(&out, wts_audio::decode::wav_bytes(RATE, 2, &pcm)).with_context(|| out.display().to_string())?;
    let back = wts_audio::decode::wav(&std::fs::read(&out)?)?;
    let peak = back.data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (back.data.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / back.data.len() as f64).sqrt();
    println!("\nwrote {}: {:.2} s, {} Hz, {} channels; peak {:.1} dBFS, rms {:.1} dBFS", out.display(), back.seconds(), back.rate, back.channels, db(f64::from(peak)), db(rms));

    // Each sample's own strongest low frequency, measured from the decoded sample.
    let mut own: std::collections::BTreeMap<u32, f32> = std::collections::BTreeMap::new();
    let mut own_hz = |i: u32| -> f32 {
        *own.entry(i).or_insert_with(|| {
            let Ok(s) = wts_audio::decode::fsb5_sample(&bytes[image.clone()], &fsb, i as usize) else { return 0.0 };
            let ch = s.channels as usize;
            let n = (s.frames() as usize).min(32_768);
            let mono: Vec<f32> = (0..n).map(|k| (0..ch).map(|c| s.data[k * ch + c]).sum::<f32>() / ch as f32).collect();
            strongest(&mono, s.rate, 20.0, 400.0)
        })
    };

    println!("\n time  rev/min  pedal  voices  loudest sample    its pitch  predicted Hz  heard Hz  off      rev/min/20");
    let mono: Vec<f32> = back.data.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect();
    let window = 16_384usize;
    let per_tick = (RATE / TICK_HZ) as usize;
    let (mut rows, mut steady_rows, mut within, mut worst) = (0, 0, 0, 0.0f32);
    let mut pairs: Vec<(f32, f32)> = Vec::new();
    let mut at = 0.5f32;
    while ((at * RATE as f32) as usize + window / 2 + delay) < mono.len() {
        let centre = (at * RATE as f32) as usize;
        let x = &mono[centre + delay - window / 2..centre + delay + window / 2];
        let t0 = ((centre - window / 2) / per_tick).min(ticks.len() - 1);
        let t1 = ((centre + window / 2) / per_tick).min(ticks.len() - 1);
        let span = &ticks[t0..=t1];
        let mean = span.iter().map(|t| t.rpm).sum::<f32>() / span.len() as f32;
        let moved = span.iter().fold(0.0f32, |m, t| m.max((t.rpm - mean).abs()));
        let h = heard[(centre / per_tick).min(heard.len() - 1)];
        let same = heard[t0..=t1].iter().all(|k| k.sample == h.sample);
        let predicted = own_hz(h.sample) * h.pitch;
        let got = strongest(x, RATE, predicted * 0.85, predicted * 1.18);
        let off = (got / predicted - 1.0) * 100.0;
        let steady = moved < 25.0 && same && h.voices > 0;
        println!(
            "{at:5.1}  {mean:7.0}  {:5.2}  {:6}  {:16}  {:9.3}  {predicted:12.2}  {got:8.2}  {off:+5.1}%  {:10.2}{}",
            ticks[(centre / per_tick).min(ticks.len() - 1)].throttle,
            h.voices,
            name(h.sample),
            h.pitch,
            mean / 20.0,
            if steady { "" } else { "  (changing)" }
        );
        rows += 1;
        if steady {
            steady_rows += 1;
            worst = worst.max(off.abs());
            if off.abs() <= 1.0 {
                within += 1;
            }
        }
        pairs.push((mean, strongest(x, RATE, 20.0, 400.0)));
        at += 0.5;
    }
    println!("\n{rows} windows, {steady_rows} steady (rev/min within 25, one loudest sample): heard pitch within 1 % of the predicted pitch in {within}; largest difference {worst:.1} %");
    // Does the pitch rise with the engine speed? Rank correlation of heard pitch against rev/min over all windows.
    let rank = |v: Vec<f32>| -> Vec<f32> {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|a, b| v[*a].partial_cmp(&v[*b]).unwrap());
        let mut r = vec![0.0f32; v.len()];
        for (k, i) in idx.into_iter().enumerate() {
            r[i] = k as f32;
        }
        r
    };
    let (ra, rb) = (rank(pairs.iter().map(|p| p.0).collect()), rank(pairs.iter().map(|p| p.1).collect()));
    let n = ra.len() as f32;
    let (ma, mb) = (ra.iter().sum::<f32>() / n, rb.iter().sum::<f32>() / n);
    let cov: f32 = ra.iter().zip(&rb).map(|(a, b)| (a - ma) * (b - mb)).sum();
    let (va, vb): (f32, f32) = (ra.iter().map(|a| (a - ma).powi(2)).sum(), rb.iter().map(|b| (b - mb).powi(2)).sum());
    println!("rank correlation of the strongest 20-400 Hz frequency with rev/min over all windows: {:.2}", cov / (va * vb).sqrt().max(1e-9));

    // Gaps in the run: ticks with the engine running and nothing sounding, and the quietest 50 ms block.
    let silent_ticks = heard.iter().skip(TICK_HZ as usize).filter(|h| h.voices == 0 || h.power <= 0.0).count();
    let lv = levels(&pcm, RATE as usize / 20);
    let body = &lv[20..lv.len().saturating_sub(2)];
    let mut sorted = body.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = sorted[sorted.len() / 2];
    let step = body.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f64, f64::max);
    println!("run: {silent_ticks} ticks with nothing sounding after the first second; 50 ms blocks: median {median:.1} dBFS, quietest {:.1} dBFS, largest block-to-block change {step:.2} dB", sorted[0]);

    // 2. Crossfades alone: slow sweeps of rev/min across the whole range at a fixed load.
    for (label, fixed_load) in [("load 1", 1.0f32), ("load 0", 0.0)] {
        let (_, mut inst) = fev_play::load_event(&bytes, &guids, &event)?;
        let (lo, hi) = inst.parameters().find(|p| p.0 == "rpm").map_or((350.0, 3000.0), |p| (p.1, p.2));
        let lead = 4 * TICK_HZ as usize; // let the start sound pass
        let sweep = 40 * TICK_HZ as usize;
        let (pcm, heard, _) = render(&mut inst, lead + sweep, |i, inst| {
            let k = i.saturating_sub(lead) as f32 / sweep as f32;
            inst.set_parameter("rpm", lo + (hi - lo) * k);
            inst.set_parameter("load", fixed_load);
            inst.set_parameter("play", 1.0);
        });
        let lv = levels(&pcm, RATE as usize / 20);
        let body = &lv[lead * 20 / TICK_HZ as usize + 2..lv.len() - 2];
        let step = body.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f64, f64::max);
        let (min, max) = body.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
        // The player's own numbers: summed power of the gains, tick to tick.
        let hs = &heard[lead..];
        let gain_step = hs.windows(2).map(|w| (db(f64::from(w[1].power.sqrt())) - db(f64::from(w[0].power.sqrt()))).abs()).fold(0.0f64, f64::max);
        let none = hs.iter().filter(|h| h.voices == 0 || h.power <= 0.0).count();
        let mut order: Vec<u32> = Vec::new();
        for h in hs {
            if order.last() != Some(&h.sample) {
                order.push(h.sample);
            }
        }
        let handovers = order.len().saturating_sub(1);
        println!(
            "sweep {lo:.0}..{hi:.0} rev/min in 40 s at {label}: {handovers} handovers ({}); ticks with nothing sounding {none}; 50 ms blocks {min:.1}..{max:.1} dBFS, largest block-to-block change {step:.2} dB; largest tick-to-tick change of the summed gain {gain_step:.2} dB",
            order.iter().map(|i| name(*i)).collect::<Vec<_>>().join(" > ")
        );
        // The same over 250 ms blocks, which hold several firings even at idle.
        let lv4 = levels(&pcm, RATE as usize / 4);
        let body4 = &lv4[lead * 4 / TICK_HZ as usize + 1..lv4.len() - 1];
        let step4 = body4.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f64, f64::max);
        println!("  250 ms blocks: largest block-to-block change {step4:.2} dB");
    }
    Ok(())
}
