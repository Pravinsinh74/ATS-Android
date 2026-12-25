//! Job storage: fixed-size nodes from a process-wide pool.
//!
//! A node holds the job's closure inline (up to [`INLINE`] bytes), its name,
//! class, dependency counter and successor list. Nodes come from slabs that
//! are allocated when the pool runs dry and never freed, so once the pool has
//! grown to the peak number of live jobs, submitting a job does not touch the
//! global allocator. Each thread keeps a small cache of free nodes; the shared
//! free list behind a mutex is only visited in batches.
//!
//! A closure larger than [`INLINE`] bytes (or aligned above 16) is boxed. That
//! path allocates; keep job captures small.

use std::cell::UnsafeCell;
use std::mem::{MaybeUninit, align_of, size_of};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use crate::Counter;

/// Bytes of closure state a node stores without boxing.
pub const INLINE: usize = 112;
const SLAB: usize = 256;
const CACHE: usize = 64;
/// Successors stored in the node itself; more go to link nodes.
const SUCC_INLINE: usize = 3;
const SUCC_LINK: usize = INLINE / size_of::<usize>();

#[repr(C, align(16))]
struct Storage(MaybeUninit<[u8; INLINE]>);

#[repr(C, align(64))]
pub(crate) struct JobNode {
    pub call: unsafe fn(*mut JobNode),
    pub name: &'static str,
    /// Unfinished dependencies plus one for the submit hold.
    pub pending: AtomicU32,
    pub class: u8,
    nsucc: u8,
    succ: [*mut JobNode; SUCC_INLINE],
    /// Chain of link nodes with more successors.
    more: *mut JobNode,
    pub counter: Option<Counter>,
    storage: Storage,
}

const _: () = assert!(size_of::<JobNode>() == 192);

#[derive(Clone, Copy)]
pub(crate) struct JobRef(pub *mut JobNode);
// SAFETY: a node is owned by exactly one queue or thread at a time.
unsafe impl Send for JobRef {}

struct Global {
    free: Vec<JobRef>,
    total: usize,
}

static GLOBAL: Mutex<Global> = Mutex::new(Global { free: Vec::new(), total: 0 });
static SLABS: AtomicUsize = AtomicUsize::new(0);

struct Cache {
    len: usize,
    nodes: [*mut JobNode; CACHE],
}

struct CacheCell(UnsafeCell<Cache>);

impl Drop for CacheCell {
    fn drop(&mut self) {
        let c = self.0.get_mut();
        if c.len > 0 {
            let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
            for p in &c.nodes[..c.len] {
                g.free.push(JobRef(*p));
            }
            c.len = 0;
        }
    }
}

thread_local! {
    static CACHE_TLS: CacheCell = const { CacheCell(UnsafeCell::new(Cache { len: 0, nodes: [std::ptr::null_mut(); CACHE] })) };
}

/// Slabs allocated so far (each holds 256 nodes). Tests use it to show the
/// pool stops growing.
pub fn pool_slabs() -> usize {
    SLABS.load(Ordering::Relaxed)
}

/// Grows the pool so that `jobs` nodes exist. Call at start-up to keep slab
/// allocation out of the first frames.
pub fn reserve_jobs(jobs: usize) {
    let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    while g.total < jobs {
        grow(&mut g);
    }
}

fn grow(g: &mut Global) {
    let layout = std::alloc::Layout::array::<JobNode>(SLAB).expect("slab layout");
    // SAFETY: the layout is not zero-sized.
    let base = unsafe { std::alloc::alloc(layout) } as *mut JobNode;
    if base.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    g.total += SLAB;
    // Room for every node, so pushes onto the free list never reallocate.
    let need = g.total.saturating_sub(g.free.len());
    g.free.reserve(need);
    for i in 0..SLAB {
        // SAFETY: inside the slab just allocated.
        g.free.push(JobRef(unsafe { base.add(i) }));
    }
    SLABS.fetch_add(1, Ordering::Relaxed);
}

fn refill(c: &mut Cache) {
    let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    if g.free.is_empty() {
        grow(&mut g);
    }
    let take = (CACHE / 2).min(g.free.len());
    for _ in 0..take {
        c.nodes[c.len] = g.free.pop().expect("free node").0;
        c.len += 1;
    }
}

fn flush(c: &mut Cache) {
    let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    while c.len > CACHE / 2 {
        c.len -= 1;
        g.free.push(JobRef(c.nodes[c.len]));
    }
}

