//! Byte-stream transports to the adapter. Each one writes only lines the guard approved.

use crate::guard::Approved;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

pub trait Transport {
    /// Writes one approved line, or the monitor interrupt.
    fn write(&mut self, line: &Approved) -> io::Result<()>;

    /// Reads what has arrived, waiting up to `timeout`. `Ok(0)` means nothing arrived in time;
    /// a closed stream is an error.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize>;

    /// Where the bytes go, for the snapshot (never a credential).
    fn describe(&self) -> String;

    /// Whether the vehicle behind this transport is simulated. Only a simulator says yes, and the
    /// guard lets an unproven write through to nothing else.
    fn simulated(&self) -> bool {
        false
    }
}

impl<T: Transport + ?Sized> Transport for Box<T> {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        (**self).write(line)
    }
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        (**self).read(buf, timeout)
    }
    fn describe(&self) -> String {
        (**self).describe()
    }
    fn simulated(&self) -> bool {
        (**self).simulated()
    }
}

/// A transport address as the probe takes it on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// `tcp:host:port`, or a bare `host:port`: the MX WiFi (its own network, port 35000), or a bridge.
    Tcp(String),
    /// `serial:COM5` or `serial:/dev/rfcomm0@115200`: USB or a Bluetooth serial port.
    Serial { path: String, baud: u32 },
    /// `relay:host[:port]/session`: a phone session on the console-bridge relay.
    Relay { addr: String, session: String },
    /// `replay:path`: a recorded session played back.
    Replay(PathBuf),
}

pub const DEFAULT_SERIAL_BAUD: u32 = 115_200;
pub const DEFAULT_RELAY_PORT: u16 = 7301;

impl Address {
    pub fn parse(s: &str) -> Result<Address, String> {
        if let Some(rest) = s.strip_prefix("tcp:") {
            return Ok(Address::Tcp(rest.to_string()));
        }
        if let Some(rest) = s.strip_prefix("serial:") {
            let (path, baud) = match rest.rsplit_once('@') {
                Some((p, b)) => (p, b.parse().map_err(|_| format!("bad baud in {s:?}"))?),
                None => (rest, DEFAULT_SERIAL_BAUD),
            };
            if path.is_empty() {
                return Err(format!("no serial port in {s:?}"));
            }
            return Ok(Address::Serial {
                path: path.to_string(),
                baud,
            });
        }
        if let Some(rest) = s.strip_prefix("relay:") {
            let (host, session) = rest
                .split_once('/')
                .filter(|(h, s)| !h.is_empty() && !s.is_empty())
                .ok_or_else(|| format!("relay address {s:?} is not relay:host[:port]/session"))?;
            let addr = if host.contains(':') {
                host.to_string()
            } else {
                format!("{host}:{DEFAULT_RELAY_PORT}")
            };
            return Ok(Address::Relay {
                addr,
                session: session.to_string(),
            });
        }
        if let Some(rest) = s.strip_prefix("replay:") {
            return Ok(Address::Replay(PathBuf::from(rest)));
        }
        if s.contains(':') {
            return Ok(Address::Tcp(s.to_string()));
        }
        Err(format!(
            "transport {s:?}: use tcp:host:port, serial:PORT[@baud], relay:host[:port]/session or replay:path"
        ))
    }
}

pub struct TcpTransport {
    stream: TcpStream,
    peer: String,
}

