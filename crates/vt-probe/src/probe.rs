//! The first read: identify the adapter, read the VIN and the PCM's supported PIDs, then on each
//! bus read every module's identification DIDs, as-built blocks from DE00 until a non-positive
//! answer, and DTCs by status mask FF. Every request passes the link's read-only guard.
//!
//! When the adapter goes quiet the probe resets it and carries on at the module it was reading.
//! It only ever reads, so asking again changes nothing.

use crate::snapshot::{
    Answer, BlockRecord, BusRecord, DtcEntry, DtcsRecord, FORMAT, ListenRecord, ModuleRecord,
    PidsRecord, ReadRecord, Snapshot, VERSION,
};
use std::fmt;
use std::time::Duration;
use vt_diag::profile::{Bus, Module, Profile};
use vt_diag::uds::DtcReport;
use vt_diag::{DiagError, Read, dtc, identity, nrc, obd, uds};
use vt_link::replay::to_hex;
use vt_link::{Link, LinkError, Reset, Target, Transport};

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub reset: Reset,
    /// STPTO: the adapter's wait for a module's first frame. An absent module costs this once.
    pub vehicle_timeout_ms: u32,
    /// How long to listen at each candidate bit rate of a bus with more than one.
    pub listen: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            reset: Reset::Full,
            vehicle_timeout_ms: 300,
            listen: Duration::from_millis(1500),
        }
    }
}

/// Facts about the run the probe cannot know itself.
#[derive(Debug, Clone)]
pub struct RunInfo {
    pub taken_at: String,
    pub tool: String,
    pub recording: Option<String>,
}

/// How often one read may find the adapter again after it went quiet.
const REJOINS: u32 = 5;

/// How many resets are tried each time; one waits up to `Timeouts::reset` for the adapter.
const RESETS: u32 = 3;

/// A link failure: the adapter's state is unknown, so only a reset may follow.
#[derive(Debug)]
pub struct Abort(LinkError);

impl fmt::Display for Abort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl From<LinkError> for Abort {
    fn from(e: LinkError) -> Self {
        Abort(e)
    }
}

/// A read whose failure is the module's, kept in the snapshot; a link failure aborts. A reply
/// cut short (frames missing before the prompt) is the module's: the adapter is back at its
/// prompt, so the next read starts in step.
fn soft<T>(r: Result<Read<T>, DiagError>) -> Result<Result<Read<T>, String>, Abort> {
    match r {
        Ok(v) => Ok(Ok(v)),
        Err(DiagError::Link(e @ LinkError::Frame { .. })) => Ok(Err(e.to_string())),
        Err(DiagError::Link(e)) => Err(Abort(e)),
        Err(e) => Ok(Err(e.to_string())),
    }
}

/// Runs the probe. It always returns a snapshot; one that stopped early says why in `aborted`.
pub fn run<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
    info: RunInfo,
) -> Snapshot {
    run_with(link, profile, options, info, &mut |_| {})
}

/// `run`, telling `progress` what is about to be read.
pub fn run_with<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
    info: RunInfo,
    progress: &mut dyn FnMut(&str),
) -> Snapshot {
    let mut snap = Snapshot {
        format: FORMAT.into(),
        version: VERSION,
        taken_at: info.taken_at,
        tool: info.tool,
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        transport: link.transport().describe(),
        recording: info.recording,
        adapter: None,
        vin: None,
        pcm_supported_pids: None,
        buses: Vec::new(),
        modules: profile.modules.iter().map(module_record).collect(),
        aborted: None,
        exchanges: Vec::new(),
    };
    if let Err(e) = probe(link, profile, options, &mut snap, progress) {
        snap.aborted = Some(e.to_string());
    }
    snap.exchanges = link.log().to_vec();
    snap
}

