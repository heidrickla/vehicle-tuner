//! The read-only guard: the one boundary every byte sent to the adapter crosses.
//!
//! A [`Transport`](crate::transport::Transport) writes only an [`Approved`] line, and only
//! [`ReadOnlyGuard::approve`] makes one, so no caller can reach the adapter around these rules.
//! Everything not on the allowlists below is refused, and the refusal says why.
//!
//! Writes have one way through, [`ReadOnlyGuard::approve_write`], and it opens only for a write in
//! [`PROVEN_WRITES`] or on a simulated vehicle. The extended session goes the same way.

use std::fmt;

/// Adapter commands taken as they are, after spaces are removed and letters uppercased.
/// None of them writes the adapter's non-volatile memory.
pub const ADAPTER_COMMANDS: &[&str] = &[
    // Reset and framing.
    "ATZ",
    "ATWS",
    "ATE0",
    "ATL0",
    "ATS0",
    "ATS1",
    "ATH1",
    "ATCAF1",
    // Raw frames while monitoring; requests are refused until ATCAF1 again.
    "ATCAF0",
    "ATCFC1",
    // Identification and battery voltage.
    "ATI",
    "STI",
    "STDI",
    "STVR",
    // Protocol: the two ISO 15765 11-bit presets and their two bus speeds.
    "STP33",
    "STP53",
    "STPBR125000",
    "STPBR500000",
    "STPBRR",
    "STPR",
    "STPRS",
    "STPO",
    "STPC",
    // Flow-control pairs.
    "STCFCPC",
    // Splits a request longer than one frame into ISO 15765-2 frames; only a write is that long.
    "STCSEGT1",
    // Passive listening: receive-only mode, then monitor.
    "STCMM0",
    "STMA",
];

/// Adapter commands that take an argument, with the argument's form.
pub const ADAPTER_COMMANDS_WITH_ARGUMENT: &[(&str, Argument)] = &[
    ("ATSH", Argument::CanId),
    ("ATCRA", Argument::CanIdPattern),
    ("STCFCPA", Argument::CanIdPair),
    ("STPTO", Argument::TimeoutMs),
];

/// Commands that save to the adapter's memory, refused with that reason. Any other command
/// off the allowlist is refused too; this list only names the reason.
pub const SAVES_TO_ADAPTER: &[&str] = &[
    "ATSP", "ATPP", "ATSD", "STSATI", "STSDI", "STWBR", "STRSTNVM", "STSAVCAL", "STVCAL", "STBT",
    "STSL",
];

/// Largest request sent other than a write: one ISO 15765 single frame.
pub const MAX_REQUEST_BYTES: usize = 7;

/// Largest write sent: its hex and carriage return fit the adapter's 1024-character command buffer.
pub const MAX_WRITE_BYTES: usize = 511;

/// A write that worked, and read back, on a real vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvenWrite {
    /// The profile id of the vehicle it was proven on.
    pub vehicle: &'static str,
    /// The module's request ID.
    pub request: u16,
    pub did: u16,
    /// The bytes of the block that were changed and read back, counted from 0. The guard admits the
    /// block; whoever plans a write keeps to these.
    pub bytes: &'static [usize],
    /// The module refuses the write in its default session and takes it in the extended one.
    pub extended_session: bool,
    /// Where the proof is written down.
    pub evidence: &'static str,
}

/// The writes the guard lets through to a real vehicle. An entry is added only with the record of
/// a write and read-back on that vehicle.
pub const PROVEN_WRITES: &[ProvenWrite] = &[ProvenWrite {
    vehicle: "ford-f150-2016",
    request: 0x726,
    did: 0xDE0D,
    bytes: &[5, 6, 7, 8, 9],
    extended_session: true,
    evidence: "docs/dashboard.md, The first write to a real vehicle",
}];

/// The proven write of a block, if there is one.
pub fn proven_write(vehicle: &str, request: u16, did: u16) -> Option<&'static ProvenWrite> {
    PROVEN_WRITES
        .iter()
        .find(|w| (w.vehicle, w.request, w.did) == (vehicle, request, did))
}

impl ProvenWrite {
    /// Whether going from `old` to `new` changes the proven bytes only.
    pub fn covers(&self, old: &[u8], new: &[u8]) -> bool {
        old.len() == new.len()
            && (0..old.len()).all(|i| old[i] == new[i] || self.bytes.contains(&i))
    }
}

/// Whether a module of a vehicle is known to take writes only in its extended session.
pub fn needs_extended_session(vehicle: &str, request: u16) -> bool {
    PROVEN_WRITES
        .iter()
        .any(|w| (w.vehicle, w.request) == (vehicle, request) && w.extended_session)
}

