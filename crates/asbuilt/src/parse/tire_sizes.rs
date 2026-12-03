//! 'Tire Size Values': user-submitted BCM tire values,
//! `Tire Mfg | Model | Size | BCM Value ("726-12-01 xxxx 0A7F xxxx") | Notes | Submitted by`.

use crate::grid::Grid;
use crate::model::{SourceRef, TireSize};
use crate::parse::SheetOutput;
use crate::parse::recipe::change_for;
use crate::text::{Address, Mask};

pub fn parse(grid: &Grid, out: &mut SheetOutput) {
    let mut seen_header = false;
    for row in &grid.rows {
        if !seen_header {
            seen_header = row.text_at(0) == Some("Tire Mfg");
            out.note(row);
            continue;
        }
        let Some(value) = row.text_at(3) else {
            out.reject(&grid.sheet, row, "tire row without a BCM value");
            continue;
        };
        let Some((address, mask)) = split_value(value) else {
            out.reject(&grid.sheet, row, "BCM value is not an address and mask");
            continue;
        };
        let change = change_for(&address, &mask);
        let value_decimal = change
            .value
            .as_deref()
            .and_then(|v| u32::from_str_radix(v, 16).ok());
        let text = |col| row.text_at(col).unwrap_or_default().to_string();
        out.tire_sizes.push(TireSize {
            manufacturer: text(0),
            model: text(1),
            size: text(2),
            change,
            value_decimal,
            notes: row
                .cells
                .iter()
                .filter(|c| c.col == 4 || c.col > 5)
                .map(|c| c.text.clone())
                .collect(),
            submitted_by: row.text_at(5).map(str::to_string),
            source: SourceRef {
                sheet: grid.sheet.clone(),
                row: row.number,
            },
        });
        out.placed(row.number);
    }
}

/// "726-12-01 xxxx 0A7F xxxx" or "726-12-01 xxxx-0A1C-xxxx".
fn split_value(text: &str) -> Option<(Address, Mask)> {
    let (address, mask) = text.trim().split_once(char::is_whitespace)?;
    Some((Address::parse(address)?, Mask::parse_inline(mask)?))
}
