//! Whatever happens to the adapter's printed frames on the way (a hex digit or a carriage return
//! lost or doubled, a frame lost, doubled or moved, two frames' sequence numbers swapped, a digit
//! of a frame's ID printed as another), a read
//! returns the answer that was sent or an error, never other data.
//!
//! The property holds for a read, the link and the response layer together, which is the only
//! way any tool reaches the vehicle. The link alone cannot hold it: a single frame that loses the
//! byte across its PCI digit can print as a shorter single frame of its own stated length
//! (`72E025100` less `25` is `72E0100`), and only the answer's echo of the request tells it apart.
//!
//! One corruption per case. Two in one line that cancel out (a digit lost and another doubled)
//! keep its length and are not caught at this layer; as-built lines carry their own checksum.

use proptest::prelude::*;
use vt_diag::response::{DiagError, Read, read_with, request as diag_request};
use vt_link::replay::{ReplayScript, ReplayTransport};
use vt_link::{Link, Reply, Reset, Target};

/// The request every case reads: as-built block DE00.
const REQUEST: [u8; 3] = [0x22, 0xDE, 0x00];

const RESPONSE: u32 = 0x72E;

fn exchange(tx: &str, rx: &str) -> String {
    format!(
        "{}\n{}\n",
        serde_json::json!({ "tx": format!("{tx}\r") }),
        serde_json::json!({ "rx": rx })
    )
}

/// A link set up as the probe sets one up, whose request for DE00 is answered with `answer`.
fn link(answer: &str) -> Link<ReplayTransport> {
    let mut s = exchange("ATZ", "ELM327 v1.4b\r\r>");
    for c in ["ATE0", "ATL0", "ATS0", "ATH1", "ATCAF1", "ATCFC1"] {
        s += &exchange(c, "OK\r\r>");
    }
    for c in ["ATI", "STI", "STDI", "STVR"] {
        s += &exchange(c, "?\r\r>");
    }
    for c in ["ATSH726", "ATCRA72E", "STCFCPC", "STCFCPA726,72E"] {
        s += &exchange(c, "OK\r\r>");
    }
    s += &exchange("22DE00", &format!("{answer}\r\r>"));
    let mut link = Link::new(ReplayTransport::new(
        ReplayScript::from_text(&s).unwrap(),
        "property",
    ));
    link.init(Reset::Full).unwrap();
    link.set_target(Target {
        request: 0x726,
        response: RESPONSE as u16,
    })
    .unwrap();
    link
}

