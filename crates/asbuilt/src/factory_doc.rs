//! Writes `data/source/factory.md` from a factory file and its decoding: identification,
//! sheet choices, checksum result, the tire, axle and drivetrain fields, every decoded field
//! by module, and the lines the map does not cover.

use std::f64::consts::PI;
use std::sync::LazyLock;

use regex::Regex;

use crate::decode::{Decoded, Decoding, Meaning, modules_in_file, number};
use crate::factory::{FactoryFile, Line, LineId};
use crate::model::{AsBuiltMap, TireSize};

/// Names for modules the map has no sheet for, from docs/map/network.md.
const OTHER_NAMES: &[(&str, &str, &str)] = &[
    ("716", "GWM", "network.md"),
    ("751", "OCS", "network.md, conf 1"),
    ("7E0", "PCM", "network.md"),
];

/// Identifiers whose values are part numbers are shown; the rest (serials, MAC addresses,
/// supplier codes) are named but not printed.
static PART_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Z0-9]{4,6}-[A-Z0-9]{4,6}-[A-Z0-9]{2,8}$").expect("part pattern")
});

static DRIVETRAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)4x4|4x2|2wd|4wd|awd|drive ?line|drive type|four wheel drive")
        .expect("drivetrain pattern")
});

static TIRE_AXLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)tire size|tire circ|rolling|axle|wheel ?base|wheel size|wheel tick|track \(|placard",
    )
    .expect("tire pattern")
});

static METRIC_TIRE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{3})/(\d{2})/?R?(\d{2})$").expect("metric tire pattern"));

/// Modules whose tire and axle fields asbuilt.md lists.
const TIRE_MODULES: &[&str] = &["726", "760", "730", "706", "7D0"];

pub fn render(file: &FactoryFile, map: &AsBuiltMap, d: &Decoding) -> String {
    let mut out = String::new();
    header(&mut out, file);
    identification(&mut out, file, map);
    checksum(&mut out, file);
    choices(&mut out, d);
    totals(&mut out, d);
    drivetrain(&mut out, file, d);
    tire_and_axle(&mut out, file, map, d);
    by_module(&mut out, file, map, d);
    uncovered(&mut out, file, map, d);
    out
}

/// A table cell: pipes escaped, and asterisks too outside a code span so that sheet text
/// such as "**changing this**" does not render as bold.
fn cell(s: &str) -> String {
    let s = s.replace('|', "\\|").replace(['\n', '\r'], " ");
    if s.starts_with('`') && s.ends_with('`') {
        s
    } else {
        s.replace('*', "\\*")
    }
}

