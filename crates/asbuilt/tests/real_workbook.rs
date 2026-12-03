//! Reads the real spreadsheet, which stays out of git (decision 9), and checks hand-verified
//! rows end to end through calamine and the style reader.
//! Run with `cargo nextest run --run-ignored all` where data/source holds the file.

use std::path::PathBuf;

use asbuilt::build::build;
use asbuilt::model::{AsBuiltMap, Field, Highlight};
use asbuilt::workbook;

fn load() -> AsBuiltMap {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/source/FORScan2015-2020F150s-Livnitup.xlsx");
    let grids =
        workbook::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    build(&grids, "FORScan2015-2020F150s-Livnitup.xlsx")
}

fn field<'a>(m: &'a AsBuiltMap, sheet: &str, row: u32) -> &'a Field {
    m.modules
        .iter()
        .flat_map(|md| &md.blocks)
        .flat_map(|b| &b.fields)
        .find(|f| f.source.sheet == sheet && f.source.row == row)
        .unwrap_or_else(|| panic!("no field from {sheet} row {row}"))
}

#[test]
#[ignore = "needs data/source/FORScan2015-2020F150s-Livnitup.xlsx, which is not in git"]
fn real_workbook_rows() {
    let m = load();
    assert_eq!(m.sheets.len(), 55);
    let rows: usize = m.sheets.iter().map(|s| s.rows).sum();
    let placed: usize = m
        .sheets
        .iter()
        .map(|s| s.rows_parsed + s.rows_unparsed)
        .sum();
    assert_eq!(rows, placed);

    let bcm = field(&m, "BCM (JU5T)", 3);
    assert_eq!(bcm.mask, "x*xx xxxx xxxx");
    assert_eq!(bcm.name.as_deref(), Some("Alarm Sound Cfg"));
    assert_eq!(bcm.values.len(), 3);
    assert_eq!(bcm.values[2].meaning, "Vehicle Horn Security Horn");

    let tire = field(&m, "BCM (JU5T)", 67);
    assert_eq!(tire.name.as_deref(), Some("Tire Circumference (hex)"));
    assert_eq!(tire.nibbles, vec![4, 5, 6, 7]);

    // Row 57 writes the value as ABCD; row 58 says to replace it with the calculated value.
    let old = field(&m, "BCM (BdyCM)-old", 57);
    assert_eq!(old.nibbles, vec![4, 5, 6, 7]);
    assert!(old.values.is_empty());

    // The DSM sheet holds only whole-block values, which still name its blocks.
    let dsm = m.modules.iter().find(|md| md.prefix == "744").expect("DSM");
    assert_eq!(dsm.blocks.len(), 12);

    let red = field(&m, "IPC", 158);
    assert_eq!(red.highlight, Some(Highlight::RedText));
    let yellow = field(&m, "SCME", 15);
    assert_eq!(yellow.highlight, Some(Highlight::YellowFill));

    let bvni = field(&m, "BVNI BAPI", 2);
    assert!(
        bvni.values
            .iter()
            .any(|v| v.value == "11" && v.meaning == "Ford F450")
    );

    let t = m
        .tire_sizes
        .iter()
        .find(|t| t.source.row == 4)
        .expect("tire row 4");
    assert_eq!(t.change.value.as_deref(), Some("0A7F"));
}
