//! The read-only guard: the one boundary every byte sent to the adapter crosses.
//!
//! A [`Transport`](crate::transport::Transport) writes only an [`Approved`] line, and only
//! [`ReadOnlyGuard::approve`] makes one, so no caller can reach the adapter around these rules.
//! Everything not on the allowlists below is refused, and the refusal says why.
//!
//! Writes have one way through, [`ReadOnlyGuard::approve_write`], and it opens only with a
//! [`WriteGrant`]: the vehicle and the digits of its blocks that may change. The guard holds each
//! write against the VIN and the block it saw read itself, so nothing else can move.

use std::collections::{BTreeMap, BTreeSet};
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

/// The vehicles that may be written to, by profile id.
pub const WRITABLE_VEHICLES: &[&str] = &["ford-f150-2016"];

/// The modules never written to, by request ID, and what they run (docs/decisions.md, 6).
pub const LOCKED_MODULES: &[(u16, &str)] = &[
    (0x730, "steering"),
    (0x737, "airbags"),
    (0x751, "airbags"),
    (0x760, "brakes"),
];

/// What runs on a module that is never written to.
pub fn locked_module(request: u16) -> Option<&'static str> {
    LOCKED_MODULES
        .iter()
        .find(|(r, _)| *r == request)
        .map(|(_, what)| *what)
}

/// What may be written: one vehicle, and the digits of its as-built blocks that may change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteGrant {
    vin: String,
    /// By module and DID, the bits of each byte that may change.
    open: BTreeMap<(u16, u16), Vec<u8>>,
}

impl WriteGrant {
    /// Opens nothing yet. None for a vehicle that is not written to, or with no whole VIN.
    pub fn new(vehicle: &str, vin: &str) -> Option<WriteGrant> {
        let whole = vin.len() == VIN_LENGTH && vin.bytes().all(|b| b.is_ascii_alphanumeric());
        (WRITABLE_VEHICLES.contains(&vehicle) && whole).then(|| WriteGrant {
            vin: vin.to_ascii_uppercase(),
            open: BTreeMap::new(),
        })
    }

    /// Opens the given bits, 1 to 0xF, of one hex digit of a block, counted from 0. A locked module
    /// stays shut.
    pub fn open_digit(&mut self, request: u16, did: u16, digit: usize, bits: u8) {
        if locked_module(request).is_some() {
            return;
        }
        let open = self.open.entry((request, did)).or_default();
        if open.len() <= digit / 2 {
            open.resize(digit / 2 + 1, 0);
        }
        let bits = bits & 0x0F;
        open[digit / 2] |= if digit.is_multiple_of(2) {
            bits << 4
        } else {
            bits
        };
    }

    /// Whether going from `old` to `new` changes open digits only.
    pub fn covers(&self, request: u16, did: u16, old: &[u8], new: &[u8]) -> bool {
        if old.len() != new.len() || locked_module(request).is_some() {
            return false;
        }
        self.open.get(&(request, did)).is_some_and(|bits| {
            old.iter()
                .zip(new)
                .enumerate()
                .all(|(i, (a, b))| (a ^ b) & !bits.get(i).copied().unwrap_or(0) == 0)
        })
    }

    fn opens_module(&self, request: u16) -> bool {
        self.open.keys().any(|(r, _)| *r == request)
    }
}

const VIN_LENGTH: usize = 17;

/// OBD 09 02, the vehicle's VIN.
const READ_VIN: [u8; 2] = [0x09, 0x02];
const READ_DATA_BY_IDENTIFIER: u8 = 0x22;

/// The as-built blocks, the only identifiers a write may name.
pub const WRITABLE_DIDS: std::ops::RangeInclusive<u16> = 0xDE00..=0xDEFF;

const WRITE_DATA_BY_IDENTIFIER: u8 = 0x2E;

/// The one session request there is: DiagnosticSessionControl, extendedDiagnosticSession.
pub const EXTENDED_SESSION: [u8; 2] = [0x10, 0x03];

const SECURITY_ACCESS: u8 = 0x27;

/// Asks a module for the seed of its configuration unlock (level 3).
pub const CONFIGURATION_SEED: [u8; 2] = [SECURITY_ACCESS, 0x03];

