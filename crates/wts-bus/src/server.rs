//! The local API: newline-delimited JSON over a localhost TCP port and a
//! Windows named pipe. See the crate docs for the protocol.
//!
//! Everything here runs on its own threads. The engine's threads never touch
//! a socket: a session thread polls channel heads and copies samples out of
//! the rings, which costs the writers nothing but shared cache lines.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::bus::{Bus, ChannelRef, Kind, ReadMiss, Stamp};
use crate::json::{self, Value};

/// Default TCP port of the local API.
pub const DEFAULT_PORT: u16 = 48620;
/// Default pipe name; the full path is `\\.\pipe\wts-bus`.
pub const DEFAULT_PIPE: &str = "wts-bus";

const MAX_LINE: usize = 64 * 1024;
const FLUSH_AT: usize = 64 * 1024;
const PUMP_BATCH: usize = 512;

/// Where the server listens.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// TCP port on 127.0.0.1; `Some(0)` picks a free one; `None` disables TCP.
    pub tcp_port: Option<u16>,
    /// Named pipe (Windows only; ignored elsewhere); `None` disables it.
    pub pipe_name: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig { tcp_port: Some(DEFAULT_PORT), pipe_name: Some(DEFAULT_PIPE.into()) }
    }
}

/// A running API server. Dropping it stops the listeners and sessions.
pub struct Server {
    stop: Arc<AtomicBool>,
    sessions: Arc<AtomicUsize>,
    port: Option<u16>,
    pipe: Option<String>,
    threads: Vec<JoinHandle<()>>,
}

impl Server {
    /// Starts the listener threads. Fails if the port or pipe name is taken.
    pub fn start(bus: &Bus, config: ServerConfig) -> io::Result<Server> {
        let stop = Arc::new(AtomicBool::new(false));
        let sessions = Arc::new(AtomicUsize::new(0));
        let mut threads = Vec::new();
        let mut port = None;
        if let Some(want) = config.tcp_port {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, want))?;
            port = Some(listener.local_addr()?.port());
            let (bus, stop, sessions) = (bus.clone(), stop.clone(), sessions.clone());
            threads.push(thread::Builder::new().name("bus-tcp".into()).spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    if stream.set_nonblocking(true).is_err() {
                        continue;
                    }
                    let _ = stream.set_nodelay(true);
                    spawn_session(&bus, Box::new(TcpConn(stream)), &stop, &sessions);
                }
            })?);
        }
        let mut pipe = None;
        #[cfg(windows)]
        if let Some(name) = config.pipe_name {
            let first = pipe::PipeConn::create(&name, true)?;
            pipe = Some(name.clone());
            let (bus, stop, sessions) = (bus.clone(), stop.clone(), sessions.clone());
            threads.push(thread::Builder::new().name("bus-pipe".into()).spawn(move || {
                let mut next = Some(first);
                while let Some(conn) = next.take() {
                    let connected = conn.wait_for_client();
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if connected {
                        spawn_session(&bus, Box::new(conn), &stop, &sessions);
                    }
                    next = pipe::PipeConn::create(&name, false).ok();
                }
            })?);
        }
        #[cfg(not(windows))]
        let _ = config.pipe_name;
        Ok(Server { stop, sessions, port, pipe, threads })
    }

    /// The TCP port in use, if TCP is on.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The pipe name in use, if the pipe is on.
    pub fn pipe_name(&self) -> Option<&str> {
        self.pipe.as_deref()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Unblock the accept calls by connecting once to each listener.
        if let Some(port) = self.port {
            let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
        }
        if let Some(name) = &self.pipe {
            let _ = crate::client::open_pipe(name);
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        // Sessions see the flag within a few milliseconds. One that is stuck
        // writing to a stalled client is left to die with its connection.
        let deadline = Instant::now() + Duration::from_millis(500);
        while self.sessions.load(Ordering::Relaxed) != 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
    }
}

