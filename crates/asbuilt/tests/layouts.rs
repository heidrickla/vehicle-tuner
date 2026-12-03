//! Rows restated verbatim from the spreadsheet (column index, text), one test per layout,
//! asserting the parsed result field by field. The expected values were checked by hand
//! against the sheet.

use asbuilt::build::build;
use asbuilt::grid::{Grid, Row};
use asbuilt::model::{
    AsBuiltMap, Field, FieldChange, FieldKind, Highlight, Status, ValueMeaning, YearRange,
};

fn map(sheet: &str, rows: Vec<Row>) -> AsBuiltMap {
    build(&[Grid::new(sheet, rows)], "test.xlsx")
}

fn row(n: u32, cells: &[(u16, &str)]) -> Row {
    Row::from_texts(n, cells)
}

fn v(value: &str, meaning: &str) -> ValueMeaning {
    ValueMeaning {
        value: value.into(),
        meaning: meaning.into(),
        row: None,
    }
}

fn fields_of<'a>(m: &'a AsBuiltMap, address: &str) -> Vec<&'a Field> {
    m.modules
        .iter()
        .flat_map(|md| &md.blocks)
        .filter(|b| b.address == address)
        .flat_map(|b| &b.fields)
        .collect()
}

fn all_rows_parsed(m: &AsBuiltMap) {
    assert!(m.unparsed.is_empty(), "unparsed: {:?}", m.unparsed);
    for s in &m.sheets {
        assert_eq!(s.rows, s.rows_parsed, "sheet {}", s.name);
    }
}