/// A read of DE00 answered with `answer`: the data after the echo.
fn read(answer: &str) -> Result<Read<Vec<u8>>, DiagError> {
    let mut link = link(answer);
    let outcome = diag_request(&mut link, &REQUEST)?;
    read_with(&REQUEST, outcome, REQUEST.len(), |rest| Ok(rest.to_vec()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

/// The frames an ECU sends for `data`, as the adapter prints them with headers on: a single
/// frame of its own length, or a first frame and consecutive frames of 8 bytes, the last padded
/// with 00 as every F-150 module pads it.
fn frames(data: &[u8]) -> Vec<String> {
    let id = format!("{RESPONSE:03X}");
    if data.len() <= 7 {
        return vec![format!("{id}{:02X}{}", data.len(), hex(data))];
    }
    let mut out = vec![format!("{id}1{:03X}{}", data.len(), hex(&data[..6]))];
    for (i, chunk) in data[6..].chunks(7).enumerate() {
        let mut bytes = chunk.to_vec();
        bytes.resize(7, 0);
        out.push(format!("{id}2{:X}{}", (i + 1) % 16, hex(&bytes)));
    }
    out
}

#[derive(Debug, Clone)]
enum Corruption {
    /// One or two adjacent hex digits lost.
    DropDigits {
        at: usize,
        n: usize,
    },
    /// One or two adjacent hex digits printed twice.
    DoubleDigits {
        at: usize,
        n: usize,
    },
    /// The carriage return after a frame lost, gluing it to the next.
    DropReturn {
        at: usize,
    },
    DoubleReturn {
        at: usize,
    },
    DropFrame {
        at: usize,
    },
    DoubleFrame {
        at: usize,
    },
    /// A frame moved to another place.
    MoveFrame {
        from: usize,
        to: usize,
    },
    /// Two consecutive frames' sequence digits exchanged.
    SwapSequence {
        a: usize,
        b: usize,
    },
    /// One digit of a frame's CAN ID printed as another.
    SubstituteIdDigit {
        line: usize,
        digit: usize,
        by: u8,
    },
}

fn corruption() -> impl Strategy<Value = Corruption> {
    let at = any::<prop::sample::Index>();
    prop_oneof![
        (any::<usize>(), 1..=2usize).prop_map(|(at, n)| Corruption::DropDigits { at, n }),
        (any::<usize>(), 1..=2usize).prop_map(|(at, n)| Corruption::DoubleDigits { at, n }),
        any::<usize>().prop_map(|at| Corruption::DropReturn { at }),
        any::<usize>().prop_map(|at| Corruption::DoubleReturn { at }),
        any::<usize>().prop_map(|at| Corruption::DropFrame { at }),
        any::<usize>().prop_map(|at| Corruption::DoubleFrame { at }),
        (any::<usize>(), any::<usize>()).prop_map(|(from, to)| Corruption::MoveFrame { from, to }),
        (any::<usize>(), 0..3usize, 1..16u8)
            .prop_map(|(line, digit, by)| { Corruption::SubstituteIdDigit { line, digit, by } }),
        (at.clone(), at).prop_map(|(a, b)| Corruption::SwapSequence {
            a: a.index(usize::MAX),
            b: b.index(usize::MAX)
        }),
    ]
}

/// The printed answer after one corruption.
fn corrupt(mut lines: Vec<String>, c: &Corruption) -> String {
    let n = lines.len();
    match *c {
        Corruption::DropDigits { at, n: k } | Corruption::DoubleDigits { at, n: k } => {
            let mut text = lines.join("\r");
            let digits: Vec<usize> = text
                .char_indices()
                .filter(|(_, ch)| ch.is_ascii_hexdigit())
                .map(|(i, _)| i)
                .collect();
            let start = at % (digits.len() - 1);
            // Two adjacent digits must be in one line.
            let k = if k == 2 && digits[start + 1] == digits[start] + 1 {
                2
            } else {
                1
            };
            let range = digits[start]..digits[start] + k;
            if matches!(c, Corruption::DropDigits { .. }) {
                text.replace_range(range, "");
            } else {
                let piece = text[range.clone()].to_string();
                text.insert_str(range.start, &piece);
            }
            return text;
        }
        Corruption::DropReturn { at } | Corruption::DoubleReturn { at } => {
            if n > 1 {
                let i = at % (n - 1);
                let glue = if matches!(c, Corruption::DropReturn { .. }) {
                    ""
                } else {
                    "\r\r"
                };
                let next = lines.remove(i + 1);
                lines[i] = format!("{}{glue}{next}", lines[i]);
            }
        }
        Corruption::DropFrame { at } => {
            lines.remove(at % n);
        }
        Corruption::DoubleFrame { at } => {
            let f = lines[at % n].clone();
            lines.insert(at % n, f);
        }
        Corruption::MoveFrame { from, to } => {
            let f = lines.remove(from % n);
            lines.insert(to % n, f);
        }
        Corruption::SubstituteIdDigit { line, digit, by } => {
            let l = &mut lines[line % n];
            let old = u8::from_str_radix(&l[digit..=digit], 16).unwrap();
            l.replace_range(digit..=digit, &format!("{:X}", (old + by) % 16));
        }
        Corruption::SwapSequence { a, b } => {
            if n > 2 {
                // Consecutive frames only: the first frame has no sequence digit.
                let (i, j) = (1 + a % (n - 1), 1 + b % (n - 1));
                let (si, sj) = (lines[i][4..5].to_string(), lines[j][4..5].to_string());
                lines[i].replace_range(4..5, &sj);
                lines[j].replace_range(4..5, &si);
            }
        }
    }
    lines.join("\r")
}

fn config() -> ProptestConfig {
    ProptestConfig {
        cases: 4096,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

proptest! {
    #![proptest_config(config())]

    /// Up to 300 bytes reaches more than 16 consecutive frames, so the sequence digit wraps, and
    /// every pad count from 0 to 6 in the final frame.
    #[test]
    fn a_read_returns_the_answer_sent_or_an_error(
        rest in prop::collection::vec(any::<u8>(), 0..=297),
        c in corruption(),
    ) {
        let data = [[0x62, 0xDE, 0x00].as_slice(), &rest].concat();
        let sent = frames(&data);
        prop_assert_eq!(read(&sent.join("\r")).ok(), Some(Read::Value(rest.clone())));
        let printed = corrupt(sent, &c);
        if let Ok(Read::Value(got)) = read(&printed) {
            prop_assert_eq!(got, rest, "printed {:?} after {:?}", printed, c);
        }
        // The response layer skips another ID's message; the link itself must not hand one up.
        if let Ok(Reply::Messages(m)) = link(&printed).request(&REQUEST) {
            prop_assert!(
                m.iter().all(|m| m.id == RESPONSE),
                "printed {:?} after {:?}: {:?}", printed, c, m
            );
        }
    }
}
