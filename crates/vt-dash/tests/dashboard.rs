//! The dashboard against the demo data and the simulated vehicle: reads, each kind of control,
//! the confirmation, and every way a write can go wrong.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use vt_dash::app::{App, Config};
use vt_dash::plan::Plan;
use vt_dash::session::{Bench, Command, Phase, Session, lock};
use vt_dash::settings::{Connection, Setting, grant, permit};
use vt_dash::sim::{Fault, SimTransport, SimVehicle};
use vt_dash::store::{Status, Store};
use vt_dash::vehicle::{Merged, Vehicle};
use vt_dash::web::{Access, router};
use vt_link::{Approved, Transport, WriteGrant};

const FORD: &str = "ford-f150-2016";
const DODGE: &str = "dodge-durango-2016";

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("demo")
}

/// A folder of the test's own, removed at its end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("vt-dash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(state: &Folder) -> App {
    let app = App::load(Config {
        data: demo(),
        state: state.0.clone(),
        adapter: None,
        token_file: None,
        shared: true,
        pace: Duration::ZERO,
        interval: Duration::from_millis(5),
    })
    .unwrap();
    assert_eq!(app.notes, Vec::<String>::new());
    app
}

fn page(app: &App, vehicle: &str) -> Value {
    serde_json::to_value(app.page(vehicle).unwrap()).unwrap()
}

fn setting(app: &App, id: &str) -> Value {
    page(app, FORD)["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no setting {id}"))
        .clone()
}

fn connection(app: &App) -> Value {
    serde_json::to_value(app.live()).unwrap()["connection"].clone()
}

fn until(app: &App, what: &str, done: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let c = connection(app);
        if done(&c) {
            return c;
        }
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "waiting for {what}: {c}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn connect(app: &App, vehicle: &str) {
    app.connect(vehicle, true, false, None).unwrap();
    until(app, "the connection", |c| c["phase"] == "live");
}