fn row(out: &mut String, cells: &[String]) {
    out.push_str("| ");
    out.push_str(
        &cells
            .iter()
            .map(|c| cell(c))
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n");
}

fn table(out: &mut String, head: &[&str]) {
    row(out, &head.iter().map(|h| h.to_string()).collect::<Vec<_>>());
    row(
        out,
        &head.iter().map(|_| "---".to_string()).collect::<Vec<_>>(),
    );
}

fn module_name(map: &AsBuiltMap, prefix: &str) -> (String, String) {
    if let Some(m) = map.modules.iter().find(|m| m.prefix == prefix) {
        return (m.name.clone(), "map".to_string());
    }
    OTHER_NAMES.iter().find(|(p, _, _)| *p == prefix).map_or(
        ("unnamed".into(), "none in the repo".into()),
        |(_, n, s)| (n.to_string(), s.to_string()),
    )
}

fn header(out: &mut String, file: &FactoryFile) {
    let modules = file.lines.iter().filter(|l| l.module().is_some()).count();
    let pcm = file
        .lines
        .iter()
        .filter(|l| matches!(l.id, LineId::Pcm(_)))
        .count();
    let vehicle = file.lines.len() - modules - pcm;
    let prefixes = modules_in_file(file);
    out.push_str(&format!(
        "# Factory as-built of the F-150, VIN {}\n\n",
        file.vin
    ));
    out.push_str("Ford's factory as-built file for the truck's VIN (`data/source/factory.ab`, gitignored), decoded against the map `data/source/f150-2015-2020.json` by `asbuilt-factory`. This page is generated; edit the code, not the page. It is the factory baseline: the owner has since changed lights, locks, windows, tire size and the speedometer, so a read from the truck will differ from it in those places.\n\n");
    table(out, &["Step", "Command"]);
    row(
        out,
        &[
            "Regenerate".into(),
            "`cargo run --release --bin asbuilt-factory -- data/source/factory.ab data/source/f150-2015-2020.json data/source/factory.md`".into(),
        ],
    );
    out.push('\n');
    out.push_str("## File\n\n");
    table(out, &["Item", "Value"]);
    let year = file
        .model_year()
        .map_or("unknown".to_string(), |y| y.to_string());
    row(out, &["VIN".into(), file.vin.clone()]);
    row(out, &["Model year (VIN position 10)".into(), year]);
    row(out, &["Lines".into(), file.lines.len().to_string()]);
    row(
        out,
        &[
            "Module lines (BCE_MODULE)".into(),
            format!("{modules} in {} modules", prefixes.len()),
        ],
    );
    row(out, &["PCM lines (PCM_MODULE)".into(), pcm.to_string()]);
    row(out, &["Vehicle data lines".into(), vehicle.to_string()]);
    row(
        out,
        &[
            "Modules with identifiers (NODEID)".into(),
            file.nodes.len().to_string(),
        ],
    );
    for e in &file.errors {
        row(
            out,
            &[
                "Error in the file".into(),
                format!("{} {}", e.code, e.message),
            ],
        );
    }
    out.push('\n');
}

fn identification(out: &mut String, file: &FactoryFile, map: &AsBuiltMap) {
    out.push_str("## Identification\n\n");
    out.push_str("Part numbers as each module reported them (protocol.md: F113 part number, F188 software, F111 hardware, F124 calibration). Identifiers whose values are not part numbers, such as serials and MAC addresses, are named in the last column but not printed.\n\n");
    let mut prefixes = modules_in_file(file);
    for n in &file.nodes {
        if !prefixes.contains(&n.module) {
            prefixes.push(n.module.clone());
        }
    }
    table(
        out,
        &[
            "Address",
            "Name",
            "Name from",
            "Lines",
            "F113",
            "F188",
            "F111",
            "F110",
            "F124",
            "Other part numbers",
            "Identifiers not shown",
        ],
    );
    for p in &prefixes {
        let (name, from) = module_name(map, p);
        let lines = file
            .lines
            .iter()
            .filter(|l| l.module().as_deref() == Some(p.as_str()))
            .count();
        let node = file.node(p);
        let get = |did: &str| {
            node.and_then(|n| n.did(did))
                .filter(|v| PART_NUMBER.is_match(v))
                .unwrap_or("")
                .to_string()
        };
        let main = ["F113", "F188", "F111", "F110", "F124"];
        let mut other = Vec::new();
        let mut hidden = Vec::new();
        for (did, v) in node.map(|n| n.dids.as_slice()).unwrap_or_default() {
            if PART_NUMBER.is_match(v) {
                if !main.contains(&did.as_str()) {
                    other.push(format!("{did} {v}"));
                }
            } else {
                hidden.push(did.clone());
            }
        }
        row(
            out,
            &[
                p.clone(),
                name,
                from,
                lines.to_string(),
                get("F113"),
                get("F188"),
                get("F111"),
                get("F110"),
                get("F124"),
                other.join(", "),
                hidden.join(", "),
            ],
        );
    }
    out.push('\n');
}

/// The protocol.md rule with the block and line read as decimal numbers, for comparison.
fn checksum_decimal_labels(line: &Line) -> Option<bool> {
    let LineId::Module { module, .. } = line.id else {
        return None;
    };
    let mut parts = line.label.split('-').skip(1);
    let block: u32 = parts.next()?.parse().ok()?;
    let n: u32 = parts.next()?.parse().ok()?;
    let sum = u32::from(module >> 8)
        + u32::from(module & 0xFF)
        + block
        + n
        + line.data.iter().map(|&b| u32::from(b)).sum::<u32>();
    Some((sum & 0xFF) as u8 == line.checksum)
}

fn checksum(out: &mut String, file: &FactoryFile) {
    out.push_str("## Checksum\n\n");
    out.push_str("Each line is the hex of its CODE elements joined, the last byte being the checksum. The rule from protocol.md is the low byte of the sum of the module address's two bytes, the block, the line and the data bytes.\n\n");
    let count = |f: &dyn Fn(&Line) -> bool, ok: &dyn Fn(&Line) -> bool| {
        let lines: Vec<&Line> = file.lines.iter().filter(|l| f(l)).collect();
        (lines.iter().filter(|l| ok(l)).count(), lines.len())
    };
    let is_module = |l: &Line| matches!(l.id, LineId::Module { .. });
    let is_pcm = |l: &Line| matches!(l.id, LineId::Pcm(_));
    let is_vehicle = |l: &Line| matches!(l.id, LineId::Vehicle);
    let (m_ok, m_all) = count(&is_module, &Line::checksum_ok);
    let (d_ok, _) = count(&is_module, &|l| checksum_decimal_labels(l) == Some(true));
    let high = file
        .lines
        .iter()
        .filter(|l| matches!(l.id, LineId::Module { block, .. } if block >= 0x10))
        .count();
    let (p_ok, p_all) = count(&is_pcm, &Line::checksum_ok);
    let (v_ok, v_all) = count(&is_vehicle, &Line::checksum_ok);
    let all_ok = file.lines.iter().filter(|l| l.checksum_ok()).count();
    table(out, &["Lines", "Rule", "Pass"]);
    row(
        out,
        &[
            "Module lines".into(),
            "protocol.md rule, block and line taken as the label's digits read as hex (block 10 adds 0x10)".into(),
            format!("{m_ok} of {m_all}"),
        ],
    );
    row(
        out,
        &[
            "Module lines".into(),
            "the same rule with block and line read as decimal (block 10 adds 0x0A)".into(),
            format!("{d_ok} of {m_all}; {high} lines have a block label of 10 or more"),
        ],
    );
    row(
        out,
        &[
            "PCM lines, labelled PCM n".into(),
            "low byte of 0x10 + n + the data bytes; they carry no module address".into(),
            format!("{p_ok} of {p_all}"),
        ],
    );
    row(
        out,
        &[
            "Vehicle data line".into(),
            "low byte of the data bytes alone".into(),
            format!("{v_ok} of {v_all}"),
        ],
    );
    row(
        out,
        &[
            "All lines".into(),
            "as above".into(),
            format!("{all_ok} of {}", file.lines.len()),
        ],
    );
    out.push('\n');
    out.push_str("The labels count in decimal (block 09 is followed by 10, and no label holds A to F), but the checksum adds the label's two digits as one byte read in hex, so block 10 adds 0x10: the label is a binary-coded decimal byte. protocol.md takes block numbers as decimal for the DID (block 10 as DE09); the checksum does not say which DID a label maps to, so that stays to be read from a module.\n\n");
}

fn choices(out: &mut String, d: &Decoding) {
    out.push_str("## Sheet choices\n\n");
    table(out, &["Module", "Name", "Sheets used", "Rule", "Evidence"]);
    for c in &d.choices {
        row(
            out,
            &[
                c.module.clone(),
                c.name.clone(),
                if c.sheets.is_empty() {
                    "none".into()
                } else {
                    c.sheets.join(", ")
                },
                c.rule.to_string(),
                c.evidence.join("; "),
            ],
        );
    }
    out.push('\n');
    out.push_str("How each sheet with fields in a module lines up with the file: lines of the module in the file that the sheet has fields for, and the sheet's blocks the file does not hold.\n\n");
    table(
        out,
        &[
            "Module",
            "Sheet",
            "Used",
            "File lines covered",
            "Sheet blocks not in the file",
        ],
    );
    for c in &d.choices {
        for s in &c.coverage {
            row(
                out,
                &[
                    c.module.clone(),
                    s.sheet.clone(),
                    if c.sheets.contains(&s.sheet) {
                        "yes"
                    } else {
                        "no"
                    }
                    .into(),
                    format!("{} of {}", s.lines_covered, s.lines_in_file),
                    s.sheet_blocks_not_in_file.to_string(),
                ],
            );
        }
    }
    out.push('\n');
}

fn kind(m: &Meaning) -> &'static str {
    match m {
        Meaning::Listed(_) => "value listed on the sheet",
        Meaning::Formula { .. } => "value from the sheet's formula",
        Meaning::Continuation { .. } => "rest of a number begun on the line before",
        Meaning::NotListed { .. } => "no meaning: the value is not among those listed",
        Meaning::NoValues => "no meaning: the sheet lists no values",
        Meaning::OutsideData => "no meaning: the mask reaches past the line's data",
    }
}

