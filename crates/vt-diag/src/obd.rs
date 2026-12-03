//! OBD services (SAE J1979 on ISO 15765-4): mode 01 supported PIDs, modes 03, 07 and 0A DTCs,
//! mode 09 VIN.

use crate::dtc::obd_code;
use crate::response::{DiagError, Read, read_with, request};
use vt_link::{Link, Transport};

pub const CURRENT_DATA: u8 = 0x01;
pub const STORED_DTCS: u8 = 0x03;
pub const PENDING_DTCS: u8 = 0x07;
pub const VEHICLE_INFORMATION: u8 = 0x09;
pub const PERMANENT_DTCS: u8 = 0x0A;
pub const VIN_PID: u8 = 0x02;

/// Mode 01 PIDs the ECU supports, from the bitmaps at 00, 20, 40 ... E0; each bitmap's last bit
/// says whether the next one exists. The first bitmap's outcome stands for the whole read.
pub fn supported_pids<T: Transport>(link: &mut Link<T>) -> Result<Read<Vec<u8>>, DiagError> {
    let mut pids = Vec::new();
    let mut base = 0u8;
    loop {
        let payload = [CURRENT_DATA, base];
        let outcome = request(link, &payload)?;
        let bitmap = match read_with(&payload, outcome, 2, |v| {
            <[u8; 4]>::try_from(v).map_err(|_| "a supported-PID bitmap is 4 bytes")
        })? {
            Read::Value(b) => b,
            other if base == 0 => return Ok(map_empty(other)),
            _ => break,
        };
        pids.extend(pids_in(base, bitmap));
        if base == 0xE0 || !pids.contains(&(base + 0x20)) {
            break;
        }
        base += 0x20;
    }
    Ok(Read::Value(pids))
}

/// The PIDs a bitmap at `base` marks: the high bit of the first byte is `base + 1`. The last
/// bit at E0 would be PID 0x100, which no request can name, so it marks nothing.
pub fn pids_in(base: u8, bitmap: [u8; 4]) -> Vec<u8> {
    let bits = u32::from_be_bytes(bitmap);
    (0..32u8)
        .filter(|i| bits & (1 << (31 - u32::from(*i))) != 0)
        .filter_map(|i| base.checked_add(i + 1))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vin {
    pub text: String,
    pub bytes: Vec<u8>,
}

/// Mode 09 PID 02. On CAN the reply carries a message count byte (01) before the 17 characters.
pub fn vin<T: Transport>(link: &mut Link<T>) -> Result<Read<Vin>, DiagError> {
    let payload = [VEHICLE_INFORMATION, VIN_PID];
    let outcome = request(link, &payload)?;
    read_with(&payload, outcome, 2, parse_vin)
}

pub fn parse_vin(rest: &[u8]) -> Result<Vin, &'static str> {
    let chars = match rest.len() {
        18 => &rest[1..],
        17 => rest,
        _ => return Err("a VIN is 17 characters"),
    };
    if !chars.iter().all(|c| c.is_ascii_alphanumeric()) {
        return Err("a VIN is letters and digits");
    }
    Ok(Vin {
        text: String::from_utf8_lossy(chars).into_owned(),
        bytes: chars.to_vec(),
    })
}

/// Modes 03, 07 and 0A: the codes the ECU reports.
pub fn dtcs<T: Transport>(link: &mut Link<T>, mode: u8) -> Result<Read<Vec<String>>, DiagError> {
    let payload = [mode];
    let outcome = request(link, &payload)?;
    read_with(&payload, outcome, 1, parse_dtcs)
}

/// After the mode byte: on CAN a count byte, then 2-byte codes; 0000 entries are padding.
pub fn parse_dtcs(rest: &[u8]) -> Result<Vec<String>, &'static str> {
    let (&count, codes) = rest.split_first().ok_or("no DTC count")?;
    if codes.len() != usize::from(count) * 2 {
        return Err("the DTC count does not match the codes");
    }
    Ok(codes
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|c| **c != [0, 0])
        .map(|&[a, b]| obd_code(a, b))
        .collect())
}

