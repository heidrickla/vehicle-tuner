//! Every route to the adapter from the desktop is a `Link`, so every request and adapter command
//! a caller can name is driven through one here, against a fake adapter that records what it
//! was sent. The reference sets are written out in this file, apart from the guard's own lists,
//! so a widened allowlist shows up as a line the reference does not hold.

use std::collections::BTreeSet;
use std::io;
use std::time::Duration;
use vt_link::{Approved, Link, Reset, Target, Transport, WriteGrant};

/// Answers like an STN adapter: a banner for a reset, OK for any other command, NO DATA for a
/// request. Every line it is sent is kept.
#[derive(Default)]
struct FakeAdapter {
    sent: Vec<String>,
    pending: Vec<u8>,
}

impl Transport for FakeAdapter {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        let text = String::from_utf8_lossy(line.as_bytes()).into_owned();
        let cmd = text.trim_end_matches('\r');
        let answer = if cmd == "ATZ" || cmd == "ATWS" {
            "ELM327 v1.4b\r\r>"
        } else if cmd.starts_with("AT") || cmd.starts_with("ST") {
            "OK\r\r>"
        } else {
            "NO DATA\r\r>"
        };
        self.pending.extend_from_slice(answer.as_bytes());
        self.sent.push(cmd.to_string());
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> io::Result<usize> {
        let n = self.pending.len().min(buf.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }

    fn describe(&self) -> String {
        "fake".into()
    }
}

fn ready() -> Link<FakeAdapter> {
    let mut link = Link::new(FakeAdapter::default());
    link.init(Reset::Full).unwrap();
    link.set_target(Target {
        request: 0x7E0,
        response: 0x7E8,
    })
    .unwrap();
    link
}

/// The reads the record allows: OBD 01 (one to six PIDs), 03, 07, 0A, 09 (one PID), UDS 22 (one
/// to three DIDs) and 19 with sub-functions 01, 02, 03, 04, 06, 0A in their own lengths.
fn is_allowed_read(p: &[u8]) -> bool {
    match (p[0], p.len()) {
        (0x01, 2..=7) | (0x03 | 0x07 | 0x0A, 1) | (0x09, 2) | (0x22, 3 | 5 | 7) => true,
        (0x19, n) => matches!(
            (p.get(1), n),
            (Some(1 | 2), 3) | (Some(3 | 0x0A), 2) | (Some(4 | 6), 6)
        ),
        _ => false,
    }
}

fn hex(p: &[u8]) -> String {
    p.iter().map(|b| format!("{b:02X}")).collect()
}

#[test]
fn only_the_read_allowlist_reaches_the_adapter_of_every_service_and_length() {
    let mut link = ready();
    let before = link.transport().sent.len();
    let mut wanted = BTreeSet::new();
    for sid in 0..=0xFFu8 {
        for len in 1..=8usize {
            for second in [0x00, 0x01, 0x02, 0x03, 0x04, 0x06, 0x0A, 0x14, 0x81, 0xFF] {
                let mut p = vec![sid; len];
                if len > 1 {
                    p[1] = second;
                }
                let _ = link.request(&p);
                if is_allowed_read(&p) {
                    wanted.insert(hex(&p));
                }
            }
        }
    }
    let reached: BTreeSet<String> = link.transport().sent[before..].iter().cloned().collect();
    let extra: Vec<&String> = reached.difference(&wanted).collect();
    let missing: Vec<&String> = wanted.difference(&reached).collect();
    assert!(extra.is_empty(), "sent past the reference: {extra:?}");
    assert!(missing.is_empty(), "allowed reads not sent: {missing:?}");
}

#[test]
fn no_write_reaches_the_adapter_without_a_grant() {
    let mut link = ready();
    let before = link.transport().sent.len();
    for sid in 0..=0xFFu8 {
        for did in [0xDE00u16, 0xDE0B, 0xDEFF, 0xF190, 0x0000] {
            for len in 3..=12usize {
                let mut p = vec![0u8; len];
                p[0] = sid;
                p[1..3].copy_from_slice(&did.to_be_bytes());
                assert!(link.request_write(&p).is_err(), "{}", hex(&p));
            }
        }
    }
    assert_eq!(link.transport().sent.len(), before);
}

#[test]
fn a_grant_alone_opens_nothing() {
    let mut link = ready();
    let mut grant = WriteGrant::new("ford-f150-2016", "1FTEW1CP4GKF12345").unwrap();
    for digit in 0..18 {
        grant.open_digit(0x7E0, 0xDE00, digit, 0xF);
    }
    link.grant_writes(Some(grant));
    // The adapter answers NO DATA, so neither the VIN nor the block is known.
    link.request(&[0x09, 0x02]).unwrap();
    link.request(&[0x22, 0xDE, 0x00]).unwrap();
    let before = link.transport().sent.len();
    for p in [&[0x2E, 0xDE, 0x00, 0x01][..], &[0x10, 0x03]] {
        assert!(link.request_write(p).is_err());
    }
    assert_eq!(link.transport().sent.len(), before);
}

/// Commands that change no stored setting and put nothing on the bus beyond flow control.
fn is_allowed_command(c: &str) -> bool {
    const PLAIN: &[&str] = &[
        "ATZ",
        "ATWS",
        "ATE0",
        "ATL0",
        "ATS0",
        "ATS1",
        "ATH1",
        "ATCAF1",
        "ATCAF0",
        "ATCFC1",
        "ATI",
        "STI",
        "STDI",
        "STVR",
        "STP33",
        "STP53",
        "STPBR125000",
        "STPBR500000",
        "STPBRR",
        "STPR",
        "STPRS",
        "STPO",
        "STPC",
        "STCFCPC",
        "STCSEGT1",
        "STCMM0",
        "STMA",
    ];
    let id = |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_hexdigit());
    PLAIN.contains(&c)
        || c.strip_prefix("ATSH").is_some_and(id)
        || c.strip_prefix("ATCRA")
            .is_some_and(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'X'))
        || c.strip_prefix("STCFCPA")
            .and_then(|s| s.split_once(','))
            .is_some_and(|(a, b)| id(a) && id(b))
        || c.strip_prefix("STPTO")
            .and_then(|s| s.parse::<u32>().ok())
            .is_some_and(|ms| (1..=5000).contains(&ms))
}

