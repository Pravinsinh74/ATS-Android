//! Decodes one real sound from the player's install and plays it through the
//! mixer. Nothing from the game is written anywhere unless `--wav` is given
//! (a local check file; never put it in the repo).
//!
//! ```text
//! play_sound [--game DIR] PATH [--sample NAME] [--play] [--seconds N] [--wav OUT.wav] [--envelope MS]
//! play_sound [--game DIR] --check-all
//! ```
//! - `PATH` ending `.ogg`: an Ogg Vorbis file (the offline radio tracks).
//! - `PATH` ending `.bank`: an FMOD bank; `--sample` picks one of its samples
//!   by name (without it the samples are listed).
//! - `--check-all`: decodes every sample of every bank and every `.ogg` under
//!   `sound/` and `offline_radio/`, and counts what decoded.
//!
//! The sound is rendered through the mixer (one voice, gain 1) and measured;
//! `--play` also sends it to the sound card.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};
use wts_audio::decode;
use wts_audio::fsb5::{Fsb5, bank_fsb5};
use wts_audio::mixer::{self, Config, Sound, VoiceParams};
use wts_formats::vfs::Vfs;

fn files_under(vfs: &Vfs, dir: &str, ext: &str, out: &mut Vec<String>) {
    let (files, dirs) = vfs.list(dir);
    out.extend(files.into_iter().filter(|f| f.ends_with(ext)).map(|f| format!("{dir}/{f}")));
    for d in dirs {
        files_under(vfs, &format!("{dir}/{d}"), ext, out);
    }
}