/// The sub-function that answers that seed with a key.
pub const CONFIGURATION_KEY: u8 = 0x04;

/// The modules that take a configuration write only once unlocked, by request ID, with the secret
/// their key is made from (docs/map/protocol.md, 3). None of [`LOCKED_MODULES`] belongs here.
const UNLOCKS: &[(u16, [u8; 5])] = &[(0x720, [0x00, 0x00, 0x4E, 0x65, 0x6F])];

/// Whether a module wants the configuration unlock and its key is known.
pub fn unlocks(request: u16) -> bool {
    secret(request).is_some()
}

fn secret(request: u16) -> Option<[u8; 5]> {
    UNLOCKS.iter().find(|(r, _)| *r == request).map(|(_, s)| *s)
}

/// The key a module at `request` expects for a seed, if its secret is known.
pub fn configuration_key(request: u16, seed: [u8; 3]) -> Option<[u8; 3]> {
    secret(request).map(|s| ford_key(seed, s))
}

/// Ford's three-byte key: the seed, then the secret, each byte lowest bit first, clocked through
/// a 24-bit Galois shift register whose last state is dealt out in another order.
fn ford_key(seed: [u8; 3], secret: [u8; 5]) -> [u8; 3] {
    let mut state: u32 = 0x00C5_41A9;
    for byte in seed.iter().chain(&secret) {
        for bit in 0..8 {
            let feedback = (state ^ u32::from(byte >> bit)) & 1;
            state >>= 1;
            if feedback == 1 {
                state ^= 0x0090_9028;
            }
        }
    }
    let nibble = |n: u32| ((state >> (4 * n)) & 0xF) as u8;
    [
        nibble(2) << 4 | nibble(1),
        nibble(3) << 4 | nibble(5),
        nibble(0) << 4 | nibble(4),
    ]
}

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
    /// A write to a module of [`LOCKED_MODULES`].
    LockedModule(u16),
    /// A write to a block no [`WriteGrant`] opens.
    NotOpen {
        request: u16,
        did: u16,
    },
    /// A write that would change a digit the grant does not open.
    OutsideGrant {
        request: u16,
        did: u16,
    },
    /// The vehicle has not given the grant's VIN since the last reset.
    OtherVehicle,
    /// The block has not been read since the last write, so what would change is not known.
    NotRead {
        request: u16,
        did: u16,
    },
    /// A write before the adapter was told which module to send to.
    NoHeader,
    /// An unlock of a module whose key is not known.
    NoKey(u16),
    /// A key that does not answer the seed the module just gave.
    WrongKey(u16),
    /// The module refused a key on this link, so it is not sent another.
    KeyRefused(u16),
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
            Refusal::LockedModule(request) => write!(
                f,
                "module {request:03X} runs the {}, which are never written to",
                locked_module(*request).unwrap_or("vehicle's safety")
            ),
            Refusal::NotOpen { request, did } => {
                write!(
                    f,
                    "block {did:04X} of module {request:03X} is not open to change"
                )
            }
            Refusal::OutsideGrant { request, did } => write!(
                f,
                "it would change a locked part of block {did:04X} of module {request:03X}"
            ),
            Refusal::OtherVehicle => write!(f, "the vehicle has not named itself as the right one"),
            Refusal::NotRead { request, did } => write!(
                f,
                "block {did:04X} of module {request:03X} was not read just before"
            ),
            Refusal::NoHeader => write!(f, "write before ATSH named a module"),
            Refusal::NoKey(request) => {
                write!(f, "no unlock key is known for module {request:03X}")
            }
            Refusal::WrongKey(request) => write!(
                f,
                "the key does not answer the seed module {request:03X} just gave"
            ),
            Refusal::KeyRefused(request) => write!(
                f,
                "module {request:03X} refused the unlock key, and it is not sent again on this connection"
            ),
        }
    }
}

impl std::error::Error for Refusal {}