#[test]
fn only_commands_that_store_nothing_reach_the_adapter() {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut lines = Vec::new();
    for prefix in ["AT", "ST"] {
        for a in ALPHABET {
            lines.push(format!("{prefix}{}", *a as char));
            for b in ALPHABET {
                lines.push(format!("{prefix}{}{}", *a as char, *b as char));
                for c in ALPHABET {
                    lines.push(format!(
                        "{prefix}{}{}{}",
                        *a as char, *b as char, *c as char
                    ));
                }
            }
        }
    }
    // Every command the STN11xx and ELM327 manuals give an argument to, with arguments of each form.
    for name in [
        "ATSH", "ATCRA", "ATCF", "ATCM", "ATSP", "ATTP", "ATPP", "ATSD", "ATST", "ATAT", "ATBRD",
        "ATSR", "ATTA", "ATCP", "ATFC", "STCFCPA", "STPTO", "STPBR", "STP", "STPX", "STSATI",
        "STSDI", "STBR", "STSBR", "STUFC", "STCSEGT", "STVCAL", "STSLCS", "STBTDN", "STFAC",
        "STFAP", "STFAB", "STFAFC", "STPCB", "STCMM",
    ] {
        for arg in [
            "", "0", "1", "6", "00", "7E0", "7EX", "18DAF110", "7E0,7E8", "300", "6000", "500000",
            "0CSV23", "FFON", "0, 0, 0", "ON", "OFF",
        ] {
            lines.push(format!("{name}{arg}"));
            lines.push(format!("{} {arg}", name.to_ascii_lowercase()));
        }
    }
    let mut link = ready();
    let before = link.transport().sent.len();
    for l in &lines {
        // A refused line leaves the link in step, so later lines are still judged.
        let _ = link.exchange(l, Duration::from_millis(50));
        assert!(
            link.out_of_step().is_none(),
            "{l:?} put the link out of step"
        );
    }
    let extra: Vec<&String> = link.transport().sent[before..]
        .iter()
        .filter(|c| !is_allowed_command(c))
        .collect();
    assert!(extra.is_empty(), "sent past the reference: {extra:?}");
}

#[test]
fn a_line_is_one_line() {
    let mut link = ready();
    let before = link.transport().sent.len();
    for l in [
        "0100\r2EDE00",
        "0100\n2EDE00",
        "0100\r\n",
        "ATSH7E0;2E",
        "22F188\t",
        "22F188\u{0}",
        "0100\u{85}2E",
        "ATZ\u{2028}",
    ] {
        assert!(
            link.exchange(l, Duration::from_millis(50)).is_err(),
            "{l:?}"
        );
    }
    assert_eq!(link.transport().sent.len(), before);
}