fn check_all(vfs: &Vfs) -> Result<()> {
    let mut paths = Vec::new();
    for dir in ["sound", "offline_radio", "truck", "vehicle", "system"] {
        files_under(vfs, dir, ".bank", &mut paths);
        files_under(vfs, dir, ".ogg", &mut paths);
    }
    let started = std::time::Instant::now();
    let next = AtomicU64::new(0);
    let (ok, failed, frames, short) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let errors = std::sync::Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed) as usize;
                    let Some(path) = paths.get(i) else { break };
                    let Ok(bytes) = vfs.read(path) else {
                        failed.fetch_add(1, Ordering::Relaxed);
                        continue;
                    };
                    let one = |what: String, r: Result<Sound>, want_frames: Option<u32>| match r {
                        Ok(s) => {
                            ok.fetch_add(1, Ordering::Relaxed);
                            frames.fetch_add(u64::from(s.frames()) * 48_000 / u64::from(s.rate), Ordering::Relaxed);
                            if want_frames.is_some_and(|w| s.frames() != w) {
                                short.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(e) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            errors.lock().unwrap().push(format!("{what}: {e:#}"));
                        }
                    };
                    if path.ends_with(".ogg") {
                        one(path.clone(), decode::ogg_vorbis(&bytes), None);
                        continue;
                    }
                    for range in bank_fsb5(&bytes).unwrap_or_default() {
                        let image = &bytes[range];
                        match Fsb5::parse(image) {
                            Ok(fsb) => {
                                for (k, s) in fsb.samples.iter().enumerate() {
                                    one(format!("{path}#{}", s.name.as_deref().unwrap_or("?")), decode::fsb5_sample(image, &fsb, k), Some(s.frames));
                                }
                            }
                            Err(e) => errors.lock().unwrap().push(format!("{path}: {e:#}")),
                        }
                    }
                }
            });
        }
    });
    let errors = errors.into_inner().unwrap();
    println!(
        "{} files: {} sounds decoded ({:.2} hours), {} failed, {} shorter than their table says, in {:.1} s on {workers} threads",
        paths.len(),
        ok.load(Ordering::Relaxed),
        frames.load(Ordering::Relaxed) as f64 / 48_000.0 / 3600.0,
        failed.load(Ordering::Relaxed),
        short.load(Ordering::Relaxed),
        started.elapsed().as_secs_f64()
    );
    for e in errors.iter().take(20) {
        println!("  {e}");
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| args.iter().position(|a| a == name).map(|i| args.remove(i)).is_some();
    let (play, all) = (flag("--play"), flag("--check-all"));
    let mut take = |name: &str| {
        let i = args.iter().position(|a| a == name)?;
        let v = args.get(i + 1).cloned();
        args.drain(i..(i + 2).min(args.len()));
        v
    };
    let game = take("--game").or_else(|| std::env::var("WTS_GAME").ok()).unwrap_or_else(|| "F:/Steam/steamapps/common/American Truck Simulator".into());
    let sample = take("--sample");
    let wav = take("--wav");
    let seconds: f64 = take("--seconds").and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let envelope: Option<f64> = take("--envelope").and_then(|s| s.parse().ok());
    let vfs = Vfs::open(Path::new(&game)).with_context(|| game.clone())?;
    if all {
        return check_all(&vfs);
    }
    let path = args.first().context("play_sound PATH (a .ogg or a .bank of the game's file system)")?.trim_start_matches('/').to_string();
    let bytes = vfs.read(&path)?;
    println!("{path}: {} bytes from {}", bytes.len(), vfs.archive_of(&path).unwrap_or("?"));

    let started = std::time::Instant::now();
    let sound = if path.ends_with(".ogg") {
        decode::ogg_vorbis(&bytes)?
    } else if path.ends_with(".bank") {
        let range = bank_fsb5(&bytes)?.into_iter().next().context("this bank holds no samples (events only)")?;
        let image = &bytes[range];
        let fsb = Fsb5::parse(image)?;
        let Some(name) = sample else {
            println!("FSB5 {:?}, {} samples; pick one with --sample NAME:", fsb.codec, fsb.samples.len());
            for s in &fsb.samples {
                println!("  {:40} {:6.2} s  {} ch", s.name.as_deref().unwrap_or("?"), f64::from(s.frames) / f64::from(s.rate.max(1)), s.channels);
            }
            return Ok(());
        };
        let index = fsb.samples.iter().position(|s| s.name.as_deref() == Some(name.as_str())).with_context(|| format!("no sample named {name}"))?;
        let s = &fsb.samples[index];
        println!("sample {name}: {:?}, {} Hz, {} channels, {} frames, {} coded bytes, setup {:08x?}, loop {:?}", fsb.codec, s.rate, s.channels, s.frames, s.data.len(), s.vorbis_setup_crc, s.loop_frames);
        decode::fsb5_sample(image, &fsb, index)?
    } else {
        bail!("{path}: not a .ogg or .bank")
    };
    let decode_s = started.elapsed().as_secs_f64();
    let peak = sound.data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (sound.data.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / sound.data.len().max(1) as f64).sqrt();
    if let Some(ms) = envelope {
        // Loudness over time: one line per window, rms in dBFS, for finding where a sound's phases fall.
        let step = ((f64::from(sound.rate) * ms / 1000.0) as usize).max(1) * sound.channels as usize;
        for (k, w) in sound.data.chunks(step).enumerate() {
            let r = (w.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / w.len() as f64).sqrt();
            println!("{:7.2} s  {:6.1} dB", k as f64 * ms / 1000.0, 20.0 * r.max(1e-6).log10());
        }
    }
    println!(
        "decoded: {:.2} s, {} Hz, {} channels, peak {:.3}, rms {:.3}, in {:.0} ms ({:.0} times real time)",
        sound.seconds(),
        sound.rate,
        sound.channels,
        peak,
        rms,
        decode_s * 1000.0,
        sound.seconds() / decode_s.max(1e-9)
    );
    let sound = Arc::new(sound);
    let length = sound.seconds().min(seconds);

    // Through the mixer, offline: one voice, as decoded.
    let (mut audio, mut mix) = mixer::new(Config::default());
    audio.play(&sound, VoiceParams::default(), false).context("no voice")?;
    let mut pcm = vec![0.0f32; ((length + 0.1) * 48_000.0) as usize * 2];
    for block in pcm.chunks_mut(960) {
        mix.render(block);
    }
    let out_peak = pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let out_rms = (pcm.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>() / pcm.len().max(1) as f64).sqrt();
    println!("mixer output, first {:.2} s: peak {:.3}, rms {:.3}, lowest limiter gain {:.3}", length, out_peak, out_rms, audio.stats().limiter_gain());
    if let Some(out) = wav {
        std::fs::write(&out, decode::wav_bytes(48_000, 2, &pcm)).with_context(|| out.clone())?;
        println!("wrote {out} (a local check file: do not commit it)");
    }

    if play {
        let (mut live, output) = wts_audio::device::open(Config::default())?;
        println!("playing {:.1} s on {} ({} Hz, {} channels)", length, output.device_name, output.rate, output.channels);
        let voice = live.play(&sound, VoiceParams::default(), false).context("no voice")?;
        std::thread::sleep(std::time::Duration::from_secs_f64(length));
        live.stop(voice, 0.2).ok();
        std::thread::sleep(std::time::Duration::from_millis(400));
        live.collect();
        println!("device callbacks rendered {} frames, peak of the last one {:.3}", live.stats().frames(), live.stats().peak());
    }
    Ok(())
}