fn disconnect(app: &App) {
    app.disconnect().unwrap();
    let start = Instant::now();
    while !app.disconnected() {
        assert!(start.elapsed() < Duration::from_secs(6), "still connected");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Chooses, confirms and waits; the outcome, and the change as recorded.
fn write(app: &App, id: &str, choice: &str) -> (Value, Value) {
    let plan = serde_json::to_value(app.plan(FORD, id, choice).unwrap()).unwrap();
    app.write(plan["id"].as_str().unwrap()).unwrap();
    settle(app)
}

fn settle(app: &App) -> (Value, Value) {
    let c = until(app, "the write", |c| {
        !c["outcome"].is_null() && c["job"].is_null()
    });
    (c["outcome"].clone(), page(app, FORD)["changes"][0].clone())
}

fn restore(app: &App, change: &Value) -> (Value, Value) {
    let plan = app.restore(FORD, change["id"].as_str().unwrap()).unwrap();
    let plan = serde_json::to_value(plan).unwrap();
    assert_eq!(plan["restores"], true);
    app.write(plan["id"].as_str().unwrap()).unwrap();
    settle(app)
}

#[test]
fn with_nothing_connected_the_saved_reads_show() {
    let dir = Folder::new("saved");
    let app = app(&dir);
    let p = page(&app, FORD);
    assert_eq!(p["vin"], "…2345", "only the end of a VIN is shown");
    assert_eq!(p["reads"].as_array().unwrap().len(), 3);
    assert_eq!(p["volts"][2]["volts"], 12.31);
    assert_eq!(p["volts"][2]["at"], "2026-03-14T18:30:00Z");
    let engine = p["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["request"] == "7E0")
        .unwrap();
    assert_eq!(engine["title"], "Engine computer");
    assert_eq!(engine["codes"]["stored"][0]["code"], "P0128-00");
    let all = serde_json::to_string(&p).unwrap();
    assert!(!all.contains("1FTEW1CP4GKF12345"));
    for s in p["settings"].as_array().unwrap() {
        assert_eq!(s["writable"], false, "{}", s["title"]);
        assert!(s["reason"].is_string(), "{}", s["title"]);
    }
    assert!(app.plan(FORD, "bambi-mode", "off").is_err());
    let d = page(&app, DODGE);
    assert!(d["settings"].as_array().unwrap().len() > 60);
    assert!(d["settings_note"].is_string());
}

#[test]
fn every_catalog_setting_is_found_in_the_demo_map() {
    let dir = Folder::new("catalog");
    let app = app(&dir);
    let p = page(&app, FORD);
    let found = p["settings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["featured"].is_number())
        .count();
    let catalog: Vec<Value> = serde_json::from_str(include_str!("../src/catalog.json")).unwrap();
    assert_eq!(found, catalog.len());
    let tire = setting(&app, "tire-size");
    assert_eq!(tire["kind"], "select");
    assert_eq!(tire["current_text"], "35x12.5R18 (2700 mm): Example Tire");
    assert_eq!(tire["factory_text"], "275/55R20 (2480 mm): Example Tire");
    assert_eq!(tire["changed"], true);
    let stop = setting(&app, "auto-stop-start");
    assert_eq!(
        (&stop["kind"], &stop["current"], &stop["factory_text"]),
        (&"toggle".into(), &"off".into(), &"On".into())
    );
    let fixed = p["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["title"] == "Steering Column Lock")
        .unwrap();
    assert!(fixed["reason"].as_str().unwrap().contains("do not change"));
}

#[test]
fn a_connection_shows_live_values_and_a_full_read() {
    let dir = Folder::new("live");
    let app = app(&dir);
    connect(&app, FORD);
    let c = until(&app, "a value", |c| c["values"]["12"].is_array());
    assert_eq!(c["simulated"], true);
    assert!(c["values"]["12"][0].as_f64().unwrap() > 600.0);
    assert!((13.9..14.3).contains(&c["volts"].as_f64().unwrap()));
    app.read().unwrap();
    assert!(app.read().is_err(), "one job at a time");
    let c = until(&app, "the read", |c| !c["outcome"].is_null());
    assert_eq!(c["outcome"]["text"], "5 modules read.");
    let p = page(&app, FORD);
    assert_eq!(p["simulated"], true);
    disconnect(&app);
    let p = page(&app, FORD);
    assert_eq!(p["simulated"], false);
    assert_eq!(
        p["volts"].as_array().unwrap().len(),
        3,
        "nothing simulated is kept"
    );
    assert!(!dir.0.join("reads").exists());
}

#[test]
fn the_dodge_connects_too_and_has_nothing_to_write() {
    let dir = Folder::new("dodge");
    let app = app(&dir);
    connect(&app, DODGE);
    until(&app, "a value", |c| c["values"]["5"].is_array());
    let p = page(&app, DODGE);
    assert!(
        p["settings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["writable"] == false)
    );
}

#[test]
fn a_toggle_a_choice_and_a_number_are_written_read_back_and_restored() {
    let dir = Folder::new("write");
    let app = app(&dir);
    connect(&app, FORD);
    let tire = setting(&app, "tire-size");
    let key = |label: &str| {
        tire["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["label"].as_str().unwrap().starts_with(label))
            .unwrap()["key"]
            .as_str()
            .unwrap()
            .to_string()
    };
    for (id, choice, before, after) in [
        ("bambi-mode", "off", "On", "Off"),
        ("auto-stop-start", "on", "Off", "On"),
        (
            "tire-size",
            key("275/65R18").as_str(),
            "35x12.5R18",
            "275/65R18",
        ),
        ("autolamp-delay", "45", "30 seconds", "45 seconds"),
        ("two-stage-unlock", "off", "On", "Off"),
        ("digital-speed", "off", "On", "Off"),
    ] {
        let text = |s: Value| s["current_text"].as_str().unwrap().to_string();
        assert!(text(setting(&app, id)).starts_with(before), "{id}");
        let (outcome, change) = write(&app, id, choice);
        assert_eq!(outcome["ok"], true, "{id}: {outcome}");
        assert_eq!(change["status"], "verified");
        assert_eq!(change["read_back"], change["new_data"]);
        assert!(text(setting(&app, id)).starts_with(after), "{id}");
        let (outcome, back) = restore(&app, &change);
        assert_eq!(outcome["ok"], true, "{id}: {outcome}");
        assert_eq!(back["new_data"], change["old_data"]);
        assert!(text(setting(&app, id)).starts_with(before), "{id}");
        let first = page(&app, FORD)["changes"][1].clone();
        assert_eq!(first["restored_by"], back["id"]);
        assert!(app.restore(FORD, back["id"].as_str().unwrap()).is_err());
    }
}

#[test]
fn the_question_shows_old_and_new_and_is_good_once() {
    let dir = Folder::new("plan");
    let app = app(&dir);
    connect(&app, FORD);
    let plan = serde_json::to_value(app.plan(FORD, "bambi-mode", "off").unwrap()).unwrap();
    assert_eq!((&plan["old"], &plan["new"]), (&"On".into(), &"Off".into()));
    assert_eq!(plan["lines"][0]["before"], "726-27-01 0000 0001 0056");
    assert_eq!(plan["lines"][0]["after"], "726-27-01 0000 0000 0055");
    assert_eq!(plan["bytes_changed"], 1);
    assert_eq!(
        setting(&app, "bambi-mode")["current"],
        "on",
        "asking writes nothing"
    );
    let id = plan["id"].as_str().unwrap();
    app.write(id).unwrap();
    settle(&app);
    assert!(app.write(id).is_err());
    assert!(app.plan(FORD, "bambi-mode", "off").is_err(), "already off");
    assert!(app.plan(FORD, "autolamp-delay", "900").is_err());
    // A question asked before a reconnection is not answered after it.
    let old = serde_json::to_value(app.plan(FORD, "bambi-mode", "on").unwrap()).unwrap();
    disconnect(&app);
    connect(&app, FORD);
    assert!(app.write(old["id"].as_str().unwrap()).is_err());
}

#[test]
fn a_write_is_held_back_when_the_vehicle_is_not_ready() {
    let dir = Folder::new("held");
    let app = app(&dir);
    connect(&app, FORD);
    for (fault, why) in [
        (Fault::Moving, "moving"),
        (Fault::IgnitionOff, "ignition"),
        (Fault::ChangedElsewhere, "has changed"),
    ] {
        app.fault(fault).unwrap();
        let (outcome, change) = write(&app, "bambi-mode", "off");
        let text = outcome["text"].as_str().unwrap();
        assert!(text.starts_with("Nothing was written."), "{text}");
        assert!(text.contains(why), "{text}");
        assert!(change.is_null());
    }
}

#[test]
fn what_the_module_holds_decides_the_outcome() {
    let dir = Folder::new("outcome");
    let app = app(&dir);
    connect(&app, FORD);
    for (fault, status, says) in [
        (Fault::Refuse, "unchanged", "refused"),
        (Fault::Ignored, "unchanged", "did not keep it"),
        (Fault::NoFlowControl, "unchanged", "rest of the message"),
        (Fault::FrameLost, "unchanged", "did not answer the write"),
        (Fault::OutOfOrder, "unchanged", "did not answer the write"),
        (Fault::NoRoom, "unchanged", "no room"),
        (Fault::GarbledBeside, "mismatch", "Restore the original"),
        (Fault::Garbled, "mismatch", "Restore the original"),
    ] {
        app.fault(fault).unwrap();
        let (outcome, change) = write(&app, "bambi-mode", "off");
        assert_eq!(outcome["ok"], false);
        assert_eq!(change["status"], status);
        assert!(
            change["detail"].as_str().unwrap().contains(says),
            "{change}"
        );
        if status == "unchanged" {
            assert_eq!(setting(&app, "bambi-mode")["current"], "on");
            assert!(app.restore(FORD, change["id"].as_str().unwrap()).is_err());
        }
        if fault == Fault::GarbledBeside {
            // The part beside it is not one of the open settings, so nothing here may touch it.
            let why = app.restore(FORD, change["id"].as_str().unwrap()).err();
            assert!(why.unwrap().contains("locked"));
            disconnect(&app);
            app.connect(FORD, true, true, None).unwrap();
            until(&app, "the connection", |c| c["phase"] == "live");
        }
    }
    app.fault(Fault::None).unwrap();
    let garbled = page(&app, FORD)["changes"][0].clone();
    let (outcome, back) = restore(&app, &garbled);
    assert_eq!(outcome["ok"], true, "{outcome}");
    assert_eq!(back["read_back"], garbled["old_data"], "the whole block");
    assert_eq!(setting(&app, "bambi-mode")["current"], "on");
}

#[test]
fn a_write_stored_or_answered_late_is_seen() {
    for fault in [Fault::Slow, Fault::LateAnswer] {
        let dir = Folder::new(&format!("late-{fault:?}"));
        let app = app(&dir);
        connect(&app, FORD);
        app.fault(fault).unwrap();
        let (outcome, change) = write(&app, "bambi-mode", "off");
        assert_eq!(outcome["ok"], true, "{fault:?} {outcome}");
        assert_eq!(change["status"], "verified");
        assert_eq!(setting(&app, "bambi-mode")["current"], "off");
    }
}

#[test]
fn a_write_that_cannot_be_read_back_stays_open_until_it_can() {
    let dir = Folder::new("no-read-back");
    let app = app(&dir);
    connect(&app, FORD);
    app.fault(Fault::NoReadBack).unwrap();
    let (outcome, change) = write(&app, "bambi-mode", "off");
    assert_eq!(outcome["ok"], false);
    assert_eq!(change["status"], "unknown");
    let detail = change["detail"].as_str().unwrap();
    assert!(detail.contains("read back"), "{detail}");
    app.fault(Fault::None).unwrap();
    disconnect(&app);
    connect(&app, FORD);
    let change = page(&app, FORD)["changes"][0].clone();
    assert_eq!(change["status"], "verified");
    assert_eq!(setting(&app, "bambi-mode")["current"], "off");
}

#[test]
fn a_lost_connection_leaves_the_change_open_until_the_next_one() {
    for (fault, status, now) in [
        (Fault::DropBefore, "unchanged", "on"),
        (Fault::DropMidway, "unchanged", "on"),
        (Fault::DropAfter, "verified", "off"),
    ] {
        let dir = Folder::new(&format!("lost-{fault:?}"));
        let app = app(&dir);
        connect(&app, FORD);
        app.fault(fault).unwrap();
        let plan = serde_json::to_value(app.plan(FORD, "bambi-mode", "off").unwrap()).unwrap();
        app.write(plan["id"].as_str().unwrap()).unwrap();
        let c = until(&app, "the loss", |c| c["phase"] == "lost");
        assert!(c["outcome"]["text"].as_str().unwrap().contains("not known"));
        let change = page(&app, FORD)["changes"][0].clone();
        assert_eq!(change["status"], "unknown");
        assert!(app.restore(FORD, change["id"].as_str().unwrap()).is_err());
        assert_eq!(
            setting(&app, "bambi-mode")["writable"],
            false,
            "not connected"
        );
        app.fault(Fault::None).unwrap();
        connect(&app, FORD);
        let change = page(&app, FORD)["changes"][0].clone();
        assert_eq!(change["status"], status);
        assert_eq!(setting(&app, "bambi-mode")["current"], now);
    }
}

#[test]
fn a_restore_never_takes_a_later_change_with_it() {
    let dir = Folder::new("later");
    let app = app(&dir);
    connect(&app, FORD);
    // Written as asked, then changed again: only the later one can be put back.
    let (_, first) = write(&app, "bambi-mode", "off");
    let (_, second) = write(&app, "bambi-mode", "on");
    let again = |c: &Value| app.restore(FORD, c["id"].as_str().unwrap()).err();
    assert!(again(&first).unwrap().contains("already in place"));
    let sizes = setting(&app, "tire-size")["choices"].clone();
    let current = setting(&app, "tire-size")["current"].clone();
    let others: Vec<&str> = sizes
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["key"] != current)
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    let (_, a) = write(&app, "tire-size", others[0]);
    let (_, b) = write(&app, "tire-size", others[1]);
    assert!(again(&a).unwrap().contains("changed again since"));
    assert_eq!(again(&b), None);
    // Garbled, then something else in the block changed: the saved block would undo that.
    app.fault(Fault::Garbled).unwrap();
    let (_, garbled) = write(&app, "bambi-mode", "off");
    assert_eq!(garbled["status"], "mismatch");
    assert_eq!(again(&garbled), None);
    app.fault(Fault::None).unwrap();
    let (_, other) = write(&app, "high-beam-memory", "on");
    assert_eq!(other["status"], "verified", "{other}");
    assert!(again(&garbled).unwrap().contains("changed again since"));
    assert_eq!(second["status"], "verified");
}

#[test]
fn a_restore_that_goes_wrong_can_be_put_right() {
    let dir = Folder::new("wrong-restore");
    let app = app(&dir);
    connect(&app, FORD);
    let (_, first) = write(&app, "bambi-mode", "off");
    app.fault(Fault::Garbled).unwrap();
    let (outcome, wrong) = restore(&app, &first);
    assert_eq!(outcome["ok"], false);
    assert_eq!(wrong["status"], "mismatch");
    app.fault(Fault::None).unwrap();
    let (outcome, right) = restore(&app, &wrong);
    assert_eq!(outcome["ok"], true, "{outcome}");
    assert_eq!(right["read_back"], first["old_data"]);
    let changes = page(&app, FORD)["changes"].clone();
    for c in &changes.as_array().unwrap()[1..] {
        assert_eq!(c["restored_by"], right["id"], "{c}");
    }
}

#[test]
fn from_another_device_only_the_named_adapter_gets_the_token() {
    let dir = Folder::new("address");
    let app = app(&dir);
    for address in ["relay:192.0.2.1/pixel-obd", "serial:/dev/ttyS9", "replay:x"] {
        assert!(
            app.connect(FORD, false, false, Some(address)).is_err(),
            "{address}"
        );
    }
    assert!(connection(&app).is_null());
}

#[test]
fn unlocking_changes_nothing_and_opens_the_same_on_both_trucks() {
    let dir = Folder::new("open");
    let app = app(&dir);
    let values = |app: &App| -> Vec<Value> {
        let all = page(app, FORD)["settings"].clone();
        let all = all.as_array().unwrap().iter();
        all.map(|s| Value::from(vec![s["id"].clone(), s["current_text"].clone()]))
            .collect()
    };
    let before = values(&app);
    for id in ["tire-size", "auto-stop-start", "bambi-mode"] {
        let s = setting(&app, id);
        assert_eq!((&s["open"], &s["writable"]), (&true.into(), &false.into()));
    }
    connect(&app, FORD);
    assert_eq!(values(&app), before);
    assert!(page(&app, FORD)["changes"].as_array().unwrap().is_empty());

    let (v, m) = ford(&dir.0);
    let on = |vehicle, connection| {
        let mut all = vt_dash::f150::settings(&v, &m);
        permit(&mut all, vehicle, connection);
        all
    };
    let real = on(FORD, Connection::Vehicle);
    assert_eq!(real, on(FORD, Connection::Simulated));
    let open = |s: &&Setting| s.open;
    assert_eq!(
        real.iter().filter(open).count(),
        on(FORD, Connection::None).iter().filter(open).count()
    );
    assert!(real.iter().all(|s| s.writable == s.open));
    assert!(real.iter().all(|s| s.open == s.reason.is_none()));
    assert!(real.iter().any(|s| s.module_id == "720" && s.open));
    let reason = |title: &str| {
        let s = real.iter().find(|s| s.title.starts_with(title)).unwrap();
        s.reason
            .clone()
            .unwrap_or_else(|| panic!("{title} is open"))
    };
    assert!(reason("Hill Start Assist").contains("brakes"));
    assert!(reason("Steering Column Lock").contains("do not change"));
    assert!(
        on(DODGE, Connection::Vehicle)
            .iter()
            .all(|s| !s.open && !s.writable && s.reason.is_some())
    );
}

#[test]
fn a_locked_setting_cannot_be_written() {
    let dir = Folder::new("locked");
    let app = app(&dir);
    connect(&app, FORD);
    for id in ["724-01-01.2.rs", "724-01-01.2.as", "724-01-01.2.ns"] {
        let s = setting(&app, id);
        assert_eq!(s["open"], false);
        assert!(
            s["reason"]
                .as_str()
                .unwrap()
                .contains("steering angle sensor")
        );
        assert!(s["choices"].as_array().unwrap().len() > 1, "{id}");
    }
    let all = page(&app, FORD)["settings"].clone();
    let locked = all
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["open"] == false);
    let mut seen = 0;
    for s in locked {
        for c in s["choices"].as_array().unwrap() {
            let key = c["key"].as_str().unwrap();
            assert!(app.plan(FORD, s["id"].as_str().unwrap(), key).is_err());
            seen += 1;
        }
    }
    assert!(seen > 4, "{seen}");
}

#[test]
fn another_modules_refusal_is_told_in_plain_words_and_changes_nothing() {
    let dir = Folder::new("refusal");
    let app = app(&dir);
    connect(&app, FORD);
    app.fault(Fault::Refuse).unwrap();
    let (outcome, change) = write(&app, "digital-speed", "off");
    assert_eq!(outcome["ok"], false);
    assert_eq!(change["module"], "Instrument cluster");
    assert_eq!(change["status"], "unchanged");
    let detail = change["detail"].as_str().unwrap();
    for says in [
        "The Instrument cluster refused",
        "security unlock",
        "no key it takes",
        "old value",
    ] {
        assert!(detail.contains(says), "{detail}");
    }
    assert_eq!(setting(&app, "digital-speed")["current"], "on");
}

#[test]
fn a_setting_never_changed_on_the_real_truck_says_so() {
    let dir = Folder::new("untried");
    let (_, store) = run_plan(&dir.0);
    assert_eq!(store.changes()[0].status, Status::Verified);
    drop(store);
    let app = app(&dir);
    for connected in [false, true] {
        if connected {
            connect(&app, FORD);
        }
        assert_eq!(setting(&app, "bambi-mode")["untried"], false);
        assert_eq!(setting(&app, "tire-size")["untried"], true);
    }
    // What the simulated truck took says nothing about the real one.
    write(&app, "auto-stop-start", "on");
    assert_eq!(setting(&app, "auto-stop-start")["untried"], true);
    let all = page(&app, FORD)["settings"].clone();
    assert!(
        all.as_array()
            .unwrap()
            .iter()
            .all(|s| s["open"] == true || s["untried"] == false)
    );
}

/// Notes every line that goes to the adapter.
struct Spy(SimTransport, Arc<Mutex<Vec<String>>>);

impl Transport for Spy {
    fn write(&mut self, line: &Approved) -> std::io::Result<()> {
        lock(&self.1).push(line.text().to_string());
        self.0.write(line)
    }
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> std::io::Result<usize> {
        self.0.read(buf, timeout)
    }
    fn describe(&self) -> String {
        "spy".into()
    }
}

#[test]
fn nothing_is_asked_on_a_network_whose_speed_is_not_known() {
    let dir = Folder::new("silent");
    let (mut v, m, mut plan, grant) = planned(&dir.0, "bambi-mode", "off");
    let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
    // The cluster's network runs at 500000, which this profile does not give.
    let ms = v.profile.buses.iter_mut().find(|b| b.id == "ms").unwrap();
    ms.bauds = vec![125_000, 125_000];
    plan.request = 0x720;
    plan.did = 0xDE00;
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let spy = Spy(
        SimTransport::new(Arc::clone(&sim), Duration::ZERO),
        Arc::clone(&lines),
    );
    let (_, outcome) = run(&dir.0, &v, m, plan, grant, Box::new(spy));
    assert!(outcome.contains("did not answer"), "{outcome}");
    assert!(lock(&sim).writes.is_empty());
    let lines = lock(&lines);
    let listening = lines.iter().position(|l| l == "STP53").unwrap();
    let back = lines[listening..]
        .iter()
        .position(|l| l == "STP33")
        .unwrap();
    for l in &lines[listening..listening + back] {
        assert!(
            l.trim().is_empty() || l.starts_with("AT") || l.starts_with("ST"),
            "{l}"
        );
    }
}

#[test]
fn a_write_longer_than_a_frame_is_split_and_arrives_whole() {
    let dir = Folder::new("long");
    let (v, m, plan, grant) = planned(&dir.0, "bambi-mode", "off");
    let (did, new) = (plan.did, plan.new_data.clone());
    assert!(new.len() + 3 > 7, "longer than a frame");
    let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let behind = SimTransport::new(Arc::clone(&sim), Duration::ZERO);
    let spy = Spy(behind, Arc::clone(&lines));
    let (store, outcome) = run(&dir.0, &v, m, plan, grant, Box::new(spy));
    assert_eq!(store.changes()[0].status, Status::Verified, "{outcome}");
    assert_eq!(lock(&sim).writes, [(did, new)]);
    let lines = lock(&lines);
    let at = lines.iter().position(|l| l.starts_with("2E")).unwrap();
    assert_eq!(lines[at - 1], "STCSEGT1");
    assert_eq!(lines.iter().filter(|l| l.starts_with("2E")).count(), 1);
}

#[test]
fn a_write_the_module_wants_a_session_for_opens_it_first() {
    let dir = Folder::new("session");
    let (v, m, plan, grant) = planned(&dir.0, "bambi-mode", "off");
    let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let behind = SimTransport::new(Arc::clone(&sim), Duration::ZERO);
    let spy = Spy(behind, Arc::clone(&lines));
    let (store, outcome) = run(&dir.0, &v, m, plan, grant, Box::new(spy));
    assert_eq!(store.changes()[0].status, Status::Verified, "{outcome}");
    let lines = lock(&lines);
    let sent = |l: &str| lines.iter().filter(|s| *s == l).count();
    assert_eq!(sent("1003"), 1);
    let opened = lines.iter().position(|l| l == "1003").unwrap();
    assert_eq!(lines[opened + 1], "STCSEGT1");
    assert!(lines[opened + 2].starts_with("2E"));
}

#[test]
fn the_cluster_is_unlocked_before_a_write_to_it() {
    let dir = Folder::new("unlock");
    let (v, m, plan, grant) = planned(&dir.0, "digital-speed", "off");
    assert_eq!(plan.request, 0x720);
    let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let behind = SimTransport::new(Arc::clone(&sim), Duration::ZERO);
    let spy = Spy(behind, Arc::clone(&lines));
    let (store, outcome) = run(&dir.0, &v, m, plan, grant, Box::new(spy));
    assert_eq!(store.changes()[0].status, Status::Verified, "{outcome}");
    let lines = lock(&lines);
    let opened = lines.iter().position(|l| l == "1003").unwrap();
    assert_eq!(lines[opened + 1], "2703");
    assert!(lines[opened + 2].starts_with("2704"));
    assert_eq!(lines.iter().filter(|l| l.starts_with("27")).count(), 2);
}

#[test]
fn a_key_the_module_refuses_means_nothing_is_written_and_no_second_try() {
    let dir = Folder::new("wrong-key");
    let app = app(&dir);
    connect(&app, FORD);
    app.fault(Fault::WrongKey).unwrap();
    for says in ["did not take the unlock key", "not sent again"] {
        let plan = serde_json::to_value(app.plan(FORD, "digital-speed", "off").unwrap()).unwrap();
        app.write(plan["id"].as_str().unwrap()).unwrap();
        let c = until(&app, "the refusal", |c| {
            c["job"].is_null()
                && c["outcome"]["text"]
                    .as_str()
                    .is_some_and(|t| t.contains(says))
        });
        let text = c["outcome"]["text"].as_str().unwrap();
        assert!(text.starts_with("Nothing was written."), "{text}");
    }
    assert!(page(&app, FORD)["changes"].as_array().unwrap().is_empty());
}

#[test]
fn a_session_the_module_does_not_open_means_nothing_is_written() {
    let dir = Folder::new("no-session");
    let app = app(&dir);
    connect(&app, FORD);
    app.fault(Fault::NoSession).unwrap();
    let plan = serde_json::to_value(app.plan(FORD, "bambi-mode", "off").unwrap()).unwrap();
    app.write(plan["id"].as_str().unwrap()).unwrap();
    let c = until(&app, "the refusal", |c| {
        !c["outcome"].is_null() && c["job"].is_null()
    });
    let text = c["outcome"]["text"].as_str().unwrap();
    assert!(text.starts_with("Nothing was written."), "{text}");
    assert!(text.contains("conditions are not right"), "{text}");
    assert!(page(&app, FORD)["changes"].as_array().unwrap().is_empty());
}

/// The Ford and what its demo reads say.
fn ford(state: &Path) -> (Vehicle, Merged) {
    let (vehicles, _) = vt_dash::vehicle::load(&demo(), state).unwrap();
    let v = vehicles.into_iter().find(|v| v.id == FORD).unwrap();
    let mut m = Merged::new(&v.profile);
    for r in &v.reads {
        m.absorb(&r.snapshot);
    }
    (v, m)
}

/// The Ford, a plan to change one of its settings, and what the guard may let through for it.
fn planned(state: &Path, setting: &str, choice: &str) -> (Vehicle, Merged, Plan, WriteGrant) {
    let (v, m) = ford(state);
    let mut settings = vt_dash::f150::settings(&v, &m);
    permit(&mut settings, FORD, Connection::Vehicle);
    let s = settings.iter().find(|s| s.id == setting).unwrap();
    let plan = Plan::change_to(
        "p1".into(),
        "2026-04-01T00:00:00Z".into(),
        FORD,
        s,
        choice,
        &m,
    )
    .unwrap();
    let block = (plan.request, plan.did);
    let grant = grant(&settings, FORD, m.vin.as_deref(), block, Some(setting)).unwrap();
    (v, m, plan, grant)
}

fn run_plan(state: &Path) -> (Arc<Mutex<SimVehicle>>, Arc<Store>) {
    let (v, m, plan, grant) = planned(state, "bambi-mode", "off");
    let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
    let behind = SimTransport::new(Arc::clone(&sim), Duration::ZERO);
    (sim, run(state, &v, m, plan, grant, Box::new(behind)).0)
}

/// Connects through the transport, sends the plan and waits for its outcome.
fn run(
    state: &Path,
    v: &Vehicle,
    m: Merged,
    plan: Plan,
    grant: WriteGrant,
    transport: Box<dyn Transport + Send>,
) -> (Arc<Store>, String) {
    let store = Arc::new(Store::open(&state.join(FORD)).unwrap());
    let bench = Bench {
        profile: v.profile.clone(),
        merged: Arc::new(Mutex::new(m)),
        store: Arc::clone(&store),
        reads: None,
        read_list: Arc::default(),
        revision: Arc::default(),
        interval: Duration::from_millis(5),
        options: vt_probe::Options {
            listen: Duration::from_millis(60),
            ..Default::default()
        },
    };
    let session = Session::start(
        FORD,
        None,
        Box::new(move || Ok(transport as Box<dyn Transport>)),
        bench,
    );
    let start = Instant::now();
    let wait = |done: &dyn Fn() -> bool| {
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(6));
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait(&|| lock(&session.shared).phase == Phase::Live);
    session.send(Command::Write(Box::new(plan), grant)).unwrap();
    wait(&|| lock(&session.shared).outcome.is_some());
    let text = lock(&session.shared).outcome.clone().unwrap().text;
    // Its thread writes the voltage history, which a test may be about to change.
    session.close();
    wait(&|| session.ended());
    (store, text)
}

#[test]
fn a_line_cut_short_by_a_crash_does_not_spoil_the_next() {
    use std::io::Write;
    let dir = Folder::new("torn");
    let (_, store) = run_plan(&dir.0);
    let whole = store.changes();
    drop(store);
    let folder = dir.0.join(FORD);
    for file in ["changes.jsonl", "voltage.jsonl"] {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(folder.join(file))
            .unwrap();
        f.write_all("{\"id\":\"half ".as_bytes()).unwrap();
        f.write_all(&"°".as_bytes()[..1]).unwrap();
    }
    let store = Store::open(&folder).unwrap();
    assert_eq!(store.changes(), whole);
    let mut next = whole[0].clone();
    next.id = "next".into();
    store.record(&next).unwrap();
    let again = Store::open(&folder).unwrap();
    assert_eq!(again.changes().len(), whole.len() + 1);
}

/// The guard holds on its own: whatever a plan says, the adapter is sent only a change of the
/// digits the setting owns, on the truck with the right VIN.
#[test]
fn the_adapter_is_sent_only_the_open_digits() {
    let dir = Folder::new("guard");
    let (v, m) = ford(&dir.0);
    // Remote start and the steering column lock share a block; the lock is digit 6 of its line.
    let (_, _, own, open) = planned(&dir.0, "remote-start", "off");
    assert_eq!((own.request, own.did), (0x726, 0xDE15));
    let mut beside = own.clone();
    beside.new_data[7] ^= 0x01;
    let mut lock_alone = own.clone();
    lock_alone.new_data = own.old_data.clone();
    lock_alone.new_data[7] ^= 0x01;
    // The brakes, where no grant can be had.
    let mut brakes = own.clone();
    (brakes.request, brakes.did) = (0x760, 0xDE00);
    brakes.old_data = m.block(0x760, 0xDE00).unwrap().clone();
    brakes.new_data = brakes.old_data.clone();
    brakes.new_data[0] ^= 0x01;
    let mut other_truck = WriteGrant::new(FORD, "1FTEW1CP4GKF12346").unwrap();
    for digit in 0..20 {
        other_truck.open_digit(0x726, 0xDE15, digit, 0xF);
    }
    for (name, plan, grant, why) in [
        ("own", own.clone(), open.clone(), None),
        ("beside", beside, open.clone(), Some("locked part")),
        ("lock", lock_alone, open.clone(), Some("locked part")),
        ("brakes", brakes, open, Some("brakes")),
        ("other", own, other_truck, Some("right one")),
    ] {
        let sim = Arc::new(Mutex::new(SimVehicle::new(&v.profile, &m)));
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let behind = SimTransport::new(Arc::clone(&sim), Duration::ZERO);
        let spy = Spy(behind, Arc::clone(&lines));
        let (did, new) = (plan.did, plan.new_data.clone());
        let state = dir.0.join(name);
        let (store, outcome) = run(&state, &v, m.clone(), plan, grant, Box::new(spy));
        let writes = lock(&lines).iter().filter(|l| l.starts_with("2E")).count();
        if let Some(why) = why {
            assert!(outcome.contains(why), "{name}: {outcome}");
            assert!(lock(&sim).writes.is_empty() && writes == 0, "{name}");
        } else {
            assert_eq!(store.changes()[0].status, Status::Verified, "{outcome}");
            assert_eq!(lock(&sim).writes, [(did, new)]);
            assert_eq!(writes, 1);
        }
        assert!(!lock(&lines).iter().any(|l| l.starts_with("27")));
    }
}

#[test]
fn the_original_is_on_disk_and_the_record_survives_a_restart() {
    let dir = Folder::new("disk");
    let (sim, store) = run_plan(&dir.0);
    assert_eq!(lock(&sim).writes.len(), 1);
    let change = store.changes()[0].clone();
    assert_eq!(change.status, Status::Verified);
    let backup = dir.0.join(FORD).join(change.backup.as_ref().unwrap());
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(backup).unwrap()).unwrap();
    assert_eq!(saved["data_hex"], change.old_data.as_str());
    // A second start knows the change and shows the block as it was left.
    let journal = dir.0.join(FORD).join("changes.jsonl");
    let text = std::fs::read_to_string(&journal).unwrap();
    assert_eq!(text.lines().count(), 2, "before it went out, and after");
    let app = app(&dir);
    assert_eq!(page(&app, FORD)["changes"][0]["status"], "verified");
    assert_eq!(setting(&app, "bambi-mode")["current"], "off");
    // Stopped mid-write: the first record alone, and a second cut short.
    let first = text.lines().next().unwrap();
    std::fs::write(&journal, format!("{first}\n{{\"id\":")).unwrap();
    let reopened = Store::open(&dir.0.join(FORD)).unwrap();
    assert_eq!(reopened.changes()[0].status, Status::Unknown);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_api_answers_only_who_it_should() {
    let dir = Folder::new("web");
    let app = Arc::new(app(&dir));
    let serve = async |access: Access| {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let r = router(Arc::clone(&app), access);
        tokio::spawn(async move { axum::serve(l, r).await });
        at
    };
    let ask = |at: std::net::SocketAddr, line: &str, headers: &str, body: &str| -> String {
        let mut s = std::net::TcpStream::connect(at).unwrap();
        write!(
            s,
            "{line} HTTP/1.1\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    let status = |r: &str| r.split(' ').nth(1).unwrap().to_string();
    let here = serve(Access::ThisComputer).await;
    let page = ask(here, "GET /", "Host: localhost\r\n", "");
    assert_eq!(status(&page), "200");
    assert!(
        page.to_lowercase()
            .contains("content-security-policy: default-src 'self'")
    );
    let live = "GET /api/live";
    assert_eq!(
        status(&ask(here, live, "Host: 127.0.0.1:7320\r\n", "")),
        "200"
    );
    assert_eq!(
        status(&ask(here, live, "Host: elsewhere.example\r\n", "")),
        "403"
    );
    let end = "POST /api/disconnect";
    assert_eq!(status(&ask(here, end, "Host: localhost\r\n", "")), "403");
    assert_eq!(
        status(&ask(here, end, "Host: localhost\r\nX-VT-Dash: 1\r\n", "")),
        "200"
    );
    let bad = r#"{"vehicle":"ford-f150-2016","setting":"bambi-mode","choice":"off"}"#;
    let r = ask(
        here,
        "POST /api/plan",
        "Host: localhost\r\nX-VT-Dash: 1\r\n",
        bad,
    );
    assert_eq!(status(&r), "409");
    assert!(r.contains("Connect to the vehicle"), "says why: {r}");
    let wide = serve(Access::Key("0123456789abcdef".into())).await;
    assert_eq!(status(&ask(wide, live, "Host: phone\r\n", "")), "401");
    assert_eq!(
        status(&ask(
            wide,
            live,
            "Host: phone\r\nX-VT-Key: 0123456789abcdeF\r\n",
            ""
        )),
        "401"
    );
    assert_eq!(
        status(&ask(
            wide,
            live,
            "Host: phone\r\nX-VT-Key: 0123456789abcdef\r\n",
            ""
        )),
        "200"
    );
}
