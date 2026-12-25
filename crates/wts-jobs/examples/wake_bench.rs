//! Looks for late wake-ups: a thread that is not a worker hands the pool one
//! job at a time, with pauses of 0 to 3 ms in between, and times how long each
//! takes to come back. A job that waits for the idle check instead of a
//! wake-up shows as a latency near the check period.
//!
//! `cargo run --release -p wts-jobs --example wake_bench [workers]`
//!
//! Three patterns per worker count: one job; a job that spawns a second job
//! from inside (the second is what is waited for); a `par_for` of 8 chunks.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use wts_jobs::{Jobs, Priority};

fn spin(us: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_micros(us) {
        std::hint::spin_loop();
    }
}

fn report(name: &str, mut v: Vec<f64>) {
    v.sort_by(|a, b| a.total_cmp(b));
    let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    let late = v.iter().filter(|&&x| x > 5.0).count();
    println!("  {name:<28} median {:.3} ms, p99 {:.3}, worst {:.3}; over 5 ms: {late} of {}", q(0.5), q(0.99), q(1.0), v.len());
}

fn main() {
    let only: Option<usize> = std::env::args().nth(1).and_then(|a| a.parse().ok());
    for workers in [1usize, 2, 4, 0] {
        if only.is_some_and(|o| o != workers) {
            continue;
        }
        let jobs = Jobs::new(workers);
        println!("{} workers", jobs.worker_count());
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut pause = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let us = seed % 3000;
            // Short pauses spin (the pool is still awake), long ones sleep (it has gone to sleep).
            if us < 300 { spin(us) } else { std::thread::sleep(Duration::from_micros(us)) }
        };
        let rounds = 1500;
        let mut one = Vec::new();
        let mut chained = Vec::new();
        let mut par = Vec::new();
        for _ in 0..rounds {
            pause();
            let (tx, rx) = mpsc::channel();
            let t = Instant::now();
            jobs.spawn_at(Priority::Streaming, "one", move || {
                spin(50);
                let _ = tx.send(());
            });
            rx.recv().expect("job");
            one.push(t.elapsed().as_secs_f64() * 1e3 - 0.05);

            pause();
            let (tx, rx) = mpsc::channel();
            let inner = jobs.clone();
            let t = Instant::now();
            jobs.spawn_at(Priority::Streaming, "outer", move || {
                spin(50);
                inner.spawn_at(Priority::Streaming, "inner", move || {
                    spin(50);
                    let _ = tx.send(());
                });
                // The outer job goes on for a while, as a loader job does after it hands work on.
                spin(200);
            });
            rx.recv().expect("job");
            chained.push(t.elapsed().as_secs_f64() * 1e3 - 0.1);

            pause();
            let t = Instant::now();
            jobs.par_for_at(Priority::Streaming, "par", 0..8, 1, |_| spin(50));
            par.push(t.elapsed().as_secs_f64() * 1e3);
        }
        report("one job", one);
        report("job spawned inside a job", chained);
        report("par_for, 8 chunks of 50 us", par);
        jobs.shutdown();
    }
}
