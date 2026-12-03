//! Reads the truck's factory as-built file, which stays out of git, against the map in
//! data/source, and checks hand-verified lines and decodes end to end.
//! Run with `cargo nextest run --run-ignored all` where data/source holds the file.

use std::path::PathBuf;

use asbuilt::decode::{Decoded, Decoding, Meaning, decode};
use asbuilt::factory::{self, FactoryFile};
use asbuilt::model::AsBuiltMap;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load() -> (FactoryFile, AsBuiltMap) {
    let ab = root().join("data/source/factory.ab");
    let text = std::fs::read_to_string(&ab)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", ab.display()));
    let file = factory::parse(&text).expect("parse");
    let json = std::fs::read_to_string(root().join(asbuilt::model::DEFAULT_MAP)).expect("map json");
    (file, serde_json::from_str(&json).expect("map"))
}

fn at<'a>(d: &'a Decoding, sheet: &str, row: u32) -> &'a Decoded<'a> {
    d.fields
        .iter()
        .find(|f| f.field.source.sheet == sheet && f.field.source.row == row)
        .unwrap_or_else(|| panic!("no decoded field from {sheet} row {row}"))
}

#[test]
#[ignore = "needs data/source/factory.ab and the map built into data/source, which are not in git"]
fn real_factory_file() {
    let (file, map) = load();
    assert_eq!(file.vin.len(), 17, "{}", file.vin);
    assert_eq!(file.lines.len(), 310);
    assert!(file.lines.iter().all(|l| l.checksum_ok()));
    assert_eq!(file.nodes.len(), 19);
    assert!(file.node("7E1").is_none());
    assert_eq!(
        file.node("7D0").and_then(|n| n.did("F113")),
        Some("HP5T-14G371-BAG")
    );
    let bcm = file.line("726-12-01").expect("726-12-01");
    assert_eq!(bcm.codes, vec!["014B", "0933", "561E"]);

    let d = decode(&map, &file);
    let sheets = |m: &str| {
        d.choices
            .iter()
            .find(|c| c.module == m)
            .map(|c| c.sheets.clone())
            .unwrap_or_default()
    };
    assert_eq!(sheets("726"), vec!["BCM (BdyCM)-old"]);
    assert_eq!(sheets("7D0"), vec!["APIM Sync 3"]);
    assert_eq!(sheets("760"), vec!["ABS (2015-2017)"]);
    assert_eq!(sheets("727"), vec!["ACM 2015-17"]);

    let axle = at(&d, "BCM (BdyCM)-old", 56);
    assert_eq!(axle.digits.as_deref(), Some("14B"));
    assert_eq!(axle.meaning, Meaning::Listed("3.31".into()));
    assert_eq!(
        at(&d, "BCM (BdyCM)-old", 57).digits.as_deref(),
        Some("0933")
    );

    // 760-02-01 is 3111 1100 01BE: digit 4 is the tire class, digit 9 the driveline.
    assert_eq!(
        at(&d, "ABS (2015-2017)", 9).meaning,
        Meaning::Listed("17/18".into())
    );
    let driveline = at(&d, "ABS (2015-2017)", 14);
    assert!(matches!(&driveline.meaning, Meaning::Listed(m) if m.starts_with("4x2")));
    assert_eq!(
        at(&d, "APIM Sync 3", 662).meaning,
        Meaning::Listed("RWD".into())
    );

    // 7D0-05-01 ends in 38 and 7D0-05-02 begins A4: 0x38A4 x 0.01 = 145 in.
    let wb = at(&d, "APIM Sync 3", 727);
    assert_eq!(wb.digits.as_deref(), Some("38A4"));
    assert!(matches!(&wb.meaning, Meaning::Formula { value, .. } if value == "145 in"));

    assert!(d.uncovered.iter().any(|u| u.label == "716-01-01"));
    assert!(d.uncovered.iter().any(|u| u.label == "PCM 1"));
}