/// The as-built blocks, the only identifiers a write may name.
pub const WRITABLE_DIDS: std::ops::RangeInclusive<u16> = 0xDE00..=0xDEFF;

const WRITE_DATA_BY_IDENTIFIER: u8 = 0x2E;

/// The one session request there is: DiagnosticSessionControl, extendedDiagnosticSession.
pub const EXTENDED_SESSION: [u8; 2] = [0x10, 0x03];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Argument {
    /// Three hex digits, an 11-bit CAN ID.
    CanId,
    /// Three hex digits or X (don't care).
    CanIdPattern,
    /// Two 11-bit CAN IDs separated by a comma: transmit, receive.
    CanIdPair,
    /// Decimal milliseconds, 1 to 5000.
    TimeoutMs,
}

/// A line the guard let through, as the adapter will receive it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved {
    text: String,
    bytes: Vec<u8>,
    /// What the guard may allow once the adapter has this line.
    widens: Option<Widen>,
    /// Which approval this was, so a delivery after a later approval changes nothing.
    seq: u64,
}

/// A state change that lets more lines through, so it waits for the line's delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Widen {
    AutoFormatting,
    Silent,
    MonitoringOver,
    Segmentation,
    /// The adapter sends to this ID (ATSH).
    Header(u16),
}

impl Approved {
    /// The normalised line: spaces removed, letters uppercased, no carriage return.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The bytes written to the adapter.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// An empty line repeats the adapter's last command.
    Empty,
    /// A character outside letters, digits, space and comma, a carriage return or line feed included.
    Character(char),
    /// A command that saves to the adapter's memory.
    SavesToAdapter(String),
    /// An adapter command not on the allowlist, or with an argument of the wrong form.
    AdapterCommand(String),
    /// Hex with an odd digit count: the adapter would read the last digit as a response count.
    OddHex(String),
    TooLong {
        bytes: usize,
        limit: usize,
    },
    /// A write over one frame before the adapter was told to split it (STCSEGT1).
    NoSegmentation,
    /// A service not on the read allowlist.
    Service {
        sid: u8,
        name: &'static str,
    },
    /// An allowed service in a form the allowlist does not hold.
    Form {
        sid: u8,
        reason: &'static str,
    },
    /// A request before CAN auto formatting was set: without it the first byte would be sent as PCI.
    NoAutoFormatting,
    /// Monitoring before receive-only mode was set: in the default mode the adapter acknowledges frames.
    NotSilent,
    /// A line while the adapter is monitoring, or an interrupt while it is not.
    Monitoring,
    /// A write not in [`PROVEN_WRITES`], on a transport that is not a simulated vehicle.
    Unproven {
        request: u16,
        did: u16,
    },
    /// A write before the adapter was told which module to send to.
    NoHeader,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Empty => write!(f, "empty line (the adapter repeats its last command)"),
            Refusal::Character(c) => write!(f, "character {c:?} is not allowed"),
            Refusal::SavesToAdapter(c) => write!(f, "{c} saves to the adapter's memory"),
            Refusal::AdapterCommand(c) => write!(f, "adapter command {c} is not on the allowlist"),
            Refusal::OddHex(h) => write!(f, "request {h} has an odd digit count"),
            Refusal::TooLong { bytes, limit } => {
                write!(f, "request of {bytes} bytes is over the {limit}-byte limit")
            }
            Refusal::NoSegmentation => write!(f, "write over one frame before STCSEGT1"),
            Refusal::Service { sid, name } => write!(f, "service 0x{sid:02X} ({name}) is refused"),
            Refusal::Form { sid, reason } => write!(f, "service 0x{sid:02X}: {reason}"),
            Refusal::NoAutoFormatting => write!(f, "request before ATCAF1"),
            Refusal::NotSilent => write!(f, "STMA before STCMM0"),
            Refusal::Monitoring => write!(f, "out of step with monitoring"),
            Refusal::Unproven { request, did } => write!(
                f,
                "writing {did:04X} to module {request:03X} has not been proven on a real vehicle"
            ),
            Refusal::NoHeader => write!(f, "write before ATSH named a module"),
        }
    }
}

impl std::error::Error for Refusal {}

/// The guard's state is what the adapter must have been told before a class of line is safe,
/// kept on the safe side of what it may have been told: a flag narrows when the line that narrows
/// it is approved, and widens only when the line that widens it is delivered with no approval
/// since. So a write that fails leaves the narrower state: after a failed STMA or interrupt the
/// adapter is taken as maybe monitoring.
#[derive(Debug)]
pub struct ReadOnlyGuard {
    /// [`PROVEN_WRITES`]; a test puts its own list here.
    proven: &'static [ProvenWrite],
    auto_formatting: bool,
    silent: bool,
    /// The adapter splits a request longer than one frame.
    segmentation: bool,
    /// The adapter may be monitoring: from an STMA's approval to an interrupt's delivery.
    monitoring: bool,
    /// The module the adapter sends to, once an ATSH is delivered.
    header: Option<u16>,
    approvals: u64,
}

