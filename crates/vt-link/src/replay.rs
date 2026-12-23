//! Recorded sessions: the recording format, the recorder and the replay transport.
//!
//! A recording is JSON Lines, one chunk per line: `{"ms":12,"tx":"ATZ\r"}` for bytes the host
//! wrote, `{"ms":40,"rx":"OK\r\r>"}` for bytes the adapter sent, `tx_hex`/`rx_hex` for chunks
//! that are not UTF-8. `ms` is optional; blank lines and lines starting with `#` are comments.

use crate::guard::Approved;
use crate::transport::Transport;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Write};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Host to adapter.
    Tx,
    /// Adapter to host.
    Rx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub ms: Option<u64>,
    pub dir: Direction,
    pub bytes: Vec<u8>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Record {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tx: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rx: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tx_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rx_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    Parse {
        line: usize,
        message: String,
    },
    /// The host sent something other than what the recording holds at this point.
    Diverged {
        event: usize,
        message: String,
    },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayError::Parse { line, message } => write!(f, "recording line {line}: {message}"),
            ReplayError::Diverged { event, message } => {
                write!(f, "replay diverged at event {event}: {message}")
            }
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<ReplayError> for io::Error {
    fn from(e: ReplayError) -> io::Error {
        io::Error::other(e.to_string())
    }
}

pub fn parse_recording(text: &str) -> Result<Vec<Event>, ReplayError> {
    let mut events = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let err = |message: String| ReplayError::Parse {
            line: i + 1,
            message,
        };
        let r: Record = serde_json::from_str(line).map_err(|e| err(e.to_string()))?;
        let mut found = Vec::new();
        if let Some(t) = r.tx {
            found.push((Direction::Tx, t.into_bytes()));
        }
        if let Some(t) = r.rx {
            found.push((Direction::Rx, t.into_bytes()));
        }
        if let Some(h) = r.tx_hex {
            found.push((
                Direction::Tx,
                from_hex(&h).ok_or_else(|| err("bad tx_hex".into()))?,
            ));
        }
        if let Some(h) = r.rx_hex {
            found.push((
                Direction::Rx,
                from_hex(&h).ok_or_else(|| err("bad rx_hex".into()))?,
            ));
        }
        let [(dir, bytes)]: [(Direction, Vec<u8>); 1] = found
            .try_into()
            .map_err(|_| err("each line holds exactly one of tx, rx, tx_hex, rx_hex".into()))?;
        events.push(Event {
            ms: r.ms,
            dir,
            bytes,
        });
    }
    Ok(events)
}

/// One recording line for an event.
pub fn encode_event(e: &Event) -> String {
    let mut r = Record {
        ms: e.ms,
        ..Record::default()
    };
    let text = String::from_utf8(e.bytes.clone()).ok();
    match (e.dir, text) {
        (Direction::Tx, Some(t)) => r.tx = Some(t),
        (Direction::Rx, Some(t)) => r.rx = Some(t),
        (Direction::Tx, None) => r.tx_hex = Some(to_hex(&e.bytes)),
        (Direction::Rx, None) => r.rx_hex = Some(to_hex(&e.bytes)),
    }
    // A struct of strings and integers always serialises.
    serde_json::to_string(&r).unwrap_or_default()
}

/// A recording as a scripted device: it checks what the host writes and says what to send back.
/// It holds no transport, so it cannot reach an adapter; the fake relay uses it as its phone.
#[derive(Debug, Clone)]
pub struct ReplayScript {
    events: Vec<Event>,
    next: usize,
    matched: usize,
}

impl ReplayScript {
    pub fn new(events: Vec<Event>) -> ReplayScript {
        ReplayScript {
            events,
            next: 0,
            matched: 0,
        }
    }

    pub fn from_text(text: &str) -> Result<ReplayScript, ReplayError> {
        Ok(ReplayScript::new(parse_recording(text)?))
    }

    /// Device chunks due now: the recorded adapter output up to the host's next write.
    pub fn due(&mut self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        while self.matched == 0
            && let Some(e) = self.events.get(self.next)
            && e.dir == Direction::Rx
        {
            out.push(e.bytes.clone());
            self.next += 1;
        }
        out
    }