impl TcpTransport {
    pub fn connect(addr: &str, timeout: Duration) -> io::Result<TcpTransport> {
        let mut last = io::Error::new(
            io::ErrorKind::NotFound,
            format!("{addr} resolves to nothing"),
        );
        for sa in addr.to_socket_addrs()? {
            match TcpStream::connect_timeout(&sa, timeout) {
                Ok(stream) => {
                    stream.set_nodelay(true)?;
                    return Ok(TcpTransport {
                        stream,
                        peer: addr.to_string(),
                    });
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

impl Transport for TcpTransport {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        self.stream.write_all(line.as_bytes())?;
        self.stream.flush()
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        self.stream
            .set_read_timeout(Some(timeout.max(Duration::from_millis(1))))?;
        match self.stream.read(buf) {
            Ok(0) => Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("{} closed the connection", self.peer),
            )),
            Ok(n) => Ok(n),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(0)
            }
            Err(e) => Err(e),
        }
    }

    fn describe(&self) -> String {
        format!("tcp:{}", self.peer)
    }
}

pub struct SerialTransport {
    port: serial2::SerialPort,
    path: String,
    baud: u32,
}

impl SerialTransport {
    pub fn open(path: &str, baud: u32) -> io::Result<SerialTransport> {
        let port = serial2::SerialPort::open(path, baud)?;
        Ok(SerialTransport {
            port,
            path: path.to_string(),
            baud,
        })
    }
}

impl Transport for SerialTransport {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        self.port.write_all(line.as_bytes())?;
        self.port.flush()
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        self.port
            .set_read_timeout(timeout.max(Duration::from_millis(1)))?;
        match self.port.read(buf) {
            Ok(n) => Ok(n),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(0)
            }
            Err(e) => Err(e),
        }
    }

    fn describe(&self) -> String {
        format!("serial:{}@{}", self.path, self.baud)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard::ReadOnlyGuard;
    use std::net::TcpListener;

    #[test]
    fn addresses_parse() {
        assert_eq!(
            Address::parse("tcp:127.0.0.1:35000"),
            Ok(Address::Tcp("127.0.0.1:35000".into()))
        );
        assert_eq!(
            Address::parse("192.0.2.10:35000"),
            Ok(Address::Tcp("192.0.2.10:35000".into()))
        );
        assert_eq!(
            Address::parse("serial:COM5"),
            Ok(Address::Serial {
                path: "COM5".into(),
                baud: 115_200
            })
        );
        assert_eq!(
            Address::parse("serial:/dev/rfcomm0@38400"),
            Ok(Address::Serial {
                path: "/dev/rfcomm0".into(),
                baud: 38_400
            })
        );
        assert_eq!(
            Address::parse("relay:192.0.2.10/pixel-obd"),
            Ok(Address::Relay {
                addr: "192.0.2.10:7301".into(),
                session: "pixel-obd".into()
            })
        );
        assert_eq!(
            Address::parse("relay:relay.example.com:7311/pixel-obd"),
            Ok(Address::Relay {
                addr: "relay.example.com:7311".into(),
                session: "pixel-obd".into()
            })
        );
        assert_eq!(
            Address::parse("replay:a/b.jsonl"),
            Ok(Address::Replay("a/b.jsonl".into()))
        );
        assert!(Address::parse("relay:host").is_err());
        assert!(Address::parse("serial:COM5@fast").is_err());
        assert!(Address::parse("nonsense").is_err());
    }

    #[test]
    fn tcp_writes_approved_bytes_and_times_out_quietly() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = [0u8; 4];
            s.read_exact(&mut got).unwrap();
            s.write_all(b"OK\r\r>").unwrap();
            got
        });
        let mut t = TcpTransport::connect(&addr, Duration::from_secs(5)).unwrap();
        t.write(&ReadOnlyGuard::new().approve("ATI").unwrap())
            .unwrap();
        let mut buf = [0u8; 16];
        let mut got = Vec::new();
        while !got.ends_with(b">") {
            let n = t.read(&mut buf, Duration::from_secs(5)).unwrap();
            got.extend_from_slice(&buf[..n]);
        }
        assert_eq!(got, b"OK\r\r>");
        assert_eq!(server.join().unwrap(), *b"ATI\r");
        // The peer has closed: a read is an error, not a timeout.
        assert!(t.read(&mut buf, Duration::from_millis(500)).is_err());
    }

    #[test]
    fn tcp_read_with_nothing_sent_is_a_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let mut t = TcpTransport::connect(&addr, Duration::from_secs(5)).unwrap();
        let (_held, _) = listener.accept().unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(t.read(&mut buf, Duration::from_millis(20)).unwrap(), 0);
    }
}
