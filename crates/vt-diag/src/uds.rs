//! UDS reads, 0x22 ReadDataByIdentifier and 0x19 ReadDTCInformation, and the one write, 0x2E
//! WriteDataByIdentifier, with the extended session and the unlock some modules want for it. The
//! guard holds all three back until a grant opens a block of the module.

use crate::response::{DiagError, Read, read_with, request, request_write};
use vt_link::guard::{CONFIGURATION_KEY, CONFIGURATION_SEED, EXTENDED_SESSION};
use vt_link::{Link, Transport};

pub const READ_DATA_BY_IDENTIFIER: u8 = 0x22;
pub const READ_DTC_INFORMATION: u8 = 0x19;
pub const WRITE_DATA_BY_IDENTIFIER: u8 = 0x2E;
pub const REPORT_DTC_BY_STATUS_MASK: u8 = 0x02;

/// Reads one DID; the value is the bytes after `62 <DID>`.
pub fn read_did<T: Transport>(link: &mut Link<T>, did: u16) -> Result<Read<Vec<u8>>, DiagError> {
    let [hi, lo] = did.to_be_bytes();
    let payload = [READ_DATA_BY_IDENTIFIER, hi, lo];
    let outcome = request(link, &payload)?;
    read_with(&payload, outcome, 3, |v| Ok(v.to_vec()))
}

/// Opens the module's extended session. The module ends it by itself, about 5 seconds after the
/// last request.
pub fn extended_session<T: Transport>(link: &mut Link<T>) -> Result<Read<()>, DiagError> {
    let outcome = request_write(link, &EXTENDED_SESSION)?;
    read_with(&EXTENDED_SESSION, outcome, 2, |_| Ok(()))
}

/// Asks the module for the seed of its configuration unlock. All zeros means it is unlocked.
pub fn configuration_seed<T: Transport>(link: &mut Link<T>) -> Result<Read<[u8; 3]>, DiagError> {
    let outcome = request_write(link, &CONFIGURATION_SEED)?;
    read_with(&CONFIGURATION_SEED, outcome, 2, |rest| {
        rest.try_into().map_err(|_| "a seed of another length")
    })
}

/// Answers the seed. The unlock ends with the extended session.
pub fn configuration_key<T: Transport>(
    link: &mut Link<T>,
    key: [u8; 3],
) -> Result<Read<()>, DiagError> {
    let [a, b, c] = key;
    let payload = [CONFIGURATION_SEED[0], CONFIGURATION_KEY, a, b, c];
    let outcome = request_write(link, &payload)?;
    read_with(&payload, outcome, 2, |_| Ok(()))
}

/// Writes one DID; `Read::Value(())` is the module's `6E <DID>`, which says it took the data and
/// not that it kept it, so the caller reads it back.
pub fn write_did<T: Transport>(
    link: &mut Link<T>,
    did: u16,
    data: &[u8],
) -> Result<Read<()>, DiagError> {
    let [hi, lo] = did.to_be_bytes();
    let mut payload = vec![WRITE_DATA_BY_IDENTIFIER, hi, lo];
    payload.extend_from_slice(data);
    let outcome = request_write(link, &payload)?;
    read_with(&payload, outcome, 3, |rest| {
        rest.is_empty().then_some(()).ok_or("data after the DID")
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtcReport {
    pub availability_mask: u8,
    pub records: Vec<DtcRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DtcRecord {
    /// Two code bytes and the failure type byte.
    pub code: [u8; 3],
    pub status: u8,
}

/// `19 02 <mask>`: every DTC whose status matches the mask (FF for all).
pub fn read_dtcs_by_status<T: Transport>(
    link: &mut Link<T>,
    mask: u8,
) -> Result<Read<DtcReport>, DiagError> {
    let payload = [READ_DTC_INFORMATION, REPORT_DTC_BY_STATUS_MASK, mask];
    let outcome = request(link, &payload)?;
    read_with(&payload, outcome, 2, parse_dtc_report)
}

/// The part of `59 02 ...` after the sub-function: availability mask, then 4-byte records.
pub fn parse_dtc_report(rest: &[u8]) -> Result<DtcReport, &'static str> {
    let (&availability_mask, records) = rest.split_first().ok_or("no availability mask")?;
    if !records.len().is_multiple_of(4) {
        return Err("DTC records are not whole 4-byte records");
    }
    Ok(DtcReport {
        availability_mask,
        records: records
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[a, b, c, status]| DtcRecord {
                code: [a, b, c],
                status,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtc_reports_parse() {
        let r = parse_dtc_report(&[0xFF, 0x9A, 0x01, 0x00, 0x28, 0xC1, 0x55, 0x13, 0x2F]).unwrap();
        assert_eq!(r.availability_mask, 0xFF);
        assert_eq!(
            r.records,
            vec![
                DtcRecord {
                    code: [0x9A, 0x01, 0x00],
                    status: 0x28
                },
                DtcRecord {
                    code: [0xC1, 0x55, 0x13],
                    status: 0x2F
                }
            ]
        );
        assert_eq!(parse_dtc_report(&[0x7F]).unwrap().records, vec![]);
        assert!(parse_dtc_report(&[]).is_err());
        assert!(parse_dtc_report(&[0xFF, 1, 2, 3]).is_err());
    }
}