    /// Checks bytes the host wrote against the recording and returns the device chunks they release.
    pub fn host_wrote(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, ReplayError> {
        let mut out = Vec::new();
        for (k, &b) in bytes.iter().enumerate() {
            let event = self.next;
            let Some(e) = self.events.get(event) else {
                return Err(ReplayError::Diverged {
                    event,
                    message: format!(
                        "the host sent {:?} after the recording ended",
                        String::from_utf8_lossy(&bytes[k..])
                    ),
                });
            };
            if e.dir == Direction::Rx {
                return Err(ReplayError::Diverged {
                    event,
                    message: format!(
                        "the host sent {:?} where the recording has the adapter sending {:?}",
                        String::from_utf8_lossy(&bytes[k..]),
                        String::from_utf8_lossy(&e.bytes)
                    ),
                });
            }
            if e.bytes.get(self.matched) != Some(&b) {
                return Err(ReplayError::Diverged {
                    event,
                    message: format!(
                        "the host sent {:?}, the recording holds {:?}",
                        String::from_utf8_lossy(bytes),
                        String::from_utf8_lossy(&e.bytes)
                    ),
                });
            }
            self.matched += 1;
            if self.matched == e.bytes.len() {
                self.next += 1;
                self.matched = 0;
                out.extend(self.due());
            }
        }
        Ok(out)
    }

    /// Every event was played.
    pub fn finished(&self) -> bool {
        self.next == self.events.len()
    }

    /// The index of the next event to play.
    pub fn position(&self) -> usize {
        self.next
    }
}

/// Plays a recording back as the adapter. Reads with nothing due wait out their timeout,
/// as a real adapter that has nothing to say would.
#[derive(Debug)]
pub struct ReplayTransport {
    script: ReplayScript,
    queue: VecDeque<Vec<u8>>,
    name: String,
}

impl ReplayTransport {
    pub fn new(script: ReplayScript, name: &str) -> ReplayTransport {
        let mut t = ReplayTransport {
            script,
            queue: VecDeque::new(),
            name: name.to_string(),
        };
        t.queue.extend(t.script.due());
        t
    }

    pub fn from_file(path: &std::path::Path) -> io::Result<ReplayTransport> {
        let text = std::fs::read_to_string(path)?;
        let script = ReplayScript::from_text(&text)?;
        Ok(ReplayTransport::new(script, &path.display().to_string()))
    }

    /// Every recorded event was played and read.
    pub fn finished(&self) -> bool {
        self.script.finished() && self.queue.is_empty()
    }

    pub fn position(&self) -> usize {
        self.script.position()
    }
}

impl Transport for ReplayTransport {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        if let Some(unread) = self.queue.front() {
            return Err(ReplayError::Diverged {
                event: self.script.position(),
                message: format!(
                    "the host sent {:?} with adapter output {:?} unread",
                    line.text(),
                    String::from_utf8_lossy(unread)
                ),
            }
            .into());
        }
        let due = self.script.host_wrote(line.as_bytes())?;
        self.queue.extend(due);
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let Some(front) = self.queue.front_mut() else {
            std::thread::sleep(timeout);
            return Ok(0);
        };
        let n = front.len().min(buf.len());
        buf[..n].copy_from_slice(&front[..n]);
        front.drain(..n);
        if front.is_empty() {
            self.queue.pop_front();
        }
        Ok(n)
    }

    fn describe(&self) -> String {
        format!("replay:{}", self.name)
    }
}

/// Wraps a transport and writes every chunk in both directions to a recording.
pub struct Recorder<T: Transport> {
    inner: T,
    out: Box<dyn Write>,
    start: Instant,
}

impl<T: Transport> Recorder<T> {
    pub fn new(inner: T, out: Box<dyn Write>) -> Recorder<T> {
        Recorder {
            inner,
            out,
            start: Instant::now(),
        }
    }

    pub fn into_inner(self) -> T {
        self.inner
    }

    fn log(&mut self, dir: Direction, bytes: &[u8]) -> io::Result<()> {
        let e = Event {
            ms: Some(self.start.elapsed().as_millis() as u64),
            dir,
            bytes: bytes.to_vec(),
        };
        // Flushed per chunk: the recording is the backup and must survive a dropped link.
        writeln!(self.out, "{}", encode_event(&e))?;
        self.out.flush()
    }
}

