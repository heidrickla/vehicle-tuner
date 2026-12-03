//! Reads the xlsx into grids with calamine; formulas and macros are never evaluated.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use calamine::{Reader, Xlsx, open_workbook};

use crate::grid::{Cell, Grid, Row, cell_text};
use crate::styles;

pub fn read(path: &Path) -> Result<Vec<Grid>, String> {
    let highlights = styles::read(BufReader::new(
        File::open(path).map_err(|e| format!("{}: {e}", path.display()))?,
    ))?;
    let mut book: Xlsx<_> = open_workbook(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut grids = Vec::new();
    for name in book.sheet_names() {
        let range = book
            .worksheet_range(&name)
            .map_err(|e| format!("sheet {name}: {e}"))?;
        let (row0, col0) = range.start().unwrap_or((0, 0));
        let marks = highlights.get(&name);
        let mut rows: Vec<Row> = Vec::new();
        for (r, c, data) in range.used_cells() {
            let Some((text, numeric)) = cell_text(data) else {
                continue;
            };
            let number = row0 + r as u32 + 1;
            let col = u16::try_from(col0 as usize + c).map_err(|e| e.to_string())?;
            let cell = Cell {
                col,
                text,
                numeric,
                highlight: marks.and_then(|m| m.get(&(number, col)).copied()),
            };
            match rows.last_mut() {
                Some(last) if last.number == number => last.cells.push(cell),
                _ => rows.push(Row {
                    number,
                    cells: vec![cell],
                }),
            }
        }
        grids.push(Grid::new(&name, rows));
    }
    Ok(grids)
}
