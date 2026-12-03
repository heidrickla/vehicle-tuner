//! A transport through the console-bridge relay: this end attaches as a CLI client to a named
//! phone session, and the phone app carries the bytes to the adapter over Bluetooth.
//!
//! The frame format is console-bridge's `console-proto` crate. The link runs on a one-thread
//! tokio runtime owned by the transport; reads and writes stay synchronous for the layers above.
//! Only DATA frames carry adapter bytes, and only from an approved line; LINE and BREAK are
//! never sent. `RelayListener` attaches read-only and has no write at all. Both queues between
//! the link and its user are bounded: inbound DATA by bytes, counted when dropped, and outbound
//! frames by number.

use crate::guard::Approved;
use crate::queue::{Bounded, Dropped};
use crate::transport::Transport;
use console_proto::{
    Attach, Attached, ErrorMsg, Frame, FrameError, Hello, Welcome, read_frame, ty, write_frame,
};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{Receiver, Sender, WeakSender, channel};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy)]
pub struct RelayOptions {
    /// Send PING after this long without sending (the relay closes a link silent for 45 s).
    pub ping_idle: Duration,
    /// Connect, HELLO and ATTACH each wait this long.
    pub handshake: Duration,
    /// Inbound DATA held for a reader that has fallen behind; more is dropped and counted.
    pub inbound_bytes: usize,
    /// Outbound frames waiting for the socket; a write past this fails.
    pub outbound_frames: usize,
}

impl Default for RelayOptions {
    fn default() -> Self {
        RelayOptions {
            ping_idle: Duration::from_secs(15),
            handshake: Duration::from_secs(10),
            inbound_bytes: 4 << 20,
            outbound_frames: 64,
        }
    }
}

enum Inbound {
    Data(Vec<u8>),
    Error(ErrorMsg),
    Closed(String),
}

/// One attachment to a phone session: the runtime, the outgoing frame queue and the inbound
/// byte stream. Dropping it sends DETACH.
struct Attachment {
    runtime: Option<Runtime>,
    out: Option<Sender<Frame>>,
    writer: Option<JoinHandle<()>>,
    /// The task that fills `inbound`; taken when it is stopped.
    reader: Option<JoinHandle<()>>,
    inbound: Arc<Bounded<Inbound>>,
    pending: Vec<u8>,
    addr: String,
    session: String,
}

/// The writing end: attached as the session's one writer, so the adapter's replies come back here.
pub struct RelayTransport {
    link: Attachment,
}

/// A read-only attachment, for a session that only sends, such as the phone's sensor stream. It
/// has no write method, so nothing reaches the phone through it.
pub struct RelayListener {
    link: Attachment,
}

/// `~/.console-bridge/cli-token`, where swcon keeps the CLI token.
pub fn default_token_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".console-bridge").join("cli-token"))
}

/// Reads the CLI token. Errors name the path, never the contents.
pub fn read_token(path: &Path) -> io::Result<String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("cannot read the CLI token at {}: {e}", path.display()),
        )
    })?;
    let token = text.trim();
    if token.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the CLI token file {} is empty", path.display()),
        ));
    }
    Ok(token.to_string())
}

impl Attachment {
    fn open(
        addr: &str,
        session: &str,
        token: &str,
        write: bool,
        options: RelayOptions,
    ) -> io::Result<Attachment> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let (rd, wr, attached) =
            runtime.block_on(handshake(addr, session, token, write, options))?;
        let (out_tx, out_rx) = channel(options.outbound_frames.max(1));
        let inbound = Arc::new(Bounded::new(options.inbound_bytes));
        let reader = runtime.spawn(reader(rd, inbound.clone(), out_tx.downgrade()));
        let writer = runtime.spawn(writer(wr, out_rx, inbound.clone(), options.ping_idle));
        Ok(Attachment {
            runtime: Some(runtime),
            out: Some(out_tx),
            writer: Some(writer),
            reader: Some(reader),
            inbound,
            pending: Vec::new(),
            addr: addr.to_string(),
            session: attached,
        })
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let deadline = Instant::now() + timeout;
        while self.pending.is_empty() {
            let wait = deadline.saturating_duration_since(Instant::now());
            match self.inbound.pop(wait) {
                Some(Inbound::Data(d)) => self.pending = d,
                Some(Inbound::Error(e)) => return Err(relay_error(&e)),
                Some(Inbound::Closed(why)) => {
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        format!("relay link closed: {why}"),
                    ));
                }
                None => return Ok(0),
            }
        }
        let n = self.pending.len().min(buf.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }

    fn describe(&self) -> String {
        format!("relay:{}/{}", self.addr, self.session)
    }

    /// Ends the reader task and waits until it has, so nothing more is queued or dropped.
    fn quiesce(&mut self) {
        if let (Some(rt), Some(r)) = (self.runtime.as_ref(), self.reader.take()) {
            r.abort();
            let _ = rt.block_on(r);
        }
    }

    fn send(&self, f: Frame) -> io::Result<()> {
        use tokio::sync::mpsc::error::TrySendError;
        match self.out.as_ref().ok_or_else(closed)?.try_send(f) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "the relay is not taking frames: its send queue is full",
            )),
            Err(TrySendError::Closed(_)) => Err(closed()),
        }
    }
}