fn alloc_raw() -> *mut JobNode {
    CACHE_TLS
        .try_with(|cell| {
            // SAFETY: thread-local, and nothing below re-enters the cache.
            let c = unsafe { &mut *cell.0.get() };
            if c.len == 0 {
                refill(c);
            }
            c.len -= 1;
            c.nodes[c.len]
        })
        .unwrap_or_else(|_| {
            // Thread is exiting: go straight to the shared list.
            let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
            if g.free.is_empty() {
                grow(&mut g);
            }
            g.free.pop().expect("free node").0
        })
}

/// Returns a node whose payload and counter are already taken.
pub(crate) fn free(node: *mut JobNode) {
    let cached = CACHE_TLS.try_with(|cell| {
        // SAFETY: as in `alloc_raw`.
        let c = unsafe { &mut *cell.0.get() };
        if c.len == CACHE {
            flush(c);
        }
        c.nodes[c.len] = node;
        c.len += 1;
    });
    if cached.is_err() {
        GLOBAL.lock().unwrap_or_else(|e| e.into_inner()).free.push(JobRef(node));
    }
}

const fn fits<T>() -> bool {
    size_of::<T>() <= INLINE && align_of::<T>() <= 16
}

/// Makes a node holding `value`; `call` must consume it with [`take_payload`].
pub(crate) fn new_node<T: Send>(class: u8, name: &'static str, value: T, call: unsafe fn(*mut JobNode)) -> *mut JobNode {
    let node = alloc_raw();
    // SAFETY: the node is free, so nothing else reads it; every field is
    // written before the node is shared.
    unsafe {
        let n = node;
        (&raw mut (*n).call).write(call);
        (&raw mut (*n).name).write(name);
        (&raw mut (*n).pending).write(AtomicU32::new(1));
        (&raw mut (*n).class).write(class);
        (&raw mut (*n).nsucc).write(0);
        (&raw mut (*n).more).write(std::ptr::null_mut());
        (&raw mut (*n).counter).write(None);
        let s = (&raw mut (*n).storage) as *mut u8;
        if fits::<T>() {
            (s as *mut T).write(value);
        } else {
            (s as *mut *mut T).write(Box::into_raw(Box::new(value)));
        }
    }
    node
}

/// Pointer to the payload while it is still in the node.
pub(crate) unsafe fn payload<T>(node: *mut JobNode) -> *mut T {
    unsafe {
        let s = (&raw mut (*node).storage) as *mut u8;
        if fits::<T>() { s as *mut T } else { *(s as *mut *mut T) }
    }
}

/// Moves the payload out of the node. Call once.
pub(crate) unsafe fn take_payload<T>(node: *mut JobNode) -> T {
    unsafe {
        let s = (&raw mut (*node).storage) as *mut u8;
        if fits::<T>() { (s as *mut T).read() } else { *Box::from_raw(*(s as *mut *mut T)) }
    }
}

/// Adds `succ` to the jobs released when `node` ends. The caller owns `node`
/// and it is not submitted yet.
pub(crate) unsafe fn add_successor(node: *mut JobNode, succ: *mut JobNode) {
    unsafe {
        let n = &mut *node;
        if (n.nsucc as usize) < SUCC_INLINE {
            n.succ[n.nsucc as usize] = succ;
            n.nsucc += 1;
            return;
        }
        let mut link = n.more;
        if link.is_null() || (*link).nsucc as usize == SUCC_LINK {
            let new: *mut JobNode = new_node(0, "link", (), |_| {});
            (*new).more = link;
            n.more = new;
            link = new;
        }
        let slots = (&raw mut (*link).storage) as *mut *mut JobNode;
        slots.add((*link).nsucc as usize).write(succ);
        (*link).nsucc += 1;
    }
}

/// Calls `f` on every successor of `node` and frees its link nodes.
pub(crate) unsafe fn drain_successors(node: *mut JobNode, mut f: impl FnMut(*mut JobNode)) {
    unsafe {
        let n = &mut *node;
        for i in 0..n.nsucc as usize {
            f(n.succ[i]);
        }
        n.nsucc = 0;
        let mut link = std::mem::replace(&mut n.more, std::ptr::null_mut());
        while !link.is_null() {
            let slots = (&raw mut (*link).storage) as *mut *mut JobNode;
            for i in 0..(*link).nsucc as usize {
                f(slots.add(i).read());
            }
            let next = (*link).more;
            free(link);
            link = next;
        }
    }
}
