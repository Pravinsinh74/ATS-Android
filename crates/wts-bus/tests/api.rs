//! End-to-end checks of the local API and the MCP server.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use wts_bus::fake::{self, FakeWorld, TICK_HZ};
use wts_bus::json::{self, Value};
use wts_bus::{Bus, Camera, Client, Endpoint, FrameStats, Server, ServerConfig, StreamState};

/// Hard deadline: a hung read must fail the run, not stall it.
fn watchdog(seconds: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds));
        eprintln!("test exceeded its {seconds} s deadline");
        std::process::exit(3);
    });
}

fn f64_bits(v: &Value, key: &str) -> Vec<u64> {
    v.get(key).unwrap().as_arr().unwrap().iter().map(|x| x.as_f64().unwrap().to_bits()).collect()
}

fn assert_camera(v: &Value, want: &Camera, at: &str) {
    assert_eq!(f64_bits(v, "position"), want.position.map(f64::to_bits), "position {at}");
    let got: Vec<u32> = v.get("orientation").unwrap().as_arr().unwrap().iter().map(|x| x.as_f32().unwrap().to_bits()).collect();
    assert_eq!(got, want.orientation.map(f32::to_bits), "orientation {at}");
    assert_eq!(v.get("fov_y").unwrap().as_f32().unwrap().to_bits(), want.fov_y.to_bits(), "fov_y {at}");
    assert_eq!(v.get("aspect").unwrap().as_f32().unwrap().to_bits(), want.aspect.to_bits(), "aspect {at}");
}

fn assert_frame(v: &Value, want: &FrameStats, at: &str) {
    let got = FrameStats {
        frame: v.get("frame").unwrap().as_u64().unwrap(),
        cpu_frame_ns: v.get("cpu_frame_ns").unwrap().as_u64().unwrap(),
        gpu_frame_ns: v.get("gpu_frame_ns").unwrap().as_u64().unwrap(),
    };
    assert_eq!(&got, want, "{at}");
}

fn assert_stream(v: &Value, want: &StreamState, at: &str) {
    let n = |k: &str| v.get(k).unwrap().as_u64().unwrap() as u32;
    let sector: Vec<i32> = v.get("camera_sector").unwrap().as_arr().unwrap().iter().map(|x| x.as_i64().unwrap() as i32).collect();
    let got = StreamState { sectors_loaded: n("sectors_loaded"), sectors_loading: n("sectors_loading"), sectors_queued: n("sectors_queued"), camera_sector: [sector[0], sector[1]] };
    assert_eq!(&got, want, "{at}");
}

/// Reads stream lines until `want` samples of each channel arrived. Checks
/// order, completeness and every value against what was published.
fn check_stream(client: &mut Client, channels: &[&str], every: u64, want: usize, what: &str) {
    let mut seen = vec![0usize; channels.len()];
    while seen.iter().any(|&n| n < want) {
        let line = client.read_line().unwrap_or_else(|e| panic!("{what}: read failed after {seen:?} samples: {e}"));
        let msg = json::parse(&line).unwrap();
        assert!(msg.get("lost").is_none(), "{what}: lost samples: {line}");
        let name = msg.get("ch").unwrap().as_str().unwrap();
        let c = channels.iter().position(|n| *n == name).unwrap();
        // Ticks 1, 2, 3, ... were published as seq 0, 1, 2, ...
        let tick = (seen[c] as u64 + 1) * every;
        let at = format!("{what} {name} tick {tick}");
        assert_eq!(msg.get("seq").unwrap().as_u64(), Some(tick - 1), "seq {at}");
        assert_eq!(msg.get("tick").unwrap().as_u64(), Some(tick), "tick {at}");
        assert_eq!(msg.get("time_ns").unwrap().as_u64(), Some(fake::stamp(tick).time_ns), "time {at}");
        let (camera, frame, stream) = fake::values(tick);
        let v = msg.get("v").unwrap();
        match name {
            "camera" => assert_camera(v, &camera, &at),
            "frame_stats" => assert_frame(v, &frame, &at),
            _ => assert_stream(v, &stream, &at),
        }
        seen[c] += 1;
    }
}

