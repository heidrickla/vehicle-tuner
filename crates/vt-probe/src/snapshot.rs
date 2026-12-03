//! The snapshot: one first read of one vehicle, the module backup. It holds the decoded reads
//! and, in `exchanges`, every line sent and every line the adapter printed, raw frames included.

use serde::{Deserialize, Serialize};
use vt_link::{AdapterIdentity, Exchange};

pub const FORMAT: &str = "vt-probe-snapshot";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub format: String,
    pub version: u32,
    /// UTC, ISO 8601.
    pub taken_at: String,
    pub tool: String,
    pub profile_id: String,
    pub profile_name: String,
    pub transport: String,
    /// The replay file every exchange was recorded to, if any.
    pub recording: Option<String>,
    pub adapter: Option<AdapterIdentity>,
    pub vin: Option<ReadRecord>,
    pub pcm_supported_pids: Option<PidsRecord>,
    pub buses: Vec<BusRecord>,
    pub modules: Vec<ModuleRecord>,
    /// Why the probe stopped early; None when it ran to the end.
    pub aborted: Option<String>,
    pub exchanges: Vec<Exchange>,
}

impl Snapshot {
    /// The VIN this read names, by `vt_diag::identity::vin_of`: the PCM's 09 02 and each
    /// module's F190, keyed by the module's response ID.
    pub fn vehicle_vin(&self) -> Option<String> {
        vt_diag::identity::vin_of(
            self.vin.as_ref().and_then(|v| v.value_text.as_deref()),
            self.modules.iter().flat_map(|m| {
                m.identification
                    .iter()
                    .filter(|r| r.did.as_deref() == Some("F190"))
                    .filter_map(|r| r.value_text.as_deref())
                    .map(|v| (m.response_id.as_str(), v))
            }),
        )
    }
}

/// How a read ended: "positive", "negative", "no-data", "pending-unresolved" or "error".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nrc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nrc_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A DID or the VIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did: Option<String>,
    #[serde(flatten)]
    pub answer: Answer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_hex: Option<String>,
    /// The value as text when it is printable ASCII (trailing NUL, space and FF trimmed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PidsRecord {
    #[serde(flatten)]
    pub answer: Answer,
    pub pids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusRecord {
    pub id: String,
    pub name: String,
    pub pins: String,
    pub preset: u8,
    pub candidate_bauds: Vec<u32>,
    /// The bit rate used; None when no candidate carried traffic.
    pub baud: Option<u32>,
    /// "profile" (one candidate) or "listen".
    pub chosen_by: Option<String>,
    pub listens: Vec<ListenRecord>,
    pub baud_readback: Option<String>,
    pub preset_readback: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListenRecord {
    pub baud: u32,
    pub frames: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleRecord {
    pub name: Option<String>,
    pub request_id: String,
    pub response_id: String,
    /// The bus the profile places it on; None means unknown.
    pub profile_bus: Option<String>,
    pub tried_buses: Vec<String>,
    pub found_on: Option<String>,
    pub identification: Vec<ReadRecord>,
    pub as_built: Vec<BlockRecord>,
    /// The read that ended the as-built run (the first non-positive DID).
    pub as_built_end: Option<ReadRecord>,
    pub dtcs: Option<DtcsRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockRecord {
    pub did: String,
    /// The block number: DE00 is block 1.
    pub block: u16,
    pub data_hex: String,
    /// The data as FORScan-style lines `NNN-BB-LL xxxx xxxx xxxx`, five data bytes and a
    /// checksum each. Derived, not read: see docs/core.md.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DtcsRecord {
    #[serde(flatten)]
    pub answer: Answer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability_mask: Option<String>,
    pub records: Vec<DtcEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DtcEntry {
    /// Such as U0100-00: the code and the failure type byte.
    pub code: String,
    pub status: String,
}
