//! The logging run end to end: the vehicle over a replayed adapter (directly and through the
//! fake relay) and the phone stream in process and through the fake relay's read-only session.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;
use vt_diag::profile::Profile;
use vt_link::fake_relay::{FakeRelay, FakeRelayConfig, Seen, script_device};
use vt_link::queue::Dropped;
use vt_link::relay::{RelayListener, RelayOptions, RelayTransport};
use vt_link::replay::{ReplayScript, ReplayTransport};
use vt_link::{Link, Transport};
use vt_log::entry::{Body, Entry, parse_log};
use vt_log::record::{Connect, Info, Options, Stream, Totals, run};

const TOKEN: &str = "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a";

fn ok(tx: &str) -> String {
    format!("{{\"tx\":\"{tx}\\r\"}}\n{{\"rx\":\"OK\\r\\r>\"}}\n")
}

/// The PCM's three frames answering 09 02 with `vin`, as the adapter prints them.
fn vin_reply(vin: &str) -> String {
    let hex: String = vin.bytes().map(|b| format!("{b:02X}")).collect();
    format!(
        "{{\"tx\":\"0902\\r\"}}\n{{\"rx\":\"7E81014490201{}\\r7E821{}\\r7E822{}\\r\\r>\"}}\n",
        &hex[..6],
        &hex[6..20],
        &hex[20..34]
    )
}

/// Init, the HS bus, the PCM as target, its VIN, then `rounds` reads of 0D and 0C.
fn script(rounds: usize) -> String {
    script_for("1FTEW1CP4GKF12345", rounds)
}

fn script_for(vin: &str, rounds: usize) -> String {
    script_with(&vin_reply(vin), rounds)
}

/// The adapter's printed frames for one answer from `id`: a single frame, or a first frame and
/// consecutive frames of 8 bytes, the last padded with 00.
fn printed(id: &str, data: &[u8]) -> String {
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02X}")).collect::<String>();
    if data.len() <= 7 {
        return format!("{id}{:02X}{}", data.len(), hex(data));
    }
    let mut out = vec![format!("{id}1{:03X}{}", data.len(), hex(&data[..6]))];
    for (i, c) in data[6..].chunks(7).enumerate() {
        let mut b = c.to_vec();
        b.resize(7, 0);
        out.push(format!("{id}2{:X}{}", (i + 1) % 16, hex(&b)));
    }
    out.join("\\r")
}

fn exchange(tx: &str, rx: &str) -> String {
    format!("{{\"tx\":\"{tx}\\r\"}}\n{{\"rx\":\"{rx}\\r\\r>\"}}\n")
}

fn target(request: &str, response: &str) -> String {
    [
        format!("ATSH{request}"),
        format!("ATCRA{response}"),
        "STCFCPC".into(),
        format!("STCFCPA{request},{response}"),
    ]
    .iter()
    .map(|c| ok(c))
    .collect()
}

/// A module's F190 as the F-150's modules store it: the VIN and seven NULs.
fn f190_reply(id: &str, vin: &str) -> String {
    let mut data = vec![0x62, 0xF1, 0x90];
    data.extend(vin.bytes());
    data.extend([0; 7]);
    exchange("22F190", &printed(id, &data))
}

fn script_with(vehicle: &str, rounds: usize) -> String {
    let mut s = String::from("{\"tx\":\"ATZ\\r\"}\n{\"rx\":\"ATZ\\r\\r\\rELM327 v1.4b\\r\\r>\"}\n");
    for c in ["ATE0", "ATL0", "ATS0", "ATH1", "ATCAF1", "ATCFC1"] {
        s += &ok(c);
    }
    for (c, r) in [
        ("ATI", "ELM327 v1.4b"),
        ("STI", "STN1151 v4.2.1"),
        ("STDI", "OBDLink MX r2.1"),
        ("STVR", "12.48"),
    ] {
        s += &format!("{{\"tx\":\"{c}\\r\"}}\n{{\"rx\":\"{r}\\r\\r>\"}}\n");
    }
    for c in [
        "STP33",
        "STPBR500000",
        "STPTO300",
        "ATSH7E0",
        "ATCRA7E8",
        "STCFCPC",
        "STCFCPA7E0,7E8",
    ] {
        s += &ok(c);
    }
    s += vehicle;
    for i in 0..rounds {
        // 102 or 103 km/h, 1726 rpm, in the order the PCM chose.
        let kmh = 0x66 + (i % 2);
        s += &format!("{{\"tx\":\"010D0C\\r\"}}\n{{\"rx\":\"7E806410D{kmh:02X}0C1AF8\\r\\r>\"}}\n");
    }
    s
}