#[test]
fn field_table_inline_values_bcm() {
    let m = map(
        "BCM (JU5T)",
        vec![
            row(
                1,
                &[
                    (0, "Address"),
                    (1, "Byte Values"),
                    (
                        4,
                        "Body Control Module BCM 726-XX-XX (JU5T-AA*, BA*, CA*, DA*, EA*, FA, GA*, GG*, HA*)",
                    ),
                    (6, "Notes"),
                ],
            ),
            row(2, &[(4, "Alarms")]),
            row(
                3,
                &[
                    (0, "726-01-01"),
                    (1, "x*xx"),
                    (2, "xxxx"),
                    (3, "xxxx"),
                    (4, "Alarm Sound Cfg"),
                    (
                        5,
                        "0=Vehicle Horn, 1=Vehicle Horn BBS, 2=Vehicle Horn Security Horn",
                    ),
                ],
            ),
            row(
                4,
                &[
                    (0, "726-01-01"),
                    (1, "xxx*"),
                    (2, "xxxx"),
                    (3, "xxxx"),
                    (4, "Crash Enable Cfg"),
                    (5, "0=Disabled, 1=Enabled"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let module = &m.modules[0];
    assert_eq!(
        (module.name.as_str(), module.prefix.as_str()),
        ("BCM", "726")
    );
    let f = fields_of(&m, "726-01-01");
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].kind, FieldKind::Defined);
    assert_eq!(f[0].mask, "x*xx xxxx xxxx");
    assert_eq!(f[0].nibbles, vec![1]);
    assert_eq!(f[0].name.as_deref(), Some("Alarm Sound Cfg"));
    assert_eq!(
        f[0].values,
        vec![
            v("0", "Vehicle Horn"),
            v("1", "Vehicle Horn BBS"),
            v("2", "Vehicle Horn Security Horn")
        ]
    );
    assert_eq!(f[0].source.row, 3);
    assert_eq!(f[0].status, Status::Current);
    assert_eq!(f[0].variant.as_deref(), Some("JU5T BCM"));
    assert_eq!(f[1].nibbles, vec![3]);
    assert_eq!(f[1].values, vec![v("0", "Disabled"), v("1", "Enabled")]);
    // The header row and the heading above the first field are sheet notes.
    let notes: Vec<u32> = m.sheets[0].notes.iter().map(|n| n.row).collect();
    assert_eq!(notes, vec![1, 2]);
}

#[test]
fn field_table_values_on_following_rows_acm() {
    let m = map(
        "ACM 2015-17",
        vec![
            row(
                21,
                &[
                    (0, "727-01-01"),
                    (1, "xx*x"),
                    (2, "xxxx"),
                    (3, "xxxx"),
                    (4, "Front/Rear Satellite Speakers"),
                ],
            ),
            row(
                22,
                &[(
                    4,
                    "* Int Amp=Default, External Variable=4 Volts (Vref1), Fixed L/L=aka Smart Amp *",
                )],
            ),
            row(
                23,
                &[
                    (4, "0=Front: Int Amp, Rear: Int Amp"),
                    (5, "8=Front: Fixed Line Level, Rear: Int Amp"),
                ],
            ),
            row(
                24,
                &[
                    (4, "1=Front: Int Amp, Rear: External Variable"),
                    (5, "9=Front: Fixed Line Level, Rear: External Variable"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let f = fields_of(&m, "727-01-01");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].mask, "xx*x xxxx xxxx");
    assert_eq!(f[0].nibbles, vec![2]);
    assert_eq!(f[0].name.as_deref(), Some("Front/Rear Satellite Speakers"));
    assert_eq!(
        f[0].years,
        Some(YearRange {
            from: 2015,
            to: Some(2017)
        })
    );
    assert_eq!(
        f[0].values,
        vec![
            v("0", "Front: Int Amp, Rear: Int Amp"),
            v("8", "Front: Fixed Line Level, Rear: Int Amp"),
            v("1", "Front: Int Amp, Rear: External Variable"),
            v("9", "Front: Fixed Line Level, Rear: External Variable"),
        ]
    );
    assert_eq!(
        f[0].notes,
        vec!["* Int Amp=Default, External Variable=4 Volts (Vref1), Fixed L/L=aka Smart Amp *"]
    );
}

#[test]
fn field_table_name_on_row_above_hswm() {
    let m = map(
        "HSWM",
        vec![
            row(
                1,
                &[
                    (4, "Timeout Timer Flag (TTF) & Timeout Duration (TD)"),
                    (6, "Notes"),
                ],
            ),
            row(
                2,
                &[
                    (0, "714-01-01"),
                    (1, "*xxx"),
                    (2, "xxxx"),
                    (3, "--"),
                    (4, "0=TTF Disabled, TD 5 minutes"),
                    (5, "8=TTF Enabled, TD 5 minutes"),
                ],
            ),
            row(
                3,
                &[
                    (4, "1=TTF Disabled, TD 10 minutes"),
                    (5, "9=TTF Enabled, TD 10 minutes"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let f = fields_of(&m, "714-01-01");
    assert_eq!(
        f[0].name.as_deref(),
        Some("Timeout Timer Flag (TTF) & Timeout Duration (TD)")
    );
    assert_eq!(f[0].mask, "*xxx xxxx --");
    assert_eq!(f[0].nibbles, vec![0]);
    assert_eq!(f[0].notes, vec!["Notes"]);
    assert_eq!(
        f[0].values,
        vec![
            v("0", "TTF Disabled, TD 5 minutes"),
            v("8", "TTF Enabled, TD 5 minutes"),
            v("1", "TTF Disabled, TD 10 minutes"),
            v("9", "TTF Enabled, TD 10 minutes"),
        ]
    );
}

#[test]
fn observed_values_and_block_examples_ipc_newer() {
    let m = map(
        "IPC-Newer",
        vec![
            row(
                1,
                &[
                    (0, "720-01-01"),
                    (1, "2F0F"),
                    (2, "1064"),
                    (3, "7651"),
                    (
                        4,
                        "Auto Engine Off & Auto High Beam option in productivity screen present",
                    ),
                    (5, "observed through testing"),
                ],
            ),
            row(
                2,
                &[
                    (0, "720-01-01"),
                    (1, "1xxx"),
                    (2, "xxxx"),
                    (3, "xxxx"),
                    (4, "Auto Engine Off option absent"),
                ],
            ),
            row(
                3,
                &[
                    (0, "720-01-01"),
                    (1, "xxx0"),
                    (2, "xxxx"),
                    (3, "xxxx"),
                    (4, "Auto High Beam option absent"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    assert_eq!(m.examples.len(), 1);
    let e = &m.examples[0];
    assert_eq!(
        (e.module.as_str(), e.address.as_str()),
        ("IPC", "720-01-01")
    );
    assert_eq!(e.value, "2F0F 1064 7651");
    assert_eq!(
        e.description.as_deref(),
        Some("Auto Engine Off & Auto High Beam option in productivity screen present")
    );
    assert_eq!(e.notes, vec!["observed through testing"]);
    assert_eq!(e.status, Status::Superseded);
    let f = fields_of(&m, "720-01-01");
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].kind, FieldKind::Observed);
    assert_eq!(f[0].mask, "*xxx xxxx xxxx");
    assert_eq!(f[0].nibbles, vec![0]);
    assert_eq!(
        f[0].values,
        vec![ValueMeaning {
            value: "1".into(),
            meaning: "Auto Engine Off option absent".into(),
            row: Some(2)
        }]
    );
    assert_eq!(f[1].mask, "xxx* xxxx xxxx");
    assert_eq!(f[1].values[0].value, "0");
    assert_eq!(f[0].status, Status::Superseded);
}

#[test]
fn side_by_side_tables_bvni_bapi() {
    let m = map(
        "BVNI BAPI",
        vec![
            row(
                1,
                &[
                    (0, "Bluetooth Vehicle Nameplate ID (BVNI)"),
                    (7, "Bluetooth Audio Profile Index (BAPI)"),
                ],
            ),
            row(
                2,
                &[
                    (0, "7D0-04-01"),
                    (1, "xxxx"),
                    (2, "xxxx"),
                    (3, "**--"),
                    (4, "00"),
                    (5, "SYNC"),
                    (7, "7D0-04-01"),
                    (8, "xx**"),
                    (9, "**xx"),
                    (10, "xx--"),
                    (11, "0000"),
                    (12, "BAPI Profile 1"),
                ],
            ),
            row(
                3,
                &[
                    (4, "01"),
                    (5, "Ford Fiesta"),
                    (11, "0001"),
                    (12, "BAPI U502 Explorer (Ext Amp)"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let f = fields_of(&m, "7D0-04-01");
    assert_eq!(f.len(), 2);
    assert_eq!(
        f[0].name.as_deref(),
        Some("Bluetooth Vehicle Nameplate ID (BVNI)")
    );
    assert_eq!(f[0].mask, "xxxx xxxx **--");
    assert_eq!(f[0].nibbles, vec![8, 9]);
    assert_eq!(f[0].values, vec![v("00", "SYNC"), v("01", "Ford Fiesta")]);
    assert_eq!(
        f[1].name.as_deref(),
        Some("Bluetooth Audio Profile Index (BAPI)")
    );
    assert_eq!(f[1].mask, "xx** **xx xx--");
    assert_eq!(f[1].nibbles, vec![2, 3, 4, 5]);
    assert_eq!(
        f[1].values,
        vec![
            v("0000", "BAPI Profile 1"),
            v("0001", "BAPI U502 Explorer (Ext Amp)")
        ]
    );
}

#[test]
fn recipes_common_with_alternatives() {
    let m = map(
        "Common",
        vec![
            row(
                3,
                &[
                    (0, "Feature Name"),
                    (1, "Module"),
                    (2, "Address"),
                    (3, "Value change"),
                    (6, "Notes"),
                ],
            ),
            row(
                4,
                &[
                    (
                        0,
                        "Auto Start/Stop Disable - by disabling BMS (Battery Management System)",
                    ),
                    (1, "BCM"),
                    (2, "726-48-02"),
                    (3, "x0xx"),
                    (4, "xxxx"),
                    (5, "xxxx"),
                ],
            ),
            row(
                5,
                &[
                    (1, "FCIM"),
                    (2, "7A7-01-01"),
                    (3, "xxxx"),
                    (4, "x0xx"),
                    (5, "xxxx"),
                    (6, "(optional - disables switch)"),
                ],
            ),
            row(
                89,
                &[
                    (0, "Panic Alarm"),
                    (1, "BCM"),
                    (2, "726-37-01"),
                    (3, "xxxx"),
                    (4, "xxx0"),
                    (5, "xxxx"),
                    (6, "Panic alarm on fob disabled"),
                ],
            ),
            row(
                90,
                &[
                    (1, "BCM"),
                    (2, "726-37-01"),
                    (3, "xxxx"),
                    (4, "xxx1"),
                    (5, "xxxx"),
                    (6, "Panic alarm on fob requires 2 presses"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    assert_eq!(m.recipes.len(), 2);
    let r = &m.recipes[0];
    assert_eq!(
        r.name,
        "Auto Start/Stop Disable - by disabling BMS (Battery Management System)"
    );
    assert_eq!(r.source.row, 4);
    assert_eq!(r.steps.len(), 2);
    assert_eq!(r.steps[0].group, 0);
    assert_eq!(r.steps[0].module_label.as_deref(), Some("BCM"));
    assert_eq!(
        r.steps[0].change,
        FieldChange {
            module: "BCM".into(),
            address: "726-48-02".into(),
            mask: "x0xx xxxx xxxx".into(),
            nibbles: vec![1],
            value: Some("0".into()),
        }
    );
    assert_eq!(r.steps[1].group, 1);
    assert_eq!(r.steps[1].change.module, "FCIM");
    assert_eq!(r.steps[1].change.nibbles, vec![5]);
    assert_eq!(r.steps[1].notes, vec!["(optional - disables switch)"]);
    // Two writes to the same nibble are alternatives: one group.
    let p = &m.recipes[1];
    assert_eq!(p.name, "Panic Alarm");
    assert_eq!(
        p.steps.iter().map(|s| s.group).collect::<Vec<_>>(),
        vec![0, 0]
    );
    assert_eq!(p.steps[1].change.value.as_deref(), Some("1"));
    assert_eq!(
        p.steps[1].notes,
        vec!["Panic alarm on fob requires 2 presses"]
    );
}

#[test]
fn tire_sizes() {
    let m = map(
        "Tire Size Values",
        vec![
            row(
                3,
                &[
                    (0, "Tire Mfg"),
                    (1, "Model"),
                    (2, "Size"),
                    (3, "BCM Value"),
                    (4, "Notes"),
                    (5, "Submitted by"),
                ],
            ),
            row(
                4,
                &[
                    (0, "BFG"),
                    (1, "KO2"),
                    (2, "35x12.5x20"),
                    (3, "726-12-01 xxxx 0A7F xxxx"),
                    (5, "Freeseframe"),
                ],
            ),
            row(
                28,
                &[
                    (0, "Nitto"),
                    (1, "Terra Grapple G"),
                    (2, "275/65/20"),
                    (3, "726-12-01 xxxx-0A1C-xxxx"),
                    (5, "Justin M"),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let t = &m.tire_sizes[0];
    assert_eq!(
        (t.manufacturer.as_str(), t.model.as_str(), t.size.as_str()),
        ("BFG", "KO2", "35x12.5x20")
    );
    assert_eq!(t.change.address, "726-12-01");
    assert_eq!(t.change.mask, "xxxx 0A7F xxxx");
    assert_eq!(t.change.nibbles, vec![4, 5, 6, 7]);
    assert_eq!(t.change.value.as_deref(), Some("0A7F"));
    assert_eq!(t.value_decimal, Some(2687));
    assert_eq!(m.tire_sizes[1].change.value.as_deref(), Some("0A1C"));
}

#[test]
fn lookup_and_procedure() {
    let cc = map(
        "Country Codes",
        vec![
            row(
                1,
                &[
                    (1, "Letter 1 (Hex)"),
                    (2, "Letter 2 (Hex)"),
                    (3, "Country Code"),
                    (4, "Country Name"),
                    (5, "Region"),
                    (6, "Map Format"),
                ],
            ),
            row(
                2,
                &[
                    (1, "41"),
                    (2, "46"),
                    (3, "AF"),
                    (4, "AFGHANISTAN"),
                    (5, "ROW"),
                    (6, "NNG"),
                ],
            ),
        ],
    );
    all_rows_parsed(&cc);
    assert_eq!(cc.tables[0].columns[3], "Country Name");
    assert_eq!(
        cc.tables[0].rows[0].cells,
        vec!["41", "46", "AF", "AFGHANISTAN", "ROW", "NNG"]
    );

    let nav = map(
        "Add NAV to 2015s",
        vec![
            row(
                1,
                &[(
                    0,
                    "Adding NAV to a 2015 w/Sync 2 only that doesn't currently have it",
                )],
            ),
            row(
                9,
                &[
                    (1, "Step 3"),
                    (
                        2,
                        "In FORScan, go to programming screen for APIM and change 7D0-01-02 to: x4xx xxxx xxxx to enable NAV",
                    ),
                ],
            ),
        ],
    );
    all_rows_parsed(&nav);
    let p = &nav.procedures[0];
    assert_eq!(
        p.years,
        Some(YearRange {
            from: 2015,
            to: Some(2015)
        })
    );
    let change = p.steps[0].change.as_ref().expect("step names a write");
    assert_eq!(change.address, "7D0-01-02");
    assert_eq!(change.mask, "x4xx xxxx xxxx");
    assert_eq!(change.value.as_deref(), Some("4"));
}

#[test]
fn conflict_between_superseded_and_current() {
    let rows = |name: &str| vec![row(18, &[(0, "726-03-01"), (1, "x*xx"), (4, name)])];
    let old = Grid::new(
        "BCM (BdyCM)-old",
        rows("Body Manufacture Mode: 0=enabled, 1=disabled"),
    );
    let new = Grid::new(
        "BCM (JU5T)",
        rows("Body Manufacture Mode Cfg: 0=Build, 1=Normal, 2=Transport"),
    );
    let m = build(&[old, new], "test.xlsx");
    let f = fields_of(&m, "726-03-01");
    assert_eq!(f.len(), 2);
    assert!(f.iter().all(|x| x.status == Status::Conflicting));
    assert_eq!(f[0].conflicts[0].with.sheet, "BCM (JU5T)");
    assert_eq!(f[0].conflicts.len(), 2);
}

#[test]
fn highlight_and_unknown_sheet() {
    let mut r = row(
        158,
        &[
            (0, "720-02-01"),
            (1, "xxx*"),
            (2, "xxxx"),
            (3, "xxxx"),
            (4, "LDW Off TT (LOT)"),
        ],
    );
    r.cells[4].highlight = Some(Highlight::RedText);
    let m = map("IPC", vec![r]);
    assert_eq!(
        fields_of(&m, "720-02-01")[0].highlight,
        Some(Highlight::RedText)
    );

    let u = map(
        "Not A Sheet",
        vec![row(1, &[(0, "726-01-01"), (1, "x*xx")])],
    );
    assert_eq!(u.unparsed.len(), 1);
    assert_eq!(u.unparsed[0].reason, "sheet is not in the sheet registry");
    assert_eq!(u.sheets[0].rows_unparsed, 1);
}

#[test]
fn sheet_stating_a_shared_map_files_both_modules_ddmpdm() {
    let m = map(
        "DDMPDM",
        vec![
            row(
                1,
                &[(0, "** Use the same values in PDM module (741-xx-xx)")],
            ),
            row(
                9,
                &[
                    (0, "740-03-01"),
                    (1, "*xxx"),
                    (2, "xx"),
                    (
                        4,
                        "Powerfold Config (PF) & Mirror Heat Config (MH) & Memory Mirror Config (MM) & Reverse Mirror Config (RM)",
                    ),
                ],
            ),
            row(
                10,
                &[
                    (
                        4,
                        "0=PF not configured & MH not configured & MM not configured & RM not configured",
                    ),
                    (
                        5,
                        "8=PF configured & MH not configured & MM not configured & RM not configured",
                    ),
                ],
            ),
        ],
    );
    all_rows_parsed(&m);
    let names: Vec<&str> = m.modules.iter().map(|md| md.name.as_str()).collect();
    assert_eq!(names, vec!["DDM", "PDM"]);
    for address in ["740-03-01", "741-03-01"] {
        let f = fields_of(&m, address);
        assert_eq!(f.len(), 1, "{address}");
        assert_eq!(f[0].mask, "*xxx xx");
        assert_eq!(f[0].values.len(), 2);
        assert_eq!(f[0].source.row, 9);
    }
}
