//! A fake engine: publishes `camera`, `frame_stats` and `stream_state` at
//! 60 Hz and serves the local API, so the CLI and `wts-mcp` have something to
//! talk to.
//!
//! `cargo run --release -p wts-bus --example fake_publisher -- [--seconds N] [--port N]`
//! Stops by itself after `--seconds` (default 60).

use std::time::{Duration, Instant};

use wts_bus::fake::{FakeWorld, TICK_HZ};
use wts_bus::{Bus, Server, ServerConfig};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let number = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<u64>().ok());
    let seconds = number("--seconds").unwrap_or(60);
    let mut config = ServerConfig::default();
    if let Some(port) = number("--port") {
        config.tcp_port = Some(port as u16);
    }
    let bus = Bus::new();
    let mut world = FakeWorld::register(&bus).expect("register channels");
    let server = Server::start(&bus, config).expect("start the local API");
    println!("local API on 127.0.0.1:{} and pipe {:?}; running {seconds} s at {TICK_HZ} Hz", server.port().unwrap_or(0), server.pipe_name());
    let start = Instant::now();
    for tick in 1..=seconds * TICK_HZ {
        let due = start + Duration::from_nanos(tick * 1_000_000_000 / TICK_HZ);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        world.step(tick).expect("publish");
        bus.end_tick();
    }
}
