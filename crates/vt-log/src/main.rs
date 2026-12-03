//! vt-log: a read-only logging run of vehicle PIDs beside the phone's sensor stream, and the
//! speedometer summary of a recording.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufWriter};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use vt_diag::pids;
use vt_diag::profile::Profile;
use vt_link::relay::{self, RelayListener, RelayOptions};
use vt_link::replay::Recorder;
use vt_link::{Address, Link, Reset, Transport};
use vt_log::record::{self, Connect, Info, Options, Stream};
use vt_log::{entry, speedo};

const USAGE: &str = "usage:
  vt-log record <profile> <transport> [options]
  vt-log speedo <recording.log.jsonl> [options]
record options:
  --phone relay:HOST[:PORT]/SESSION  the phone's sensor session, attached read-only
  --pids 0D,0C            mode 01 PIDs to read, six per request (default 0D,0C)
  --interval-ms N         from one round of requests to the next (default 100)
  --duration-s N          stop after N seconds (default: when Enter is pressed)
  --out FILE              recording (default vt-log-<profile>-<UTC time>.log.jsonl); the adapter's
                          bytes go beside it as .replay.jsonl
  --no-replay             do not keep the adapter's bytes
  --token-file FILE       relay CLI token (default ~/.console-bridge/cli-token)
  --warm                  reset with ATWS in place of ATZ
  --vehicle-timeout-ms N  STPTO (default 300)
speedo options:
  --profile P             the profile whose tire value to compare with (default: the recording's);
                          taken only when the VIN the recording read is the profile's vehicle
  --tire-mm N             the set rolling circumference, in place of the profile's
  --band-kmh X            steady means the PCM's speed spreads at most X (default 1)
  --min-s N               for at least N seconds (default 10)
  --min-kmh X             and averages at least X (default 20)
  --min-covered-s N       GNSS and the PCM must cover N seconds of a stretch together (default 5)
  --max-fix-gap-s N       with no gap between fixes over N seconds (default 2)
  --clock-ms N            how far the phone's clock may run ahead of the desktop's (default 100)
  --max-pcm-spread-kmh X  no value when the PCM's mean over the covered interval ranges more
                          than X across the timing bounds (default 0.5)
No file is overwritten. Exit 0 done, 1 the run ended early (the recording says why) or the
VIN read is not the profile's vehicle, 2 usage or connection error.";

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let result = match raw.first().map(String::as_str) {
        Some("record") => parse_record(&raw[1..]).and_then(|a| record_cmd(&a).map_err(Fail::Run)),
        Some("speedo") => parse_speedo(&raw[1..]).and_then(|a| speedo_cmd(&a).map_err(Fail::Run)),
        _ => Err(Fail::Usage(String::new())),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(Fail::Usage(e)) => {
            if !e.is_empty() {
                eprintln!("vt-log: {e}");
            }
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(Fail::Run(e)) => {
            eprintln!("vt-log: {e}");
            ExitCode::from(2)
        }
    }
}

enum Fail {
    Usage(String),
    Run(String),
}

struct RecordArgs {
    profile: String,
    transport: String,
    phone: Option<String>,
    out: Option<PathBuf>,
    replay: bool,
    token_file: Option<PathBuf>,
    options: Options,
}

fn parse_record(raw: &[String]) -> Result<RecordArgs, Fail> {
    let usage = Fail::Usage;
    let mut positional = Vec::new();
    let mut a = RecordArgs {
        profile: String::new(),
        transport: String::new(),
        phone: None,
        out: None,
        replay: true,
        token_file: None,
        options: Options::default(),
    };
    let mut it = raw.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| usage(format!("{name} needs a value")))
        };
        match arg.as_str() {
            "--phone" => a.phone = Some(value("--phone")?),
            "--pids" => a.options.pids = parse_pids(&value("--pids")?).map_err(usage)?,
            "--interval-ms" => {
                let ms: u64 = number(&value("--interval-ms")?, "--interval-ms")?;
                a.options.interval = Duration::from_millis(ms);
            }
            "--duration-s" => {
                let s: u64 = number(&value("--duration-s")?, "--duration-s")?;
                a.options.duration = Some(Duration::from_secs(s));
            }
            "--out" => a.out = Some(value("--out")?.into()),
            "--no-replay" => a.replay = false,
            "--token-file" => a.token_file = Some(value("--token-file")?.into()),
            "--warm" => a.options.reset = Reset::Warm,
            "--vehicle-timeout-ms" => {
                a.options.vehicle_timeout_ms =
                    number::<u32>(&value("--vehicle-timeout-ms")?, "--vehicle-timeout-ms")
                        .ok()
                        .filter(|ms| (1..=5000).contains(ms))
                        .ok_or_else(|| usage("--vehicle-timeout-ms takes 1 to 5000".into()))?;
            }
            "-h" | "--help" => return Err(usage(String::new())),
            s if s.starts_with("--") => return Err(usage(format!("unknown option {s}"))),
            s => positional.push(s.to_string()),
        }
    }
    let [profile, transport] = <[String; 2]>::try_from(positional)
        .map_err(|_| usage("record takes a profile and a transport".into()))?;
    if let Some(p) = &a.phone
        && !matches!(Address::parse(p), Ok(Address::Relay { .. }))
    {
        return Err(usage(format!(
            "--phone {p:?} is not relay:host[:port]/session"
        )));
    }
    a.profile = profile;
    a.transport = transport;
    Ok(a)
}

