//! vt-probe: the first read of one vehicle and its snapshot, the module backup.

pub mod probe;
pub mod snapshot;

pub use probe::{Options, RunInfo, run, run_with, select_bus};
pub use snapshot::Snapshot;

use std::time::{SystemTime, UNIX_EPOCH};

/// The calendar fields of a Unix time, UTC (Howard Hinnant's civil_from_days).
pub fn utc_fields(unix_secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rem / 3600, rem % 3600 / 60, rem % 60)
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `2026-10-28T14:03:09Z`.
pub fn iso_timestamp(unix_secs: i64) -> String {
    let (y, mo, d, h, mi, s) = utc_fields(unix_secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

/// `20261028T140309Z`, for file names.
pub fn compact_timestamp(unix_secs: i64) -> String {
    let (y, mo, d, h, mi, s) = utc_fields(unix_secs);
    format!("{y:04}{mo:02}{d:02}T{h:02}{mi:02}{s:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(iso_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_timestamp(1_791_939_723), "2026-10-14T01:02:03Z");
        assert_eq!(compact_timestamp(951_782_400), "20000229T000000Z");
    }
}
