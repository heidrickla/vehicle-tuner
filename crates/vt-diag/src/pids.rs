//! Mode 01 live-data PIDs a logger reads (SAE J1979 scalings), and the decoding of one reply
//! that carries several of them.

use crate::obd::CURRENT_DATA;
use crate::response::{DiagError, Read, read_with, request};
use vt_link::{Link, Transport};

/// The guard admits mode 01 with one to six PIDs.
pub const MAX_PER_REQUEST: usize = 6;

#[derive(Debug, Clone, Copy)]
pub struct PidInfo {
    pub pid: u8,
    pub name: &'static str,
    pub unit: &'static str,
    /// Data bytes after the PID byte.
    pub len: usize,
    decode: fn(&[u8]) -> f64,
}

fn a(d: &[u8]) -> f64 {
    f64::from(d[0])
}

fn ab(d: &[u8]) -> f64 {
    f64::from(u16::from_be_bytes([d[0], d[1]]))
}

const TABLE: &[PidInfo] = &[
    PidInfo {
        pid: 0x04,
        name: "engine load",
        unit: "%",
        len: 1,
        decode: |d| a(d) * 100.0 / 255.0,
    },
    PidInfo {
        pid: 0x05,
        name: "coolant temperature",
        unit: "C",
        len: 1,
        decode: |d| a(d) - 40.0,
    },
    PidInfo {
        pid: 0x0B,
        name: "manifold absolute pressure",
        unit: "kPa",
        len: 1,
        decode: a,
    },
    PidInfo {
        pid: 0x0C,
        name: "engine speed",
        unit: "rpm",
        len: 2,
        decode: |d| ab(d) / 4.0,
    },
    PidInfo {
        pid: 0x0D,
        name: "vehicle speed",
        unit: "km/h",
        len: 1,
        decode: a,
    },
    PidInfo {
        pid: 0x0E,
        name: "timing advance",
        unit: "deg",
        len: 1,
        decode: |d| a(d) / 2.0 - 64.0,
    },
    PidInfo {
        pid: 0x0F,
        name: "intake air temperature",
        unit: "C",
        len: 1,
        decode: |d| a(d) - 40.0,
    },
    PidInfo {
        pid: 0x10,
        name: "mass air flow",
        unit: "g/s",
        len: 2,
        decode: |d| ab(d) / 100.0,
    },
    PidInfo {
        pid: 0x11,
        name: "throttle position",
        unit: "%",
        len: 1,
        decode: |d| a(d) * 100.0 / 255.0,
    },
    PidInfo {
        pid: 0x1F,
        name: "time since engine start",
        unit: "s",
        len: 2,
        decode: ab,
    },
    PidInfo {
        pid: 0x21,
        name: "distance with the check-engine light on",
        unit: "km",
        len: 2,
        decode: ab,
    },
    PidInfo {
        pid: 0x2F,
        name: "fuel level",
        unit: "%",
        len: 1,
        decode: |d| a(d) * 100.0 / 255.0,
    },
    PidInfo {
        pid: 0x31,
        name: "distance since codes were cleared",
        unit: "km",
        len: 2,
        decode: ab,
    },
    PidInfo {
        pid: 0x33,
        name: "barometric pressure",
        unit: "kPa",
        len: 1,
        decode: a,
    },
    PidInfo {
        pid: 0x42,
        name: "control module voltage",
        unit: "V",
        len: 2,
        decode: |d| ab(d) / 1000.0,
    },
    PidInfo {
        pid: 0x46,
        name: "ambient air temperature",
        unit: "C",
        len: 1,
        decode: |d| a(d) - 40.0,
    },
    PidInfo {
        pid: 0x5C,
        name: "engine oil temperature",
        unit: "C",
        len: 1,
        decode: |d| a(d) - 40.0,
    },
    PidInfo {
        pid: 0xA6,
        name: "odometer",
        unit: "km",
        len: 4,
        decode: |d| f64::from(u32::from_be_bytes([d[0], d[1], d[2], d[3]])) / 10.0,
    },
];

pub fn info(pid: u8) -> Option<&'static PidInfo> {
    TABLE.iter().find(|p| p.pid == pid)
}

pub fn known() -> impl Iterator<Item = &'static PidInfo> {
    TABLE.iter()
}

#[derive(Debug, Clone, PartialEq)]
pub struct PidValue {
    pub pid: u8,
    pub value: f64,
    pub raw: Vec<u8>,
}

