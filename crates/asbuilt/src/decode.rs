//! Reads a factory as-built file against the typed map: which sheet describes each module,
//! and for every factory line the fields that cover it with the factory value's meaning.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::factory::{FactoryFile, Line, LineId};
use crate::model::{AsBuiltMap, Field, Module, Status};

/// Block lengths in bytes of a SYNC 3 APIM, blocks 1 to 10 (protocol.md, consp asbuilt.py).
pub const SYNC3_BLOCK_BYTES: [usize; 10] = [10, 12, 5, 7, 6, 1, 16, 10, 20, 20];

#[derive(Debug, Clone, PartialEq)]
pub struct SheetChoice {
    pub module: String,
    pub name: String,
    /// Empty when no rule could decide; the module's lines are then listed as uncovered.
    pub sheets: Vec<String>,
    pub rule: &'static str,
    pub evidence: Vec<String>,
    pub coverage: Vec<SheetCoverage>,
}

/// How one sheet of a module lines up with the module's factory lines.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetCoverage {
    pub sheet: String,
    pub lines_covered: usize,
    pub lines_in_file: usize,
    pub sheet_blocks_not_in_file: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Meaning {
    /// The sheet lists the factory value.
    Listed(String),
    /// The field's note gives `HEX=DECx<m>+<o>=Value (<unit>)`; value is the result.
    Formula {
        formula: String,
        value: String,
    },
    /// The field is the rest of a number begun on the line before.
    Continuation {
        of: String,
    },
    /// The sheet lists values, but not this one.
    NotListed {
        listed: usize,
    },
    NoValues,
    /// The mask reaches past the line's data bytes.
    OutsideData,
}

impl Meaning {
    pub fn has_meaning(&self) -> bool {
        matches!(self, Meaning::Listed(_) | Meaning::Formula { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decoded<'m> {
    pub module: String,
    pub label: String,
    pub field: &'m Field,
    /// The factory digits under the mask; for a number continued on the next line, both parts.
    pub digits: Option<String>,
    pub meaning: Meaning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    pub module: String,
    pub label: String,
    pub digits: String,
    /// Sheets other than the chosen ones that do have fields for this line.
    pub other_sheets: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decoding<'m> {
    pub model_year: Option<u16>,
    pub choices: Vec<SheetChoice>,
    pub fields: Vec<Decoded<'m>>,
    pub uncovered: Vec<Uncovered>,
    /// Fields on a chosen sheet left out because their own row years exclude the model year.
    pub excluded_by_row_years: usize,
}

pub fn decode<'m>(map: &'m AsBuiltMap, file: &FactoryFile) -> Decoding<'m> {
    let model_year = file.model_year();
    let mut choices: Vec<SheetChoice> = Vec::new();
    for prefix in modules_in_file(file) {
        if let Some(module) = map.modules.iter().find(|m| m.prefix == prefix) {
            choices.push(choose(map, module, file, model_year));
        }
    }
    let mut fields = Vec::new();
    let mut uncovered = Vec::new();
    let mut excluded_by_row_years = 0;
    for line in &file.lines {
        let Some(prefix) = line.module() else {
            let section = match line.id {
                LineId::Pcm(_) => "PCM",
                _ => "VEHICLE_DATA",
            };
            uncovered.push(Uncovered {
                module: section.to_string(),
                label: line.label.clone(),
                digits: line.digits(),
                other_sheets: Vec::new(),
            });
            continue;
        };
        let module = map.modules.iter().find(|m| m.prefix == prefix);
        let chosen: &[String] = choices
            .iter()
            .find(|c| c.module == prefix)
            .map(|c| c.sheets.as_slice())
            .unwrap_or_default();
        let on_line = |l: &str| block_fields(module, l);
        let all = on_line(&line.label);
        let in_year = |f: &&Field| {
            f.years
                .is_none_or(|y| model_year.is_none_or(|my| y.contains(my)))
        };
        let (mine, out_of_year): (Vec<&Field>, Vec<&Field>) = all
            .iter()
            .copied()
            .filter(|f| chosen.contains(&f.source.sheet))
            .partition(|f| in_year(f));
        excluded_by_row_years += out_of_year.len();
        if mine.is_empty() {
            let mut other: Vec<String> = all.iter().map(|f| f.source.sheet.clone()).collect();
            other.sort();
            other.dedup();
            uncovered.push(Uncovered {
                module: prefix,
                label: line.label.clone(),
                digits: line.digits(),
                other_sheets: other,
            });
            continue;
        }
        let pick = |l: &str| -> Vec<&'m Field> {
            on_line(l)
                .into_iter()
                .filter(|f| chosen.contains(&f.source.sheet) && in_year(f))
                .collect()
        };
        let next = neighbour(line, 1).and_then(|l| file.line(&l).map(|nl| (nl, pick(&l))));
        let prev = neighbour(line, -1).and_then(|l| file.line(&l).map(|pl| (pl, pick(&l))));
        for field in mine {
            fields.push(decode_field(
                &prefix,
                line,
                field,
                next.as_ref(),
                prev.as_ref(),
            ));
        }
    }
    Decoding {
        model_year,
        choices,
        fields,
        uncovered,
        excluded_by_row_years,
    }
}

