//! The relay transport against the in-process fake relay: handshake, the byte stream, the
//! relay's refusals, keepalive and DETACH. Nothing here reaches a real relay or adapter.

use std::io;
use std::time::Duration;
use vt_link::fake_relay::{Device, FakeRelay, FakeRelayConfig, Seen, script_device};
use vt_link::queue::Dropped;
use vt_link::relay::{RelayListener, RelayOptions, RelayTransport};
use vt_link::replay::ReplayScript;
use vt_link::{Link, ReadOnlyGuard, Reset, Transport};

const TOKEN: &str = "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a";

fn config() -> FakeRelayConfig {
    FakeRelayConfig {
        token: TOKEN.into(),
        ..FakeRelayConfig::default()
    }
}

fn ok_device() -> Device {
    Box::new(|_| Ok(vec![b"OK\r\r>".to_vec()]))
}

fn connect(relay: &FakeRelay, session: &str, token: &str) -> io::Result<RelayTransport> {
    RelayTransport::connect(&relay.addr(), session, token, RelayOptions::default())
}

const INIT: &str = concat!(
    "{\"tx\":\"ATZ\\r\"}\n{\"rx\":\"ATZ\\r\\r\\rELM327 v1.4b\\r\\r>\"}\n",
    "{\"tx\":\"ATE0\\r\"}\n{\"rx\":\"ATE0\\rOK\\r\\r>\"}\n",
    "{\"tx\":\"ATL0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
    "{\"tx\":\"ATS0\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
    "{\"tx\":\"ATH1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
    "{\"tx\":\"ATCAF1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
    "{\"tx\":\"ATCFC1\\r\"}\n{\"rx\":\"OK\\r\\r>\"}\n",
    "{\"tx\":\"ATI\\r\"}\n{\"rx\":\"ELM327 v1.4b\\r\\r>\"}\n",
    "{\"tx\":\"STI\\r\"}\n{\"rx\":\"STN1151 v4.2.1\\r\\r>\"}\n",
    "{\"tx\":\"STDI\\r\"}\n{\"rx\":\"OBDLink MX r2.1\\r\\r>\"}\n",
    "{\"tx\":\"STVR\\r\"}\n{\"rx\":\"12.48\\r\\r>\"}\n",
);

#[test]
fn the_link_runs_over_a_phone_session() {
    let relay = FakeRelay::start(
        config(),
        script_device(ReplayScript::from_text(INIT).unwrap()),
    )
    .unwrap();
    let t = connect(&relay, "pixel-obd", TOKEN).unwrap();
    assert_eq!(t.describe(), format!("relay:{}/s-1", relay.addr()));
    let mut link = Link::new(t);
    let id = link.init(Reset::Full).unwrap();
    assert_eq!(id.firmware.as_deref(), Some("STN1151 v4.2.1"));

    assert!(relay.wait_for(Duration::from_secs(2), |s| matches!(
        s,
        Seen::Hello { role, client: Some(c), token_ok: true } if role == "cli" && c.starts_with("vt-link ")
    )));
    assert!(relay.wait_for(Duration::from_secs(2), |s| matches!(
        s,
        Seen::Attach(a) if a.session == "pixel-obd" && a.write && !a.replay
    )));
    assert!(relay.wait_for(Duration::from_secs(2), |s| *s
        == Seen::Data(b"ATZ\r".to_vec())));
    drop(link);
    assert!(relay.wait_for(Duration::from_secs(2), |s| *s == Seen::Detach));
}

#[test]
fn a_bad_token_is_refused_and_not_echoed() {
    let relay = FakeRelay::start(config(), ok_device()).unwrap();
    let wrong = "ab".repeat(32);
    let e = connect(&relay, "pixel-obd", &wrong).err().expect("refused");
    assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
    assert!(!e.to_string().contains(&wrong), "{e}");
}

#[test]
fn an_unknown_session_is_refused() {
    let relay = FakeRelay::start(config(), ok_device()).unwrap();
    let e = connect(&relay, "nobody", TOKEN).err().expect("refused");
    assert_eq!(e.kind(), io::ErrorKind::NotFound);
}

#[test]
fn the_session_id_works_as_well_as_the_name() {
    let relay = FakeRelay::start(config(), ok_device()).unwrap();
    assert!(connect(&relay, "s-1", TOKEN).is_ok());
}

#[test]
fn a_phone_that_goes_away_is_a_read_error() {
    let relay = FakeRelay::start(config(), Box::new(|_| Err("phone dropped".into()))).unwrap();
    let mut t = connect(&relay, "pixel-obd", TOKEN).unwrap();
    t.write(&ReadOnlyGuard::new().approve("ATI").unwrap())
        .unwrap();
    let mut buf = [0u8; 16];
    let e = t.read(&mut buf, Duration::from_secs(2)).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::ConnectionAborted);
    assert!(e.to_string().contains("phone_gone"), "{e}");
}

#[test]
fn relay_pings_are_answered_in_order() {
    let mut cfg = config();
    cfg.ping_before_reply = true;
    let relay = FakeRelay::start(cfg, ok_device()).unwrap();
    let mut link = Link::new(connect(&relay, "pixel-obd", TOKEN).unwrap());
    link.expect_ok("ATE0").unwrap();
    link.expect_ok("ATL0").unwrap();
    // The PONG for the first reply's PING is queued before the second command.
    let mut order = Vec::new();
    assert!(relay.wait_for(Duration::from_secs(2), |s| {
        if matches!(s, Seen::Pong | Seen::Data(_)) {
            order.push(s.clone());
        }
        order.len() == 3
    }));
    assert_eq!(
        order,
        vec![
            Seen::Data(b"ATE0\r".to_vec()),
            Seen::Pong,
            Seen::Data(b"ATL0\r".to_vec())
        ]
    );
}