fn probe<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
    snap: &mut Snapshot,
    progress: &mut dyn FnMut(&str),
) -> Result<(), Abort> {
    progress("the adapter");
    snap.adapter = Some(link.init(options.reset)?);
    let mut rejoins = 0;
    for bus in &profile.buses {
        let mut at = Place::default();
        while let Err(lost) = read_bus(link, profile, options, snap, bus, &mut at, progress) {
            rejoins += 1;
            if rejoins > REJOINS || !matches!(lost.0, LinkError::Timeout { .. }) {
                return Err(lost);
            }
            progress("the adapter again, after it went quiet");
            if !(0..RESETS).any(|_| link.init(options.reset).is_ok()) {
                return Err(lost);
            }
            if let Some(record) = at.before.take() {
                snap.modules[at.module] = record;
            }
        }
    }
    Ok(())
}

/// How far the read of one bus got.
#[derive(Default)]
struct Place {
    selected: bool,
    module: usize,
    /// The record of the module being read, as it was before.
    before: Option<ModuleRecord>,
}

fn read_bus<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
    snap: &mut Snapshot,
    bus: &Bus,
    at: &mut Place,
    progress: &mut dyn FnMut(&str),
) -> Result<(), Abort> {
    if !at.selected {
        snap.buses.push(select_bus(link, bus, options)?);
        at.selected = true;
    } else if let Some(baud) = snap.buses.last().and_then(|b| b.baud) {
        link.select_protocol(bus.preset, baud)?;
    }
    if snap.buses.last().is_none_or(|b| b.baud.is_none()) {
        return Ok(());
    }
    link.set_vehicle_timeout(options.vehicle_timeout_ms)?;
    if profile.obd.bus == bus.id && snap.pcm_supported_pids.is_none() {
        link.set_target(Target {
            request: profile.obd.request,
            response: profile.obd.response,
        })?;
        snap.vin = Some(vin_record(soft(identity::read_pcm_vin(link))?));
        snap.pcm_supported_pids = Some(pids_record(soft(obd::supported_pids(link))?));
    }
    while let Some(module) = profile.modules.get(at.module) {
        let record = &mut snap.modules[at.module];
        let wanted = match &module.bus {
            Some(b) => *b == bus.id,
            None => record.found_on.is_none(),
        };
        if wanted {
            progress(&format!("{} on {}", module.label(), bus.name));
            at.before = Some(record.clone());
            read_module(link, profile, module, &bus.id, record)?;
            at.before = None;
        }
        at.module += 1;
    }
    Ok(())
}

/// One candidate bit rate is used as it is; several are listened to in receive-only mode, and
/// the first that carries frames with no errors is used. Nothing is transmitted until then.
pub fn select_bus<T: Transport>(
    link: &mut Link<T>,
    bus: &Bus,
    options: &Options,
) -> Result<BusRecord, Abort> {
    let mut record = BusRecord {
        id: bus.id.clone(),
        name: bus.name.clone(),
        pins: bus.pins.clone(),
        preset: bus.preset,
        candidate_bauds: bus.bauds.clone(),
        baud: None,
        chosen_by: None,
        listens: Vec::new(),
        baud_readback: None,
        preset_readback: None,
    };
    if let [only] = bus.bauds.as_slice() {
        link.select_protocol(bus.preset, *only)?;
        record.baud = Some(*only);
        record.chosen_by = Some("profile".into());
    } else {
        for &baud in &bus.bauds {
            link.select_protocol(bus.preset, baud)?;
            let heard = link.listen(options.listen)?;
            record.listens.push(ListenRecord {
                baud,
                frames: heard.frames,
                errors: heard.errors,
            });
            if heard.frames > 0 && heard.errors == 0 {
                record.baud = Some(baud);
                record.chosen_by = Some("listen".into());
                break;
            }
        }
    }
    if record.baud.is_some() {
        let (baud, preset) = link.protocol_readback()?;
        record.baud_readback = baud;
        record.preset_readback = preset;
    }
    Ok(record)
}