#[test]
fn subscribers_get_every_tick_once_in_order_bit_exact_for_10_s() {
    watchdog(60);
    const TICKS: u64 = 10 * TICK_HZ;
    let bus = Bus::new();
    let mut world = FakeWorld::register(&bus).unwrap();
    let pipe = format!("wts-bus-test-{}", std::process::id());
    let server = Server::start(&bus, ServerConfig { tcp_port: Some(0), pipe_name: cfg!(windows).then(|| pipe.clone()) }).unwrap();
    let tcp = Endpoint::Tcp(server.port().unwrap());
    let all = ["camera", "frame_stats", "stream_state"];

    let subscribe = |endpoint: &Endpoint, channels: &[&str], extra: &str| {
        let mut client = Client::connect(endpoint).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        for channel in channels {
            let reply = client.request(&format!("{{\"op\":\"subscribe\",\"channel\":\"{channel}\"{extra}}}")).unwrap();
            assert!(reply.starts_with("{\"ok\":true"), "{reply}");
            assert_eq!(json::parse(&reply).unwrap().get("next_seq").unwrap().as_u64(), Some(0));
        }
        client
    };
    // Decimal over TCP, hex bits over the named pipe, every 4th tick over TCP.
    let mut decimal = subscribe(&tcp, &all, "");
    let mut hex = cfg!(windows).then(|| subscribe(&Endpoint::Pipe(pipe.clone()), &all, ",\"hex\":true"));
    let mut sparse = subscribe(&tcp, &["camera"], ",\"every\":4");

    let publisher = {
        let bus = bus.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            for tick in 1..=TICKS {
                let due = start + Duration::from_nanos(tick * 1_000_000_000 / TICK_HZ);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                world.step(tick).unwrap();
                bus.end_tick();
            }
            start.elapsed()
        })
    };

    // Each client reads on its own thread, as three real clients would.
    std::thread::scope(|s| {
        s.spawn(|| check_stream(&mut decimal, &all, 1, TICKS as usize, "tcp decimal"));
        if let Some(hex) = &mut hex {
            s.spawn(|| check_stream(hex, &all, 1, TICKS as usize, "pipe hex"));
        }
        s.spawn(|| check_stream(&mut sparse, &["camera"], 4, (TICKS / 4) as usize, "tcp every 4"));
    });
    let ran = publisher.join().unwrap();
    assert!(ran >= Duration::from_secs(10) && ran < Duration::from_secs(12), "publisher ran {ran:?}");

    // Nothing extra arrives after the last tick.
    decimal.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    assert!(decimal.read_line().is_err());

    // get, history, list and errors on the same connection.
    decimal.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let reply = json::parse(&decimal.request("{\"id\":7,\"op\":\"get\",\"channel\":\"camera\"}").unwrap()).unwrap();
    assert_eq!(reply.get("id").unwrap().as_u64(), Some(7));
    let sample = reply.get("sample").unwrap();
    assert_eq!(sample.get("tick").unwrap().as_u64(), Some(TICKS));
    assert_camera(sample.get("v").unwrap(), &fake::values(TICKS).0, "get");
    let reply = json::parse(&decimal.request("{\"op\":\"history\",\"channel\":\"frame_stats\",\"count\":3,\"hex\":true}").unwrap()).unwrap();
    let samples = reply.get("samples").unwrap().as_arr().unwrap();
    assert_eq!(samples.len(), 3);
    for (i, s) in samples.iter().enumerate() {
        let tick = TICKS - 2 + i as u64;
        assert_eq!(s.get("tick").unwrap().as_u64(), Some(tick));
        assert_frame(s.get("v").unwrap(), &fake::values(tick).1, "history");
    }
    let reply = json::parse(&decimal.request("{\"op\":\"list\"}").unwrap()).unwrap();
    let channels = reply.get("channels").unwrap().as_arr().unwrap();
    assert_eq!(channels.len(), 3);
    assert_eq!(channels[0].get("name").unwrap().as_str(), Some("camera"));
    assert_eq!(channels[0].get("published").unwrap().as_u64(), Some(TICKS));
    assert_eq!(channels[0].get("replaceable").unwrap().as_bool(), Some(true));
    let field = &channels[0].get("fields").unwrap().as_arr().unwrap()[0];
    assert_eq!((field.get("name").unwrap().as_str(), field.get("type").unwrap().as_str(), field.get("count").unwrap().as_u64(), field.get("unit").unwrap().as_str()), (Some("position"), Some("f64"), Some(3), Some("m")));
    let reply = decimal.request("{\"op\":\"get\",\"channel\":\"nope\"}").unwrap();
    assert!(reply.starts_with("{\"ok\":false"), "{reply}");
    drop(server);
}