#[test]
fn an_idle_link_sends_keepalive_pings() {
    let relay = FakeRelay::start(config(), ok_device()).unwrap();
    let options = RelayOptions {
        ping_idle: Duration::from_millis(30),
        ..RelayOptions::default()
    };
    let _t = RelayTransport::connect(&relay.addr(), "pixel-obd", TOKEN, options).unwrap();
    assert!(relay.wait_for(Duration::from_secs(2), |s| *s == Seen::Ping));
}

#[test]
fn a_read_with_nothing_due_times_out_quietly() {
    let relay = FakeRelay::start(config(), ok_device()).unwrap();
    let mut t = connect(&relay, "pixel-obd", TOKEN).unwrap();
    let mut buf = [0u8; 16];
    assert_eq!(t.read(&mut buf, Duration::from_millis(30)).unwrap(), 0);
}

#[test]
fn a_listener_attaches_read_only_and_reads_what_the_phone_sends() {
    let mut cfg = config();
    cfg.session_name = "pixel-sensors".into();
    cfg.after_attach = vec![
        b"{\"type\":\"a\"}\n{\"ty".to_vec(),
        b"pe\":\"b\"}\n".to_vec(),
    ];
    let relay = FakeRelay::start(cfg, ok_device()).unwrap();
    let mut l = RelayListener::connect(
        &relay.addr(),
        "pixel-sensors",
        TOKEN,
        RelayOptions::default(),
    )
    .unwrap();
    assert!(relay.wait_for(Duration::from_secs(2), |s| matches!(
        s,
        Seen::Attach(a) if a.session == "pixel-sensors" && !a.write && !a.replay
    )));
    let mut got = Vec::new();
    let mut buf = [0u8; 8];
    while got.len() < 26 {
        let n = l.read(&mut buf, Duration::from_secs(2)).unwrap();
        assert!(n > 0, "timed out with {got:?}");
        got.extend_from_slice(&buf[..n]);
    }
    assert_eq!(got, b"{\"type\":\"a\"}\n{\"type\":\"b\"}\n");
    drop(l);
    assert!(relay.wait_for(Duration::from_secs(2), |s| *s == Seen::Detach));
    // Nothing but the handshake and DETACH went out: a listener sends no DATA.
    assert!(!relay.wait_for(Duration::from_millis(100), |s| matches!(s, Seen::Data(_))));
}

/// The phone sends 200 KiB while the listener is not reading; it holds 16 KiB of it.
fn flood(chunks: usize) -> FakeRelayConfig {
    let mut cfg = config();
    cfg.session_name = "pixel-sensors".into();
    cfg.after_attach = (0..chunks).map(|_| vec![b'x'; 1024]).collect();
    cfg
}

fn small_inbound() -> RelayOptions {
    RelayOptions {
        inbound_bytes: 16 * 1024,
        ..RelayOptions::default()
    }
}

#[test]
fn a_listener_that_falls_behind_holds_a_bounded_amount_and_counts_the_rest() {
    let relay = FakeRelay::start(flood(200), ok_device()).unwrap();
    let mut l =
        RelayListener::connect(&relay.addr(), "pixel-sensors", TOKEN, small_inbound()).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let mut got = 0u64;
    let mut buf = [0u8; 4096];
    loop {
        let n = l.read(&mut buf, Duration::from_millis(200)).unwrap();
        if n == 0 {
            break;
        }
        got += n as u64;
    }
    let lost = l.take_dropped();
    assert!(got <= 16 * 1024, "held {got} bytes");
    assert!(lost.any());
    assert_eq!(
        got + lost.bytes,
        200 * 1024,
        "every byte is read or counted"
    );
}

#[test]
fn a_quiesced_listener_drops_nothing_after_its_last_count() {
    let mut cfg = config();
    cfg.session_name = "pixel-sensors".into();
    cfg.endless = Some(vec![b'x'; 1024]);
    let relay = FakeRelay::start(cfg, ok_device()).unwrap();
    let mut l =
        RelayListener::connect(&relay.addr(), "pixel-sensors", TOKEN, small_inbound()).unwrap();
    // The phone never stops sending and nothing reads, so drops go on arising until the quiesce.
    std::thread::sleep(Duration::from_millis(200));
    assert!(l.take_dropped().any(), "the flood overran the queue");
    l.quiesce();
    l.take_dropped();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        l.take_dropped(),
        Dropped::default(),
        "a drop arose after the last count"
    );
    // What was queued before the quiesce is still there to read.
    let mut buf = [0u8; 4096];
    assert!(l.read(&mut buf, Duration::from_millis(50)).unwrap() > 0);
}

#[test]
fn a_transport_that_falls_behind_fails_its_next_read() {
    let relay = FakeRelay::start(
        FakeRelayConfig {
            session_name: "pixel-obd".into(),
            ..flood(200)
        },
        ok_device(),
    )
    .unwrap();
    let mut t =
        RelayTransport::connect(&relay.addr(), "pixel-obd", TOKEN, small_inbound()).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let mut buf = [0u8; 16];
    let e = t.read(&mut buf, Duration::from_millis(200)).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::InvalidData);
    assert!(
        e.to_string().contains("bytes of adapter output dropped"),
        "{e}"
    );
}
