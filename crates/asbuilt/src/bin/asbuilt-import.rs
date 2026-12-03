//! Reads the FORScan as-built spreadsheet and writes the typed map as JSON.
//! Usage: asbuilt-import [xlsx] [json]; defaults are the repository's data paths.

use std::path::PathBuf;
use std::process::ExitCode;

use asbuilt::build::build;
use asbuilt::model::{AsBuiltMap, DEFAULT_MAP, Status};
use asbuilt::workbook;

const DEFAULT_INPUT: &str = "data/source/FORScan2015-2020F150s-Livnitup.xlsx";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_INPUT.to_string()));
    let output = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_MAP.to_string()));
    match run(&input, &output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("asbuilt-import: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(input: &std::path::Path, output: &std::path::Path) -> Result<(), String> {
    let grids = workbook::read(input)?;
    let file_name = input
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let map = build(&grids, &file_name);
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(&map).map_err(|e| e.to_string())?;
    std::fs::write(output, json + "\n").map_err(|e| format!("{}: {e}", output.display()))?;
    print_report(&map);
    println!("wrote {}", output.display());
    Ok(())
}

fn print_report(map: &AsBuiltMap) {
    println!(
        "{:<24} {:>5} {:>7} {:>9}  status",
        "sheet", "rows", "parsed", "unparsed"
    );
    for s in &map.sheets {
        let status = match s.status {
            Status::Current => "current".to_string(),
            _ => format!(
                "superseded by {}",
                s.superseded_by.as_deref().unwrap_or("?")
            ),
        };
        println!(
            "{:<24} {:>5} {:>7} {:>9}  {status}",
            s.name, s.rows, s.rows_parsed, s.rows_unparsed
        );
    }
    let rows: usize = map.sheets.iter().map(|s| s.rows).sum();
    let parsed: usize = map.sheets.iter().map(|s| s.rows_parsed).sum();
    let unparsed: usize = map.sheets.iter().map(|s| s.rows_unparsed).sum();
    let blocks: usize = map.modules.iter().map(|m| m.blocks.len()).sum();
    let fields: usize = map
        .modules
        .iter()
        .flat_map(|m| &m.blocks)
        .map(|b| b.fields.len())
        .sum();
    let conflicting = map
        .modules
        .iter()
        .flat_map(|m| &m.blocks)
        .flat_map(|b| &b.fields)
        .filter(|f| f.status == Status::Conflicting)
        .count();
    println!("{:<24} {:>5} {:>7} {:>9}", "total", rows, parsed, unparsed);
    println!(
        "modules {} blocks {} fields {} (conflicting {}) recipes {} procedures {} examples {} tire sizes {} tables {}",
        map.modules.len(),
        blocks,
        fields,
        conflicting,
        map.recipes.len(),
        map.procedures.len(),
        map.examples.len(),
        map.tire_sizes.len(),
        map.tables.len()
    );
}
