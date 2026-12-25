//! Renders the one-shot events `ots` plays straight from the game's FMOD banks (event volume, pitch and
//! sample choice as the reader applies them) and prints each one's peak and RMS in dBFS, its length and the
//! dominant frequency. The peaks are the targets for the levels in `truck_synth.rs` (`BANK_PEAK`).
//!
//! `cargo run --release -p wts-audio --example bank_levels -- [--game DIR] [--hold S]`
//! Reads the player's install; writes nothing. Looped events and parameter-held events are held `--hold`
//! seconds (default 2.5) with their `play` parameter at 1, then released.

use std::path::Path;

use anyhow::{Context, Result};
use wts_audio::fev_play;
use wts_audio::mixer::{self, Config, VoiceParams};
use wts_formats::vfs::Vfs;

const RATE: u32 = 48_000;
const STEP: usize = 480;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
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
    let hold: f32 = take("--hold").and_then(|s| s.parse().ok()).unwrap_or(2.5);
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;
    // (label, bank, event, parameter held at 1 for `hold` seconds)
    let list: &[(&str, &str, &str, Option<&str>)] = &[
        ("horn", "sound/truck/horn_default.bank", "event:/horn/default", Some("play")),
        ("air horn", "sound/truck/air_horn_default.bank", "event:/horn_air/default", Some("play")),
        ("air brake release", "sound/truck/effects.bank", "event:/effects/air_brake", None),
        ("air brake 2", "sound/truck/effects.bank", "event:/effects/air_brake_2", None),
        ("air brake 3", "sound/truck/effects.bank", "event:/effects/air_brake_3", None),
        ("gear change", "sound/truck/effects.bank", "event:/effects/air_gear", None),
        ("gear change 2", "sound/truck/effects.bank", "event:/effects/air_gear_2", None),
        ("gear change 3", "sound/truck/effects.bank", "event:/effects/air_gear_3", None),
        ("reverse beeper", "sound/truck/effects.bank", "event:/effects/reverse", Some("play")),
        ("trailer couple", "sound/truck/effects.bank", "event:/effects/hook_attach", None),
        ("trailer cables", "sound/truck/effects.bank", "event:/effects/trailer_cables", None),
        ("trailer uncouple", "sound/truck/effects.bank", "event:/effects/hook_detach", None),
        ("air cutoff", "sound/truck/effects.bank", "event:/effects/air_cutoff", None),
        ("wipers out", "sound/truck/interior_wipers.bank", "event:/interior/wipers_up", None),
        ("wipers back", "sound/truck/interior_wipers.bank", "event:/interior/wipers_down", None),
        ("blinker on", "sound/truck/interior_blinkers.bank", "event:/interior/blinker_on", None),
        ("blinker off", "sound/truck/interior_blinkers.bank", "event:/interior/blinker_off", None),
        ("parking brake set", "sound/truck/kenworth_w900.bank", "event:/interior/stick_park_brake", None),
        ("parking brake off", "sound/truck/kenworth_w900.bank", "event:/interior/stick_park_brake_off", None),
        ("blinker stalk", "sound/truck/kenworth_w900.bank", "event:/interior/stick_blinker", None),
        ("engine start (play=1)", "sound/truck/kenworth_w900.bank", "event:/engine/engine", Some("play")),
    ];
    println!("| sound | event | peak dBFS | rms dBFS (audible) | audible s | Hz | min..max distance |");
    println!("|---|---|---|---|---|---|---|");
    for (label, bank_path, event, param) in list {
        let render = || -> Result<String> {
            let bytes = vfs.read(bank_path)?;
            let guids = String::from_utf8_lossy(&vfs.read(&format!("{bank_path}.guids"))?).into_owned();
            let (bank, mut inst) = fev_play::load_event(&bytes, &guids, event)?;
            let dist = bank.event_by_path(event).map(|e| format!("{:.1}..{:.0}", e.min_distance, e.max_distance)).unwrap_or_default();
            let (mut audio, mut mix) = mixer::new(Config { rate: RATE, ..Config::default() });
            let mut pcm: Vec<f32> = Vec::new();
            let mut quiet = 0;
            for i in 0..1200 {
                let t = i as f32 * STEP as f32 / RATE as f32;
                if let Some(p) = param {
                    inst.set_parameter(p, if t < hold { 1.0 } else { 0.0 });
                }
                inst.advance(STEP as f32 / RATE as f32);
                inst.apply(&mut audio, &|gain, pitch| VoiceParams { gain, pitch, ..VoiceParams::default() });
                let at = pcm.len();
                pcm.resize(at + STEP * 2, 0.0);
                mix.render(&mut pcm[at..]);
                audio.collect();
                let level = pcm[at..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
                quiet = if level < 1e-4 && i > 5 { quiet + 1 } else { 0 };
                if quiet >= 10 {
                    break;
                }
            }
            let peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let loud: Vec<f32> = pcm.chunks(STEP * 2).filter(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs())) > 1e-3).flatten().copied().collect();
            let rms = (loud.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / loud.len().max(1) as f64).sqrt();
            // Dominant frequency by zero crossings of the loudest 0.5 s is too coarse: use autocorrelation of the loudest 4096.
            let mono: Vec<f32> = pcm.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
            let (mut bi, mut be) = (0, 0.0f32);
            let mut i = 0;
            while i + 4096 < mono.len() {
                let e: f32 = mono[i..i + 4096].iter().map(|x| x * x).sum();
                if e > be {
                    be = e;
                    bi = i;
                }
                i += 2048;
            }
            let seg = if mono.len() >= bi + 4096 { &mono[bi..bi + 4096] } else { &mono[..] };
            let (mut best_lag, mut best_c) = (0usize, 0.0f32);
            for lag in 16..1200.min(seg.len() / 2) {
                let c: f32 = (0..seg.len() - lag).map(|k| seg[k] * seg[k + lag]).sum();
                if c > best_c {
                    best_c = c;
                    best_lag = lag;
                }
            }
            let hz = if best_lag > 0 { RATE as f32 / best_lag as f32 } else { 0.0 };
            Ok(format!("| {label} | {event} | {:.1} | {:.1} | {:.2} | {hz:.0} | {dist} |", db(f64::from(peak)), db(rms), loud.len() as f32 / 2.0 / RATE as f32))
        };
        match render() {
            Ok(line) => println!("{line}"),
            Err(e) => println!("| {label} | {event} | error: {e:#} | | | | |"),
        }
    }
    Ok(())
}