fn replay(rounds: usize) -> ReplayTransport {
    ReplayTransport::new(ReplayScript::from_text(&script(rounds)).unwrap(), "fixture")
}

fn options() -> Options {
    Options {
        interval: Duration::from_millis(20),
        phone_retry: Duration::from_millis(50),
        ..Options::default()
    }
}

fn info() -> Info {
    Info {
        tool: "test".into(),
        phone: Some("fake".into()),
        replay: None,
    }
}

/// A phone stream that hands out its chunks, then ends with `end`, or stays quiet if none.
struct Scripted {
    chunks: Vec<Vec<u8>>,
    end: Option<String>,
}

impl Stream for Scripted {
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        if self.chunks.is_empty() {
            if let Some(e) = self.end.take() {
                return Err(io::Error::new(io::ErrorKind::ConnectionAborted, e));
            }
            thread::sleep(timeout);
            return Ok(0);
        }
        let c = self.chunks.remove(0);
        buf[..c.len()].copy_from_slice(&c);
        Ok(c.len())
    }

    fn describe(&self) -> String {
        "scripted".into()
    }
}

fn streams(mut list: Vec<Scripted>) -> Connect {
    Box::new(move || {
        if list.is_empty() {
            Err(io::Error::new(io::ErrorKind::NotFound, "no session"))
        } else {
            Ok(Box::new(list.remove(0)) as Box<dyn Stream>)
        }
    })
}

fn record<T: Transport>(
    transport: T,
    phone: Option<Connect>,
    stop_after: Option<Duration>,
) -> (Totals, Vec<Entry>) {
    let mut out = Vec::new();
    let totals = record_to(transport, phone, stop_after, options(), &mut out);
    let entries = parse_log(&String::from_utf8(out).unwrap()).unwrap();
    (totals, entries)
}

fn record_to<T: Transport>(
    transport: T,
    phone: Option<Connect>,
    stop_after: Option<Duration>,
    options: Options,
    out: &mut dyn Write,
) -> Totals {
    let profile = Profile::load("ford-f150-2016").unwrap();
    let mut link = Link::new(transport);
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(d) = stop_after {
        let s = stop.clone();
        thread::spawn(move || {
            thread::sleep(d);
            s.store(true, Ordering::SeqCst);
        });
    }
    run(&mut link, &profile, phone, &options, info(), out, stop).unwrap()
}

fn kinds(entries: &[Entry]) -> Vec<&'static str> {
    entries
        .iter()
        .map(|e| match e.body {
            Body::Start { .. } => "start",
            Body::Vehicle { .. } => "vehicle",
            Body::Pid { .. } => "pid",
            Body::Phone { .. } => "phone",
            Body::PhoneBad { .. } => "phone-bad",
            Body::Note { .. } => "note",
            Body::Dropped { .. } => "dropped",
            Body::End { .. } => "end",
        })
        .collect()
}