fn number<T: std::str::FromStr>(s: &str, name: &str) -> Result<T, Fail> {
    s.parse()
        .map_err(|_| Fail::Usage(format!("{name} takes a number")))
}

/// Known PIDs only, each once, so every reply can be split by the table's lengths.
fn parse_pids(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let p = u8::from_str_radix(part.trim(), 16)
            .map_err(|_| format!("{part:?} is not a hex PID"))?;
        if pids::info(p).is_none() {
            let known: Vec<String> = pids::known().map(|i| format!("{:02X}", i.pid)).collect();
            return Err(format!(
                "PID {p:02X} is not in the table ({})",
                known.join(",")
            ));
        }
        if out.contains(&p) {
            return Err(format!("PID {p:02X} is listed twice"));
        }
        out.push(p);
    }
    Ok(out)
}

fn create_new(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))
}

fn token(args_file: Option<&Path>) -> Result<String, String> {
    let path = match args_file {
        Some(p) => p.to_path_buf(),
        None => relay::default_token_path().ok_or("no home directory for the CLI token")?,
    };
    relay::read_token(&path).map_err(|e| e.to_string())
}

fn record_cmd(a: &RecordArgs) -> Result<bool, String> {
    let profile = Profile::load(&a.profile).map_err(|e| e.to_string())?;
    let address = Address::parse(&a.transport)?;
    let out = a.out.clone().unwrap_or_else(|| {
        PathBuf::from(format!(
            "vt-log-{}-{}.log.jsonl",
            profile.id,
            vt_probe::compact_timestamp(vt_probe::now_unix())
        ))
    });
    let replay = a.replay.then(|| replay_path(&out));
    // The phone's session is tried once here so a wrong name or token stops the run before it starts.
    let phone: Option<Connect> = match &a.phone {
        None => None,
        Some(p) => {
            let Ok(Address::Relay { addr, session }) = Address::parse(p) else {
                return Err(format!("--phone {p:?} is not a relay address"));
            };
            let token = token(a.token_file.as_deref())?;
            let first = RelayListener::connect(&addr, &session, &token, RelayOptions::default())
                .map_err(|e| format!("cannot attach to the phone session {p}: {e}"))?;
            let mut first: Option<Box<dyn Stream>> = Some(Box::new(first));
            Some(Box::new(move || match first.take() {
                Some(s) => Ok(s),
                None => RelayListener::connect(&addr, &session, &token, RelayOptions::default())
                    .map(|l| Box::new(l) as Box<dyn Stream>),
            }))
        }
    };
    let transport = vt_link::open(&address, a.token_file.as_deref())
        .map_err(|e| format!("cannot open {}: {e}", a.transport))?;
    let log_file = create_new(&out)?;
    let transport: Box<dyn Transport> = match &replay {
        Some(path) => Box::new(Recorder::new(
            transport,
            Box::new(BufWriter::new(create_new(path)?)),
        )),
        None => transport,
    };
    let stop = Arc::new(AtomicBool::new(false));
    if a.options.duration.is_none() {
        eprintln!("recording to {}; press Enter to stop", out.display());
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut line = String::new();
            // End of input (no terminal) is not a stop; only a line is.
            if std::io::stdin()
                .lock()
                .read_line(&mut line)
                .is_ok_and(|n| n > 0)
            {
                stop.store(true, Ordering::SeqCst);
            }
        });
    }
    let mut link = Link::new(transport);
    let info = Info {
        tool: format!("vt-log {}", env!("CARGO_PKG_VERSION")),
        phone: a.phone.clone(),
        replay: replay.as_ref().map(|p| p.display().to_string()),
    };
    let mut w = BufWriter::new(log_file);
    let totals = record::run(&mut link, &profile, phone, &a.options, info, &mut w, stop)?;
    println!(
        "{} requests, {} values, {} phone lines ({} not JSON objects)",
        totals.requests, totals.values, totals.phone_lines, totals.phone_bad
    );
    if totals.dropped_entries > 0 || totals.dropped_relay_bytes > 0 {
        println!(
            "dropped while the recording lagged: {} phone entries, {} relay bytes (counted in the recording)",
            totals.dropped_entries, totals.dropped_relay_bytes
        );
    }
    if let Some(why) = &totals.aborted {
        println!("ended early: {why}");
    }
    if let Some(m) = &totals.vehicle {
        println!("not the profile's vehicle: {m}");
    }
    println!("recording: {}", out.display());
    if let Some(r) = &replay {
        println!("adapter bytes: {}", r.display());
    }
    Ok(totals.aborted.is_none() && totals.vehicle.is_none())
}

/// `x.log.jsonl` keeps its adapter bytes in `x.replay.jsonl`.
fn replay_path(out: &Path) -> PathBuf {
    let name = out
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name
        .strip_suffix(".log.jsonl")
        .or_else(|| name.strip_suffix(".jsonl"))
        .unwrap_or(&name);
    out.with_file_name(format!("{stem}.replay.jsonl"))
}

