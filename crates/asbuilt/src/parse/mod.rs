//! One parser per sheet layout. Each places every row it reads into the output or the
//! unparsed list, and the builder checks that no row went unaccounted.

pub mod field_table;
pub mod lookup;
pub mod procedure;
pub mod recipe;
pub mod tire_sizes;

use std::collections::BTreeSet;

use crate::grid::Row;
use crate::model::{
    BlockExample, Field, LookupTable, Procedure, Recipe, SourceText, TireSize, UnparsedRow,
};
use crate::text::Address;

/// A field as a sheet states it, before it is filed under its module and block.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRecord {
    pub address: Address,
    pub field: Field,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExampleRecord {
    pub address: Address,
    pub example: BlockExample,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SheetOutput {
    pub fields: Vec<FieldRecord>,
    /// Blocks named with an all-`x` mask and nothing else, so they exist without fields.
    pub blocks: Vec<(Address, u32)>,
    pub examples: Vec<ExampleRecord>,
    pub recipes: Vec<Recipe>,
    pub procedures: Vec<Procedure>,
    pub tire_sizes: Vec<TireSize>,
    pub tables: Vec<LookupTable>,
    pub notes: Vec<SourceText>,
    pub unparsed: Vec<UnparsedRow>,
    pub parsed_rows: BTreeSet<u32>,
}

impl SheetOutput {
    pub fn placed(&mut self, row: u32) {
        self.parsed_rows.insert(row);
    }

    pub fn reject(&mut self, sheet: &str, row: &Row, reason: &str) {
        self.unparsed.push(UnparsedRow {
            sheet: sheet.to_string(),
            row: row.number,
            cells: row.texts(),
            reason: reason.to_string(),
        });
    }

    pub fn note(&mut self, row: &Row) {
        self.notes.push(SourceText {
            row: row.number,
            text: join(row),
        });
        self.placed(row.number);
    }

    pub fn unparsed_rows(&self) -> BTreeSet<u32> {
        self.unparsed.iter().map(|u| u.row).collect()
    }
}

/// A row's cells joined as one line of text, for notes kept verbatim.
pub fn join(row: &Row) -> String {
    row.cells
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}