/// Module prefixes in the order the file first gives them.
pub fn modules_in_file(file: &FactoryFile) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in file.lines.iter().filter_map(Line::module) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

fn block_fields<'m>(module: Option<&'m Module>, label: &str) -> Vec<&'m Field> {
    module
        .into_iter()
        .flat_map(|m| &m.blocks)
        .filter(|b| b.address.eq_ignore_ascii_case(label))
        .flat_map(|b| &b.fields)
        .collect()
}

/// The label of the line `step` away within the same block, as the file writes labels.
fn neighbour(line: &Line, step: i16) -> Option<String> {
    let LineId::Module {
        module,
        block,
        line: n,
    } = line.id
    else {
        return None;
    };
    let n = u8::try_from(i16::from(n) + step).ok()?;
    Some(format!("{module:03X}-{block:02X}-{n:02X}"))
}

fn last_digit(line: &Line) -> u8 {
    (line.data.len() * 2).saturating_sub(1) as u8
}

fn is_continuation(f: &Field) -> bool {
    f.nibbles.first() == Some(&0)
        && f.name
            .as_deref()
            .is_none_or(|n| n.to_ascii_lowercase().contains("cont"))
}

fn ends_line(f: &Field, line: &Line) -> bool {
    f.nibbles.last() == Some(&last_digit(line))
}

fn digits_of(line: &Line, nibbles: &[u8]) -> Option<String> {
    let all = line.digits();
    nibbles
        .iter()
        .map(|&i| all.chars().nth(usize::from(i)))
        .collect()
}

fn decode_field<'m>(
    module: &str,
    line: &Line,
    field: &'m Field,
    next: Option<&(&Line, Vec<&'m Field>)>,
    prev: Option<&(&Line, Vec<&'m Field>)>,
) -> Decoded<'m> {
    let decoded = |digits, meaning| Decoded {
        module: module.to_string(),
        label: line.label.clone(),
        field,
        digits,
        meaning,
    };
    let Some(mut digits) = digits_of(line, &field.nibbles) else {
        return decoded(None, Meaning::OutsideData);
    };
    if is_continuation(field)
        && let Some((pl, pf)) = prev
        && let Some(head) = pf.iter().find(|h| ends_line(h, pl))
    {
        let of = format!(
            "{} {}",
            pl.label,
            head.name.as_deref().unwrap_or(head.mask.as_str())
        );
        return decoded(Some(digits), Meaning::Continuation { of });
    }
    if ends_line(field, line)
        && let Some((nl, nf)) = next
        && let Some(tail) = nf.iter().find(|t| is_continuation(t))
        && let Some(rest) = digits_of(nl, &tail.nibbles)
    {
        digits.push_str(&rest);
    }
    let meaning = meaning_of(field, &digits);
    decoded(Some(digits), meaning)
}