impl Default for ReadOnlyGuard {
    fn default() -> Self {
        Self::proving(PROVEN_WRITES)
    }
}

impl ReadOnlyGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn proving(proven: &'static [ProvenWrite]) -> Self {
        ReadOnlyGuard {
            proven,
            auto_formatting: false,
            silent: false,
            segmentation: false,
            monitoring: false,
            header: None,
            approvals: 0,
        }
    }

    pub fn approve(&mut self, line: &str) -> Result<Approved, Refusal> {
        if self.monitoring {
            return Err(Refusal::Monitoring);
        }
        let text = normalise(line)?;
        let widens = if text.starts_with("AT") || text.starts_with("ST") {
            self.adapter_command(&text)?
        } else {
            self.request(&text)?;
            None
        };
        let mut bytes = text.clone().into_bytes();
        bytes.push(b'\r');
        Ok(self.approved(text, bytes, widens))
    }

    /// The one way through for a write: what `check_write` lets by, once the adapter splits a
    /// write longer than one frame.
    pub(crate) fn approve_write(
        &mut self,
        payload: &[u8],
        simulated: bool,
    ) -> Result<Approved, Refusal> {
        self.check_write(payload, simulated)?;
        if payload.len() > MAX_REQUEST_BYTES && !self.segmentation {
            return Err(Refusal::NoSegmentation);
        }
        let text = crate::replay::to_hex(payload);
        let mut bytes = text.clone().into_bytes();
        bytes.push(b'\r');
        Ok(self.approved(text, bytes, None))
    }

    /// Whether a write may go: `2E <as-built DID> <data>` to the module the last ATSH named, when
    /// that write is proven or `simulated` says the transport is a simulated vehicle; and the
    /// extended session, to a module with a proven write that needs it.
    pub(crate) fn check_write(&self, payload: &[u8], simulated: bool) -> Result<(), Refusal> {
        if self.monitoring {
            return Err(Refusal::Monitoring);
        }
        if !self.auto_formatting {
            return Err(Refusal::NoAutoFormatting);
        }
        let request = self.header.ok_or(Refusal::NoHeader)?;
        if payload == EXTENDED_SESSION {
            let needed = |w: &ProvenWrite| w.request == request && w.extended_session;
            return if simulated || self.proven.iter().any(needed) {
                Ok(())
            } else {
                Err(Refusal::Service {
                    sid: payload[0],
                    name: service_name(payload[0]),
                })
            };
        }
        let &[sid, hi, lo, _, ..] = payload else {
            return Err(Refusal::Form {
                sid: payload.first().copied().unwrap_or(0),
                reason: "a write is 2E, a 2-byte DID and its data",
            });
        };
        if sid != WRITE_DATA_BY_IDENTIFIER {
            return Err(Refusal::Service {
                sid,
                name: service_name(sid),
            });
        }
        let did = u16::from_be_bytes([hi, lo]);
        if !WRITABLE_DIDS.contains(&did) {
            return Err(Refusal::Form {
                sid,
                reason: "only as-built blocks (DE00 to DEFF) may be written",
            });
        }
        if payload.len() > MAX_WRITE_BYTES {
            return Err(Refusal::TooLong {
                bytes: payload.len(),
                limit: MAX_WRITE_BYTES,
            });
        }
        let proven = |w: &ProvenWrite| (w.request, w.did) == (request, did);
        if !simulated && !self.proven.iter().any(proven) {
            return Err(Refusal::Unproven { request, did });
        }
        Ok(())
    }

    /// The single space that stops monitoring; the adapter discards it.
    pub fn approve_interrupt(&mut self) -> Result<Approved, Refusal> {
        if !self.monitoring {
            return Err(Refusal::Monitoring);
        }
        Ok(self.approved(" ".into(), vec![b' '], Some(Widen::MonitoringOver)))
    }

    fn approved(&mut self, text: String, bytes: Vec<u8>, widens: Option<Widen>) -> Approved {
        self.approvals += 1;
        Approved {
            text,
            bytes,
            widens,
            seq: self.approvals,
        }
    }

    /// The transport took `line` whole, so what it tells the adapter now holds, unless another
    /// line was approved after it.
    pub fn delivered(&mut self, line: &Approved) {
        if line.seq != self.approvals {
            return;
        }
        match line.widens {
            Some(Widen::AutoFormatting) => self.auto_formatting = true,
            Some(Widen::Silent) => self.silent = true,
            Some(Widen::MonitoringOver) => self.monitoring = false,
            Some(Widen::Segmentation) => self.segmentation = true,
            Some(Widen::Header(id)) => self.header = Some(id),
            None => {}
        }
    }

    /// The adapter left monitoring by itself (it printed its prompt).
    pub fn monitoring_ended(&mut self) {
        self.monitoring = false;
    }

    /// Whether the adapter may be monitoring: an STMA was approved and no interrupt delivered
    /// since, nor the adapter's prompt seen.
    pub fn monitoring(&self) -> bool {
        self.monitoring
    }

    /// Checks an adapter command, narrows the state it narrows, and says what it widens.
    fn adapter_command(&mut self, text: &str) -> Result<Option<Widen>, Refusal> {
        let allowed = ADAPTER_COMMANDS.contains(&text)
            || ADAPTER_COMMANDS_WITH_ARGUMENT
                .iter()
                .any(|(name, arg)| text.strip_prefix(name).is_some_and(|a| arg.accepts(a)));
        if !allowed {
            if text != "STSLEEP" && SAVES_TO_ADAPTER.iter().any(|p| text.starts_with(p)) {
                return Err(Refusal::SavesToAdapter(text.to_string()));
            }
            return Err(Refusal::AdapterCommand(text.to_string()));
        }
        Ok(match text {
            // A reset restores whatever defaults the adapter has stored, which may differ.
            "ATZ" | "ATWS" => {
                self.auto_formatting = false;
                self.silent = false;
                self.segmentation = false;
                self.header = None;
                None
            }
            "ATCAF1" => Some(Widen::AutoFormatting),
            "ATCAF0" => {
                self.auto_formatting = false;
                None
            }
            "STCMM0" => Some(Widen::Silent),
            "STCSEGT1" => Some(Widen::Segmentation),
            "STMA" if !self.silent => return Err(Refusal::NotSilent),
            "STMA" => {
                self.monitoring = true;
                None
            }
            _ => match text.strip_prefix("ATSH") {
                Some(id) => {
                    self.header = None;
                    u16::from_str_radix(id, 16).ok().map(Widen::Header)
                }
                None => None,
            },
        })
    }

    fn request(&self, text: &str) -> Result<(), Refusal> {
        if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Refusal::AdapterCommand(text.to_string()));
        }
        if !text.len().is_multiple_of(2) {
            return Err(Refusal::OddHex(text.to_string()));
        }
        if !self.auto_formatting {
            return Err(Refusal::NoAutoFormatting);
        }
        let bytes: Vec<u8> = (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap_or(0))
            .collect();
        check_request(&bytes)
    }
}

