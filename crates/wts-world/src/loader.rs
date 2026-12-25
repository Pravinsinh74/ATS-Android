//! The streamer's loader: sector packages built or read as background jobs.
//!
//! [`WorldLoader`] implements `wts_stream::SectorLoader`. `begin_load` only
//! notes the request and returns; a dispatch thread queues the job. The job
//! starts in the loader's priority class ([`Priority::Background`] unless
//! told otherwise) and a cold build does its work in the streaming class
//! (see `SectorBuilder::build_cold`), so frame-critical jobs are always
//! taken first and never wait behind a sector (see the `wts-jobs` priority
//! policy; a running job is not preempted). When the sector has a cache file the job only starts an
//! asynchronous read (`wts_jobs::io::Io`) and the package is decoded in a
//! follow-up job, so no worker waits on the disk.
//!
//! `poll` takes finished packages with a `try_lock` and a buffer swap. The
//! frame thread never builds, reads, or frees a package, never waits on a
//! lock a job holds and never allocates per sector (see [`WorldLoader`]).

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use wts_jobs::io::{Io, IoBuf};
use wts_jobs::{Jobs, Priority};
use wts_stream::{LoaderEvent, SectorId, SectorLoader};

use crate::sector::{SectorBuilder, SectorPackage};

/// The size reported for a sector that has no cache file yet, bytes. An
/// upper bound: the largest package on the gate route is 95 MiB
/// (measured 2026-12-05, see `docs/process.md`).
pub const DEFAULT_SIZE_HINT: u64 = 128 << 20;

/// Requests and finished loads the loader can hold between two polls without
/// growing a buffer on the calling thread.
const QUEUE: usize = 1024;

/// One finished load, for reports.
#[derive(Debug, Clone, Copy)]
pub struct LoadRecord {
    pub id: SectorId,
    pub cached: bool,
    /// Job start to package ready, milliseconds (not counting queue time).
    pub ms: f32,
    pub bytes: u64,
    pub items: u32,
}

/// What the calling thread hands to the dispatch thread.
enum Cmd {
    Load(SectorId),
    /// A package to free.
    Drop(Arc<SectorPackage>),
}

struct Shared {
    builder: SectorBuilder,
    io: Option<Io>,
    done: Mutex<Vec<(SectorId, Option<Arc<SectorPackage>>)>>,
    /// Requests on their way to the dispatch thread.
    inbox: Mutex<Vec<Cmd>>,
    stop: AtomicBool,
    /// Called on the load job with each package, before `poll` can see it.
    on_ready: std::sync::OnceLock<Box<dyn Fn(&Arc<SectorPackage>) + Send + Sync>>,
}

impl Shared {
    fn finish(&self, id: SectorId, pkg: anyhow::Result<SectorPackage>) {
        let pkg = match pkg {
            Ok(p) => {
                let p = Arc::new(p);
                if let Some(hook) = self.on_ready.get() {
                    hook(&p);
                }
                Some(p)
            }
            Err(e) => {
                eprintln!("sector {id:?}: {e:#}");
                None
            }
        };
        self.done.lock().unwrap_or_else(|e| e.into_inner()).push((id, pkg));
    }

    fn load(self: &Arc<Self>, id: SectorId, class: Priority) {
        let _load = wts_trace::load::scope("sector load job").text(|| format!("{},{}", id.x, id.z));
        let started = Instant::now();
        let Some(io) = &self.io else {
            return self.finish(id, self.builder.build(id));
        };
        let key = self.builder.key(id);
        let file = io.open(&self.builder.cache_path(id)).ok();
        let len = file.as_ref().and_then(|f| f.file().metadata().ok()).map_or(0, |m| m.len() as usize);
        let Some(file) = file.filter(|_| len > 0) else {
            return self.finish(id, self.builder.build_and_store(id, key, started));
        };
        let me = self.clone();
        let submitted = wts_trace::load::now();
        io.read_then(&file, 0, len, IoBuf::new(len), class, "sector cached", move |done| {
            wts_trace::load::span_since("sector read", submitted, [len as u64, 0, 0], || format!("{},{}", id.x, id.z));
            let run = || {
                let read = matches!(done.result, Ok(n) if n == len);
                let cached = if read { me.builder.decode(&done.buf.as_slice()[..len], key, started) } else { None };
                match cached {
                    Some(p) => Ok(p),
                    None => me.builder.build_and_store(id, key, started),
                }
            };
            let pkg = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| Err(anyhow::anyhow!("the build panicked")));
            me.finish(id, pkg);
        });
    }
}

