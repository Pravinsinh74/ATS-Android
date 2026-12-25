//! Commands: how anything outside a system asks it to change.
//!
//! Any thread may send. Nothing is applied when it is sent: the simulation
//! thread drains the queue at a tick boundary and applies the due commands in
//! one fixed order, `(at_tick, source, seq)`. That order does not depend on
//! which thread sent first or on the wall clock, so two machines that receive
//! the same commands apply them identically.

use std::any::TypeId;
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::mem::{MaybeUninit, size_of};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::bus::BusError;
use crate::schema::{Field, Record};

/// Payload size of a command, in 8-byte words.
pub const COMMAND_WORDS: usize = 8;

/// One queued command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// Tick at whose boundary it applies; 0 means the next boundary.
    pub at_tick: u64,
    /// Who sent it (see [`CommandHub::sender`]).
    pub source: u32,
    /// Per-source counter, from 0.
    pub seq: u64,
    /// Which command type (see [`CommandHub::register`]).
    pub id: u32,
    pub words: [u64; COMMAND_WORDS],
}

impl Command {
    /// The payload, if this command is of type `id`.
    pub fn decode<C: Record>(&self, id: CommandId<C>) -> Option<C> {
        if self.id != id.id {
            return None;
        }
        let mut value = MaybeUninit::<C>::uninit();
        // SAFETY: registration checked size_of::<C>() <= 64; a Record is valid for any bits.
        unsafe {
            std::ptr::copy_nonoverlapping(self.words.as_ptr() as *const u8, value.as_mut_ptr() as *mut u8, size_of::<C>());
            Some(value.assume_init())
        }
    }
}

/// Typed handle of a registered command type.
pub struct CommandId<C> {
    id: u32,
    _c: PhantomData<fn(C)>,
}
impl<C> Clone for CommandId<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for CommandId<C> {}
impl<C> CommandId<C> {
    pub fn raw(self) -> u32 {
        self.id
    }
}

/// Description of a command type, for listings.
#[derive(Clone, Debug)]
pub struct CommandInfo {
    pub id: u32,
    pub name: String,
    pub fields: &'static [Field],
}

struct CommandType {
    name: String,
    fields: &'static [Field],
    type_id: TypeId,
}

struct Cell {
    seq: AtomicU64,
    value: UnsafeCell<MaybeUninit<Command>>,
}

/// Bounded lock-free queue (Vyukov's array queue): many senders, one drain.
struct Queue {
    cells: Box<[Cell]>,
    mask: u64,
    tail: AtomicU64,
    head: AtomicU64,
}

// SAFETY: a cell's value is touched only by the thread that won the CAS for it.
unsafe impl Sync for Queue {}
unsafe impl Send for Queue {}

impl Queue {
    fn new(capacity: usize) -> Self {
        let cap = capacity.max(2).next_power_of_two();
        Queue {
            cells: (0..cap as u64).map(|i| Cell { seq: AtomicU64::new(i), value: UnsafeCell::new(MaybeUninit::uninit()) }).collect(),
            mask: cap as u64 - 1,
            tail: AtomicU64::new(0),
            head: AtomicU64::new(0),
        }
    }

    fn push(&self, command: Command) -> bool {
        let mut pos = self.tail.load(Ordering::Relaxed);
        loop {
            let cell = &self.cells[(pos & self.mask) as usize];
            let seq = cell.seq.load(Ordering::Acquire);
            if seq == pos {
                match self.tail.compare_exchange_weak(pos, pos + 1, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => {
                        // SAFETY: the CAS gave this thread the cell.
                        unsafe { (*cell.value.get()).write(command) };
                        cell.seq.store(pos + 1, Ordering::Release);
                        return true;
                    }
                    Err(now) => pos = now,
                }
            } else if seq < pos {
                return false;
            } else {
                pos = self.tail.load(Ordering::Relaxed);
            }
        }
    }

    fn pop(&self) -> Option<Command> {
        let mut pos = self.head.load(Ordering::Relaxed);
        loop {
            let cell = &self.cells[(pos & self.mask) as usize];
            let seq = cell.seq.load(Ordering::Acquire);
            if seq == pos + 1 {
                match self.head.compare_exchange_weak(pos, pos + 1, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => {
                        // SAFETY: the CAS gave this thread the cell, and a push filled it.
                        let command = unsafe { (*cell.value.get()).assume_init_read() };
                        cell.seq.store(pos + self.mask + 1, Ordering::Release);
                        return Some(command);
                    }
                    Err(now) => pos = now,
                }
            } else if seq < pos + 1 {
                return None;
            } else {
                pos = self.head.load(Ordering::Relaxed);
            }
        }
    }
}

/// The command side of a bus: command types, sources and the queue.
pub struct CommandHub {
    queue: Queue,
    capacity: usize,
    types: RwLock<Vec<CommandType>>,
    sources: Mutex<Vec<String>>,
}

impl CommandHub {
    pub(crate) fn new(capacity: usize) -> Self {
        CommandHub { queue: Queue::new(capacity), capacity, types: RwLock::new(Vec::new()), sources: Mutex::new(Vec::new()) }
    }

    /// Registers a command type. The system that handles it does this once at
    /// start-up. The record must fit in 64 bytes.
    pub fn register<C: Record>(&self, name: &str) -> Result<CommandId<C>, BusError> {
        if size_of::<C>() > COMMAND_WORDS * 8 {
            return Err(BusError::TooLarge(name.into()));
        }
        let mut types = self.types.write().unwrap();
        if types.iter().any(|t| t.name == name) {
            return Err(BusError::Duplicate(name.into()));
        }
        types.push(CommandType { name: name.into(), fields: C::FIELDS, type_id: TypeId::of::<C>() });
        Ok(CommandId { id: types.len() as u32 - 1, _c: PhantomData })
    }