/// The read allowlist for request bytes: OBD modes 01, 03, 07, 09, 0A and UDS 0x22, 0x19.
pub fn check_request(bytes: &[u8]) -> Result<(), Refusal> {
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(Refusal::TooLong {
            bytes: bytes.len(),
            limit: MAX_REQUEST_BYTES,
        });
    }
    let Some(&sid) = bytes.first() else {
        return Err(Refusal::Empty);
    };
    let form = |reason| Err(Refusal::Form { sid, reason });
    match (sid, bytes.len()) {
        (0x01, 2..=7) => Ok(()),
        (0x01, _) => form("mode 01 takes one to six PIDs"),
        (0x03 | 0x07 | 0x0A, 1) => Ok(()),
        (0x03 | 0x07 | 0x0A, _) => form("DTC modes take no data"),
        (0x09, 2) => Ok(()),
        (0x09, _) => form("mode 09 takes one PID"),
        (0x22, 3 | 5 | 7) => Ok(()),
        (0x22, _) => form("ReadDataByIdentifier takes one to three 2-byte DIDs"),
        (0x19, _) => match (bytes.get(1), bytes.len()) {
            (Some(0x01 | 0x02), 3) | (Some(0x03 | 0x0A), 2) | (Some(0x04 | 0x06), 6) => Ok(()),
            _ => form("ReadDTCInformation sub-function or length not on the allowlist"),
        },
        _ => Err(Refusal::Service {
            sid,
            name: service_name(sid),
        }),
    }
}