/// The meaning of `digits` for `field`: a listed value first, then a formula in the notes.
pub fn meaning_of(field: &Field, digits: &str) -> Meaning {
    let Ok(value) = u64::from_str_radix(digits, 16) else {
        return Meaning::NoValues;
    };
    let mut found: Vec<&str> = Vec::new();
    for v in &field.values {
        if value_matches(&v.value, value) && !found.contains(&v.meaning.as_str()) {
            found.push(v.meaning.as_str());
        }
    }
    if !found.is_empty() {
        return Meaning::Listed(found.join(" / "));
    }
    if let Some((formula, result)) = formula(field, value) {
        return Meaning::Formula {
            formula,
            value: result,
        };
    }
    if field.values.is_empty() {
        Meaning::NoValues
    } else {
        Meaning::NotListed {
            listed: field.values.len(),
        }
    }
}

/// A sheet value is one hex number or an inclusive range `a-b`, compared by number so that
/// "0" matches a two-digit field holding 00.
fn value_matches(sheet: &str, value: u64) -> bool {
    let hex = |s: &str| u64::from_str_radix(s.trim(), 16).ok();
    match sheet.split_once('-') {
        Some((a, b)) => matches!((hex(a), hex(b)), (Some(a), Some(b)) if a <= value && value <= b),
        None => hex(sheet) == Some(value),
    }
}

static FORMULA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"HEX=DECx([0-9.]+)\+([0-9.]+)=Value ?\(([^)]+)\)").expect("formula pattern")
});

fn formula(field: &Field, value: u64) -> Option<(String, String)> {
    field.notes.iter().find_map(|n| {
        let c = FORMULA.captures(n)?;
        let m: f64 = c[1].parse().ok()?;
        let o: f64 = c[2].parse().ok()?;
        let result = value as f64 * m + o;
        Some((c[0].to_string(), format!("{} {}", number(result), &c[3])))
    })
}

/// A number with at most four decimals and no trailing zeros.
pub fn number(x: f64) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn choose(
    map: &AsBuiltMap,
    module: &Module,
    file: &FactoryFile,
    model_year: Option<u16>,
) -> SheetChoice {
    let prefix = module.prefix.as_str();
    let coverage = coverage(map, module, file);
    let parts = part_numbers(file, prefix);
    let mut choice = SheetChoice {
        module: prefix.to_string(),
        name: module.name.clone(),
        sheets: Vec::new(),
        rule: "",
        evidence: Vec::new(),
        coverage,
    };
    match prefix {
        "726" => {
            choice.rule = "BCM part number against the part prefix the BCM (JU5T) title names";
            let is_ju5t = parts.iter().any(|(_, v)| v.starts_with("JU5T"));
            let sheet = if is_ju5t {
                "BCM (JU5T)"
            } else {
                "BCM (BdyCM)-old"
            };
            choice.sheets.push(sheet.to_string());
            choice
                .evidence
                .extend(parts.iter().map(|(d, v)| format!("{d} {v}")));
            if let Some(note) = sheet_note(map, "BCM (JU5T)", 1) {
                choice
                    .evidence
                    .push(format!("BCM (JU5T) row 1 title: {note}"));
            }
            choice.evidence.push(if is_ju5t {
                "a JU5T part number: the JU5T sheet".to_string()
            } else {
                "no JU5T part number: the older BCM sheet, written against 2015-2017 trucks"
                    .to_string()
            });
        }
        "7D0" => {
            choice.rule = "APIM block lengths against SYNC 3's published lengths";
            let lengths = block_lengths(file, prefix);
            let fits = !lengths.is_empty()
                && lengths.iter().all(|(b, n)| {
                    SYNC3_BLOCK_BYTES.get(usize::from(*b).wrapping_sub(1)) == Some(n)
                });
            let shown: Vec<String> = lengths
                .iter()
                .map(|(b, n)| format!("{b:02X}={n}"))
                .collect();
            choice
                .evidence
                .push(format!("bytes per block in the file: {}", shown.join(", ")));
            choice.evidence.push(format!(
                "SYNC 3 lengths for blocks 1-10 (protocol.md, consp asbuilt.py): {:?}",
                SYNC3_BLOCK_BYTES
            ));
            choice
                .evidence
                .extend(parts.iter().map(|(d, v)| format!("{d} {v}")));
            if fits {
                choice.sheets.push("APIM Sync 3".to_string());
                choice
                    .evidence
                    .push("every block present has the SYNC 3 length: the SYNC 3 sheet".into());
            } else {
                choice
                    .evidence
                    .push("the block lengths do not fit SYNC 3; no sheet chosen".into());
            }
        }
        _ => {
            choice.rule = "current sheets whose stated years include the model year or state none";
            let year = model_year.map_or("unknown".to_string(), |y| y.to_string());
            choice.evidence.push(format!(
                "model year {year} from VIN position 10 ({})",
                file.vin.chars().nth(9).unwrap_or('?')
            ));
            for name in module_sheets(map, module) {
                let Some(info) = map.sheets.iter().find(|s| s.name == name) else {
                    continue;
                };
                let years = info.years.map(|y| match y.to {
                    Some(to) => format!("{}-{to}", y.from),
                    None => format!("{}-on", y.from),
                });
                let fits_year = info
                    .years
                    .is_none_or(|y| model_year.is_none_or(|my| y.contains(my)));
                if info.status == Status::Superseded {
                    choice.evidence.push(format!(
                        "{name}: superseded by {}",
                        info.superseded_by.as_deref().unwrap_or("?")
                    ));
                } else if !fits_year {
                    choice.evidence.push(format!(
                        "{name}: years {} exclude {year}",
                        years.unwrap_or_default()
                    ));
                } else {
                    choice.evidence.push(format!(
                        "{name}: {}",
                        years.map_or("states no years".to_string(), |y| format!("years {y}"))
                    ));
                    choice.sheets.push(name);
                }
            }
        }
    }
    choice
}