fn totals(out: &mut String, d: &Decoding) {
    out.push_str("## Totals\n\n");
    table(out, &["Item", "Count"]);
    row(out, &["Fields decoded".into(), d.fields.len().to_string()]);
    let kinds = [
        "value listed on the sheet",
        "value from the sheet's formula",
        "rest of a number begun on the line before",
        "no meaning: the value is not among those listed",
        "no meaning: the sheet lists no values",
        "no meaning: the mask reaches past the line's data",
    ];
    for k in kinds {
        let n = d.fields.iter().filter(|f| kind(&f.meaning) == k).count();
        row(out, &[format!("Fields, {k}"), n.to_string()]);
    }
    row(
        out,
        &[
            "Fields on a used sheet left out because their row's years exclude the model year"
                .into(),
            d.excluded_by_row_years.to_string(),
        ],
    );
    row(
        out,
        &[
            "Lines the used sheets do not cover".into(),
            d.uncovered.len().to_string(),
        ],
    );
    out.push('\n');
}

pub fn meaning_text(m: &Meaning) -> String {
    match m {
        Meaning::Listed(s) => s.clone(),
        Meaning::Formula { formula, value } => format!("{value} (formula {formula})"),
        Meaning::Continuation { of } => format!("continues {of}"),
        Meaning::NotListed { listed } => {
            format!("none: not among the {listed} values listed")
        }
        Meaning::NoValues => "none: the sheet lists no values".into(),
        Meaning::OutsideData => "none: the mask reaches past the line's data".into(),
    }
}