/// Loads sectors for `wts_stream::Streamer` with a [`SectorBuilder`].
///
/// What the calling (frame) thread does in `begin_load`, `begin_unload` and
/// `poll` is bounded and small:
/// - it never waits on a lock: both queues it shares with other threads are
///   taken with `try_lock`, and what could not be handed over waits for the
///   next poll;
/// - it never allocates per sector: requests go into buffers sized once, and
///   a small dispatch thread turns them into jobs;
/// - it never frees a package: an unloaded package is moved to the dispatch
///   thread and dropped there.
pub struct WorldLoader {
    shared: Arc<Shared>,
    hint: u64,
    /// Cache file sizes found when the loader was made.
    sizes: HashMap<SectorId, u64>,
    ready: HashMap<SectorId, Arc<SectorPackage>>,
    fresh: Vec<SectorId>,
    unloaded: Vec<SectorId>,
    log: Vec<LoadRecord>,
    /// Requests not yet handed to the dispatch thread.
    outbox: Vec<Cmd>,
    /// Finished loads taken out of the shared queue, emptied every poll.
    taken: Vec<(SectorId, Option<Arc<SectorPackage>>)>,
    /// Sectors asked for with [`WorldLoader::prefetch`] that the streamer has not asked for yet:
    /// None while the load runs, the package once it is here.
    prefetched: HashMap<SectorId, Option<Arc<SectorPackage>>>,
    /// Prefetched packages the streamer has now asked for, reported at the next poll.
    early: Vec<(SectorId, Arc<SectorPackage>)>,
    /// After [`WorldLoader::drop_prefetched`]: a prefetched package nobody asked for is freed when it arrives.
    prefetch_closed: bool,
    class: Arc<Mutex<Priority>>,
    dispatch: Option<JoinHandle<()>>,
}

/// The dispatch thread: starts the load jobs and frees unloaded packages.
fn dispatch(shared: Arc<Shared>, jobs: Jobs, class: Arc<Mutex<Priority>>) {
    let mut mine: Vec<Cmd> = Vec::with_capacity(QUEUE);
    while !shared.stop.load(Ordering::Acquire) {
        std::mem::swap(&mut mine, &mut *shared.inbox.lock().unwrap_or_else(|e| e.into_inner()));
        if mine.is_empty() {
            std::thread::park();
            continue;
        }
        let class = *class.lock().unwrap_or_else(|e| e.into_inner());
        for c in mine.drain(..) {
            match c {
                Cmd::Load(id) => {
                    let shared = shared.clone();
                    jobs.spawn_at(class, "sector load", move || {
                        if catch_unwind(AssertUnwindSafe(|| shared.load(id, class))).is_err() {
                            shared.finish(id, Err(anyhow::anyhow!("the build panicked")));
                        }
                    });
                }
                Cmd::Drop(p) => drop(p),
            }
        }
    }
}

impl WorldLoader {
    /// `io` reads cache files without blocking a worker; without it the
    /// load job reads the file itself.
    pub fn new(builder: SectorBuilder, jobs: &Jobs, io: Option<Io>) -> Self {
        let mut sizes = HashMap::new();
        if let Ok(dir) = std::fs::read_dir(builder.cache_dir()) {
            for e in dir.flatten() {
                let name = e.file_name();
                let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".wsec")).and_then(SectorId::parse) else { continue };
                if let Ok(m) = e.metadata() {
                    sizes.insert(id, m.len());
                }
            }
        }
        let shared = Arc::new(Shared { builder, io, done: Mutex::new(Vec::with_capacity(QUEUE)), inbox: Mutex::new(Vec::with_capacity(QUEUE)), stop: AtomicBool::new(false), on_ready: std::sync::OnceLock::new() });
        let class = Arc::new(Mutex::new(Priority::Background));
        let thread = {
            let (shared, jobs, class) = (shared.clone(), jobs.clone(), class.clone());
            std::thread::Builder::new().name("sector dispatch".into()).spawn(move || dispatch(shared, jobs, class)).expect("the dispatch thread starts")
        };
        WorldLoader {
            shared,
            hint: DEFAULT_SIZE_HINT,
            sizes,
            ready: HashMap::with_capacity(QUEUE),
            fresh: Vec::with_capacity(QUEUE),
            unloaded: Vec::with_capacity(QUEUE),
            log: Vec::with_capacity(8 * QUEUE),
            outbox: Vec::with_capacity(QUEUE),
            taken: Vec::with_capacity(QUEUE),
            prefetched: HashMap::with_capacity(QUEUE),
            early: Vec::with_capacity(QUEUE),
            prefetch_closed: false,
            class,
            dispatch: Some(thread),
        }
    }

    /// The class the load jobs run in (default background).
    pub fn with_priority(self, class: Priority) -> Self {
        *self.class.lock().unwrap_or_else(|e| e.into_inner()) = class;
        self
    }

    /// The size reported for sectors with no cache file (an upper bound).
    pub fn with_size_hint(mut self, bytes: u64) -> Self {
        self.hint = bytes;
        self
    }

    /// `hook` is called on the load job with every package from now on, before
    /// [`SectorLoader::poll`] reports it. Set once; a second call is ignored.
    pub fn set_on_ready(&self, hook: impl Fn(&Arc<SectorPackage>) + Send + Sync + 'static) {
        let _ = self.shared.on_ready.set(Box::new(hook));
    }

    /// Starts loading a sector before the streamer asks for it (the start of
    /// a drive: the sectors around the start load while the renderer and the
    /// window are still being made). When the streamer asks, the package is
    /// reported at the next poll, or when its load ends.
    pub fn prefetch(&mut self, id: SectorId) {
        if self.ready.contains_key(&id) || self.prefetched.contains_key(&id) || self.prefetch_closed {
            return;
        }
        self.prefetched.insert(id, None);
        self.outbox.push(Cmd::Load(id));
        self.flush();
    }

    /// Frees the prefetched packages the streamer never asked for, now and as they arrive.
    pub fn drop_prefetched(&mut self) {
        self.prefetch_closed = true;
        let held: Vec<SectorId> = self.prefetched.iter().filter(|(_, p)| p.is_some()).map(|(id, _)| *id).collect();
        for id in held {
            if let Some(Some(p)) = self.prefetched.remove(&id) {
                self.outbox.push(Cmd::Drop(p));
            }
        }
        self.flush();
    }

    /// A loaded sector's package.
    pub fn package(&self, id: SectorId) -> Option<&Arc<SectorPackage>> {
        self.ready.get(&id)
    }

    /// Sectors that became ready since the last call (for GPU upload).
    pub fn take_fresh(&mut self) -> std::vec::Drain<'_, SectorId> {
        self.fresh.drain(..)
    }

    /// The loads finished so far (the first 8,192; later ones are not recorded).
    pub fn log(&self) -> &[LoadRecord] {
        &self.log
    }

    /// Hands the waiting requests to the dispatch thread if its queue is free
    /// right now. Never waits and never grows a buffer.
    fn flush(&mut self) {
        if self.outbox.is_empty() {
            return;
        }
        if let Ok(mut inbox) = self.shared.inbox.try_lock() {
            let n = self.outbox.len().min(inbox.capacity() - inbox.len());
            inbox.extend(self.outbox.drain(..n));
            drop(inbox);
            if let Some(t) = &self.dispatch {
                t.thread().unpark();
            }
        }
    }
}

