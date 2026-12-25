//! `Streamer::update` must not allocate, with the planned route and the
//! adaptive budget both on. A counting allocator checks it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use glam::DVec3;
use wts_stream::{AdaptiveBudget, FakeLoader, MemoryStatus, SectorId, SectorIndex, StreamConfig, Streamer, WorldPos};

struct Counting;
static ARMED: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards to the system allocator unchanged; only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's contract is passed on.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is passed on.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if ARMED.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's contract is passed on.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn update_does_not_allocate_with_route_and_adaptive_budget() {
    wts_trace::init("test");
    let ix = SectorIndex::from_ids((0..24).flat_map(|x| (0..24).map(move |z| SectorId::new(x, z))));
    let mut st = Streamer::new(&ix, StreamConfig::default());
    let mut l = FakeLoader::new(0.2, 0.05, 10 << 20, 80 << 20, 1024);
    // An L-shaped route; the camera follows it, leaves it for a while and comes back.
    st.set_route(&[[8000.0, 30_000.0], [60_000.0, 30_000.0], [60_000.0, 80_000.0]]);
    let mem = MemoryStatus::new();
    st.set_adaptive_budget(AdaptiveBudget { floor_bytes: 1 << 30, ..Default::default() }, mem.clone());
    let (dt, speed) = (1.0 / 60.0, 90.0);
    let mut cam = WorldPos::new(8000.0, 3.0, 30_000.0);
    // One frame first: the trace zone registers itself on its first use.
    st.update(cam, DVec3::ZERO, dt, &mut l);
    ARMED.store(true, Ordering::Relaxed);
    for frame in 0..40_000u32 {
        let detour = (9000..15_000).contains(&frame);
        let v = if cam.0.x < 60_000.0 { DVec3::new(speed, 0.0, 0.0) } else { DVec3::new(0.0, 0.0, speed) };
        cam.0 += v * dt;
        let shown = WorldPos::new(cam.0.x, 3.0, cam.0.z + if detour { 3000.0 } else { 0.0 });
        if frame % 30 == 0 {
            // Free memory swings under and over the reserve.
            let free = if (20_000..24_000).contains(&frame) { 3u64 << 30 } else { 32 << 30 };
            mem.set_ram(free, 64 << 30);
        }
        st.update(shown, v, dt, &mut l);
    }
    ARMED.store(false, Ordering::Relaxed);
    let stats = *st.stats();
    assert!(stats.route_frames > 20_000 && stats.route_leaves >= 1 && stats.route_joins >= 2, "{stats:?}");
    assert!(stats.prefetch_loads > 0 && stats.budget_changes > 0 && stats.peak_held > 0, "{stats:?}");
    assert_eq!(ALLOCS.load(Ordering::Relaxed), 0, "Streamer::update allocated");
}
