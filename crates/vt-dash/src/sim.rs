//! A simulated vehicle behind a simulated adapter: it speaks the STN/ELM command set and ISO-TP
//! the way the real one prints them, holds the data of a saved read, and can be made to fail in
//! the ways a write can fail. A write to it goes through the same guard as one to a real vehicle.

use crate::vehicle::Merged;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use vt_diag::profile::Profile;
use vt_link::elm::parse_frame;
use vt_link::guard::{
    CONFIGURATION_SEED, EXTENDED_SESSION, MAX_REQUEST_BYTES, configuration_key, unlocks,
};
use vt_link::isotp::reassemble;
use vt_link::replay::{from_hex, to_hex};
use vt_link::{Approved, Transport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fault {
    #[default]
    None,
    /// The vehicle is driving.
    Moving,
    /// The ignition is off: the engine computer does not answer.
    IgnitionOff,
    /// The module does not open the session a write needs.
    NoSession,
    /// The module does not take the key that unlocks it.
    WrongKey,
    /// The module refuses the write.
    Refuse,
    /// The module says yes and keeps the old value.
    Ignored,
    /// The module says yes and stores something else in the digits that were to change.
    Garbled,
    /// The module says yes, stores the write and changes another part of the block as well.
    GarbledBeside,
    /// The module does not answer the first frame of a long write.
    NoFlowControl,
    /// The module misses one frame of a long write, so it drops the message and says nothing.
    FrameLost,
    /// The frames of a long write reach the module out of order, so it drops the message.
    OutOfOrder,
    /// The module refuses a long write at its first frame: it has no room for the message.
    NoRoom,
    /// The module asks for more time, says nothing more, and stores the write a little later.
    Slow,
    /// The connection drops before the module takes the write.
    DropBefore,
    /// The connection drops after the first frame of a long write.
    DropMidway,
    /// The connection drops after the module took the write, before it could say so.
    DropAfter,
    /// The module stores the write, and its answer comes only with the next one's, as an answer
    /// did on the 2016 F-150 (2026-12-23).
    LateAnswer,
    /// The module stores the write and says so, then does not answer the read-back.
    NoReadBack,
    /// Someone else changed the block since it was last read.
    ChangedElsewhere,
}

#[derive(Debug, Clone)]
struct Module {
    response: u16,
    /// The profile's bus the module answers on.
    bus: String,
    ids: BTreeMap<u16, Vec<u8>>,
    blocks: BTreeMap<u16, Vec<u8>>,
    codes: Vec<[u8; 4]>,
    /// Its last request in the extended session.
    extended: Option<Instant>,
    /// Whether it took a key in that session.
    unlocked: bool,
}

/// The vehicle. It outlives a connection, as a real one does.
pub struct SimVehicle {
    modules: BTreeMap<u16, Module>,
    vin: String,
    pids: Vec<u8>,
    /// (bus id, preset, bit rate)
    buses: Vec<(String, u8, u32)>,
    pub fault: Fault,
    started: Instant,
    /// A write a slow module has not stored yet.
    late: Option<(Instant, u16, u16, Vec<u8>)>,
    /// Every write it took, for tests.
    pub writes: Vec<(u16, Vec<u8>)>,
}

/// How long a slow module takes to store a write.
const SLOW: Duration = Duration::from_millis(700);

/// How long the extended session lasts without a request.
const SESSION_ENDS: Duration = Duration::from_secs(5);

/// The seed every locked module gives.
const SEED: [u8; 3] = [0x1F, 0x7C, 0x69];

/// The PIDs a vehicle with no saved PID list is given.
const DEFAULT_PIDS: &[u8] = &[
    0x04, 0x05, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x1F, 0x21, 0x2F, 0x31, 0x33, 0x42, 0x46,
];

impl SimVehicle {
    pub fn new(profile: &Profile, known: &Merged) -> SimVehicle {
        let mut modules = BTreeMap::new();
        for m in known.modules.iter().filter(|m| m.read_at.is_some()) {
            let bus = m
                .bus
                .as_ref()
                .and_then(|name| profile.buses.iter().find(|b| b.name == *name))
                .map_or_else(|| profile.obd.bus.clone(), |b| b.id.clone());
            let mut ids: BTreeMap<u16, Vec<u8>> = m
                .ids
                .iter()
                .filter_map(|(d, v)| Some((u16::from_str_radix(d, 16).ok()?, v.clone().into())))
                .collect();
            // A module that answered answers its first identification DID, the presence check.
            if let Some(first) = profile.identification_dids.first() {
                ids.entry(*first).or_insert_with(|| b"SIMULATED".to_vec());
            }
            let codes = m
                .codes
                .iter()
                .flat_map(|c| &c.raw)
                .filter_map(|(c, s)| code_bytes(c, s))
                .collect();
            modules.insert(
                m.request,
                Module {
                    response: m.response,
                    bus,
                    ids,
                    blocks: m.blocks.clone(),
                    codes,
                    extended: None,
                    unlocked: false,
                },
            );
        }
        // The engine computer is always there, or there would be nothing to connect to.
        modules
            .entry(profile.obd.request)
            .or_insert_with(|| Module {
                response: profile.obd.response,
                bus: profile.obd.bus.clone(),
                ids: BTreeMap::new(),
                blocks: BTreeMap::new(),
                codes: Vec::new(),
                extended: None,
                unlocked: false,
            });
        SimVehicle {
            modules,
            vin: known
                .vin
                .clone()
                .unwrap_or_else(|| "1C4SDJCT0GC000000".into()),
            pids: if known.pids.is_empty() {
                DEFAULT_PIDS.to_vec()
            } else {
                known.pids.clone()
            },
            buses: profile
                .buses
                .iter()
                .map(|b| {
                    (
                        b.id.clone(),
                        b.preset,
                        b.bauds.last().copied().unwrap_or(500_000),
                    )
                })
                .collect(),
            fault: Fault::None,
            started: Instant::now(),
            late: None,
            writes: Vec::new(),
        }
    }

    pub fn block(&self, request: u16, did: u16) -> Option<&Vec<u8>> {
        self.modules.get(&request)?.blocks.get(&did)
    }

    /// Changes a block behind the dashboard's back.
    pub fn flip(&mut self, request: u16, did: u16) {
        if let Some(b) = self
            .modules
            .get_mut(&request)
            .and_then(|m| m.blocks.get_mut(&did))
            .and_then(|b| b.last_mut())
        {
            *b ^= 0x11;
        }
    }

    fn volts(&self) -> f64 {
        let t = self.started.elapsed().as_secs_f64();
        let rest = if self.fault == Fault::IgnitionOff {
            12.4
        } else {
            14.1
        };
        rest + 0.08 * (t / 3.0).sin()
    }

    fn pid(&self, pid: u8) -> Option<Vec<u8>> {
        let t = self.started.elapsed().as_secs_f64();
        let moving = self.fault == Fault::Moving;
        let wave = (t / 2.0).sin();
        let word = |v: f64| (v.clamp(0.0, 65_535.0) as u16).to_be_bytes().to_vec();
        let byte = |v: f64| vec![v.clamp(0.0, 255.0) as u8];
        Some(match pid {
            0x04 => byte(if moving { 110.0 } else { 58.0 } + 6.0 * wave),
            0x05 => byte(40.0 + 88.0),
            0x0B => byte(if moving { 70.0 } else { 34.0 } + 2.0 * wave),
            0x0C => word(4.0 * (if moving { 1650.0 } else { 690.0 } + 14.0 * wave)),
            0x0D => byte(if moving { 48.0 } else { 0.0 }),
            0x0E => byte(2.0 * (64.0 + 12.0 + 2.0 * wave)),
            0x0F => byte(40.0 + 21.0),
            0x11 => byte(38.0),
            0x1F => word(240.0 + t),
            0x21 => word(0.0),
            0x2F => byte(163.0),
            0x31 => word(2410.0),
            0x33 => byte(99.0),
            0x42 => word(1000.0 * self.volts()),
            0x46 => byte(40.0 + 7.0),
            0x5C => byte(40.0 + 93.0),
            _ => return None,
        })
    }

    /// The answer of the module at `request` to one request, or None when nothing answers.
    fn answer(&mut self, request: u16, bus: &str, r: &[u8]) -> Option<Vec<u8>> {
        if self.fault == Fault::IgnitionOff && matches!(r[0], 0x01 | 0x09) {
            return None;
        }
        if self.late.as_ref().is_some_and(|l| l.0.elapsed() >= SLOW)
            && let Some((_, module, did, data)) = self.late.take()
            && let Some(m) = self.modules.get_mut(&module)
        {
            m.blocks.insert(did, data);
        }
        let (vin, pids) = (self.vin.clone(), self.pids.clone());
        let module = self.modules.get_mut(&request).filter(|m| m.bus == bus)?;
        let refuse = |nrc: u8| Some(vec![0x7F, r[0], nrc]);
        module.extended = module
            .extended
            .filter(|t| t.elapsed() < SESSION_ENDS)
            .map(|_| Instant::now());
        module.unlocked &= module.extended.is_some();
        match r {
            [0x09, 0x02] => {
                let mut out = vec![0x49, 0x02, 0x01];
                out.extend(vin.bytes());
                Some(out)
            }
            [0x01, base] if base.is_multiple_of(0x20) => {
                let mut bits = 0u32;
                for i in 1..=32u32 {
                    let pid = u32::from(*base) + i;
                    // The last bit says a later bitmap follows.
                    let more = i == 32 && pids.iter().any(|p| u32::from(*p) > pid);
                    if more || pids.iter().any(|p| u32::from(*p) == pid) {
                        bits |= 1 << (32 - i);
                    }
                }
                let mut out = vec![0x41, *base];
                out.extend(bits.to_be_bytes());
                Some(out)
            }
            [0x01, asked @ ..] => {
                let mut out = vec![0x41];
                for p in asked.iter().filter(|p| pids.contains(p)) {
                    out.push(*p);
                    out.extend(self.pid(*p)?);
                }
                (out.len() > 1).then_some(out)
            }
            [0x22, hi, lo] => {
                let did = u16::from_be_bytes([*hi, *lo]);
                if self.fault == Fault::NoReadBack && self.writes.iter().any(|w| w.0 == did) {
                    return None;
                }
                match module.blocks.get(&did).or_else(|| module.ids.get(&did)) {
                    Some(v) => {
                        let mut out = vec![0x62, *hi, *lo];
                        out.extend(v);
                        Some(out)
                    }
                    None => refuse(0x31),
                }
            }
            [0x19, 0x02, _] => {
                let mut out = vec![0x59, 0x02, 0xFF];
                out.extend(module.codes.iter().flatten());
                Some(out)
            }
            r if r == EXTENDED_SESSION => {
                if self.fault == Fault::NoSession {
                    return refuse(0x22);
                }
                module.extended = Some(Instant::now());
                Some(vec![0x50, 0x03, 0x00, 0x32, 0x01, 0xF4])
            }
            // As the F-150's body computer did (2026-12-23).
            [0x2E, ..] if module.extended.is_none() => refuse(0x7F),
            [0x27, ..] if module.extended.is_none() || !unlocks(request) => refuse(0x7F),
            r if r == CONFIGURATION_SEED => {
                let seed = if module.unlocked { [0; 3] } else { SEED };
                Some([&[0x67, 0x03][..], &seed].concat())
            }
            [0x27, 0x04, key @ ..] => {
                let right = configuration_key(request, SEED).is_some_and(|k| k == key);
                if !right || self.fault == Fault::WrongKey {
                    return refuse(0x35);
                }
                module.unlocked = true;
                Some(vec![0x67, 0x04])
            }
            // As its instrument cluster did, and its steering column (2026-12-24 UTC).
            [0x2E, ..] if unlocks(request) && !module.unlocked => refuse(0x33),
            [0x2E, hi, lo, data @ ..] => {
                let did = u16::from_be_bytes([*hi, *lo]);
                let Some(block) = module.blocks.get_mut(&did) else {
                    return refuse(0x31);
                };
                if self.fault == Fault::Refuse {
                    return refuse(0x33);
                }
                if data.len() != block.len() {
                    return refuse(0x13);
                }
                match self.fault {
                    Fault::Slow => {
                        self.late = Some((Instant::now(), request, did, data.to_vec()));
                        self.writes.push((did, data.to_vec()));
                        return refuse(0x78);
                    }
                    Fault::Ignored => {}
                    Fault::Garbled => {
                        let old = std::mem::replace(block, data.to_vec());
                        if let Some((b, was)) = block.iter_mut().zip(old).find(|(b, was)| *b != was)
                        {
                            let digit = if (*b ^ was) & 0xF0 == 0 { 0x01 } else { 0x10 };
                            *b ^= if *b ^ digit == was { digit << 1 } else { digit };
                        }
                    }
                    Fault::GarbledBeside => {
                        *block = data.to_vec();
                        if let Some(b) = block.last_mut() {
                            *b ^= 0xFF;
                        }
                    }
                    _ => *block = data.to_vec(),
                }
                self.writes.push((did, data.to_vec()));
                Some(vec![0x6E, *hi, *lo])
            }
            _ => refuse(0x11),
        }
    }
}

fn code_bytes(code: &str, status: &str) -> Option<[u8; 4]> {
    let (base, ftb) = code.split_once('-')?;
    let system = "PCBU".find(base.chars().next()?)? as u16;
    let first = u16::from_str_radix(base.get(1..2)?, 16).ok()?;
    let rest = u16::from_str_radix(base.get(2..)?, 16).ok()?;
    let [a, b] = ((system << 14) | (first << 12) | rest).to_be_bytes();
    Some([
        a,
        b,
        u8::from_str_radix(ftb, 16).ok()?,
        u8::from_str_radix(status, 16).ok()?,
    ])
}

/// ISO-TP frames as the adapter prints them with headers on and spaces off. It cuts a single
/// frame to its length and prints the padding of a longer message's last one.
fn frames(id: u16, data: &[u8]) -> Vec<String> {
    let line = |mut bytes: Vec<u8>| {
        bytes.resize(8, 0);
        format!("{id:03X}{}", to_hex(&bytes))
    };
    if data.len() <= 7 {
        let mut b = vec![data.len() as u8];
        b.extend(data);
        return vec![format!("{id:03X}{}", to_hex(&b))];
    }
    let [hi, lo] = (data.len() as u16).to_be_bytes();
    let mut first = vec![0x10 | hi, lo];
    first.extend(&data[..6]);
    let mut out = vec![line(first)];
    for (i, chunk) in data[6..].chunks(7).enumerate() {
        let mut b = vec![0x20 | ((i + 1) & 0x0F) as u8];
        b.extend(chunk);
        out.push(line(b));
    }
    out
}

pub struct SimTransport {
    vehicle: Arc<Mutex<SimVehicle>>,
    pending: Vec<u8>,
    header: u16,
    preset: u8,
    baud: u32,
    monitoring: bool,
    /// The adapter splits a request longer than one frame.
    segmentation: bool,
    /// The IDs it takes in (ATCRA), and the pair it takes flow control on (STCFCPA).
    filter: String,
    pair: String,
    lost: bool,
    /// An answer the adapter gave up on, which it prints with the next one.
    held_back: Vec<String>,
    /// How long a vehicle request takes, so the page shows its progress as it would.
    pace: Duration,
}

impl SimTransport {
    pub fn new(vehicle: Arc<Mutex<SimVehicle>>, pace: Duration) -> SimTransport {
        SimTransport {
            vehicle,
            pending: Vec::new(),
            header: 0,
            preset: 0,
            baud: 0,
            monitoring: false,
            segmentation: false,
            filter: String::new(),
            pair: String::new(),
            lost: false,
            held_back: Vec::new(),
            pace,
        }
    }

    fn say(&mut self, lines: &[String]) {
        for l in lines {
            self.pending.extend(l.bytes());
            self.pending.push(b'\r');
        }
        self.pending.extend(b"\r>");
    }

    fn command(&mut self, c: &str, v: &SimVehicle) -> Vec<String> {
        let one = |s: &str| vec![s.to_string()];
        match c {
            "ATZ" | "ATWS" => {
                self.segmentation = false;
                one("ELM327 v1.4b")
            }
            "STCSEGT1" => {
                self.segmentation = true;
                one("OK")
            }
            "ATI" => one("ELM327 v1.4b"),
            "STI" => one("STN1151 v4.2.1"),
            "STDI" => one("Simulated adapter"),
            "STVR" => vec![format!("{:.2}", v.volts())],
            "STPBRR" => vec![self.baud.to_string()],
            "STPRS" => vec![format!("preset {}", self.preset)],
            _ => {
                if let Some(id) = c.strip_prefix("ATSH") {
                    self.header = u16::from_str_radix(id, 16).unwrap_or(0);
                } else if let Some(id) = c.strip_prefix("ATCRA") {
                    self.filter = id.into();
                } else if let Some(pair) = c.strip_prefix("STCFCPA") {
                    self.pair = pair.into();
                } else if let Some(b) = c.strip_prefix("STPBR") {
                    self.baud = b.parse().unwrap_or(0);
                } else if let Some(p) = c.strip_prefix("STP")
                    && p.bytes().all(|b| b.is_ascii_digit())
                {
                    // Selecting a protocol clears the filters.
                    self.filter.clear();
                    self.pair.clear();
                    self.preset = p.parse().unwrap_or(self.preset);
                }
                one("OK")
            }
        }
    }

    /// Sends a request longer than one frame as frames. Ok holds what the module put together
    /// from them (None if it dropped the message) and Err what the adapter prints instead.
    fn split(
        &self,
        v: &SimVehicle,
        bus: Option<&str>,
        request: &[u8],
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.segmentation {
            return Err("CAN ERROR".into());
        }
        // The module's flow control has to get past the filter and name the pair in use.
        let there = v.modules.get(&self.header).is_some_and(|m| {
            Some(m.bus.as_str()) == bus
                && self.filter == format!("{:03X}", m.response)
                && self.pair == format!("{:03X},{:03X}", self.header, m.response)
        });
        if !there || v.fault == Fault::NoFlowControl {
            return Err("FC RX TIMEOUT".into());
        }
        if let Some(m) = v.modules.get(&self.header)
            && v.fault == Fault::NoRoom
        {
            return Err(format!("{:03X}320000", m.response));
        }
        let mut sent: Vec<_> = frames(self.header, request)
            .iter()
            .filter_map(|l| parse_frame(l))
            .collect();
        match v.fault {
            Fault::FrameLost => {
                sent.remove(1);
            }
            // The second consecutive frame where the first is due.
            Fault::OutOfOrder => sent[1].data[0] = 0x22,
            Fault::DropMidway => sent.truncate(1),
            _ => {}
        }
        Ok(reassemble(&sent)
            .ok()
            .and_then(|mut m| m.pop())
            .map(|m| m.data))
    }

    fn gone() -> io::Error {
        io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "the simulated adapter dropped the connection",
        )
    }
}

