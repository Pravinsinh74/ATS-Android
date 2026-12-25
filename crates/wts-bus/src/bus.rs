//! Channels, the registry and the provider table.
//!
//! Each channel owns a ring of slots. A slot is a row of `AtomicU64` words:
//! a sequence word, the tick, the sim time, then the record. The writer marks
//! the slot odd, stores the words, marks it even and moves `head`. A reader
//! copies the words and accepts them only if the sequence word named the
//! publish it wanted both before and after the copy. The sequence word of
//! publish `n` is `2 * (n + 1)`, so a reader can also tell a slot that was
//! reused for a later publish. Every access is an atomic load or store, so
//! there is no data race even while a slot is being rewritten.

use std::any::TypeId;
use std::fmt;
use std::marker::PhantomData;
use std::mem::{MaybeUninit, size_of};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::Duration;

use crate::command::CommandHub;
use crate::schema::{Field, Record};

/// When a value was produced: the fixed sim tick and the sim time of that
/// tick in nanoseconds. Never wall-clock time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Stamp {
    pub tick: u64,
    pub time_ns: u64,
}

/// What a channel carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The state of something, published once per tick. A subscriber may ask
    /// for every Nth tick.
    State,
    /// Discrete events, any number per tick. Subscribers always get every
    /// event, in order; a reader that falls more than the ring size behind is
    /// told how many it lost.
    Event,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::State => "state",
            Kind::Event => "event",
        }
    }
}

/// Everything needed to register a channel.
#[derive(Clone, Debug)]
pub struct ChannelDesc {
    pub name: String,
    pub version: u32,
    pub kind: Kind,
    /// History ring size in publishes; rounded up to a power of two.
    pub history: usize,
    /// Whether a mod may take over as provider.
    pub replaceable: bool,
    /// Who publishes it ("engine", or a mod's name).
    pub provider: String,
}

impl ChannelDesc {
    /// A state channel with 256 publishes of history (4.2 s at 60 Hz).
    pub fn state(name: &str, version: u32) -> Self {
        ChannelDesc { name: name.into(), version, kind: Kind::State, history: 256, replaceable: false, provider: "engine".into() }
    }
    /// An event channel with a ring of 1024 events.
    pub fn events(name: &str, version: u32) -> Self {
        ChannelDesc { name: name.into(), version, kind: Kind::Event, history: 1024, replaceable: false, provider: "engine".into() }
    }
    pub fn history(mut self, publishes: usize) -> Self {
        self.history = publishes;
        self
    }
    pub fn replaceable(mut self) -> Self {
        self.replaceable = true;
        self
    }
    pub fn provider(mut self, name: &str) -> Self {
        self.provider = name.into();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BusError {
    /// A channel, command or source of that name already exists.
    Duplicate(String),
    Unknown(String),
    /// The channel exists with another record type.
    TypeMismatch(String),
    NotReplaceable(String),
    /// Another provider took the channel over; this publisher is retired.
    Replaced,
    /// The command queue is full.
    QueueFull,
    /// A command record is larger than the command payload.
    TooLarge(String),
}

impl fmt::Display for BusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BusError::Duplicate(n) => write!(f, "'{n}' is already registered"),
            BusError::Unknown(n) => write!(f, "unknown channel or command '{n}'"),
            BusError::TypeMismatch(n) => write!(f, "'{n}' carries a different record type"),
            BusError::NotReplaceable(n) => write!(f, "channel '{n}' is not replaceable"),
            BusError::Replaced => write!(f, "another provider took this channel over"),
            BusError::QueueFull => write!(f, "command queue is full"),
            BusError::TooLarge(n) => write!(f, "command '{n}' is larger than the command payload"),
        }
    }
}
impl std::error::Error for BusError {}

/// Why a read by sequence number returned nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadMiss {
    /// That publish has not happened yet.
    NotYet,
    /// The ring has wrapped past it.
    Overwritten,
}

/// One published value with its position in the channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample<T> {
    /// Publish index on this channel, counting from 0.
    pub seq: u64,
    pub stamp: Stamp,
    pub value: T,
}

const HEADER: usize = 3;

#[repr(align(64))]
struct Padded<T>(T);

pub(crate) struct Core {
    name: String,
    version: u32,
    kind: Kind,
    replaceable: bool,
    fields: &'static [Field],
    type_id: TypeId,
    size: usize,
    words: usize,
    stride: usize,
    mask: u64,
    generation: AtomicU64,
    provider: Mutex<String>,
    slots: Box<[AtomicU64]>,
    /// Number of publishes so far. On its own cache line: readers poll it.
    head: Padded<AtomicU64>,
}