struct SpeedoArgs {
    log: PathBuf,
    profile: Option<String>,
    tire_mm: Option<f64>,
    settings: speedo::Settings,
}

fn parse_speedo(raw: &[String]) -> Result<SpeedoArgs, Fail> {
    let usage = Fail::Usage;
    let mut positional = Vec::new();
    let mut a = SpeedoArgs {
        log: PathBuf::new(),
        profile: None,
        tire_mm: None,
        settings: speedo::Settings::default(),
    };
    let mut it = raw.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| usage(format!("{name} needs a value")))
        };
        match arg.as_str() {
            "--profile" => a.profile = Some(value("--profile")?),
            "--tire-mm" => a.tire_mm = Some(number(&value("--tire-mm")?, "--tire-mm")?),
            "--band-kmh" => a.settings.band_kmh = number(&value("--band-kmh")?, "--band-kmh")?,
            "--min-s" => a.settings.min_secs = number(&value("--min-s")?, "--min-s")?,
            "--min-kmh" => a.settings.min_kmh = number(&value("--min-kmh")?, "--min-kmh")?,
            "--min-covered-s" => {
                a.settings.min_covered_secs = number(&value("--min-covered-s")?, "--min-covered-s")?
            }
            "--max-fix-gap-s" => {
                a.settings.max_fix_gap_secs = number(&value("--max-fix-gap-s")?, "--max-fix-gap-s")?
            }
            "--clock-ms" => a.settings.clock_ms = number(&value("--clock-ms")?, "--clock-ms")?,
            "--max-pcm-spread-kmh" => {
                a.settings.max_pcm_spread_kmh =
                    number(&value("--max-pcm-spread-kmh")?, "--max-pcm-spread-kmh")?
            }
            "-h" | "--help" => return Err(usage(String::new())),
            s if s.starts_with("--") => return Err(usage(format!("unknown option {s}"))),
            s => positional.push(s.to_string()),
        }
    }
    let [log] = <[String; 1]>::try_from(positional)
        .map_err(|_| usage("speedo takes one recording".into()))?;
    a.log = log.into();
    Ok(a)
}

fn speedo_cmd(a: &SpeedoArgs) -> Result<bool, String> {
    let text = std::fs::read_to_string(&a.log)
        .map_err(|e| format!("cannot read {}: {e}", a.log.display()))?;
    let entries = entry::parse_log(&text)?;
    let recorded = entries.iter().find_map(|e| match &e.body {
        entry::Body::Start { profile, .. } => Some(profile.clone()),
        _ => None,
    });
    // The VIN the run read; a recording made before the logger read one has none.
    let vin = entries.iter().find_map(|e| match &e.body {
        entry::Body::Vehicle { vin, .. } => vin.clone(),
        _ => None,
    });
    let tire = match (a.tire_mm, a.profile.as_ref().or(recorded.as_ref())) {
        (Some(t), _) => Some(t),
        (None, Some(p)) => {
            let profile = Profile::load(p).map_err(|e| e.to_string())?;
            match profile.check_vehicle(vin.as_deref()) {
                Ok(()) => profile.tire_circumference_mm.map(f64::from),
                Err(m) => {
                    println!(
                        "the profile's tire value is not taken: {m}; give --tire-mm for this vehicle"
                    );
                    None
                }
            }
        }
        (None, None) => None,
    };
    let report = speedo::report(&entries, tire, &a.settings)?;
    print!("{}", speedo::render(&report, &a.settings));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(s: &[&str]) -> Vec<String> {
        s.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn record_arguments_parse() {
        let a = parse_record(&strings(&[
            "ford-f150-2016",
            "relay:192.0.2.10/pixel-obd",
            "--phone",
            "relay:192.0.2.10/pixel-sensors",
            "--pids",
            "0d,0C,33",
            "--duration-s",
            "60",
        ]))
        .ok()
        .unwrap();
        assert_eq!(a.options.pids, vec![0x0D, 0x0C, 0x33]);
        assert_eq!(a.options.duration, Some(Duration::from_secs(60)));
        assert!(parse_record(&strings(&["p", "t", "--phone", "tcp:1.2.3.4:5"])).is_err());
        assert!(parse_record(&strings(&["p"])).is_err());
    }

    #[test]
    fn only_known_pids_once_are_taken() {
        assert!(parse_pids("0D,02").is_err());
        assert!(parse_pids("0D,0D").is_err());
        assert!(parse_pids("zz").is_err());
        assert_eq!(parse_pids("A6").unwrap(), vec![0xA6]);
    }

    #[test]
    fn the_adapter_bytes_sit_beside_the_recording() {
        assert_eq!(
            replay_path(Path::new("d/run.log.jsonl")),
            Path::new("d/run.replay.jsonl")
        );
        assert_eq!(
            replay_path(Path::new("run.jsonl")),
            Path::new("run.replay.jsonl")
        );
        assert_eq!(replay_path(Path::new("run")), Path::new("run.replay.jsonl"));
    }
}
