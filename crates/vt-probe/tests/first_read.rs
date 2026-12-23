//! The probe end to end against the hand-written replay, directly and through the fake relay,
//! and a recorded run replayed to the same snapshot. No vehicle, adapter or relay is reached.

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vt_diag::profile::Profile;
use vt_link::fake_relay::{FakeRelay, FakeRelayConfig, script_device};
use vt_link::relay::{RelayOptions, RelayTransport};
use vt_link::replay::{Recorder, ReplayScript, ReplayTransport};
use vt_link::{Link, Reset, Transport};
use vt_probe::{Options, RunInfo, Snapshot, run};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn script() -> ReplayScript {
    ReplayScript::from_text(&std::fs::read_to_string(fixture("first-read.replay.jsonl")).unwrap())
        .unwrap()
}

fn profile() -> Profile {
    Profile::load(fixture("fixture-profile.json").to_str().unwrap()).unwrap()
}

fn options() -> Options {
    Options {
        reset: Reset::Full,
        vehicle_timeout_ms: 300,
        listen: Duration::from_millis(20),
    }
}

fn info() -> RunInfo {
    RunInfo {
        taken_at: "2026-10-28T12:00:00Z".into(),
        tool: "vt-probe test".into(),
        recording: None,
    }
}

fn probe<T: Transport>(transport: T) -> (Snapshot, Link<T>) {
    let mut link = Link::new(transport);
    let snap = run(&mut link, &profile(), &options(), info());
    (snap, link)
}

fn module<'a>(s: &'a Snapshot, id: &str) -> &'a vt_probe::snapshot::ModuleRecord {
    s.modules.iter().find(|m| m.request_id == id).unwrap()
}