impl Drop for Attachment {
    fn drop(&mut self) {
        // DETACH, then close the queue so the writer flushes and ends before the runtime goes.
        let _ = self.send(Frame::empty(ty::DETACH));
        self.out = None;
        if let (Some(rt), Some(w)) = (self.runtime.take(), self.writer.take()) {
            let _ = rt.block_on(async { tokio::time::timeout(Duration::from_secs(2), w).await });
            rt.shutdown_timeout(Duration::from_millis(200));
        }
    }
}

impl RelayTransport {
    /// Connects to the relay's CLI port and attaches to `session` (id or name) as its writer.
    pub fn connect(
        addr: &str,
        session: &str,
        token: &str,
        options: RelayOptions,
    ) -> io::Result<RelayTransport> {
        Attachment::open(addr, session, token, true, options).map(|link| RelayTransport { link })
    }
}

impl Transport for RelayTransport {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        for f in console_proto::data_frames(line.as_bytes()) {
            self.link.send(f)?;
        }
        Ok(())
    }

    /// Adapter output with a gap in it cannot be framed, so a drop is an error here.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let lost = self.link.inbound.take_dropped();
        if lost.any() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "the relay's inbound queue was full: {} bytes of adapter output dropped",
                    lost.bytes
                ),
            ));
        }
        self.link.read(buf, timeout)
    }

    fn describe(&self) -> String {
        self.link.describe()
    }
}

impl RelayListener {
    /// Connects to the relay's CLI port and attaches to `session` read-only, without the ring replay.
    pub fn connect(
        addr: &str,
        session: &str,
        token: &str,
        options: RelayOptions,
    ) -> io::Result<RelayListener> {
        Attachment::open(addr, session, token, false, options).map(|link| RelayListener { link })
    }

    /// The session's bytes as they arrive; `Ok(0)` is a timeout and a closed link is an error.
    pub fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        self.link.read(buf, timeout)
    }

    pub fn describe(&self) -> String {
        self.link.describe()
    }

    /// DATA dropped because the reader fell behind, since the last call.
    pub fn take_dropped(&mut self) -> Dropped {
        self.link.inbound.take_dropped()
    }

    /// Stops taking DATA from the relay: what is queued can still be read, and no drop arises
    /// after this, so the next `take_dropped` is the last count. The link stays attached until
    /// the listener is dropped.
    pub fn quiesce(&mut self) {
        self.link.quiesce()
    }
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "relay link closed")
}

fn frame_error(e: FrameError) -> io::Error {
    match e {
        FrameError::Io(e) => e,
        other => io::Error::new(io::ErrorKind::InvalidData, other.to_string()),
    }
}

/// The relay's ERROR frame as an I/O error; the relay never puts a token in one.
fn relay_error(e: &ErrorMsg) -> io::Error {
    let kind = match e.code.as_str() {
        console_proto::code::AUTH => io::ErrorKind::PermissionDenied,
        console_proto::code::NO_SESSION => io::ErrorKind::NotFound,
        console_proto::code::WRITER_BUSY => io::ErrorKind::ResourceBusy,
        console_proto::code::PHONE_GONE => io::ErrorKind::ConnectionAborted,
        _ => io::ErrorKind::Other,
    };
    io::Error::new(kind, format!("relay {}: {}", e.code, e.message))
}

async fn next_frame(rd: &mut OwnedReadHalf, limit: Duration, what: &str) -> io::Result<Frame> {
    tokio::time::timeout(limit, read_frame(rd))
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                format!("the relay did not answer {what}"),
            )
        })?
        .map_err(frame_error)
}

async fn send(wr: &mut OwnedWriteHalf, f: &Frame) -> io::Result<()> {
    write_frame(wr, f).await.map_err(frame_error)
}