impl Core {
    #[inline]
    fn read_words(&self, seq: u64, mut sink: impl FnMut(usize, u64)) -> Result<Stamp, ReadMiss> {
        if seq >= self.head.0.load(Ordering::Acquire) {
            return Err(ReadMiss::NotYet);
        }
        let base = (seq & self.mask) as usize * self.stride;
        let slot = &self.slots[base..base + self.stride];
        let want = 2 * (seq + 1);
        if slot[0].load(Ordering::Acquire) != want {
            return Err(ReadMiss::Overwritten);
        }
        let stamp = Stamp { tick: slot[1].load(Ordering::Acquire), time_ns: slot[2].load(Ordering::Acquire) };
        for w in 0..self.words {
            sink(w, slot[HEADER + w].load(Ordering::Acquire));
        }
        if slot[0].load(Ordering::Acquire) != want {
            return Err(ReadMiss::Overwritten);
        }
        Ok(stamp)
    }
}

/// The single writer of a channel. `publish` takes `&mut self`, so two
/// threads cannot write one channel at once.
pub struct Publisher<T: Record> {
    core: Arc<Core>,
    generation: u64,
    next: u64,
    _t: PhantomData<fn(T)>,
}

impl<T: Record> Publisher<T> {
    /// Publishes one value. Wait-free: a fixed number of atomic stores, no
    /// loop, no lock, no allocation, no system call. Returns the publish
    /// index, or [`BusError::Replaced`] once another provider owns the
    /// channel.
    #[inline]
    pub fn publish(&mut self, stamp: Stamp, value: &T) -> Result<u64, BusError> {
        let core = &*self.core;
        if core.generation.load(Ordering::Relaxed) != self.generation {
            return Err(BusError::Replaced);
        }
        let seq = self.next;
        let base = (seq & core.mask) as usize * core.stride;
        let slot = &core.slots[base..base + core.stride];
        slot[0].store(2 * seq + 1, Ordering::Relaxed);
        slot[1].store(stamp.tick, Ordering::Release);
        slot[2].store(stamp.time_ns, Ordering::Release);
        let src = value as *const T as *const u8;
        let size = size_of::<T>();
        for (w, cell) in slot[HEADER..].iter().enumerate() {
            let off = w * 8;
            let len = (size - off).min(8);
            let mut word = 0u64;
            // SAFETY: `T: Record` has no padding, and off + len <= size_of::<T>().
            unsafe { std::ptr::copy_nonoverlapping(src.add(off), &mut word as *mut u64 as *mut u8, len) };
            cell.store(word, Ordering::Release);
        }
        slot[0].store(2 * (seq + 1), Ordering::Release);
        core.head.0.store(seq + 1, Ordering::Release);
        self.next = seq + 1;
        Ok(seq)
    }

    /// False once another provider took the channel over.
    pub fn is_current(&self) -> bool {
        self.core.generation.load(Ordering::Relaxed) == self.generation
    }

    pub fn channel(&self) -> ChannelRef {
        ChannelRef { core: self.core.clone() }
    }
}

/// A typed reader. Cheap to clone; usable from any thread; never slows or
/// blocks the writer beyond sharing its cache lines.
pub struct Reader<T: Record> {
    core: Arc<Core>,
    _t: PhantomData<fn() -> T>,
}

impl<T: Record> Clone for Reader<T> {
    fn clone(&self) -> Self {
        Reader { core: self.core.clone(), _t: PhantomData }
    }
}

impl<T: Record> Reader<T> {
    /// Number of publishes so far; the next publish gets this index.
    pub fn head(&self) -> u64 {
        self.core.head.0.load(Ordering::Acquire)
    }

    /// The publish with index `seq`, if it is still in the ring.
    pub fn read(&self, seq: u64) -> Result<Sample<T>, ReadMiss> {
        let mut value = MaybeUninit::<T>::uninit();
        let dst = value.as_mut_ptr() as *mut u8;
        let size = size_of::<T>();
        let stamp = self.core.read_words(seq, |w, word| {
            let off = w * 8;
            let len = (size - off).min(8);
            // SAFETY: off + len <= size_of::<T>().
            unsafe { std::ptr::copy_nonoverlapping(&word as *const u64 as *const u8, dst.add(off), len) };
        })?;
        // SAFETY: every byte was written, and a Record is valid for any bits.
        Ok(Sample { seq, stamp, value: unsafe { value.assume_init() } })
    }

