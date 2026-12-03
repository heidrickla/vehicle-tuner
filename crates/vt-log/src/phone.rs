//! The phone's sensor stream, format `vt-phone-sensors` version 1: newline-delimited JSON, one
//! object per line, named by `type`. Every line carries the phone's monotonic clock (`mono_ns`,
//! Android's elapsedRealtimeNanos) and its UTC (`utc_ms`) for the same instant.

use serde::Deserialize;

pub const FORMAT: &str = "vt-phone-sensors";
pub const VERSION: u32 = 1;

/// A line longer than this is not one the app writes; it is dropped whole.
pub const MAX_LINE: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PhoneLine {
    /// Sent each time the sensor session opens.
    Start {
        format: String,
        version: u32,
        app: String,
        model: String,
        mono_ns: i64,
        utc_ms: i64,
    },
    /// Which sensors are on and why the others are off; at start, on a change, and every 10 s.
    Sensors {
        mono_ns: i64,
        utc_ms: i64,
        sensors: Vec<SensorState>,
    },
    /// Samples of one motion sensor or the barometer: `[dt_us, value...]` after `mono_ns`.
    Batch {
        id: String,
        mono_ns: i64,
        utc_ms: i64,
        samples: Vec<Vec<f64>>,
    },
    /// One GNSS fix; `utc_ms` is the fix's own time.
    Fix(Fix),
    /// Satellites in view and used, and the mean C/N0 of those used.
    Gnss {
        mono_ns: i64,
        utc_ms: i64,
        in_view: u32,
        used: u32,
        #[serde(default)]
        cn0_used: Option<f64>,
    },
    /// Lines the phone could not send (no session, or the queue was full) since the last one.
    Dropped {
        mono_ns: i64,
        utc_ms: i64,
        lines: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SensorState {
    pub id: String,
    /// `on` or `off`.
    pub state: String,
    #[serde(default)]
    pub hz: Option<f64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Fix {
    pub mono_ns: i64,
    pub utc_ms: i64,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub acc_m: Option<f64>,
    #[serde(default)]
    pub alt_m: Option<f64>,
    #[serde(default)]
    pub vacc_m: Option<f64>,
    #[serde(default)]
    pub speed_mps: Option<f64>,
    #[serde(default)]
    pub speed_acc_mps: Option<f64>,
    #[serde(default)]
    pub bearing_deg: Option<f64>,
    #[serde(default)]
    pub bearing_acc_deg: Option<f64>,
    #[serde(default)]
    pub sats: Option<u32>,
}

/// A line of a type this reader does not know is not an error: a newer app may add types.
pub fn parse(line: &serde_json::Value) -> Option<PhoneLine> {
    PhoneLine::deserialize(line).ok()
}

/// Cuts a byte stream into lines. Chunks may split a line anywhere.
#[derive(Debug, Default)]
pub struct LineSplitter {
    partial: Vec<u8>,
    overflow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Line(String),
    /// A line over MAX_LINE, or not UTF-8, dropped; the text is its first bytes.
    Bad {
        why: &'static str,
        start: String,
    },
}

impl LineSplitter {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Piece> {
        let mut out = Vec::new();
        for &b in bytes {
            if b != b'\n' {
                if self.partial.len() < MAX_LINE {
                    self.partial.push(b);
                } else {
                    self.overflow = true;
                }
                continue;
            }
            let raw = std::mem::take(&mut self.partial);
            let start = String::from_utf8_lossy(&raw[..raw.len().min(80)]).into_owned();
            if std::mem::take(&mut self.overflow) {
                out.push(Piece::Bad {
                    why: "line too long",
                    start,
                });
            } else if !raw.iter().all(|b| b.is_ascii_whitespace()) {
                match String::from_utf8(raw) {
                    Ok(s) => out.push(Piece::Line(s.trim_end_matches('\r').to_string())),
                    Err(_) => out.push(Piece::Bad {
                        why: "not UTF-8",
                        start,
                    }),
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(s: &str) -> serde_json::Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn each_line_type_parses() {
        let fix = parse(&value(
            r#"{"type":"fix","mono_ns":5,"utc_ms":1761739244000,"lat":38.9,"lon":-94.6,"acc_m":3.8,"speed_mps":28.3,"speed_acc_mps":0.4,"sats":21}"#,
        ));
        let Some(PhoneLine::Fix(f)) = fix else {
            panic!("{fix:?}")
        };
        assert_eq!(
            (f.speed_mps, f.speed_acc_mps, f.sats),
            (Some(28.3), Some(0.4), Some(21))
        );
        assert_eq!(f.bearing_deg, None);
        let b = parse(&value(
            r#"{"type":"batch","id":"accel","mono_ns":10,"utc_ms":20,"samples":[[0,0.1,9.8,0.2],[10012,0.1,9.7,0.2]]}"#,
        ));
        assert!(
            matches!(b, Some(PhoneLine::Batch { ref id, ref samples, .. }) if id == "accel" && samples.len() == 2)
        );
        let s = parse(&value(
            r#"{"type":"sensors","mono_ns":1,"utc_ms":2,"sensors":[{"id":"gps","state":"off","why":"location permission refused"}]}"#,
        ));
        assert!(
            matches!(s, Some(PhoneLine::Sensors { ref sensors, .. }) if sensors[0].why.as_deref() == Some("location permission refused"))
        );
        assert!(matches!(
            parse(&value(
                r#"{"type":"dropped","mono_ns":1,"utc_ms":2,"lines":7}"#
            )),
            Some(PhoneLine::Dropped { lines: 7, .. })
        ));
        assert!(parse(&value(r#"{"type":"something-new","mono_ns":1}"#)).is_none());
        assert!(
            parse(&value(r#"{"type":"fix","mono_ns":1}"#)).is_none(),
            "a fix needs its position"
        );
    }

    #[test]
    fn lines_are_cut_across_chunks() {
        let mut s = LineSplitter::default();
        assert!(s.feed(b"{\"a\"").is_empty());
        assert_eq!(
            s.feed(b":1}\r\n\n{\"b\":2}\n{"),
            vec![
                Piece::Line("{\"a\":1}".into()),
                Piece::Line("{\"b\":2}".into())
            ]
        );
        assert_eq!(s.feed(b"}\n"), vec![Piece::Line("{}".into())]);
        assert!(matches!(
            s.feed(b"\xff\xfe\n")[0],
            Piece::Bad {
                why: "not UTF-8",
                ..
            }
        ));
    }

    #[test]
    fn an_overlong_line_is_dropped_and_the_next_is_kept() {
        let mut s = LineSplitter::default();
        let big = vec![b'x'; MAX_LINE + 10];
        assert!(s.feed(&big).is_empty());
        let out = s.feed(b"\n{}\n");
        assert!(matches!(
            out[0],
            Piece::Bad {
                why: "line too long",
                ..
            }
        ));
        assert_eq!(out[1], Piece::Line("{}".into()));
    }
}
