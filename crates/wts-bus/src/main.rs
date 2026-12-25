//! `wts-bus`: command-line client of the engine's local data API.
//!
//! ```text
//! wts-bus [--port N | --pipe [NAME]] [--hex] list
//! wts-bus [...] get <channel>
//! wts-bus [...] history <channel> [--count N]
//! wts-bus [...] watch <channel> [--every N] [--seconds S]
//! ```
//!
//! `get`, `history` and `watch` print the API's JSON lines unchanged, so the
//! output is exact and can be piped into other tools.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use wts_bus::json::{self, Value};
use wts_bus::{Client, Endpoint};

const USAGE: &str = "usage: wts-bus [--port N | --pipe [NAME]] [--hex] <list | get <channel> | history <channel> [--count N] | watch <channel> [--every N] [--seconds S]>";

fn flag(args: &mut Vec<String>, name: &str) -> bool {
    match args.iter().position(|a| a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

fn option(args: &mut Vec<String>, name: &str) -> Result<Option<u64>, String> {
    let Some(i) = args.iter().position(|a| a == name) else { return Ok(None) };
    let value = args.get(i + 1).and_then(|v| v.parse().ok()).ok_or(format!("{name} needs a number"))?;
    args.drain(i..=i + 1);
    Ok(Some(value))
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let endpoint = Endpoint::from_args(&mut args)?;
    let hex = flag(&mut args, "--hex");
    let every = option(&mut args, "--every")?.unwrap_or(1);
    let count = option(&mut args, "--count")?.unwrap_or(16);
    let seconds = option(&mut args, "--seconds")?;
    let (op, channel) = match args.as_slice() {
        [op] if op == "list" => ("list", String::new()),
        [op, channel] if matches!(op.as_str(), "get" | "history" | "watch") => (op.as_str(), channel.clone()),
        _ => return Err(USAGE.into()),
    };
    let mut client = Client::connect(&endpoint).map_err(|e| format!("cannot connect to {endpoint:?}: {e} (is the engine running?)"))?;
    let io = |e: std::io::Error| format!("connection lost: {e}");
    let mut name = String::new();
    json::write_str(&mut name, &channel);
    match op {
        "list" => {
            let reply = client.request("{\"op\":\"list\"}").map_err(io)?;
            let doc = json::parse(&reply)?;
            println!("{:<20} {:>3} {:<6} {:<12} {:>10}  fields", "channel", "ver", "kind", "provider", "published");
            for ch in doc.get("channels").and_then(Value::as_arr).unwrap_or(&[]) {
                let text = |k: &str| ch.get(k).and_then(Value::as_str).unwrap_or("?");
                let num = |k: &str| ch.get(k).and_then(Value::as_u64).unwrap_or(0);
                let mut fields = String::new();
                for f in ch.get("fields").and_then(Value::as_arr).unwrap_or(&[]) {
                    let part = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
                    let n = f.get("count").and_then(Value::as_u64).unwrap_or(1);
                    if !fields.is_empty() {
                        fields.push_str(", ");
                    }
                    fields.push_str(part("name"));
                    fields.push(':');
                    fields.push_str(part("type"));
                    if n > 1 {
                        fields.push_str(&format!("[{n}]"));
                    }
                    if !part("unit").is_empty() {
                        fields.push_str(&format!(" ({})", part("unit")));
                    }
                }
                let star = if ch.get("replaceable").and_then(Value::as_bool) == Some(true) { "*" } else { "" };
                println!("{:<20} {:>3} {:<6} {:<12} {:>10}  {}", text("name"), num("version"), text("kind"), format!("{}{star}", text("provider")), num("published"), fields);
            }
            println!("(* = replaceable provider)");
        }
        "get" => println!("{}", client.request(&format!("{{\"op\":\"get\",\"channel\":{name},\"hex\":{hex}}}")).map_err(io)?),
        "history" => println!("{}", client.request(&format!("{{\"op\":\"history\",\"channel\":{name},\"count\":{count},\"hex\":{hex}}}")).map_err(io)?),
        _ => {
            let reply = client.request(&format!("{{\"op\":\"subscribe\",\"channel\":{name},\"every\":{every},\"hex\":{hex}}}")).map_err(io)?;
            if !reply.starts_with("{\"ok\":true") {
                return Err(reply);
            }
            let deadline = seconds.map(|s| Instant::now() + Duration::from_secs(s));
            client.set_read_timeout(Some(Duration::from_millis(200))).map_err(io)?;
            while deadline.is_none_or(|d| Instant::now() < d) {
                match client.read_line() {
                    Ok(line) => println!("{line}"),
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => {}
                    Err(e) => return Err(io(e)),
                }
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
