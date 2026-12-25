//! Check (c): job overhead in nanoseconds, hand-rolled (no criterion).
//!
//! `cargo run --release -p wts-jobs --example job_bench`
//!
//! Every number is per empty job, from batches of 1000 jobs timed with
//! `Instant` (one clock read pair per batch, so the clock adds well under
//! 0.1 ns per job). 3000 batches after 300 of warm-up; median and p99 over
//! the batches.
//!
//! - round trip: the main thread submits 1000 jobs and waits for all of
//!   them. Per-job cost of submit + queue + dispatch + run + counter.
//! - submit: only the 1000 submit calls of the same batches.
//! - worker-local: a job spawns 1000 children onto its own deque and waits.
//! - par_for: one `par_for` over 1000 chunks of one item.
//!
//! Exit code 1 when the round-trip median at the default worker count is
//! over 200 ns.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use wts_jobs::{Counter, Jobs, Priority};

const BATCH: usize = 1000;
const WARM: usize = 300;
const BATCHES: usize = 3000;

fn stats(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    (v[v.len() / 2], v[v.len() * 99 / 100])
}

fn main() {
    println!("| workers | case | median ns/job | p99 ns/job |");
    println!("|---|---|---|---|");
    let mut gate = f64::MAX;
    for workers in [1usize, 4, 16, 31] {
        let jobs = Jobs::new(workers);
        let done = Counter::new(0);
        let sink = Arc::new(AtomicU64::new(0));

        let (mut trip, mut submit) = (Vec::new(), Vec::new());
        for b in 0..WARM + BATCHES {
            let t = Instant::now();
            for _ in 0..BATCH {
                jobs.spawn_counted_at(Priority::FrameCritical, "empty", &done, || {});
            }
            let pushed = t.elapsed();
            jobs.wait(&done);
            let all = t.elapsed();
            if b >= WARM {
                submit.push(pushed.as_nanos() as f64 / BATCH as f64);
                trip.push(all.as_nanos() as f64 / BATCH as f64);
            }
        }
        let (m, p) = stats(trip);
        println!("| {workers} | round trip | {m:.1} | {p:.1} |");
        if workers == 4 {
            gate = m;
        }
        let (m, p) = stats(submit);
        println!("| {workers} | submit | {m:.1} | {p:.1} |");

        let local = Arc::new(Mutex::new(Vec::new()));
        for b in 0..WARM + BATCHES {
            let (j, l) = (jobs.clone(), local.clone());
            jobs.spawn(move || {
                let inner = Counter::new(0);
                let t = Instant::now();
                for _ in 0..BATCH {
                    j.spawn_counted(&inner, || {});
                }
                j.wait(&inner);
                let ns = t.elapsed().as_nanos() as f64 / BATCH as f64;
                if b >= WARM {
                    l.lock().unwrap().push(ns);
                }
            })
            .join();
        }
        let (m, p) = stats(std::mem::take(&mut *local.lock().unwrap()));
        println!("| {workers} | worker-local | {m:.1} | {p:.1} |");

        let mut par = Vec::new();
        for b in 0..WARM + BATCHES {
            let s = &sink;
            let t = Instant::now();
            jobs.par_for(0..BATCH, 1, |r| {
                s.fetch_add(r.start as u64, Ordering::Relaxed);
            });
            if b >= WARM {
                par.push(t.elapsed().as_nanos() as f64 / BATCH as f64);
            }
        }
        let (m, p) = stats(par);
        println!("| {workers} | par_for chunk | {m:.1} | {p:.1} |");
        jobs.shutdown();
    }
    if gate > 200.0 {
        println!("FAIL: round-trip median at 4 workers is {gate:.1} ns, target 200 ns");
        std::process::exit(1);
    }
    println!("PASS: round-trip median at 4 workers is {gate:.1} ns (target 200 ns)");
}
