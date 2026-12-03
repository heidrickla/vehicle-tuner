//! What each sheet of the community spreadsheet is: its layout, whether a newer sheet
//! replaces it, and the model years or hardware variant its name or title states.

use crate::model::{Layout, YearRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetSpec {
    pub name: &'static str,
    pub layout: Layout,
    pub superseded_by: Option<&'static str>,
    pub years: Option<YearRange>,
    pub variant: Option<&'static str>,
    /// Header row for lookup tables.
    pub header_row: Option<u32>,
    /// (from, to): the sheet says its map for one module also holds for another.
    pub same_map: Option<(&'static str, &'static str)>,
}

const fn spec(name: &'static str, layout: Layout) -> SheetSpec {
    SheetSpec {
        name,
        layout,
        superseded_by: None,
        years: None,
        variant: None,
        header_row: None,
        same_map: None,
    }
}

const fn by(mut s: SheetSpec, newer: &'static str) -> SheetSpec {
    s.superseded_by = Some(newer);
    s
}

const fn years(mut s: SheetSpec, from: u16, to: Option<u16>) -> SheetSpec {
    s.years = Some(YearRange { from, to });
    s
}

const fn variant(mut s: SheetSpec, v: &'static str) -> SheetSpec {
    s.variant = Some(v);
    s
}

const fn same_map(mut s: SheetSpec, from: &'static str, to: &'static str) -> SheetSpec {
    s.same_map = Some((from, to));
    s
}

const fn header(mut s: SheetSpec, row: u32) -> SheetSpec {
    s.header_row = Some(row);
    s
}

use Layout::{FieldTable, Lookup, Procedure, Recipes, SideBySideFieldTables, TireSizes};

/// Every sheet in workbook order. A sheet missing from here is reported whole as unparsed.
pub const SHEETS: &[SheetSpec] = &[
    spec("Common", Recipes),
    variant(
        by(spec("APIM-Old2", FieldTable), "APIM Sync 3"),
        "SYNC 3 v2.x and v3.0",
    ),
    years(spec("ABS (2015-2017)", FieldTable), 2015, Some(2017)),
    years(spec("ABS (2018-2019)", FieldTable), 2018, Some(2019)),
    years(
        by(spec("ACM (2015-17)", FieldTable), "ACM 2015-17"),
        2015,
        Some(2017),
    ),
    years(spec("ACM 2015-17", FieldTable), 2015, Some(2017)),
    years(spec("ACM 2018-20", FieldTable), 2018, Some(2020)),
    variant(spec("APIM Sync 1", FieldTable), "SYNC 1.0/1.1"),
    variant(spec("APIM Sync 2", FieldTable), "SYNC 2"),
    variant(spec("APIM Sync 3", FieldTable), "SYNC 3.0 thru 3.4"),
    variant(spec("BCM (JU5T)", FieldTable), "JU5T BCM"),
    years(
        by(spec("ACM (2018+)", FieldTable), "ACM 2018-20"),
        2018,
        None,
    ),
    variant(
        by(spec("APIM Sync 3 - 2-27-22", FieldTable), "APIM Sync 3"),
        "SYNC 3.0 thru 3.4",
    ),
    by(spec("BCM (BdyCM)-old", FieldTable), "BCM (JU5T)"),
    // Row 1: "Use the same values in PDM module (741-xx-xx)".
    same_map(spec("DDMPDM", FieldTable), "740", "741"),
    spec("DSM", FieldTable),
    years(spec("DSP (2018+)", FieldTable), 2018, None),
    variant(spec("FCDIM", FieldTable), "Basic Sync with 4 inch display"),
    spec("FCIM", FieldTable),
    spec("HSWM", FieldTable),
    years(spec("IPMA (2015-20)", FieldTable), 2015, Some(2020)),
    spec("IPMB", FieldTable),
    spec("IPC", FieldTable),
    by(spec("HSWM - Old", FieldTable), "HSWM"),
    years(spec("PAM (2015-20)", FieldTable), 2015, Some(2020)),
    variant(
        by(spec("APIM-old", FieldTable), "APIM Sync 3"),
        "SYNC 3 v1.0",
    ),
    by(spec("IPC-old2", FieldTable), "IPC"),
    years(
        by(spec("IPMA (2015-17) - old", FieldTable), "IPMA (2015-20)"),
        2015,
        Some(2017),
    ),
    by(spec("IPMB - old", FieldTable), "IPMB"),
    years(by(spec("IPMB-old", FieldTable), "IPMB"), 2018, Some(2018)),
    by(spec("IPC-old", FieldTable), "IPC"),
    variant(by(spec("APIM-Backup", FieldTable), "APIM Sync 3"), "SYNC 3"),
    by(spec("PAM-old", FieldTable), "PAM (2015-20)"),
    spec("PSCM", FieldTable),
    spec("RCM", FieldTable),
    spec("SCCM", FieldTable),
    spec("SCME", FieldTable),
    years(spec("Add NAV to 2015s", Procedure), 2015, Some(2015)),
    spec("SCMGSCMH", FieldTable),
    // Title row: "SODL 7C4 (Driver) & SODR 7C6 (Passenger)".
    same_map(spec("SODL SODR", FieldTable), "7C4", "7C6"),
    by(spec("SODLSODR-old", FieldTable), "SODL SODR"),
    variant(spec("TCU-J", FieldTable), "TCU J-series"),
    variant(spec("TCU-K", FieldTable), "TCU K-series"),
    spec("TRM", FieldTable),
    years(spec("TCU-2018", FieldTable), 2018, Some(2018)),
    years(
        by(
            spec("Add NAV to 2015s - old", Procedure),
            "Add NAV to 2015s",
        ),
        2015,
        Some(2015),
    ),
    variant(by(spec("APIM-New", FieldTable), "APIM Sync 3"), "SYNC 3"),
    by(spec("IPC-Newer", FieldTable), "IPC"),
    spec("Tire Size Values", TireSizes),
    header(spec("Powerpont Timeout", Lookup), 9),
    by(spec("Headlights-Draft", Recipes), "Common"),
    spec("BVNI BAPI", SideBySideFieldTables),
    header(spec("Country Codes", Lookup), 1),
    by(spec("BVNI BAPI (1)", SideBySideFieldTables), "BVNI BAPI"),
    header(by(spec("Country Codes (1)", Lookup), "Country Codes"), 1),
];

pub fn find(name: &str) -> Option<&'static SheetSpec> {
    SHEETS.iter().find(|s| s.name == name)
}