/// Names for refusal messages only; the decision is the allowlist above.
pub fn service_name(sid: u8) -> &'static str {
    match sid {
        0x02 => "OBD freeze frame",
        0x04 => "OBD clear DTCs",
        0x05 => "OBD oxygen sensor tests",
        0x06 => "OBD on-board monitoring results",
        0x08 => "OBD control of an on-board system",
        0x10 => "DiagnosticSessionControl",
        0x11 => "ECUReset",
        0x14 => "ClearDiagnosticInformation",
        0x23 => "ReadMemoryByAddress",
        0x24 => "ReadScalingDataByIdentifier",
        0x27 => "SecurityAccess",
        0x28 => "CommunicationControl",
        0x2A => "ReadDataByPeriodicIdentifier",
        0x2C => "DynamicallyDefineDataIdentifier",
        0x2E => "WriteDataByIdentifier",
        0x2F => "InputOutputControlByIdentifier",
        0x31 => "RoutineControl",
        0x34 => "RequestDownload",
        0x35 => "RequestUpload",
        0x36 => "TransferData",
        0x37 => "RequestTransferExit",
        0x38 => "RequestFileTransfer",
        0x3B => "WriteDataByLocalIdentifier",
        0x3D => "WriteMemoryByAddress",
        0x3E => "TesterPresent, not needed: every read runs in the default session",
        0x85 => "ControlDTCSetting",
        0x86 => "ResponseOnEvent",
        0x87 => "LinkControl",
        _ => "not a read on the allowlist",
    }
}

impl Argument {
    fn accepts(self, arg: &str) -> bool {
        let id = |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_hexdigit());
        match self {
            Argument::CanId => id(arg),
            Argument::CanIdPattern => {
                arg.len() == 3 && arg.bytes().all(|b| b.is_ascii_hexdigit() || b == b'X')
            }
            Argument::CanIdPair => arg.split_once(',').is_some_and(|(tx, rx)| id(tx) && id(rx)),
            Argument::TimeoutMs => {
                (1..=4).contains(&arg.len())
                    && arg.bytes().all(|b| b.is_ascii_digit())
                    && arg.parse::<u32>().is_ok_and(|ms| (1..=5000).contains(&ms))
            }
        }
    }
}

