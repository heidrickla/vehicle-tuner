//! Lines restated verbatim from a 2016 F-150's factory file, with
//! checksums worked by hand, and decoding checked against small maps built here.

use asbuilt::decode::{Meaning, SYNC3_BLOCK_BYTES, decode, meaning_of};
use asbuilt::factory::{self, LineId};
use asbuilt::model::{
    AsBuiltMap, Block, Field, FieldKind, Module, SheetInfo, SourceRef, Status, ValueMeaning,
    YearRange,
};

const FILE: &str = concat!(
    "<AS_BUILT_DATA><VEHICLE><VIN>1FTEW1CP4GKF12345</VIN>",
    "<VEHICLE_DATA><DATA LABEL=\"\"><CODE>3AFF</CODE><CODE>FFFF</CODE><CODE>FF36</CODE></DATA></VEHICLE_DATA>",
    "<PCM_MODULE><DATA LABEL=\"PCM 3\"><CODE>FFFF</CODE><CODE>03FF</CODE><CODE>1F32</CODE></DATA></PCM_MODULE>",
    "<BCE_MODULE>",
    "<DATA LABEL=\"7D0-02-03\"><CODE>0005</CODE><CODE>E1</CODE><CODE /></DATA>",
    "<DATA LABEL=\"716-10-01\"><CODE>F01E</CODE><CODE /><CODE /></DATA>",
    "<DATA LABEL=\"726-12-01\"><CODE>014B</CODE><CODE>0933</CODE><CODE>561E</CODE></DATA>",
    "<DATA LABEL=\"726-12-02\"><CODE>82C3</CODE></DATA>",
    "</BCE_MODULE>",
    "<NODEID>726<F113>GU5T-14B476-CAJ</F113><F188>GU5T-14C184-AAJ</F188><F18C>0</F18C></NODEID>",
    "<ERROR><ERRORCODE>614</ERRORCODE><ERRORMSG>CCC DATA NOT FOUND</ERRORMSG></ERROR>",
    "</VEHICLE></AS_BUILT_DATA>"
);

#[test]
fn parses_lines_nodes_and_errors() {
    let f = factory::parse(FILE).expect("parse");
    assert_eq!(f.vin, "1FTEW1CP4GKF12345");
    assert_eq!(f.model_year(), Some(2016));
    assert_eq!(f.lines.len(), 6);
    assert_eq!(f.lines[0].id, LineId::Vehicle);
    assert_eq!(f.lines[1].id, LineId::Pcm(3));

    let bcm = f.line("726-12-01").expect("726-12-01");
    assert_eq!(
        bcm.id,
        LineId::Module {
            module: 0x726,
            block: 0x12,
            line: 0x01
        }
    );
    assert_eq!(bcm.data, vec![0x01, 0x4B, 0x09, 0x33, 0x56]);
    assert_eq!(bcm.checksum, 0x1E);
    assert_eq!(bcm.digits(), "014B093356");
    assert_eq!(bcm.module().as_deref(), Some("726"));

    // Two data bytes and the checksum, with the empty third CODE kept as written.
    let apim = f.line("7D0-02-03").expect("7D0-02-03");
    assert_eq!(apim.codes, vec!["0005", "E1", ""]);
    assert_eq!(apim.data, vec![0x00, 0x05]);
    assert_eq!(apim.checksum, 0xE1);

    let node = f.node("726").expect("node 726");
    assert_eq!(node.did("F113"), Some("GU5T-14B476-CAJ"));
    assert_eq!(node.dids.len(), 3);
    assert_eq!(f.errors[0].code, "614");
    assert_eq!(f.errors[0].message, "CCC DATA NOT FOUND");
}

#[test]
fn checksums_worked_by_hand() {
    let f = factory::parse(FILE).expect("parse");
    // 726-12-01: 07 + 26 + 12 + 01 + (01 + 4B + 09 + 33 + 56) = 0x11E, low byte 1E.
    // 716-10-01: 07 + 16 + 10 + 01 + F0 = 0x11E; reading block 10 as decimal (0A) gives 18.
    // 7D0-02-03: 07 + D0 + 02 + 03 + 00 + 05 = 0xE1.
    // PCM 3: 0x10 + 3 + (FF + FF + 03 + FF + 1F) = 0x332; vehicle data: 3A + 4 x FF = 0x436.
    let expected = [
        ("", 0x36),
        ("PCM 3", 0x32),
        ("7D0-02-03", 0xE1),
        ("716-10-01", 0x1E),
        ("726-12-01", 0x1E),
        ("726-12-02", 0xC3),
    ];
    for (label, sum) in expected {
        let l = f.line(label).expect(label);
        assert_eq!(l.expected_checksum(), sum, "line {label:?}");
        assert!(l.checksum_ok(), "line {label:?}");
    }
}

