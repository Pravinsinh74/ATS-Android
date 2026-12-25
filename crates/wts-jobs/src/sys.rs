//! The few OS calls the job system needs, declared here so the crate needs no
//! binding crate.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize;
        fn GetProcessTimes(process: *mut c_void, creation: *mut FileTime, exit: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }

    pub fn pin(core: usize) -> bool {
        if core >= usize::BITS as usize {
            return false;
        }
        // SAFETY: the pseudo-handle is always valid for the calling thread.
        unsafe { SetThreadAffinityMask(GetCurrentThread(), 1usize << core) != 0 }
    }

    pub fn cpu_seconds() -> f64 {
        let mut t = [FileTime::default(); 4];
        let [c, e, k, u] = &mut t;
        // SAFETY: four valid out-pointers.
        if unsafe { GetProcessTimes(GetCurrentProcess(), c, e, k, u) } == 0 {
            return 0.0;
        }
        let ticks = |f: FileTime| ((f.high as u64) << 32 | f.low as u64) as f64;
        (ticks(t[2]) + ticks(t[3])) * 1e-7
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn pin(_core: usize) -> bool {
        false
    }

    pub fn cpu_seconds() -> f64 {
        0.0
    }
}

/// Pins the calling thread to one logical core (first processor group only).
/// Returns false where that is not supported.
pub fn pin_current_thread(core: usize) -> bool {
    imp::pin(core)
}

/// Kernel plus user CPU time this process has used, in seconds (0 where not
/// supported). The read benchmark reports CPU use from it.
pub fn process_cpu_seconds() -> f64 {
    imp::cpu_seconds()
}