    /// A consistent copy of the newest value, or `None` before the first
    /// publish.
    pub fn latest(&self) -> Option<Sample<T>> {
        loop {
            let head = self.head();
            if head == 0 {
                return None;
            }
            if let Ok(s) = self.read(head - 1) {
                return Some(s);
            }
        }
    }
}

/// An untyped handle to a channel: its description and raw reads. This is
/// what the local API server uses.
#[derive(Clone)]
pub struct ChannelRef {
    core: Arc<Core>,
}

impl ChannelRef {
    pub fn name(&self) -> &str {
        &self.core.name
    }
    pub fn version(&self) -> u32 {
        self.core.version
    }
    pub fn kind(&self) -> Kind {
        self.core.kind
    }
    pub fn replaceable(&self) -> bool {
        self.core.replaceable
    }
    pub fn fields(&self) -> &'static [Field] {
        self.core.fields
    }
    /// Record size in bytes.
    pub fn size(&self) -> usize {
        self.core.size
    }
    /// Record size in 8-byte words; the buffer length raw reads need.
    pub fn words(&self) -> usize {
        self.core.words
    }
    /// Ring size in publishes.
    pub fn history(&self) -> u64 {
        self.core.mask + 1
    }
    pub fn head(&self) -> u64 {
        self.core.head.0.load(Ordering::Acquire)
    }
    /// Current provider name.
    pub fn provider(&self) -> String {
        self.core.provider.lock().unwrap().clone()
    }
    /// Copies publish `seq` into `out` (at least [`words`](Self::words) long)
    /// as native-endian words.
    pub fn read_raw(&self, seq: u64, out: &mut [u64]) -> Result<Stamp, ReadMiss> {
        let out = &mut out[..self.core.words];
        self.core.read_words(seq, |w, word| out[w] = word)
    }
    /// Copies the newest publish into `out`; returns its index and stamp.
    pub fn latest_raw(&self, out: &mut [u64]) -> Option<(u64, Stamp)> {
        loop {
            let head = self.head();
            if head == 0 {
                return None;
            }
            if let Ok(stamp) = self.read_raw(head - 1, out) {
                return Some((head - 1, stamp));
            }
        }
    }
}

struct Inner {
    channels: RwLock<Vec<Arc<Core>>>,
    commands: Arc<CommandHub>,
    activity: Mutex<()>,
    wake: Condvar,
    waiters: AtomicU32,
}

/// The bus: a registry of channels plus the command queue. Clone it freely;
/// all clones are the same bus.
#[derive(Clone)]
pub struct Bus {
    inner: Arc<Inner>,
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}

impl Bus {
    pub fn new() -> Self {
        Bus {
            inner: Arc::new(Inner {
                channels: RwLock::new(Vec::new()),
                commands: Arc::new(CommandHub::new(1024)),
                activity: Mutex::new(()),
                wake: Condvar::new(),
                waiters: AtomicU32::new(0),
            }),
        }
    }

    /// Registers a channel and returns its only publisher. Done once at
    /// start-up; this allocates the ring.
    pub fn register<T: Record>(&self, desc: ChannelDesc) -> Result<Publisher<T>, BusError> {
        let mut channels = self.inner.channels.write().unwrap();
        if channels.iter().any(|c| c.name == desc.name) {
            return Err(BusError::Duplicate(desc.name));
        }
        let cap = desc.history.max(2).next_power_of_two();
        let words = size_of::<T>().div_ceil(8);
        let stride = HEADER + words;
        let core = Arc::new(Core {
            name: desc.name,
            version: desc.version,
            kind: desc.kind,
            replaceable: desc.replaceable,
            fields: T::FIELDS,
            type_id: TypeId::of::<T>(),
            size: size_of::<T>(),
            words,
            stride,
            mask: cap as u64 - 1,
            generation: AtomicU64::new(0),
            provider: Mutex::new(desc.provider),
            slots: (0..cap * stride).map(|_| AtomicU64::new(0)).collect(),
            head: Padded(AtomicU64::new(0)),
        });
        channels.push(core.clone());
        Ok(Publisher { core, generation: 0, next: 0, _t: PhantomData })
    }

    fn find(&self, name: &str) -> Result<Arc<Core>, BusError> {
        let channels = self.inner.channels.read().unwrap();
        channels.iter().find(|c| c.name == name).cloned().ok_or_else(|| BusError::Unknown(name.into()))
    }