impl Drop for WorldLoader {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.dispatch.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

impl SectorLoader for WorldLoader {
    fn size_hint(&self, id: SectorId) -> u64 {
        // A package in memory is the size of its cache file give or take
        // the string bookkeeping; an eighth and a megabyte cover that.
        self.sizes.get(&id).map_or(self.hint, |s| s + s / 8 + (1 << 20))
    }

    fn begin_load(&mut self, id: SectorId) {
        match self.prefetched.remove(&id) {
            // Here already: reported at the next poll.
            Some(Some(p)) => return self.early.push((id, p)),
            // Its load is running: reported when it ends, as any other.
            Some(None) => return,
            None => {}
        }
        self.outbox.push(Cmd::Load(id));
        self.flush();
    }

    fn begin_unload(&mut self, id: SectorId) {
        if let Some(p) = self.ready.remove(&id) {
            self.outbox.push(Cmd::Drop(p));
            self.flush();
        }
        self.unloaded.push(id);
    }

    fn poll(&mut self, _now: f64, sink: &mut dyn FnMut(LoaderEvent)) {
        self.flush();
        for id in self.unloaded.drain(..) {
            sink(LoaderEvent::Unloaded { id });
        }
        // A job that holds the queue is pushing its result; take it next frame instead of waiting.
        if let Ok(mut done) = self.shared.done.try_lock() {
            std::mem::swap(&mut *done, &mut self.taken);
        }
        for (id, pkg) in self.taken.drain(..) {
            // A prefetched sector the streamer has not asked for: kept until it does. One that
            // failed is forgotten here; the streamer's own request will report the failure.
            if self.prefetched.contains_key(&id) {
                match pkg {
                    Some(p) if self.prefetch_closed => {
                        self.prefetched.remove(&id);
                        self.outbox.push(Cmd::Drop(p));
                    }
                    Some(p) => {
                        self.prefetched.insert(id, Some(p));
                    }
                    None => {
                        self.prefetched.remove(&id);
                    }
                }
                continue;
            }
            let Some(p) = pkg else {
                sink(LoaderEvent::Failed { id });
                continue;
            };
            self.early.push((id, p));
        }
        for (id, p) in self.early.drain(..) {
            let bytes = p.bytes();
            if self.log.len() < self.log.capacity() {
                self.log.push(LoadRecord { id, cached: p.info.cached, ms: p.info.ms, bytes, items: p.info.items });
            }
            self.ready.insert(id, p);
            self.fresh.push(id);
            sink(LoaderEvent::Loaded { id, bytes });
        }
    }
}
