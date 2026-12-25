//! Where the time of one async read goes, and whether reads on one file
//! handle run side by side.
//!
//! `cargo run --release -p wts-jobs --example read_probe -- [FILE] [SIZE_MB]`
//!
//! Part A: 20,000 OS-cached 4 KB reads at queue depth 1 through a thread
//! backend that stamps each stage: submit -> an I/O thread has the request ->
//! the read returned -> the follow-up job runs -> the submitting thread is
//! awake again.
//!
//! Part B: unbuffered 4 KB reads straight on `std::fs` from 1 and 8 threads,
//! with the threads sharing one handle and with one handle each.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use wts_jobs::io::{Io, IoBuf, ReadBackend, ReadQueue, read_full};
use wts_jobs::{Jobs, Priority};

static T_POP: AtomicU64 = AtomicU64::new(0);
static T_READ: AtomicU64 = AtomicU64::new(0);

fn now(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

struct Stamping(Instant);

impl ReadBackend for Stamping {
    fn name(&self) -> &'static str {
        "stamping threads"
    }

    fn serve(&self, queue: &ReadQueue) {
        while let Some(mut req) = queue.pop() {
            T_POP.store(now(self.0), Ordering::SeqCst);
            let offset = req.offset();
            let file = req.file().try_clone().expect("clone handle");
            let result = read_full(&file, offset, req.buf_mut());
            T_READ.store(now(self.0), Ordering::SeqCst);
            req.complete(result);
        }
    }
}

fn open_unbuffered(path: &Path) -> std::fs::File {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut o, 0x2000_0000);
    o.open(path).expect("open")
}

fn direct(path: &Path, threads: usize, shared: bool, slots: u64) -> f64 {
    let one = Arc::new(open_unbuffered(path));
    let run = Duration::from_secs(1);
    let t = Instant::now();
    let handles: Vec<_> = (0..threads)
        .map(|i| {
            let file = if shared { one.clone() } else { Arc::new(open_unbuffered(path)) };
            std::thread::spawn(move || {
                let mut buf = IoBuf::new(4096);
                let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ (i as u64 + 1) << 32;
                let mut ops = 0u64;
                while t.elapsed() < run {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    read_full(&file, x % slots * 4096, &mut buf.whole_mut()[..4096]).expect("read");
                    ops += 1;
                }
                ops
            })
        })
        .collect();
    let ops: u64 = handles.into_iter().map(|h| h.join().unwrap()).sum();
    ops as f64 / t.elapsed().as_secs_f64()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let path = PathBuf::from(a.first().map_or("A:/dev/wts-targets/wts-jobs/read_probe.tmp", |s| s.as_str()));
    let mb: u64 = a.get(1).map_or(1024, |s| s.parse().expect("SIZE_MB"));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).expect("create dir");
    }
    {
        let mut f = std::fs::File::create(&path).expect("create");
        let chunk = vec![0x5Au8; 1 << 20];
        for _ in 0..mb {
            f.write_all(&chunk).expect("write");
        }
        f.sync_all().expect("sync");
    }
    let slots = (mb << 20) / 4096 - 1;

    // Part A.
    let start = Instant::now();
    let jobs = Jobs::new(4);
    let io = Io::with_backend(&jobs, 8, true, Arc::new(Stamping(start)));
    let file = io.open(&path).expect("open");
    let gate = Arc::new((Mutex::new(None::<(IoBuf, u64)>), Condvar::new()));
    let mut buf = Some(IoBuf::new(4096));
    let mut sum = [0u64; 5];
    const N: u64 = 20_000;
    let mut x = 88172645463325252u64;
    for _ in 0..N {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let g = gate.clone();
        let t_submit = now(start);
        io.read_then(&file, x % slots * 4096, 4096, buf.take().unwrap(), Priority::Streaming, "probe", move |r| {
            let t_job = now(start);
            *g.0.lock().unwrap() = Some((r.buf, t_job));
            g.1.notify_one();
        });
        let t_returned = now(start);
        let mut g = gate.0.lock().unwrap();
        while g.is_none() {
            g = gate.1.wait(g).unwrap();
        }
        let (b, t_job) = g.take().unwrap();
        drop(g);
        let t_main = now(start);
        buf = Some(b);
        let (t_pop, t_read) = (T_POP.load(Ordering::SeqCst), T_READ.load(Ordering::SeqCst));
        for (s, d) in sum.iter_mut().zip([
            t_returned - t_submit,
            t_pop.saturating_sub(t_submit),
            t_read.saturating_sub(t_pop),
            t_job.saturating_sub(t_read),
            t_main - t_job,
        ]) {
            *s += d;
        }
    }
    let us = |v: u64| v as f64 / N as f64 / 1000.0;
    println!("A. OS-cached 4 KB read at depth 1, mean of {N} (us):");
    println!("   read_then call returns          {:8.1}", us(sum[0]));
    println!("   submit -> I/O thread has it     {:8.1}", us(sum[1]));
    println!("   the read itself                 {:8.1}", us(sum[2]));
    println!("   read done -> follow-up job runs {:8.1}", us(sum[3]));
    println!("   job -> submitting thread awake  {:8.1}", us(sum[4]));
    println!("   total                           {:8.1}", us(sum[1] + sum[2] + sum[3] + sum[4]));
    io.shutdown();
    jobs.shutdown();

    // Part B.
    println!("B. unbuffered 4 KB reads on std::fs (reads/s):");
    println!("   1 thread                        {:8.0}", direct(&path, 1, true, slots));
    println!("   8 threads, one shared handle    {:8.0}", direct(&path, 8, true, slots));
    println!("   8 threads, one handle each      {:8.0}", direct(&path, 8, false, slots));
    std::fs::remove_file(&path).expect("remove");
}