    /// Looks a command type up by name, as a mod would.
    pub fn lookup<C: Record>(&self, name: &str) -> Result<CommandId<C>, BusError> {
        let types = self.types.read().unwrap();
        let id = types.iter().position(|t| t.name == name).ok_or_else(|| BusError::Unknown(name.into()))?;
        if types[id].type_id != TypeId::of::<C>() {
            return Err(BusError::TypeMismatch(name.into()));
        }
        Ok(CommandId { id: id as u32, _c: PhantomData })
    }

    /// Every command type, in id order.
    pub fn list(&self) -> Vec<CommandInfo> {
        let types = self.types.read().unwrap();
        types.iter().enumerate().map(|(id, t)| CommandInfo { id: id as u32, name: t.name.clone(), fields: t.fields }).collect()
    }

    /// Registers a command source (the local player, a mod, the API server)
    /// and returns its sender. Source ids are handed out in registration
    /// order and are part of the apply order, so sources must be registered
    /// in the same order on every peer.
    pub fn sender(self: &Arc<Self>, source_name: &str) -> Result<CommandSender, BusError> {
        let mut sources = self.sources.lock().unwrap();
        if sources.iter().any(|s| s == source_name) {
            return Err(BusError::Duplicate(source_name.into()));
        }
        sources.push(source_name.into());
        Ok(CommandSender { hub: self.clone(), source: sources.len() as u32 - 1, next_seq: 0 })
    }

    /// Source names, indexed by source id.
    pub fn sources(&self) -> Vec<String> {
        self.sources.lock().unwrap().clone()
    }

    /// Creates the drain. The simulation owns exactly one; it allocates its
    /// buffer here and never again.
    pub fn drain(self: &Arc<Self>) -> CommandDrain {
        CommandDrain { hub: self.clone(), pending: Vec::with_capacity(self.capacity * 2) }
    }
}

/// Sends commands from one source. Lock-free; never blocks; no allocation.
pub struct CommandSender {
    hub: Arc<CommandHub>,
    source: u32,
    next_seq: u64,
}

impl CommandSender {
    pub fn source(&self) -> u32 {
        self.source
    }

    /// Queues a command for the boundary of `at_tick` (0: the next boundary).
    pub fn send<C: Record>(&mut self, id: CommandId<C>, at_tick: u64, value: &C) -> Result<(), BusError> {
        let mut words = [0u64; COMMAND_WORDS];
        // SAFETY: registration checked the size; a Record has no padding.
        unsafe { std::ptr::copy_nonoverlapping(value as *const C as *const u8, words.as_mut_ptr() as *mut u8, size_of::<C>()) };
        let command = Command { at_tick, source: self.source, seq: self.next_seq, id: id.id, words };
        if !self.hub.queue.push(command) {
            return Err(BusError::QueueFull);
        }
        self.next_seq += 1;
        Ok(())
    }
}

/// Applies commands on the simulation thread.
pub struct CommandDrain {
    hub: Arc<CommandHub>,
    pending: Vec<Command>,
}

impl CommandDrain {
    /// Call at the boundary before tick `tick` runs. Hands every command with
    /// `at_tick <= tick` to `apply`, sorted by `(at_tick, source, seq)`;
    /// later ones stay queued. Returns how many were applied. Does not
    /// allocate or block. The calling thread must have called
    /// `wts_trace::init` (the zone needs it).
    pub fn apply(&mut self, tick: u64, mut apply: impl FnMut(&Command)) -> usize {
        wts_trace::zone!("bus.commands.apply");
        while self.pending.len() < self.pending.capacity() {
            match self.hub.queue.pop() {
                Some(command) => self.pending.push(command),
                None => break,
            }
        }
        self.pending.sort_unstable_by_key(|c| (c.at_tick, c.source, c.seq));
        let due = self.pending.partition_point(|c| c.at_tick <= tick);
        for command in &self.pending[..due] {
            apply(command);
        }
        self.pending.drain(..due);
        due
    }

    /// Commands waiting for a later tick.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
}

#[cfg(test)]
mod tests {
    use crate::bus::Bus;

    crate::bus_record! {
        struct SetFov { fov_y: f32 => "rad", _spare: u32 => "" }
    }

    #[test]
    fn commands_apply_at_their_tick_in_source_then_seq_order() {
        wts_trace::init("test");
        let bus = Bus::new();
        let hub = bus.commands();
        let set_fov = hub.register::<SetFov>("camera.set_fov").unwrap();
        assert_eq!(hub.lookup::<SetFov>("camera.set_fov").unwrap().raw(), set_fov.raw());
        let mut a = hub.sender("player").unwrap();
        let mut b = hub.sender("mod").unwrap();
        let cmd = |f: f32| SetFov { fov_y: f, _spare: 0 };
        // Sent in an order that differs from the apply order.
        b.send(set_fov, 0, &cmd(3.0)).unwrap();
        a.send(set_fov, 5, &cmd(9.0)).unwrap();
        a.send(set_fov, 0, &cmd(1.0)).unwrap();
        a.send(set_fov, 0, &cmd(2.0)).unwrap();
        let mut drain = hub.drain();
        let mut seen = Vec::new();
        assert_eq!(drain.apply(1, |c| seen.push(c.decode(set_fov).unwrap().fov_y)), 3);
        assert_eq!(seen, [1.0, 2.0, 3.0]);
        assert_eq!(drain.apply(4, |_| panic!("not due")), 0);
        assert_eq!(drain.apply(5, |c| seen.push(c.decode(set_fov).unwrap().fov_y)), 1);
        assert_eq!(seen, [1.0, 2.0, 3.0, 9.0]);
    }
}
