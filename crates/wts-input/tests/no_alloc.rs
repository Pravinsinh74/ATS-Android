//! The per-frame input path must not allocate: polling a wheel rig into the
//! mapper, sampling the controls, and handing force feedback to the worker.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use wts_input::ffb::SpeedCentering;
use wts_input::wheel::{AxisLog, DEFAULT_WHEEL_BINDINGS, DeviceKind, DeviceState, RigConfig, SimWheel, WheelRig};
use wts_input::{Bindings, DEFAULT_BINDINGS, InputMapper};

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: forwards to the system allocator; the counter is a thread-local `Cell` with a const initializer, so touching it never allocates.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn a_frame_of_wheel_input_does_not_allocate() {
    // Slot 0 a wheel that comes and goes, so the unplug path is covered too.
    let mut pedals = DeviceState { kind: DeviceKind::Raw, ..Default::default() };
    pedals.axes[0] = 0.4;
    let mut log = AxisLog::sweep(250, 2.0);
    log.frames.extend(std::iter::repeat_n(pedals, 100));
    let (sim, _probe) = SimWheel::new(log, true);
    let sim = sim.unplugged_during(200..260);
    let mut rig = WheelRig::stepped(Box::new(sim), RigConfig::default());
    rig.set_active(true);
    let text = format!("{DEFAULT_BINDINGS}{DEFAULT_WHEEL_BINDINGS}brake = dev:joy1.a1\nwheel.rotation = 540\nwheel.nonlinearity = 0.5\n");
    let mut mapper = InputMapper::new(Bindings::parse(&text).unwrap());
    let gains = mapper.bindings().ffb;

    let before = ALLOCATIONS.with(Cell::get);
    let mut sum = 0.0f32;
    for _ in 0..1000 {
        rig.step();
        mapper.poll(&mut rig);
        let c = mapper.sample(1.0 / 250.0);
        let extras = mapper.extras();
        rig.drive(&SpeedCentering { steer: c.steer, speed: 20.0, engine_rpm: 1200.0, throttle: c.throttle }, &gains);
        sum += c.steer.abs() + c.brake + extras.clutch + rig.sent().constant.abs() + rig.connected() as f32;
    }
    let after = ALLOCATIONS.with(Cell::get);
    assert!(sum > 0.0, "the loop did real work");
    assert_eq!(after - before, 0, "allocations in 1000 frames of input");
}
