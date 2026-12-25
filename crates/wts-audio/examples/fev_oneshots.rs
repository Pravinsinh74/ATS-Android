//! Plays three simple events straight from the game's FMOD banks (the horn,
//! the air brake hiss and the turn signal click), writes one WAV each and
//! prints what was measured in the files.
//!
//! `cargo run --release -p wts-audio --example fev_oneshots -- [--game DIR] [--out DIR]`
//! Reads the player's install. Nothing from the game is written except the mixed WAVs.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use wts_audio::fev_play;
use wts_audio::mixer::{self, Config, VoiceParams};
use wts_formats::vfs::Vfs;

const RATE: u32 = 48_000;
const STEP: usize = 480; // 10 ms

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
    let out = take("--out").map_or_else(std::env::temp_dir, PathBuf::from);
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;

    // Name, bank, event, the parameter that holds it on (set to 1, then 0 after `held` seconds).
    let sounds: [(&str, &str, &str, Option<(&str, f32)>); 3] = [
        ("horn", "sound/truck/horn_default.bank", "event:/horn/default", Some(("play", 1.0))),
        ("air_brake", "sound/truck/effects.bank", "event:/effects/air_brake", None),
        ("turn_signal", "sound/truck/interior_blinkers.bank", "event:/interior/blinker_on", None),
    ];
    for (name, bank_path, event, hold) in sounds {
        let bytes = vfs.read(bank_path)?;
        let guids = String::from_utf8_lossy(&vfs.read(&format!("{bank_path}.guids"))?).into_owned();
        let (bank, mut inst) = fev_play::load_event(&bytes, &guids, event)?;
        let gaps: Vec<String> = bank.event_by_path(event).map(|e| bank.event_gaps(e)).map(|(a, b)| a.into_iter().chain(b).collect()).unwrap_or_default();
        let (mut audio, mut mix) = mixer::new(Config { rate: RATE, ..Config::default() });
        let mut pcm: Vec<f32> = Vec::new();
        let (mut started, mut most) = (std::collections::BTreeSet::new(), 0usize);
        let mut quiet = 0;
        for i in 0..600 {
            let t = i as f32 * STEP as f32 / RATE as f32;
            if let Some((p, held)) = hold {
                inst.set_parameter(p, if t < held { 1.0 } else { 0.0 });
            }
            inst.advance(STEP as f32 / RATE as f32);
            inst.apply(&mut audio, &|gain, pitch| VoiceParams { gain, pitch, ..VoiceParams::default() });
            let now: Vec<u32> = inst.sounding().map(|s| s.sample).collect();
            most = most.max(now.len());
            started.extend(now);
            let at = pcm.len();
            pcm.resize(at + STEP * 2, 0.0);
            mix.render(&mut pcm[at..]);
            audio.collect();
            // Stop 100 ms after the output falls silent.
            let level = pcm[at..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
            quiet = if level < 1e-4 && i > 5 { quiet + 1 } else { 0 };
            if quiet >= 10 {
                break;
            }
        }
        let file = out.join(format!("ots_fev_{name}.wav"));
        std::fs::write(&file, wts_audio::decode::wav_bytes(RATE, 2, &pcm)).with_context(|| file.display().to_string())?;
        let back = wts_audio::decode::wav(&std::fs::read(&file)?)?;
        let peak = back.data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let rms = (back.data.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / back.data.len().max(1) as f64).sqrt();
        let blocks: Vec<f32> = back.data.chunks(STEP * 2).map(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs()))).collect();
        let first = blocks.iter().position(|b| *b > 1e-3).unwrap_or(0);
        let last = blocks.iter().rposition(|b| *b > 1e-3).unwrap_or(0);
        println!(
            "{name}: {bank_path} {event}\n  wrote {}: {:.2} s; audible from {:.2} s to {:.2} s; peak {:.1} dBFS, rms {:.1} dBFS; samples used {:?}, most at once {most}; event ended by its own data: {}\n  not applied: {}",
            file.display(),
            back.seconds(),
            first as f32 * 0.01,
            (last + 1) as f32 * 0.01,
            db(f64::from(peak)),
            db(rms),
            started,
            quiet >= 10,
            if gaps.is_empty() { "nothing".to_string() } else { gaps.join("; ") }
        );
    }
    Ok(())
}