fn check(s: &Snapshot) {
    assert_eq!(s.aborted, None);
    assert_eq!(s.format, "vt-probe-snapshot");
    let a = s.adapter.as_ref().unwrap();
    assert_eq!(a.elm.as_deref(), Some("ELM327 v1.4b"));
    assert_eq!(a.firmware.as_deref(), Some("STN1151 v4.2.1"));
    assert_eq!(a.device.as_deref(), Some("OBDLink MX r2.1"));

    let vin = s.vin.as_ref().unwrap();
    assert_eq!(vin.value_text.as_deref(), Some("1FTEW1CP4GKF12345"));

    let pids = s.pcm_supported_pids.as_ref().unwrap();
    assert_eq!(pids.answer.outcome, "positive");
    assert_eq!(
        pids.pids.join(" "),
        "01 03 04 05 06 07 0C 0D 0E 0F 10 11 13 15 1C 1F 20 21 24 2C 2E 30 31 33 34 3C 3E"
    );

    assert_eq!(s.buses[0].baud, Some(500_000));
    assert_eq!(s.buses[0].chosen_by.as_deref(), Some("profile"));
    let ms = &s.buses[1];
    assert_eq!(ms.baud, Some(500_000));
    assert_eq!(ms.chosen_by.as_deref(), Some("listen"));
    assert_eq!(
        ms.listens
            .iter()
            .map(|l| (l.baud, l.frames, l.errors))
            .collect::<Vec<_>>(),
        [(125_000, 0, 0), (500_000, 2, 0)]
    );

    let fcim = module(s, "7A7");
    assert_eq!(fcim.tried_buses, ["hs"]);
    assert_eq!(fcim.found_on.as_deref(), Some("hs"));
    assert_eq!(
        fcim.identification[0].value_text.as_deref(),
        Some("FIXT-14G371-AB")
    );
    assert_eq!(fcim.identification[1].value_text.as_deref(), Some("AB12"));
    // DE00 came after a response-pending; its lines carry the factory file's checksums.
    assert_eq!(fcim.as_built.len(), 1);
    assert_eq!(
        fcim.as_built[0].data_hex,
        "00200100000000008000600058504600"
    );
    assert_eq!(
        fcim.as_built[0].lines,
        [
            "7A7-01-01 0020 0100 00D1",
            "7A7-01-02 0000 0080 0031",
            "7A7-01-03 6000 5850 4600",
            "7A7-01-04 00B3"
        ]
    );
    let end = fcim.as_built_end.as_ref().unwrap();
    assert_eq!(end.did.as_deref(), Some("DE01"));
    assert_eq!(end.answer.nrc_name.as_deref(), Some("requestOutOfRange"));
    let dtcs = fcim.dtcs.as_ref().unwrap();
    assert_eq!(dtcs.records.len(), 1);
    assert_eq!(
        (
            dtcs.records[0].code.as_str(),
            dtcs.records[0].status.as_str()
        ),
        ("U3000-49", "2F")
    );

    let acm = module(s, "727");
    assert_eq!(
        (acm.tried_buses.clone(), acm.found_on.as_deref()),
        (vec!["ms".to_string()], Some("ms"))
    );
    assert_eq!(acm.as_built[0].lines, ["727-01-01 1122 3344 552F"]);
    let codes: Vec<&str> = acm
        .dtcs
        .as_ref()
        .unwrap()
        .records
        .iter()
        .map(|r| r.code.as_str())
        .collect();
    assert_eq!(codes, ["B1A01-00", "U0155-13"]);

    let ddm = module(s, "740");
    assert_eq!(ddm.tried_buses, ["hs", "ms"]);
    assert_eq!(ddm.found_on, None);
    assert!(ddm.identification.is_empty());

    let pcm = module(s, "7E0");
    assert_eq!(
        pcm.identification[0].value_text.as_deref(),
        Some("FIXT-12A650-AA")
    );
    assert_eq!(pcm.identification[1].answer.outcome, "negative");
    assert!(pcm.as_built.is_empty());
    assert_eq!(
        pcm.as_built_end.as_ref().unwrap().did.as_deref(),
        Some("DE00")
    );
    assert_eq!(
        pcm.dtcs.as_ref().unwrap().availability_mask.as_deref(),
        Some("FF")
    );

    // The raw bytes of every request and response are in the snapshot.
    let pending = s
        .exchanges
        .iter()
        .find(|e| e.sent == "22DE00" && e.lines.first().map(String::as_str) == Some("7AF037F2278"))
        .expect("the DE00 exchange with its response-pending line");
    let rec = pending.request.as_ref().unwrap();
    assert_eq!(rec.request_id, "7A7");
    assert_eq!(rec.messages.len(), 2);
    assert_eq!(rec.messages[0].data_hex, "7F2278");
    let requests = s.exchanges.iter().filter(|e| e.request.is_some()).count();
    assert_eq!(requests, 19);
    assert!(s.exchanges.iter().all(|e| e.index < s.exchanges.len()));
}

#[test]
fn the_probe_reads_the_fixture_end_to_end() {
    let (snap, link) = probe(ReplayTransport::new(script(), "first-read"));
    check(&snap);
    assert!(
        link.transport().finished(),
        "the whole recording was played"
    );
    // The snapshot survives a JSON round trip unchanged.
    let json = serde_json::to_string_pretty(&snap).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), snap);
}

