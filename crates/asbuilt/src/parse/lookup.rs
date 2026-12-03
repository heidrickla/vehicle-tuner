//! Reference tables ('Country Codes', 'Powerpont Timeout'): title rows, one header row, data rows.

use crate::grid::Grid;
use crate::model::{LookupTable, Status, TableRow};
use crate::parse::SheetOutput;
use crate::sheets::SheetSpec;

pub fn parse(grid: &Grid, spec: &SheetSpec, out: &mut SheetOutput) {
    let Some(header_row) = spec.header_row else {
        for row in &grid.rows {
            out.reject(
                &grid.sheet,
                row,
                "lookup sheet has no header row in the registry",
            );
        }
        return;
    };
    let mut table: Option<(u16, LookupTable)> = None;
    for row in &grid.rows {
        if row.number < header_row {
            out.note(row);
            continue;
        }
        let Some((first_col, t)) = table.as_mut() else {
            if row.number != header_row {
                out.reject(&grid.sheet, row, "header row missing");
                continue;
            }
            let first = row.cells[0].col;
            let last = row.cells[row.cells.len() - 1].col;
            let columns = (first..=last)
                .map(|c| row.text_at(c).unwrap_or_default().to_string())
                .collect();
            table = Some((
                first,
                LookupTable {
                    sheet: grid.sheet.clone(),
                    status: Status::Current,
                    header_row,
                    columns,
                    rows: Vec::new(),
                },
            ));
            out.placed(row.number);
            continue;
        };
        let width = t.columns.len() as u16;
        if row
            .cells
            .iter()
            .any(|c| c.col < *first_col || c.col >= *first_col + width)
        {
            out.reject(&grid.sheet, row, "cell outside the table's columns");
            continue;
        }
        t.rows.push(TableRow {
            row: row.number,
            cells: (*first_col..*first_col + width)
                .map(|c| row.text_at(c).unwrap_or_default().to_string())
                .collect(),
        });
        out.placed(row.number);
    }
    out.tables.extend(table.map(|(_, t)| t));
}
