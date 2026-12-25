//! Publish cost table.
//!
//! `cargo run --release -p wts-bus --example publish_bench`
//!
//! Times batches of 1000 publishes and reports nanoseconds per publish over
//! 3000 batches: median, p99 and the fastest batch. Each row is measured
//! with no reader, and again while one socket subscriber (TCP, every tick)
//! is attached and draining the channel as fast as it can, which is the
//! worst case for cache-line sharing with the writer.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wts_bus::fake::{self, FakeWorld};
use wts_bus::{Bus, Client, Endpoint, Server, ServerConfig};

const BATCH: u64 = 1000;
const BATCHES: usize = 3000;

fn measure(mut publish: impl FnMut(u64)) -> (f64, f64, f64) {
    let mut per = Vec::with_capacity(BATCHES);
    let mut tick = 0u64;
    for _ in 0..BATCHES {
        let start = Instant::now();
        for _ in 0..BATCH {
            tick += 1;
            publish(tick);
        }
        per.push(start.elapsed().as_nanos() as f64 / BATCH as f64);
    }
    per.sort_by(f64::total_cmp);
    (per[BATCHES / 2], per[BATCHES * 99 / 100], per[0])
}

fn main() {
    let bus = Bus::new();
    let mut world = FakeWorld::register(&bus).unwrap();
    let server = Server::start(&bus, ServerConfig { tcp_port: Some(0), pipe_name: None }).unwrap();
    let port = server.port().unwrap();
    let (camera, frame, stream) = fake::values(12345);

    println!("{:<28} {:>5}  {:<22} {:>9} {:>9} {:>9}", "publish", "bytes", "readers", "median ns", "p99 ns", "min ns");
    for subscribed in [false, true] {
        let stop = Arc::new(AtomicBool::new(false));
        let reader = subscribed.then(|| {
            let mut client = Client::connect(&Endpoint::Tcp(port)).unwrap();
            for channel in ["camera", "frame_stats", "stream_state"] {
                let reply = client.request(&format!("{{\"op\":\"subscribe\",\"channel\":\"{channel}\"}}")).unwrap();
                assert!(reply.starts_with("{\"ok\":true"), "{reply}");
            }
            client.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut lines = 0u64;
                while !stop.load(Ordering::Relaxed) {
                    if client.read_line().is_ok() {
                        lines += 1;
                    }
                }
                lines
            })
        });
        let readers = if subscribed { "1 socket subscriber" } else { "none" };
        let row = |name: &str, bytes: usize, m: (f64, f64, f64)| {
            println!("{name:<28} {bytes:>5}  {readers:<22} {:>9.1} {:>9.1} {:>9.1}", m.0, m.1, m.2);
        };
        let m = measure(|t| drop(world.camera.publish(fake::stamp(t), std::hint::black_box(&camera))));
        row("camera", size_of_val(&camera), m);
        let m = measure(|t| drop(world.frame_stats.publish(fake::stamp(t), std::hint::black_box(&frame))));
        row("frame_stats", size_of_val(&frame), m);
        let m = measure(|t| drop(world.stream_state.publish(fake::stamp(t), std::hint::black_box(&stream))));
        row("stream_state", size_of_val(&stream), m);
        let m = measure(|t| {
            world.step(t).unwrap();
            bus.end_tick();
        });
        row("whole fake tick (3 + wake)", size_of_val(&camera) + size_of_val(&frame) + size_of_val(&stream), m);
        stop.store(true, Ordering::Relaxed);
        if let Some(reader) = reader {
            println!("  (the subscriber received {} lines meanwhile)", reader.join().unwrap());
        }
    }
}
