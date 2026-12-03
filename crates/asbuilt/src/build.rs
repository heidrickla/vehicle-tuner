//! Runs each sheet through its layout parser, files fields under modules and blocks,
//! applies sheet status, and marks conflicts between a superseded sheet and its replacement.

use std::collections::BTreeMap;

use crate::compare::meanings_disagree;

use crate::grid::Grid;
use crate::model::{
    AsBuiltMap, Block, Conflict, ConflictDetail, Field, FieldKind, Layout, Module, SheetInfo,
    SourceRef, Status, UnparsedRow,
};
use crate::parse::{SheetOutput, field_table, lookup, procedure, recipe, tire_sizes};
use crate::sheets::{self, SheetSpec, module_for};
use crate::text::Address;

pub const VEHICLE: &str = "Ford F-150, model years 2015-2020";

pub fn build(grids: &[Grid], source_file: &str) -> AsBuiltMap {
    let mut map = AsBuiltMap {
        vehicle: VEHICLE.to_string(),
        source_file: source_file.to_string(),
        sheets: Vec::new(),
        modules: Vec::new(),
        recipes: Vec::new(),
        procedures: Vec::new(),
        examples: Vec::new(),
        tire_sizes: Vec::new(),
        tables: Vec::new(),
        unparsed: Vec::new(),
    };
    let mut modules: BTreeMap<String, Module> = BTreeMap::new();
    for grid in grids {
        let spec = sheets::find(&grid.sheet);
        let mut out = parse_sheet(grid, spec);
        account_for_every_row(grid, &mut out);
        let status = match spec.and_then(|s| s.superseded_by) {
            Some(_) => Status::Superseded,
            None => Status::Current,
        };
        let unparsed_rows = out.unparsed_rows();
        map.sheets.push(SheetInfo {
            name: grid.sheet.clone(),
            layout: spec.map(|s| s.layout),
            status,
            superseded_by: spec.and_then(|s| s.superseded_by).map(str::to_string),
            years: spec.and_then(|s| s.years),
            variant: spec.and_then(|s| s.variant).map(str::to_string),
            notes: std::mem::take(&mut out.notes),
            rows: grid.rows.len(),
            rows_parsed: out.parsed_rows.difference(&unparsed_rows).count(),
            rows_unparsed: unparsed_rows.len(),
        });
        file_fields(
            &mut modules,
            &mut out,
            status,
            spec.and_then(|s| s.same_map),
        );
        for mut e in out.examples.drain(..) {
            e.example.status = status;
            map.examples.push(e.example);
        }
        for mut r in out.recipes.drain(..) {
            r.status = status;
            map.recipes.push(r);
        }
        for mut p in out.procedures.drain(..) {
            p.status = status;
            map.procedures.push(p);
        }
        for mut t in out.tables.drain(..) {
            t.status = status;
            map.tables.push(t);
        }
        map.tire_sizes.append(&mut out.tire_sizes);
        map.unparsed.append(&mut out.unparsed);
    }
    map.modules = modules.into_values().collect();
    mark_conflicts(&mut map.modules);
    map
}

fn parse_sheet(grid: &Grid, spec: Option<&SheetSpec>) -> SheetOutput {
    let mut out = SheetOutput::default();
    let Some(spec) = spec else {
        for row in &grid.rows {
            out.reject(&grid.sheet, row, "sheet is not in the sheet registry");
        }
        return out;
    };
    match spec.layout {
        Layout::Recipes if spec.name == "Common" => recipe::parse(grid, recipe::COMMON, &mut out),
        Layout::Recipes => recipe::parse(grid, recipe::DRAFT, &mut out),
        Layout::FieldTable => field_table::parse(grid, spec, &mut out),
        Layout::SideBySideFieldTables => {
            // Two tables share the rows: columns A-G and H onward.
            field_table::parse_window(grid, spec, &mut out, 0..7);
            field_table::parse_window(grid, spec, &mut out, 7..u16::MAX);
        }
        Layout::Procedure => procedure::parse(grid, spec, &mut out),
        Layout::TireSizes => tire_sizes::parse(grid, &mut out),
        Layout::Lookup => lookup::parse(grid, spec, &mut out),
    }
    out
}

/// A row no parser placed or rejected is reported, so nothing drops silently.
fn account_for_every_row(grid: &Grid, out: &mut SheetOutput) {
    let unparsed = out.unparsed_rows();
    for row in &grid.rows {
        if !out.parsed_rows.contains(&row.number) && !unparsed.contains(&row.number) {
            out.unparsed.push(UnparsedRow {
                sheet: grid.sheet.clone(),
                row: row.number,
                cells: row.texts(),
                reason: "row not placed by the layout parser".to_string(),
            });
        }
    }
}

