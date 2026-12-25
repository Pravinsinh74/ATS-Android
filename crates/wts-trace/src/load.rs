//! Load trace: where the time goes between process start and the first frame.
//!
//! Off unless the environment variable `WTS_LOAD_TRACE` names an output file;
//! every call then costs one atomic load. On, each call appends one event:
//!
//! - [`mark`]: a point on the timeline with the process totals at that moment
//!   (CPU cycles, `ReadFile` calls and bytes); a helper thread samples the same
//!   totals plus the hard page faults every 80 ms or so (`H` events, with the
//!   helper's own CPU cycles so they can be taken out of the process total);
//! - [`scope`] / [`span_since`]: an interval on one thread with that thread's
//!   CPU cycles, up to three numbers and a text;
//! - [`mapped`]: a byte range of a memory-mapped file about to be used. The
//!   pages are touched here, so the interval is the page-in time and the
//!   decode that follows does not pay it;
//! - [`io`]: a read submitted or completed, with the queue depth.
//!
//! [`dump`] writes the events as tab-separated lines (`wts-loadtrace report`
//! reads them). Times are nanoseconds since [`start_from_env`] ran; the header
//! gives the seconds between process creation and that call.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

struct Event {
    kind: char,
    name: &'static str,
    thread: u32,
    t0: u64,
    t1: u64,
    cycles: u64,
    v: [u64; 4],
    text: String,
}

struct State {
    t0: Instant,
    tsc0: u64,
    pre_main_s: f64,
    out: String,
    events: Vec<Event>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetCurrentThread() -> *mut c_void;
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn QueryThreadCycleTime(thread: *mut c_void, cycles: *mut u64) -> i32;
        fn QueryProcessCycleTime(process: *mut c_void, cycles: *mut u64) -> i32;
        fn GetProcessIoCounters(process: *mut c_void, counters: *mut [u64; 6]) -> i32;
        fn GetProcessTimes(process: *mut c_void, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn GetSystemTimePreciseAsFileTime(now: *mut u64);
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: u32, buf: *mut u8, len: u32, ret: *mut u32) -> i32;
    }

    pub fn thread_id() -> u32 {
        // SAFETY: no arguments, always valid.
        unsafe { GetCurrentThreadId() }
    }

    pub fn thread_cycles() -> u64 {
        let mut c = 0;
        // SAFETY: pseudo-handle of the calling thread and a valid out-pointer.
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
        c
    }

    pub fn process_cycles() -> u64 {
        let mut c = 0;
        // SAFETY: pseudo-handle of this process and a valid out-pointer.
        unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut c) };
        c
    }

    /// (`ReadFile` calls, bytes they returned) of this process so far.
    pub fn reads() -> (u64, u64) {
        let mut c = [0u64; 6];
        // SAFETY: IO_COUNTERS is six u64; valid out-pointer.
        unsafe { GetProcessIoCounters(GetCurrentProcess(), &mut c) };
        (c[0], c[3])
    }

    fn creation() -> u64 {
        let (mut created, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
        // SAFETY: FILETIME has the layout of a little-endian u64; valid out-pointers.
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exit, &mut kernel, &mut user) };
        created
    }

    pub fn seconds_since_process_start() -> f64 {
        let mut now = 0u64;
        // SAFETY: valid out-pointer.
        unsafe { GetSystemTimePreciseAsFileTime(&mut now) };
        now.saturating_sub(creation()) as f64 * 1e-7
    }

    /// Hard page faults of this process so far (pages that had to be read from
    /// disk), from the system process list (public `SYSTEM_PROCESS_INFORMATION`
    /// layout, x64). `u64::MAX` when the entry cannot be found or checked.
    pub fn hard_faults() -> u64 {
        let mut buf = vec![0u8; 4 << 20];
        let mut ret = 0u32;
        // SAFETY: the buffer is valid for its length; class 5 is SystemProcessInformation.
        let status = unsafe { NtQuerySystemInformation(5, buf.as_mut_ptr(), buf.len() as u32, &mut ret) };
        if status != 0 {
            return u64::MAX;
        }
        // SAFETY: no arguments.
        let pid = u64::from(unsafe { GetCurrentProcessId() });
        let rd32 = |at: usize| u32::from_le_bytes(buf[at..at + 4].try_into().unwrap());
        let rd64 = |at: usize| u64::from_le_bytes(buf[at..at + 8].try_into().unwrap());
        let mut at = 0usize;
        loop {
            if at + 0x58 > buf.len() {
                return u64::MAX;
            }
            if rd64(at + 0x50) == pid {
                // The creation time in the entry must be ours, or the layout is not what we think.
                return if rd64(at + 0x20) == creation() { u64::from(rd32(at + 0x10)) } else { u64::MAX };
            }
            let next = rd32(at) as usize;
            if next == 0 {
                return u64::MAX;
            }
            at += next;
        }
    }
}

