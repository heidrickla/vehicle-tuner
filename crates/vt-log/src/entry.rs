//! The log recording, format `vt-log` version 2: JSON Lines, one entry per line, each stamped
//! `utc_ms` on the desktop's clock when it was taken (a PID read at the middle of its request,
//! with the request's round trip beside it; a phone line when it arrived). Phone lines keep the
//! phone's own clocks inside `line`.

use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "vt-log";
/// Version 2 added the `vehicle` entry. A reader takes every version up to its own and refuses a
/// later one by its version, before any entry it does not know. Version 1 files that hold a
/// `vehicle` entry (written by three local builds on 2026-11-16 before the bump) read as well:
/// the entry is the same, so nothing would be gained by refusing them.
pub const VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub utc_ms: i64,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Body {
    Start {
        format: String,
        version: u32,
        tool: String,
        profile: String,
        transport: String,
        phone: Option<String>,
        pids: Vec<String>,
        replay: Option<String>,
    },
    /// Which vehicle the recording is of, read once the link is set up, before the first PID
    /// (`vt_diag::identity::identify`). `outcome` is the OBD ECU's answer to 09 02, as for a
    /// PID; `vin` is the VIN the recording names, the PCM's or the one its modules agree on.
    Vehicle {
        outcome: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vin: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// Each module on the OBD bus asked for F190 when the PCM gave no well-formed VIN.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        modules: Vec<ModuleVin>,
    },
    /// One mode 01 request: `outcome` is value, no-data, negative, pending-unresolved or error.
    Pid {
        request: String,
        outcome: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        values: Vec<PidEntry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nrc: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// From the request going out to its reply coming back; the reading was taken in it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rtt_ms: Option<i64>,
    },
    /// A phone line as it came, so nothing the reader does not know is lost.
    Phone {
        line: serde_json::Value,
    },
    /// A phone line that was not a JSON object; its first bytes only.
    PhoneBad {
        why: String,
        start: String,
    },
    Note {
        text: String,
    },
    /// What a bounded queue on the phone's side dropped since the last such entry: `relay`
    /// counts DATA frames and their bytes, `recorder` entries and their line bytes.
    Dropped {
        queue: String,
        items: u64,
        bytes: u64,
    },
    End {
        why: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleVin {
    /// The module's response ID.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PidEntry {
    pub pid: String,
    pub value: f64,
    pub unit: String,
}

pub fn encode(e: &Entry) -> String {
    // Strings, numbers and JSON values always serialise.
    serde_json::to_string(e).unwrap_or_default()
}

/// Reads a recording; a line that does not parse is reported with its number, and a start entry
/// of another format or a later version is refused. A recording cut short by a dropped run is
/// read up to its last whole line.
pub fn parse_log(text: &str) -> Result<Vec<Entry>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // The start entry comes first, so a later version is named before its new entries.
        if let Ok(serde_json::Value::Object(o)) = serde_json::from_str(line)
            && o.get("kind").and_then(|k| k.as_str()) == Some("start")
        {
            let format = o.get("format").and_then(|f| f.as_str()).unwrap_or("");
            let version = o.get("version").and_then(serde_json::Value::as_u64);
            if format != FORMAT || !version.is_some_and(|v| (1..=u64::from(VERSION)).contains(&v)) {
                return Err(format!(
                    "log line {}: a {format} recording of version {}; this build reads {FORMAT} versions 1 to {VERSION}",
                    i + 1,
                    version.map_or("none".to_string(), |v| v.to_string())
                ));
            }
        }
        match serde_json::from_str::<Entry>(line) {
            Ok(e) => out.push(e),
            // The last line of a killed run may be half written.
            Err(_) if i + 1 == lines.len() && !text.ends_with('\n') => break,
            Err(e) => return Err(format!("log line {}: {e}", i + 1)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_round_trip() {
        let e = Entry {
            utc_ms: 1_761_739_200_000,
            body: Body::Pid {
                request: "010D".into(),
                outcome: "value".into(),
                values: vec![PidEntry {
                    pid: "0D".into(),
                    value: 102.0,
                    unit: "km/h".into(),
                }],
                nrc: None,
                error: None,
                rtt_ms: Some(180),
            },
        };
        let line = encode(&e);
        assert_eq!(
            line,
            r#"{"utc_ms":1761739200000,"kind":"pid","request":"010D","outcome":"value","values":[{"pid":"0D","value":102.0,"unit":"km/h"}],"rtt_ms":180}"#
        );
        assert_eq!(parse_log(&line).unwrap(), vec![e]);
        let p = Entry {
            utc_ms: 3,
            body: Body::Phone {
                line: serde_json::json!({"type":"fix","lat":1}),
            },
        };
        assert_eq!(parse_log(&encode(&p)).unwrap(), vec![p]);
    }

    #[test]
    fn a_half_written_last_line_is_dropped_and_others_are_errors() {
        let good = encode(&Entry {
            utc_ms: 1,
            body: Body::Note { text: "x".into() },
        });
        assert_eq!(
            parse_log(&format!("{good}\n{{\"utc_ms\":2,\"ki"))
                .unwrap()
                .len(),
            1
        );
        let e = parse_log(&format!("{{\"utc_ms\":2,\"ki\n{good}\n")).unwrap_err();
        assert!(e.starts_with("log line 1:"), "{e}");
    }

    #[test]
    fn version_1_recordings_read_and_a_later_version_is_refused_by_its_version() {
        let start = |v: u32| {
            format!(
                r#"{{"utc_ms":1,"kind":"start","format":"vt-log","version":{v},"tool":"t","profile":"p","transport":"replay:x","phone":null,"pids":["0D"],"replay":null}}"#
            )
        };
        let pid = r#"{"utc_ms":2,"kind":"pid","request":"010D","outcome":"no-data","values":[]}"#;
        assert_eq!(
            parse_log(&format!("{}\n{pid}\n", start(1))).unwrap().len(),
            2
        );
        let vehicle =
            r#"{"utc_ms":2,"kind":"vehicle","outcome":"value","vin":"1FTEW1CP4GKF12345"}"#;
        assert_eq!(
            parse_log(&format!("{}\n{vehicle}\n", start(2)))
                .unwrap()
                .len(),
            2
        );
        // A later recording is refused at its start line, before an entry this build lacks.
        let e = parse_log(&format!(
            "{}\n{{\"utc_ms\":2,\"kind\":\"new\"}}\n",
            start(3)
        ))
        .unwrap_err();
        assert!(
            e.starts_with("log line 1:") && e.contains("version 3"),
            "{e}"
        );
        let other = start(1).replace("vt-log", "vt-probe-snapshot");
        assert!(parse_log(&other).is_err());
    }
}
