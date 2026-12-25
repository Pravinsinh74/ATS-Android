//! Check (b): scaling of a CPU-bound loop at 1, 4, 8, 16 and 32 workers.
//!
//! `cargo run --release -p wts-jobs --example scaling [-- --pin]`
//!
//! The workload is integer mixing with no shared memory, so the table shows
//! the scheduler and the machine (SMT, turbo), not memory bandwidth. Each row
//! is the best of 7 runs. Exit code 1 when efficiency at 16 workers is under
//! 0.7.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use wts_jobs::{Jobs, JobsConfig};

const ITEMS: usize = 40_000;
const CHUNK: usize = 16;

fn work(seed: u64) -> u64 {
    let mut x = seed | 1;
    for _ in 0..20_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    x
}

fn main() {
    let pin = std::env::args().any(|a| a == "--pin");
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("CPU-bound par_for, {ITEMS} items in chunks of {CHUNK}, {cores} logical cores, pin_workers={pin}");
    println!("| workers | best ms | speedup | efficiency |");
    println!("|---|---|---|---|");
    let mut base = 0.0;
    let mut expect = None;
    let mut eff16 = 0.0;
    for workers in [1usize, 4, 8, 16, 32] {
        let jobs = Jobs::with_config(JobsConfig { workers, pin_workers: pin });
        let mut best = f64::MAX;
        for _ in 0..7 {
            let sum = AtomicU64::new(0);
            let t = Instant::now();
            // The main thread only waits, so `workers` threads do the work.
            jobs.par_for(0..ITEMS, CHUNK, |r| {
                let mut s = 0u64;
                for i in r {
                    s = s.wrapping_add(work(i as u64));
                }
                sum.fetch_add(s, Ordering::Relaxed);
            });
            best = best.min(t.elapsed().as_secs_f64() * 1e3);
            let s = sum.load(Ordering::Relaxed);
            assert_eq!(*expect.get_or_insert(s), s, "wrong result");
        }
        jobs.shutdown();
        if workers == 1 {
            base = best;
        }
        let speedup = base / best;
        let eff = speedup / workers as f64;
        if workers == 16 {
            eff16 = eff;
        }
        println!("| {workers} | {best:.1} | {speedup:.2} | {eff:.2} |");
    }
    if eff16 < 0.7 {
        println!("FAIL: efficiency at 16 workers is {eff16:.2}, target 0.70");
        std::process::exit(1);
    }
    println!("PASS: efficiency at 16 workers is {eff16:.2} (target 0.70)");
}