#[test]
fn a_stopped_run_holds_pids_and_phone_lines_between_its_start_and_end() {
    let phone = streams(vec![Scripted {
        chunks: vec![
            b"{\"type\":\"fix\",\"mono_ns\":1,\"utc_ms\":2,\"lat\":38.9,\"lon\":-94.6,\"speed_mps\":28.4}\n{\"type\":\"gn".to_vec(),
            b"ss\",\"mono_ns\":3,\"utc_ms\":4,\"in_view\":30,\"used\":21}\nnot json\n".to_vec(),
        ],
        end: None,
    }]);
    let (totals, entries) = record(replay(500), Some(phone), Some(Duration::from_millis(600)));
    assert_eq!(totals.aborted, None);
    let k = kinds(&entries);
    assert_eq!(k.first(), Some(&"start"));
    assert_eq!(k.last(), Some(&"end"));
    assert!(k.iter().filter(|k| **k == "pid").count() >= 3, "{k:?}");
    assert_eq!(totals.phone_lines, 2);
    assert_eq!(totals.phone_bad, 1);
    let pid = entries.iter().find_map(|e| match &e.body {
        Body::Pid {
            request, values, ..
        } => Some((request.clone(), values.clone())),
        _ => None,
    });
    let (request, values) = pid.unwrap();
    assert_eq!(request, "010D0C");
    assert_eq!(
        (
            values[0].pid.as_str(),
            values[0].value,
            values[0].unit.as_str()
        ),
        ("0D", 102.0, "km/h")
    );
    assert_eq!((values[1].pid.as_str(), values[1].value), ("0C", 1726.0));
    // One clock: every entry is stamped in order of the desktop's time, start first.
    let start = entries[0].utc_ms;
    assert!(
        entries
            .iter()
            .all(|e| e.utc_ms >= start - 1000 && e.utc_ms <= start + 60_000)
    );
    let Body::Start { pids, phone, .. } = &entries[0].body else {
        panic!()
    };
    assert_eq!(pids, &vec!["0D".to_string(), "0C".to_string()]);
    assert_eq!(phone.as_deref(), Some("fake"));
}

#[test]
fn a_failed_vehicle_link_ends_the_run_and_says_why() {
    let (totals, entries) = record(replay(2), None, None);
    let why = totals.aborted.expect("aborted");
    assert!(why.contains("diverged"), "{why}");
    assert_eq!(kinds(&entries).iter().filter(|k| **k == "pid").count(), 2);
    assert!(
        matches!(&entries.last().unwrap().body, Body::End { why: Some(w) } if w.contains("diverged"))
    );
}