fn module_entry<'a>(modules: &'a mut BTreeMap<String, Module>, prefix: &str) -> &'a mut Module {
    modules.entry(prefix.to_string()).or_insert_with(|| {
        let (name, title) = module_for(prefix);
        Module {
            name: if name == "unknown" {
                prefix.to_string()
            } else {
                name.to_string()
            },
            prefix: prefix.to_string(),
            title: title.to_string(),
            blocks: Vec::new(),
        }
    })
}

fn block_entry<'a>(module: &'a mut Module, address: &str) -> &'a mut Block {
    let pos = match module
        .blocks
        .binary_search_by(|b| b.address.as_str().cmp(address))
    {
        Ok(i) => i,
        Err(i) => {
            module.blocks.insert(
                i,
                Block {
                    address: address.to_string(),
                    fields: Vec::new(),
                },
            );
            i
        }
    };
    &mut module.blocks[pos]
}

fn file_fields(
    modules: &mut BTreeMap<String, Module>,
    out: &mut SheetOutput,
    status: Status,
    same_map: Option<(&str, &str)>,
) {
    // A sheet that states its map also holds for a second module files each entry under both.
    let prefixes = |address: &Address| -> Vec<String> {
        let mut p = address.prefixes.clone();
        if let Some((from, to)) = same_map
            && p.iter().any(|x| x == from)
            && !p.iter().any(|x| x == to)
        {
            p.push(to.to_string());
        }
        p
    };
    // Blank-mask rows and whole-block examples name blocks even where no field is mapped.
    let named = out.blocks.iter().map(|(a, _)| a);
    for address in named.chain(out.examples.iter().map(|e| &e.address)) {
        for prefix in prefixes(address) {
            block_entry(module_entry(modules, &prefix), &address.full(&prefix));
        }
    }
    for record in out.fields.drain(..) {
        for prefix in prefixes(&record.address) {
            let mut field = record.field.clone();
            field.status = status;
            block_entry(
                module_entry(modules, &prefix),
                &record.address.full(&prefix),
            )
            .fields
            .push(field);
        }
    }
}

/// Compares each defined field of a superseded sheet with the defined fields of the sheet
/// that replaces it, in the same block.
fn mark_conflicts(modules: &mut [Module]) {
    for module in modules {
        for block in &mut module.blocks {
            let mut found: Vec<(usize, Conflict)> = Vec::new();
            for (i, old) in block.fields.iter().enumerate() {
                if old.kind != FieldKind::Defined || old.status != Status::Superseded {
                    continue;
                }
                let Some(newer) = sheets::find(&old.source.sheet).and_then(|s| s.superseded_by)
                else {
                    continue;
                };
                for (j, new) in block.fields.iter().enumerate() {
                    if new.kind != FieldKind::Defined || new.source.sheet != newer {
                        continue;
                    }
                    for detail in compare(old, new) {
                        found.push((i, conflict(new, detail.clone())));
                        found.push((j, conflict(old, reverse(detail))));
                    }
                }
            }
            for (index, c) in found {
                let field = &mut block.fields[index];
                field.status = Status::Conflicting;
                if !field.conflicts.contains(&c) {
                    field.conflicts.push(c);
                }
            }
        }
    }
}

fn conflict(other: &Field, detail: ConflictDetail) -> Conflict {
    Conflict {
        with: SourceRef {
            sheet: other.source.sheet.clone(),
            row: other.source.row,
        },
        detail,
    }
}

fn reverse(detail: ConflictDetail) -> ConflictDetail {
    match detail {
        ConflictDetail::Meaning { value, this, other } => ConflictDetail::Meaning {
            value,
            this: other,
            other: this,
        },
        ConflictDetail::Layout { this, other } => ConflictDetail::Layout {
            this: other,
            other: this,
        },
    }
}

/// Conflicts of `a` against `b`, written from `a`'s side.
pub fn compare(a: &Field, b: &Field) -> Vec<ConflictDetail> {
    let overlap = a.nibbles.iter().any(|n| b.nibbles.contains(n));
    if !overlap {
        return Vec::new();
    }
    if a.nibbles != b.nibbles {
        return vec![ConflictDetail::Layout {
            this: a.nibbles.clone(),
            other: b.nibbles.clone(),
        }];
    }
    let mut out = Vec::new();
    for va in &a.values {
        for vb in b
            .values
            .iter()
            .filter(|vb| same_value(&vb.value, &va.value))
        {
            if meanings_disagree(&va.meaning, &vb.meaning) {
                out.push(ConflictDetail::Meaning {
                    value: va.value.clone(),
                    this: va.meaning.clone(),
                    other: vb.meaning.clone(),
                });
            }
        }
    }
    out
}

fn same_value(a: &str, b: &str) -> bool {
    let trim = |s: &str| s.trim_start_matches('0').to_ascii_uppercase();
    trim(a) == trim(b)
}
