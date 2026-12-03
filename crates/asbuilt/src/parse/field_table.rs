//! Module sheets: an address row (address, up to three mask groups, name, values, notes)
//! followed by rows that continue it. One grammar covers every module sheet:
//!
//! | Row | Becomes |
//! |---|---|
//! | address, mask with `*` or all `x` | a defined field; a missing name comes from the text row above |
//! | address, literal digits among `x` | one observed value of the field at those nibbles |
//! | address, literal digits only | a block example |
//! | value cells (`0=...`, or a code cell then its meaning) | values of the open defined field |
//! | text between an address row and its values | notes of that field |
//! | text before a field | the section heading if the field starts a new block, else notes of the field before |
//! | text before the first field | sheet notes |

use std::collections::HashMap;
use std::ops::Range;

use crate::grid::{Cell, Grid, Row};
use crate::model::{BlockExample, Field, FieldKind, SourceRef, SourceText, Status, ValueMeaning};
use crate::parse::{ExampleRecord, FieldRecord, SheetOutput, join};
use crate::sheets::{SheetSpec, module_for};
use crate::text::{
    Address, Mask, MaskKind, Separator, is_block_range, is_code, parse_value_list,
    split_name_values, years_in,
};

pub fn parse(grid: &Grid, spec: &SheetSpec, out: &mut SheetOutput) {
    parse_window(grid, spec, out, 0..u16::MAX);
}

/// Parses the cells of each row that fall in `cols`, so side-by-side tables parse alone.
pub fn parse_window(grid: &Grid, spec: &SheetSpec, out: &mut SheetOutput, cols: Range<u16>) {
    let mut state = State::default();
    for full in &grid.rows {
        let row = full.window(cols.clone());
        if row.cells.is_empty() {
            continue;
        }
        state.row(grid, spec, out, &row);
    }
    state.finish(out);
}

#[derive(Default)]
struct State {
    /// Index into `out.fields` of the defined field that value rows continue.
    open: Option<usize>,
    /// Index of the last field of any kind, which takes trailing notes.
    last: Option<usize>,
    last_block: Option<String>,
    pending: Vec<Row>,
    section: Option<String>,
    observed: HashMap<(String, Vec<u8>), usize>,
}

impl State {
    fn row(&mut self, grid: &Grid, spec: &SheetSpec, out: &mut SheetOutput, row: &Row) {
        let first = &row.cells[0];
        if let Some(address) = Address::parse(&first.text) {
            self.address_row(grid, spec, out, row, address);
            return;
        }
        if is_block_range(&first.text) {
            out.reject(
                &grid.sheet,
                row,
                "block range heading (address ends in -xx) with an all-x mask; no field layout",
            );
            return;
        }
        if first.text.eq_ignore_ascii_case("address") {
            out.note(row);
            return;
        }
        if let Some(index) = self.open
            && self.value_row(out, index, row)
        {
            out.placed(row.number);
            return;
        }
        self.pending.push(row.clone());
        out.placed(row.number);
    }

    fn address_row(
        &mut self,
        grid: &Grid,
        spec: &SheetSpec,
        out: &mut SheetOutput,
        row: &Row,
        address: Address,
    ) {
        // Mask groups are the cells in the columns right after the address, at most three.
        let groups: Vec<&Cell> = (row.cells[0].col + 1..)
            .zip(&row.cells[1..])
            .take(3)
            .take_while(|(col, cell)| cell.col == *col && Mask::is_group(&cell.text))
            .map(|(_, cell)| cell)
            .collect();
        if groups.is_empty() {
            out.reject(&grid.sheet, row, "address with no mask after it");
            return;
        }
        if groups.iter().any(|c| c.numeric) {
            out.reject(
                &grid.sheet,
                row,
                "mask cell stored as a number, so leading zeros are lost",
            );
            return;
        }
        let mask = Mask::from_groups(&groups.iter().map(|c| c.text.as_str()).collect::<Vec<_>>());
        let rest = &row.cells[1 + groups.len()..];
        let block = address.full(&address.prefixes[0]);
        let source = SourceRef {
            sheet: grid.sheet.clone(),
            row: row.number,
        };
        let kind = mask.kind();
        let (nibbles, width) = match kind {
            MaskKind::Blank => {
                let d = mask.data_positions();
                let w = d.len();
                (d, w)
            }
            MaskKind::Variable => {
                let v = mask.variable_positions();
                let w = v.len();
                (v, w)
            }
            MaskKind::Partial | MaskKind::Raw => (mask.literal_positions(), 0),
        };
        out.placed(row.number);
        match kind {
            MaskKind::Variable | MaskKind::Blank => {
                let (mut name, values, mut notes) = read_cells(rest, width, Separator::Equals);
                let name_row = self.settle_pending(out, &block, name.is_none());
                if let Some(r) = name_row {
                    name = Some(r.cells[0].text.clone());
                    notes.splice(0..0, r.cells[1..].iter().map(|c| c.text.clone()));
                }
                if kind == MaskKind::Blank
                    && name.is_none()
                    && values.is_empty()
                    && notes.is_empty()
                {
                    out.blocks.push((address, row.number));
                    self.open = None;
                    return;
                }
                let field = self.field(
                    spec,
                    row,
                    FieldKind::Defined,
                    mask.written(),
                    nibbles,
                    source,
                );
                // A name can lead with its own model years ("2015-2017s only: Snow Plow");
                // a year further in describes one part of the field, not all of it.
                let years = name
                    .as_deref()
                    .and_then(|n| n.split_once(':'))
                    .filter(|(head, _)| head.starts_with("20"))
                    .and_then(|(head, _)| years_in(head))
                    .or(field.years);
                let index = self.push(
                    out,
                    address,
                    Field {
                        name,
                        values,
                        notes,
                        years,
                        ..field
                    },
                );
                self.open = Some(index);
            }
            MaskKind::Partial => {
                self.settle_pending(out, &block, false);
                let (meaning, notes) = split_first(rest);
                let value = ValueMeaning {
                    value: mask.literal_digits(),
                    meaning: meaning.unwrap_or_default(),
                    row: Some(row.number),
                };
                let key = (block, nibbles.clone());
                match self.observed.get(&key) {
                    Some(&i) => {
                        let field = &mut out.fields[i].field;
                        field.values.push(value);
                        field.notes.extend(notes);
                        field.highlight = field.highlight.or(row.highlight());
                        self.last = Some(i);
                    }
                    None => {
                        let shape = mask.as_field_shape();
                        let field =
                            self.field(spec, row, FieldKind::Observed, shape, nibbles, source);
                        let field = Field {
                            values: vec![value],
                            notes,
                            ..field
                        };
                        let i = self.push(out, address, field);
                        self.observed.insert(key, i);
                    }
                }
                self.open = None;
            }
            MaskKind::Raw => {
                self.settle_pending(out, &block, false);
                let (description, notes) = split_first(rest);
                out.examples.push(ExampleRecord {
                    example: BlockExample {
                        module: module_for(&address.prefixes[0]).0.to_string(),
                        address: block,
                        value: mask.written(),
                        description,
                        notes,
                        source,
                        status: Status::Current,
                    },
                    address,
                });
                self.open = None;
            }
        }
    }