/// The first identification DID doubles as the presence check: no answer means the module is
/// not on this bus, and nothing more is sent to it here.
fn read_module<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    module: &Module,
    bus: &str,
    record: &mut ModuleRecord,
) -> Result<(), Abort> {
    record.tried_buses.push(bus.to_string());
    link.set_target(Target {
        request: module.request,
        response: module.response,
    })?;
    let dids = module.identification_dids(&profile.identification_dids);
    for (i, &did) in dids.iter().enumerate() {
        // F190 is a vote on the vehicle's identity, so it is read as the logger reads it.
        let read = soft(if did == identity::F190 {
            identity::read_f190(link)
        } else {
            uds::read_did(link, did)
        })?;
        if i == 0 && matches!(read, Ok(Read::NoData)) {
            return Ok(());
        }
        record.found_on = Some(bus.to_string());
        record.identification.push(did_record(did, read));
    }
    for k in 0..profile.as_built_max_blocks {
        let did = profile.as_built_first_did.wrapping_add(k);
        match soft(uds::read_did(link, did))? {
            Ok(Read::Value(data)) => {
                record
                    .as_built
                    .push(block_record(module.request, did, k + 1, &data))
            }
            other => {
                record.as_built_end = Some(did_record(did, other));
                break;
            }
        }
    }
    record.dtcs = Some(dtcs_record(soft(uds::read_dtcs_by_status(link, 0xFF))?));
    Ok(())
}

fn module_record(m: &Module) -> ModuleRecord {
    ModuleRecord {
        name: m.name.clone(),
        request_id: format!("{:03X}", m.request),
        response_id: format!("{:03X}", m.response),
        profile_bus: m.bus.clone(),
        tried_buses: Vec::new(),
        found_on: None,
        identification: Vec::new(),
        as_built: Vec::new(),
        as_built_end: None,
        dtcs: None,
    }
}

fn answer<T>(r: &Result<Read<T>, String>) -> Answer {
    let plain = |outcome: &str| Answer {
        outcome: outcome.into(),
        nrc: None,
        nrc_name: None,
        error: None,
    };
    match r {
        Ok(Read::Value(_)) => plain("positive"),
        Ok(Read::Negative(n)) => Answer {
            nrc: Some(format!("{n:02X}")),
            nrc_name: Some(nrc::name(*n).into()),
            ..plain("negative")
        },
        Ok(Read::NoData) => plain("no-data"),
        Ok(Read::PendingUnresolved) => plain("pending-unresolved"),
        Err(e) => Answer {
            error: Some(e.clone()),
            ..plain("error")
        },
    }
}

fn did_record(did: u16, r: Result<Read<Vec<u8>>, String>) -> ReadRecord {
    let value = r.as_ref().ok().and_then(|v| v.value());
    ReadRecord {
        did: Some(format!("{did:04X}")),
        answer: answer(&r),
        value_hex: value.map(|v| to_hex(v)),
        value_text: value.and_then(|v| printable(v)),
    }
}

fn vin_record(r: Result<Read<obd::Vin>, String>) -> ReadRecord {
    let value = r.as_ref().ok().and_then(|v| v.value());
    ReadRecord {
        did: None,
        answer: answer(&r),
        value_hex: value.map(|v| to_hex(&v.bytes)),
        value_text: value.map(|v| v.text.clone()),
    }
}

fn pids_record(r: Result<Read<Vec<u8>>, String>) -> PidsRecord {
    let pids = r
        .as_ref()
        .ok()
        .and_then(|v| v.value())
        .map(|p| p.iter().map(|p| format!("{p:02X}")).collect())
        .unwrap_or_default();
    PidsRecord {
        answer: answer(&r),
        pids,
    }
}

