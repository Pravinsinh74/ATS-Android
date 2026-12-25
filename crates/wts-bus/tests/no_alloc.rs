//! Publishing, sending a command and applying commands must not touch the
//! heap. A counting allocator counts every allocation made by the publishing
//! thread while a socket subscriber and an in-process reader are attached.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use wts_bus::fake::FakeWorld;
use wts_bus::{Bus, Camera, Client, Endpoint, Server, ServerConfig};

struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
thread_local! {
    static COUNT_THIS_THREAD: Cell<bool> = const { Cell::new(false) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNT_THIS_THREAD.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNT_THIS_THREAD.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

wts_bus::bus_record! {
    struct SetFov { fov_y: f32 => "rad", spare: u32 => "" }
}

#[test]
fn publish_and_commands_allocate_nothing() {
    wts_trace::init("sim");
    let bus = Bus::new();
    let mut world = FakeWorld::register(&bus).unwrap();
    let server = Server::start(&bus, ServerConfig { tcp_port: Some(0), pipe_name: None }).unwrap();

    // One socket subscriber on every channel, draining on its own thread.
    let mut client = Client::connect(&Endpoint::Tcp(server.port().unwrap())).unwrap();
    for channel in ["camera", "frame_stats", "stream_state"] {
        assert!(client.request(&format!("{{\"op\":\"subscribe\",\"channel\":\"{channel}\"}}")).unwrap().starts_with("{\"ok\":true"));
    }
    client.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let socket_reader = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut lines = 0u64;
            while !stop.load(Ordering::Relaxed) {
                lines += client.read_line().is_ok() as u64;
            }
            lines
        })
    };
    let ring_reader = {
        let (stop, reader) = (stop.clone(), bus.reader::<Camera>("camera").unwrap());
        std::thread::spawn(move || {
            let mut reads = 0u64;
            while !stop.load(Ordering::Relaxed) {
                reads += reader.latest().is_some() as u64;
            }
            reads
        })
    };

    let set_fov = bus.commands().register::<SetFov>("camera.set_fov").unwrap();
    let mut sender = bus.commands().sender("player").unwrap();
    let mut drain = bus.commands().drain();
    let mut applied = 0usize;
    let mut tick_body = |tick: u64, applied: &mut usize| {
        sender.send(set_fov, 0, &SetFov { fov_y: 1.0, spare: 0 }).unwrap();
        *applied += drain.apply(tick, |c| assert!(c.decode(set_fov).is_some()));
        world.step(tick).unwrap();
        bus.end_tick();
    };
    // Warm up: the trace recorder creates its zone entry on first use.
    for tick in 1..=100 {
        tick_body(tick, &mut applied);
    }

    const TICKS: u64 = 200_000;
    COUNT_THIS_THREAD.with(|c| c.set(true));
    for tick in 101..=100 + TICKS {
        tick_body(tick, &mut applied);
    }
    COUNT_THIS_THREAD.with(|c| c.set(false));
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);

    stop.store(true, Ordering::Relaxed);
    let (lines, reads) = (socket_reader.join().unwrap(), ring_reader.join().unwrap());
    println!("{} publishes and {applied} commands: {allocations} allocations; socket subscriber got {lines} lines, ring reader made {reads} reads", TICKS * 3);
    assert_eq!(allocations, 0);
    assert_eq!(applied as u64, TICKS + 100);
    assert!(lines > 0 && reads > 0);
}
