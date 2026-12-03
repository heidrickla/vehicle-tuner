//! Which vehicle a result is about. A read, a snapshot or a recording is attributed to a vehicle,
//! and given that vehicle's facts (its factory file, its tire value), only once the VIN read from
//! it has been compared here with the VIN the profile or file names.
//!
//! Corruption on the way is the frame layer's to catch; here a VIN answer is only judged as a
//! claim about the vehicle. Every well-formed answer is a vote and any two that differ name no
//! vehicle, so a garbled answer that got through, or a module from another truck, can only make
//! the vehicle unknown, never another one.

use crate::obd::{self, Vin};
use crate::response::{DiagError, Read};
use crate::uds;
use std::fmt;
use vt_link::{Link, LinkError, Target, Transport};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// The vehicle gave no VIN, so it may be any vehicle.
    Unread {
        expected: String,
    },
    Differs {
        expected: String,
        read: String,
    },
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mismatch::Unread { expected } => {
                write!(
                    f,
                    "no VIN was read that names one vehicle, so the vehicle may not be {expected}"
                )
            }
            Mismatch::Differs { expected, read } => {
                write!(f, "the VIN read is {read}, not {expected}")
            }
        }
    }
}

impl std::error::Error for Mismatch {}

/// Whether the VIN read from a vehicle is the expected one; letters compare without case.
pub fn check(expected: &str, read: Option<&str>) -> Result<(), Mismatch> {
    match read.map(str::trim) {
        Some(r) if r.eq_ignore_ascii_case(expected.trim()) => Ok(()),
        Some(r) if !r.is_empty() => Err(Mismatch::Differs {
            expected: expected.trim().to_string(),
            read: r.to_string(),
        }),
        _ => Err(Mismatch::Unread {
            expected: expected.trim().to_string(),
        }),
    }
}

/// The VIN a read names. `pcm` is the PCM's answer to mode 09 PID 02; `modules` are F190
/// answers keyed by the module that gave them (the PCM's own F190 is one module among them).
/// Only well-formed answers are votes (`is_vin`), all votes must agree, and the vehicle is named
/// by the PCM's 09 02 or, without it, by at least two modules, so that one module from another
/// truck can never name its truck alone. A module answering twice still counts once.
pub fn vin_of<'a, K: Ord>(
    pcm: Option<&'a str>,
    modules: impl IntoIterator<Item = (K, &'a str)>,
) -> Option<String> {
    let pcm = pcm.and_then(normal);
    let mut voters = std::collections::BTreeSet::new();
    let mut named = pcm.clone();
    for (k, v) in modules {
        let Some(v) = normal(v) else { continue };
        if named.as_ref().is_some_and(|n| *n != v) {
            return None;
        }
        named = Some(v);
        voters.insert(k);
    }
    named.filter(|_| pcm.is_some() || voters.len() >= 2)
}

/// A VIN answer in the form `vin_of` and the profiles compare: trimmed and in capitals, when it
/// is well formed.
fn normal(v: &str) -> Option<String> {
    let v = v.trim().to_ascii_uppercase();
    is_vin(&v).then_some(v)
}

/// A well-formed VIN, letters in either case: 17 characters of the VIN alphabet (digits and
/// letters but I, O and Q), and not a placeholder of one character repeated, as a module that
/// was never given a VIN stores. The check digit is not required: only North American VINs carry
/// one, and a garbled answer is the frame layer's to catch.
pub fn is_vin(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 17
        && b.iter().all(|c| {
            c.is_ascii_digit()
                || (c.is_ascii_alphabetic()
                    && !matches!(c.to_ascii_uppercase(), b'I' | b'O' | b'Q'))
        })
        && b.iter().any(|c| !c.eq_ignore_ascii_case(&b[0]))
}

/// The text of a VIN as a module stores it: the bytes up to any trailing NUL, space or FF
/// padding, when they are printable ASCII.
pub fn vin_text(bytes: &[u8]) -> Option<String> {
    let end = bytes
        .iter()
        .rposition(|b| !matches!(b, 0x00 | b' ' | 0xFF))
        .map_or(0, |i| i + 1);
    let text = &bytes[..end];
    text.iter()
        .all(|b| b.is_ascii_graphic())
        .then(|| String::from_utf8_lossy(text).into_owned())
}

