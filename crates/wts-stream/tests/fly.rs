//! Headless checks over the real ATS sector list.
//!
//! The sector list is read from the local ATS install at test time
//! (`WTS_ATS_DIR`, default `F:\Steam\steamapps\common\American Truck Simulator`).
//! Without an install the tests print a note and pass without checking.
//!
//! Run in release, the timings mean nothing otherwise:
//! `cargo test --release -p wts-stream --test fly -- --nocapture --test-threads=1`

use glam::DVec3;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;
use wts_stream::{FakeLoader, SECTOR_SIZE, SectorId, SectorIndex, StreamConfig, StreamStats, Streamer, WorldPos, to_render_space};

// Counts this thread's heap allocations, so other threads (Tracy) don't show up.
thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocs() -> u64 {
    ALLOCS.with(|c| c.get())
}

const MILE: f64 = 1609.344;
const MPH: f64 = MILE / 3600.0;
const DT: f64 = 1.0 / 60.0;
/// Everything this close to the camera must be Ready, metres.
const VIEW_RADIUS: f64 = 4000.0;
/// The camera sits at the start this long before the fly is checked, seconds.
const WARM_UP_S: f64 = 5.0;
const ROUTE_MILES: f64 = 500.0;
/// Fake loader: seconds per sector load and unload, and the size range.
const LOAD_DELAY_S: f64 = 1.0;
const UNLOAD_DELAY_S: f64 = 0.1;
const SIZE_MIN: u64 = 48 << 20;
const SIZE_SPREAD: u64 = 64 << 20;
const BUDGET: u64 = 3 << 30;

/// The real ATS sector index, or `None` without an install.
fn ats_index() -> Option<&'static SectorIndex> {
    static IX: OnceLock<Option<SectorIndex>> = OnceLock::new();
    IX.get_or_init(|| {
        wts_trace::init("test");
        let dir = std::env::var_os("WTS_ATS_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"F:\Steam\steamapps\common\American Truck Simulator"));
        if !dir.join("base.scs").exists() {
            eprintln!("SKIPPED: no ATS install at {} (set WTS_ATS_DIR)", dir.display());
            return None;
        }
        let vfs = wts_formats::vfs::Vfs::open(&dir).expect("open ATS archives");
        let (files, _) = vfs.list("map/usa");
        let ix = SectorIndex::from_file_names(&files);
        let (lo, hi) = ix.bounds();
        println!("ATS map/usa: {} sectors, x {}..={}, z {}..={}", ix.len(), lo.x, hi.x, lo.z, hi.z);
        Some(ix)
    })
    .as_ref()
}

/// A path of `miles` through the middles of existing sectors: row by row,
/// turning back at each row end (a 180 degree turn, the worst case for
/// look-ahead).
fn synthetic_route(ix: &SectorIndex, miles: f64) -> Vec<[f64; 3]> {
    let mut ids: Vec<SectorId> = ix.ids().to_vec();
    ids.sort_by_key(|s| (s.z, s.x));
    let mut order: Vec<SectorId> = Vec::new();
    let mut flip = false;
    for row in ids.chunk_by(|a, b| a.z == b.z) {
        if flip {
            order.extend(row.iter().rev());
        } else {
            order.extend(row);
        }
        flip = !flip;
    }
    // Start in the middle rows, where the map is widest.
    let start = order.len() / 3;
    let mut left = miles * MILE;
    let mut out: Vec<[f64; 3]> = Vec::new();
    for s in order[start..].iter().chain(order[..start].iter().rev()) {
        let p = [f64::from(s.x) * SECTOR_SIZE + 2000.0, 100.0, f64::from(s.z) * SECTOR_SIZE + 2000.0];
        if let Some(&q) = out.last() {
            let d = ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            if d >= left {
                let k = left / d;
                out.push([q[0] + (p[0] - q[0]) * k, 100.0, q[2] + (p[2] - q[2]) * k]);
                return out;
            }
            left -= d;
        }
        out.push(p);
    }
    panic!("the map is too small for a {miles} mile route");
}

fn route(ix: &SectorIndex) -> Vec<[f64; 3]> {
    // bench/route-ats-500.json is not in this tree yet; the route is synthetic.
    synthetic_route(ix, ROUTE_MILES)
}

struct Fly {
    frames: usize,
    /// Frames (after warm-up) with a sector in view that was not Ready.
    bad_frames: u64,
    first_bad: Option<(f64, SectorId)>,
    stats: StreamStats,
    allocs: u64,
    /// `update` wall time per frame, nanoseconds, sorted.
    ns: Vec<u32>,
    peak_in_flight: usize,
}

impl Fly {
    fn ok(&self) -> bool {
        self.bad_frames == 0 && self.stats.thrash == 0 && self.stats.peak_used_bytes <= BUDGET && self.stats.over_budget_frames == 0
    }
    fn mean_ns(&self) -> f64 {
        self.ns.iter().map(|&n| f64::from(n)).sum::<f64>() / self.ns.len() as f64
    }
    fn pct_ns(&self, p: f64) -> u32 {
        self.ns[((self.ns.len() - 1) as f64 * p) as usize]
    }
}

