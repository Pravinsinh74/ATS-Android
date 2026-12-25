#[cfg(feature = "dhat-heap")]
thread_local! {
    static DHAT: std::cell::RefCell<Option<dhat::Profiler>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "dhat-heap")]
pub fn init_dhat() {
    DHAT.set(Some(dhat::Profiler::new_heap()));
}

#[cfg(not(feature = "dhat-heap"))]
pub fn init_dhat() {}

#[cfg(feature = "alloc-guard")]
mod enabled {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::collections::HashSet;
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    thread_local! {
        static DEPTH: Cell<u32> = const { Cell::new(0) };
        static REPORTING: Cell<bool> = const { Cell::new(false) };
    }

    static VIOLATIONS: AtomicU64 = AtomicU64::new(0);
    static SITES: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

    pub struct Allocator;

    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            check();
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            check();
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            check();
            unsafe { System.realloc(ptr, layout, size) }
        }
    }

    fn check() {
        if DEPTH.get() == 0 || REPORTING.replace(true) {
            return;
        }
        report();
        REPORTING.set(false);
    }

    fn report() {
        VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        let mut ips = [0usize; 96];
        let mut frames = 0;
        backtrace::trace(|frame| {
            if frames < ips.len() {
                ips[frames] = frame.ip() as usize;
                frames += 1;
            }
            true
        });
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        ips[..frames].hash(&mut hash);
        let key = hash.finish();
        let new = SITES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(key);
        if new {
            eprintln!("ALLOC GUARD violation {key:016x}");
            backtrace::trace(|frame| {
                backtrace::resolve(frame.ip(), |symbol| {
                    let name = symbol.name().map_or_else(|| "<unknown>".into(), |n| n.to_string());
                    if let (Some(file), Some(line)) = (symbol.filename(), symbol.lineno()) {
                        eprintln!("  {name} at {}:{line}", file.display());
                    } else {
                        eprintln!("  {name}");
                    }
                });
                true
            });
        }
    }

    pub struct Guard;

    impl Guard {
        pub fn new(_scope: &'static str) -> Self {
            DEPTH.set(DEPTH.get() + 1);
            Self
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            DEPTH.set(DEPTH.get() - 1);
        }
    }

    pub fn finish() -> anyhow::Result<()> {
        #[cfg(feature = "dhat-heap")]
        DHAT.take();
        let n = VIOLATIONS.load(Ordering::Relaxed);
        if n == 0 {
            println!("ALLOC GUARD PASS: no allocator calls in guarded frames or simulation ticks");
            Ok(())
        } else {
            eprintln!("ALLOC GUARD FAIL: {n} allocator calls; unique backtraces are listed above");
            anyhow::bail!("allocation guard failed")
        }
    }
}

#[cfg(feature = "alloc-guard")]
pub use enabled::{Allocator, Guard, finish};

#[cfg(not(feature = "alloc-guard"))]
pub struct Guard;

#[cfg(not(feature = "alloc-guard"))]
impl Guard {
    pub fn new(_scope: &'static str) -> Self {
        Self
    }
}

#[cfg(not(feature = "alloc-guard"))]
pub fn finish() -> anyhow::Result<()> {
    #[cfg(feature = "dhat-heap")]
    DHAT.take();
    Ok(())
}
