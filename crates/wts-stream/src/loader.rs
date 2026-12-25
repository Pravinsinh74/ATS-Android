//! The loading side of the streamer.
//!
//! The streamer decides; a [`SectorLoader`] does the work and reports back
//! through [`LoaderEvent`]s when the streamer polls it once per frame.

use crate::pos::SectorId;
use wts_jobs::{Handle, Jobs};

/// What a loader reports from [`SectorLoader::poll`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoaderEvent {
    /// The sector is ready to draw and holds `bytes` of memory.
    Loaded { id: SectorId, bytes: u64 },
    /// The load failed; the streamer retries later.
    Failed { id: SectorId },
    /// The sector's memory is free again.
    Unloaded { id: SectorId },
}

/// Loads and unloads sectors for the streamer. Nothing here may block: the
/// streamer calls these on the main thread inside a frame.
pub trait SectorLoader {
    /// An upper bound on the sector's memory once loaded. The streamer
    /// reserves this much of the budget while the load is in flight.
    fn size_hint(&self, id: SectorId) -> u64;
    /// Starts loading. Ends with one `Loaded` or `Failed` event.
    fn begin_load(&mut self, id: SectorId);
    /// Starts unloading a loaded sector. Ends with one `Unloaded` event.
    fn begin_unload(&mut self, id: SectorId);
    /// Reports everything finished since the last call. `now` is the
    /// streamer's clock in seconds (the sum of the frame times it was given).
    fn poll(&mut self, now: f64, sink: &mut dyn FnMut(LoaderEvent));
}

/// A loader that loads nothing: each load takes `load_delay` seconds of
/// streamer time and reports a size made from the sector id. For tests.
#[derive(Debug, Clone)]
pub struct FakeLoader {
    /// Seconds from `begin_load` to `Loaded`.
    pub load_delay: f64,
    /// Seconds from `begin_unload` to `Unloaded`.
    pub unload_delay: f64,
    /// Every sector is at least this big, bytes.
    pub size_min: u64,
    /// Sizes are spread over `size_min ..= size_min + size_spread` by a hash of the id.
    pub size_spread: u64,
    /// Sectors whose loads fail.
    pub failing: Vec<SectorId>,
    now: f64,
    pending: Vec<(f64, LoaderEvent)>,
    /// The most loads that were in flight at once.
    pub peak_in_flight: usize,
    in_flight: usize,
}

impl FakeLoader {
    /// `capacity` is the most loads and unloads that can be pending at once
    /// without the loader allocating.
    pub fn new(load_delay: f64, unload_delay: f64, size_min: u64, size_spread: u64, capacity: usize) -> Self {
        FakeLoader {
            load_delay,
            unload_delay,
            size_min,
            size_spread,
            failing: Vec::new(),
            now: 0.0,
            pending: Vec::with_capacity(capacity),
            peak_in_flight: 0,
            in_flight: 0,
        }
    }

    /// The size this loader gives a sector.
    pub fn size_of(&self, id: SectorId) -> u64 {
        if self.size_spread == 0 {
            return self.size_min;
        }
        let mut h = (id.x as u32 as u64) << 32 | id.z as u32 as u64;
        h = (h ^ (h >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        h = (h ^ (h >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        self.size_min + (h ^ (h >> 33)) % (self.size_spread + 1)
    }
}

impl SectorLoader for FakeLoader {
    fn size_hint(&self, id: SectorId) -> u64 {
        self.size_of(id)
    }

    fn begin_load(&mut self, id: SectorId) {
        let e = if self.failing.contains(&id) { LoaderEvent::Failed { id } } else { LoaderEvent::Loaded { id, bytes: self.size_of(id) } };
        self.pending.push((self.now + self.load_delay, e));
        self.in_flight += 1;
        self.peak_in_flight = self.peak_in_flight.max(self.in_flight);
    }

    fn begin_unload(&mut self, id: SectorId) {
        self.pending.push((self.now + self.unload_delay, LoaderEvent::Unloaded { id }));
    }

    fn poll(&mut self, now: f64, sink: &mut dyn FnMut(LoaderEvent)) {
        self.now = now;
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].0 <= now {
                let (_, e) = self.pending.swap_remove(i);
                if !matches!(e, LoaderEvent::Unloaded { .. }) {
                    self.in_flight -= 1;
                }
                sink(e);
            } else {
                i += 1;
            }
        }
    }
}

/// Runs a load function on the job system, one job per sector.
///
/// `load` returns the loaded size in bytes, or `None` when the load failed;
/// what it loaded goes wherever the closure puts it. `unload` runs on the
/// calling thread and must be quick (hand the data to a job to drop it).
/// Starting a load allocates inside `Jobs::spawn`; polling does not.
pub struct JobsLoader<L, U> {
    jobs: Jobs,
    hint: u64,
    load: std::sync::Arc<L>,
    unload: U,
    pending: Vec<(SectorId, Handle<Option<u64>>)>,
    unloaded: Vec<SectorId>,
}

impl<L, U> JobsLoader<L, U>
where
    L: Fn(SectorId) -> Option<u64> + Send + Sync + 'static,
    U: FnMut(SectorId),
{
    /// `size_hint` is the upper bound reported for every sector.
    pub fn new(jobs: &Jobs, size_hint: u64, capacity: usize, load: L, unload: U) -> Self {
        JobsLoader {
            jobs: jobs.clone(),
            hint: size_hint,
            load: std::sync::Arc::new(load),
            unload,
            pending: Vec::with_capacity(capacity),
            unloaded: Vec::with_capacity(capacity),
        }
    }
}

impl<L, U> SectorLoader for JobsLoader<L, U>
where
    L: Fn(SectorId) -> Option<u64> + Send + Sync + 'static,
    U: FnMut(SectorId),
{
    fn size_hint(&self, _: SectorId) -> u64 {
        self.hint
    }

    fn begin_load(&mut self, id: SectorId) {
        let f = self.load.clone();
        self.pending.push((id, self.jobs.spawn(move || f(id))));
    }

    fn begin_unload(&mut self, id: SectorId) {
        (self.unload)(id);
        self.unloaded.push(id);
    }

    fn poll(&mut self, _now: f64, sink: &mut dyn FnMut(LoaderEvent)) {
        for id in self.unloaded.drain(..) {
            sink(LoaderEvent::Unloaded { id });
        }
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].1.is_done() {
                let (id, h) = self.pending.swap_remove(i);
                sink(match h.join() {
                    Some(bytes) => LoaderEvent::Loaded { id, bytes },
                    None => LoaderEvent::Failed { id },
                });
            } else {
                i += 1;
            }
        }
    }
}
