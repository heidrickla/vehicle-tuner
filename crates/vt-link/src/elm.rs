//! The STN/ELM command layer: init and identification, protocol selection, targets, requests,
//! passive listening, prompt handling and timeouts. Every line goes through the guard.
//!
//! Framing is ATH1 with ATCAF1 (the FRPM's recommended setting) and ATS0: each received frame
//! prints as three hex digits of 11-bit ID, the PCI byte and the data, and is reassembled here.
//!
//! The prompt is the only boundary between one exchange's answer and the next. Once an exchange
//! ends without it (a timeout or a transport error), whatever arrives next may answer the earlier
//! line, so the link sends nothing more until `init` has drained the line and reset the adapter.
//! Every read keeps at most `BYTES_KEPT` of what comes and counts the rest; an answer longer than
//! that is not parsed, and puts the link out of step the same way.

use crate::guard::{Approved, MAX_REQUEST_BYTES, ReadOnlyGuard, Refusal, WriteGrant};
use crate::isotp::{self, Frame, FrameError, Message};
use crate::replay::to_hex;
use crate::transport::Transport;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::time::{Duration, Instant};

/// Lines the adapter prints in place of data.
pub const ERROR_LINES: &[&str] = &[
    "?",
    "ACT ALERT",
    "BUFFER FULL",
    "BUS BUSY",
    "BUS ERROR",
    "CAN ERROR",
    "DATA ERROR",
    "FB ERROR",
    "FC RX TIMEOUT",
    "LP ALERT",
    "LV RESET",
    "OUT OF MEMORY",
    "STOPPED",
    "UART RX OVERFLOW",
    "UNABLE TO CONNECT",
];

/// Tells the adapter to split a request longer than one frame, which it does not by default.
pub const SPLIT_LONG_REQUESTS: &str = "STCSEGT1";

/// The longest a module's listen keeps its stored lines in the log; the recording keeps all.
pub const LISTEN_LINES_KEPT: usize = 40;

