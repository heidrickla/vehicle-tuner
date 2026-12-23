//! One request and its outcome. NRC 0x78 (response pending) is not an answer: the layer keeps
//! the messages that follow it in the same exchange and never resends.

use std::fmt;
use vt_link::isotp::Message;
use vt_link::replay::to_hex;
use vt_link::{Link, LinkError, Reply, Transport};

pub const NEGATIVE: u8 = 0x7F;
pub const RESPONSE_PENDING: u8 = 0x78;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The whole positive message, its SID byte (request SID plus 0x40) included.
    Positive(Vec<u8>),
    /// A negative response's NRC.
    Negative(u8),
    /// The target did not answer.
    NoData,
    /// Only 0x78 came back before the adapter gave up. Whether the STN11xx extends its own
    /// timeout on 0x78, as ELM327 v2.1 does, is not documented; the request is not resent.
    PendingUnresolved,
}

/// A parsed read: the value, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read<T> {
    Value(T),
    Negative(u8),
    NoData,
    PendingUnresolved,
}

impl<T> Read<T> {
    pub fn value(&self) -> Option<&T> {
        match self {
            Read::Value(v) => Some(v),
            _ => None,
        }
    }

    /// Whether the target answered at all (positively or not).
    pub fn answered(&self) -> bool {
        matches!(
            self,
            Read::Value(_) | Read::Negative(_) | Read::PendingUnresolved
        )
    }
}

#[derive(Debug)]
pub enum DiagError {
    Link(LinkError),
    /// A message that is neither this service's positive nor its negative response.
    Unexpected {
        request: String,
        message: String,
    },
    /// A positive response whose content does not fit the service.
    Malformed {
        request: String,
        message: String,
        why: &'static str,
    },
}

impl fmt::Display for DiagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiagError::Link(e) => write!(f, "{e}"),
            DiagError::Unexpected { request, message } => {
                write!(f, "{request}: unexpected response {message}")
            }
            DiagError::Malformed {
                request,
                message,
                why,
            } => write!(f, "{request}: {why} in {message}"),
        }
    }
}

impl std::error::Error for DiagError {}

impl From<LinkError> for DiagError {
    fn from(e: LinkError) -> Self {
        DiagError::Link(e)
    }
}

/// Sends a request to the link's current target and judges what came back from it.
pub fn request<T: Transport>(link: &mut Link<T>, payload: &[u8]) -> Result<Outcome, DiagError> {
    let target = link.target().ok_or(LinkError::NoTarget)?;
    match link.request(payload)? {
        Reply::NoData => Ok(Outcome::NoData),
        Reply::Messages(m) => interpret(payload, u32::from(target.response), &m),
    }
}

/// Sends an as-built write to the link's current target, as `request` sends a read. The guard
/// refuses it unless it is proven or the vehicle is simulated.
pub fn request_write<T: Transport>(
    link: &mut Link<T>,
    payload: &[u8],
) -> Result<Outcome, DiagError> {
    let target = link.target().ok_or(LinkError::NoTarget)?;
    match link.request_write(payload)? {
        Reply::NoData => Ok(Outcome::NoData),
        Reply::Messages(m) => interpret(payload, u32::from(target.response), &m),
    }
}

/// The outcome of one request from the messages a target sent. Messages from other IDs are
/// not the target's answer and are skipped.
pub fn interpret(payload: &[u8], from: u32, messages: &[Message]) -> Result<Outcome, DiagError> {
    let sid = payload.first().copied().unwrap_or(0);
    let mut pending = false;
    for m in messages.iter().filter(|m| m.id == from) {
        let unexpected = || DiagError::Unexpected {
            request: to_hex(payload),
            message: to_hex(&m.data),
        };
        match m.data.as_slice() {
            [NEGATIVE, s, RESPONSE_PENDING] if *s == sid => pending = true,
            [NEGATIVE, s, nrc] if *s == sid => return Ok(Outcome::Negative(*nrc)),
            [first, ..] if *first == sid.wrapping_add(0x40) => {
                return Ok(Outcome::Positive(m.data.clone()));
            }
            _ => return Err(unexpected()),
        }
    }
    Ok(if pending {
        Outcome::PendingUnresolved
    } else {
        Outcome::NoData
    })
}

