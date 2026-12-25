//! A blocking client for the local API, used by the CLI, `wts-mcp` and tests.

use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::Duration;

use crate::server::{DEFAULT_PIPE, DEFAULT_PORT};

/// Which listener to connect to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Tcp(u16),
    Pipe(String),
}

impl Endpoint {
    /// Takes `--port N` or `--pipe [NAME]` out of an argument list. Without
    /// either: the `WTS_BUS_PORT` environment variable, then the default port.
    pub fn from_args(args: &mut Vec<String>) -> Result<Endpoint, String> {
        if let Some(i) = args.iter().position(|a| a == "--port") {
            let value = args.get(i + 1).ok_or("--port needs a number")?.parse().map_err(|_| "--port needs a number")?;
            args.drain(i..=i + 1);
            return Ok(Endpoint::Tcp(value));
        }
        if let Some(i) = args.iter().position(|a| a == "--pipe") {
            let named = args.get(i + 1).filter(|n| !n.starts_with('-')).cloned();
            args.drain(i..=i + named.is_some() as usize);
            return Ok(Endpoint::Pipe(named.unwrap_or_else(|| DEFAULT_PIPE.into())));
        }
        match std::env::var("WTS_BUS_PORT") {
            Ok(v) => v.parse().map(Endpoint::Tcp).map_err(|_| "WTS_BUS_PORT is not a port number".to_string()),
            Err(_) => Ok(Endpoint::Tcp(DEFAULT_PORT)),
        }
    }
}

/// Opens the client end of the named pipe `\\.\pipe\<name>`.
pub fn open_pipe(name: &str) -> io::Result<File> {
    if !cfg!(windows) {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "named pipes are Windows only"));
    }
    let path = format!(r"\\.\pipe\{name}");
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => return Ok(file),
            // 231 = ERROR_PIPE_BUSY: the server is between two instances.
            Err(e) if e.raw_os_error() == Some(231) && tries < 100 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e),
        }
    }
}

enum Io {
    Tcp(TcpStream),
    Pipe(File),
}

/// One connection to the local API.
pub struct Client {
    io: Io,
    buf: Vec<u8>,
}

impl Client {
    pub fn connect(endpoint: &Endpoint) -> io::Result<Client> {
        let io = match endpoint {
            Endpoint::Tcp(port) => {
                let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, *port))?;
                stream.set_nodelay(true)?;
                Io::Tcp(stream)
            }
            Endpoint::Pipe(name) => Io::Pipe(open_pipe(name)?),
        };
        Ok(Client { io, buf: Vec::new() })
    }

    /// Read timeout (TCP only; a pipe read waits until the server answers or
    /// closes).
    pub fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        match &self.io {
            Io::Tcp(s) => s.set_read_timeout(timeout),
            Io::Pipe(_) => Ok(()),
        }
    }

    /// Sends one request line.
    pub fn send(&mut self, line: &str) -> io::Result<()> {
        let mut data = Vec::with_capacity(line.len() + 1);
        data.extend_from_slice(line.as_bytes());
        data.push(b'\n');
        match &mut self.io {
            Io::Tcp(s) => s.write_all(&data),
            Io::Pipe(f) => f.write_all(&data),
        }
    }

    /// Reads the next line, without its newline. Errors with
    /// `UnexpectedEof` when the server closes.
    pub fn read_line(&mut self) -> io::Result<String> {
        loop {
            if let Some(end) = self.buf.iter().position(|&b| b == b'\n') {
                let line = String::from_utf8_lossy(&self.buf[..end]).into_owned();
                self.buf.drain(..=end);
                return Ok(line);
            }
            let mut chunk = [0u8; 16 * 1024];
            let n = match &mut self.io {
                Io::Tcp(s) => s.read(&mut chunk)?,
                Io::Pipe(f) => f.read(&mut chunk)?,
            };
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }

    /// Sends a request and returns its response line. Subscription samples
    /// that arrive in between (lines starting with `{"ch":`) are skipped.
    pub fn request(&mut self, line: &str) -> io::Result<String> {
        self.send(line)?;
        loop {
            let reply = self.read_line()?;
            if !reply.starts_with("{\"ch\":") {
                return Ok(reply);
            }
        }
    }
}