/// Whether a failure judged only the reply, with the adapter at its prompt and the link in step:
/// an adapter line no layer expected (a digit or carriage return lost on the way), frames that do
/// not hold together, or a message that is not the service's answer. Asking again can succeed.
/// Anything else (the prompt lost, a timeout, the transport gone) leaves the link unusable.
pub fn content_error<T: Transport>(link: &Link<T>, e: &DiagError) -> bool {
    link.out_of_step().is_none()
        && matches!(
            e,
            DiagError::Link(LinkError::Adapter { .. } | LinkError::Frame { .. })
                | DiagError::Unexpected { .. }
                | DiagError::Malformed { .. }
        )
}

/// Runs `step`, and once more when it fails on content alone (`content_error`).
pub fn twice<T: Transport, R>(
    link: &mut Link<T>,
    mut step: impl FnMut(&mut Link<T>) -> Result<R, DiagError>,
) -> Result<R, DiagError> {
    match step(link) {
        Err(e) if content_error(link, &e) => step(link),
        r => r,
    }
}

/// The PCM's VIN (mode 09 PID 02) on the current target, asked once more on a content error.
pub fn read_pcm_vin<T: Transport>(link: &mut Link<T>) -> Result<Read<Vin>, DiagError> {
    twice(link, obd::vin)
}

/// A module's F190 on the current target, asked once more on a content error.
pub fn read_f190<T: Transport>(link: &mut Link<T>) -> Result<Read<Vec<u8>>, DiagError> {
    twice(link, |l| uds::read_did(l, F190))
}

/// Sets the target, asking once more when the adapter answers a command with an error.
fn aim<T: Transport>(link: &mut Link<T>, t: Target) -> Result<(), DiagError> {
    twice(link, |l| l.set_target(t).map_err(DiagError::from))
}

/// What a link says about the vehicle, and where it left the link.
#[derive(Debug)]
pub struct Identified {
    /// The PCM's answer to 09 02, or why there is none.
    pub pcm: Result<Read<Vin>, String>,
    /// Each module asked for F190 (only when the PCM gave no well-formed VIN), by its target,
    /// with the stored text, or why there is none.
    pub modules: Vec<(Target, Result<String, String>)>,
    /// The VIN `vin_of` takes from the answers.
    pub vin: Option<String>,
    /// A failure that left the link unusable (`content_error` false); nothing more was asked.
    pub failed: Option<LinkError>,
    /// Whether the link is at the PCM, as a run that goes on needs it.
    pub at_pcm: bool,
}

/// Aims the link at the PCM and reads its VIN; when it gives no well-formed VIN, asks each of
/// `modules` for F190 and aims the link back at the PCM. Each step is asked once more on a
/// content error. A module that cannot be reached or answered is recorded against that module
/// and the rest are asked; only a failure that leaves the link unusable ends it, in `failed`.
pub fn identify<T: Transport>(link: &mut Link<T>, pcm: Target, modules: &[Target]) -> Identified {
    let mut out = Identified {
        pcm: Err("not asked".into()),
        modules: Vec::new(),
        vin: None,
        failed: None,
        at_pcm: false,
    };
    // A failure that is not a content error ends identification where it stands.
    let hard = |link: &Link<T>, e: DiagError, out: &mut Identified| -> Result<String, ()> {
        if content_error(link, &e) {
            return Ok(e.to_string());
        }
        // Only a link failure or a lost step is not a content error.
        out.failed = Some(match e {
            DiagError::Link(l) => l,
            _ => LinkError::OutOfStep {
                since: link.out_of_step().unwrap_or_default().to_string(),
            },
        });
        Err(())
    };
    let finish = |link: &Link<T>, mut out: Identified| {
        out.at_pcm = out.failed.is_none() && link.target() == Some(pcm);
        out
    };
    out.pcm = match aim(link, pcm).and_then(|()| read_pcm_vin(link)) {
        Ok(r) => Ok(r),
        Err(e) => match hard(link, e, &mut out) {
            Ok(why) => Err(why),
            Err(()) => return finish(link, out),
        },
    };
    let pcm_vin = match &out.pcm {
        Ok(Read::Value(v)) => Some(v.text.clone()),
        _ => None,
    };
    if !pcm_vin.as_deref().is_some_and(is_vin) && !modules.is_empty() {
        for &t in modules {
            let text = match aim(link, t).and_then(|()| read_f190(link)) {
                Ok(Read::Value(v)) => vin_text(&v).ok_or_else(|| "not text".to_string()),
                Ok(_) => Err("no VIN".to_string()),
                Err(e) => match hard(link, e, &mut out) {
                    Ok(why) => Err(why),
                    Err(()) => return finish(link, out),
                },
            };
            out.modules.push((t, text));
        }
        if let Err(e) = aim(link, pcm)
            && hard(link, e, &mut out).is_err()
        {
            return finish(link, out);
        }
    }
    out.vin = vin_of(
        pcm_vin.as_deref(),
        out.modules
            .iter()
            .filter_map(|(t, r)| r.as_deref().ok().map(|v| (t.response, v))),
    );
    finish(link, out)
}