#[test]
fn mcp_answers_initialize_tools_list_and_tool_calls_over_stdio() {
    watchdog(60);
    let bus = Bus::new();
    let mut world = FakeWorld::register(&bus).unwrap();
    for tick in 1..=5 {
        world.step(tick).unwrap();
    }
    let server = Server::start(&bus, ServerConfig { tcp_port: Some(0), pipe_name: None }).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_wts-mcp"))
        .args(["--port", &server.port().unwrap().to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |request: &str| -> Value {
        writeln!(stdin, "{request}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let reply = json::parse(&line).unwrap();
        assert_eq!(reply.get("jsonrpc").unwrap().as_str(), Some("2.0"));
        reply
    };

    let reply = ask(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#);
    assert_eq!(reply.get("id").unwrap().as_u64(), Some(1));
    let result = reply.get("result").unwrap();
    assert_eq!(result.get("protocolVersion").unwrap().as_str(), Some("2025-06-18"));
    assert!(result.get("capabilities").unwrap().get("tools").is_some());
    assert_eq!(result.get("serverInfo").unwrap().get("name").unwrap().as_str(), Some("wts-mcp"));

    // A notification gets no answer; the next reply must belong to id 2.
    let reply = ask(concat!(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, "\n", r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#));
    assert_eq!(reply.get("id").unwrap().as_u64(), Some(2));
    let tools = reply.get("result").unwrap().get("tools").unwrap().as_arr().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.get("name").unwrap().as_str().unwrap()).collect();
    assert_eq!(names, ["bus_list_channels", "bus_read_channel", "bus_read_history"]);
    assert!(tools.iter().all(|t| t.get("inputSchema").unwrap().get("type").unwrap().as_str() == Some("object")));

    let reply = ask(r#"{"jsonrpc":"2.0","id":"c3","method":"tools/call","params":{"name":"bus_read_channel","arguments":{"channel":"camera"}}}"#);
    assert_eq!(reply.get("id").unwrap().as_str(), Some("c3"));
    let result = reply.get("result").unwrap();
    assert_eq!(result.get("isError").unwrap().as_bool(), Some(false));
    let content = &result.get("content").unwrap().as_arr().unwrap()[0];
    assert_eq!(content.get("type").unwrap().as_str(), Some("text"));
    let data = json::parse(content.get("text").unwrap().as_str().unwrap()).unwrap();
    let sample = data.get("sample").unwrap();
    assert_eq!(sample.get("tick").unwrap().as_u64(), Some(5));
    assert_eq!(sample.get("time_ns").unwrap().as_u64(), Some(fake::stamp(5).time_ns));
    assert_camera(sample.get("v").unwrap(), &fake::values(5).0, "mcp read");

    let reply = ask(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"bus_read_history","arguments":{"channel":"stream_state","count":2}}}"#);
    let text = reply.get("result").unwrap().get("content").unwrap().as_arr().unwrap()[0].get("text").unwrap().as_str().unwrap().to_string();
    let samples = json::parse(&text).unwrap();
    let samples = samples.get("samples").unwrap().as_arr().unwrap();
    assert_eq!(samples.len(), 2);
    assert_stream(samples[1].get("v").unwrap(), &fake::values(5).2, "mcp history");

    let reply = ask(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"bus_read_channel","arguments":{"channel":"nope"}}}"#);
    assert_eq!(reply.get("result").unwrap().get("isError").unwrap().as_bool(), Some(true));
    let reply = ask(r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#);
    assert_eq!(reply.get("error").unwrap().get("code").unwrap().as_i64(), Some(-32601));

    drop(ask);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