#[test]
fn checksum_fails_on_a_corrupted_byte() {
    let corrupted = FILE.replace("<CODE>0933</CODE>", "<CODE>0934</CODE>");
    let f = factory::parse(&corrupted).expect("parse");
    let l = f.line("726-12-01").expect("726-12-01");
    assert_eq!(l.checksum, 0x1E);
    assert_eq!(l.expected_checksum(), 0x1F);
    assert!(!l.checksum_ok());
    let others = f.lines.iter().filter(|l| l.label != "726-12-01");
    assert!(others.into_iter().all(|l| l.checksum_ok()));
}

#[test]
fn rejects_a_line_that_is_not_whole_bytes() {
    let bad = FILE.replace("<CODE>82C3</CODE>", "<CODE>82C</CODE>");
    assert!(factory::parse(&bad).is_err());
}

fn v(value: &str, meaning: &str) -> ValueMeaning {
    ValueMeaning {
        value: value.into(),
        meaning: meaning.into(),
        row: None,
    }
}

fn field(sheet: &str, row: u32, mask: &str, nibbles: &[u8], name: Option<&str>) -> Field {
    Field {
        kind: FieldKind::Defined,
        mask: mask.into(),
        nibbles: nibbles.to_vec(),
        name: name.map(str::to_string),
        section: None,
        values: Vec::new(),
        notes: Vec::new(),
        source: SourceRef {
            sheet: sheet.into(),
            row,
        },
        years: None,
        variant: None,
        highlight: None,
        status: Status::Current,
        conflicts: Vec::new(),
    }
}

fn sheet(name: &str, status: Status, years: Option<YearRange>) -> SheetInfo {
    SheetInfo {
        name: name.into(),
        layout: None,
        status,
        superseded_by: None,
        years,
        variant: None,
        notes: Vec::new(),
        rows: 0,
        rows_parsed: 0,
        rows_unparsed: 0,
    }
}

fn map(sheets: Vec<SheetInfo>, modules: Vec<Module>) -> AsBuiltMap {
    AsBuiltMap {
        vehicle: String::new(),
        source_file: String::new(),
        sheets,
        modules,
        recipes: Vec::new(),
        procedures: Vec::new(),
        examples: Vec::new(),
        tire_sizes: Vec::new(),
        tables: Vec::new(),
        unparsed: Vec::new(),
    }
}

fn module(name: &str, prefix: &str, blocks: Vec<(&str, Vec<Field>)>) -> Module {
    Module {
        name: name.into(),
        prefix: prefix.into(),
        title: String::new(),
        blocks: blocks
            .into_iter()
            .map(|(a, fields)| Block {
                address: a.into(),
                fields,
            })
            .collect(),
    }
}

#[test]
fn meanings_match_by_number_range_and_formula() {
    // BCM (BdyCM)-old r56 lists the axle ratio by three digits.
    let mut axle = field("BCM (BdyCM)-old", 56, "x*** xxxx xxxx", &[1, 2, 3], None);
    axle.values = vec![v("13B", "3.15"), v("14B", "3.31")];
    assert_eq!(meaning_of(&axle, "14B"), Meaning::Listed("3.31".into()));
    assert_eq!(meaning_of(&axle, "163"), Meaning::NotListed { listed: 2 });

    // A one-digit sheet value matches a two-digit field holding the same number.
    let mut drive = field("x", 1, "xxxx xx** xx--", &[6, 7], None);
    drive.values = vec![v("1", "RWD"), v("06-FF", "Reserved")];
    assert_eq!(meaning_of(&drive, "01"), Meaning::Listed("RWD".into()));
    assert_eq!(meaning_of(&drive, "2A"), Meaning::Listed("Reserved".into()));

    // APIM Sync 3 r764: one byte + 100 in cm; 0x88 is 136, so 236 cm.
    let mut tire = field("APIM Sync 3", 764, "xxxx xx** xx--", &[6, 7], None);
    tire.notes = vec!["HEX=DECx1+100=Value (cm) x0.393701=Value (in)".into()];
    assert_eq!(
        meaning_of(&tire, "88"),
        Meaning::Formula {
            formula: "HEX=DECx1+100=Value (cm)".into(),
            value: "236 cm".into()
        }
    );

    let plain = field("x", 1, "xxxx **** xxxx", &[4, 5, 6, 7], None);
    assert_eq!(meaning_of(&plain, "0933"), Meaning::NoValues);
}

