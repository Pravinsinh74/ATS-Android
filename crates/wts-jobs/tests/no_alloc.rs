//! Check (e): after warm-up, submitting jobs does not call the global
//! allocator. The counting allocator counts every thread, so the workers and
//! I/O threads are covered too.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use wts_jobs::io::{Io, IoBuf, ReadBackend, ReadRange, ThreadedReads};
use wts_jobs::{Counter, Jobs, Priority};

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const ROUND: usize = 2_000;

fn round(jobs: &Jobs, done: &Counter, hits: &Arc<AtomicUsize>) {
    // Plain jobs in all three classes.
    for i in 0..ROUND {
        let h = hits.clone();
        let class = [Priority::FrameCritical, Priority::Streaming, Priority::Background][i % 3];
        jobs.spawn_counted_at(class, "plain", done, move || {
            h.fetch_add(1, Ordering::Relaxed);
        });
    }
    // Dependency graphs: a -> 8 x b -> c (8 successors uses a link node).
    for _ in 0..ROUND / 10 {
        let h = hits.clone();
        let mut a = jobs.prepare(Priority::Streaming, "a", move || {
            h.fetch_add(1, Ordering::Relaxed);
        });
        let h = hits.clone();
        let mut c = jobs.prepare(Priority::FrameCritical, "c", move || {
            h.fetch_add(1, Ordering::Relaxed);
        });
        c.counted(done);
        for _ in 0..8 {
            let h = hits.clone();
            let mut b = jobs.prepare(Priority::Background, "b", move || {
                h.fetch_add(1, Ordering::Relaxed);
            });
            b.after(&mut a);
            c.after(&mut b);
        }
    }
    // A loop.
    jobs.par_for(0..ROUND, 16, |r| {
        hits.fetch_add(r.len(), Ordering::Relaxed);
    });
    jobs.wait(done);
}

#[test]
fn submitting_jobs_does_not_allocate_in_steady_state() {
    // As the engine does at start-up: size the pool for the peak number of
    // live jobs (a round keeps about 4,200 alive at once).
    wts_jobs::pool::reserve_jobs(8192);
    let jobs = Jobs::new(4);
    let done = Counter::new(0);
    let hits = Arc::new(AtomicUsize::new(0));
    for _ in 0..50 {
        round(&jobs, &done, &hits);
    }
    hits.store(0, Ordering::SeqCst);
    let slabs = wts_jobs::pool::pool_slabs();
    let before = ALLOCS.load(Ordering::SeqCst);
    const ROUNDS: usize = 100;
    for _ in 0..ROUNDS {
        round(&jobs, &done, &hits);
    }
    let allocs = ALLOCS.load(Ordering::SeqCst) - before;
    let per_round = ROUND + (ROUND / 10) * 10 + ROUND;
    assert_eq!(hits.load(Ordering::SeqCst), ROUNDS * per_round);
    let submitted = ROUNDS * (ROUND + (ROUND / 10) * 10 + jobs.worker_count());
    println!("job submits: {submitted} jobs, {allocs} allocations ({:.6} per job), pool slabs {slabs} -> {}", allocs as f64 / submitted as f64, wts_jobs::pool::pool_slabs());
    assert_eq!(allocs, 0, "{allocs} allocations in {submitted} job submits");

    // Reads with a follow-up job, buffers from a pool.
    let path = std::env::temp_dir().join(format!("wts-jobs-no-alloc-{}.bin", std::process::id()));
    std::fs::write(&path, vec![3u8; 1 << 20]).expect("write");
    let mut backends: Vec<Arc<dyn ReadBackend>> = vec![wts_jobs::io::default_backend(), Arc::new(ThreadedReads)];
    #[cfg(windows)]
    if let Ok(ring) = wts_jobs::io::IoRingReads::new() {
        backends.push(Arc::new(ring));
    }
    for backend in backends {
        let io = Io::with_backend(&jobs, 2, true, backend);
        for unbuffered in [false, true] {
            let file = if unbuffered { io.open_unbuffered(&path) } else { io.open(&path) }.expect("open");
            let bufs = Arc::new(Mutex::new((0..64).map(|_| IoBuf::new(4096)).collect::<Vec<_>>()));
            let take = || loop {
                if let Some(b) = bufs.lock().unwrap().pop() {
                    break b;
                }
                std::thread::yield_now();
            };
            // Single reads, then batches of 16 ranges.
            let read_round = |n: usize| {
                for i in 0..n {
                    let (pool, d) = (bufs.clone(), done.clone());
                    done.add(1);
                    io.read_then(&file, (i % 256) as u64 * 4096, 4096, take(), Priority::Streaming, "read", move |r| {
                        assert_eq!(r.result.unwrap(), 4096);
                        pool.lock().unwrap().push(r.buf);
                        d.decrement();
                    });
                }
                for i in 0..n / 16 {
                    let (pool, d) = (bufs.clone(), done.clone());
                    done.add(16);
                    let ranges = (0..16).map(|k| ReadRange { offset: ((i + k) % 256) as u64 * 4096, len: 4096, buf: take() });
                    io.read_many_then(&file, ranges, Priority::Streaming, "batch", move |_, r| {
                        assert_eq!(r.result.unwrap(), 4096);
                        pool.lock().unwrap().push(r.buf);
                        d.decrement();
                    });
                }
                jobs.wait(&done);
            };
            read_round(4_000);
            let before = ALLOCS.load(Ordering::SeqCst);
            read_round(16_000);
            let allocs = ALLOCS.load(Ordering::SeqCst) - before;
            println!("async reads, {}, unbuffered {unbuffered}: 32000 reads, {allocs} allocations", io.backend_name());
            assert_eq!(allocs, 0, "{allocs} allocations in 32000 reads");
        }
        io.shutdown();
    }
    jobs.shutdown();
    let _ = std::fs::remove_file(path);
}
