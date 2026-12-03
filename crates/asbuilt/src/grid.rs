//! A sheet as rows of non-empty text cells, the one input every layout parser reads.

use crate::model::Highlight;

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// Zero-based column index.
    pub col: u16,
    pub text: String,
    /// True when the workbook stored a number, which drops leading zeros.
    pub numeric: bool,
    pub highlight: Option<Highlight>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// One-based row number as the spreadsheet shows it.
    pub number: u32,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub sheet: String,
    pub rows: Vec<Row>,
}

impl Row {
    /// Builds a row from (column, text) pairs; used by tests to restate sheet rows verbatim.
    pub fn from_texts(number: u32, cells: &[(u16, &str)]) -> Row {
        Row {
            number,
            cells: cells
                .iter()
                .map(|(col, text)| Cell {
                    col: *col,
                    text: (*text).to_string(),
                    numeric: false,
                    highlight: None,
                })
                .collect(),
        }
    }

    pub fn at(&self, col: u16) -> Option<&Cell> {
        self.cells.iter().find(|c| c.col == col)
    }

    pub fn text_at(&self, col: u16) -> Option<&str> {
        self.at(col).map(|c| c.text.as_str())
    }

    /// The cells whose column falls in `cols`, for sheets that hold tables side by side.
    pub fn window(&self, cols: std::ops::Range<u16>) -> Row {
        Row {
            number: self.number,
            cells: self
                .cells
                .iter()
                .filter(|c| cols.contains(&c.col))
                .cloned()
                .collect(),
        }
    }

    pub fn texts(&self) -> Vec<String> {
        self.cells.iter().map(|c| c.text.clone()).collect()
    }

    pub fn highlight(&self) -> Option<Highlight> {
        self.cells.iter().find_map(|c| c.highlight)
    }
}

impl Grid {
    pub fn new(sheet: &str, rows: Vec<Row>) -> Grid {
        Grid {
            sheet: sheet.to_string(),
            rows,
        }
    }
}

/// Renders a cell the way the sheet displays it: whole numbers without a decimal point.
pub fn cell_text(data: &calamine::Data) -> Option<(String, bool)> {
    use calamine::Data;
    let (text, numeric) = match data {
        Data::Empty => return None,
        Data::String(s) => (s.clone(), false),
        Data::Int(i) => (i.to_string(), true),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => (format!("{}", *f as i64), true),
        Data::Float(f) => (f.to_string(), true),
        Data::Bool(b) => (b.to_string(), false),
        Data::DateTime(d) => (d.to_string(), true),
        Data::DateTimeIso(s) | Data::DurationIso(s) => (s.clone(), false),
        Data::Error(e) => (format!("#{e:?}"), false),
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some((trimmed.to_string(), numeric))
    }
}
