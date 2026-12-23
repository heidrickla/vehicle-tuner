//! vt-probe: a first, read-only read of one vehicle into a JSON snapshot, recorded by default.

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use vt_diag::identity::Mismatch;
use vt_diag::profile::Profile;
use vt_link::replay::Recorder;
use vt_link::{Address, Link, Reset, Transport};
use vt_probe::snapshot::DtcsRecord;
use vt_probe::{Options, RunInfo, Snapshot, compact_timestamp, iso_timestamp, now_unix, run};

const USAGE: &str = "usage: vt-probe <profile> <transport> [options]
  <profile>    a built-in profile (ford-f150-2016) or a profile JSON file
  <transport>  tcp:HOST:PORT | serial:PORT[@BAUD] | relay:HOST[:PORT]/SESSION | replay:FILE
options:
  --out FILE              snapshot (default vt-probe-<profile>-<UTC time>.json)
  --record FILE           recording (default: the snapshot's name with .replay.jsonl)
  --no-record             do not record
  --token-file FILE       relay CLI token (default ~/.console-bridge/cli-token)
  --warm                  reset with ATWS in place of ATZ
  --vehicle-timeout-ms N  STPTO, the wait for a module's first frame (default 300)
  --listen-ms N           listening time per candidate bit rate (default 1500)
Neither file is overwritten. Exit 0 complete, 1 stopped early (the snapshot says why) or
the VIN read is not the profile's vehicle, 2 usage or connection error.";

struct Args {
    profile: String,
    transport: String,
    out: Option<PathBuf>,
    record: Option<PathBuf>,
    no_record: bool,
    token_file: Option<PathBuf>,
    options: Options,
}

fn parse_args(raw: &[String]) -> Result<Args, String> {
    let mut positional = Vec::new();
    let mut a = Args {
        profile: String::new(),
        transport: String::new(),
        out: None,
        record: None,
        no_record: false,
        token_file: None,
        options: Options::default(),
    };
    let mut it = raw.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match arg.as_str() {
            "--out" => a.out = Some(value("--out")?.into()),
            "--record" => a.record = Some(value("--record")?.into()),
            "--no-record" => a.no_record = true,
            "--token-file" => a.token_file = Some(value("--token-file")?.into()),
            "--warm" => a.options.reset = Reset::Warm,
            "--vehicle-timeout-ms" => {
                a.options.vehicle_timeout_ms = value("--vehicle-timeout-ms")?
                    .parse()
                    .ok()
                    .filter(|ms| (1..=5000).contains(ms))
                    .ok_or("--vehicle-timeout-ms takes 1 to 5000")?;
            }
            "--listen-ms" => {
                let ms: u64 = value("--listen-ms")?
                    .parse()
                    .map_err(|_| "--listen-ms takes milliseconds")?;
                a.options.listen = Duration::from_millis(ms);
            }
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => positional.push(s.to_string()),
        }
    }
    let [profile, transport] = <[String; 2]>::try_from(positional)
        .map_err(|_| "a profile and a transport are required".to_string())?;
    if a.no_record && a.record.is_some() {
        return Err("--record and --no-record conflict".into());
    }
    a.profile = profile;
    a.transport = transport;
    Ok(a)
}

fn create_new(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&raw) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("vt-probe: {e}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match probe(&args) {
        Ok((snapshot, vehicle)) if snapshot.aborted.is_none() && vehicle.is_ok() => {
            ExitCode::SUCCESS
        }
        Ok(_) => ExitCode::from(1),
        Err(e) => {
            eprintln!("vt-probe: {e}");
            ExitCode::from(2)
        }
    }
}

/// The snapshot, and whether the vehicle read is the one the profile describes.
type Probed = (Snapshot, Result<(), Mismatch>);

