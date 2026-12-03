//! Step-by-step procedure sheets ('Add NAV to 2015s'): a title row, then rows of
//! `Step N | instruction | link label`. A step that names a block write carries it as a change.

use std::sync::LazyLock;

use regex::Regex;

use crate::grid::Grid;
use crate::model::{Procedure, ProcedureStep, SourceRef, SourceText, Status};
use crate::parse::recipe::change_for;
use crate::parse::{SheetOutput, join};
use crate::sheets::SheetSpec;
use crate::text::{Address, Mask};

static STEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Step \w+$").expect("step regex"));
static WRITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([0-9A-F]{3}-[0-9]{2}-[0-9]{2}) to:\s*((?:[xX*0-9A-F]{1,4}\s*){1,3})")
        .expect("write regex")
});

pub fn parse(grid: &Grid, spec: &SheetSpec, out: &mut SheetOutput) {
    let mut procedure: Option<Procedure> = None;
    for row in &grid.rows {
        let label = row.text_at(1).filter(|t| STEP.is_match(t));
        match (label, procedure.as_mut()) {
            (Some(label), Some(p)) => {
                let text = row.text_at(2).unwrap_or_default().to_string();
                p.steps.push(ProcedureStep {
                    label: label.to_string(),
                    change: write_in(&text),
                    link_label: row.text_at(3).map(str::to_string),
                    text,
                    row: row.number,
                });
                out.placed(row.number);
            }
            (None, Some(p)) => {
                p.notes.push(SourceText {
                    row: row.number,
                    text: join(row),
                });
                out.placed(row.number);
            }
            (_, None) => {
                procedure = Some(Procedure {
                    name: join(row),
                    years: spec.years,
                    source: SourceRef {
                        sheet: grid.sheet.clone(),
                        row: row.number,
                    },
                    status: Status::Current,
                    steps: Vec::new(),
                    notes: Vec::new(),
                });
                out.placed(row.number);
            }
        }
    }
    out.procedures.extend(procedure);
}

/// "change 7D0-01-02 to: x4xx xxxx xxxx" in an instruction, as a block write.
fn write_in(text: &str) -> Option<crate::model::FieldChange> {
    let caps = WRITE.captures(text)?;
    let address = Address::parse(&caps[1])?;
    let mask = Mask::parse_inline(caps[2].trim())?;
    Some(change_for(&address, &mask))
}