fn field_row(out: &mut String, f: &Decoded, with_module: bool) {
    let mut cells = Vec::new();
    if with_module {
        cells.push(f.module.clone());
    }
    cells.extend([
        f.label.clone(),
        format!("`{}`", f.field.mask),
        f.field.name.clone().unwrap_or_else(|| "(unnamed)".into()),
        f.digits.clone().unwrap_or_default(),
        meaning_text(&f.meaning),
        format!("{} r{}", f.field.source.sheet, f.field.source.row),
    ]);
    row(out, &cells);
}

fn drivetrain(out: &mut String, file: &FactoryFile, d: &Decoding) {
    out.push_str("## Drivetrain\n\n");
    out.push_str("Every decoded field whose name speaks of the driveline, as each module encodes it. NHTSA's decode of the VIN gives 4x2 (decisions.md 1).\n\n");
    table(
        out,
        &[
            "Module",
            "Block",
            "Mask",
            "Field",
            "Factory value",
            "Meaning",
            "Source",
        ],
    );
    for f in d.fields.iter().filter(|f| {
        f.field
            .name
            .as_deref()
            .is_some_and(|n| DRIVETRAIN.is_match(n))
    }) {
        field_row(out, f, true);
    }
    out.push('\n');
    absent_modules(out, file, &["706"]);
}

fn absent_modules(out: &mut String, file: &FactoryFile, prefixes: &[&str]) {
    for p in prefixes {
        if !file.lines.iter().any(|l| l.module().as_deref() == Some(*p)) {
            out.push_str(&format!(
                "Module {p} has no lines in the file, so its fields have no factory value here.\n\n"
            ));
        }
    }
}

/// Nominal circumference in mm of a metric size such as 265/60/18.
fn nominal_circumference(size: &str) -> Option<f64> {
    let c = METRIC_TIRE.captures(size)?;
    let w: f64 = c[1].parse().ok()?;
    let a: f64 = c[2].parse().ok()?;
    let r: f64 = c[3].parse().ok()?;
    Some(PI * (r * 25.4 + 2.0 * w * a / 100.0))
}

