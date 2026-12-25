//! The synthesized truck: an update touches the heap zero times, and a
//! rendered run has its engine note where the engine speed puts it.
//!
//! One test on one thread, with an allocator that counts that thread's calls
//! (the same way `no_alloc.rs` does for the mixer).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{Arc, OnceLock};

use wts_audio::measure::{self, RpmPoint};
use wts_audio::mixer::{self, Config};
use wts_audio::truck_sound::{Surface, TruckSound, TruckSoundState, TurnSignal};
use wts_audio::truck_synth::{RATE, RealSamples, SynthBank, SynthTruck};

thread_local! {
    static HEAP_CALLS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn count() {
    let _ = HEAP_CALLS.try_with(|c| c.set(c.get() + 1));
}

// SAFETY: every call goes straight to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn heap_calls() -> u64 {
    HEAP_CALLS.with(Cell::get)
}

#[test]
fn updates_do_not_allocate_and_the_note_follows_the_engine() {
    // Setup: this may allocate.
    let bank = Arc::new(SynthBank::new(6));
    let mut truck = SynthTruck::new(bank, Arc::new(OnceLock::<RealSamples>::new()));
    let (mut audio, mut mix) = mixer::new(Config { rate: RATE, ..Config::default() });
    let (hz, seconds) = (240usize, 20usize);
    let per = RATE as usize / hz;
    let mut pcm = vec![0.0f32; hz * seconds * per * 2];
    let mut rpm_log: Vec<RpmPoint> = Vec::with_capacity(hz * seconds);
    assert!(heap_calls() > 0);

    let mut in_updates = 0u64;
    for i in 0..hz * seconds {
        let t = i as f32 / hz as f32;
        // Idle, a pull to 1,800 rev/min under load, a hold, a lift; every event along the way.
        let rpm = match t {
            t if t < 4.0 => 650.0,
            t if t < 9.0 => 650.0 + (t - 4.0) * 230.0,
            t if t < 15.0 => 1800.0,
            _ => 1100.0,
        };
        let state = TruckSoundState {
            rpm,
            throttle: if (4.0..15.0).contains(&t) { 1.0 } else { 0.0 },
            engine_load: if (4.0..15.0).contains(&t) { 0.9 } else { 0.03 },
            engine_brake: if t > 17.0 { 1.0 } else { 0.0 },
            speed: t * 1.5,
            gear: (t / 3.0) as i32,
            brake: if (1.0..2.0).contains(&t) || (16.0..16.5).contains(&t) { 0.8 } else { 0.0 },
            parking_brake: t < 3.0,
            air_release: i == 700,
            turn_signal: if (5.0..8.0).contains(&t) { TurnSignal::Left } else { TurnSignal::Off },
            horn: (10.0..10.5).contains(&t),
            surface: if t > 18.0 { Surface::Gravel } else { Surface::Asphalt },
            in_cab: (6.0..12.0).contains(&t),
            ..TruckSoundState::default()
        };
        rpm_log.push(RpmPoint { frame: (i * per) as u64, rpm });
        let before = heap_calls();
        truck.update(&mut audio, &state, 1.0 / hz as f32);
        audio.collect();
        in_updates += heap_calls() - before;
        mix.render(&mut pcm[i * per * 2..(i + 1) * per * 2]);
    }
    assert_eq!(in_updates, 0, "heap calls inside {} updates", hz * seconds);
    assert!(truck.shots.synth >= 8, "gear changes, both brakes and the air release played: {:?}", truck.shots);

    let report = measure::analyze(&pcm, RATE, &rpm_log, SynthBank::firings_per_turn(6), mix.latency_frames(), 5);
    println!("{report}");
    assert!(report.pass(), "{report}");
    assert_eq!(report.pitch.len(), 5);
    assert!(report.rms > 0.02 && report.peak < 0.99, "level: peak {} rms {}", report.peak, report.rms);
}