/// The data after `41`: PID, its bytes, the next PID, in any order the ECU chose. Every PID
/// asked for must be there once; one not asked for, or a length that does not fit, is malformed.
pub fn parse_values(asked: &[u8], rest: &[u8]) -> Result<Vec<PidValue>, &'static str> {
    let mut out: Vec<PidValue> = Vec::new();
    let mut pos = 0;
    while pos < rest.len() {
        let pid = rest[pos];
        let p = info(pid).ok_or("a PID the table does not know")?;
        if !asked.contains(&pid) || out.iter().any(|v| v.pid == pid) {
            return Err("a PID that was not asked for, or twice");
        }
        let raw = rest
            .get(pos + 1..pos + 1 + p.len)
            .ok_or("a PID's data is cut short")?;
        out.push(PidValue {
            pid,
            value: (p.decode)(raw),
            raw: raw.to_vec(),
        });
        pos += 1 + p.len;
    }
    if out.len() != asked.len() {
        return Err("a PID asked for is missing");
    }
    Ok(out)
}

/// Reads up to six known PIDs in one mode 01 request, which the read-only guard admits.
pub fn read<T: Transport>(
    link: &mut Link<T>,
    pids: &[u8],
) -> Result<Read<Vec<PidValue>>, DiagError> {
    debug_assert!(!pids.is_empty() && pids.len() <= MAX_PER_REQUEST);
    let mut payload = vec![CURRENT_DATA];
    payload.extend_from_slice(pids);
    let outcome = request(link, &payload)?;
    read_with(&payload, outcome, 1, |rest| parse_values(pids, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_and_combined_replies_decode() {
        let v = parse_values(&[0x0D], &[0x0D, 0x66]).unwrap();
        assert_eq!(v[0].value, 102.0);
        // The ECU may answer in its own order.
        let v = parse_values(
            &[0x0D, 0x0C, 0x33],
            &[0x0C, 0x1A, 0xF8, 0x33, 0x62, 0x0D, 0x66],
        )
        .unwrap();
        let by = |p: u8| v.iter().find(|x| x.pid == p).unwrap().value;
        assert_eq!(by(0x0C), 1726.0);
        assert_eq!(by(0x33), 98.0);
        assert_eq!(by(0x0D), 102.0);
        assert_eq!(
            parse_values(&[0xA6], &[0xA6, 0x00, 0x01, 0xE2, 0x40]).unwrap()[0].value,
            12_345.6
        );
        assert_eq!(parse_values(&[0x05], &[0x05, 0x28]).unwrap()[0].value, 0.0);
    }

    #[test]
    fn replies_that_do_not_fit_are_refused() {
        assert!(
            parse_values(&[0x0D, 0x0C], &[0x0D, 0x66]).is_err(),
            "missing"
        );
        assert!(parse_values(&[0x0C], &[0x0C, 0x1A]).is_err(), "cut short");
        assert!(
            parse_values(&[0x0D], &[0x0D, 0x66, 0x0C, 0x1A, 0xF8]).is_err(),
            "not asked"
        );
        assert!(
            parse_values(&[0x0D, 0x0C], &[0x0D, 0x66, 0x05, 0x28]).is_err(),
            "one asked for swapped for one not"
        );
        assert!(
            parse_values(&[0x0D], &[0x0D, 0x66, 0x0D, 0x66]).is_err(),
            "twice"
        );
        assert!(parse_values(&[0x02], &[0x02, 0x00]).is_err(), "unknown");
    }

    #[test]
    fn a_full_request_is_one_the_guard_admits() {
        let mut g = vt_link::ReadOnlyGuard::new();
        let caf = g.approve("ATCAF1").unwrap();
        g.delivered(&caf);
        let six: String = known()
            .take(MAX_PER_REQUEST)
            .map(|p| format!("{:02X}", p.pid))
            .collect();
        assert!(g.approve(&format!("01{six}")).is_ok());
        assert!(
            g.approve(&format!("01{six}0D")).is_err(),
            "a seventh PID is refused"
        );
    }

    /// SAE J1979's formulas, written out apart from the table: (bytes, value).
    fn reference(pid: u8, d: &[u8]) -> f64 {
        let n = d.iter().fold(0u64, |acc, &b| acc * 256 + u64::from(b)) as f64;
        match pid {
            0x04 | 0x11 | 0x2F => n * 100.0 / 255.0,
            0x05 | 0x0F | 0x46 | 0x5C => n - 40.0,
            0x0B | 0x0D | 0x1F | 0x21 | 0x31 | 0x33 => n,
            0x0C => n / 4.0,
            0x0E => n / 2.0 - 64.0,
            0x10 => n / 100.0,
            0x42 => n / 1000.0,
            0xA6 => n / 10.0,
            _ => panic!("no reference for {pid:02X}"),
        }
    }

    #[test]
    fn every_scaling_matches_j1979_at_both_ends() {
        let ends: &[(u8, f64, f64)] = &[
            (0x04, 0.0, 100.0),
            (0x05, -40.0, 215.0),
            (0x0B, 0.0, 255.0),
            (0x0C, 0.0, 16_383.75),
            (0x0D, 0.0, 255.0),
            (0x0E, -64.0, 63.5),
            (0x0F, -40.0, 215.0),
            (0x10, 0.0, 655.35),
            (0x11, 0.0, 100.0),
            (0x1F, 0.0, 65_535.0),
            (0x21, 0.0, 65_535.0),
            (0x2F, 0.0, 100.0),
            (0x31, 0.0, 65_535.0),
            (0x33, 0.0, 255.0),
            (0x42, 0.0, 65.535),
            (0x46, -40.0, 215.0),
            (0x5C, -40.0, 215.0),
            (0xA6, 0.0, 429_496_729.5),
        ];
        assert_eq!(ends.len(), known().count());
        for &(pid, low, high) in ends {
            let p = info(pid).unwrap();
            let decode =
                |b: u8| parse_values(&[pid], &[[pid].as_slice(), &vec![b; p.len]].concat());
            assert_eq!(decode(0x00).unwrap()[0].value, low, "{pid:02X}");
            assert!(
                (decode(0xFF).unwrap()[0].value - high).abs() < 1e-9,
                "{pid:02X}"
            );
        }
    }

    /// Every set of one to six known PIDs, answered in reverse order with bytes that differ
    /// per PID: the whole reply decodes to the reference values, and every reply cut short,
    /// carrying one PID more, or with an asked PID swapped for one not asked, is refused.
    #[test]
    fn every_pid_set_decodes_whole_and_refuses_any_cut_or_addition() {
        let all: Vec<&PidInfo> = known().collect();
        let mut sets = 0;
        for mask in 1u32..(1 << all.len()) {
            if mask.count_ones() as usize > MAX_PER_REQUEST {
                continue;
            }
            let asked: Vec<&PidInfo> = all
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, p)| *p)
                .collect();
            let pids: Vec<u8> = asked.iter().map(|p| p.pid).collect();
            let mut reply = Vec::new();
            let mut bytes = Vec::new();
            for (k, p) in asked.iter().enumerate().rev() {
                let b: Vec<u8> = (0..p.len)
                    .map(|j| (mask as usize * 31 + k * 7 + j * 13) as u8)
                    .collect();
                reply.push(p.pid);
                reply.extend(&b);
                bytes.push((p.pid, b));
            }
            let got = parse_values(&pids, &reply).unwrap();
            assert_eq!(got.len(), pids.len());
            for v in &got {
                let sent = &bytes.iter().find(|(pid, _)| *pid == v.pid).unwrap().1;
                assert_eq!(&v.raw, sent, "{:02X}", v.pid);
                assert_eq!(v.value, reference(v.pid, sent), "{:02X}", v.pid);
            }
            for cut in 0..reply.len() {
                assert!(
                    parse_values(&pids, &reply[..cut]).is_err(),
                    "{reply:02X?} cut at {cut}"
                );
            }
            if let Some(extra) = all.iter().find(|p| !pids.contains(&p.pid)) {
                let mut more = reply.clone();
                more.push(extra.pid);
                more.extend(vec![0; extra.len]);
                assert!(
                    parse_values(&pids, &more).is_err(),
                    "{:02X} added",
                    extra.pid
                );
            }
            // The first PID asked is the last answered; one of its length takes its place.
            let first = asked[0];
            let at = reply.len() - 1 - first.len;
            if let Some(other) = all
                .iter()
                .find(|p| p.len == first.len && !pids.contains(&p.pid))
            {
                let mut swapped = reply.clone();
                swapped[at] = other.pid;
                assert!(
                    parse_values(&pids, &swapped).is_err(),
                    "{:02X} for {:02X}",
                    other.pid,
                    first.pid
                );
            }
            sets += 1;
        }
        assert_eq!(sets, 31_179);
    }

    #[test]
    fn every_entry_is_unique_and_fits_one_request() {
        let mut seen = Vec::new();
        for p in known() {
            assert!(!seen.contains(&p.pid), "{:02X}", p.pid);
            seen.push(p.pid);
            assert!((1..=4).contains(&p.len));
        }
    }
}
