//! Decodes Ford's factory as-built file against the typed map and writes the decode page.
//! Usage: asbuilt-factory [ab] [map json] [markdown]; defaults are the repository's paths.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use asbuilt::decode::decode;
use asbuilt::factory;
use asbuilt::factory_doc::render;
use asbuilt::model::{self, DEFAULT_MAP};

const DEFAULT_AB: &str = "data/source/factory.ab";
const DEFAULT_OUTPUT: &str = "data/source/factory.md";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let ab = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_AB.to_string()));
    let map = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_MAP.to_string()));
    let output = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_OUTPUT.to_string()));
    match run(&ab, &map, &output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("asbuilt-factory: {e}");
            ExitCode::FAILURE
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(ab: &Path, map: &Path, output: &Path) -> Result<(), String> {
    let file = factory::parse(&read(ab)?).map_err(|e| format!("{}: {e}", ab.display()))?;
    let map = model::load_or_empty(map, "asbuilt-factory")?;
    let decoding = decode(&map, &file);
    std::fs::write(output, render(&file, &map, &decoding))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    let pass = file.lines.iter().filter(|l| l.checksum_ok()).count();
    let meaning = decoding
        .fields
        .iter()
        .filter(|f| f.meaning.has_meaning())
        .count();
    println!(
        "VIN {} lines {} checksum pass {pass}",
        file.vin,
        file.lines.len()
    );
    for c in &decoding.choices {
        println!("{} {}: {}", c.module, c.name, c.sheets.join(", "));
    }
    println!(
        "fields {} with meaning {meaning} without {} uncovered lines {}",
        decoding.fields.len(),
        decoding.fields.len() - meaning,
        decoding.uncovered.len()
    );
    println!("wrote {}", output.display());
    Ok(())
}