fn spawn_session(bus: &Bus, conn: Box<dyn Conn>, stop: &Arc<AtomicBool>, sessions: &Arc<AtomicUsize>) {
    let (bus, stop, sessions) = (bus.clone(), stop.clone(), sessions.clone());
    sessions.fetch_add(1, Ordering::Relaxed);
    let counter = sessions.clone();
    let spawned = thread::Builder::new().name("bus-session".into()).spawn(move || {
        wts_trace::init("bus-session");
        let mut session = Session { bus, conn, subs: Vec::new(), out: String::new(), words: Vec::new() };
        let _ = session.run(&stop);
        sessions.fetch_sub(1, Ordering::Relaxed);
    });
    if spawned.is_err() {
        counter.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A byte stream that can be polled for input without blocking.
trait Conn: Send {
    /// `Ok(None)`: nothing to read now. `Ok(Some(0))`: the peer closed.
    fn read_available(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>>;
    fn write_all(&mut self, data: &[u8]) -> io::Result<()>;
}

struct TcpConn(TcpStream);

impl Conn for TcpConn {
    fn read_available(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>> {
        match self.0.read(buf) {
            Ok(n) => Ok(Some(n)),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write_all(&mut self, mut data: &[u8]) -> io::Result<()> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !data.is_empty() {
            match self.0.write(data) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => data = &data[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    // The client is not reading. Give it 5 s, then drop it.
                    if Instant::now() > deadline {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    thread::sleep(Duration::from_millis(1));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

struct Sub {
    channel: ChannelRef,
    every: u64,
    hex: bool,
    next: u64,
}

struct Session {
    bus: Bus,
    conn: Box<dyn Conn>,
    subs: Vec<Sub>,
    out: String,
    words: Vec<u64>,
}

fn write_sample(out: &mut String, channel: &ChannelRef, seq: u64, stamp: Stamp, words: &[u64], hex: bool) {
    let _ = write!(out, "\"seq\":{seq},\"tick\":{},\"time_ns\":{},\"v\":", stamp.tick, stamp.time_ns);
    // SAFETY: u64 words viewed as bytes; the length stays inside the slice.
    let bytes = unsafe { std::slice::from_raw_parts(words.as_ptr() as *const u8, words.len() * 8) };
    json::write_record(out, channel.fields(), &bytes[..channel.size()], hex);
}

impl Session {
    fn run(&mut self, stop: &AtomicBool) -> io::Result<()> {
        let mut input = Vec::new();
        let mut chunk = [0u8; 4096];
        while !stop.load(Ordering::Relaxed) {
            let mut busy = false;
            while let Some(n) = self.conn.read_available(&mut chunk)? {
                if n == 0 {
                    return Ok(());
                }
                busy = true;
                input.extend_from_slice(&chunk[..n]);
                while let Some(end) = input.iter().position(|&b| b == b'\n') {
                    let line = String::from_utf8_lossy(&input[..end]).into_owned();
                    input.drain(..=end);
                    if !line.trim().is_empty() {
                        self.request(line.trim());
                    }
                }
                if input.len() > MAX_LINE {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            busy |= self.pump()?;
            if !self.out.is_empty() {
                self.conn.write_all(self.out.as_bytes())?;
                self.out.clear();
            }
            if !busy {
                self.bus.wait_activity(Duration::from_millis(1));
            }
        }
        Ok(())
    }

    /// Copies new samples of every subscription into the output buffer.
    fn pump(&mut self) -> io::Result<bool> {
        wts_trace::span!("bus.session.pump");
        let mut busy = false;
        for sub in &mut self.subs {
            let ch = &sub.channel;
            self.words.resize(ch.words().max(1), 0);
            let head = ch.head();
            let mut sent = 0;
            while sub.next < head && sent < PUMP_BATCH {
                busy = true;
                match ch.read_raw(sub.next, &mut self.words) {
                    Ok(stamp) => {
                        if ch.kind() == Kind::Event || stamp.tick % sub.every == 0 {
                            self.out.push_str("{\"ch\":");
                            json::write_str(&mut self.out, ch.name());
                            self.out.push(',');
                            write_sample(&mut self.out, ch, sub.next, stamp, &self.words, sub.hex);
                            self.out.push_str("}\n");
                            sent += 1;
                        }
                        sub.next += 1;
                    }
                    Err(ReadMiss::Overwritten) => {
                        // Fell a whole ring behind: say so and skip ahead.
                        let resume = ch.head().saturating_sub(ch.history() / 2).max(sub.next + 1);
                        self.out.push_str("{\"ch\":");
                        json::write_str(&mut self.out, ch.name());
                        let _ = writeln!(self.out, ",\"lost\":{},\"next_seq\":{resume}}}", resume - sub.next);
                        sub.next = resume;
                    }
                    Err(ReadMiss::NotYet) => break,
                }
                if self.out.len() > FLUSH_AT {
                    self.conn.write_all(self.out.as_bytes())?;
                    self.out.clear();
                }
            }
        }
        Ok(busy)
    }

    fn request(&mut self, line: &str) {
        wts_trace::span!("bus.session.request");
        let parsed = json::parse(line);
        let id = parsed.as_ref().ok().and_then(|v| v.get("id")).cloned();
        let start = self.out.len();
        let result = match &parsed {
            Ok(req) => {
                self.open(true, &id);
                self.handle(req)
            }
            Err(e) => Err(format!("bad JSON: {e}")),
        };
        if let Err(message) = result {
            self.out.truncate(start);
            self.open(false, &id);
            self.out.push_str(",\"error\":");
            json::write_str(&mut self.out, &message);
        }
        self.out.push_str("}\n");
    }

    fn open(&mut self, ok: bool, id: &Option<Value>) {
        let _ = write!(self.out, "{{\"ok\":{ok}");
        if let Some(id) = id {
            self.out.push_str(",\"id\":");
            id.write(&mut self.out);
        }
    }

    fn channel(&self, req: &Value) -> Result<ChannelRef, String> {
        let name = req.get("channel").and_then(Value::as_str).ok_or("missing \"channel\"")?;
        self.bus.channel(name).ok_or_else(|| format!("unknown channel '{name}'"))
    }

    fn handle(&mut self, req: &Value) -> Result<(), String> {
        let op = req.get("op").and_then(Value::as_str).ok_or("missing \"op\"")?;
        let hex = req.get("hex").and_then(Value::as_bool).unwrap_or(false);
        let out = &mut self.out;
        match op {
            "list" => {
                out.push_str(",\"channels\":[");
                for (i, ch) in self.bus.channels().iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"name\":");
                    json::write_str(out, ch.name());
                    let _ = write!(out, ",\"version\":{},\"kind\":\"{}\",\"provider\":", ch.version(), ch.kind().name());
                    json::write_str(out, &ch.provider());
                    let _ = write!(
                        out,
                        ",\"replaceable\":{},\"history\":{},\"published\":{},\"size\":{},\"fields\":",
                        ch.replaceable(),
                        ch.history(),
                        ch.head(),
                        ch.size()
                    );
                    json::write_fields(out, ch.fields());
                    out.push('}');
                }
                out.push_str("],\"commands\":[");
                for (i, c) in self.bus.commands().list().iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"name\":");
                    json::write_str(out, &c.name);
                    out.push_str(",\"fields\":");
                    json::write_fields(out, c.fields);
                    out.push('}');
                }
                out.push(']');
            }
            "get" => {
                let ch = self.channel(req)?;
                self.words.resize(ch.words().max(1), 0);
                let out = &mut self.out;
                out.push_str(",\"channel\":");
                json::write_str(out, ch.name());
                out.push_str(",\"sample\":");
                match ch.latest_raw(&mut self.words) {
                    Some((seq, stamp)) => {
                        out.push('{');
                        write_sample(out, &ch, seq, stamp, &self.words, hex);
                        out.push('}');
                    }
                    None => out.push_str("null"),
                }
            }
            "history" => {
                let ch = self.channel(req)?;
                let count = req.get("count").and_then(Value::as_u64).unwrap_or(16).min(ch.history());
                self.words.resize(ch.words().max(1), 0);
                let out = &mut self.out;
                out.push_str(",\"channel\":");
                json::write_str(out, ch.name());
                out.push_str(",\"samples\":[");
                let head = ch.head();
                let mut first = true;
                for seq in head.saturating_sub(count)..head {
                    if let Ok(stamp) = ch.read_raw(seq, &mut self.words) {
                        if !first {
                            out.push(',');
                        }
                        first = false;
                        out.push('{');
                        write_sample(out, &ch, seq, stamp, &self.words, hex);
                        out.push('}');
                    }
                }
                out.push(']');
            }
            "subscribe" => {
                let ch = self.channel(req)?;
                let every = match ch.kind() {
                    Kind::Event => 1,
                    Kind::State => req.get("every").and_then(Value::as_u64).unwrap_or(1).max(1),
                };
                let next = ch.head();
                self.subs.retain(|s| s.channel.name() != ch.name());
                let out = &mut self.out;
                out.push_str(",\"subscribed\":");
                json::write_str(out, ch.name());
                let _ = write!(out, ",\"every\":{every},\"next_seq\":{next}");
                self.subs.push(Sub { channel: ch, every, hex, next });
            }
            "unsubscribe" => {
                let ch = self.channel(req)?;
                self.subs.retain(|s| s.channel.name() != ch.name());
                self.out.push_str(",\"unsubscribed\":");
                json::write_str(&mut self.out, ch.name());
            }
            other => return Err(format!("unknown op '{other}' (list, get, history, subscribe, unsubscribe)")),
        }
        Ok(())
    }
}

#[cfg(windows)]
mod pipe {
    //! Named pipe server end, through the Win32 API directly (documented on
    //! learn.microsoft.com: CreateNamedPipeW, ConnectNamedPipe, PeekNamedPipe).

    use std::ffi::c_void;
    use std::io;

    type Handle = isize;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(name: *const u16, open_mode: u32, pipe_mode: u32, max_instances: u32, out_size: u32, in_size: u32, timeout: u32, security: *mut c_void) -> Handle;
        fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
        fn DisconnectNamedPipe(pipe: Handle) -> i32;
        fn PeekNamedPipe(pipe: Handle, buf: *mut c_void, size: u32, read: *mut u32, available: *mut u32, left: *mut u32) -> i32;
        fn ReadFile(file: Handle, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
        fn WriteFile(file: Handle, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    const PIPE_ACCESS_DUPLEX: u32 = 0x3;
    const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x8;
    const PIPE_UNLIMITED_INSTANCES: u32 = 255;
    const INVALID_HANDLE_VALUE: Handle = -1;
    const ERROR_PIPE_CONNECTED: i32 = 535;
    const ERROR_BROKEN_PIPE: i32 = 109;
    const ERROR_PIPE_NOT_CONNECTED: i32 = 233;

    pub struct PipeConn(Handle);

    impl PipeConn {
        /// Creates one pipe instance. `first` fails if another process
        /// already owns the name.
        pub fn create(name: &str, first: bool) -> io::Result<PipeConn> {
            let path: Vec<u16> = format!(r"\\.\pipe\{name}").encode_utf16().chain([0]).collect();
            let open_mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
            // Byte stream, blocking, local clients only.
            // SAFETY: `path` is a NUL-terminated UTF-16 string that outlives the call.
            let handle = unsafe {
                CreateNamedPipeW(path.as_ptr(), open_mode, PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 1 << 16, 1 << 16, 0, std::ptr::null_mut())
            };
            if handle == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            Ok(PipeConn(handle))
        }

        /// Blocks until a client opens the pipe.
        pub fn wait_for_client(&self) -> bool {
            // SAFETY: the handle is a live pipe instance.
            let ok = unsafe { ConnectNamedPipe(self.0, std::ptr::null_mut()) };
            ok != 0 || io::Error::last_os_error().raw_os_error() == Some(ERROR_PIPE_CONNECTED)
        }
    }

    impl Drop for PipeConn {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            unsafe {
                DisconnectNamedPipe(self.0);
                CloseHandle(self.0);
            }
        }
    }

    impl super::Conn for PipeConn {
        fn read_available(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>> {
            let mut available = 0u32;
            // SAFETY: only the `available` out-pointer is used.
            let ok = unsafe { PeekNamedPipe(self.0, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut available, std::ptr::null_mut()) };
            if ok == 0 {
                let e = io::Error::last_os_error();
                return match e.raw_os_error() {
                    Some(ERROR_BROKEN_PIPE) | Some(ERROR_PIPE_NOT_CONNECTED) => Ok(Some(0)),
                    _ => Err(e),
                };
            }
            if available == 0 {
                return Ok(None);
            }
            let want = (available as usize).min(buf.len()) as u32;
            let mut read = 0u32;
            // SAFETY: `buf` is valid for `want` bytes.
            if unsafe { ReadFile(self.0, buf.as_mut_ptr(), want, &mut read, std::ptr::null_mut()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Some(read as usize))
        }

        fn write_all(&mut self, mut data: &[u8]) -> io::Result<()> {
            while !data.is_empty() {
                let mut written = 0u32;
                let len = data.len().min(1 << 20) as u32;
                // SAFETY: `data` is valid for `len` bytes.
                if unsafe { WriteFile(self.0, data.as_ptr(), len, &mut written, std::ptr::null_mut()) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                data = &data[written as usize..];
            }
            Ok(())
        }
    }

    // SAFETY: a pipe handle may be used from any one thread at a time.
    unsafe impl Send for PipeConn {}
}