    fn field(
        &self,
        spec: &SheetSpec,
        row: &Row,
        kind: FieldKind,
        mask: String,
        nibbles: Vec<u8>,
        source: SourceRef,
    ) -> Field {
        Field {
            kind,
            mask,
            nibbles,
            name: None,
            section: self.section.clone(),
            values: Vec::new(),
            notes: Vec::new(),
            source,
            years: spec.years,
            variant: spec.variant.map(str::to_string),
            highlight: row.highlight(),
            status: Status::Current,
            conflicts: Vec::new(),
        }
    }

    fn push(&mut self, out: &mut SheetOutput, address: Address, field: Field) -> usize {
        out.fields.push(FieldRecord { address, field });
        let i = out.fields.len() - 1;
        self.last = Some(i);
        i
    }

    /// Files the text rows above an address row. Returns the row that names the field when
    /// `need_name`. Before the first field they are sheet notes; at a new block the row just
    /// above is the block's section heading; the rest are notes of the previous field.
    fn settle_pending(
        &mut self,
        out: &mut SheetOutput,
        block: &str,
        need_name: bool,
    ) -> Option<Row> {
        let name_row = if need_name { self.pending.pop() } else { None };
        let new_block = self.last_block.as_deref() != Some(block);
        self.last_block = Some(block.to_string());
        let Some(last) = self.last else {
            out.notes.extend(self.pending.drain(..).map(|r| SourceText {
                row: r.number,
                text: join(&r),
            }));
            self.section = None;
            return name_row;
        };
        if new_block {
            self.section = self.pending.pop().map(|r| join(&r));
        }
        let field = &mut out.fields[last].field;
        field.notes.extend(self.pending.drain(..).map(|r| join(&r)));
        name_row
    }

    /// Adds a row's value cells to the open field. Returns false when the row holds none.
    fn value_row(&mut self, out: &mut SheetOutput, index: usize, row: &Row) -> bool {
        let width = out.fields[index].field.nibbles.len();
        let (name, values, mut notes) = read_cells(&row.cells, width, Separator::EqualsOrDash);
        if values.is_empty() {
            return false;
        }
        let field = &mut out.fields[index].field;
        // Text rows between an address row and its values describe that field.
        field.notes.extend(self.pending.drain(..).map(|r| join(&r)));
        if let Some(text) = name {
            notes.insert(0, text);
        }
        field.values.extend(values);
        field.notes.extend(notes);
        true
    }

    fn finish(&mut self, out: &mut SheetOutput) {
        match self.last {
            Some(i) => {
                let field = &mut out.fields[i].field;
                field.notes.extend(self.pending.drain(..).map(|r| join(&r)));
            }
            None => out.notes.extend(self.pending.drain(..).map(|r| SourceText {
                row: r.number,
                text: join(&r),
            })),
        }
    }
}

/// Reads the cells after a mask: an optional name, value cells, and the rest as notes.
fn read_cells(
    cells: &[Cell],
    width: usize,
    sep: Separator,
) -> (Option<String>, Vec<ValueMeaning>, Vec<String>) {
    let mut name = None;
    let mut values = Vec::new();
    let mut notes = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let text = cells[i].text.as_str();
        let pair = cells
            .get(i + 1)
            .filter(|n| n.col == cells[i].col + 1 && !is_code(&n.text, width));
        if is_code(text, width)
            && let Some(meaning) = pair
        {
            values.push(ValueMeaning {
                value: text.to_string(),
                meaning: meaning.text.clone(),
                row: None,
            });
            i += 2;
            continue;
        }
        if let Some(list) = parse_value_list(text, width, sep) {
            values.extend(list);
        } else if i == 0 {
            let (n, list) = split_name_values(text, width);
            name = n;
            values.extend(list);
        } else {
            notes.push(text.to_string());
        }
        i += 1;
    }
    (name, values, notes)
}

fn split_first(cells: &[Cell]) -> (Option<String>, Vec<String>) {
    let mut texts = cells.iter().map(|c| c.text.clone());
    (texts.next(), texts.collect())
}
