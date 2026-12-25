//! The command queue under load: a game thread sending as fast as it can
//! while an audio thread renders. Nothing is lost, nothing is applied twice,
//! nothing blocks, and every sound comes back.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wts_audio::mixer::{self, Config, MAX_VOICES, Sound, VoiceParams};

#[test]
fn flood_of_commands() {
    const SENDS: u64 = 2_000_000;
    // A small queue, so it fills often.
    let (mut h, mut m) = mixer::new(Config { rate: 48_000, queue: 256, ceiling: 1.0 });
    let stats = h.stats().clone();
    let stop = Arc::new(AtomicBool::new(false));
    let audio = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0.0f32; 64 * 2];
            let mut calls = 0u64;
            while !stop.load(Ordering::Relaxed) {
                m.render(&mut buf);
                calls += 1;
            }
            // One more, to apply what was sent last.
            m.render(&mut buf);
            let delay = m.latency_frames();
            let mut tail = vec![0.0f32; (delay + 256) * 2];
            m.render(&mut tail);
            (calls, tail)
        })
    };

    let sound = Arc::new(Sound::new(48_000, 2, vec![1.0; 9600]));
    let voice = h.play(&sound, VoiceParams { gain: 0.0, ..VoiceParams::default() }, true).unwrap();
    let mut sent = 1u64;
    let mut full = 0u64;
    let mut longest = Duration::ZERO;
    let started = Instant::now();
    while sent < SENDS {
        // The gain carries the sequence number, so the last one applied is known.
        let gain = (sent % 1000) as f32 / 1000.0;
        let t = Instant::now();
        let r = h.set(voice, VoiceParams { gain, ..VoiceParams::default() });
        longest = longest.max(t.elapsed());
        match r {
            Ok(()) => sent += 1,
            Err(_) => {
                full += 1;
                std::hint::spin_loop();
            }
        }
        assert!(started.elapsed() < Duration::from_secs(120), "the audio thread stopped taking commands");
    }
    let last_gain = ((SENDS - 1) % 1000) as f32 / 1000.0;
    // Wait until the audio thread has taken everything.
    while stats.commands() < sent {
        assert!(started.elapsed() < Duration::from_secs(120));
        std::thread::yield_now();
    }
    stop.store(true, Ordering::Relaxed);
    let (calls, tail) = audio.join().unwrap();
    println!("{sent} commands in {:.2} s, queue full {full} times, {calls} render calls, slowest send {longest:?}", started.elapsed().as_secs_f64());
    assert_eq!(stats.commands(), sent, "every command applied exactly once");
    assert!(full > 0, "the test never filled the queue");
    // The last command sent is the one in force.
    let end = tail[tail.len() - 2];
    assert!((end - last_gain).abs() < 1e-6, "level {end}, want {last_gain}");
}

#[test]
fn voices_started_and_stopped_as_fast_as_possible() {
    let (mut h, mut m) = mixer::new(Config { rate: 48_000, queue: 512, ceiling: 1.0 });
    let stop = Arc::new(AtomicBool::new(false));
    let audio = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0.0f32; 128 * 2];
            while !stop.load(Ordering::Relaxed) {
                m.render(&mut buf);
            }
            // Until every voice has ended and been handed back.
            for _ in 0..64 {
                m.render(&mut buf);
            }
        })
    };
    let sounds: Vec<Arc<Sound>> = (0..8).map(|i| Arc::new(Sound::new(48_000, 1, vec![0.01; 200 + i * 300]))).collect();
    let (mut started, mut refused, mut ended) = (0u64, 0u64, 0u64);
    let mut held = Vec::new();
    let t = Instant::now();
    while started < 300_000 {
        assert!(t.elapsed() < Duration::from_secs(120), "voices stopped coming back");
        let s = &sounds[(started % 8) as usize];
        // One in three loops and is stopped by hand a little later; the rest end by themselves.
        let looping = started % 3 == 0;
        match h.play(s, VoiceParams::default(), looping) {
            Some(v) => {
                started += 1;
                if looping {
                    held.push(v);
                }
            }
            None => refused += 1,
        }
        if held.len() >= 16 {
            held.retain(|v| h.stop(*v, 0.0).is_err());
        }
        ended += h.collect() as u64;
    }
    while !held.is_empty() {
        held.retain(|v| h.stop(*v, 0.0).is_err());
        ended += h.collect() as u64;
    }
    // Give the audio thread time to end what is left, then stop it.
    let wait = Instant::now();
    while ended < started && wait.elapsed() < Duration::from_secs(30) {
        ended += h.collect() as u64;
        std::thread::yield_now();
    }
    stop.store(true, Ordering::Relaxed);
    audio.join().unwrap();
    ended += h.collect() as u64;
    println!("{started} voices started, {refused} refused (no slot or queue full), {ended} ended, in {:.2} s", t.elapsed().as_secs_f64());
    assert_eq!(ended, started, "every started voice ended");
    assert_eq!(h.free_voices(), MAX_VOICES, "every slot came back");
    for s in &sounds {
        assert_eq!(Arc::strong_count(s), 1, "every sound came back");
    }
}