fn dtcs_record(r: Result<Read<DtcReport>, String>) -> DtcsRecord {
    let report = r.as_ref().ok().and_then(|v| v.value());
    DtcsRecord {
        answer: answer(&r),
        availability_mask: report.map(|d| format!("{:02X}", d.availability_mask)),
        records: report
            .map(|d| {
                d.records
                    .iter()
                    .map(|rec| DtcEntry {
                        code: dtc::uds_code(rec.code),
                        status: format!("{:02X}", rec.status),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn block_record(module: u16, did: u16, block: u16, data: &[u8]) -> BlockRecord {
    BlockRecord {
        did: format!("{did:04X}"),
        block,
        data_hex: to_hex(data),
        lines: as_built_lines(module, block, data),
    }
}

/// FORScan-style lines for one block. The block and line labels are decimal, and the checksum
/// adds their digits read as hex (block 10 adds 0x10), as every line of the factory file does.
pub fn as_built_lines(module: u16, block: u16, data: &[u8]) -> Vec<String> {
    let Some(block_bcd) = bcd(block) else {
        return Vec::new();
    };
    data.chunks(5)
        .enumerate()
        .filter_map(|(i, chunk)| {
            let line = u16::try_from(i + 1).ok()?;
            let line_bcd = bcd(line)?;
            let sum = u32::from(module >> 8)
                + u32::from(module & 0xFF)
                + u32::from(block_bcd)
                + u32::from(line_bcd)
                + chunk.iter().map(|&b| u32::from(b)).sum::<u32>();
            let mut bytes = chunk.to_vec();
            bytes.push((sum & 0xFF) as u8);
            let hex = to_hex(&bytes);
            let groups: Vec<&str> = (0..hex.len())
                .step_by(4)
                .map(|s| &hex[s..(s + 4).min(hex.len())])
                .collect();
            Some(format!(
                "{module:03X}-{block:02}-{line:02} {}",
                groups.join(" ")
            ))
        })
        .collect()
}

fn bcd(n: u16) -> Option<u8> {
    (n < 100).then_some((((n / 10) << 4) | (n % 10)) as u8)
}

/// Text when every byte is printable ASCII once trailing padding is trimmed.
fn printable(v: &[u8]) -> Option<String> {
    let end = v
        .iter()
        .rposition(|&b| !matches!(b, 0x00 | 0x20 | 0xFF))
        .map_or(0, |p| p + 1);
    let body = &v[..end];
    (!body.is_empty() && body.iter().all(|b| (0x20..0x7F).contains(b)))
        .then(|| String::from_utf8_lossy(body).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_cut_short_is_kept_and_a_lost_link_aborts() {
        let cut = LinkError::Frame {
            sent: "22F188".into(),
            error: vt_link::isotp::FrameError::FirstLength { id: 0x7E8, len: 27 },
        };
        assert!(matches!(soft::<()>(Err(DiagError::Link(cut))), Ok(Err(_))));
        let gone = LinkError::NoTarget;
        assert!(soft::<()>(Err(DiagError::Link(gone))).is_err());
    }

    #[test]
    fn as_built_lines_match_the_factory_file() {
        // Factory lines 7A7-01-01..04: 0020 0100 00D1, 0000 0080 0031, 6000 5850 4600, 00B3.
        let data = [
            0x00, 0x20, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x60, 0x00, 0x58, 0x50,
            0x46, 0x00,
        ];
        assert_eq!(
            as_built_lines(0x7A7, 1, &data),
            [
                "7A7-01-01 0020 0100 00D1",
                "7A7-01-02 0000 0080 0031",
                "7A7-01-03 6000 5850 4600",
                "7A7-01-04 00B3"
            ]
        );
        // Block 7A7-02 holds the VIN in ASCII, and its last line is short. Checksums worked by hand.
        assert_eq!(
            as_built_lines(0x7A7, 2, b"1FTEW1CP4GKF12345"),
            [
                "7A7-02-01 3146 5445 5718",
                "7A7-02-02 3143 5034 47F1",
                "7A7-02-03 4B46 3132 33DA",
                "7A7-02-04 3435 1D"
            ]
        );
    }

    #[test]
    fn block_ten_adds_0x10_to_the_checksum() {
        // protocol.md's worked example is module 720: 8A F8 6F 70 3D sums to C8 with block and
        // line included; here only the block's contribution is checked.
        let one = as_built_lines(0x720, 1, &[0, 0, 0, 0, 0]);
        let ten = as_built_lines(0x720, 10, &[0, 0, 0, 0, 0]);
        assert_eq!(one[0], "720-01-01 0000 0000 0029");
        assert_eq!(ten[0], "720-10-01 0000 0000 0038");
        assert!(as_built_lines(0x720, 100, &[0]).is_empty());
    }

    #[test]
    fn printable_values_become_text() {
        assert_eq!(
            printable(b"FL3T-14G090-AC\0\0").as_deref(),
            Some("FL3T-14G090-AC")
        );
        assert_eq!(printable(&[0x01, 0x41]), None);
        assert_eq!(printable(&[0x00, 0x00]), None);
    }
}
