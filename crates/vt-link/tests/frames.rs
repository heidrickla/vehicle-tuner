//! What the adapter prints is taken as frames only when each line is one CAN frame. A carriage
//! return lost on the way (the adapter's UART, the phone, the relay) glues lines together; three
//! glued frames have an odd digit count like one frame, and must not be read as one.

use vt_link::replay::{ReplayScript, ReplayTransport};
use vt_link::{Link, Reply, Reset, Target};

fn ok(cmd: &str) -> String {
    format!("{{\"tx\":\"{cmd}\\r\"}}\n{{\"rx\":\"OK\\r\\r>\"}}\n")
}

fn link(answer: &str) -> Link<ReplayTransport> {
    let mut s = String::from("{\"tx\":\"ATZ\\r\"}\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n");
    for c in ["ATE0", "ATL0", "ATS0", "ATH1", "ATCAF1", "ATCFC1"] {
        s += &ok(c);
    }
    for c in ["ATI", "STI", "STDI", "STVR"] {
        s += &format!("{{\"tx\":\"{c}\\r\"}}\n{{\"rx\":\"?\\r\\r>\"}}\n");
    }
    for c in ["ATSH726", "ATCRA72E", "STCFCPC", "STCFCPA726,72E"] {
        s += &ok(c);
    }
    s += &format!("{{\"tx\":\"22DE00\\r\"}}\n{{\"rx\":\"{answer}\\r\\r>\"}}\n");
    let mut l = Link::new(ReplayTransport::new(
        ReplayScript::from_text(&s).unwrap(),
        "frames",
    ));
    l.init(Reset::Full).unwrap();
    l.set_target(Target {
        request: 0x726,
        response: 0x72E,
    })
    .unwrap();
    l
}

// A 27-byte answer: 62 DE 00 and the bytes 01 to 18, in a first frame and three consecutive.
const FIRST: &str = "72E101B62DE00010203";
const CF: [&str; 3] = [
    "72E210405060708090A",
    "72E220B0C0D0E0F1011",
    "72E2312131415161718",
];

#[test]
fn whole_frames_reassemble_into_the_answer() {
    let answer = format!("{FIRST}\\r{}\\r{}\\r{}", CF[0], CF[1], CF[2]);
    let reply = link(&answer).request(&[0x22, 0xDE, 0x00]).unwrap();
    let mut want = vec![0x62, 0xDE, 0x00];
    want.extend(1..=0x18u8);
    match reply {
        Reply::Messages(m) => assert_eq!(m[0].data, want),
        other => panic!("{other:?}"),
    }
}

#[test]
fn three_frames_glued_into_one_line_are_not_read_as_one_frame() {
    let answer = format!("{FIRST}\\r{}{}{}", CF[0], CF[1], CF[2]);
    let got = link(&answer).request(&[0x22, 0xDE, 0x00]);
    // Refused as a line that is no frame, before reassembly could judge it.
    assert!(
        matches!(got, Err(vt_link::LinkError::Adapter { .. })),
        "a glued line was read as a frame: {got:?}"
    );
}

// A 26-byte answer as the F-150's modules send one: 62 DE 00 and the bytes 01 to 17, the final
// consecutive frame padded to 8 bytes with one 00.
const FIRST_26: &str = "72E101A62DE00010203";
const CF_26: [&str; 3] = [
    "72E210405060708090A",
    "72E220B0C0D0E0F1011",
    "72E2312131415161700",
];

fn answer_26(frames: [&str; 4]) -> Result<Reply, vt_link::LinkError> {
    let answer = frames.join("\\r");
    link(&answer).request(&[0x22, 0xDE, 0x00])
}

#[test]
fn whole_padded_frames_reassemble_into_the_answer() {
    let mut want = vec![0x62, 0xDE, 0x00];
    want.extend(1..=0x17u8);
    match answer_26([FIRST_26, CF_26[0], CF_26[1], CF_26[2]]).unwrap() {
        Reply::Messages(m) => assert_eq!(m[0].data, want),
        other => panic!("{other:?}"),
    }
}

/// A byte lost on the way (two hex digits) leaves a line of whole bytes that is one byte short;
/// the pad byte must not stand in for it.
#[test]
fn a_frame_one_byte_short_is_an_error_not_shifted_data() {
    let cases = [
        (
            "first",
            [
                FIRST_26.replace("03", "").leak() as &str,
                CF_26[0],
                CF_26[1],
                CF_26[2],
            ],
        ),
        (
            "middle",
            [
                FIRST_26,
                CF_26[0].replacen("0A", "", 1).leak(),
                CF_26[1],
                CF_26[2],
            ],
        ),
        (
            "final",
            [
                FIRST_26,
                CF_26[0],
                CF_26[1],
                CF_26[2].replacen("14", "", 1).leak(),
            ],
        ),
    ];
    let read: Vec<String> = cases
        .into_iter()
        .filter_map(|(which, frames)| answer_26(frames).ok().map(|r| format!("{which}: {r:?}")))
        .collect();
    assert!(
        read.is_empty(),
        "frames one byte short were read: {read:#?}"
    );
}

#[test]
fn a_single_frame_with_a_byte_doubled_is_an_error_not_shifted_data() {
    let answer = "72E0662DE0000AABBCC"; // 62 DE 00 AA BB CC with 00 doubled
    let got = link(answer).request(&[0x22, 0xDE, 0x00]);
    assert!(got.is_err(), "{got:?}");
    let whole = link("72E0662DE00AABBCC")
        .request(&[0x22, 0xDE, 0x00])
        .unwrap();
    assert_eq!(
        whole,
        Reply::Messages(vec![vt_link::isotp::Message {
            id: 0x72E,
            data: vec![0x62, 0xDE, 0x00, 0xAA, 0xBB, 0xCC]
        }])
    );
}

#[test]
fn a_frame_from_another_id_is_an_error_not_the_answer() {
    // The adapter passes only 72E; 72F is a corrupted ID digit.
    for answer in ["72F0662DE00AABBCC", "72E0662DE00AABBCC\\r72F0662DE00AABBCC"] {
        let got = link(answer).request(&[0x22, 0xDE, 0x00]);
        assert!(
            matches!(
                &got,
                Err(vt_link::LinkError::Frame {
                    error: vt_link::isotp::FrameError::Foreign {
                        id: 0x72F,
                        want: 0x72E
                    },
                    ..
                })
            ),
            "{answer}: {got:?}"
        );
    }
}