/// Flies `route` at `speed` m/s and checks every frame.
fn fly(ix: &SectorIndex, route: &[[f64; 3]], speed: f64, cfg: StreamConfig) -> Fly {
    let total: f64 = route.windows(2).map(|w| (DVec3::from(w[1]) - DVec3::from(w[0])).length()).sum();
    let mut st = Streamer::new(ix, cfg);
    let mut loader = FakeLoader::new(LOAD_DELAY_S, UNLOAD_DELAY_S, SIZE_MIN, SIZE_SPREAD, 4096);
    let mut ns: Vec<u32> = Vec::with_capacity((total / (speed * DT)) as usize + 16);
    let mut cam = WorldPos(DVec3::from(route[0]));
    for _ in 0..(WARM_UP_S / DT) as usize {
        st.update(cam, DVec3::ZERO, DT, &mut loader);
    }
    let (mut bad_frames, mut first_bad, mut allocs_in_update) = (0u64, None, 0u64);
    let (mut seg, mut along) = (0usize, 0.0f64);
    while seg + 1 < route.len() {
        let (a, b) = (DVec3::from(route[seg]), DVec3::from(route[seg + 1]));
        let len = (b - a).length();
        along += speed * DT;
        if along >= len {
            along -= len;
            seg += 1;
            continue;
        }
        let dir = (b - a) / len;
        cam = WorldPos(a + dir * along);

        let before = allocs();
        let t = Instant::now();
        st.update(cam, dir * speed, DT, &mut loader);
        let dt = t.elapsed();
        allocs_in_update += allocs() - before;
        ns.push(dt.as_nanos().min(u128::from(u32::MAX)) as u32);

        assert!(st.used_bytes() <= BUDGET, "over budget at t={:.1}s", st.now());
        let c = cam.sector();
        let n = (VIEW_RADIUS / SECTOR_SIZE).ceil() as i32;
        let mut bad = false;
        for z in c.z - n..=c.z + n {
            for x in c.x - n..=c.x + n {
                let id = SectorId::new(x, z);
                if ix.contains(id) && id.ground_distance(cam) <= VIEW_RADIUS && !st.is_ready(id) {
                    bad = true;
                    first_bad.get_or_insert((st.now(), id));
                } else if st.is_ready(id) {
                    // What the renderer would get: a small f32 offset.
                    let o = to_render_space(cam, id);
                    assert!(o.x.abs() <= 16_000.0 && o.z.abs() <= 16_000.0);
                }
            }
        }
        bad_frames += u64::from(bad);
    }
    ns.sort_unstable();
    Fly { frames: ns.len(), bad_frames, first_bad, stats: *st.stats(), allocs: allocs_in_update, ns, peak_in_flight: loader.peak_in_flight }
}

/// The configuration for a load-ahead distance `d`: sectors load `d` beyond the
/// view radius, and the look-ahead segment is `d` long at this speed.
fn config_for(d: f64, speed: f64) -> StreamConfig {
    StreamConfig {
        load_radius: VIEW_RADIUS + d,
        unload_radius: VIEW_RADIUS + d + 2000.0,
        lookahead_s: d / speed,
        max_lookahead: d,
        max_in_flight: 8,
        budget_bytes: BUDGET,
        thrash_window_s: 10.0,
        retry_s: 5.0,
    }
}

/// (a) Moving the camera and the sector 1e7 m gives the same bits.
#[test]
fn render_space_is_identical_1e7_m_away() {
    // 1e7 m = 2500 sectors exactly.
    const SHIFT_M: f64 = 1.0e7;
    const SHIFT_SECTORS: i32 = 2500;
    assert_eq!(f64::from(SHIFT_SECTORS) * SECTOR_SIZE, SHIFT_M);
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut checked = 0;
    for _ in 0..200_000 {
        let s = SectorId::new((rnd() * 200.0) as i32 - 100, (rnd() * 200.0) as i32 - 100);
        // A camera within 8 km of the sector, on a 1/1024 m grid so that both
        // the near and the far position are exact in f64.
        let q = |v: f64| (v * 1024.0).round() / 1024.0;
        let cam = WorldPos(s.origin() + DVec3::new(q(rnd() * 16_000.0 - 8000.0), q(rnd() * 2000.0 - 200.0), q(rnd() * 16_000.0 - 8000.0)));
        let near = to_render_space(cam, s);
        for (sx, sz) in [(1, 1), (-1, 1), (1, -1), (-1, -1), (1, 0), (0, -1)] {
            let far_cam = WorldPos(cam.0 + DVec3::new(SHIFT_M * f64::from(sx), 0.0, SHIFT_M * f64::from(sz)));
            let far_sector = SectorId::new(s.x + SHIFT_SECTORS * sx, s.z + SHIFT_SECTORS * sz);
            let far = to_render_space(far_cam, far_sector);
            assert_eq!(near.to_array().map(f32::to_bits), far.to_array().map(f32::to_bits), "sector {s:?} camera {cam:?} shift ({sx},{sz})");
            checked += 1;
        }
    }
    // A camera that is not on the grid loses its low bits 1e7 m out (f64 has
    // about 2e-9 m steps there); the offset then differs by at most one f32 step.
    for _ in 0..200_000 {
        let s = SectorId::new((rnd() * 200.0) as i32 - 100, (rnd() * 200.0) as i32 - 100);
        let cam = WorldPos(s.origin() + DVec3::new(rnd() * 16_000.0 - 8000.0, rnd() * 300.0, rnd() * 16_000.0 - 8000.0));
        let near = to_render_space(cam, s);
        let far = to_render_space(WorldPos(cam.0 + DVec3::new(SHIFT_M, 0.0, SHIFT_M)), SectorId::new(s.x + SHIFT_SECTORS, s.z + SHIFT_SECTORS));
        for (n, f) in near.to_array().iter().zip(far.to_array()) {
            assert!((n.to_bits() as i64 - f.to_bits() as i64).abs() <= 1, "{n} vs {f}");
        }
    }
    println!("to_render_space: {checked} shifted cases bit-identical");
}

