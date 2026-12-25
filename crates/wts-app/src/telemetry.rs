use std::io;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::Value;
use wts_bus::{Client, Endpoint};

use crate::Common;

pub fn run(c: &Common, mut args: Vec<String>) -> Result<()> {
    args.push("--bus".into());
    if !args.iter().any(|a| a == "--max-seconds") {
        args.extend(["--max-seconds".into(), "60".into()]);
    }
    let rec = rerun::RecordingStreamBuilder::new("open-truck-sim").spawn().context("start Rerun viewer")?;
    std::thread::scope(|scope| {
        let game = scope.spawn(|| crate::fly::fly(c, args));
        let mut client = connect(Instant::now() + Duration::from_secs(30))?;
        for channel in ["frame_stats", "stream_state", "camera"] {
            let reply = client.request(&format!(r#"{{"op":"subscribe","channel":"{channel}","every":1}}"#))?;
            let value: Value = serde_json::from_str(&reply)?;
            if value["ok"] != true {
                anyhow::bail!("bus subscription failed: {reply}");
            }
        }
        client.set_read_timeout(Some(Duration::from_millis(100)))?;
        let mut sequence = 0i64;
        while !game.is_finished() {
            match client.read_line() {
                Ok(line) => log_sample(&rec, &line)?,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
                Err(e) if game.is_finished() && e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e).context("read telemetry bus"),
            }
            sequence += 1;
            rec.set_time_sequence("sample", sequence);
            for zone in wts_trace::report() {
                rec.log(format!("trace/{}/mean_ms", zone.name), &rerun::Scalars::new([zone.mean as f64]))?;
                rec.log(format!("trace/{}/p99_ms", zone.name), &rerun::Scalars::new([zone.p99 as f64]))?;
            }
        }
        game.join().map_err(|_| anyhow::anyhow!("scripted run panicked"))??;
        Ok(())
    })
}

fn connect(deadline: Instant) -> Result<Client> {
    loop {
        match Client::connect(&Endpoint::from_args(&mut Vec::new()).map_err(anyhow::Error::msg)?) {
            Ok(client) => return Ok(client),
            Err(e) if Instant::now() < deadline => {
                let _ = e;
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e).context("connect to the scripted run's bus"),
        }
    }
}

fn log_sample(rec: &rerun::RecordingStream, line: &str) -> Result<()> {
    let sample: Value = serde_json::from_str(line).context("decode bus sample")?;
    let Some(channel) = sample["ch"].as_str() else { return Ok(()) };
    let tick = sample["tick"].as_i64().unwrap_or(0);
    rec.set_time_sequence("tick", tick);
    let value = &sample["v"];
    match channel {
        "frame_stats" => {
            scalar(rec, "frame/cpu_ms", number(&value["cpu_frame_ns"]) / 1e6)?;
            scalar(rec, "frame/gpu_ms", number(&value["gpu_frame_ns"]) / 1e6)?;
        }
        "stream_state" => {
            for field in ["sectors_loaded", "sectors_loading", "sectors_queued"] {
                scalar(rec, &format!("stream/{field}"), number(&value[field]))?;
            }
        }
        "camera" => {
            for (i, field) in ["x", "y", "z"].iter().enumerate() {
                scalar(rec, &format!("camera/{field}"), number(&value["position"][i]))?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn number(value: &Value) -> f64 {
    value.as_f64().or_else(|| value.as_i64().map(|v| v as f64)).or_else(|| value.as_u64().map(|v| v as f64)).unwrap_or(f64::NAN)
}

fn scalar(rec: &rerun::RecordingStream, path: &str, value: f64) -> Result<()> {
    rec.log(path, &rerun::Scalars::new([value]))?;
    Ok(())
}