/// What any read of the adapter keeps of its output (an answer, a listen, the drain after a lost
/// prompt); it counts the rest. The longest answer the layer parses, a 4095-byte ISO-TP message,
/// prints as about 11.7 KB of frames.
pub const BYTES_KEPT: usize = 16 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// An adapter command. The adapter answers at once; the wait is for the link, which over the
    /// phone paused for up to 3.5 s about every two minutes (2026-12-23, docs/core.md).
    pub command: Duration,
    /// ATZ, which runs the LED test.
    pub reset: Duration,
    /// A vehicle request: the adapter's own timeout, plus 5 s for an ELM-style response-pending
    /// extension, plus the link's latency.
    pub request: Duration,
    /// After a lost prompt, the line must stay silent this long before the reset goes out.
    pub quiet: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Timeouts {
            command: Duration::from_secs(10),
            reset: Duration::from_secs(10),
            request: Duration::from_secs(10),
            quiet: Duration::from_millis(500),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    /// ATZ: full reboot.
    Full,
    /// ATWS: warm start, no LED test.
    Warm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Target {
    pub request: u16,
    pub response: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterIdentity {
    /// What the adapter printed on reset.
    pub reset_banner: String,
    /// ATI.
    pub elm: Option<String>,
    /// STI: firmware, such as "STN1151 v...". None on a non-STN adapter.
    pub firmware: Option<String>,
    /// STDI: hardware, such as "OBDLink MX ...".
    pub device: Option<String>,
    /// STVR: battery voltage at the connector.
    pub voltage: Option<String>,
}

/// One line sent and everything the adapter printed before its prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub index: usize,
    pub at_ms: u64,
    pub sent: String,
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lines_omitted: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<RequestRecord>,
}

/// A vehicle request within an exchange: where it went and the messages reassembled from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestRecord {
    pub request_id: String,
    pub response_id: String,
    pub request_hex: String,
    pub messages: Vec<MessageRecord>,
    /// "messages", "no-data", "adapter-error" or "frame-error".
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: String,
    pub data_hex: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Messages(Vec<Message>),
    NoData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenResult {
    /// Lines that parsed as frames.
    pub frames: usize,
    /// Lines naming an error, such as `<RX ERROR` at the wrong bit rate.
    pub errors: usize,
}

#[derive(Debug)]
pub enum LinkError {
    Refused {
        line: String,
        refusal: Refusal,
    },
    Io(io::Error),
    /// No prompt before the timeout; the adapter's state is unknown.
    Timeout {
        sent: String,
        received: String,
    },
    /// The adapter printed an error or an answer the layer did not expect.
    Adapter {
        sent: String,
        lines: Vec<String>,
    },
    Frame {
        sent: String,
        error: FrameError,
    },
    NoTarget,
    /// An earlier exchange lost the prompt; nothing is sent until `init` resets the adapter.
    OutOfStep {
        since: String,
    },
    /// The line never went silent after a lost prompt; `start` is the first of what came.
    NeverQuiet {
        bytes: u64,
        start: String,
    },
    /// An answer ran past `BYTES_KEPT` before its prompt; `start` is the part kept.
    TooLong {
        sent: String,
        bytes: u64,
        start: String,
    },
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Refused { line, refusal } => write!(f, "guard refused {line:?}: {refusal}"),
            LinkError::Io(e) => write!(f, "transport: {e}"),
            LinkError::Timeout { sent, received } => {
                write!(f, "no prompt after {sent:?}; received {received:?}")
            }
            LinkError::Adapter { sent, lines } => write!(f, "{sent}: adapter answered {lines:?}"),
            LinkError::Frame { sent, error } => write!(f, "{sent}: {error}"),
            LinkError::NoTarget => write!(f, "request with no target set"),
            LinkError::OutOfStep { since } => write!(
                f,
                "the link lost the adapter's prompt ({since}); nothing is sent until the adapter is reset"
            ),
            LinkError::NeverQuiet { bytes, start } => write!(
                f,
                "the line never went quiet for the reset: {bytes} bytes came, starting {start:?}"
            ),
            LinkError::TooLong { sent, bytes, start } => write!(
                f,
                "{sent:?}: the answer ran to {bytes} bytes, over the {BYTES_KEPT} kept, starting {start:?}"
            ),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<io::Error> for LinkError {
    fn from(e: io::Error) -> Self {
        LinkError::Io(e)
    }
}

pub struct Link<T: Transport> {
    transport: T,
    guard: ReadOnlyGuard,
    log: Vec<Exchange>,
    /// Exchanges already taken by drain_log.
    drained: usize,
    start: Instant,
    carry: Vec<u8>,
    target: Option<Target>,
    /// Why the reply boundary is lost, while it is.
    out_of_step: Option<String>,
    pub timeouts: Timeouts,
}

impl<T: Transport> Link<T> {
    pub fn new(transport: T) -> Link<T> {
        Link {
            transport,
            guard: ReadOnlyGuard::new(),
            log: Vec::new(),
            drained: 0,
            start: Instant::now(),
            carry: Vec::new(),
            target: None,
            out_of_step: None,
            timeouts: Timeouts::default(),
        }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn into_transport(self) -> T {
        self.transport
    }

    /// Every exchange so far, in order.
    pub fn log(&self) -> &[Exchange] {
        &self.log
    }

    /// Takes the exchanges so far, so a long logging run keeps none in memory; indexes carry on.
    pub fn drain_log(&mut self) -> Vec<Exchange> {
        self.drained += self.log.len();
        std::mem::take(&mut self.log)
    }

    pub fn target(&self) -> Option<Target> {
        self.target
    }

    /// Why no exchange can be sent, while the reply boundary is lost.
    pub fn out_of_step(&self) -> Option<&str> {
        self.out_of_step.as_deref()
    }

    /// Resets the adapter and sets the framing the layers above rely on, then identifies it.
    /// A link out of step is drained first, and is in step again only when the reset's own
    /// banner comes back. A listen cut short, or an STMA or interrupt whose write failed, leaves
    /// the adapter maybe monitoring, so that is ended with the guard's interrupt before the drain.
    pub fn init(&mut self, reset: Reset) -> Result<AdapterIdentity, LinkError> {
        let line = match reset {
            Reset::Full => "ATZ",
            Reset::Warm => "ATWS",
        };
        if self.out_of_step.is_some() {
            if self.guard.monitoring() {
                self.interrupt()?;
            }
            self.drain_stale()?;
        }
        let lines = self.send_line(line, self.timeouts.reset)?;
        if !lines.iter().any(|l| l.contains("ELM327")) {
            return Err(self.lose(LinkError::Adapter {
                sent: line.into(),
                lines,
            }));
        }
        self.out_of_step = None;
        let banner = lines.join(" ");
        self.target = None;
        for c in ["ATE0", "ATL0", "ATS0", "ATH1", "ATCAF1", "ATCFC1"] {
            self.expect_ok(c)?;
        }
        Ok(AdapterIdentity {
            reset_banner: banner,
            elm: self.query("ATI")?,
            firmware: self.query("STI")?,
            device: self.query("STDI")?,
            voltage: self.query("STVR")?,
        })
    }

    /// Selects an STN protocol preset and bit rate. STP is not saved to the adapter's memory,
    /// and it clears the CAN filters, so the next request sets its target again.
    pub fn select_protocol(&mut self, preset: u8, baud: u32) -> Result<(), LinkError> {
        self.target = None;
        self.expect_ok(&format!("STP{preset}"))?;
        self.expect_ok(&format!("STPBR{baud}"))
    }

    /// The adapter's own account of the protocol: actual bit rate (STPBRR) and preset name (STPRS).
    pub fn protocol_readback(&mut self) -> Result<(Option<String>, Option<String>), LinkError> {
        Ok((self.query("STPBRR")?, self.query("STPRS")?))
    }

    /// STPTO: how long the adapter waits for a vehicle's first response frame.
    pub fn set_vehicle_timeout(&mut self, ms: u32) -> Result<(), LinkError> {
        self.expect_ok(&format!("STPTO{ms}"))
    }

    /// Header, receive filter and one flow-control pair, so any response offset works.
    pub fn set_target(&mut self, t: Target) -> Result<(), LinkError> {
        if self.target == Some(t) {
            return Ok(());
        }
        self.target = None;
        self.expect_ok(&format!("ATSH{:03X}", t.request))?;
        self.expect_ok(&format!("ATCRA{:03X}", t.response))?;
        self.expect_ok("STCFCPC")?;
        self.expect_ok(&format!("STCFCPA{:03X},{:03X}", t.request, t.response))?;
        self.target = Some(t);
        Ok(())
    }

    /// Sends request bytes to the current target and reassembles what came back.
    pub fn request(&mut self, payload: &[u8]) -> Result<Reply, LinkError> {
        self.vehicle_request(payload, |link, hex| link.approve(hex))
    }

    /// What `request_write` may change, until the next reset; None for nothing.
    pub fn grant_writes(&mut self, grant: Option<WriteGrant>) {
        self.guard.grant(grant);
    }

    /// Sends an as-built write to the current target. The guard holds it against the grant, and
    /// the VIN and block this link read itself. One longer than a frame goes out as a first
    /// frame, the module's flow control, then consecutive frames; the adapter does that itself
    /// once told to (STCSEGT1), which it is before each one and only when the write may go.
    pub fn request_write(&mut self, payload: &[u8]) -> Result<Reply, LinkError> {
        self.target.ok_or(LinkError::NoTarget)?;
        self.in_step()?;
        let refused = |refusal| LinkError::Refused {
            line: to_hex(payload),
            refusal,
        };
        if payload.len() > MAX_REQUEST_BYTES {
            self.guard.check_write(payload).map_err(refused)?;
            self.expect_ok(SPLIT_LONG_REQUESTS)?;
        }
        self.vehicle_request(payload, |link, _| {
            link.guard.approve_write(payload).map_err(refused)
        })
    }

    fn vehicle_request(
        &mut self,
        payload: &[u8],
        approve: impl FnOnce(&mut Self, &str) -> Result<Approved, LinkError>,
    ) -> Result<Reply, LinkError> {
        let t = self.target.ok_or(LinkError::NoTarget)?;
        let hex = to_hex(payload);
        self.in_step()?;
        let approved = approve(self, &hex)?;
        self.guard.asking(payload);
        let lines = self.send_approved(&approved, self.timeouts.request)?;
        let mut record = RequestRecord {
            request_id: format!("{:03X}", t.request),
            response_id: format!("{:03X}", t.response),
            request_hex: hex.clone(),
            messages: Vec::new(),
            status: String::new(),
        };
        let long = payload.len() > MAX_REQUEST_BYTES;
        let result = classify(&hex, u32::from(t.response), long, &lines);
        record.status = match &result {
            Ok(Reply::Messages(m)) => {
                for m in m {
                    self.guard.answered(payload, &m.data);
                }
                record.messages = m
                    .iter()
                    .map(|m| MessageRecord {
                        id: format!("{:03X}", m.id),
                        data_hex: to_hex(&m.data),
                    })
                    .collect();
                "messages"
            }
            Ok(Reply::NoData) => "no-data",
            Err(LinkError::Frame { .. }) => "frame-error",
            Err(_) => "adapter-error",
        }
        .into();
        if let Some(last) = self.log.last_mut() {
            last.request = Some(record);
        }
        result
    }

    /// Listens without transmitting: receive-only mode (no CAN acknowledgements), monitor all,
    /// then the interrupt. Safe on a bus whose bit rate is not yet known. Auto formatting is off
    /// meanwhile: with it on, the adapter marks every broadcast frame that is not ISO-TP with
    /// `<DATA ERROR`, which would read as a wrong bit rate.
    pub fn listen(&mut self, duration: Duration) -> Result<ListenResult, LinkError> {
        self.expect_ok("ATCAF0")?;
        self.expect_ok("STCMM0")?;
        let approved = self.approve("STMA")?;
        let at_ms = self.elapsed_ms();
        self.write(&approved)?;
        // Frames are counted as they come and only the first lines kept, however long it runs.
        let mut heard = Heard::new("STMA");
        let deadline = Instant::now() + duration;
        if self.read_to_prompt(deadline, &mut |b| heard.feed(b))? {
            self.guard.monitoring_ended();
        } else {
            self.interrupt()?;
            let deadline = Instant::now() + self.timeouts.command;
            if !self.read_to_prompt(deadline, &mut |b| heard.feed(b))? {
                return Err(self.lose(LinkError::Timeout {
                    sent: "STMA".into(),
                    received: heard.kept.join("\r"),
                }));
            }
        }
        heard.end_line();
        self.target = None;
        self.push_log(Exchange {
            index: 0,
            at_ms,
            sent: "STMA".into(),
            lines_omitted: heard.lines - heard.kept.len(),
            lines: heard.kept,
            request: None,
        });
        self.expect_ok("ATCAF1")?;
        Ok(ListenResult {
            frames: heard.frames,
            errors: heard.errors,
        })
    }

    /// Sends one line and returns the lines before the prompt, echo and blank lines removed.
    pub fn exchange(&mut self, line: &str, timeout: Duration) -> Result<Vec<String>, LinkError> {
        self.in_step()?;
        self.send_line(line, timeout)
    }

    fn in_step(&self) -> Result<(), LinkError> {
        match &self.out_of_step {
            Some(since) => Err(LinkError::OutOfStep {
                since: since.clone(),
            }),
            None => Ok(()),
        }
    }

    /// An exchange whether or not the link is in step: only `init`'s reset sends one out of step.
    fn send_line(&mut self, line: &str, timeout: Duration) -> Result<Vec<String>, LinkError> {
        let approved = self.approve(line)?;
        self.send_approved(&approved, timeout)
    }

    fn send_approved(
        &mut self,
        approved: &Approved,
        timeout: Duration,
    ) -> Result<Vec<String>, LinkError> {
        let at_ms = self.elapsed_ms();
        self.write(approved)?;
        let text = self.read_until_prompt(timeout, approved.text())?;
        let lines = split_lines(&text, approved.text());
        self.push_log(Exchange {
            index: 0,
            at_ms,
            sent: approved.text().to_string(),
            lines: lines.clone(),
            lines_omitted: 0,
            request: None,
        });
        Ok(lines)
    }

    /// An adapter command that must answer OK.
    pub fn expect_ok(&mut self, line: &str) -> Result<(), LinkError> {
        let lines = self.exchange(line, self.timeouts.command)?;
        if lines.last().map(String::as_str) == Some("OK") {
            Ok(())
        } else {
            Err(LinkError::Adapter {
                sent: line.to_string(),
                lines,
            })
        }
    }

    /// An adapter query; `None` when the adapter does not know the command.
    pub fn query(&mut self, line: &str) -> Result<Option<String>, LinkError> {
        let lines = self.exchange(line, self.timeouts.command)?;
        if lines.is_empty() || lines.iter().any(|l| l == "?") {
            return Ok(None);
        }
        Ok(Some(lines.join(" ")))
    }

    fn approve(&mut self, line: &str) -> Result<Approved, LinkError> {
        self.guard
            .approve(line)
            .map_err(|refusal| LinkError::Refused {
                line: line.to_string(),
                refusal,
            })
    }

    /// Ends monitoring with the one space the guard approves only while it is on.
    fn interrupt(&mut self) -> Result<(), LinkError> {
        let stop = self
            .guard
            .approve_interrupt()
            .map_err(|refusal| LinkError::Refused {
                line: " ".into(),
                refusal,
            })?;
        self.write(&stop)
    }

    /// Marks the reply boundary lost, unless it already was, and passes the error on.
    fn lose(&mut self, e: LinkError) -> LinkError {
        if self.out_of_step.is_none() {
            self.out_of_step = Some(e.to_string());
        }
        e
    }

    /// A write that fails part way may have reached the adapter, so it loses the boundary too,
    /// and what the line would have widened in the guard stays narrow.
    fn write(&mut self, line: &Approved) -> Result<(), LinkError> {
        match self.transport.write(line) {
            Ok(()) => {
                self.guard.delivered(line);
                Ok(())
            }
            Err(e) => Err(self.lose(LinkError::Io(e))),
        }
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, LinkError> {
        self.transport
            .read(buf, timeout)
            .map_err(|e| self.lose(LinkError::Io(e)))
    }

    /// Reads and discards until the line has been silent for the quiet time, so a late answer
    /// to the line that lost its prompt cannot be taken for the reset's. Gives up, still out of
    /// step, if no silence comes within a request timeout plus the quiet time. Like every read it
    /// keeps only `BYTES_KEPT` and counts the rest, so a line that never goes quiet costs no
    /// more memory than one that does.
    fn drain_stale(&mut self) -> Result<(), LinkError> {
        let at_ms = self.elapsed_ms();
        let deadline = Instant::now() + self.timeouts.request + self.timeouts.quiet;
        let mut stale = Kept::default();
        stale.feed(&std::mem::take(&mut self.carry));
        let mut buf = [0u8; 1024];
        let mut quiet_until = Instant::now() + self.timeouts.quiet;
        loop {
            let now = Instant::now();
            if now >= quiet_until {
                break;
            }
            if now >= deadline {
                return Err(LinkError::NeverQuiet {
                    bytes: stale.bytes,
                    start: stale.text(),
                });
            }
            let n = self.read(&mut buf, (quiet_until.min(deadline)) - now)?;
            if n > 0 {
                stale.feed(&buf[..n]);
                quiet_until = Instant::now() + self.timeouts.quiet;
            }
        }
        // Kept in the log, so a snapshot shows what was thrown away.
        let mut lines = split_lines(&stale.text().replace('>', "\r"), "");
        if let Some(more) = stale.not_kept() {
            lines.push(format!("({more} more bytes not kept)"));
        }
        self.push_log(Exchange {
            index: 0,
            at_ms,
            sent: String::new(),
            lines,
            lines_omitted: 0,
            request: None,
        });
        Ok(())
    }

    fn push_log(&mut self, mut e: Exchange) {
        e.index = self.drained + self.log.len();
        self.log.push(e);
    }

    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Reads until the prompt or the deadline, handing what comes before the prompt to `take`
    /// chunk by chunk; true when the prompt came. Bytes after it are kept for the next exchange,
    /// so the carry is never more than one read.
    fn read_to_prompt(
        &mut self,
        deadline: Instant,
        take: &mut impl FnMut(&[u8]),
    ) -> Result<bool, LinkError> {
        let mut chunk = std::mem::take(&mut self.carry);
        let mut buf = [0u8; 1024];
        loop {
            if let Some(pos) = chunk.iter().position(|&b| b == b'>') {
                take(&chunk[..pos]);
                self.carry = chunk.split_off(pos + 1);
                return Ok(true);
            }
            take(&chunk);
            let now = Instant::now();
            if now >= deadline {
                return Ok(false);
            }
            let n = self.read(&mut buf, deadline - now)?;
            chunk = buf[..n].to_vec();
        }
    }

    /// Reads one answer to its prompt. One that runs past `BYTES_KEPT` is not parsed: it says
    /// the adapter is not answering the line sent, so it loses the boundary like a timeout.
    fn read_until_prompt(&mut self, timeout: Duration, sent: &str) -> Result<String, LinkError> {
        let mut answer = Kept::default();
        let prompt = self.read_to_prompt(Instant::now() + timeout, &mut |b| answer.feed(b))?;
        if !prompt {
            let mut received = answer.text();
            if let Some(more) = answer.not_kept() {
                received.push_str(&format!(" ({more} more bytes not kept)"));
            }
            return Err(self.lose(LinkError::Timeout {
                sent: sent.to_string(),
                received,
            }));
        }
        if answer.not_kept().is_some() {
            return Err(self.lose(LinkError::TooLong {
                sent: sent.to_string(),
                bytes: answer.bytes,
                start: answer.text(),
            }));
        }
        Ok(answer.text())
    }
}

/// The first `BYTES_KEPT` bytes of what a read brought, and the count of all of them.
#[derive(Debug, Default)]
struct Kept {
    kept: Vec<u8>,
    bytes: u64,
}

impl Kept {
    fn feed(&mut self, chunk: &[u8]) {
        self.bytes += chunk.len() as u64;
        let room = BYTES_KEPT - self.kept.len();
        self.kept.extend_from_slice(&chunk[..chunk.len().min(room)]);
    }

    /// How many bytes came past the limit, if any did.
    fn not_kept(&self) -> Option<u64> {
        let more = self.bytes - self.kept.len() as u64;
        (more > 0).then_some(more)
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.kept).into_owned()
    }
}

/// A listen's output, taken line by line as it comes: every line is counted, the first
/// `LISTEN_LINES_KEPT` are kept within `BYTES_KEPT`, and a line is held only to that limit.
#[derive(Debug)]
struct Heard {
    sent: &'static str,
    line: Vec<u8>,
    /// Whether a line has ended yet, so only the first can be the echo.
    started: bool,
    lines: usize,
    frames: usize,
    errors: usize,
    kept: Vec<String>,
    kept_bytes: usize,
}

impl Heard {
    fn new(sent: &'static str) -> Heard {
        Heard {
            sent,
            line: Vec::new(),
            started: false,
            lines: 0,
            frames: 0,
            errors: 0,
            kept: Vec::new(),
            kept_bytes: 0,
        }
    }

    fn feed(&mut self, chunk: &[u8]) {
        for &b in chunk {
            if b == b'\r' || b == b'\n' {
                self.end_line();
            } else if self.line.len() < BYTES_KEPT {
                self.line.push(b);
            }
        }
    }

    /// Takes the line so far as one of `split_lines`'s: blanks and the echo are not lines.
    fn end_line(&mut self) {
        let raw = String::from_utf8_lossy(&std::mem::take(&mut self.line)).into_owned();
        let echo = if self.started { "" } else { self.sent };
        let lines = split_lines(&raw, echo);
        self.started |= !raw.replace('\0', "").trim().is_empty();
        for l in lines {
            self.lines += 1;
            self.frames += usize::from(parse_frame(&l).is_some());
            self.errors += usize::from(l.contains("ERROR"));
            if self.kept.len() < LISTEN_LINES_KEPT && self.kept_bytes + l.len() <= BYTES_KEPT {
                self.kept_bytes += l.len();
                self.kept.push(l);
            }
        }
    }
}

/// Splits adapter output into lines, dropping blanks, NULs and the echo of the line sent.
pub fn split_lines(text: &str, sent: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .split(['\r', '\n'])
        .map(|l| l.replace('\0', "").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let squash = |s: &str| s.replace(' ', "").to_ascii_uppercase();
    if lines.first().is_some_and(|l| squash(l) == squash(sent)) {
        lines.remove(0);
    }
    lines
}

/// The most data a CAN 2.0 frame carries.
pub use crate::isotp::FRAME_BYTES;

/// One printed frame: three hex digits of 11-bit ID, then one to eight whole data bytes. A line
/// with more is lines glued by a lost carriage return, and three glued frames have an odd digit
/// count like one, so the size is what tells them apart.
pub fn parse_frame(line: &str) -> Option<Frame> {
    let s: String = line.chars().filter(|c| *c != ' ').collect();
    if s.len() < 5
        || s.len() > 3 + 2 * FRAME_BYTES
        || s.len().is_multiple_of(2)
        || !s.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let id = u32::from_str_radix(&s[..3], 16).ok()?;
    let data = crate::replay::from_hex(&s[3..])?;
    Some(Frame { id, data })
}

/// The reply in the lines the adapter printed for one request.
///
/// A `long` request makes the module send flow control before its answer. The manual does not say
/// whether the adapter prints it, so it is passed over there and an error anywhere else.
fn classify(sent: &str, response: u32, long: bool, lines: &[String]) -> Result<Reply, LinkError> {
    let adapter_error = || LinkError::Adapter {
        sent: sent.to_string(),
        lines: lines.to_vec(),
    };
    let mut frames = Vec::new();
    let mut no_data = false;
    for l in lines {
        if l == "NO DATA" {
            no_data = true;
        } else if l.starts_with("SEARCHING") {
            continue;
        } else if l.starts_with('<') || ERROR_LINES.contains(&l.as_str()) {
            return Err(adapter_error());
        } else if let Some(f) = parse_frame(l) {
            frames.push(f);
        } else {
            return Err(adapter_error());
        }
    }
    let flow_control =
        |f: &Frame| f.id == response && f.data.len() >= 3 && matches!(f.data[0], 0x30 | 0x31);
    let before = if long {
        frames.iter().take_while(|f| flow_control(f)).count()
    } else {
        0
    };
    frames.drain(..before);
    if frames.is_empty() {
        return if no_data || before > 0 {
            Ok(Reply::NoData)
        } else {
            Err(adapter_error())
        };
    }
    // The adapter passes only the response ID (ATCRA), so another ID is a corrupted line.
    let foreign = frames
        .iter()
        .find(|f| f.id != response)
        .map(|f| isotp::FrameError::Foreign {
            id: f.id,
            want: response,
        });
    foreign
        .map_or_else(|| isotp::reassemble(&frames), Err)
        .map(Reply::Messages)
        .map_err(|error| LinkError::Frame {
            sent: sent.to_string(),
            error,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{ReplayScript, ReplayTransport};

    fn link(script: &str) -> Link<ReplayTransport> {
        let mut l = Link::new(ReplayTransport::new(
            ReplayScript::from_text(script).unwrap(),
            "test",
        ));
        l.timeouts = Timeouts {
            command: Duration::from_millis(50),
            reset: Duration::from_millis(50),
            request: Duration::from_millis(50),
            quiet: Duration::from_millis(30),
        };
        l
    }

    fn ok(cmd: &str) -> String {
        format!("{{\"tx\":\"{cmd}\\r\"}}\n{{\"rx\":\"OK\\r\\r>\"}}\n")
    }

    /// A write of 13 bytes to a block that is open to it, with the VIN and the block read first:
    /// what the adapter answers to STCSEGT1 and to the write, and what the link makes of it.
    fn long_write(split: &str, answer: &str) -> (Result<Reply, LinkError>, Vec<String>) {
        let mut script = ok("ATCAF1");
        for c in ["ATSH726", "ATCRA72E", "STCFCPC", "STCFCPA726,72E"] {
            script += &ok(c);
        }
        let mut say = |sent: &str, lines: &str| {
            script += &format!("{{\"tx\":\"{sent}\\r\"}}\n{{\"rx\":\"{lines}\\r\\r>\"}}\n");
        };
        say(
            "0902",
            "72E1014490201314654\\r72E2145573143503447\\r72E224B463132333435",
        );
        say("22DE0D", "72E100D62DE0D000000\\r72E2100000000000000");
        say("STCSEGT1", split);
        say("2EDE0D00112233445566778899", answer);
        let mut l = link(&script);
        l.expect_ok("ATCAF1").unwrap();
        l.set_target(Target {
            request: 0x726,
            response: 0x72E,
        })
        .unwrap();
        let mut grant = WriteGrant::new("ford-f150-2016", "1FTEW1CP4GKF12345").unwrap();
        for digit in 0..20 {
            grant.open_digit(0x726, 0xDE0D, digit, 0xF);
        }
        l.grant_writes(Some(grant));
        for read in [&[0x09, 0x02][..], &[0x22, 0xDE, 0x0D]] {
            assert!(matches!(l.request(read), Ok(Reply::Messages(_))));
        }
        let payload = crate::replay::from_hex("2EDE0D00112233445566778899").unwrap();
        let r = l.request_write(&payload);
        assert!(l.out_of_step().is_none());
        (r, l.log().iter().map(|e| e.sent.clone()).collect())
    }

    #[test]
    fn a_long_write_is_split_by_the_adapter_and_its_flow_control_passed_over() {
        let accepted = |r: Result<Reply, LinkError>| match r {
            Ok(Reply::Messages(m)) => m.len() == 1 && m[0].data == [0x6E, 0xDE, 0x0D],
            _ => false,
        };
        for answer in [
            "72E036EDE0D",
            "72E300000\\r72E036EDE0D",
            "72E3000000000000000\\r72E036EDE0D",
            "72E310000\\r72E300000\\r72E036EDE0D",
        ] {
            let (r, sent) = long_write("OK", answer);
            assert!(accepted(r), "{answer}");
            assert_eq!(
                sent[sent.len() - 2..],
                ["STCSEGT1", "2EDE0D00112233445566778899"]
            );
        }
        for answer in ["72E300000", "72E300000\\rNO DATA", "NO DATA"] {
            assert!(
                matches!(long_write("OK", answer).0, Ok(Reply::NoData)),
                "{answer}"
            );
        }
    }

    #[test]
    fn a_long_write_that_cannot_be_finished_is_an_error_in_step() {
        for answer in [
            "FC RX TIMEOUT",
            // The module has no room for the message.
            "72E320000",
            // Flow control after the answer, and from another module.
            "72E036EDE0D\\r72E300000",
            "728300000\\r72E036EDE0D",
        ] {
            assert!(long_write("OK", answer).0.is_err(), "{answer}");
        }
        // An adapter that does not know the command is sent no write.
        let (r, sent) = long_write("?", "72E036EDE0D");
        assert!(matches!(r, Err(LinkError::Adapter { sent, .. }) if sent == SPLIT_LONG_REQUESTS));
        assert_eq!(sent.last().unwrap(), "STCSEGT1");
    }

    const INIT: &str = concat!(
        "{\"tx\":\"ATZ\\r\"}\n{\"rx\":\"ATZ\\r\\r\\rELM327 v1.4b\\r\\r>\"}\n",
        "{\"tx\":\"ATE0\\r\"}\n{\"rx\":\"ATE0\\rOK\\r\\r>\"}\n",
        "{\"tx\":\"ATL0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        "{\"tx\":\"ATS0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        "{\"tx\":\"ATH1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        "{\"tx\":\"ATCAF1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        "{\"tx\":\"ATCFC1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        "{\"tx\":\"ATI\\r\"}\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n",
        "{\"tx\":\"STI\\r\"}\n{\"rx\":\"STN1151 v4.2.1\\r\\r>\"}\n",
        "{\"tx\":\"STDI\\r\"}\n{\"rx\":\"OBDLink MX r2.1\\r\\r>\"}\n",
        "{\"tx\":\"STVR\\r\"}\n{\"rx\":\"12.48\\r\\r>\"}\n",
    );

    #[test]
    fn a_drained_log_keeps_counting_its_indexes() {
        let mut l = link(&format!("{}{}{}", ok("ATE0"), ok("ATL0"), ok("ATS0")));
        l.expect_ok("ATE0").unwrap();
        l.expect_ok("ATL0").unwrap();
        let first: Vec<usize> = l.drain_log().iter().map(|e| e.index).collect();
        assert_eq!(first, [0, 1]);
        assert!(l.log().is_empty());
        l.expect_ok("ATS0").unwrap();
        assert_eq!(l.log()[0].index, 2);
    }

    #[test]
    fn init_strips_echo_and_reads_identity() {
        let mut l = link(INIT);
        let id = l.init(Reset::Full).unwrap();
        assert_eq!(id.reset_banner, "ELM327 v1.4b");
        assert_eq!(id.elm.as_deref(), Some("ELM327 v1.4b"));
        assert_eq!(id.firmware.as_deref(), Some("STN1151 v4.2.1"));
        assert_eq!(id.device.as_deref(), Some("OBDLink MX r2.1"));
        assert_eq!(id.voltage.as_deref(), Some("12.48"));
        assert!(l.transport().finished());
        assert_eq!(l.log().len(), 11);
        assert_eq!(l.log()[1].lines, vec!["OK"]);
    }

    #[test]
    fn a_clone_without_st_commands_identifies_as_none() {
        let script = INIT
            .replace("STN1151 v4.2.1", "?")
            .replace("OBDLink MX r2.1", "?")
            .replace("12.48", "?");
        let id = link(&script).init(Reset::Full).unwrap();
        assert_eq!((id.firmware, id.device, id.voltage), (None, None, None));
    }

    fn targeted(extra: &str) -> Link<ReplayTransport> {
        let script = format!(
            "{INIT}{}{}{}{}{extra}",
            ok("ATSH726"),
            ok("ATCRA72E"),
            ok("STCFCPC"),
            ok("STCFCPA726,72E")
        );
        let mut l = link(&script);
        l.init(Reset::Full).unwrap();
        l.set_target(Target {
            request: 0x726,
            response: 0x72E,
        })
        .unwrap();
        // The same target again sends nothing.
        l.set_target(Target {
            request: 0x726,
            response: 0x72E,
        })
        .unwrap();
        l
    }

    #[test]
    fn requests_reassemble_multi_frame_replies_and_record_them() {
        let mut l = targeted(concat!(
            "{\"tx\":\"22F188\\r\"}\n",
            "{\"rx\":\"72E100B62F188414243\\r72E\"}\n",
            "{\"rx\":\"214445464748AAAA\\r\\r>\"}\n",
        ));
        let r = l.request(&[0x22, 0xF1, 0x88]).unwrap();
        assert_eq!(
            r,
            Reply::Messages(vec![Message {
                id: 0x72E,
                data: vec![
                    0x62, 0xF1, 0x88, b'A', b'B', b'C', b'D', b'E', b'F', b'G', b'H'
                ],
            }])
        );
        let rec = l.log().last().unwrap().request.clone().unwrap();
        assert_eq!(rec.status, "messages");
        assert_eq!(rec.request_id, "726");
        assert_eq!(rec.messages[0].data_hex, "62F1884142434445464748");
        assert!(l.transport().finished());
    }

    #[test]
    fn no_data_and_adapter_errors_are_told_apart() {
        let mut l = targeted(concat!(
            "{\"tx\":\"22F188\\r\"}\n{\"rx\":\"NO DATA\\r\\r>\"}\n",
            "{\"tx\":\"22F113\\r\"}\n{\"rx\":\"CAN ERROR\\r\\r>\"}\n",
            "{\"tx\":\"22F18C\\r\"}\n{\"rx\":\"<RX ERROR\\r\\r>\"}\n",
            "{\"tx\":\"22F190\\r\"}\n{\"rx\":\"72E2101\\r\\r>\"}\n",
        ));
        assert_eq!(l.request(&[0x22, 0xF1, 0x88]).unwrap(), Reply::NoData);
        assert!(matches!(
            l.request(&[0x22, 0xF1, 0x13]),
            Err(LinkError::Adapter { .. })
        ));
        assert!(matches!(
            l.request(&[0x22, 0xF1, 0x8C]),
            Err(LinkError::Adapter { .. })
        ));
        assert!(matches!(
            l.request(&[0x22, 0xF1, 0x90]),
            Err(LinkError::Frame { .. })
        ));
        let statuses: Vec<String> = l
            .log()
            .iter()
            .filter_map(|e| e.request.as_ref().map(|r| r.status.clone()))
            .collect();
        assert_eq!(
            statuses,
            ["no-data", "adapter-error", "adapter-error", "frame-error"]
        );
    }

    #[test]
    fn a_missing_prompt_is_a_timeout() {
        let mut l = targeted("{\"tx\":\"0100\\r\"}\n{\"rx\":\"7E8064100\"}\n");
        assert!(matches!(
            l.request(&[0x01, 0x00]),
            Err(LinkError::Timeout { .. })
        ));
    }

    #[test]
    fn a_refused_request_never_reaches_the_transport() {
        let mut l = targeted("");
        let e = l.request(&[0x2E, 0xDE, 0x00, 0x01]).unwrap_err();
        assert!(matches!(
            e,
            LinkError::Refused {
                refusal: Refusal::Service { sid: 0x2E, .. },
                ..
            }
        ));
        assert!(matches!(
            l.exchange("ATSP6", Duration::ZERO),
            Err(LinkError::Refused { .. })
        ));
        assert!(l.transport().finished());
    }

    #[test]
    fn requests_need_a_target() {
        let mut l = link(INIT);
        l.init(Reset::Full).unwrap();
        assert!(matches!(l.request(&[0x01, 0x00]), Err(LinkError::NoTarget)));
    }

    #[test]
    fn protocol_selection_clears_the_target() {
        let mut l = targeted(&format!(
            "{}{}{}{}{}{}",
            ok("STP53"),
            ok("STPBR125000"),
            ok("ATSH726"),
            ok("ATCRA72E"),
            ok("STCFCPC"),
            ok("STCFCPA726,72E")
        ));
        l.select_protocol(53, 125_000).unwrap();
        assert_eq!(l.target(), None);
        l.set_target(Target {
            request: 0x726,
            response: 0x72E,
        })
        .unwrap();
        assert!(l.transport().finished());
    }

    #[test]
    fn listen_counts_frames_and_stops_with_the_interrupt() {
        let mut l = link(&format!(
            "{INIT}{}{}{{\"tx\":\"STMA\\r\"}}\n{{\"rx\":\"3B10800000000000000\\r4300102030405060708\\r<RX ERROR\\r\"}}\n{{\"tx\":\" \"}}\n{{\"rx\":\"STOPPED\\r\\r>\"}}\n{}",
            ok("ATCAF0"),
            ok("STCMM0"),
            ok("ATCAF1")
        ));
        l.init(Reset::Full).unwrap();
        let r = l.listen(Duration::from_millis(10)).unwrap();
        assert_eq!(
            r,
            ListenResult {
                frames: 2,
                errors: 1
            }
        );
        assert!(l.transport().finished());
        // Monitoring is over, so ordinary commands pass again.
        assert!(
            l.exchange("ATI", Duration::ZERO)
                .is_err_and(|e| !matches!(e, LinkError::Refused { .. }))
        );
    }

    #[test]
    fn listen_that_ends_by_itself_sends_no_interrupt() {
        let mut l = link(&format!(
            "{INIT}{}{}{{\"tx\":\"STMA\\r\"}}\n{{\"rx\":\"CAN ERROR\\r\\r>\"}}\n{}",
            ok("ATCAF0"),
            ok("STCMM0"),
            ok("ATCAF1")
        ));
        l.init(Reset::Full).unwrap();
        let r = l.listen(Duration::from_millis(10)).unwrap();
        assert_eq!(
            r,
            ListenResult {
                frames: 0,
                errors: 1
            }
        );
        assert!(l.transport().finished());
    }

    /// A chunk that `Late` turns into a failed read in place of bytes.
    const READ_ERROR: &str = "(read error)";

    /// A first reply that makes `Late` fail the write it answers, with nothing delivered.
    const WRITE_ERROR: &str = "(write error)";

    /// An adapter whose answers may come late: each line it expects releases its chunks at
    /// delays after it is written. Lines arrive in the order sent, as on any serial link.
    struct Late {
        script: std::collections::VecDeque<(String, Vec<(u64, String)>)>,
        due: Vec<(Instant, Vec<u8>)>,
        written: Vec<String>,
    }

    impl Late {
        fn new(script: Vec<(&str, Vec<(u64, &str)>)>) -> Late {
            Late {
                script: script
                    .into_iter()
                    .map(|(tx, rx)| {
                        let rx = rx.into_iter().map(|(ms, r)| (ms, r.to_string())).collect();
                        (tx.to_string(), rx)
                    })
                    .collect(),
                due: Vec::new(),
                written: Vec::new(),
            }
        }
    }

    impl Transport for Late {
        fn write(&mut self, line: &Approved) -> io::Result<()> {
            self.written.push(line.text().to_string());
            let (want, replies) = self
                .script
                .pop_front()
                .ok_or_else(|| io::Error::other(format!("{:?} after the script", line.text())))?;
            if want != line.text() {
                return Err(io::Error::other(format!(
                    "{:?} where {want:?} was due",
                    line.text()
                )));
            }
            if replies.first().is_some_and(|(_, r)| r == WRITE_ERROR) {
                return Err(io::Error::other("the write failed"));
            }
            let now = Instant::now();
            for (ms, r) in replies {
                self.due
                    .push((now + Duration::from_millis(ms), r.into_bytes()));
            }
            self.due.sort_by_key(|d| d.0);
            Ok(())
        }

        fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
            let now = Instant::now();
            match self.due.first() {
                Some((at, _)) if *at <= now + timeout => {
                    std::thread::sleep(at.saturating_duration_since(now));
                    let (_, chunk) = self.due.remove(0);
                    if chunk == READ_ERROR.as_bytes() {
                        return Err(io::Error::other("the transport hiccuped"));
                    }
                    buf[..chunk.len()].copy_from_slice(&chunk);
                    Ok(chunk.len())
                }
                _ => {
                    std::thread::sleep(timeout);
                    Ok(0)
                }
            }
        }

        fn describe(&self) -> String {
            "late".into()
        }
    }

    /// Init and the PCM as target, every answer at once.
    fn in_step() -> Vec<(&'static str, Vec<(u64, &'static str)>)> {
        let mut s: Vec<(&str, Vec<(u64, &str)>)> =
            vec![("ATZ", vec![(0, "ATZ\r\r\rELM327 v1.4b\r\r>")])];
        for c in [
            "ATE0",
            "ATL0",
            "ATS0",
            "ATH1",
            "ATCAF1",
            "ATCFC1",
            "ATI",
            "STI",
            "STDI",
            "STVR",
            "ATSH7E0",
            "ATCRA7E8",
            "STCFCPC",
            "STCFCPA7E0,7E8",
        ] {
            s.push((c, vec![(0, "OK\r\r>")]));
        }
        s
    }

    fn late_link(script: Vec<(&'static str, Vec<(u64, &'static str)>)>) -> Link<Late> {
        let mut l = Link::new(Late::new(script));
        l.timeouts = Timeouts {
            command: Duration::from_millis(200),
            reset: Duration::from_millis(200),
            request: Duration::from_millis(50),
            quiet: Duration::from_millis(30),
        };
        l
    }

    fn pcm(l: &mut Link<Late>) {
        l.init(Reset::Full).unwrap();
        l.set_target(Target {
            request: 0x7E0,
            response: 0x7E8,
        })
        .unwrap();
    }

    fn speed(r: &Reply) -> Option<u8> {
        match r {
            Reply::Messages(m) => m.first().and_then(|m| m.data.get(2).copied()),
            Reply::NoData => None,
        }
    }

    #[test]
    fn a_late_reply_is_never_taken_for_the_next_requests_answer() {
        // The first 010D's answer comes 80 ms after it, past the 50 ms timeout; the second's at once.
        let mut script = in_step();
        script.push(("010D", vec![(80, "7E803410D66\r\r>")]));
        script.push(("010D", vec![(0, "7E803410D67\r\r>")]));
        let mut l = late_link(script);
        pcm(&mut l);
        assert!(matches!(
            l.request(&[0x01, 0x0D]),
            Err(LinkError::Timeout { .. })
        ));
        std::thread::sleep(Duration::from_millis(40));
        let again = l.request(&[0x01, 0x0D]);
        assert!(
            matches!(again, Err(LinkError::OutOfStep { .. })),
            "the second request got {:?}",
            again.as_ref().map(speed)
        );
        assert_eq!(
            l.transport()
                .written
                .iter()
                .filter(|w| *w == "010D")
                .count(),
            1,
            "nothing is sent while out of step"
        );
        assert!(l.out_of_step().is_some_and(|w| w.contains("no prompt")));
        assert!(matches!(
            l.expect_ok("ATE0"),
            Err(LinkError::OutOfStep { .. })
        ));
    }

    #[test]
    fn init_drains_the_late_reply_and_brings_the_link_back_in_step() {
        let mut script = in_step();
        script.push(("010D", vec![(80, "7E803410D66\r\r>")]));
        script.extend(in_step());
        script.push(("010D", vec![(0, "7E803410D67\r\r>")]));
        let mut l = late_link(script);
        pcm(&mut l);
        assert!(l.request(&[0x01, 0x0D]).is_err());
        // The late answer arrives while init waits for a silent line, before the reset goes out.
        pcm(&mut l);
        assert_eq!(l.out_of_step(), None);
        assert_eq!(speed(&l.request(&[0x01, 0x0D]).unwrap()), Some(0x67));
        let drained = l.log().iter().find(|e| e.sent.is_empty()).unwrap();
        assert_eq!(drained.lines, vec!["7E803410D66"]);
        assert!(l.transport().script.is_empty());
    }

    #[test]
    fn a_read_error_while_monitoring_is_recovered_by_init() {
        let mut script = in_step();
        script.push(("ATCAF0", vec![(0, "OK\r\r>")]));
        script.push(("STCMM0", vec![(0, "OK\r\r>")]));
        script.push(("STMA", vec![(0, "7E803410D66\r"), (5, READ_ERROR)]));
        // Init ends the monitoring with the interrupt and drains its answer before the reset.
        script.push((" ", vec![(5, "STOPPED\r\r>")]));
        script.extend(in_step());
        let mut l = late_link(script);
        pcm(&mut l);
        assert!(matches!(
            l.listen(Duration::from_millis(100)),
            Err(LinkError::Io(_))
        ));
        assert!(l.out_of_step().is_some());
        pcm(&mut l);
        assert_eq!(l.out_of_step(), None);
        assert!(l.transport().script.is_empty());
        let written = &l.transport().written;
        let stop = written.iter().position(|w| w == " ").unwrap();
        assert_eq!(written[stop + 1], "ATZ");
        let drained = l.log().iter().find(|e| e.sent.is_empty()).unwrap();
        assert_eq!(drained.lines, vec!["STOPPED"]);
    }

    /// Up to the listen that fails with the adapter monitoring, then `after` for the STMA.
    fn monitoring_then(
        stma: Vec<(u64, &'static str)>,
        after: Vec<(&'static str, Vec<(u64, &'static str)>)>,
    ) -> Link<Late> {
        let mut script = in_step();
        script.push(("ATCAF0", vec![(0, "OK\r\r>")]));
        script.push(("STCMM0", vec![(0, "OK\r\r>")]));
        script.push(("STMA", stma));
        script.extend(after);
        script.extend(in_step());
        let mut l = late_link(script);
        pcm(&mut l);
        assert!(matches!(
            l.listen(Duration::from_millis(100)),
            Err(LinkError::Io(_))
        ));
        l
    }

    fn after_stma(l: &Link<Late>) -> Vec<String> {
        let written = &l.transport().written;
        let stma = written.iter().position(|w| w == "STMA").unwrap();
        written[stma + 1..].iter().take(3).cloned().collect()
    }

    #[test]
    fn a_failed_interrupt_leaves_the_adapter_monitoring_until_one_is_delivered() {
        // The interrupt's write fails, so the adapter is still monitoring, and the
        // next init must interrupt again rather than send the reset into monitoring.
        let mut l = monitoring_then(
            vec![(0, "7E803410D66\r"), (5, READ_ERROR)],
            vec![
                (" ", vec![(0, WRITE_ERROR)]),
                (" ", vec![(5, "STOPPED\r\r>")]),
            ],
        );
        assert!(matches!(l.init(Reset::Full), Err(LinkError::Io(_))));
        assert!(l.out_of_step().is_some());
        pcm(&mut l);
        assert_eq!(l.out_of_step(), None);
        assert!(l.transport().script.is_empty());
        assert_eq!(after_stma(&l), [" ", " ", "ATZ"]);
    }

    #[test]
    fn a_failed_stma_write_leaves_the_adapter_maybe_monitoring() {
        // The STMA may have reached the adapter, so init interrupts first; an idle adapter
        // discards the space.
        let mut l = monitoring_then(vec![(0, WRITE_ERROR)], vec![(" ", vec![])]);
        pcm(&mut l);
        assert_eq!(l.out_of_step(), None);
        assert!(l.transport().script.is_empty());
        assert_eq!(after_stma(&l), [" ", "ATZ", "ATE0"]);
    }

    /// An adapter that answers any line with `left` bytes of digits, then the prompt if `prompt`.
    struct Flood {
        left: usize,
        prompt: bool,
    }

    impl Transport for Flood {
        fn write(&mut self, _line: &Approved) -> io::Result<()> {
            Ok(())
        }

        fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
            if self.left > 0 {
                let n = buf.len().min(self.left);
                buf[..n].fill(b'7');
                self.left -= n;
                return Ok(n);
            }
            if std::mem::take(&mut self.prompt) {
                buf[..2].copy_from_slice(b"\r>");
                return Ok(2);
            }
            std::thread::sleep(timeout);
            Ok(0)
        }

        fn describe(&self) -> String {
            "flood".into()
        }
    }

    fn flood(prompt: bool) -> Link<Flood> {
        let mut l = Link::new(Flood {
            left: 4 * BYTES_KEPT,
            prompt,
        });
        l.timeouts = Timeouts {
            command: Duration::from_millis(50),
            reset: Duration::from_millis(50),
            request: Duration::from_millis(50),
            quiet: Duration::from_millis(30),
        };
        l
    }

    fn start_of(e: &LinkError) -> String {
        e.to_string().chars().take(200).collect()
    }

    #[test]
    fn an_answer_past_the_limit_is_refused_bounded_and_loses_the_boundary() {
        let mut l = flood(true);
        let e = l.query("ATI").unwrap_err();
        let LinkError::TooLong { bytes, start, .. } = &e else {
            panic!("{}", start_of(&e))
        };
        // Everything before the prompt was counted, its carriage return too.
        assert_eq!(*bytes, 4 * BYTES_KEPT as u64 + 1);
        assert_eq!(start.len(), BYTES_KEPT);
        assert!(e.to_string().len() < BYTES_KEPT + 200);
        assert!(l.out_of_step().is_some());
        assert!(matches!(l.query("ATI"), Err(LinkError::OutOfStep { .. })));
        // With no prompt at all, the timeout keeps as little and says how much more came.
        let mut l = flood(false);
        let e = l.query("ATI").unwrap_err();
        let LinkError::Timeout { received, .. } = &e else {
            panic!("{}", start_of(&e))
        };
        assert!(
            received.len() < BYTES_KEPT + 100,
            "{} bytes",
            received.len()
        );
        let more = format!("({} more bytes not kept)", 3 * BYTES_KEPT);
        assert!(received.ends_with(&more), "{}", start_of(&e));
    }

    #[test]
    fn a_long_listen_counts_every_line_and_keeps_only_the_first() {
        // 8500 frames cut into chunks across line ends, then the adapter stops by itself.
        let frames = "7E803410D66\r".repeat(8500);
        let mut stma: Vec<(u64, &str)> = vec![(0, "STMA\r")];
        stma.extend(
            frames
                .as_bytes()
                .chunks(1000)
                .map(|c| (0, std::str::from_utf8(c).unwrap())),
        );
        stma.push((0, "BUFFER FULL\r\r>"));
        let mut l = Link::new(Late::new(vec![
            ("ATCAF0", vec![(0, "OK\r\r>")]),
            ("STCMM0", vec![(0, "OK\r\r>")]),
            ("STMA", stma),
            ("ATCAF1", vec![(0, "OK\r\r>")]),
        ]));
        let r = l.listen(Duration::from_secs(5)).unwrap();
        assert_eq!(
            r,
            ListenResult {
                frames: 8500,
                errors: 0
            }
        );
        let e = l.log().iter().find(|e| e.sent == "STMA").unwrap();
        assert_eq!(e.lines.len(), LISTEN_LINES_KEPT);
        assert!(e.lines.iter().all(|l| l == "7E803410D66"), "{:?}", e.lines);
        assert_eq!(e.lines_omitted, 8501 - LISTEN_LINES_KEPT);
        assert!(l.transport().script.is_empty());
    }

    /// A line that never goes quiet: after one failed read, every read brings more bytes and
    /// never a prompt.
    struct Chatter {
        failed: bool,
    }

    impl Transport for Chatter {
        fn write(&mut self, _line: &Approved) -> io::Result<()> {
            Ok(())
        }

        fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> io::Result<usize> {
            if !std::mem::replace(&mut self.failed, true) {
                return Err(io::Error::other("the transport hiccuped"));
            }
            std::thread::sleep(Duration::from_millis(1));
            buf.fill(b'7');
            Ok(buf.len())
        }

        fn describe(&self) -> String {
            "chatter".into()
        }
    }

    #[test]
    fn a_line_that_never_goes_quiet_costs_a_bounded_drain_and_error() {
        let mut l = Link::new(Chatter { failed: false });
        l.timeouts = Timeouts {
            command: Duration::from_millis(50),
            reset: Duration::from_millis(50),
            request: Duration::from_millis(500),
            quiet: Duration::from_millis(30),
        };
        assert!(matches!(l.query("ATI"), Err(LinkError::Io(_))));
        let e = l.init(Reset::Full).unwrap_err();
        let text = e.to_string();
        let LinkError::NeverQuiet { bytes, start } = e else {
            panic!("{}", &text[..text.len().min(200)])
        };
        assert!(bytes > 2 * BYTES_KEPT as u64, "only {bytes} bytes came");
        assert_eq!(start.len(), BYTES_KEPT);
        assert!(
            text.len() < BYTES_KEPT + 200,
            "{} bytes of error",
            text.len()
        );
        assert!(text.contains(&format!("{bytes} bytes came")));
        assert!(l.out_of_step().is_some());
    }

    #[test]
    fn a_reset_without_its_banner_leaves_the_link_out_of_step() {
        let mut script = in_step();
        script.push(("010D", vec![]));
        script.push(("ATZ", vec![(0, "STOPPED\r\r>")]));
        let mut l = late_link(script);
        pcm(&mut l);
        assert!(l.request(&[0x01, 0x0D]).is_err());
        assert!(matches!(
            l.init(Reset::Full),
            Err(LinkError::Adapter { .. })
        ));
        assert!(l.out_of_step().is_some());
    }

    #[test]
    fn frames_parse_with_or_without_spaces() {
        assert_eq!(
            parse_frame("7E8 06 41 00 BE 1F A8 13"),
            Some(Frame {
                id: 0x7E8,
                data: vec![0x06, 0x41, 0x00, 0xBE, 0x1F, 0xA8, 0x13]
            })
        );
        assert_eq!(
            parse_frame("7E8064100BE1FA813"),
            parse_frame("7E8 06 41 00 BE 1F A8 13")
        );
        assert_eq!(parse_frame("OK"), None);
        assert_eq!(parse_frame("7E80"), None);
        assert_eq!(parse_frame("12.48"), None);
        // Eight data bytes is a frame; nine is not, nor are three frames run together.
        assert!(parse_frame("7E8 10 14 49 02 01 31 46 54").is_some());
        assert_eq!(parse_frame("7E8 10 14 49 02 01 31 46 54 00"), None);
        assert_eq!(
            parse_frame("7E8101449020131465 47E8214557314350344 77E8224B463132333435"),
            None
        );
    }

    #[test]
    fn echo_and_blank_lines_are_dropped() {
        assert_eq!(split_lines("ATE0\rOK\r\r", "ATE0"), vec!["OK"]);
        assert_eq!(split_lines("\r\n0100\r\n7E8...\r", "0100"), vec!["7E8..."]);
        assert_eq!(split_lines("\0OK\r", "ATL0"), vec!["OK"]);
    }
}