    fn find_typed<T: Record>(&self, name: &str) -> Result<Arc<Core>, BusError> {
        let core = self.find(name)?;
        if core.type_id != TypeId::of::<T>() {
            return Err(BusError::TypeMismatch(name.into()));
        }
        Ok(core)
    }

    /// Makes `provider` the publisher of a replaceable channel. The previous
    /// publisher's next `publish` returns [`BusError::Replaced`]. Call this at
    /// a tick boundary (from a command handler), so the channel has exactly
    /// one value per tick and every peer switches at the same tick.
    pub fn take_over<T: Record>(&self, name: &str, provider: &str) -> Result<Publisher<T>, BusError> {
        let core = self.find_typed::<T>(name)?;
        if !core.replaceable {
            return Err(BusError::NotReplaceable(name.into()));
        }
        let mut current = core.provider.lock().unwrap();
        *current = provider.into();
        let generation = core.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let next = core.head.0.load(Ordering::Acquire);
        drop(current);
        Ok(Publisher { core, generation, next, _t: PhantomData })
    }

    /// A typed reader for a channel.
    pub fn reader<T: Record>(&self, name: &str) -> Result<Reader<T>, BusError> {
        Ok(Reader { core: self.find_typed::<T>(name)?, _t: PhantomData })
    }

    /// An untyped handle to one channel.
    pub fn channel(&self, name: &str) -> Option<ChannelRef> {
        self.find(name).ok().map(|core| ChannelRef { core })
    }

    /// Every channel, in registration order.
    pub fn channels(&self) -> Vec<ChannelRef> {
        self.inner.channels.read().unwrap().iter().map(|core| ChannelRef { core: core.clone() }).collect()
    }

    /// The command side of the bus.
    pub fn commands(&self) -> &Arc<CommandHub> {
        &self.inner.commands
    }

    /// Optional: call once per tick after the last publish. Wakes API server
    /// threads that are waiting for new data. Costs one atomic load when
    /// nobody waits and never blocks. Without it, servers poll every
    /// millisecond or so.
    #[inline]
    pub fn end_tick(&self) {
        if self.inner.waiters.load(Ordering::Relaxed) != 0 {
            self.inner.wake.notify_all();
        }
    }

    /// Sleeps until [`end_tick`](Self::end_tick) or the timeout. For reader
    /// threads only.
    pub fn wait_activity(&self, timeout: Duration) {
        let guard = self.inner.activity.lock().unwrap();
        self.inner.waiters.fetch_add(1, Ordering::Relaxed);
        let _unused = self.inner.wake.wait_timeout(guard, timeout).unwrap();
        self.inner.waiters.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::FrameStats;

    #[test]
    fn ring_keeps_history_and_reports_overwrites() {
        let bus = Bus::new();
        let mut p = bus.register::<FrameStats>(ChannelDesc::state("f", 1).history(4)).unwrap();
        let r = bus.reader::<FrameStats>("f").unwrap();
        assert!(r.latest().is_none());
        for i in 0..10u64 {
            p.publish(Stamp { tick: i, time_ns: i * 7 }, &FrameStats { frame: i, cpu_frame_ns: 1, gpu_frame_ns: 2 }).unwrap();
        }
        assert_eq!(r.latest().unwrap().value.frame, 9);
        assert_eq!(r.read(6).unwrap().stamp, Stamp { tick: 6, time_ns: 42 });
        assert_eq!(r.read(5), Err(ReadMiss::Overwritten));
        assert_eq!(r.read(10), Err(ReadMiss::NotYet));
    }

    #[test]
    fn take_over_retires_the_old_publisher() {
        let bus = Bus::new();
        let v = FrameStats { frame: 1, cpu_frame_ns: 1, gpu_frame_ns: 1 };
        let mut fixed = bus.register::<FrameStats>(ChannelDesc::state("fixed", 1)).unwrap();
        assert_eq!(bus.take_over::<FrameStats>("fixed", "mod").err(), Some(BusError::NotReplaceable("fixed".into())));
        fixed.publish(Stamp::default(), &v).unwrap();
        let mut old = bus.register::<FrameStats>(ChannelDesc::state("open", 1).replaceable()).unwrap();
        old.publish(Stamp::default(), &v).unwrap();
        let mut new = bus.take_over::<FrameStats>("open", "my_mod").unwrap();
        assert_eq!(old.publish(Stamp::default(), &v), Err(BusError::Replaced));
        assert_eq!(new.publish(Stamp::default(), &v), Ok(1));
        assert_eq!(bus.channel("open").unwrap().provider(), "my_mod");
    }
}