/// (3) The index over the real sector list.
#[test]
fn ats_sector_index() {
    let Some(ix) = ats_index() else { return };
    assert!(ix.len() > 500, "only {} sectors", ix.len());
    // Barstow, the M0 spot, is in sector (-24, 5) or next to it; every listed
    // sector resolves to its own slot.
    for (i, &id) in ix.ids().iter().enumerate() {
        assert_eq!(ix.slot(id), Some(i as u32));
    }
    let (lo, hi) = ix.bounds();
    assert!(!ix.contains(SectorId::new(lo.x - 1, lo.z)) && !ix.contains(SectorId::new(hi.x + 1, hi.z + 1)));
}

/// (b) and (c): the fly at 150 and 600 mph, the smallest load-ahead distance
/// that passes, and `update` time and allocations.
#[test]
fn fly_500_miles_at_150_and_600_mph() {
    let Some(ix) = ats_index() else { return };
    let route = route(ix);
    let miles: f64 = route.windows(2).map(|w| (DVec3::from(w[1]) - DVec3::from(w[0])).length()).sum::<f64>() / MILE;
    println!("route: {} points, {miles:.1} miles (synthetic, through sector middles)", route.len());
    assert!((miles - ROUTE_MILES).abs() < 0.01);
    println!(
        "view radius {VIEW_RADIUS} m, warm-up {WARM_UP_S} s, fake loader {LOAD_DELAY_S} s per load, {} to {} MiB per sector, 8 in flight, budget {} MiB",
        SIZE_MIN >> 20,
        (SIZE_MIN + SIZE_SPREAD) >> 20,
        BUDGET >> 20
    );

    for mph in [150.0, 600.0] {
        let speed = mph * MPH;
        // The smallest load-ahead distance that passes, in 250 m steps.
        let mut needed = None;
        let mut d = 250.0;
        while d <= 5000.0 {
            let f = fly(ix, &route, speed, config_for(d, speed));
            if f.ok() {
                needed = Some(d);
                break;
            }
            let (t, id) = f.first_bad.unwrap_or((0.0, SectorId::default()));
            println!("  {mph} mph, load-ahead {d} m: fails ({} bad frames, first at {t:.1} s {id:?}, thrash {})", f.bad_frames, f.stats.thrash);
            d += 250.0;
        }
        let needed = needed.expect("no load-ahead distance up to 5 km passes");
        println!("{mph} mph: smallest load-ahead distance that passes = {needed} m");

        // The shipped defaults must pass with room to spare.
        let cfg = StreamConfig { budget_bytes: BUDGET, ..StreamConfig::default() };
        assert!(cfg.load_radius - VIEW_RADIUS >= needed, "default load radius gives less load-ahead than {needed} m");
        let f = fly(ix, &route, speed, cfg);
        let s = &f.stats;
        println!(
            "{mph} mph, default config: {} frames, bad frames {}, thrash {}, peak {} MiB of {} MiB, peak ready {}, loads {}, unloads {}, budget evictions {}, budget-wait frames {}, peak in flight {}",
            f.frames,
            f.bad_frames,
            s.thrash,
            s.peak_used_bytes >> 20,
            BUDGET >> 20,
            s.peak_ready,
            s.loaded,
            s.unloaded,
            s.budget_evictions,
            s.budget_wait_frames,
            f.peak_in_flight
        );
        println!(
            "{mph} mph, update time: mean {:.0} ns, p50 {} ns, p99 {} ns, max {} ns; allocations in update: {}",
            f.mean_ns(),
            f.pct_ns(0.5),
            f.pct_ns(0.99),
            f.pct_ns(1.0),
            f.allocs
        );
        assert_eq!(f.bad_frames, 0, "a sector in view was not Ready, first: {:?}", f.first_bad);
        assert_eq!(s.thrash, 0);
        assert!(s.peak_used_bytes <= BUDGET && s.over_budget_frames == 0);
        assert_eq!(f.allocs, 0, "update allocated");
        assert!(f.peak_in_flight <= 8);
        if !cfg!(debug_assertions) {
            assert!(f.pct_ns(0.99) < 100_000, "update p99 over 0.1 ms");
        }
    }
}