#[test]
fn the_probe_reads_the_fixture_through_the_relay() {
    let token = "7".repeat(64);
    let relay = FakeRelay::start(
        FakeRelayConfig {
            token: token.clone(),
            ..FakeRelayConfig::default()
        },
        script_device(script()),
    )
    .unwrap();
    let t = RelayTransport::connect(&relay.addr(), "pixel-obd", &token, RelayOptions::default())
        .unwrap();
    let (snap, _link) = probe(t);
    check(&snap);
    assert!(snap.transport.starts_with("relay:"));
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_recorded_run_replays_to_the_same_snapshot() {
    let sink = Shared::default();
    let recorder = Recorder::new(
        ReplayTransport::new(script(), "first-read"),
        Box::new(sink.clone()),
    );
    let (first, _) = probe(recorder);
    let recording = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    let (second, link) = probe(ReplayTransport::new(
        ReplayScript::from_text(&recording).unwrap(),
        "first-read",
    ));
    assert!(link.transport().finished());
    let strip = |mut s: Snapshot| {
        for e in &mut s.exchanges {
            e.at_ms = 0;
        }
        s
    };
    assert_eq!(strip(first), strip(second));
}

#[test]
fn a_dropped_link_stops_the_probe_with_a_partial_snapshot() {
    let text = std::fs::read_to_string(fixture("first-read.replay.jsonl")).unwrap();
    let cut = text.find("# FCIM 7A7").unwrap();
    let (snap, _) = probe(ReplayTransport::new(
        ReplayScript::from_text(&text[..cut]).unwrap(),
        "cut",
    ));
    let why = snap.aborted.as_deref().unwrap();
    assert!(why.contains("diverged"), "{why}");
    assert_eq!(
        snap.vin.as_ref().unwrap().value_text.as_deref(),
        Some("1FTEW1CP4GKF12345")
    );
    assert!(snap.modules.iter().all(|m| m.found_on.is_none()));
    assert!(!snap.exchanges.is_empty());
}

/// The fixture with the adapter going quiet on `line`, the first after `mark`, then `after`, then
/// the rest from `mark` on.
fn quiet_at(mark: &str, line: &str, after: &str) -> String {
    let text = std::fs::read_to_string(fixture("first-read.replay.jsonl")).unwrap();
    let at = text.find(mark).unwrap();
    let (head, rest) = text.split_at(at);
    format!("{head}{{\"tx\":\"{line}\\r\"}}\n{after}{rest}")
}

/// The lines of the fixture from one mark up to another.
fn part(from: &str, to: &str) -> String {
    let text = std::fs::read_to_string(fixture("first-read.replay.jsonl")).unwrap();
    let a = text.find(from).unwrap();
    text[a..a + text[a..].find(to).unwrap()].to_string()
}

fn impatient(text: &str) -> (Snapshot, Link<ReplayTransport>) {
    let mut link = Link::new(ReplayTransport::new(
        ReplayScript::from_text(text).unwrap(),
        "quiet",
    ));
    let short = Duration::from_millis(30);
    link.timeouts = vt_link::elm::Timeouts {
        command: short,
        reset: short,
        request: short,
        quiet: Duration::from_millis(5),
    };
    let snap = run(&mut link, &profile(), &options(), info());
    (snap, link)
}

#[test]
fn a_read_carries_on_when_the_adapter_goes_quiet_and_comes_back() {
    let reset = part("{\"tx\":\"ATZ", "#\n# HS-CAN");
    let ok = |c: &str| format!("{{\"tx\":\"{c}\\r\"}}\n{{\"rx\":\"OK\\r\\r>\"}}\n");
    let hs = ok("STP33") + &ok("STPBR500000") + &ok("STPTO300");
    let ms = ok("STP53") + &ok("STPBR500000") + &ok("STPTO300");
    let (whole, _) = probe(ReplayTransport::new(script(), "whole"));
    for (mark, line, bus) in [
        ("{\"tx\":\"ATSH7A7", "ATSH7A7", &hs),
        ("{\"tx\":\"ATSH727", "ATSH727", &ms),
    ] {
        // One reset goes unanswered first.
        let after = format!("{{\"tx\":\"ATZ\\r\"}}\n{reset}{bus}");
        let (snap, link) = impatient(&quiet_at(mark, line, &after));
        assert_eq!(snap.aborted, None, "{line}");
        assert!(link.transport().finished(), "{line}");
        assert_eq!(snap.modules, whole.modules, "{line}");
        assert_eq!(snap.buses, whole.buses, "{line}");
    }
}

#[test]
fn a_module_cut_off_midway_is_read_again_from_its_start() {
    let reset = part("{\"tx\":\"ATZ", "#\n# HS-CAN");
    let ok = |c: &str| format!("{{\"tx\":\"{c}\\r\"}}\n{{\"rx\":\"OK\\r\\r>\"}}\n");
    let again = reset
        + &ok("STP33")
        + &ok("STPBR500000")
        + &ok("STPTO300")
        + &part("{\"tx\":\"ATSH7A7", "{\"tx\":\"22F113");
    let (snap, link) = impatient(&quiet_at("{\"tx\":\"22F113", "22F113", &again));
    assert_eq!(snap.aborted, None);
    assert!(link.transport().finished());
    let (whole, _) = probe(ReplayTransport::new(script(), "whole"));
    assert_eq!(snap.modules, whole.modules);
}

#[test]
fn an_adapter_that_stays_quiet_ends_the_read() {
    let resets = "{\"tx\":\"ATZ\\r\"}\n".repeat(3);
    let (snap, link) = impatient(&quiet_at("{\"tx\":\"ATSH7A7", "ATSH7A7", &resets));
    let why = snap.aborted.as_deref().unwrap();
    assert!(why.contains("no prompt after \"ATSH7A7\""), "{why}");
    assert!(!link.transport().finished(), "nothing more was sent");
    assert!(snap.vin.is_some());
}

/// Runs the vt-probe binary over the fixture with the fixture profile naming `vin`; returns
/// the exit code and what it printed.
fn probe_tool(vin: &str, case: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("vt-probe-vin-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut p: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture("fixture-profile.json")).unwrap())
            .unwrap();
    p["vin"] = vin.into();
    let profile = dir.join("profile.json");
    std::fs::write(&profile, p.to_string()).unwrap();
    let replay = format!("replay:{}", fixture("first-read.replay.jsonl").display());
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vt-probe"))
        .arg(&profile)
        .arg(replay)
        .args(["--no-record", "--listen-ms", "20", "--out"])
        .arg(dir.join("snapshot.json"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code(), text)
}

#[test]
fn a_vehicle_that_is_not_the_profiles_is_named_and_the_probe_exits_1() {
    let (code, text) = probe_tool("1FTEW1CP4GKF12345", "same");
    assert_eq!(code, Some(0), "{text}");
    let (code, text) = probe_tool("2C4RDJAG2GR000000", "other");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("2C4RDJAG2GR000000"), "{text}");
}

#[test]
fn the_relay_token_reaches_no_file_or_output_of_a_run_or_a_refused_one() {
    let token = "c3".repeat(32);
    let relay = FakeRelay::start(
        FakeRelayConfig {
            token: token.clone(),
            ..FakeRelayConfig::default()
        },
        script_device(script()),
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("vt-probe-token-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |token: &str, case: &str| {
        let token_file = dir.join(format!("{case}-token"));
        std::fs::write(&token_file, format!("{token}\n")).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_vt-probe"))
            .arg(fixture("fixture-profile.json"))
            .arg(format!("relay:{}/pixel-obd", relay.addr()))
            .args(["--listen-ms", "20", "--token-file"])
            .arg(&token_file)
            .arg("--out")
            .arg(dir.join(format!("{case}.json")))
            .output()
            .unwrap();
        std::fs::remove_file(&token_file).unwrap();
        out
    };
    let good = run(&token, "good");
    assert_eq!(good.status.code(), Some(0));
    // A token one digit off is refused; the refusal must not echo either token.
    let bad = run(&format!("{}d", &token[..63]), "bad");
    assert_eq!(bad.status.code(), Some(2));
    let mut texts = vec![
        String::from_utf8_lossy(&good.stdout).into_owned(),
        String::from_utf8_lossy(&good.stderr).into_owned(),
        String::from_utf8_lossy(&bad.stdout).into_owned(),
        String::from_utf8_lossy(&bad.stderr).into_owned(),
    ];
    let mut files = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        texts.push(std::fs::read_to_string(e.unwrap().path()).unwrap());
        files += 1;
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(files >= 2, "the snapshot and its recording were written");
    for t in &texts {
        assert!(!t.contains(&token[..63]), "a token reached the output");
    }
}