impl Transport for SimTransport {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        if self.lost {
            return Err(SimTransport::gone());
        }
        let vehicle = Arc::clone(&self.vehicle);
        let mut v = vehicle.lock().unwrap_or_else(PoisonError::into_inner);
        if self.monitoring {
            self.monitoring = false;
            self.say(&[]);
            return Ok(());
        }
        let text = line.text();
        let on_bus = v
            .buses
            .iter()
            .find(|(_, p, b)| (*p, *b) == (self.preset, self.baud))
            .map(|(id, _, _)| id.clone());
        if text == "STMA" {
            self.monitoring = true;
            let heard = if on_bus.is_some() {
                "3B30102030405060708\r"
            } else {
                "<RX ERROR\r"
            };
            self.pending.extend(heard.bytes());
            return Ok(());
        }
        if text.starts_with("AT") || text.starts_with("ST") {
            let lines = self.command(text, &v);
            self.say(&lines);
            return Ok(());
        }
        std::thread::sleep(self.pace);
        let Some(mut request) = from_hex(text).filter(|r| !r.is_empty()) else {
            self.say(&["?".into()]);
            return Ok(());
        };
        let write = request[0] == 0x2E;
        if write && v.fault == Fault::DropBefore {
            self.lost = true;
            return Ok(());
        }
        let header = self.header;
        let mut lines = Vec::new();
        if request.len() > MAX_REQUEST_BYTES {
            let whole = match self.split(&v, on_bus.as_deref(), &request) {
                Ok(whole) => whole,
                Err(line) => {
                    self.say(&[line]);
                    return Ok(());
                }
            };
            if v.fault == Fault::DropMidway {
                self.lost = true;
                return Ok(());
            }
            // Not documented for the real adapter; shown here because the link has to cope with it.
            if let Some(m) = v.modules.get(&header) {
                lines.push(format!("{:03X}300000", m.response));
            }
            let Some(whole) = whole else {
                lines.push("NO DATA".into());
                self.say(&lines);
                return Ok(());
            };
            request = whole;
        }
        let answer = on_bus.and_then(|bus| {
            let data = v.answer(header, &bus, &request)?;
            Some(frames(v.modules.get(&header)?.response, &data))
        });
        if write && v.fault == Fault::DropAfter {
            self.lost = true;
            return Ok(());
        }
        lines.append(&mut self.held_back);
        match answer {
            Some(a) if write && v.fault == Fault::LateAnswer => {
                self.held_back = a;
                lines.push("NO DATA".into());
            }
            Some(a) => lines.extend(a),
            None => lines.push("NO DATA".into()),
        }
        self.say(&lines);
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        if self.lost {
            return Err(SimTransport::gone());
        }
        if self.pending.is_empty() {
            std::thread::sleep(timeout.min(Duration::from_millis(20)));
            return Ok(0);
        }
        let n = self.pending.len().min(buf.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }

    fn describe(&self) -> String {
        "simulated vehicle".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_the_round_trip() {
        for (code, status) in [("U0140-00", "2F"), ("B1EB4-1A", "29"), ("P2418-00", "A8")] {
            let [a, b, c, s] = code_bytes(code, status).unwrap();
            assert_eq!(vt_diag::dtc::uds_code([a, b, c]), code);
            assert_eq!(format!("{s:02X}"), status);
        }
    }
}
