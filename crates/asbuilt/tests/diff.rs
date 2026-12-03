//! A read against the factory file: lines from the truck's factory file and its first full
//! read (2026-10-29), decoded against a small map built here.

use asbuilt::decode::Meaning;
use asbuilt::diff::{diff, parse_read_line};
use asbuilt::factory;
use asbuilt::model::{
    AsBuiltMap, Block, Field, FieldKind, Module, SheetInfo, SourceRef, Status, ValueMeaning,
};

const FILE: &str = concat!(
    "<AS_BUILT_DATA><VEHICLE><VIN>1FTEW1CP4GKF12345</VIN>",
    "<PCM_MODULE><DATA LABEL=\"PCM 3\"><CODE>FFFF</CODE><CODE>03FF</CODE><CODE>1F32</CODE></DATA></PCM_MODULE>",
    "<BCE_MODULE>",
    "<DATA LABEL=\"7D0-08-01\"><CODE>0000</CODE><CODE>0000</CODE><CODE>00E0</CODE></DATA>",
    "<DATA LABEL=\"726-12-01\"><CODE>014B</CODE><CODE>0933</CODE><CODE>561E</CODE></DATA>",
    "<DATA LABEL=\"726-12-02\"><CODE>82C3</CODE></DATA>",
    "<DATA LABEL=\"726-18-02\"><CODE>0101</CODE><CODE>0101</CODE><CODE>014C</CODE></DATA>",
    "</BCE_MODULE>",
    "<NODEID>726<F113>GU5T-14B476-CAJ</F113></NODEID>",
    "</VEHICLE></AS_BUILT_DATA>"
);

fn field(row: u32, mask: &str, nibbles: &[u8], name: &str, values: &[(&str, &str)]) -> Field {
    Field {
        kind: FieldKind::Defined,
        mask: mask.into(),
        nibbles: nibbles.to_vec(),
        name: Some(name.into()),
        section: None,
        values: values
            .iter()
            .map(|(v, m)| ValueMeaning {
                value: (*v).into(),
                meaning: (*m).into(),
                row: None,
            })
            .collect(),
        notes: Vec::new(),
        source: SourceRef {
            sheet: "BCM (BdyCM)-old".into(),
            row,
        },
        years: None,
        variant: None,
        highlight: None,
        status: Status::Current,
        conflicts: Vec::new(),
    }
}

fn map() -> AsBuiltMap {
    let block = |a: &str, fields| Block {
        address: a.into(),
        fields,
    };
    AsBuiltMap {
        vehicle: String::new(),
        source_file: String::new(),
        sheets: vec![SheetInfo {
            name: "BCM (BdyCM)-old".into(),
            layout: None,
            status: Status::Current,
            superseded_by: None,
            years: None,
            variant: None,
            notes: Vec::new(),
            rows: 0,
            rows_parsed: 0,
            rows_unparsed: 0,
        }],
        modules: vec![Module {
            name: "BCM".into(),
            prefix: "726".into(),
            title: String::new(),
            blocks: vec![
                block(
                    "726-12-01",
                    vec![
                        field(
                            56,
                            "x*** xxxx xxxx",
                            &[1, 2, 3],
                            "Axle Ratio",
                            &[("14B", "3.31")],
                        ),
                        field(
                            57,
                            "xxxx **** xxxx",
                            &[4, 5, 6, 7],
                            "Tire Circumference",
                            &[],
                        ),
                    ],
                ),
                block(
                    "726-18-02",
                    vec![field(
                        123,
                        "xxxx xxxx x*xx",
                        &[9],
                        "OneTwo Stage Unlock",
                        &[("0", "one stage"), ("1", "two stage")],
                    )],
                ),
            ],
        }],
        recipes: Vec::new(),
        procedures: Vec::new(),
        examples: Vec::new(),
        tire_sizes: Vec::new(),
        tables: Vec::new(),
        unparsed: Vec::new(),
    }
}

fn read(lines: &[&str]) -> Vec<factory::Line> {
    lines
        .iter()
        .map(|l| parse_read_line(l).expect("read line"))
        .collect()
}

#[test]
fn changed_fields_carry_both_meanings_and_one_sided_lines_are_listed() {
    let f = factory::parse(FILE).expect("parse");
    let m = map();
    let r = read(&[
        "726-12-01 014B 0A8F 567B",
        "726-12-02 82C3",
        "726-18-02 0101 0101 004B",
        "727-01-01 1809 1A08 0073",
    ]);
    let d = diff(&m, &f, &r);
    assert_eq!(d.same, 1);
    assert_eq!(d.only_in_factory, vec!["7D0-08-01"]);
    assert_eq!(d.only_in_read, vec!["727-01-01"]);
    assert!(d.bad_checksums.is_empty());

    let labels: Vec<&str> = d.changed.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, vec!["726-12-01", "726-18-02"]);
    let tire = &d.changed[0];
    assert_eq!(
        (tire.factory.as_str(), tire.read.as_str()),
        ("014B093356", "014B0A8F56")
    );
    // The axle digits are unchanged, so only the tire field is listed.
    assert_eq!(tire.fields.len(), 1);
    assert_eq!(tire.fields[0].name, "Tire Circumference");
    assert_eq!(tire.fields[0].factory_digits.as_deref(), Some("0933"));
    assert_eq!(tire.fields[0].read_digits.as_deref(), Some("0A8F"));

    let unlock = &d.changed[1].fields[0];
    assert_eq!(unlock.factory_meaning, Meaning::Listed("two stage".into()));
    assert_eq!(unlock.read_meaning, Meaning::Listed("one stage".into()));
    assert_eq!(unlock.source, "BCM (BdyCM)-old r123");
}