/// The guard's state is what the adapter must have been told before a class of line is safe,
/// kept on the safe side of what it may have been told: a flag narrows when the line that narrows
/// it is approved, and widens only when the line that widens it is delivered with no approval
/// since. So a write that fails leaves the narrower state: after a failed STMA or interrupt the
/// adapter is taken as maybe monitoring.
#[derive(Debug, Default)]
pub struct ReadOnlyGuard {
    /// What may be written, until the next reset.
    grant: Option<WriteGrant>,
    /// The VIN the vehicle last gave, and the as-built block last read, by module and DID.
    vin: Option<String>,
    block: Option<(u16, u16, Vec<u8>)>,
    /// The seed a module last gave, until its key is sent, and the modules that refused a key.
    seed: Option<(u16, [u8; 3])>,
    key_refused: BTreeSet<u16>,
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

impl ReadOnlyGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets writes within the grant through until the next reset, or shuts them all out again.
    pub fn grant(&mut self, grant: Option<WriteGrant>) {
        self.grant = grant;
    }

    /// A request is about to go out: what it asks for is not known until it is answered.
    pub(crate) fn asking(&mut self, payload: &[u8]) {
        if payload == READ_VIN {
            self.vin = None;
        }
        if payload.first() == Some(&READ_DATA_BY_IDENTIFIER) {
            self.block = None;
        }
        if payload == CONFIGURATION_SEED {
            self.seed = None;
        }
    }