#[test]
fn bcm_sheet_follows_the_part_number_and_numbers_continue_across_lines() {
    let mut axle = field(
        "BCM (BdyCM)-old",
        56,
        "x*** xxxx xxxx",
        &[1, 2, 3],
        Some("Axle Ratio"),
    );
    axle.values = vec![v("14B", "3.31")];
    let mut head = field(
        "BCM (BdyCM)-old",
        62,
        "xxxx xxxx **xx",
        &[8, 9],
        Some("Number"),
    );
    head.notes = vec!["HEX=DECx1+0=Value (n)".into()];
    let tail = field("BCM (BdyCM)-old", 63, "**xx", &[0, 1], Some("Number cont."));
    let new = field(
        "BCM (JU5T)",
        66,
        "**** xxxx xxxx",
        &[0, 1, 2, 3],
        Some("Axle Ratio (hex)"),
    );
    // A field whose own row years exclude 2016 is left out.
    let mut late = field("BCM (BdyCM)-old", 70, "xxxx **** xxxx", &[4, 5, 6, 7], None);
    late.years = Some(YearRange {
        from: 2018,
        to: Some(2019),
    });
    let m = map(
        vec![
            sheet("BCM (JU5T)", Status::Current, None),
            sheet("BCM (BdyCM)-old", Status::Superseded, None),
        ],
        vec![module(
            "BCM",
            "726",
            vec![
                ("726-12-01", vec![axle, head, new, late]),
                ("726-12-02", vec![tail]),
            ],
        )],
    );
    let f = factory::parse(FILE).expect("parse");
    let d = decode(&m, &f);
    let bcm = d.choices.iter().find(|c| c.module == "726").expect("726");
    assert_eq!(bcm.sheets, vec!["BCM (BdyCM)-old"]);
    assert_eq!(d.excluded_by_row_years, 1);

    let of = |row: u32| {
        d.fields
            .iter()
            .find(|x| x.field.source.row == row)
            .unwrap_or_else(|| panic!("row {row}"))
    };
    assert_eq!(of(56).digits.as_deref(), Some("14B"));
    assert_eq!(of(56).meaning, Meaning::Listed("3.31".into()));
    // 726-12-01 digits 8-9 are 56 and 726-12-02's first byte is 82: 0x5682 is 22146.
    assert_eq!(of(62).digits.as_deref(), Some("5682"));
    assert_eq!(
        of(62).meaning,
        Meaning::Formula {
            formula: "HEX=DECx1+0=Value (n)".into(),
            value: "22146 n".into()
        }
    );
    assert_eq!(
        of(63).meaning,
        Meaning::Continuation {
            of: "726-12-01 Number".into()
        }
    );
    assert!(
        d.fields
            .iter()
            .all(|x| x.field.source.sheet != "BCM (JU5T)")
    );
    // 716 is not in this map, so its line is listed as uncovered, as are the PCM and vehicle lines.
    let labels: Vec<&str> = d.uncovered.iter().map(|u| u.label.as_str()).collect();
    assert_eq!(labels, vec!["", "PCM 3", "7D0-02-03", "716-10-01"]);

    let ju5t = FILE.replace("GU5T-14B476-CAJ", "JU5T-14B476-AAA");
    let d = decode(&m, &factory::parse(&ju5t).expect("parse"));
    let bcm = d.choices.iter().find(|c| c.module == "726").expect("726");
    assert_eq!(bcm.sheets, vec!["BCM (JU5T)"]);
}

#[test]
fn apim_sheet_follows_the_sync3_block_lengths() {
    let f3 = field("APIM Sync 3", 1, "xxxx", &[0], None);
    let f2 = field("APIM Sync 2", 1, "xxxx", &[0], None);
    let m = map(
        vec![
            sheet("APIM Sync 2", Status::Current, None),
            sheet("APIM Sync 3", Status::Current, None),
        ],
        vec![module("APIM", "7D0", vec![("7D0-02-03", vec![f2, f3])])],
    );
    // Block 2 of a SYNC 3 APIM is 12 bytes: two full lines and 7D0-02-03's two bytes.
    assert_eq!(SYNC3_BLOCK_BYTES[1], 12);
    let full = FILE.replace(
        "<DATA LABEL=\"7D0-02-03\">",
        concat!(
            "<DATA LABEL=\"7D0-02-01\"><CODE>5553</CODE><CODE>0103</CODE><CODE>C046</CODE></DATA>",
            "<DATA LABEL=\"7D0-02-02\"><CODE>0240</CODE><CODE>8000</CODE><CODE>009D</CODE></DATA>",
            "<DATA LABEL=\"7D0-02-03\">"
        ),
    );
    let d = decode(&m, &factory::parse(&full).expect("parse"));
    let apim = d.choices.iter().find(|c| c.module == "7D0").expect("7D0");
    assert_eq!(apim.sheets, vec!["APIM Sync 3"]);

    // With only the two-byte line, block 2 is 2 bytes and no sheet is chosen.
    let d = decode(&m, &factory::parse(FILE).expect("parse"));
    let apim = d.choices.iter().find(|c| c.module == "7D0").expect("7D0");
    assert!(apim.sheets.is_empty());
}
