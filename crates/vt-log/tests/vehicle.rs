//! A recording is attributed to the profile's vehicle only when the VIN read at its start is the
//! profile's: the speedometer check takes the profile's tire value only then.

use std::path::PathBuf;
use std::process::Command;

/// A recording of format version `version` holding `entries` between its start and end.
fn recording_v(case: &str, version: u32, entries: &[&str]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "vt-log-vehicle-{}-{case}.log.jsonl",
        std::process::id()
    ));
    let start = r#"{"utc_ms":1,"kind":"start","format":"vt-log","version":VERSION,"tool":"t","profile":"ford-f150-2016","transport":"replay:x","phone":null,"pids":["0D"],"replay":null}"#;
    let start = start.replace("VERSION", &version.to_string());
    let end = r#"{"utc_ms":9,"kind":"end","why":null}"#;
    let mut text = format!("{start}\n");
    for e in entries {
        text.push_str(e);
        text.push('\n');
    }
    text.push_str(end);
    text.push('\n');
    std::fs::write(&path, text).unwrap();
    path
}

/// A version 2 recording, the first with a vehicle entry.
fn recording(case: &str, entries: &[&str]) -> PathBuf {
    recording_v(case, 2, entries)
}

fn speedo(path: &PathBuf, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_vt-log"))
        .arg("speedo")
        .arg(path)
        .args(extra)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_profiles_tire_value_is_not_taken_for_a_vehicle_never_identified() {
    // A version 1 recording, made before the logger read the VIN.
    let text = speedo(&recording_v("unread", 1, &[]), &[]);
    assert!(!text.contains("set tire circumference 2703"), "{text}");
    // An explicit value is the user's own and is taken as given.
    let text = speedo(&recording("given", &[]), &["--tire-mm", "2703"]);
    assert!(text.contains("set tire circumference 2703"), "{text}");
}

#[test]
fn the_profiles_tire_value_is_taken_only_for_its_own_vehicle() {
    let read =
        |vin: &str| format!(r#"{{"utc_ms":2,"kind":"vehicle","outcome":"value","vin":"{vin}"}}"#);
    let own = read("1FTEW1CP4GKF12345");
    let text = speedo(&recording("own", &[&own]), &[]);
    assert!(text.contains("set tire circumference 2703"), "{text}");
    let other = read("2C4RDJAG2GR000000");
    let text = speedo(&recording("other", &[&other]), &[]);
    assert!(!text.contains("set tire circumference 2703"), "{text}");
    assert!(text.contains("2C4RDJAG2GR000000"), "{text}");
}

#[test]
fn a_version_1_recording_holding_a_vehicle_entry_reads_like_version_2() {
    // Builds 787a70a, aec858b and a001df5 wrote the vehicle entry under version 1.
    let own = r#"{"utc_ms":2,"kind":"vehicle","outcome":"value","vin":"1FTEW1CP4GKF12345"}"#;
    let text = speedo(&recording_v("v1-vehicle", 1, &[own]), &[]);
    assert!(text.contains("set tire circumference 2703"), "{text}");
}