fn map_empty<T, U>(r: Read<T>) -> Read<U> {
    match r {
        Read::Value(_) | Read::NoData => Read::NoData,
        Read::Negative(n) => Read::Negative(n),
        Read::PendingUnresolved => Read::PendingUnresolved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmaps_decode_to_pids() {
        // FRPM rev F's example reply to 0100: 41 00 BE 1F A8 13.
        let pids = pids_in(0, [0xBE, 0x1F, 0xA8, 0x13]);
        assert_eq!(
            pids,
            vec![
                0x01, 0x03, 0x04, 0x05, 0x06, 0x07, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x13, 0x15,
                0x1C, 0x1F, 0x20
            ]
        );
        assert_eq!(pids_in(0x20, [0x80, 0, 0, 1]), vec![0x21, 0x40]);
    }

    #[test]
    fn every_pid_a_bitmap_names_is_a_pid_byte() {
        // Every bit of every bitmap, chained to E0: the last bit of E0 would be PID 0x100.
        for base in (0..=0xE0u8).step_by(0x20) {
            let pids = pids_in(base, [0xFF; 4]);
            let want: Vec<u8> = (1..=32u16)
                .map(|i| u16::from(base) + i)
                .filter_map(|p| u8::try_from(p).ok())
                .collect();
            assert_eq!(pids, want, "base {base:02X}");
        }
    }

    #[test]
    fn a_read_of_every_bitmap_to_e0_ends_with_pid_ff() {
        let mut script = String::from(concat!(
            "{\"tx\":\"ATZ\\r\"}\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n",
            "{\"tx\":\"ATE0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATL0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATS0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATH1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATCAF1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATCFC1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATI\\r\"}\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n",
            "{\"tx\":\"STI\\r\"}\n{\"rx\":\"?\\r\\r>\"}\n",
            "{\"tx\":\"STDI\\r\"}\n{\"rx\":\"?\\r\\r>\"}\n",
            "{\"tx\":\"STVR\\r\"}\n{\"rx\":\"?\\r\\r>\"}\n",
            "{\"tx\":\"ATSH7E0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"ATCRA7E8\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"STCFCPC\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
            "{\"tx\":\"STCFCPA7E0,7E8\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
        ));
        for base in (0..=0xE0u8).step_by(0x20) {
            script.push_str(&format!(
                "{{\"tx\":\"01{base:02X}\\r\"}}\n{{\"rx\":\"7E80641{base:02X}FFFFFFFF\\r\\r>\"}}\n"
            ));
        }
        let mut link = vt_link::Link::new(vt_link::replay::ReplayTransport::new(
            vt_link::replay::ReplayScript::from_text(&script).unwrap(),
            "test",
        ));
        link.init(vt_link::Reset::Full).unwrap();
        link.set_target(vt_link::Target {
            request: 0x7E0,
            response: 0x7E8,
        })
        .unwrap();
        let pids = supported_pids(&mut link).unwrap();
        assert_eq!(pids, Read::Value((1..=0xFF).collect::<Vec<u8>>()));
    }

    #[test]
    fn vins_parse_with_or_without_the_count_byte() {
        let mut rest = vec![0x01];
        rest.extend_from_slice(b"1FTEW1CP4GKF12345");
        assert_eq!(parse_vin(&rest).unwrap().text, "1FTEW1CP4GKF12345");
        assert_eq!(
            parse_vin(b"1FTEW1CP4GKF12345").unwrap().text,
            "1FTEW1CP4GKF12345"
        );
        assert!(parse_vin(b"1FTEW").is_err());
        assert!(parse_vin(b"1FTEW1CP4GKF1234\0").is_err());
    }

    #[test]
    fn obd_dtcs_parse() {
        assert_eq!(
            parse_dtcs(&[0x02, 0x04, 0x20, 0x01, 0x71]).unwrap(),
            vec!["P0420", "P0171"]
        );
        assert_eq!(parse_dtcs(&[0x00]).unwrap(), Vec::<String>::new());
        assert!(parse_dtcs(&[0x02, 0x04, 0x20]).is_err());
        assert!(parse_dtcs(&[]).is_err());
    }
}
