//! `wts-mcp`: a Model Context Protocol server for the engine's data bus.
//!
//! Speaks MCP over stdio as the public specification describes it, revision
//! 2025-06-18 (<https://modelcontextprotocol.io/specification/2025-06-18>):
//! JSON-RPC 2.0, one message per line on stdin and stdout, UTF-8, no embedded
//! newlines; logging goes to stderr. Implemented: `initialize`,
//! `notifications/initialized`, `ping`, `tools/list`, `tools/call`. The
//! older revisions 2025-03-26 and 2024-11-05 are accepted in the handshake,
//! since these methods have the same shape there.
//!
//! Each tool call opens a connection to the engine's local API
//! (`--port N`, `--pipe [NAME]`, or `WTS_BUS_PORT`; default port 48620),
//! sends one request and returns the API's JSON line as text. Numbers in it
//! are exact (see the `wts-bus` crate docs). The server starts and answers
//! `initialize` and `tools/list` without a running engine.

use std::io::{BufRead, Write};

use wts_bus::json::{self, Value};
use wts_bus::{Client, Endpoint};

const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const TOOLS: &str = concat!(
    r#"{"tools":["#,
    r#"{"name":"bus_list_channels","description":"List every data channel of the running engine with its schema (field names, types, units), provider and publish count, plus the registered command types.","inputSchema":{"type":"object","properties":{},"additionalProperties":false}},"#,
    r#"{"name":"bus_read_channel","description":"Read the latest value of one channel (for example camera, frame_stats, stream_state) with its sim tick and sim time in nanoseconds. Values are exact; set hex to get floats as IEEE-754 bit patterns.","inputSchema":{"type":"object","properties":{"channel":{"type":"string","description":"Channel name from bus_list_channels"},"hex":{"type":"boolean","description":"Floats as hex bit patterns"}},"required":["channel"],"additionalProperties":false}},"#,
    r#"{"name":"bus_read_history","description":"Read the most recent values of one channel, oldest first, each with its publish index, sim tick and sim time. At most the channel's history size is returned.","inputSchema":{"type":"object","properties":{"channel":{"type":"string","description":"Channel name from bus_list_channels"},"count":{"type":"integer","minimum":1,"description":"How many recent values (default 16)"},"hex":{"type":"boolean","description":"Floats as hex bit patterns"}},"required":["channel"],"additionalProperties":false}}"#,
    "]}"
);

/// Runs one tool; `Ok` is the API's response line.
fn call_tool(endpoint: &Endpoint, params: &Value) -> Result<String, String> {
    let name = params.get("name").and_then(Value::as_str).ok_or("missing tool name")?;
    let empty = Value::Obj(Vec::new());
    let args = params.get("arguments").unwrap_or(&empty);
    let hex = args.get("hex").and_then(Value::as_bool).unwrap_or(false);
    let channel = || -> Result<String, String> {
        let mut quoted = String::new();
        json::write_str(&mut quoted, args.get("channel").and_then(Value::as_str).ok_or("missing argument \"channel\"")?);
        Ok(quoted)
    };
    let request = match name {
        "bus_list_channels" => "{\"op\":\"list\"}".to_string(),
        "bus_read_channel" => format!("{{\"op\":\"get\",\"channel\":{},\"hex\":{hex}}}", channel()?),
        "bus_read_history" => {
            let count = args.get("count").and_then(Value::as_u64).unwrap_or(16);
            format!("{{\"op\":\"history\",\"channel\":{},\"count\":{count},\"hex\":{hex}}}", channel()?)
        }
        other => return Err(format!("unknown tool '{other}'")),
    };
    let mut client = Client::connect(endpoint).map_err(|e| format!("cannot reach the engine's local API at {endpoint:?}: {e}. Is the engine running?"))?;
    let reply = client.request(&request).map_err(|e| format!("the engine closed the connection: {e}"))?;
    if reply.starts_with("{\"ok\":true") { Ok(reply) } else { Err(reply) }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let endpoint = match Endpoint::from_args(&mut args) {
        Ok(e) => e,
        Err(message) => {
            eprintln!("wts-mcp: {message}");
            std::process::exit(2);
        }
    };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let mut out = String::from("{\"jsonrpc\":\"2.0\",\"id\":");
        match json::parse(&line) {
            Err(e) => {
                out.push_str("null,\"error\":{\"code\":-32700,\"message\":");
                json::write_str(&mut out, &format!("parse error: {e}"));
                out.push('}');
            }
            Ok(msg) => {
                let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
                // No id: a notification (or a response); nothing to answer.
                let Some(id) = msg.get("id") else { continue };
                id.write(&mut out);
                let empty = Value::Obj(Vec::new());
                let params = msg.get("params").unwrap_or(&empty);
                match method {
                    "initialize" => {
                        let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                        let version = if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] };
                        out.push_str(&format!(
                            ",\"result\":{{\"protocolVersion\":\"{version}\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"wts-mcp\",\"version\":\"{}\"}},\"instructions\":\"Read-only access to the running Open Truck Sim engine's data bus. Call bus_list_channels first; values carry the sim tick and sim time and are exact.\"}}",
                            env!("CARGO_PKG_VERSION")
                        ));
                    }
                    "ping" => out.push_str(",\"result\":{}"),
                    "tools/list" => {
                        out.push_str(",\"result\":");
                        out.push_str(TOOLS);
                    }
                    "tools/call" => {
                        let (text, is_error) = match call_tool(&endpoint, params) {
                            Ok(text) => (text, false),
                            Err(text) => (text, true),
                        };
                        out.push_str(",\"result\":{\"content\":[{\"type\":\"text\",\"text\":");
                        json::write_str(&mut out, &text);
                        out.push_str(&format!("}}],\"isError\":{is_error}}}"));
                    }
                    other => {
                        out.push_str(",\"error\":{\"code\":-32601,\"message\":");
                        json::write_str(&mut out, &format!("method not found: {other}"));
                        out.push('}');
                    }
                }
            }
        }
        out.push_str("}\n");
        if stdout.write_all(out.as_bytes()).and_then(|_| stdout.flush()).is_err() {
            break;
        }
    }
}