impl<T: Transport> Transport for Recorder<T> {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        self.log(Direction::Tx, line.as_bytes())?;
        self.inner.write(line)
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let n = self.inner.read(buf, timeout)?;
        if n > 0 {
            self.log(Direction::Rx, &buf[..n])?;
        }
        Ok(n)
    }

    fn describe(&self) -> String {
        self.inner.describe()
    }

    fn simulated(&self) -> bool {
        self.inner.simulated()
    }
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard::ReadOnlyGuard;
    use std::sync::{Arc, Mutex};

    const SCRIPT: &str = "# banner first\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n\n{\"tx\":\"ATI\\r\"}\n{\"rx\":\"ELM327 \"}\n{\"ms\":5,\"rx\":\"v1.4b\\r\\r>\"}\n";

    fn approve(line: &str) -> Approved {
        ReadOnlyGuard::new().approve(line).unwrap()
    }

    fn read_all(t: &mut ReplayTransport) -> Vec<u8> {
        let mut buf = [0u8; 4];
        let mut got = Vec::new();
        loop {
            let n = t.read(&mut buf, Duration::ZERO).unwrap();
            if n == 0 {
                return got;
            }
            got.extend_from_slice(&buf[..n]);
        }
    }

    #[test]
    fn plays_banner_then_replies_in_order() {
        let mut t = ReplayTransport::new(ReplayScript::from_text(SCRIPT).unwrap(), "s");
        assert_eq!(read_all(&mut t), b"ELM327 v1.4b\r\r>");
        t.write(&approve("ATI")).unwrap();
        assert_eq!(read_all(&mut t), b"ELM327 v1.4b\r\r>");
        assert!(t.finished());
    }

    #[test]
    fn a_different_write_diverges() {
        let mut t = ReplayTransport::new(ReplayScript::from_text(SCRIPT).unwrap(), "s");
        read_all(&mut t);
        let e = t.write(&approve("STI")).unwrap_err();
        assert!(e.to_string().contains("diverged at event 1"), "{e}");
    }

    #[test]
    fn writing_with_output_unread_diverges() {
        let mut t = ReplayTransport::new(ReplayScript::from_text(SCRIPT).unwrap(), "s");
        assert!(t.write(&approve("ATI")).is_err());
    }

    #[test]
    fn writing_past_the_end_diverges() {
        let mut s = ReplayScript::from_text("{\"tx\":\"ATI\\r\"}").unwrap();
        assert!(s.host_wrote(b"ATI\r").unwrap().is_empty());
        assert!(s.finished());
        assert!(s.host_wrote(b"STI\r").is_err());
    }

    #[test]
    fn split_writes_match_one_event() {
        let mut s = ReplayScript::from_text("{\"tx\":\"ATI\\r\"}\n{\"rx\":\"x>\"}").unwrap();
        assert!(s.host_wrote(b"AT").unwrap().is_empty());
        assert_eq!(s.host_wrote(b"I\r").unwrap(), vec![b"x>".to_vec()]);
    }

    #[test]
    fn bad_lines_are_reported_with_their_number() {
        let e = parse_recording("{\"tx\":\"a\"}\n{\"tx\":\"a\",\"rx\":\"b\"}").unwrap_err();
        assert!(matches!(e, ReplayError::Parse { line: 2, .. }));
        assert!(parse_recording("{\"rx_hex\":\"ABC\"}").is_err());
        assert!(parse_recording("{\"bogus\":1,\"rx\":\"a\"}").is_err());
    }

    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_recording_replays_to_the_same_bytes() {
        let sink = Shared::default();
        let inner = ReplayTransport::new(ReplayScript::from_text(SCRIPT).unwrap(), "s");
        let mut rec = Recorder::new(inner, Box::new(sink.clone()));
        let mut buf = [0u8; 64];
        while rec.read(&mut buf, Duration::ZERO).unwrap() > 0 {}
        rec.write(&approve("ATI")).unwrap();
        while rec.read(&mut buf, Duration::ZERO).unwrap() > 0 {}
        assert!(rec.into_inner().finished());

        let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        let mut again = ReplayTransport::new(ReplayScript::from_text(&text).unwrap(), "again");
        assert_eq!(read_all(&mut again), b"ELM327 v1.4b\r\r>");
        again.write(&approve("ATI")).unwrap();
        assert_eq!(read_all(&mut again), b"ELM327 v1.4b\r\r>");
        assert!(again.finished());
    }

    #[test]
    fn non_utf8_chunks_round_trip_as_hex() {
        let e = Event {
            ms: None,
            dir: Direction::Rx,
            bytes: vec![0xFF, 0x3E],
        };
        let line = encode_event(&e);
        assert_eq!(line, "{\"rx_hex\":\"FF3E\"}");
        assert_eq!(parse_recording(&line).unwrap(), vec![e]);
    }
}