async fn handshake(
    addr: &str,
    session: &str,
    token: &str,
    write: bool,
    options: RelayOptions,
) -> io::Result<(OwnedReadHalf, OwnedWriteHalf, String)> {
    let stream = tokio::time::timeout(options.handshake, TcpStream::connect(addr))
        .await
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                format!("connecting to {addr} timed out"),
            )
        })??;
    stream.set_nodelay(true)?;
    let (mut rd, mut wr) = stream.into_split();
    let hello = Hello {
        role: "cli".into(),
        token: token.into(),
        client: Some(format!("vt-link {}", env!("CARGO_PKG_VERSION"))),
        ..Default::default()
    };
    send(&mut wr, &Frame::json(ty::HELLO, &hello)).await?;
    let first = next_frame(&mut rd, options.handshake, "HELLO").await?;
    match first.ty {
        ty::WELCOME => {
            let _: Welcome = first.parse().map_err(frame_error)?;
        }
        ty::ERROR => return Err(relay_error(&first.parse().map_err(frame_error)?)),
        t => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("expected WELCOME, got frame type 0x{t:02x}"),
            ));
        }
    }
    let attach = Attach {
        session: session.into(),
        write,
        replay: false,
    };
    send(&mut wr, &Frame::json(ty::ATTACH, &attach)).await?;
    loop {
        let f = next_frame(&mut rd, options.handshake, "ATTACH").await?;
        match f.ty {
            ty::ATTACHED => {
                let a: Attached = f.parse().map_err(frame_error)?;
                if write && !a.write {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("attached to {} without write", a.session),
                    ));
                }
                return Ok((rd, wr, a.session));
            }
            ty::ERROR => return Err(relay_error(&f.parse().map_err(frame_error)?)),
            ty::PING => send(&mut wr, &Frame::empty(ty::PONG)).await?,
            _ => {}
        }
    }
}

async fn reader(mut rd: OwnedReadHalf, inbound: Arc<Bounded<Inbound>>, out: WeakSender<Frame>) {
    loop {
        match read_frame(&mut rd).await {
            Ok(f) => match f.ty {
                ty::DATA => {
                    let n = f.payload.len();
                    inbound.push(Inbound::Data(f.payload), n);
                }
                ty::ERROR => {
                    inbound.push_last(Inbound::Error(f.parse().unwrap_or_else(|e| ErrorMsg {
                        code: console_proto::code::BAD_FRAME.into(),
                        message: e.to_string(),
                    })))
                }
                ty::PING => {
                    // Weak, so dropping the transport closes the writer's queue. A PONG that
                    // finds the queue full is not queued: the writer is stuck already.
                    if let Some(out) = out.upgrade() {
                        let _ = out.try_send(Frame::empty(ty::PONG));
                    }
                }
                // STATUS, PONG and replayed metadata carry nothing for the byte stream.
                _ => {}
            },
            Err(e) => {
                inbound.push_last(Inbound::Closed(e.to_string()));
                return;
            }
        }
    }
}

async fn writer(
    mut wr: OwnedWriteHalf,
    mut queue: Receiver<Frame>,
    inbound: Arc<Bounded<Inbound>>,
    ping_idle: Duration,
) {
    loop {
        let frame = tokio::select! {
            f = queue.recv() => match f {
                Some(f) => f,
                None => return,
            },
            _ = tokio::time::sleep(ping_idle) => Frame::empty(ty::PING),
        };
        if let Err(e) = write_frame(&mut wr, &frame).await {
            inbound.push_last(Inbound::Closed(e.to_string()));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_files_are_trimmed_and_errors_name_only_the_path() {
        let dir = std::env::temp_dir().join(format!("vt-link-token-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("cli-token");
        std::fs::write(&p, "abc123\n").unwrap();
        assert_eq!(read_token(&p).unwrap(), "abc123");
        std::fs::write(&p, " \n").unwrap();
        let e = read_token(&p).unwrap_err();
        assert!(e.to_string().contains("is empty"));
        std::fs::remove_file(&p).unwrap();
        let e = read_token(&p).unwrap_err();
        assert!(e.to_string().contains("cannot read the CLI token at"));
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn relay_errors_map_to_kinds() {
        let e = |code: &str| ErrorMsg {
            code: code.into(),
            message: "m".into(),
        };
        assert_eq!(
            relay_error(&e("auth")).kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            relay_error(&e("no_session")).kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(
            relay_error(&e("writer_busy")).kind(),
            io::ErrorKind::ResourceBusy
        );
        assert_eq!(
            relay_error(&e("phone_gone")).kind(),
            io::ErrorKind::ConnectionAborted
        );
        assert_eq!(relay_error(&e("paused")).to_string(), "relay paused: m");
    }
}