fn inches_diameter(mm: f64) -> String {
    number((mm / PI / 25.4 * 10.0).round() / 10.0)
}

fn hex_at(file: &FactoryFile, label: &str, from: usize, to: usize) -> Option<(String, u64)> {
    let digits = file.line(label)?.digits();
    let s = digits.get(from..to)?.to_string();
    let v = u64::from_str_radix(&s, 16).ok()?;
    Some((s, v))
}

fn tire_and_axle(out: &mut String, file: &FactoryFile, map: &AsBuiltMap, d: &Decoding) {
    out.push_str("## Tire and axle\n\n");
    out.push_str("Every decoded field in the BCM, ABS, PSCM, IPMA and APIM that encodes tire size, tire pressure placard, wheel rotation, axle ratio or wheel geometry.\n\n");
    table(
        out,
        &[
            "Module",
            "Block",
            "Mask",
            "Field",
            "Factory value",
            "Meaning",
            "Source",
        ],
    );
    for f in d.fields.iter().filter(|f| {
        TIRE_MODULES.contains(&f.module.as_str())
            && f.field
                .name
                .as_deref()
                .is_some_and(|n| TIRE_AXLE.is_match(n))
    }) {
        field_row(out, f, true);
    }
    out.push('\n');
    absent_modules(out, file, TIRE_MODULES);

    if let Some((s, v)) = hex_at(file, "726-12-01", 0, 4) {
        out.push_str("### BCM axle ratio\n\n");
        out.push_str(&format!("726-12-01 digits 0-3 are {s}: hex {s} is {v}, so {} read as the ratio times 100 (BCM (JU5T) r66 takes all four digits; BCM (BdyCM)-old r56 takes the last three and lists them).\n\n", number(v as f64 / 100.0)));
    }

    if let (Some((f, fv)), Some((r, rv))) = (
        hex_at(file, "726-40-01", 4, 6),
        hex_at(file, "726-40-01", 6, 8),
    ) {
        out.push_str("### BCM tire pressure placard\n\n");
        out.push_str(&format!("726-40-01 digits 4-5 are {f} and 6-7 are {r}: {fv} psi front and {rv} psi rear, reading the old BCM sheet's \"convert p.s.i. to hex\" (BCM (BdyCM)-old r344, r345).\n\n"));
    }

    out.push_str("### Tire circumference under both readings\n\n");
    out.push_str("asbuilt.md gives two readings of the BCM value: the millimetre reading (value + 100 mm) and the raw reading (the value itself, in mm). The sheets' own formula (value + 100 in cm) is shown for comparison; for the BCM it gives no real tire. The APIM formula is one byte + 100 in cm.\n\n");
    table(
        out,
        &[
            "Module",
            "Block, digits",
            "Factory value",
            "Reading",
            "Circumference (mm)",
            "Diameter (in)",
        ],
    );
    let bcm = hex_at(file, "726-12-01", 4, 8);
    if let Some((s, v)) = &bcm {
        let v = *v as f64;
        for (reading, mm) in [
            ("sheet formula, value + 100 cm", (v + 100.0) * 10.0),
            ("millimetre reading, value + 100 mm", v + 100.0),
            ("raw reading, value in mm", v),
        ] {
            row(
                out,
                &[
                    "BCM".into(),
                    "726-12-01, 4-7".into(),
                    format!("{s} ({v})"),
                    reading.into(),
                    number(mm),
                    inches_diameter(mm),
                ],
            );
        }
    }
    let apim = hex_at(file, "7D0-07-03", 6, 8);
    if let Some((s, v)) = &apim {
        let v = *v as f64;
        let mm = (v + 100.0) * 10.0;
        row(
            out,
            &[
                "APIM".into(),
                "7D0-07-03, 6-7".into(),
                format!("{s} ({v})"),
                "sheet formula, value + 100 cm".into(),
                number(mm),
                inches_diameter(mm),
            ],
        );
    }
    out.push('\n');
    if let Some((s, v)) = &bcm {
        let matches: Vec<&TireSize> = map
            .tire_sizes
            .iter()
            .filter(|t| t.value_decimal == Some(*v as u32))
            .collect();
        if matches.is_empty() {
            out.push_str(&format!(
                "The factory BCM value {s} is not on the Tire Size Values sheet.\n\n"
            ));
        }
        for t in matches {
            out.push_str(&format!(
                "The factory BCM value {s} is the Tire Size Values sheet's row {} value, {} {} {}.",
                t.source.row, t.manufacturer, t.model, t.size
            ));
            if let Some(nominal) = nominal_circumference(&t.size) {
                let pct = |mm: f64| number(((mm / nominal - 1.0) * 1000.0).round() / 10.0);
                let v = *v as f64;
                out.push_str(&format!(
                    " That size's nominal circumference is {} mm ({} inch diameter). Against it the millimetre reading is {} percent and the raw reading {} percent",
                    number(nominal.round()),
                    inches_diameter(nominal),
                    pct(v + 100.0),
                    pct(v)
                ));
                if let Some((_, a)) = &apim {
                    out.push_str(&format!(
                        ", and the APIM's {} cm is {} percent",
                        number(*a as f64 + 100.0),
                        pct((*a as f64 + 100.0) * 10.0)
                    ));
                }
                out.push('.');
            }
            out.push_str("\n\n");
        }
    }
}