/// The adapter ignores spaces and case, so the guard judges the line in that form and sends it so.
fn normalise(line: &str) -> Result<String, Refusal> {
    if let Some(c) = line
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == ' ' || *c == ','))
    {
        return Err(Refusal::Character(c));
    }
    let text: String = line
        .chars()
        .filter(|c| *c != ' ')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if text.is_empty() {
        return Err(Refusal::Empty);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Approves a line and delivers it, as a write that succeeds does.
    fn send(g: &mut ReadOnlyGuard, line: &str) {
        let a = g.approve(line).unwrap();
        g.delivered(&a);
    }

    fn ready() -> ReadOnlyGuard {
        let mut g = ReadOnlyGuard::new();
        send(&mut g, "ATCAF1");
        g
    }

    fn refused(g: &mut ReadOnlyGuard, line: &str) -> Refusal {
        match g.approve(line) {
            Ok(a) => panic!("{line:?} was approved as {:?}", a.text()),
            Err(r) => r,
        }
    }

    #[test]
    fn every_listed_adapter_command_passes() {
        let mut g = ReadOnlyGuard::new();
        for c in ADAPTER_COMMANDS.iter().filter(|c| **c != "STMA") {
            assert!(g.approve(c).is_ok(), "{c}");
        }
        for c in [
            "ATSH7E0",
            "ATSH 7DF",
            "ATCRA7EX",
            "ATCRA72E",
            "STCFCPA7E0,7E8",
            "STPTO300",
        ] {
            assert!(g.approve(c).is_ok(), "{c}");
        }
    }

    #[test]
    fn approved_text_is_normalised_and_ends_in_cr() {
        let a = ReadOnlyGuard::new().approve("at sh 7e0").unwrap();
        assert_eq!(a.text(), "ATSH7E0");
        assert_eq!(a.as_bytes(), b"ATSH7E0\r");
    }

    #[test]
    fn allowed_reads_pass() {
        let mut g = ready();
        for r in [
            "0100",
            "010C0D",
            "03",
            "07",
            "0A",
            "0902",
            "22F188",
            "22DE00",
            "22F188F113",
            "1902FF",
            "190108",
            "1903",
            "190A",
            "1904123456FF",
            "1906123456FF",
            "22 F1 88",
        ] {
            assert!(g.approve(r).is_ok(), "{r}");
        }
    }

    #[test]
    fn session_control_is_refused() {
        let mut g = ready();
        for r in ["1001", "1002", "1003", "1081"] {
            assert!(
                matches!(refused(&mut g, r), Refusal::Service { sid: 0x10, .. }),
                "{r}"
            );
        }
    }

    #[test]
    fn security_access_is_refused() {
        let mut g = ready();
        for r in ["2701", "2702112233", "2703", "2704AABBCC"] {
            assert!(
                matches!(refused(&mut g, r), Refusal::Service { sid: 0x27, .. }),
                "{r}"
            );
        }
    }

    #[test]
    fn write_data_by_identifier_is_refused() {
        let mut g = ready();
        for r in ["2EDE00", "2EDE0011223344", "2E F1 90 31"] {
            assert!(
                matches!(refused(&mut g, r), Refusal::Service { sid: 0x2E, .. }),
                "{r}"
            );
        }
    }

    #[test]
    fn a_write_needs_a_simulated_vehicle_or_a_proven_entry() {
        const PROVEN: (u16, u16) = (0x726, 0xDE0D);
        let listed: Vec<_> = PROVEN_WRITES.iter().map(|w| (w.request, w.did)).collect();
        assert_eq!(listed, [PROVEN], "every other write is unproven");
        let write = [0x2E, 0xDE, 0x0B, 0x01, 0x4B, 0x0A, 0x8F];
        let mut g = ready();
        assert_eq!(g.approve_write(&write, true), Err(Refusal::NoHeader));
        send(&mut g, "ATSH726");
        for did in 0xDE00..=0xDEFFu16 {
            let [hi, lo] = did.to_be_bytes();
            let answer = g.approve_write(&[0x2E, hi, lo, 0x00], false);
            if did == PROVEN.1 {
                assert!(answer.is_ok());
                continue;
            }
            assert_eq!(
                answer,
                Err(Refusal::Unproven {
                    request: 0x726,
                    did
                })
            );
        }
        let a = g.approve_write(&write, true).unwrap();
        assert_eq!(a.as_bytes(), b"2EDE0B014B0A8F\r");
        // Only as-built blocks and only this service, simulated or not.
        for other in [
            &[0x2E, 0xF1, 0x90, 0x31][..],
            &[0x2E, 0xDF, 0x00, 0x31],
            &[0x2E, 0xDE, 0x0B],
            &[0x31, 0x01, 0xFF, 0x00],
            &[0x27, 0x01, 0x00, 0x00],
            &[],
        ] {
            assert!(g.approve_write(other, true).is_err(), "{other:02X?}");
        }
        send(&mut g, "ATZ");
        assert_eq!(
            g.approve_write(&write, true),
            Err(Refusal::NoAutoFormatting)
        );
        send(&mut g, "ATCAF1");
        assert_eq!(g.approve_write(&write, true), Err(Refusal::NoHeader));
        // An ATSH that never reached the adapter names no module.
        let _undelivered = g.approve("ATSH726").unwrap();
        assert_eq!(g.approve_write(&write, true), Err(Refusal::NoHeader));
    }

    #[test]
    fn the_extended_session_opens_only_where_a_proven_write_needs_it() {
        const ENTRY: ProvenWrite = ProvenWrite {
            vehicle: "a",
            request: 0x726,
            did: 0xDE0D,
            bytes: &[],
            extended_session: true,
            evidence: "a test",
        };
        const WITHOUT: ProvenWrite = ProvenWrite {
            request: 0x720,
            extended_session: false,
            ..ENTRY
        };
        let mut g = ReadOnlyGuard::proving(&[ENTRY, WITHOUT]);
        send(&mut g, "ATCAF1");
        assert_eq!(
            g.approve_write(&EXTENDED_SESSION, false),
            Err(Refusal::NoHeader)
        );
        send(&mut g, "ATSH726");
        let a = g.approve_write(&EXTENDED_SESSION, false).unwrap();
        assert_eq!(a.as_bytes(), b"1003\r");
        // No other session, and not through the door for reads.
        for other in [
            &[0x10, 0x01][..],
            &[0x10, 0x02],
            &[0x10, 0x83],
            &[0x10, 0x03, 0x00, 0x00],
            &[0x27, 0x01],
        ] {
            assert!(g.approve_write(other, true).is_err(), "{other:02X?}");
        }
        assert!(matches!(
            refused(&mut g, "1003"),
            Refusal::Service { sid: 0x10, .. }
        ));
        for module in ["ATSH720", "ATSH760"] {
            send(&mut g, module);
            assert!(matches!(
                g.approve_write(&EXTENDED_SESSION, false),
                Err(Refusal::Service { sid: 0x10, .. })
            ));
            assert!(g.approve_write(&EXTENDED_SESSION, true).is_ok());
        }
    }

    #[test]
    fn a_write_over_one_frame_needs_segmentation() {
        const PROVEN: &[ProvenWrite] = &[ProvenWrite {
            vehicle: "a",
            request: 0x726,
            did: 0xDE0D,
            bytes: &[],
            extended_session: false,
            evidence: "a test",
        }];
        let mut long = vec![0x2E, 0xDE, 0x0D];
        long.resize(13, 0x11);
        let mut g = ReadOnlyGuard::proving(PROVEN);
        send(&mut g, "ATCAF1");
        send(&mut g, "ATSH726");
        assert_eq!(g.approve_write(&long, false), Err(Refusal::NoSegmentation));
        assert!(g.approve_write(&long[..7], false).is_ok());
        // Told, but never delivered.
        let _undelivered = g.approve("STCSEGT1").unwrap();
        assert_eq!(g.approve_write(&long, false), Err(Refusal::NoSegmentation));
        send(&mut g, "STCSEGT1");
        assert!(g.approve_write(&long, false).is_ok());
        // The proof is of one block in one module.
        let mut other = long.clone();
        other[2] = 0x0E;
        assert!(matches!(
            g.approve_write(&other, false),
            Err(Refusal::Unproven { did: 0xDE0E, .. })
        ));
        // Reads stay within one frame.
        assert_eq!(
            refused(&mut g, "22F188F113F18C11"),
            Refusal::TooLong { bytes: 8, limit: 7 }
        );
        long.resize(MAX_WRITE_BYTES, 0);
        assert!(g.approve_write(&long, false).is_ok());
        long.push(0);
        assert!(matches!(
            g.approve_write(&long, false),
            Err(Refusal::TooLong { bytes: 512, .. })
        ));
        long.truncate(13);
        for c in ["ATZ", "ATCAF1", "ATSH726"] {
            send(&mut g, c);
        }
        assert_eq!(g.approve_write(&long, false), Err(Refusal::NoSegmentation));
    }

    #[test]
    fn routine_control_is_refused() {
        let mut g = ready();
        assert!(matches!(
            refused(&mut g, "3101FF00"),
            Refusal::Service { sid: 0x31, .. }
        ));
    }

    #[test]
    fn ecu_reset_is_refused() {
        let mut g = ready();
        for r in ["1101", "1181", "1103"] {
            assert!(
                matches!(refused(&mut g, r), Refusal::Service { sid: 0x11, .. }),
                "{r}"
            );
        }
    }

    #[test]
    fn clear_dtcs_is_refused() {
        let mut g = ready();
        assert!(matches!(
            refused(&mut g, "14FFFFFF"),
            Refusal::Service { sid: 0x14, .. }
        ));
        assert!(matches!(
            refused(&mut g, "04"),
            Refusal::Service { sid: 0x04, .. }
        ));
    }

    #[test]
    fn transfer_services_are_refused() {
        let mut g = ready();
        for (r, sid) in [
            ("340044", 0x34),
            ("350044", 0x35),
            ("360112", 0x36),
            ("37", 0x37),
        ] {
            assert_eq!(
                refused(&mut g, r),
                Refusal::Service {
                    sid,
                    name: service_name(sid)
                },
                "{r}"
            );
        }
    }

    #[test]
    fn tester_present_is_refused() {
        let mut g = ready();
        for r in ["3E00", "3E80"] {
            assert!(
                matches!(refused(&mut g, r), Refusal::Service { sid: 0x3E, .. }),
                "{r}"
            );
        }
    }

    #[test]
    fn other_services_are_refused() {
        let mut g = ready();
        for r in [
            "02000C",
            "0600",
            "0801",
            "2F123403",
            "3D11223344",
            "8502",
            "2800",
            "23112233",
        ] {
            assert!(matches!(refused(&mut g, r), Refusal::Service { .. }), "{r}");
        }
    }

    #[test]
    fn allowed_services_in_other_forms_are_refused() {
        let mut g = ready();
        for r in [
            "01", "0902FF", "0300", "22", "22F1", "22F188F1", "1902", "1914", "1982FF", "19",
        ] {
            assert!(matches!(refused(&mut g, r), Refusal::Form { .. }), "{r}");
        }
    }

    #[test]
    fn oversize_requests_are_refused() {
        let mut g = ready();
        assert_eq!(
            refused(&mut g, "22F188F113F18C11"),
            Refusal::TooLong { bytes: 8, limit: 7 }
        );
    }

    #[test]
    fn odd_hex_is_refused() {
        let mut g = ready();
        assert!(matches!(refused(&mut g, "22F1881"), Refusal::OddHex(_)));
    }

    #[test]
    fn requests_wait_for_auto_formatting() {
        let mut g = ReadOnlyGuard::new();
        assert_eq!(refused(&mut g, "0100"), Refusal::NoAutoFormatting);
        send(&mut g, "ATCAF1");
        assert!(g.approve("0100").is_ok());
        send(&mut g, "ATZ");
        assert_eq!(refused(&mut g, "0100"), Refusal::NoAutoFormatting);
        send(&mut g, "ATCAF1");
        send(&mut g, "ATCAF0");
        assert_eq!(refused(&mut g, "0100"), Refusal::NoAutoFormatting);
        assert_eq!(refused(&mut g, "0110"), Refusal::NoAutoFormatting);
    }

    #[test]
    fn a_line_that_widens_the_state_counts_only_once_delivered() {
        let mut g = ReadOnlyGuard::new();
        // A write that failed: ATCAF1 approved, never delivered.
        let caf = g.approve("ATCAF1").unwrap();
        assert_eq!(refused(&mut g, "0100"), Refusal::NoAutoFormatting);
        g.delivered(&caf);
        assert!(g.approve("0100").is_ok());
        // A delivery after a later approval changes nothing.
        let mut g = ReadOnlyGuard::new();
        let caf = g.approve("ATCAF1").unwrap();
        g.approve("ATI").unwrap();
        g.delivered(&caf);
        assert_eq!(refused(&mut g, "0100"), Refusal::NoAutoFormatting);
        let mut g = ready();
        let _undelivered = g.approve("STCMM0").unwrap();
        assert_eq!(refused(&mut g, "STMA"), Refusal::NotSilent);
    }

    #[test]
    fn monitoring_ends_only_when_the_interrupt_is_delivered() {
        let mut g = ready();
        send(&mut g, "STCMM0");
        // An STMA whose write failed may have reached the adapter: taken as monitoring.
        let _stma = g.approve("STMA").unwrap();
        assert!(g.monitoring());
        assert_eq!(refused(&mut g, "ATZ"), Refusal::Monitoring);
        // An interrupt whose write failed leaves it so, and may be tried again.
        let _failed = g.approve_interrupt().unwrap();
        assert!(g.monitoring());
        assert_eq!(refused(&mut g, "ATZ"), Refusal::Monitoring);
        let stop = g.approve_interrupt().unwrap();
        g.delivered(&stop);
        assert!(!g.monitoring());
        assert!(g.approve("ATZ").is_ok());
    }

    #[test]
    fn line_breaks_and_other_characters_are_refused() {
        let mut g = ready();
        for (line, c) in [
            ("22F188\r2EDE00", '\r'),
            ("22F188\n", '\n'),
            ("ATSH7E0|2E", '|'),
            ("STPX h:7E0", ':'),
            ("AT@3ABCDEFGHIJKL", '@'),
            ("22F188\0", '\0'),
        ] {
            assert_eq!(refused(&mut g, line), Refusal::Character(c), "{line:?}");
        }
    }

    #[test]
    fn empty_lines_are_refused() {
        let mut g = ready();
        assert_eq!(refused(&mut g, ""), Refusal::Empty);
        assert_eq!(refused(&mut g, "   "), Refusal::Empty);
    }

    #[test]
    fn commands_that_save_to_the_adapter_are_refused() {
        let mut g = ReadOnlyGuard::new();
        for c in [
            "ATSP6",
            "ATSP0",
            "ATSP00",
            "ATPP0CSV23",
            "ATPP24OFF",
            "ATPPFFON",
            "ATSD12",
            "STSATIX",
            "STSDIX",
            "STWBR",
            "STRSTNVM",
            "STSAVCAL",
            "STVCAL 12",
            "STBTDNX",
            "STSLCS",
        ] {
            assert!(
                matches!(refused(&mut g, c), Refusal::SavesToAdapter(_)),
                "{c}"
            );
        }
    }

    #[test]
    fn other_adapter_commands_are_refused() {
        let mut g = ReadOnlyGuard::new();
        for c in [
            "ATAL",
            "ATCFC0",
            "ATD",
            "ATTP6",
            "STP31",
            "STP61",
            "STPBR250000",
            "STCSEGT0",
            "STCSEGR1",
            "STCMM1",
            "STCMM2",
            "STM",
            "ATMA",
            "STSLEEP",
            "ATBRD08",
            "STBR2000000",
            "STSBR921600",
            "ATSH7E",
            "ATSH18DAF110",
            "ATCRA",
            "STCFCPA7E0",
            "STPTO0",
            "STPTO6000",
            "STPTO99999",
            "STUFC0",
            "ATR0",
            "STPPMA",
        ] {
            assert!(
                matches!(refused(&mut g, c), Refusal::AdapterCommand(_)),
                "{c}"
            );
        }
    }

    #[test]
    fn monitoring_needs_receive_only_mode_and_ends_with_one_interrupt() {
        let mut g = ready();
        assert_eq!(refused(&mut g, "STMA"), Refusal::NotSilent);
        assert_eq!(g.approve_interrupt(), Err(Refusal::Monitoring));
        send(&mut g, "STCMM0");
        send(&mut g, "STMA");
        assert_eq!(refused(&mut g, "0100"), Refusal::Monitoring);
        let stop = g.approve_interrupt().unwrap();
        assert_eq!(stop.as_bytes(), b" ");
        g.delivered(&stop);
        assert_eq!(g.approve_interrupt(), Err(Refusal::Monitoring));
        send(&mut g, "ATZ");
        assert_eq!(refused(&mut g, "STMA"), Refusal::NotSilent);
    }
}