#[test]
fn the_phone_stream_is_attached_again_after_it_ends() {
    let line = |n: u32| {
        format!("{{\"type\":\"dropped\",\"mono_ns\":{n},\"utc_ms\":{n},\"lines\":{n}}}\n")
            .into_bytes()
    };
    let phone = streams(vec![
        Scripted {
            chunks: vec![line(1)],
            end: Some("relay phone_gone: the phone disconnected".into()),
        },
        Scripted {
            chunks: vec![line(2)],
            end: Some("relay link closed".into()),
        },
    ]);
    let (totals, entries) = record(replay(500), Some(phone), Some(Duration::from_millis(600)));
    assert_eq!(totals.phone_lines, 2);
    let notes: Vec<&str> = entries
        .iter()
        .filter_map(|e| match &e.body {
            Body::Note { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        notes
            .iter()
            .filter(|n| n.starts_with("phone stream attached"))
            .count(),
        2,
        "{notes:?}"
    );
    assert!(notes.iter().any(|n| n.contains("phone_gone")), "{notes:?}");
    // The third attempt fails; it is noted once however often it is retried.
    assert_eq!(
        notes
            .iter()
            .filter(|n| n.starts_with("phone stream not attached"))
            .count(),
        1,
        "{notes:?}"
    );
}

#[test]
fn both_sessions_run_through_the_relay_and_the_phone_session_is_read_only() {
    let vehicle = FakeRelay::start(
        FakeRelayConfig {
            token: TOKEN.into(),
            ..FakeRelayConfig::default()
        },
        script_device(ReplayScript::from_text(&script(500)).unwrap()),
    )
    .unwrap();
    let sensors = FakeRelay::start(
        FakeRelayConfig {
            token: TOKEN.into(),
            session_id: "s-2".into(),
            session_name: "pixel-sensors".into(),
            after_attach: vec![
                b"{\"type\":\"start\",\"format\":\"vt-phone-sensors\",\"version\":1,\"app\":\"0.2.0\",\"model\":\"Pixel\",\"mono_ns\":1,\"utc_ms\":2}\n".to_vec(),
            ],
            ..FakeRelayConfig::default()
        },
        Box::new(|_| Err("a sensor session takes no bytes".into())),
    )
    .unwrap();
    let addr = sensors.addr();
    let transport =
        RelayTransport::connect(&vehicle.addr(), "pixel-obd", TOKEN, RelayOptions::default())
            .unwrap();
    let phone: Connect = Box::new(move || {
        RelayListener::connect(&addr, "pixel-sensors", TOKEN, RelayOptions::default())
            .map(|l| Box::new(l) as Box<dyn Stream>)
    });
    let (totals, entries) = record(transport, Some(phone), Some(Duration::from_millis(800)));
    assert_eq!(totals.aborted, None);
    assert!(sensors.wait_for(
        Duration::from_secs(2),
        |s| matches!(s, Seen::Attach(a) if a.session == "pixel-sensors" && !a.write)
    ));
    assert!(
        !sensors.wait_for(Duration::from_millis(100), |s| matches!(s, Seen::Data(_))),
        "nothing is sent to the phone"
    );
    let start = entries.iter().find_map(|e| match &e.body {
        Body::Phone { line } => line
            .get("format")
            .and_then(|f| f.as_str())
            .map(str::to_string),
        _ => None,
    });
    assert_eq!(start.as_deref(), Some("vt-phone-sensors"));
    assert!(totals.requests >= 3);
}

/// The app's SensorLinesTest writes these same lines; this reads them.
#[test]
fn the_apps_stream_fixture_parses_line_by_line() {
    use vt_log::phone::{PhoneLine, parse};
    let text = include_str!("fixtures/phone-sensors.jsonl");
    let lines: Vec<PhoneLine> = text
        .lines()
        .map(|l| parse(&serde_json::from_str(l).unwrap()).unwrap_or_else(|| panic!("{l}")))
        .collect();
    assert_eq!(lines.len(), 7);
    assert!(
        matches!(&lines[0], PhoneLine::Start { format, version: 1, .. } if format == vt_log::phone::FORMAT)
    );
    let PhoneLine::Batch {
        id,
        mono_ns,
        samples,
        ..
    } = &lines[2]
    else {
        panic!()
    };
    assert_eq!((id.as_str(), *mono_ns), ("accel", 1_000_000_000));
    assert_eq!(samples[1], vec![10012.0, 0.125, 9.8, 0.0]);
    let PhoneLine::Fix(f) = &lines[4] else {
        panic!()
    };
    assert_eq!(
        (f.speed_mps, f.speed_acc_mps, f.sats, f.vacc_m),
        (Some(28.5), Some(0.25), Some(21), None)
    );
    assert!(matches!(lines[6], PhoneLine::Dropped { lines: 7, .. }));
}

/// A relay attachment whose producer goes on refusing frames until it is quiesced: one more
/// drop arises just after each count is taken, as one can after the reader's last take.
struct Refusing {
    /// Drops that have arisen, in all.
    arisen: Arc<AtomicU64>,
    pending: u64,
    producing: bool,
}

impl Stream for Refusing {
    fn read(&mut self, _buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        thread::sleep(timeout.min(Duration::from_millis(10)));
        Ok(0)
    }

    fn describe(&self) -> String {
        "refusing".into()
    }

    fn take_dropped(&mut self) -> Dropped {
        let taken = Dropped {
            items: self.pending,
            bytes: self.pending * 100,
        };
        self.pending = 0;
        if self.producing {
            self.pending = 1;
            self.arisen.fetch_add(1, Ordering::SeqCst);
        }
        taken
    }

    fn quiesce(&mut self) {
        self.producing = false;
    }
}

#[test]
fn relay_drops_arising_after_the_readers_last_take_reach_the_recording_before_its_end() {
    let arisen = Arc::new(AtomicU64::new(0));
    let stream = Refusing {
        arisen: arisen.clone(),
        pending: 0,
        producing: true,
    };
    let mut once = Some(stream);
    let phone: Connect = Box::new(move || {
        once.take()
            .map(|s| Box::new(s) as Box<dyn Stream>)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no session"))
    });
    let (totals, entries) = record(replay(500), Some(phone), Some(Duration::from_millis(300)));
    let arisen = arisen.load(Ordering::SeqCst);
    assert!(arisen > 1, "{arisen}");
    let end = entries
        .iter()
        .position(|e| matches!(e.body, Body::End { .. }))
        .unwrap();
    assert_eq!(end, entries.len() - 1);
    let recorded: u64 = entries[..end]
        .iter()
        .filter_map(|e| match &e.body {
            Body::Dropped { queue, items, .. } if queue == "relay" => Some(*items),
            _ => None,
        })
        .sum();
    assert_eq!(recorded, arisen, "every relay drop is in the recording");
    assert_eq!(totals.dropped_relay_bytes, arisen * 100);
}

/// A recording that takes 5 ms to write each entry, as a slow disk would.
struct SlowSink(Vec<u8>);

impl Write for SlowSink {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        thread::sleep(Duration::from_millis(5));
        Ok(())
    }
}

#[test]
fn a_slow_recording_bounds_the_phone_queue_and_counts_what_it_drops() {
    let line = |n: usize| {
        format!("{{\"type\":\"gnss\",\"mono_ns\":{n},\"utc_ms\":{n},\"in_view\":30,\"used\":21}}\n")
    };
    // 3000 lines at once, far faster than the recording takes them, then the stream ends.
    let chunks: Vec<Vec<u8>> = (0..300)
        .map(|c| {
            (0..10)
                .map(|i| line(c * 10 + i))
                .collect::<String>()
                .into_bytes()
        })
        .collect();
    let phone = streams(vec![Scripted {
        chunks,
        end: Some("relay link closed".into()),
    }]);
    let options = Options {
        phone_queue_bytes: 4096,
        ..options()
    };
    let mut sink = SlowSink(Vec::new());
    let totals = record_to(
        replay(500),
        Some(phone),
        Some(Duration::from_millis(700)),
        options,
        &mut sink,
    );
    let entries = parse_log(&String::from_utf8(sink.0).unwrap()).unwrap();
    let dropped: u64 = entries
        .iter()
        .filter_map(|e| match &e.body {
            Body::Dropped { queue, items, .. } if queue == "recorder" => Some(*items),
            _ => None,
        })
        .sum();
    let phone = entries
        .iter()
        .filter(|e| matches!(e.body, Body::Phone { .. }))
        .count() as u64;
    let notes = entries
        .iter()
        .filter(|e| matches!(e.body, Body::Note { .. }))
        .count() as u64;
    assert!(dropped > 0, "the queue held all 3000 lines");
    assert_eq!(totals.dropped_entries, dropped);
    // Every entry the reader made is in the recording or counted: 3000 lines and three notes
    // (attached, ended, and the one failed attach after it).
    assert_eq!(
        phone + notes + dropped,
        3003,
        "{phone} lines, {notes} notes, {dropped} dropped"
    );
    assert_eq!(totals.phone_lines, phone);
}

#[test]
fn the_recording_names_the_vehicle_it_read_and_a_vehicle_not_the_profiles_is_said() {
    let run = |vin: &str| {
        let t = ReplayTransport::new(ReplayScript::from_text(&script_for(vin, 2)).unwrap(), "f");
        let mut out = Vec::new();
        let options = Options {
            duration: Some(Duration::from_millis(30)),
            ..options()
        };
        let totals = record_to(t, None, None, options, &mut out);
        (totals, parse_log(&String::from_utf8(out).unwrap()).unwrap())
    };
    let (totals, entries) = run("1FTEW1CP4GKF12345");
    assert_eq!(totals.vehicle, None);
    assert_eq!(kinds(&entries)[..3], ["start", "vehicle", "pid"]);
    let Body::Vehicle { vin, outcome, .. } = &entries[1].body else {
        unreachable!()
    };
    assert_eq!(
        (outcome.as_str(), vin.as_deref()),
        ("value", Some("1FTEW1CP4GKF12345"))
    );

    let (totals, entries) = run("2C4RDJAG2GR000000");
    let m = totals.vehicle.expect("another vehicle is said");
    assert!(m.to_string().contains("2C4RDJAG2GR000000"), "{m}");
    assert!(
        matches!(&entries[1].body, Body::Vehicle { vin: Some(v), .. } if v == "2C4RDJAG2GR000000")
    );
    // The run itself goes on: what it logged is that vehicle's, and says so.
    assert!(totals.aborted.is_none() && totals.requests > 0);
}

#[test]
fn the_relay_token_reaches_no_file_or_output_of_a_logging_run() {
    let token = "e7".repeat(32);
    let config = |name: &str| FakeRelayConfig {
        token: token.clone(),
        session_name: name.into(),
        after_attach: vec![b"{\"type\":\"gnss\",\"mono_ns\":1,\"utc_ms\":2,\"used\":9}\n".to_vec()],
        ..FakeRelayConfig::default()
    };
    let vehicle = FakeRelay::start(
        config("pixel-obd"),
        script_device(ReplayScript::from_text(&script(400)).unwrap()),
    )
    .unwrap();
    let phone = FakeRelay::start(config("pixel-sensors"), Box::new(|_| Ok(Vec::new()))).unwrap();
    let dir = std::env::temp_dir().join(format!("vt-log-token-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let token_file = dir.join("token");
    std::fs::write(&token_file, &token).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_vt-log"))
        .arg("record")
        .arg("ford-f150-2016")
        .arg(format!("relay:{}/pixel-obd", vehicle.addr()))
        .arg("--phone")
        .arg(format!("relay:{}/pixel-sensors", phone.addr()))
        .args(["--duration-s", "1", "--token-file"])
        .arg(&token_file)
        .arg("--out")
        .arg(dir.join("run.log.jsonl"))
        .output()
        .unwrap();
    std::fs::remove_file(&token_file).unwrap();
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let texts = [
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        read("run.log.jsonl"),
        read("run.replay.jsonl"),
    ];
    let left = std::fs::read_dir(&dir).unwrap().count();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", texts[1]);
    assert_eq!(
        left, 2,
        "only the recording and its adapter bytes are written"
    );
    assert!(
        texts[2].contains("\"kind\":\"phone\""),
        "the phone stream was recorded"
    );
    for t in &texts {
        assert!(!t.contains(&token), "the token reached the output");
    }
}

/// The phone's adapter goes away on the third round: either its reply stops after one frame
/// with no prompt, or the phone reports it gone. The run ends saying why, after its start, its
/// vehicle and the rounds before, and the end entry is written.
#[test]
fn an_adapter_lost_partway_through_a_reply_ends_the_run_with_its_reason_recorded() {
    for (case, want) in [("cut", "no prompt"), ("gone", "phone_gone")] {
        let mut inner = script_device(ReplayScript::from_text(&script(2)).unwrap());
        let mut rounds = 0;
        let device: vt_link::fake_relay::Device = Box::new(move |bytes: &[u8]| {
            if bytes == b"010D0C\r" {
                rounds += 1;
                if rounds > 2 {
                    return match case {
                        "cut" => Ok(vec![b"7E8100B410D660C1A".to_vec()]),
                        _ => Err("adapter link lost".into()),
                    };
                }
            }
            inner(bytes)
        });
        let relay = FakeRelay::start(
            FakeRelayConfig {
                token: TOKEN.into(),
                ..FakeRelayConfig::default()
            },
            device,
        )
        .unwrap();
        let t = RelayTransport::connect(&relay.addr(), "pixel-obd", TOKEN, RelayOptions::default())
            .unwrap();
        let mut link = Link::new(t);
        link.timeouts.request = Duration::from_millis(300);
        let profile = Profile::load("ford-f150-2016").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let mut out = Vec::new();
        let totals = run(
            &mut link,
            &profile,
            None,
            &options(),
            info(),
            &mut out,
            stop,
        )
        .unwrap();
        let entries = parse_log(&String::from_utf8(out).unwrap()).unwrap();
        let why = totals.aborted.as_deref().unwrap_or_default();
        assert!(why.contains(want), "{case}: {why}");
        assert_eq!(
            kinds(&entries),
            ["start", "vehicle", "pid", "pid", "end"],
            "{case}"
        );
        assert!(
            matches!(&entries[4].body, Body::End { why: Some(w) } if w.contains(want)),
            "{case}"
        );
        assert!(
            link.out_of_step().is_some(),
            "{case}: the link sends nothing more"
        );
    }
}

const OURS: &str = "1FTEW1CP4GKF12345";

fn identified(vehicle: &str) -> (Totals, Body) {
    let t = ReplayTransport::new(
        ReplayScript::from_text(&script_with(vehicle, 2)).unwrap(),
        "f",
    );
    let mut out = Vec::new();
    let options = Options {
        duration: Some(Duration::from_millis(30)),
        ..options()
    };
    let totals = record_to(t, None, None, options, &mut out);
    let entries = parse_log(&String::from_utf8(out).unwrap()).unwrap();
    assert_eq!(
        kinds(&entries)[..3],
        ["start", "vehicle", "pid"],
        "{entries:?}"
    );
    assert!(totals.aborted.is_none(), "{:?}", totals.aborted);
    (totals, entries[1].body.clone())
}

#[test]
fn a_vin_reply_whose_frames_do_not_hold_together_is_asked_once_more() {
    let mut vin_answer = vec![0x49, 0x02, 0x01];
    vin_answer.extend(OURS.bytes());
    let whole = printed("7E8", &vin_answer);
    // The middle frame lost a byte on the way.
    let cut = whole.replacen("7E82145", "7E821", 1);
    assert_ne!(cut, whole);
    let (totals, body) = identified(&(exchange("0902", &cut) + &exchange("0902", &whole)));
    assert_eq!(totals.vehicle, None);
    assert!(matches!(body, Body::Vehicle { vin: Some(v), .. } if v == OURS));
}

#[test]
fn a_silent_pcm_leaves_the_vin_to_two_modules_on_its_bus_that_agree() {
    let other = "2C4RDJAG2GR000000";
    // The profile's modules on the HS bus, in its order: APIM, BCM, PAM, PCM.
    let modules = |apim: &str, bcm: Option<&str>| {
        let mut s = exchange("0902", "NO DATA");
        s += &target("7D0", "7D8");
        s += &f190_reply("7D8", apim);
        s += &target("726", "72E");
        s += &bcm.map_or_else(|| exchange("22F190", "NO DATA"), |v| f190_reply("72E", v));
        s += &target("736", "73E");
        s += &exchange("22F190", "NO DATA");
        s += &target("7E0", "7E8");
        // The PCM is the last module, so the link is already back at it.
        s + &exchange("22F190", "7E8037F2231")
    };
    let (totals, body) = identified(&modules(OURS, Some(OURS)));
    assert_eq!(totals.vehicle, None);
    let Body::Vehicle {
        outcome,
        vin,
        modules: asked,
        ..
    } = body
    else {
        unreachable!()
    };
    assert_eq!((outcome.as_str(), vin.as_deref()), ("no-data", Some(OURS)));
    let ids: Vec<&str> = asked.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["7D8", "72E", "73E", "7E8"]);

    // One module alone, the way a used module from another truck would answer, names nothing.
    let (totals, body) = identified(&modules(other, None));
    assert!(matches!(body, Body::Vehicle { vin: None, .. }), "{body:?}");
    let m = totals.vehicle.expect("an unidentified vehicle is said");
    assert!(m.to_string().contains("no VIN was read"), "{m}");
    // Two modules that disagree name nothing either.
    let (_, body) = identified(&modules(OURS, Some(other)));
    assert!(matches!(body, Body::Vehicle { vin: None, .. }), "{body:?}");
}

/// A module whose reply is garbled twice (a carriage return lost on the way, which the adapter's
/// prompt survives) is recorded against that module; the rest are asked and the run goes on.
#[test]
fn a_garbled_module_reply_is_that_modules_failure_and_the_run_goes_on() {
    let mut f190 = vec![0x62, 0xF1, 0x90];
    f190.extend(OURS.bytes());
    f190.extend([0; 7]);
    let glued = printed("7D8", &f190).replace("\\r", "");
    let mut s = exchange("0902", "NO DATA");
    s += &target("7D0", "7D8");
    s += &exchange("22F190", &glued);
    s += &exchange("22F190", &glued);
    s += &target("726", "72E");
    s += &f190_reply("72E", OURS);
    s += &target("736", "73E");
    s += &exchange("22F190", "NO DATA");
    s += &target("7E0", "7E8");
    s += &f190_reply("7E8", OURS);
    let (totals, body) = identified(&s);
    let Body::Vehicle { vin, modules, .. } = body else {
        unreachable!()
    };
    assert_eq!(vin.as_deref(), Some(OURS), "the BCM and the PCM agree");
    assert!(
        modules[0].vin.is_none() && modules[0].error.is_some(),
        "{modules:?}"
    );
    assert_eq!(totals.vehicle, None);
}
