//! Compares a vt-probe snapshot's as-built lines with Ford's factory file and prints the
//! differences. The snapshot's VIN must be the factory file's: another vehicle's read, or one
//! with no VIN, would list every difference between two vehicles as a change.
//! Usage: asbuilt-diff <snapshot json> [ab] [map json]; defaults are the repository's paths.
//! Exit 0 when the read matches the factory file, 1 when it differs, 2 on an error or when the
//! snapshot is not the factory file's vehicle.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use asbuilt::diff::{Diff, diff, parse_read_line};
use asbuilt::factory::{self, Line};
use asbuilt::factory_doc::meaning_text;
use asbuilt::model::{self, DEFAULT_MAP};

const DEFAULT_AB: &str = "data/source/factory.ab";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(snapshot) = args.next().map(PathBuf::from) else {
        eprintln!("usage: asbuilt-diff <snapshot json> [ab] [map json]");
        return ExitCode::from(2);
    };
    let ab = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_AB.to_string()));
    let map = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_MAP.to_string()));
    match run(&snapshot, &ab, &map) {
        Ok(d) => {
            print!("{}", render(&d));
            if d.changed.is_empty() && d.only_in_factory.is_empty() && d.only_in_read.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("asbuilt-diff: {e}");
            ExitCode::from(2)
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(snapshot: &Path, ab: &Path, map: &Path) -> Result<Diff, String> {
    let file = factory::parse(&read(ab)?).map_err(|e| format!("{}: {e}", ab.display()))?;
    let map = model::load_or_empty(map, "asbuilt-diff")?;
    let (vin, lines) =
        snapshot_read(&read(snapshot)?).map_err(|e| format!("{}: {e}", snapshot.display()))?;
    if file.vin.is_empty() {
        return Err(format!("{}: no VIN", ab.display()));
    }
    vt_diag::identity::check(&file.vin, vin.as_deref()).map_err(|m| {
        format!(
            "{} is not the vehicle of {}: {m}",
            snapshot.display(),
            ab.display()
        )
    })?;
    Ok(diff(&map, &file, &lines))
}

/// The VIN the read names (the PCM's, else the modules' agreed F190) and the as-built lines of every module
/// (`modules[].as_built[].lines[]`) in a snapshot.
fn snapshot_read(json: &str) -> Result<(Option<String>, Vec<Line>), String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if v["format"] != "vt-probe-snapshot" {
        return Err("not a vt-probe snapshot".into());
    }
    let modules = v["modules"].as_array().ok_or("no modules")?;
    // Each module's F190, keyed by its response ID so a module counts once.
    let module_vins = modules.iter().flat_map(|m| {
        let id = m["response_id"].as_str().unwrap_or("");
        m["identification"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["did"] == "F190")
            .filter_map(move |r| r["value_text"].as_str().map(|v| (id, v)))
    });
    let vin = vt_diag::identity::vin_of(v["vin"]["value_text"].as_str(), module_vins);
    let mut out = Vec::new();
    for module in modules {
        for block in module["as_built"].as_array().into_iter().flatten() {
            for line in block["lines"].as_array().into_iter().flatten() {
                out.push(parse_read_line(line.as_str().ok_or("a line is not text")?)?);
            }
        }
    }
    Ok((vin, out))
}

fn render(d: &Diff) -> String {
    let mut out = format!(
        "{} lines match the factory file, {} differ.\n",
        d.same,
        d.changed.len()
    );
    for c in &d.changed {
        out.push_str(&format!(
            "\n{}: factory {}, read {}\n",
            c.label, c.factory, c.read
        ));
        if c.fields.is_empty() {
            out.push_str("  no field on the chosen sheet covers the changed digits\n");
        }
        for f in &c.fields {
            out.push_str(&format!(
                "  {} `{}`: {} ({}) to {} ({}) [{}]\n",
                f.name,
                f.mask,
                f.factory_digits.as_deref().unwrap_or("-"),
                meaning_text(&f.factory_meaning),
                f.read_digits.as_deref().unwrap_or("-"),
                meaning_text(&f.read_meaning),
                f.source
            ));
        }
    }
    let list = |out: &mut String, what: &str, labels: &[String]| {
        if !labels.is_empty() {
            out.push_str(&format!("\n{what}: {}\n", by_block(labels).join(", ")));
        }
    };
    list(&mut out, "Only in the factory file", &d.only_in_factory);
    list(&mut out, "Only in the read", &d.only_in_read);
    list(&mut out, "Read lines with a bad checksum", &d.bad_checksums);
    out
}

/// Labels grouped by module and block: "727-05 (2 lines)".
fn by_block(labels: &[String]) -> Vec<String> {
    let mut groups: Vec<(&str, usize)> = Vec::new();
    for l in labels {
        let block = l.get(..6).unwrap_or(l);
        match groups.last_mut() {
            Some((b, n)) if *b == block => *n += 1,
            _ => groups.push((block, 1)),
        }
    }
    groups
        .into_iter()
        .map(|(b, n)| format!("{b} ({n} line{})", if n == 1 { "" } else { "s" }))
        .collect()
}