fn by_module(out: &mut String, file: &FactoryFile, map: &AsBuiltMap, d: &Decoding) {
    out.push_str("## Decoded fields by module\n\n");
    for p in modules_in_file(file) {
        let fields: Vec<&Decoded> = d.fields.iter().filter(|f| f.module == p).collect();
        if fields.is_empty() {
            continue;
        }
        let (name, _) = module_name(map, &p);
        out.push_str(&format!("### {name} ({p})\n\n"));
        table(
            out,
            &[
                "Block",
                "Mask",
                "Field",
                "Factory value",
                "Meaning",
                "Source",
            ],
        );
        for f in fields {
            field_row(out, f, false);
        }
        out.push('\n');
    }
}

/// The data as ASCII when it is two or more letters and digits, as VIN pieces are.
fn as_text(digits: &str) -> String {
    let bytes: Option<Vec<u8>> = (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok())
        .collect();
    match bytes {
        Some(b) if b.len() >= 2 && b.iter().all(u8::is_ascii_alphanumeric) => {
            String::from_utf8_lossy(&b).into_owned()
        }
        _ => String::new(),
    }
}

fn uncovered(out: &mut String, file: &FactoryFile, map: &AsBuiltMap, d: &Decoding) {
    out.push_str("## Lines the map does not cover\n\n");
    out.push_str("Lines with no field on the sheets used for their module. The last column names other sheets in the map that do have fields for the line.\n\n");
    let mut modules: Vec<String> = Vec::new();
    for u in &d.uncovered {
        if !modules.contains(&u.module) {
            modules.push(u.module.clone());
        }
    }
    table(
        out,
        &["Module", "Name", "Lines not covered", "Lines in the file"],
    );
    for m in &modules {
        let (name, _) = module_name(map, m);
        let n = d.uncovered.iter().filter(|u| &u.module == m).count();
        let all = file
            .lines
            .iter()
            .filter(|l| match l.id {
                LineId::Module { .. } => l.module().as_deref() == Some(m.as_str()),
                LineId::Pcm(_) => m == "PCM",
                LineId::Vehicle => m == "VEHICLE_DATA",
            })
            .count();
        let name = match m.as_str() {
            "PCM" => "PCM_MODULE lines".to_string(),
            "VEHICLE_DATA" => "VEHICLE_DATA line".to_string(),
            _ => name,
        };
        row(out, &[m.clone(), name, n.to_string(), all.to_string()]);
    }
    out.push('\n');
    table(
        out,
        &[
            "Module",
            "Line",
            "Data",
            "As text",
            "Other sheets with fields here",
        ],
    );
    for u in &d.uncovered {
        row(
            out,
            &[
                u.module.clone(),
                if u.label.is_empty() {
                    "(no label)".into()
                } else {
                    u.label.clone()
                },
                u.digits.clone(),
                as_text(&u.digits),
                u.other_sheets.join(", "),
            ],
        );
    }
    out.push('\n');
}