/// Module name and title for a request id prefix. Titles the sheets state are used as written.
pub fn module_for(prefix: &str) -> (&'static str, &'static str) {
    match prefix {
        "706" => ("IPMA", "Image Processing Module A"),
        "712" => ("SCMG", "Seat Control Module G, driver"),
        "713" => ("SCMH", "Seat Control Module H, passenger"),
        "714" => ("HSWM", "Heated Steering Wheel Module"),
        "720" => ("IPC", "Instrument Panel Cluster"),
        "724" => ("SCCM", "Steering Column Control Module"),
        "726" => ("BCM", "Body Control Module (BdyCM in FORScan)"),
        "727" => ("ACM", "Audio Control Module"),
        "730" => ("PSCM", "Power Steering Control Module"),
        "736" => ("PAM", "Parking Aid Module"),
        "737" => ("RCM", "Restraints Control Module"),
        "740" => ("DDM", "Driver Door Module"),
        "741" => ("PDM", "Passenger Door Module"),
        "744" => ("DSM", "Driver Seat Module"),
        "754" => ("TCU", "Telematics Control Unit"),
        "760" => ("ABS", "Anti-lock Brake System module"),
        "776" => ("SCME", "Seat Climate Module"),
        "783" => ("DSP", "Audio Digital Signal Processing Module"),
        "791" => ("TRM", "Trailer Module"),
        "7A5" => ("FCDIM", "Front Controls Display Interface Module"),
        "7A7" => ("FCIM", "Front Controls Interface Module"),
        "7B1" => ("IPMB", "Image Processing Module B"),
        "7C4" => ("SODL", "Side Obstacle Detection, left (driver)"),
        "7C6" => ("SODR", "Side Obstacle Detection, right (passenger)"),
        "7D0" => ("APIM", "Accessory Protocol Interface Module (SYNC)"),
        _ => ("unknown", "not in the module table"),
    }
}