/// Sheets with fields in the module, in workbook order.
fn module_sheets(map: &AsBuiltMap, module: &Module) -> Vec<String> {
    map.sheets
        .iter()
        .map(|s| s.name.clone())
        .filter(|name| {
            module
                .blocks
                .iter()
                .flat_map(|b| &b.fields)
                .any(|f| &f.source.sheet == name)
        })
        .collect()
}

fn coverage(map: &AsBuiltMap, module: &Module, file: &FactoryFile) -> Vec<SheetCoverage> {
    let labels: Vec<&str> = file
        .lines
        .iter()
        .filter(|l| l.module().as_deref() == Some(module.prefix.as_str()))
        .map(|l| l.label.as_str())
        .collect();
    module_sheets(map, module)
        .into_iter()
        .map(|sheet| {
            let has = |b: &crate::model::Block| b.fields.iter().any(|f| f.source.sheet == sheet);
            let covered = labels
                .iter()
                .filter(|l| {
                    module
                        .blocks
                        .iter()
                        .any(|b| b.address.eq_ignore_ascii_case(l) && has(b))
                })
                .count();
            let absent = module
                .blocks
                .iter()
                .filter(|b| has(b) && !labels.iter().any(|l| b.address.eq_ignore_ascii_case(l)))
                .count();
            SheetCoverage {
                sheet,
                lines_covered: covered,
                lines_in_file: labels.len(),
                sheet_blocks_not_in_file: absent,
            }
        })
        .collect()
}

fn block_lengths(file: &FactoryFile, prefix: &str) -> Vec<(u8, usize)> {
    let mut by_block: BTreeMap<u8, usize> = BTreeMap::new();
    for l in &file.lines {
        if let LineId::Module { block, .. } = l.id
            && l.module().as_deref() == Some(prefix)
        {
            *by_block.entry(block).or_default() += l.data.len();
        }
    }
    by_block.into_iter().collect()
}

/// The module's F113 and F188, the two identifiers the sheet choices read.
fn part_numbers(file: &FactoryFile, prefix: &str) -> Vec<(String, String)> {
    let Some(node) = file.node(prefix) else {
        return Vec::new();
    };
    ["F113", "F188"]
        .iter()
        .filter_map(|d| node.did(d).map(|v| (d.to_string(), v.to_string())))
        .collect()
}

fn sheet_note(map: &AsBuiltMap, sheet: &str, row: u32) -> Option<String> {
    map.sheets
        .iter()
        .find(|s| s.name == sheet)?
        .notes
        .iter()
        .find(|n| n.row == row)
        .map(|n| n.text.clone())
}