    /// Takes the VIN, the as-built block or the seed out of the answer to a request.
    pub(crate) fn answered(&mut self, payload: &[u8], message: &[u8]) {
        match (payload, message) {
            // The count byte before the VIN may be missing.
            (p, [0x49, 0x02, 0x01, vin @ ..] | [0x49, 0x02, vin @ ..])
                if p == READ_VIN && vin.len() == VIN_LENGTH =>
            {
                self.vin = String::from_utf8(vin.to_ascii_uppercase()).ok();
            }
            (&[READ_DATA_BY_IDENTIFIER, hi, lo], [0x62, h, l, data @ ..])
                if (hi, lo) == (*h, *l)
                    && WRITABLE_DIDS.contains(&u16::from_be_bytes([hi, lo])) =>
            {
                let did = u16::from_be_bytes([hi, lo]);
                self.block = self.header.map(|request| (request, did, data.to_vec()));
            }
            (p, &[0x67, 0x03, a, b, c]) if p == CONFIGURATION_SEED => {
                self.seed = self.header.map(|request| (request, [a, b, c]));
            }
            // Invalid key, too many attempts, wait before the next.
            ([SECURITY_ACCESS, ..], [0x7F, SECURITY_ACCESS, 0x35..=0x37]) => {
                self.key_refused.extend(self.header);
            }
            _ => {}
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
    pub(crate) fn approve_write(&mut self, payload: &[u8]) -> Result<Approved, Refusal> {
        self.check_write(payload)?;
        if payload.len() > MAX_REQUEST_BYTES && !self.segmentation {
            return Err(Refusal::NoSegmentation);
        }
        if payload[0] == WRITE_DATA_BY_IDENTIFIER {
            // Each write needs a read of its own before it.
            self.block = None;
        }
        if payload.starts_with(&[SECURITY_ACCESS, CONFIGURATION_KEY]) {
            // Each key needs a seed of its own.
            self.seed = None;
        }
        let text = crate::replay::to_hex(payload);
        let mut bytes = text.clone().into_bytes();
        bytes.push(b'\r');
        Ok(self.approved(text, bytes, None))
    }

    /// Whether a write may go: `2E <as-built DID> <data>` to the module the last ATSH named, on the
    /// grant's vehicle, changing only digits the grant opens in the block as it was just read; and
    /// the extended session and, where its key is known, the configuration unlock, to a module the
    /// grant opens a block of.
    pub(crate) fn check_write(&self, payload: &[u8]) -> Result<(), Refusal> {
        if self.monitoring {
            return Err(Refusal::Monitoring);
        }
        if !self.auto_formatting {
            return Err(Refusal::NoAutoFormatting);
        }
        let request = self.header.ok_or(Refusal::NoHeader)?;
        if locked_module(request).is_some() {
            return Err(Refusal::LockedModule(request));
        }
        let grant = self.grant.as_ref();
        let right_vehicle = grant.is_some_and(|g| self.vin.as_ref() == Some(&g.vin));
        let unlock = payload.first() == Some(&SECURITY_ACCESS);
        if payload == EXTENDED_SESSION || unlock {
            return if !grant.is_some_and(|g| g.opens_module(request)) {
                Err(Refusal::Service {
                    sid: payload[0],
                    name: service_name(payload[0]),
                })
            } else if !right_vehicle {
                Err(Refusal::OtherVehicle)
            } else if unlock {
                self.check_unlock(request, payload)
            } else {
                Ok(())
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
        let grant = grant
            .filter(|g| g.opens_module(request))
            .ok_or(Refusal::NotOpen { request, did })?;
        if !right_vehicle {
            return Err(Refusal::OtherVehicle);
        }
        let held = match &self.block {
            Some((r, d, data)) if (*r, *d) == (request, did) => data,
            _ => return Err(Refusal::NotRead { request, did }),
        };
        if !grant.covers(request, did, held, &payload[3..]) {
            return Err(Refusal::OutsideGrant { request, did });
        }
        Ok(())
    }

    /// The unlock's two steps: `27 03` for a seed, then `27 04` with the one key that answers it.
    fn check_unlock(&self, request: u16, payload: &[u8]) -> Result<(), Refusal> {
        if !unlocks(request) {
            return Err(Refusal::NoKey(request));
        }
        if self.key_refused.contains(&request) {
            return Err(Refusal::KeyRefused(request));
        }
        if payload == CONFIGURATION_SEED {
            return Ok(());
        }
        let &[SECURITY_ACCESS, CONFIGURATION_KEY, a, b, c] = payload else {
            return Err(Refusal::Form {
                sid: SECURITY_ACCESS,
                reason: "only the configuration unlock (03 and 04) may be sent",
            });
        };
        let seed = self.seed.filter(|(r, _)| *r == request).map(|(_, s)| s);
        if seed.and_then(|s| configuration_key(request, s)) != Some([a, b, c]) {
            return Err(Refusal::WrongKey(request));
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
                self.grant = None;
                self.vin = None;
                self.block = None;
                self.seed = None;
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

    const VIN: &str = "1FTEW1CP4GKF12345";
    const FORD: &str = "ford-f150-2016";

    /// The whole of block DE0B and the last digit of DE0D's first byte, on the BCM.
    fn grant() -> WriteGrant {
        let mut grant = WriteGrant::new(FORD, VIN).unwrap();
        for digit in 0..10 {
            grant.open_digit(0x726, 0xDE0B, digit, 0xF);
        }
        grant.open_digit(0x726, 0xDE0D, 1, 0xF);
        grant
    }

    fn vin(g: &mut ReadOnlyGuard, vin: &str) {
        g.asking(&READ_VIN);
        g.answered(&READ_VIN, &[&[0x49, 0x02, 0x01], vin.as_bytes()].concat());
    }

    fn read(g: &mut ReadOnlyGuard, did: u16, data: &[u8]) {
        let [hi, lo] = did.to_be_bytes();
        g.asking(&[0x22, hi, lo]);
        g.answered(&[0x22, hi, lo], &[&[0x62, hi, lo], data].concat());
    }

    /// Ready to write DE0B of the BCM, which holds zeros.
    fn granted() -> ReadOnlyGuard {
        let mut g = ready();
        send(&mut g, "ATSH726");
        g.grant(Some(grant()));
        vin(&mut g, VIN);
        read(&mut g, 0xDE0B, &[0; 4]);
        g
    }

    const WRITE: [u8; 7] = [0x2E, 0xDE, 0x0B, 0x01, 0x4B, 0x0A, 0x8F];

    #[test]
    fn a_write_needs_a_grant_the_vin_and_a_read_of_its_own() {
        let mut g = granted();
        let a = g.approve_write(&WRITE).unwrap();
        assert_eq!(a.as_bytes(), b"2EDE0B014B0A8F\r");
        let not_read = Err(Refusal::NotRead {
            request: 0x726,
            did: 0xDE0B,
        });
        assert_eq!(g.approve_write(&WRITE), not_read, "one read, one write");
        read(&mut g, 0xDE0C, &[0; 4]);
        assert_eq!(g.approve_write(&WRITE), not_read, "another block");
        read(&mut g, 0xDE0B, &[0; 4]);
        send(&mut g, "ATSH720");
        send(&mut g, "ATSH726");
        assert!(g.check_write(&WRITE).is_ok());
        // Asked again and not answered.
        g.asking(&[0x22, 0xDE, 0x0B]);
        assert_eq!(g.approve_write(&WRITE), not_read);

        let mut g = granted();
        for other in ["1FTEW1CP4GKF12346", "1FTEW1CP4GKF1234"] {
            vin(&mut g, other);
            assert_eq!(g.approve_write(&WRITE), Err(Refusal::OtherVehicle));
        }
        vin(&mut g, VIN);
        assert!(g.check_write(&WRITE).is_ok());
        g.asking(&READ_VIN);
        assert_eq!(g.approve_write(&WRITE), Err(Refusal::OtherVehicle));

        let mut g = granted();
        g.grant(None);
        assert!(matches!(
            g.approve_write(&WRITE),
            Err(Refusal::NotOpen { .. })
        ));

        // A reset forgets all of it.
        let mut g = granted();
        send(&mut g, "ATZ");
        assert_eq!(g.approve_write(&WRITE), Err(Refusal::NoAutoFormatting));
        send(&mut g, "ATCAF1");
        assert_eq!(g.approve_write(&WRITE), Err(Refusal::NoHeader));
        send(&mut g, "ATSH726");
        assert!(matches!(
            g.approve_write(&WRITE),
            Err(Refusal::NotOpen { .. })
        ));
        // An ATSH that never reached the adapter names no module.
        let mut g = granted();
        let _undelivered = g.approve("ATSH726").unwrap();
        assert_eq!(g.approve_write(&WRITE), Err(Refusal::NoHeader));
    }

    #[test]
    fn only_open_digits_change() {
        let mut g = granted();
        let held = [0x12, 0x34, 0x56, 0x78];
        read(&mut g, 0xDE0D, &held);
        assert!(
            g.check_write(&[0x2E, 0xDE, 0x0D, 0x1F, 0x34, 0x56, 0x78])
                .is_ok()
        );
        for new in [
            &[0x22, 0x34, 0x56, 0x78][..],
            &[0x1F, 0x35, 0x56, 0x78],
            &[0x1F, 0x34, 0x56, 0x79],
            // Another length is another block.
            &[0x1F, 0x34, 0x56],
        ] {
            let write = [&[0x2E, 0xDE, 0x0D], new].concat();
            assert_eq!(
                g.approve_write(&write),
                Err(Refusal::OutsideGrant {
                    request: 0x726,
                    did: 0xDE0D
                }),
                "{new:02X?}"
            );
        }
        // Digit 1 of DE0D is open whole; in digit 2 only its lowest bit is.
        let mut grant = grant();
        grant.open_digit(0x726, 0xDE0D, 2, 0x1);
        assert!(grant.covers(0x726, 0xDE0D, &held, &[0x12, 0x24, 0x56, 0x78]));
        assert!(!grant.covers(0x726, 0xDE0D, &held, &[0x12, 0x14, 0x56, 0x78]));
        // A block with nothing open, though it was read.
        read(&mut g, 0xDE0E, &held);
        assert!(matches!(
            g.approve_write(&[0x2E, 0xDE, 0x0E, 0x1F, 0x34, 0x56, 0x78]),
            Err(Refusal::OutsideGrant { did: 0xDE0E, .. })
        ));
        for other in [
            &[0x2E, 0xF1, 0x90, 0x31][..],
            &[0x2E, 0xDF, 0x00, 0x31],
            &[0x2E, 0xDE, 0x0B],
            &[0x31, 0x01, 0xFF, 0x00],
            &[0x27, 0x01, 0x00, 0x00],
            &[],
        ] {
            assert!(g.approve_write(other).is_err(), "{other:02X?}");
        }
    }

    #[test]
    fn no_grant_opens_a_locked_module_or_another_vehicle() {
        assert!(WriteGrant::new("dodge-durango-2016", VIN).is_none());
        assert!(WriteGrant::new(FORD, "").is_none());
        let listed: Vec<u16> = LOCKED_MODULES.iter().map(|(r, _)| *r).collect();
        assert_eq!(listed, [0x730, 0x737, 0x751, 0x760]);
        for module in listed {
            let mut grant = grant();
            for digit in 0..8 {
                grant.open_digit(module, 0xDE0B, digit, 0xF);
            }
            assert!(!grant.covers(module, 0xDE0B, &[0], &[1]));
            let mut g = granted();
            send(&mut g, &format!("ATSH{module:03X}"));
            g.grant(Some(grant));
            read(&mut g, 0xDE0B, &[0; 4]);
            for payload in [&WRITE[..], &EXTENDED_SESSION] {
                assert_eq!(g.approve_write(payload), Err(Refusal::LockedModule(module)));
            }
        }
    }

    #[test]
    fn the_extended_session_opens_only_on_a_granted_module() {
        let mut g = granted();
        let a = g.approve_write(&EXTENDED_SESSION).unwrap();
        assert_eq!(a.as_bytes(), b"1003\r");
        assert!(g.check_write(&WRITE).is_ok(), "the read still stands");
        // No other session, and not through the door for reads.
        for other in [
            &[0x10, 0x01][..],
            &[0x10, 0x02],
            &[0x10, 0x83],
            &[0x10, 0x03, 0x00, 0x00],
            &[0x27, 0x01],
        ] {
            assert!(g.approve_write(other).is_err(), "{other:02X?}");
        }
        assert!(matches!(
            refused(&mut g, "1003"),
            Refusal::Service { sid: 0x10, .. }
        ));
        send(&mut g, "ATSH720");
        assert!(matches!(
            g.approve_write(&EXTENDED_SESSION),
            Err(Refusal::Service { sid: 0x10, .. })
        ));
        send(&mut g, "ATSH726");
        vin(&mut g, "1FTEW1CP4GKF12346");
        assert_eq!(
            g.approve_write(&EXTENDED_SESSION),
            Err(Refusal::OtherVehicle)
        );
    }

    #[test]
    fn the_key_matches_the_published_example() {
        let secret = [0x00, 0x00, 0xFA, 0x5F, 0xC0];
        assert_eq!(ford_key([0x1F, 0x7C, 0x69], secret), [0x9A, 0x64, 0xCE]);
    }

    /// Ready to write DE00 of the instrument cluster.
    fn cluster() -> ReadOnlyGuard {
        let mut grant = WriteGrant::new(FORD, VIN).unwrap();
        grant.open_digit(0x720, 0xDE00, 0, 0xF);
        grant.open_digit(0x724, 0xDE00, 0, 0xF);
        let mut g = granted();
        g.grant(Some(grant));
        send(&mut g, "ATSH720");
        g
    }

    fn seed(g: &mut ReadOnlyGuard, seed: [u8; 3]) {
        g.approve_write(&CONFIGURATION_SEED).unwrap();
        g.asking(&CONFIGURATION_SEED);
        g.answered(&CONFIGURATION_SEED, &[&[0x67, 0x03][..], &seed].concat());
    }

    fn key(k: [u8; 3]) -> Vec<u8> {
        [&[0x27, 0x04][..], &k].concat()
    }

    #[test]
    fn an_unlock_takes_one_key_for_each_seed() {
        let s = [0x12, 0x34, 0x56];
        let right = configuration_key(0x720, s).unwrap();
        let mut g = cluster();
        let wrong = Err(Refusal::WrongKey(0x720));
        assert_eq!(g.approve_write(&key(right)), wrong, "no seed yet");
        seed(&mut g, s);
        assert_eq!(g.approve_write(&key([0; 3])), wrong);
        assert!(g.approve_write(&key(right)).is_ok());
        assert_eq!(g.approve_write(&key(right)), wrong, "one seed, one key");
        // A seed asked for and not answered leaves none.
        seed(&mut g, s);
        g.asking(&CONFIGURATION_SEED);
        assert_eq!(g.approve_write(&key(right)), wrong);
        // Another level, and a longer key.
        seed(&mut g, s);
        for other in [&[0x27, 0x01][..], &[0x27, 0x02, 1, 2, 3], &[0x27, 0x04]] {
            assert!(matches!(
                g.approve_write(other),
                Err(Refusal::Form { sid: 0x27, .. })
            ));
        }
        assert!(matches!(
            refused(&mut g, "2703"),
            Refusal::Service { sid: 0x27, .. }
        ));
        vin(&mut g, "1FTEW1CP4GKF12346");
        assert_eq!(
            g.approve_write(&CONFIGURATION_SEED),
            Err(Refusal::OtherVehicle)
        );
    }

    #[test]
    fn a_refused_key_is_the_last_one_sent() {
        for nrc in [0x35, 0x36, 0x37] {
            let mut g = cluster();
            seed(&mut g, [1, 2, 3]);
            let k = key(configuration_key(0x720, [1, 2, 3]).unwrap());
            g.approve_write(&k).unwrap();
            g.answered(&k, &[0x7F, 0x27, nrc]);
            assert_eq!(
                g.approve_write(&CONFIGURATION_SEED),
                Err(Refusal::KeyRefused(0x720))
            );
        }
    }

    #[test]
    fn only_a_granted_module_with_a_known_key_unlocks() {
        assert!(UNLOCKS.iter().all(|(r, _)| locked_module(*r).is_none()));
        let mut g = cluster();
        send(&mut g, "ATSH724");
        assert_eq!(
            g.approve_write(&CONFIGURATION_SEED),
            Err(Refusal::NoKey(0x724))
        );
        // Granted for the body computer only.
        let mut g = granted();
        send(&mut g, "ATSH720");
        assert!(matches!(
            g.approve_write(&CONFIGURATION_SEED),
            Err(Refusal::Service { sid: 0x27, .. })
        ));
        for (module, _) in LOCKED_MODULES {
            let mut g = cluster();
            send(&mut g, &format!("ATSH{module:03X}"));
            assert_eq!(
                g.approve_write(&CONFIGURATION_SEED),
                Err(Refusal::LockedModule(*module))
            );
        }
    }

    #[test]
    fn a_write_over_one_frame_needs_segmentation() {
        let mut grant = WriteGrant::new(FORD, VIN).unwrap();
        for digit in 0..2 * MAX_WRITE_BYTES {
            grant.open_digit(0x726, 0xDE0D, digit, 0xF);
        }
        let start = |g: &mut ReadOnlyGuard, bytes: usize| {
            for c in ["ATZ", "ATCAF1", "ATSH726"] {
                send(g, c);
            }
            g.grant(Some(grant.clone()));
            vin(g, VIN);
            read(g, 0xDE0D, &vec![0; bytes]);
        };
        let write = |bytes: usize| [&[0x2E, 0xDE, 0x0D][..], &vec![0x11; bytes]].concat();
        let mut g = ready();
        start(&mut g, 4);
        assert!(g.approve_write(&write(4)).is_ok());
        start(&mut g, 10);
        assert_eq!(g.approve_write(&write(10)), Err(Refusal::NoSegmentation));
        // Told, but never delivered.
        let _undelivered = g.approve("STCSEGT1").unwrap();
        assert_eq!(g.approve_write(&write(10)), Err(Refusal::NoSegmentation));
        send(&mut g, "STCSEGT1");
        assert!(g.approve_write(&write(10)).is_ok());
        // Reads stay within one frame.
        assert_eq!(
            refused(&mut g, "22F188F113F18C11"),
            Refusal::TooLong { bytes: 8, limit: 7 }
        );
        let most = MAX_WRITE_BYTES - 3;
        read(&mut g, 0xDE0D, &vec![0; most]);
        assert!(g.approve_write(&write(most)).is_ok());
        read(&mut g, 0xDE0D, &vec![0; most + 1]);
        assert!(matches!(
            g.approve_write(&write(most + 1)),
            Err(Refusal::TooLong { bytes: 512, .. })
        ));
        start(&mut g, 10);
        assert_eq!(g.approve_write(&write(10)), Err(Refusal::NoSegmentation));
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