#[test]
fn a_matching_read_has_no_changes_and_bad_checksums_are_named() {
    let f = factory::parse(FILE).expect("parse");
    let r = read(&[
        "7D0-08-01 0000 0000 00E0",
        "726-12-01 014B 0933 561E",
        "726-12-02 82C4",
        "726-18-02 0101 0101 014C",
    ]);
    let d = diff(&map(), &f, &r);
    assert_eq!(d.same, 4);
    assert!(d.changed.is_empty() && d.only_in_factory.is_empty() && d.only_in_read.is_empty());
    assert_eq!(d.bad_checksums, vec!["726-12-02"]);
}

/// Runs asbuilt-diff on a snapshot holding the factory file's four lines, the given PCM VIN read
/// and one module F190 answer per entry of `modules`; returns the exit code and stderr.
fn diff_tool(vin: Option<&str>, modules: &[&str], case: &str) -> (Option<i32>, String) {
    diff_tool_with(Some(&map()), vin, modules, case)
}

/// As `diff_tool`, with the map file written only when `map` is given.
fn diff_tool_with(
    map: Option<&AsBuiltMap>,
    vin: Option<&str>,
    modules: &[&str],
    case: &str,
) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("asbuilt-diff-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ab = dir.join("factory.ab");
    let map_path = dir.join("map.json");
    let snap = dir.join("snapshot.json");
    std::fs::write(&ab, FILE).unwrap();
    if let Some(map) = map {
        std::fs::write(&map_path, serde_json::to_string(map).unwrap()).unwrap();
    }
    let vin = match vin {
        Some(v) => serde_json::json!({"outcome": "positive", "value_text": v}),
        None => serde_json::json!({"outcome": "no-data"}),
    };
    let lines = [
        "7D0-08-01 0000 0000 00E0",
        "726-12-01 014B 0933 561E",
        "726-12-02 82C3",
        "726-18-02 0101 0101 014C",
    ];
    let snapshot = serde_json::json!({
        "format": "vt-probe-snapshot",
        "vin": vin,
        // One module per F190 answer, each with its own response ID, then the as-built lines.
        "modules": modules
            .iter()
            .enumerate()
            .map(|(i, v)| serde_json::json!({
                "response_id": format!("7{:02X}", 0x20 + i),
                "identification": [{"did": "F190", "outcome": "positive", "value_text": v}],
                "as_built": [],
            }))
            .chain([serde_json::json!({
                "response_id": "7E8",
                "identification": [{"did": "F190", "outcome": "negative", "nrc": "31"}],
                "as_built": [{"lines": lines}],
            })])
            .collect::<Vec<_>>(),
    });
    std::fs::write(&snap, snapshot.to_string()).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_asbuilt-diff"))
        .args([&snap, &ab, &map_path])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_read_is_compared_only_with_the_factory_file_of_its_own_vin() {
    const OURS: &str = "1FTEW1CP4GKF12345";
    const OTHER: &str = "2C4RDJAG2GR000000";
    assert_eq!(diff_tool(Some(OURS), &[], "same").0, Some(0));
    let (code, err) = diff_tool(Some(OTHER), &[], "other");
    assert_eq!(code, Some(2), "another vehicle's read: {err}");
    assert!(err.contains(OTHER) && err.contains(OURS), "{err}");
    let (code, err) = diff_tool(None, &[], "unread");
    assert_eq!(code, Some(2), "a read with no VIN: {err}");
    // A PCM silent at the read (as on the F-150's fourth read) leaves the modules' F190.
    assert_eq!(diff_tool(None, &[OURS, OURS], "modules").0, Some(0));
    assert_eq!(diff_tool(None, &[OTHER], "modules-other").0, Some(2));
    // One module alone could be a used one from another truck.
    assert_eq!(diff_tool(None, &[OURS], "one-module").0, Some(2));
    assert_eq!(diff_tool(None, &[OURS, OTHER], "disagree").0, Some(2));
    // A module from another truck keeps that truck's VIN; any disagreement names no vehicle.
    assert_eq!(diff_tool(Some(OURS), &[OTHER], "donor").0, Some(2));
    // Nor can two modules outvote a PCM naming another vehicle.
    assert_eq!(diff_tool(Some(OTHER), &[OURS, OURS], "outvoted").0, Some(2));
    // A blank module is no vote; a VIN in small letters is the same VIN.
    assert_eq!(
        diff_tool(None, &[OURS, "00000000000000000", OURS], "blank").0,
        Some(0)
    );
    assert_eq!(
        diff_tool(Some("1ftew1cp4gkf12345"), &[], "small").0,
        Some(0)
    );
}

#[test]
fn without_a_map_the_tool_still_compares_and_says_why_fields_are_unnamed() {
    let (code, err) = diff_tool_with(None, Some("1FTEW1CP4GKF12345"), &[], "no-map");
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains("no as-built map"), "{err}");
}

#[test]
fn an_unreadable_map_is_an_error_and_a_missing_one_is_none() {
    let dir = std::env::temp_dir().join(format!("asbuilt-load-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("map.json");
    assert_eq!(asbuilt::model::load(&path), Ok(None));
    std::fs::write(&path, "{").unwrap();
    assert!(asbuilt::model::load(&path).is_err());
    std::fs::write(&path, serde_json::to_string(&map()).unwrap()).unwrap();
    assert_eq!(asbuilt::model::load(&path), Ok(Some(map())));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_diff_against_the_empty_map_names_no_fields() {
    let f = factory::parse(FILE).expect("parse");
    let r = read(&["726-12-01 014B 0A8F 567B"]);
    let d = diff(&AsBuiltMap::default(), &f, &r);
    assert_eq!(d.changed.len(), 1);
    assert!(d.changed[0].fields.is_empty());
}