fn probe(args: &Args) -> Result<Probed, String> {
    let profile = Profile::load(&args.profile).map_err(|e| e.to_string())?;
    let address = Address::parse(&args.transport)?;
    let now = now_unix();
    let out = args.out.clone().unwrap_or_else(|| {
        PathBuf::from(format!(
            "vt-probe-{}-{}.json",
            profile.id,
            compact_timestamp(now)
        ))
    });
    let record = (!args.no_record).then(|| {
        args.record
            .clone()
            .unwrap_or_else(|| out.with_extension("replay.jsonl"))
    });
    let transport = vt_link::open(&address, args.token_file.as_deref())
        .map_err(|e| format!("cannot open {}: {e}", args.transport))?;
    // Both files are claimed before the first byte is sent, so a read always has somewhere to go.
    let snapshot_file =
        create_new(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let transport: Box<dyn Transport> = match &record {
        Some(path) => {
            let f =
                create_new(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
            Box::new(Recorder::new(transport, Box::new(BufWriter::new(f))))
        }
        None => transport,
    };
    let mut link = Link::new(transport);
    let info = RunInfo {
        taken_at: iso_timestamp(now),
        tool: format!("vt-probe {}", env!("CARGO_PKG_VERSION")),
        recording: record.as_ref().map(|p| p.display().to_string()),
    };
    let snapshot = run(&mut link, &profile, &args.options, info);
    let mut w = BufWriter::new(snapshot_file);
    serde_json::to_writer_pretty(&mut w, &snapshot)
        .map_err(|e| format!("writing {}: {e}", out.display()))?;
    w.flush()
        .map_err(|e| format!("writing {}: {e}", out.display()))?;
    let vehicle = profile.check_vehicle(snapshot.vehicle_vin().as_deref());
    summarise(&snapshot, &out, &vehicle);
    Ok((snapshot, vehicle))
}

fn summarise(s: &Snapshot, out: &Path, vehicle: &Result<(), Mismatch>) {
    if let Some(a) = &s.adapter {
        println!(
            "adapter: {} / {} / {}",
            a.elm.as_deref().unwrap_or("-"),
            a.firmware.as_deref().unwrap_or("-"),
            a.device.as_deref().unwrap_or("-")
        );
    }
    if let Some(v) = &s.vin {
        println!(
            "VIN: {}",
            v.value_text.as_deref().unwrap_or(&v.answer.outcome)
        );
    }
    for b in &s.buses {
        let baud = match b.baud {
            Some(r) => format!("{r} bit/s"),
            None if b.listens.is_empty() => "not selected".to_string(),
            None => {
                let heard: Vec<String> = b
                    .listens
                    .iter()
                    .map(|l| format!("{}: {} frames, {} errors", l.baud, l.frames, l.errors))
                    .collect();
                format!("no clean bit rate ({})", heard.join("; "))
            }
        };
        println!("bus {} (pins {}): {baud}", b.name, b.pins);
    }
    for m in &s.modules {
        let name = m.name.as_deref().unwrap_or("?");
        match &m.found_on {
            Some(bus) => println!(
                "  {name} {}: on {bus}, {} identification reads, {} as-built blocks, {}",
                m.request_id,
                m.identification.len(),
                m.as_built.len(),
                m.dtcs
                    .as_ref()
                    .map_or("no DTC report".to_string(), dtc_summary)
            ),
            None => println!(
                "  {name} {}: no answer on {:?}",
                m.request_id, m.tried_buses
            ),
        }
    }
    if let Some(why) = &s.aborted {
        println!("stopped early: {why}");
    }
    if let Err(m) = vehicle {
        println!("not the profile's vehicle: {m}");
    }
    println!("snapshot: {}", out.display());
    if let Some(r) = &s.recording {
        println!("recording: {r}");
    }
}

/// Mask FF returns every DTC a module supports, so only confirmed (bit 3) or pending (bit 2)
/// ones are faults; the rest are counted as supported.
fn dtc_summary(d: &DtcsRecord) -> String {
    let stored: Vec<&str> = d
        .records
        .iter()
        .filter(|r| u8::from_str_radix(&r.status, 16).is_ok_and(vt_diag::dtc::stored))
        .map(|r| r.code.as_str())
        .collect();
    if stored.is_empty() {
        format!("no stored DTCs ({} supported)", d.records.len())
    } else {
        format!(
            "{} stored DTCs {} ({} supported)",
            stored.len(),
            stored.join(" "),
            d.records.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &[&str]) -> Result<Args, String> {
        parse_args(&s.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn arguments_parse() {
        let a = args(&[
            "ford-f150-2016",
            "tcp:127.0.0.1:35000",
            "--warm",
            "--vehicle-timeout-ms",
            "200",
        ])
        .unwrap();
        assert_eq!(
            (a.profile.as_str(), a.transport.as_str()),
            ("ford-f150-2016", "tcp:127.0.0.1:35000")
        );
        assert_eq!(a.options.reset, Reset::Warm);
        assert_eq!(a.options.vehicle_timeout_ms, 200);
        assert!(args(&["ford-f150-2016"]).is_err());
        assert!(args(&["p", "t", "--no-record", "--record", "x"]).is_err());
        assert!(args(&["p", "t", "--vehicle-timeout-ms", "0"]).is_err());
        assert!(args(&["p", "t", "--bogus"]).is_err());
    }
}