#[cfg(not(windows))]
mod sys {
    pub fn thread_id() -> u32 {
        0
    }
    pub fn thread_cycles() -> u64 {
        0
    }
    pub fn process_cycles() -> u64 {
        0
    }
    pub fn reads() -> (u64, u64) {
        (0, 0)
    }
    pub fn seconds_since_process_start() -> f64 {
        0.0
    }
    pub fn hard_faults() -> u64 {
        u64::MAX
    }
}

fn tsc() -> u64 {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: rdtsc is available on every x86-64 CPU.
    unsafe {
        core::arch::x86_64::_rdtsc()
    }
    #[cfg(not(target_arch = "x86_64"))]
    0
}

/// Turns the trace on when `WTS_LOAD_TRACE` is set. Call first thing in `main`.
pub fn start_from_env() {
    let Ok(out) = std::env::var("WTS_LOAD_TRACE") else { return };
    let pre_main_s = sys::seconds_since_process_start();
    *STATE.lock().unwrap() = Some(State { t0: Instant::now(), tsc0: tsc(), pre_main_s, out, events: Vec::with_capacity(1 << 16) });
    ON.store(true, Ordering::Release);
    mark("main entered");
    // The hard-fault count comes from the system process list, about 30 ms a
    // query, so a helper thread samples it instead of the marks.
    let _ = std::thread::Builder::new().name("load-trace sampler".into()).spawn(|| {
        while enabled() {
            let t = now();
            let faults = sys::hard_faults();
            let (ops, bytes) = sys::reads();
            push(Event { kind: 'H', name: "sample", thread: sys::thread_id(), t0: t, t1: now(), cycles: sys::process_cycles(), v: [ops, bytes, faults, sys::thread_cycles()], text: String::new() });
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
}

#[inline]
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Nanoseconds since the trace started; 0 when it is off.
pub fn now() -> u64 {
    if !enabled() {
        return 0;
    }
    STATE.lock().unwrap().as_ref().map_or(0, |s| s.t0.elapsed().as_nanos() as u64)
}

fn push(e: Event) {
    if let Some(s) = STATE.lock().unwrap().as_mut() {
        s.events.push(e);
    }
}

/// A point on the timeline with the process totals at that moment.
pub fn mark(name: &'static str) {
    if !enabled() {
        return;
    }
    let t = now();
    let (ops, bytes) = sys::reads();
    push(Event { kind: 'M', name, thread: sys::thread_id(), t0: t, t1: t, cycles: sys::process_cycles(), v: [ops, bytes, u64::MAX, 0], text: String::new() });
}

/// An interval on the calling thread; recorded when dropped.
pub struct Scope(Option<Box<Open>>);

struct Open {
    name: &'static str,
    t0: u64,
    cycles: u64,
    v: [u64; 4],
    text: String,
}

pub fn scope(name: &'static str) -> Scope {
    if !enabled() {
        return Scope(None);
    }
    Scope(Some(Box::new(Open { name, t0: now(), cycles: sys::thread_cycles(), v: [0; 4], text: String::new() })))
}

impl Scope {
    /// Sets number `i` (0..3) of the event.
    pub fn set(&mut self, i: usize, v: u64) {
        if let Some(o) = &mut self.0 {
            o.v[i] = v;
        }
    }

    pub fn values(mut self, a: u64, b: u64, c: u64) -> Self {
        if let Some(o) = &mut self.0 {
            o.v[..3].copy_from_slice(&[a, b, c]);
        }
        self
    }

    /// The text is only built when the trace is on.
    pub fn text(mut self, f: impl FnOnce() -> String) -> Self {
        if let Some(o) = &mut self.0 {
            o.text = f();
        }
        self
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(o) = self.0.take() {
            let cycles = sys::thread_cycles().saturating_sub(o.cycles);
            push(Event { kind: 'S', name: o.name, thread: sys::thread_id(), t0: o.t0, t1: now(), cycles, v: o.v, text: o.text });
        }
    }
}

/// An interval that began at `t0` (from [`now`]), possibly on another thread.
pub fn span_since(name: &'static str, t0: u64, v: [u64; 3], text: impl FnOnce() -> String) {
    if !enabled() {
        return;
    }
    push(Event { kind: 'S', name, thread: sys::thread_id(), t0, t1: now(), cycles: 0, v: [v[0], v[1], v[2], 0], text: text() });
}

/// A byte range of mapped file `id` about to be used: touches every page and
/// records how long that took. `raw` is the size after decoding, `tag` free.
pub fn mapped(name: &'static str, id: u64, offset: u64, bytes: &[u8], raw: u64, tag: u64) {
    if !enabled() {
        return;
    }
    let (t0, c0) = (now(), sys::thread_cycles());
    let mut sum = 0u8;
    let mut at = 0;
    while at < bytes.len() {
        sum = sum.wrapping_add(bytes[at]);
        at += 4096 - ((bytes.as_ptr() as usize + at) & 4095);
    }
    if let Some(last) = bytes.last() {
        sum = sum.wrapping_add(*last);
    }
    std::hint::black_box(sum);
    let cycles = sys::thread_cycles().saturating_sub(c0);
    push(Event { kind: 'T', name, thread: sys::thread_id(), t0, t1: now(), cycles, v: [id, offset, bytes.len() as u64, raw], text: format!("{tag:016x}") });
}

/// A use of asset `key` on the calling thread (first use or not).
pub fn note(name: &'static str, key: u64) {
    if !enabled() {
        return;
    }
    let t = now();
    push(Event { kind: 'U', name, thread: sys::thread_id(), t0: t, t1: t, cycles: 0, v: [key, 0, 0, 0], text: String::new() });
}

/// A read submitted (`name` "submit") or completed ("complete") with the
/// number of reads in flight after it.
pub fn io(name: &'static str, depth: usize, len: usize) {
    if !enabled() {
        return;
    }
    let t = now();
    push(Event { kind: 'Q', name, thread: sys::thread_id(), t0: t, t1: t, cycles: 0, v: [depth as u64, len as u64, 0, 0], text: String::new() });
}

/// Writes the events to the file `WTS_LOAD_TRACE` named and turns the trace off.
pub fn dump() {
    if !ON.swap(false, Ordering::AcqRel) {
        return;
    }
    let Some(s) = STATE.lock().unwrap().take() else { return };
    let secs = s.t0.elapsed().as_secs_f64();
    let hz = if secs > 0.0 { (tsc().wrapping_sub(s.tsc0)) as f64 / secs } else { 0.0 };
    let mut out = format!("#pre_main_s\t{:.6}\n#tsc_hz\t{hz:.0}\n#events\t{}\n", s.pre_main_s, s.events.len());
    for e in &s.events {
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", e.kind, e.name, e.thread, e.t0, e.t1, e.cycles, e.v[0], e.v[1], e.v[2], e.v[3], e.text.replace(['\t', '\n'], " "));
    }
    if let Err(e) = std::fs::write(&s.out, out) {
        eprintln!("load trace {}: {e}", s.out);
    }
}

/// Opens a load-trace interval until the end of the enclosing block.
#[macro_export]
macro_rules! load_zone {
    ($name:literal) => {
        let _wts_load = $crate::load::scope($name);
    };
}
