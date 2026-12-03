//! The typed as-built map written to `data/source/f150-2015-2020.json`.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Where the tools read and write the map by default, from the repository's top. It lives in the
/// gitignored `data/source/` because it is derived from a community spreadsheet with no stated
/// license (decision 9).
pub const DEFAULT_MAP: &str = "data/source/f150-2015-2020.json";

/// The empty map, `AsBuiltMap::default()`, names no fields: lines decode and compare without
/// field meanings, which is what the tools do when no map has been built.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AsBuiltMap {
    pub vehicle: String,
    pub source_file: String,
    pub sheets: Vec<SheetInfo>,
    pub modules: Vec<Module>,
    pub recipes: Vec<Recipe>,
    pub procedures: Vec<Procedure>,
    pub examples: Vec<BlockExample>,
    pub tire_sizes: Vec<TireSize>,
    pub tables: Vec<LookupTable>,
    pub unparsed: Vec<UnparsedRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Recipes,
    FieldTable,
    SideBySideFieldTables,
    Procedure,
    TireSizes,
    Lookup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Current,
    Superseded,
    Conflicting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearRange {
    pub from: u16,
    /// None means open-ended ("2018+", "2017-present").
    pub to: Option<u16>,
}

impl YearRange {
    pub fn contains(&self, year: u16) -> bool {
        year >= self.from && self.to.is_none_or(|to| year <= to)
    }

    pub fn overlaps(&self, other: &YearRange) -> bool {
        let self_to = self.to.unwrap_or(u16::MAX);
        let other_to = other.to.unwrap_or(u16::MAX);
        self.from <= other_to && other.from <= self_to
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    pub sheet: String,
    pub row: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetInfo {
    pub name: String,
    /// None for a sheet the registry does not know.
    pub layout: Option<Layout>,
    pub status: Status,
    pub superseded_by: Option<String>,
    pub years: Option<YearRange>,
    pub variant: Option<String>,
    /// Title and legend rows, kept verbatim.
    pub notes: Vec<SourceText>,
    pub rows: usize,
    pub rows_parsed: usize,
    pub rows_unparsed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceText {
    pub row: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub name: String,
    /// CAN request id prefix as FORScan writes it, e.g. "726".
    pub prefix: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// e.g. "726-01-01".
    pub address: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// The sheet marks the field with `*` in its mask.
    Defined,
    /// Built from rows that show a literal value and what it did.
    Observed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Highlight {
    RedText,
    RedFill,
    YellowFill,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub kind: FieldKind,
    /// The mask as the sheet writes it, groups separated by spaces.
    pub mask: String,
    /// Zero-based nibble positions within the block that the field covers.
    pub nibbles: Vec<u8>,
    pub name: Option<String>,
    pub section: Option<String>,
    pub values: Vec<ValueMeaning>,
    pub notes: Vec<String>,
    pub source: SourceRef,
    pub years: Option<YearRange>,
    pub variant: Option<String>,
    pub highlight: Option<Highlight>,
    pub status: Status,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueMeaning {
    pub value: String,
    pub meaning: String,
    /// Set for observed fields, where each value comes from its own row.
    pub row: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub with: SourceRef,
    pub detail: ConflictDetail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ConflictDetail {
    /// The same value of the same nibbles means different things.
    Meaning {
        value: String,
        this: String,
        other: String,
    },
    /// The fields overlap but cover different nibbles.
    Layout { this: Vec<u8>, other: Vec<u8> },
}

/// One write to one block: the positions not written as `x` get the given digits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub module: String,
    pub address: String,
    pub mask: String,
    pub nibbles: Vec<u8>,
    /// The digits to write, in nibble order; None when the sheet leaves a `*` for the reader to fill.
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub years: Option<YearRange>,
    pub notes: Vec<String>,
    pub source: SourceRef,
    pub status: Status,
    pub steps: Vec<RecipeStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeStep {
    /// Steps sharing a group write the same nibbles and are alternatives; groups apply in order.
    pub group: u16,
    pub module_label: Option<String>,
    pub change: FieldChange,
    pub notes: Vec<String>,
    pub row: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Procedure {
    pub name: String,
    pub years: Option<YearRange>,
    pub source: SourceRef,
    pub status: Status,
    pub steps: Vec<ProcedureStep>,
    pub notes: Vec<SourceText>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureStep {
    pub label: String,
    pub text: String,
    pub link_label: Option<String>,
    pub change: Option<FieldChange>,
    pub row: u32,
}

/// A whole or partial block value the sheet shows as an example, with no field layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockExample {
    pub module: String,
    pub address: String,
    pub value: String,
    pub description: Option<String>,
    pub notes: Vec<String>,
    pub source: SourceRef,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TireSize {
    pub manufacturer: String,
    pub model: String,
    pub size: String,
    pub change: FieldChange,
    /// The written nibbles read as one hexadecimal number.
    pub value_decimal: Option<u32>,
    pub notes: Vec<String>,
    pub submitted_by: Option<String>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LookupTable {
    pub sheet: String,
    pub status: Status,
    pub header_row: u32,
    pub columns: Vec<String>,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    pub row: u32,
    pub cells: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnparsedRow {
    pub sheet: String,
    pub row: u32,
    pub cells: Vec<String>,
    pub reason: String,
}

/// Reads the map at `path`; `Ok(None)` when no file is there, an error when one is there but
/// cannot be read or parsed.
pub fn load(path: &Path) -> Result<Option<AsBuiltMap>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The map at `path`, or the empty map with a note on stderr when none has been built.
pub fn load_or_empty(path: &Path, tool: &str) -> Result<AsBuiltMap, String> {
    Ok(load(path)?.unwrap_or_else(|| {
        eprintln!(
            "{tool}: no as-built map at {}; lines are listed without field names (README, As-built data)",
            path.display()
        );
        AsBuiltMap::default()
    }))
}
