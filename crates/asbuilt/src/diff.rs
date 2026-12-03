//! A vehicle's as-built read against Ford's factory file for its VIN: which lines differ, and
//! for each differing line the fields whose digits changed, with both meanings.
//!
//! The read's lines take the place of the factory lines with the same label, so both sides are
//! decoded with the same sheet choice; lines only one side holds are listed apart.

use crate::decode::{Decoded, Meaning, decode};
use crate::factory::{self, FactoryFile, Line};
use crate::model::AsBuiltMap;

#[derive(Debug, Clone, PartialEq)]
pub struct FieldChange {
    pub name: String,
    pub mask: String,
    pub factory_digits: Option<String>,
    pub factory_meaning: Meaning,
    pub read_digits: Option<String>,
    pub read_meaning: Meaning,
    /// Sheet and row the field comes from.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LineChange {
    pub label: String,
    pub factory: String,
    pub read: String,
    pub fields: Vec<FieldChange>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diff {
    pub same: usize,
    pub changed: Vec<LineChange>,
    pub only_in_factory: Vec<String>,
    pub only_in_read: Vec<String>,
    /// Read lines whose checksum does not fit their data; they are compared all the same.
    pub bad_checksums: Vec<String>,
}

/// Parses one read line as the probe writes it: `726-12-01 014B 0A8F 567B`.
pub fn parse_read_line(text: &str) -> Result<Line, String> {
    let mut parts = text.split_whitespace();
    let label = parts.next().ok_or("empty read line")?.to_string();
    factory::line(label, parts.map(str::to_string).collect())
}

pub fn diff(map: &AsBuiltMap, factory: &FactoryFile, read: &[Line]) -> Diff {
    let find = |label: &str| read.iter().find(|l| l.label == label);
    let mut merged = factory.clone();
    let mut only_in_factory = Vec::new();
    for line in merged.lines.iter_mut().filter(|l| l.module().is_some()) {
        match find(&line.label) {
            Some(r) => *line = r.clone(),
            None => only_in_factory.push(line.label.clone()),
        }
    }
    let only_in_read = read
        .iter()
        .filter(|r| factory.line(&r.label).is_none())
        .map(|r| r.label.clone())
        .collect();
    let bad_checksums = read
        .iter()
        .filter(|r| !r.checksum_ok())
        .map(|r| r.label.clone())
        .collect();

    let before = decode(map, factory);
    let after = decode(map, &merged);
    let mut same = 0;
    let mut changed = Vec::new();
    for (f, r) in factory.lines.iter().zip(&merged.lines) {
        if f.module().is_none() || only_in_factory.contains(&f.label) {
            continue;
        }
        if f.data == r.data {
            same += 1;
            continue;
        }
        let fields = before
            .fields
            .iter()
            .filter(|b| b.label == f.label)
            .filter_map(|b| {
                let a = after
                    .fields
                    .iter()
                    .find(|a| a.label == f.label && std::ptr::eq(a.field, b.field))?;
                (b.digits != a.digits).then(|| field_change(b, a))
            })
            .collect();
        changed.push(LineChange {
            label: f.label.clone(),
            factory: f.digits(),
            read: r.digits(),
            fields,
        });
    }
    Diff {
        same,
        changed,
        only_in_factory,
        only_in_read,
        bad_checksums,
    }
}

fn field_change(b: &Decoded, a: &Decoded) -> FieldChange {
    FieldChange {
        name: b.field.name.clone().unwrap_or_else(|| "(unnamed)".into()),
        mask: b.field.mask.clone(),
        factory_digits: b.digits.clone(),
        factory_meaning: b.meaning.clone(),
        read_digits: a.digits.clone(),
        read_meaning: a.meaning.clone(),
        source: format!("{} r{}", b.field.source.sheet, b.field.source.row),
    }
}