/// Checks a positive response's echo bytes and hands the rest to `parse`.
pub fn read_with<T>(
    payload: &[u8],
    outcome: Outcome,
    echo: usize,
    parse: impl FnOnce(&[u8]) -> Result<T, &'static str>,
) -> Result<Read<T>, DiagError> {
    Ok(match outcome {
        Outcome::Positive(data) => {
            let fits = data.len() >= echo && data[1..echo] == payload[1..echo];
            if !fits {
                return Err(DiagError::Malformed {
                    request: to_hex(payload),
                    message: to_hex(&data),
                    why: "the response does not echo the request",
                });
            }
            match parse(&data[echo..]) {
                Ok(v) => Read::Value(v),
                Err(why) => {
                    return Err(DiagError::Malformed {
                        request: to_hex(payload),
                        message: to_hex(&data),
                        why,
                    });
                }
            }
        }
        Outcome::Negative(n) => Read::Negative(n),
        Outcome::NoData => Read::NoData,
        Outcome::PendingUnresolved => Read::PendingUnresolved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: u32, data: &[u8]) -> Message {
        Message {
            id,
            data: data.to_vec(),
        }
    }

    const REQ: &[u8] = &[0x22, 0xF1, 0x88];

    #[test]
    fn positive_and_negative_responses() {
        assert_eq!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x62, 0xF1, 0x88, 0x41])]).unwrap(),
            Outcome::Positive(vec![0x62, 0xF1, 0x88, 0x41])
        );
        assert_eq!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x7F, 0x22, 0x31])]).unwrap(),
            Outcome::Negative(0x31)
        );
    }

    #[test]
    fn response_pending_is_skipped_for_the_answer_that_follows() {
        let msgs = [
            m(0x72E, &[0x7F, 0x22, 0x78]),
            m(0x72E, &[0x7F, 0x22, 0x78]),
            m(0x72E, &[0x62, 0xF1, 0x88, 0x41]),
        ];
        assert_eq!(
            interpret(REQ, 0x72E, &msgs).unwrap(),
            Outcome::Positive(vec![0x62, 0xF1, 0x88, 0x41])
        );
        let msgs = [m(0x72E, &[0x7F, 0x22, 0x78]), m(0x72E, &[0x7F, 0x22, 0x22])];
        assert_eq!(
            interpret(REQ, 0x72E, &msgs).unwrap(),
            Outcome::Negative(0x22)
        );
    }

    #[test]
    fn pending_alone_is_unresolved() {
        assert_eq!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x7F, 0x22, 0x78])]).unwrap(),
            Outcome::PendingUnresolved
        );
    }

    #[test]
    fn other_ids_are_not_the_answer() {
        assert_eq!(
            interpret(REQ, 0x72E, &[m(0x7E8, &[0x62, 0xF1, 0x88])]).unwrap(),
            Outcome::NoData
        );
    }

    #[test]
    fn other_services_answers_are_unexpected() {
        assert!(matches!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x59, 0x02, 0xFF])]),
            Err(DiagError::Unexpected { .. })
        ));
        assert!(matches!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x7F, 0x19, 0x31])]),
            Err(DiagError::Unexpected { .. })
        ));
        assert!(matches!(
            interpret(REQ, 0x72E, &[m(0x72E, &[0x7F, 0x22])]),
            Err(DiagError::Unexpected { .. })
        ));
    }

    #[test]
    fn read_with_checks_the_echo() {
        let ok = read_with(REQ, Outcome::Positive(vec![0x62, 0xF1, 0x88, 1]), 3, |v| {
            Ok(v.to_vec())
        })
        .unwrap();
        assert_eq!(ok, Read::Value(vec![1]));
        let wrong = read_with(REQ, Outcome::Positive(vec![0x62, 0xF1, 0x90, 1]), 3, |v| {
            Ok(v.to_vec())
        });
        assert!(matches!(wrong, Err(DiagError::Malformed { .. })));
        let short = read_with(REQ, Outcome::Positive(vec![0x62]), 3, |v| Ok(v.to_vec()));
        assert!(matches!(short, Err(DiagError::Malformed { .. })));
        let n: Read<Vec<u8>> =
            read_with(REQ, Outcome::Negative(0x31), 3, |v| Ok(v.to_vec())).unwrap();
        assert_eq!(n, Read::Negative(0x31));
        assert!(n.answered());
        assert!(!Read::<()>::NoData.answered());
    }
}