/// The DID that holds a module's copy of the VIN.
pub const F190: u16 = 0xF190;

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "1FTEW1CP4GKF12345";
    const OTHER: &str = "2C4RDJAG2GR000000";
    // A European VIN: no check digit, the ninth character is Z.
    const EUROPEAN: &str = "WVWZZZ1JZXW000001";

    #[test]
    fn only_the_same_vin_matches() {
        assert_eq!(check(OURS, Some("1ftew1cp4gkf12345")), Ok(()));
        assert!(matches!(
            check(OURS, Some(OTHER)),
            Err(Mismatch::Differs { .. })
        ));
        for read in [None, Some(""), Some("  ")] {
            assert!(matches!(check(OURS, read), Err(Mismatch::Unread { .. })));
        }
    }

    #[test]
    fn a_vin_is_well_formed_by_its_alphabet_and_length_in_either_case() {
        for v in [
            OURS,
            OTHER,
            EUROPEAN,
            "1ftew1cp4gkf12345",
            "1FTEW1CPXGK000005",
            "1FTEW1CP5GKF12345", // a check digit that does not hold is no concern here
        ] {
            assert!(is_vin(v), "{v}");
        }
        for v in [
            "1FTEW1CP4GKF1234",
            "1FTEW1CP4GKF123450",
            "1FTEW1CP4GKF1234-",
            "IFTEW1CP4GKF12345",
            "1FTEW1CP4GKFO2345",
            "1FTEW1CP4GKF1234q",
            "00000000000000000",
            "AAAAAAAAAAAAAAAAA",
            "aAaAaAaAaAaAaAaAa",
            "                 ",
        ] {
            assert!(!is_vin(v), "{v}");
        }
    }

    #[test]
    fn every_well_formed_answer_is_a_vote_and_any_disagreement_names_nothing() {
        let none: [(u16, &str); 0] = [];
        assert_eq!(vin_of(Some(OURS), none).as_deref(), Some(OURS));
        assert_eq!(vin_of(Some(EUROPEAN), none).as_deref(), Some(EUROPEAN));
        assert_eq!(
            vin_of(Some("1ftew1cp4gkf12345"), none).as_deref(),
            Some(OURS)
        );
        assert_eq!(vin_of(Some(OURS), [(1, OURS)]).as_deref(), Some(OURS));
        // A PCM naming another vehicle is a vote too: modules cannot outvote it.
        assert_eq!(vin_of(Some(OTHER), [(1, OURS), (2, OURS)]), None);
        assert_eq!(vin_of(Some(OURS), [(1, OTHER)]), None);
        assert_eq!(vin_of(None, [(1, OURS), (2, OURS)]).as_deref(), Some(OURS));
        assert_eq!(vin_of(None, [(1, OURS)]), None, "one module alone");
        assert_eq!(
            vin_of(None, [(1, OURS), (1, OURS)]),
            None,
            "one module twice"
        );
        assert_eq!(vin_of(None, [(1, OURS), (2, OURS), (3, OTHER)]), None);
        // A blank module and a malformed answer are no votes either way.
        let blank = "00000000000000000";
        assert_eq!(
            vin_of(None, [(1, OURS), (2, blank), (3, OURS)]).as_deref(),
            Some(OURS)
        );
        assert_eq!(
            vin_of(Some(OURS), [(1, "1FTEW1CP4GKF1234")]).as_deref(),
            Some(OURS)
        );
        assert_eq!(vin_of(Some(blank), none), None);
    }

    #[test]
    fn module_vin_text_drops_only_its_padding() {
        let mut stored = OURS.as_bytes().to_vec();
        stored.extend([0, 0, 0, 0xFF, b' ']);
        assert_eq!(vin_text(&stored).as_deref(), Some(OURS));
        assert_eq!(vin_text(&[0x31, 0x01, 0x32]), None);
    }
}
