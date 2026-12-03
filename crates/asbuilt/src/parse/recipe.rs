//! Feature-recipe sheets: a feature name, then one row per block write, continuation rows
//! carrying more writes or notes. Writes to the same nibbles of one block are alternatives.

use crate::grid::{Cell, Grid, Row};
use crate::model::{FieldChange, Recipe, RecipeStep, SourceRef, SourceText, Status};
use crate::parse::SheetOutput;
use crate::sheets::module_for;
use crate::text::{Address, Mask, years_in};

/// Where a recipe sheet keeps each part of a row.
#[derive(Debug, Clone, Copy)]
pub struct Columns {
    pub name: u16,
    pub module: Option<u16>,
    pub address: u16,
    /// Whether text rows outside a write are recipe notes; false sends them to unparsed.
    pub free_text_notes: bool,
    /// The first cell text of the column header row, if the sheet has one.
    pub header: Option<&'static str>,
}

/// 'Common': Feature Name | Module | Address | Value change (three groups) | Notes.
pub const COMMON: Columns = Columns {
    name: 0,
    module: Some(1),
    address: 2,
    free_text_notes: true,
    header: Some("Feature Name"),
};

/// 'Headlights-Draft': the feature name and the address share column A; the rest is a photo grid.
pub const DRAFT: Columns = Columns {
    name: 0,
    module: None,
    address: 0,
    free_text_notes: false,
    header: None,
};

pub fn parse(grid: &Grid, cols: Columns, out: &mut SheetOutput) {
    let mut recipe: Option<Recipe> = None;
    let mut module_label: Option<String> = None;
    let mut or_next = false;
    for row in &grid.rows {
        if let (Some(h), Some(first)) = (cols.header, row.text_at(cols.name))
            && first == h
        {
            out.note(row);
            continue;
        }
        let name_cell = row
            .text_at(cols.name)
            .filter(|t| Address::parse(t).is_none());
        let address = row.text_at(cols.address).and_then(Address::parse);
        if let Some(name) = name_cell {
            close(recipe.take(), out);
            recipe = Some(Recipe {
                name: name.to_string(),
                years: years_in(name),
                notes: Vec::new(),
                source: SourceRef {
                    sheet: grid.sheet.clone(),
                    row: row.number,
                },
                status: Status::Current,
                steps: Vec::new(),
            });
            module_label = None;
            or_next = false;
        }
        let Some(address) = address else {
            let free: Vec<&Cell> = row
                .cells
                .iter()
                .filter(|c| name_cell.is_none() || c.col != cols.name)
                .collect();
            if free.is_empty() {
                out.placed(row.number);
                continue;
            }
            if free.len() == 1 && free[0].text == "OR" {
                or_next = true;
                out.placed(row.number);
                continue;
            }
            match recipe.as_mut() {
                Some(r) if name_cell.is_some() || cols.free_text_notes => {
                    r.notes.extend(free.iter().map(|c| c.text.clone()));
                    out.placed(row.number);
                }
                Some(_) => out.reject(
                    &grid.sheet,
                    row,
                    "photo grid label; the pictures it names are images, not text",
                ),
                None => out.note(row),
            }
            continue;
        };
        let Some(open) = recipe.as_mut() else {
            out.reject(&grid.sheet, row, "block write before any feature name");
            continue;
        };
        if let Some(m) = cols.module.and_then(|c| row.text_at(c))
            && cols.module != Some(cols.address)
        {
            module_label = Some(m.to_string());
        }
        let (mask, rest) = mask_after(row, cols.address);
        let Some(mask) = mask else {
            out.reject(&grid.sheet, row, "address with no mask after it");
            continue;
        };
        let change = change_for(&address, &mask);
        let group = group_for(&open.steps, &change, or_next);
        or_next = false;
        open.steps.push(RecipeStep {
            group,
            module_label: module_label.clone(),
            change,
            notes: rest.iter().map(|c| c.text.clone()).collect(),
            row: row.number,
        });
        out.placed(row.number);
    }
    close(recipe.take(), out);
}

/// A feature name with no block write under it is a title, kept as a sheet note.
fn close(recipe: Option<Recipe>, out: &mut SheetOutput) {
    let Some(r) = recipe else { return };
    if r.steps.is_empty() {
        let mut text = r.name;
        for n in r.notes {
            text.push_str(" | ");
            text.push_str(&n);
        }
        out.notes.push(SourceText {
            row: r.source.row,
            text,
        });
    } else {
        out.recipes.push(r);
    }
}

/// The mask groups in the cells right after the address, and the cells after them.
fn mask_after(row: &Row, address_col: u16) -> (Option<Mask>, Vec<&Cell>) {
    let mut groups = Vec::new();
    let mut col = address_col + 1;
    let mut rest = Vec::new();
    for cell in row.cells.iter().filter(|c| c.col > address_col) {
        if groups.len() < 3 && cell.col == col && Mask::is_group(&cell.text) {
            groups.push(cell.text.as_str());
            col += 1;
        } else {
            rest.push(cell);
        }
    }
    let mask = (!groups.is_empty()).then(|| Mask::from_groups(&groups));
    (mask, rest)
}

pub fn change_for(address: &Address, mask: &Mask) -> FieldChange {
    let nibbles = mask.written_positions();
    let digits = mask.literal_digits();
    let value = (!mask.written().contains('*')).then_some(digits);
    FieldChange {
        module: module_for(&address.prefixes[0]).0.to_string(),
        address: address.full(&address.prefixes[0]),
        mask: mask.written(),
        nibbles,
        value,
    }
}

fn group_for(steps: &[RecipeStep], change: &FieldChange, or_previous: bool) -> u16 {
    if or_previous && let Some(last) = steps.last() {
        return last.group;
    }
    let overlapping = steps.iter().find(|s| {
        s.change.address == change.address
            && s.change.nibbles.iter().any(|n| change.nibbles.contains(n))
    });
    match overlapping {
        Some(s) => s.group,
        None => steps.iter().map(|s| s.group + 1).max().unwrap_or(0),
    }
}
