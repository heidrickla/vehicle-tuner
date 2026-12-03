//! The speedometer check from a recording: stretches where the PCM's speed (PID 0D) holds
//! within a band for long enough, and for each the GNSS speed over the part of it the fixes
//! cover, and the tire circumference that would make the PCM read it.
//!
//! The PCM's speed is wheel turns times the circumference it is set to, so the true
//! circumference is the set one times GNSS speed over PCM speed. That holds only with both
//! speeds taken over one interval on one time base, so a value is given only when the
//! recording shows it:
//! - A PCM reading is stamped on the desktop's clock at the middle of its request, but was taken
//!   somewhere in that request's round trip; a stretch counts from its first reply to its last
//!   request.
//! - A fix carries the phone's UTC (GNSS time), taken as good: both clocks keep network time. No
//!   fix reaches the desktop before it is taken, so the phone runs behind the desktop by at most
//!   the least arrival lag seen; it is allowed to run ahead by `clock_ms`. A fix counts only when
//!   every desktop time it could have lies inside the stretch.
//! - The fixes must cover what is left with no gap over `max_fix_gap_secs`, for at least
//!   `min_covered_secs` and with `min_fixes`; the longest run that does is the covered interval.
//! - The GNSS mean is over that run. Where the run lies on the desktop's clock is known only
//!   within the clock bounds, and each PCM reading's time only within its round trip, so the
//!   PCM's mean over it is an envelope over every alignment the bounds allow; one wider than
//!   `max_pcm_spread_kmh` gives no value.
//! - PID 0D is whole km/h, so the range takes the envelope's edges as uncertain by half a step,
//!   and GNSS by the mean of its fixes' speed accuracies. A fix with none leaves the value unranged.
//!   An envelope whose low edge is within that half step of zero bounds no ratio, so gives no value.
//! - Settings and round trips that would widen these bounds (negative or not finite) are refused
//!   by `report` itself, whoever calls it, as is a fix whose speed or speed accuracy is negative
//!   or not finite; a value or range that is still not finite and ordered is never printed.

use crate::entry::{Body, Entry};
use crate::phone::{self, PhoneLine};

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// Largest spread of the PCM's speed within a stretch.
    pub band_kmh: f64,
    pub min_secs: f64,
    /// Stretches slower than this are skipped; standing still says nothing about the tires.
    pub min_kmh: f64,
    /// A longer gap between PCM samples ends a stretch: nothing is known in it.
    pub max_gap_secs: f64,
    /// A covered interval with fewer GNSS fixes gives no value.
    pub min_fixes: usize,
    /// A longer gap between fixes ends a covered interval.
    pub max_fix_gap_secs: f64,
    /// The shortest interval both sides must cover for a value.
    pub min_covered_secs: f64,
    /// How far the phone's clock may run ahead of the desktop's.
    pub clock_ms: i64,
    /// The widest the PCM's mean over the covered interval may range across the timing bounds.
    pub max_pcm_spread_kmh: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            band_kmh: 1.0,
            min_secs: 10.0,
            min_kmh: 20.0,
            max_gap_secs: 2.0,
            min_fixes: 5,
            max_fix_gap_secs: 2.0,
            min_covered_secs: 5.0,
            clock_ms: 100,
            max_pcm_spread_kmh: 0.5,
        }
    }
}

impl Settings {
    /// A negative or non-finite setting would move the bounds a value rests on, so `report`
    /// refuses one from any caller.
    pub fn check(&self) -> Result<(), String> {
        let reals = [
            ("band_kmh", self.band_kmh),
            ("min_secs", self.min_secs),
            ("min_kmh", self.min_kmh),
            ("max_gap_secs", self.max_gap_secs),
            ("max_fix_gap_secs", self.max_fix_gap_secs),
            ("min_covered_secs", self.min_covered_secs),
            ("max_pcm_spread_kmh", self.max_pcm_spread_kmh),
        ];
        if let Some((name, v)) = reals.iter().find(|(_, v)| !(v.is_finite() && *v >= 0.0)) {
            return Err(format!(
                "{name} must be a finite number, 0 or more, not {v}"
            ));
        }
        if self.clock_ms < 0 {
            return Err(format!("clock_ms must be 0 or more, not {}", self.clock_ms));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// The middle of its request, on the desktop's clock.
    pub utc_ms: i64,
    pub kmh: f64,
    /// The request's round trip, when the recording gives it.
    pub rtt_ms: Option<i64>,
}

impl Sample {
    /// When the reading may have been taken: from the request going out to its reply coming
    /// back, with a millisecond more for the clock's truncation. None with no round trip, or
    /// with a negative one, which no clock measures and which would turn the span inside out.
    pub fn taken(&self) -> Option<(i64, i64)> {
        let r = self.rtt_ms.filter(|r| *r >= 0)?;
        let sent = self.utc_ms.checked_sub(r / 2)?;
        Some((sent, sent.checked_add(r)?.checked_add(1)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpsSample {
    /// The fix's own time, on the phone's clock.
    pub utc_ms: i64,
    pub kmh: f64,
    pub acc_kmh: Option<f64>,
    /// When it reached the desktop, on the desktop's clock.
    pub received_ms: i64,
}

/// What the fixes' arrival says about the two clocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// The least of arrival time minus fix time: the phone is at most this far behind.
    pub least_lag_ms: i64,
    pub median_lag_ms: i64,
    /// How far ahead the phone is allowed to be (the setting).
    pub ahead_ms: i64,
}

impl Clock {
    /// False when a fix arrived before it was taken by more than the phone may be ahead.
    pub fn agrees(&self) -> bool {
        self.least_lag_ms >= -self.ahead_ms
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    pub start_ms: i64,
    pub end_ms: i64,
    pub pcm_samples: usize,
    pub pcm_mean: f64,
    pub pcm_min: f64,
    pub pcm_max: f64,
    /// The longest round trip among its requests.
    pub rtt_max_ms: Option<i64>,
    /// Where a fix's own time must fall to count, after the timing bounds.
    pub window: Option<(i64, i64)>,
    pub covered: Option<Covered>,
    pub implied: Option<Implied>,
    /// What kept a value, or its range, from this stretch.
    pub limits: Vec<Limit>,
}

/// The interval the fixes cover with no long gap, and both sides' speed over it.
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// The first and last fix, on the phone's clock.
    pub from_ms: i64,
    pub to_ms: i64,
    pub fixes: usize,
    pub gps_mean: f64,
    pub gps_min: f64,
    pub gps_max: f64,
    /// Mean of the speed accuracies the fixes give.
    pub acc_mean: Option<f64>,
    /// Fixes that give no speed accuracy.
    pub acc_missing: usize,
    /// PCM readings that may have been taken inside it, at some alignment the bounds allow.
    pub pcm_samples: usize,
    /// The lowest and highest the PCM's mean over it can be across those alignments.
    pub pcm_low: f64,
    pub pcm_high: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Implied {
    pub mm: f64,
    /// None when a fix gives no speed accuracy.
    pub range: Option<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Limit {
    /// The recording has no round trip for a PCM request, so its time is not bounded.
    NoRoundTrip,
    /// The recording gives a negative round trip, so that request's time is not bounded.
    BadRoundTrip {
        rtt_ms: i64,
    },
    /// A fix arrived `least_lag_ms` after its own time, below `-ahead_ms`.
    Clocks {
        least_lag_ms: i64,
        ahead_ms: i64,
    },
    /// The timing bounds left `left_ms` of the stretch for fixes.
    Timing {
        left_ms: i64,
        need_ms: i64,
    },
    NoFixes,
    /// The longest interval fixes cover without a long gap.
    Coverage {
        covered_ms: i64,
        need_ms: i64,
    },
    TooFewFixes {
        fixes: usize,
        need: usize,
    },
    /// At some alignment the bounds allow, no PCM reading lies surely inside the covered interval.
    PcmUnsure,
    /// The PCM's mean over the covered interval ranges this far across the timing bounds.
    PcmSpread {
        low: f64,
        high: f64,
    },
    /// The envelope's low edge is within the PCM's half step of zero.
    PcmTooSlow {
        low: f64,
    },
    /// The value or its range came out not finite, not positive, or out of order.
    Unbounded {
        mm: f64,
        range: Option<(f64, f64)>,
    },
    /// The range is unavailable.
    NoAccuracy {
        missing: usize,
        of: usize,
    },
}

impl Limit {
    pub fn text(&self, s: &Settings) -> String {
        match self {
            Limit::NoRoundTrip => {
                "the recording gives no round trip for the PCM's requests, so their times are not bounded".into()
            }
            Limit::BadRoundTrip { rtt_ms } => format!(
                "the recording gives a round trip of {rtt_ms} ms, which no clock measures, so the PCM's times are not bounded"
            ),
            Limit::Clocks {
                least_lag_ms,
                ahead_ms,
            } => format!(
                "the clocks disagree: a fix reached the desktop {} ms before its GNSS time, and the phone may be at most {ahead_ms} ms ahead",
                -least_lag_ms
            ),
            Limit::Timing { left_ms, need_ms } => format!(
                "the timing bounds leave {:.1} s of the stretch for fixes, under the {:.1} s needed",
                secs(*left_ms),
                secs(*need_ms)
            ),
            Limit::NoFixes => "no GNSS fix with speed falls inside the timing bounds".into(),
            Limit::Coverage { covered_ms, need_ms } => format!(
                "GNSS fixes cover {:.1} s of it with no gap over {:.1} s, under the {:.1} s needed",
                secs(*covered_ms),
                s.max_fix_gap_secs,
                secs(*need_ms)
            ),
            Limit::TooFewFixes { fixes, need } => {
                format!("{fixes} fixes cover it, under the {need} needed")
            }
            Limit::PcmUnsure => "at some clock offset the bounds allow, no PCM reading lies surely inside the covered interval".into(),
            Limit::PcmSpread { low, high } => format!(
                "the PCM's mean over the covered interval lies anywhere from {low:.2} to {high:.2} km/h across the timing bounds, wider than the {:.2} km/h allowed",
                s.max_pcm_spread_kmh
            ),
            Limit::PcmTooSlow { low } => format!(
                "the PCM's mean over the covered interval may be as low as {low:.2} km/h, within its {HALF_STEP_KMH} km/h half step of zero, so no ratio bounds the tire"
            ),
            Limit::Unbounded { mm, range } => format!(
                "the implied value ({mm} mm, range {range:?}) is not a finite positive value inside an ordered range"
            ),
            Limit::NoAccuracy { missing, of } => {
                format!("range unavailable: {missing} of {of} fixes give no speed accuracy")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub profile: Option<String>,
    pub tire_mm: Option<f64>,
    pub pcm_samples: usize,
    pub gps_fixes: usize,
    /// Fixes left out because their speed or speed accuracy is negative or not finite.
    pub bad_fixes: usize,
    pub clock: Option<Clock>,
    pub stretches: Vec<Stretch>,
}

fn secs(ms: i64) -> f64 {
    ms as f64 / 1000.0
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = v.fold((0.0, 0usize), |(s, n), x| (s + x, n + 1));
    sum / n as f64
}

fn min_max(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
        (lo.min(x), hi.max(x))
    })
}

/// A speed or accuracy is a magnitude: one negative or not finite says the fix is not sound.
fn magnitude(v: f64) -> Option<f64> {
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// The fix's speed and speed accuracy in km/h; the outer None when either is not a magnitude.
fn fix_speed(mps: f64, acc_mps: Option<f64>) -> Option<(f64, Option<f64>)> {
    let kmh = magnitude(mps * 3.6)?;
    match acc_mps {
        None => Some((kmh, None)),
        Some(a) => Some((kmh, Some(magnitude(a * 3.6)?))),
    }
}

/// The PCM's 0D readings and the phone's fixes with speed, from a recording, and how many fixes
/// were left out for a speed or speed accuracy that is negative or not finite.
pub fn samples(entries: &[Entry]) -> (Vec<Sample>, Vec<GpsSample>, usize) {
    let mut pcm = Vec::new();
    let mut gps = Vec::new();
    let mut bad = 0;
    for e in entries {
        match &e.body {
            Body::Pid { values, rtt_ms, .. } => {
                for v in values.iter().filter(|v| v.pid == "0D") {
                    pcm.push(Sample {
                        utc_ms: e.utc_ms,
                        kmh: v.value,
                        rtt_ms: *rtt_ms,
                    });
                }
            }
            Body::Phone { line } => {
                if let Some(PhoneLine::Fix(f)) = phone::parse(line)
                    && let Some(mps) = f.speed_mps
                {
                    match fix_speed(mps, f.speed_acc_mps) {
                        Some((kmh, acc_kmh)) => gps.push(GpsSample {
                            utc_ms: f.utc_ms,
                            kmh,
                            acc_kmh,
                            received_ms: e.utc_ms,
                        }),
                        None => bad += 1,
                    }
                }
            }
            _ => {}
        }
    }
    pcm.sort_by_key(|s| s.utc_ms);
    gps.sort_by_key(|s| s.utc_ms);
    (pcm, gps, bad)
}

/// Greedy from the earliest sample: the longest run from each start that stays in the band
/// with no gap; one long enough and fast enough is kept and the search goes on after it.
pub fn steady_stretches(pcm: &[Sample], s: &Settings) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let gap_ms = (s.max_gap_secs * 1000.0) as i64;
    let mut i = 0;
    while i < pcm.len() {
        let (mut lo, mut hi) = (pcm[i].kmh, pcm[i].kmh);
        let mut j = i;
        while let Some(next) = pcm.get(j + 1) {
            let (nlo, nhi) = (lo.min(next.kmh), hi.max(next.kmh));
            if next.utc_ms - pcm[j].utc_ms > gap_ms || nhi - nlo > s.band_kmh + 1e-9 {
                break;
            }
            (lo, hi) = (nlo, nhi);
            j += 1;
        }
        let secs = (pcm[j].utc_ms - pcm[i].utc_ms) as f64 / 1000.0;
        let mean = mean(pcm[i..=j].iter().map(|p| p.kmh));
        if secs >= s.min_secs && mean >= s.min_kmh {
            out.push((i, j));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// PID 0D is whole km/h, so a reading stands for anything within half a km/h of it.
pub const HALF_STEP_KMH: f64 = 0.5;

/// The set circumference times GNSS over PCM, the PCM's speed taken at the middle of its
/// envelope; with a GNSS accuracy, the range from the envelope's edges with the PCM's half step
/// and that accuracy, taken the worst way round. Refused when the envelope reaches the half step
/// of zero, and when what comes out is not a finite positive value inside an ordered range.
pub fn implied(
    tire_mm: f64,
    (pcm_low, pcm_high): (f64, f64),
    gps_kmh: f64,
    gps_acc_kmh: Option<f64>,
) -> Result<Implied, Limit> {
    if pcm_low.is_nan() || pcm_low <= HALF_STEP_KMH {
        return Err(Limit::PcmTooSlow { low: pcm_low });
    }
    let mm = tire_mm * gps_kmh / ((pcm_low + pcm_high) / 2.0);
    let range = gps_acc_kmh.map(|acc| {
        (
            tire_mm * (gps_kmh - acc) / (pcm_high + HALF_STEP_KMH),
            tire_mm * (gps_kmh + acc) / (pcm_low - HALF_STEP_KMH),
        )
    });
    let holds = |(lo, hi): (f64, f64)| lo.is_finite() && hi.is_finite() && lo <= mm && mm <= hi;
    if !(mm.is_finite() && mm > 0.0 && range.is_none_or(holds)) {
        return Err(Limit::Unbounded { mm, range });
    }
    Ok(Implied { mm, range })
}

/// The clocks as the fixes' arrival shows them, or None with no fixes.
pub fn clock(gps: &[GpsSample], s: &Settings) -> Option<Clock> {
    let mut lags: Vec<i64> = gps
        .iter()
        .map(|g| g.received_ms.saturating_sub(g.utc_ms))
        .collect();
    lags.sort_unstable();
    Some(Clock {
        least_lag_ms: *lags.first()?,
        median_lag_ms: lags[lags.len() / 2],
        ahead_ms: s.clock_ms,
    })
}

/// The longest run of fixes with no long gap that spans the time needed and holds the fixes
/// needed, as indexes into `fixes`. When none does, the nearest miss: a run long enough with
/// too few fixes, else the longest run.
fn covered_run(fixes: &[&GpsSample], s: &Settings) -> Result<(usize, usize), Limit> {
    let gap_ms = (s.max_fix_gap_secs * 1000.0) as i64;
    let need_ms = (s.min_covered_secs * 1000.0) as i64;
    let mut runs = Vec::new();
    let mut start = 0;
    for k in 1..=fixes.len() {
        if k == fixes.len() || fixes[k].utc_ms - fixes[k - 1].utc_ms > gap_ms {
            runs.push((start, k - 1));
            start = k;
        }
    }
    let span = |&(a, b): &(usize, usize)| fixes[b].utc_ms - fixes[a].utc_ms;
    let count = |&(a, b): &(usize, usize)| b - a + 1;
    let long_enough = |r: &&(usize, usize)| span(r) >= need_ms;
    if let Some(best) = runs
        .iter()
        .filter(long_enough)
        .filter(|r| count(r) >= s.min_fixes)
        .max_by_key(|r| (span(r), count(r)))
    {
        return Ok(*best);
    }
    match runs.iter().filter(long_enough).map(count).max() {
        Some(most) => Err(Limit::TooFewFixes {
            fixes: most,
            need: s.min_fixes,
        }),
        None => Err(Limit::Coverage {
            covered_ms: runs.iter().map(span).max().unwrap_or(0),
            need_ms,
        }),
    }
}

/// The PCM's mean speed over a covered interval, bounded.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Envelope {
    low: f64,
    high: f64,
    /// Readings that may fall inside at some alignment.
    samples: usize,
}

/// Bounds on the PCM's mean over the fixes' interval `[from_ms, to_ms]` (phone time) for every
/// clock offset the bounds allow and every time in each reading's round trip. At each offset the
/// readings surely inside always count and those that may be inside count or not, whichever
/// moves the mean furthest. None when at some offset no reading is surely inside.
fn pcm_envelope(
    readings: &[((i64, i64), f64)],
    from_ms: i64,
    to_ms: i64,
    clock: &Clock,
) -> Option<Envelope> {
    let (d0, d1) = (-clock.ahead_ms as f64, clock.least_lag_ms as f64);
    let (from, to) = (from_ms as f64, to_ms as f64);
    let spans: Vec<(f64, f64, f64)> = readings
        .iter()
        .map(|&((t0, t1), kmh)| (t0 as f64, t1 as f64, kmh))
        .collect();
    // Which readings are in or maybe in changes only where an end of the interval meets an end
    // of a round trip, so those offsets, the points between them and the two limits cover all.
    let mut cuts: Vec<f64> = spans
        .iter()
        .flat_map(|&(t0, t1, _)| [t0 - from, t1 - from, t0 - to, t1 - to])
        .filter(|d| *d > d0 && *d < d1)
        .chain([d0, d1])
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let between: Vec<f64> = cuts.windows(2).map(|w| (w[0] + w[1]) / 2.0).collect();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for d in cuts.iter().chain(&between) {
        let (a, b) = (from + d, to + d);
        let mut sure = (0.0, 0usize);
        let mut maybe = Vec::new();
        for &(t0, t1, kmh) in &spans {
            if t0 >= a && t1 <= b {
                sure = (sure.0 + kmh, sure.1 + 1);
            } else if t1 >= a && t0 <= b {
                maybe.push(kmh);
            }
        }
        if sure.1 == 0 {
            return None;
        }
        maybe.sort_by(f64::total_cmp);
        low = low.min(pulled_mean(sure, maybe.iter().copied(), |v, m| v < m));
        high = high.max(pulled_mean(sure, maybe.iter().rev().copied(), |v, m| v > m));
    }
    let samples = spans
        .iter()
        .filter(|&&(t0, t1, _)| t1 >= from + d0 && t0 <= to + d1)
        .count();
    Some(Envelope { low, high, samples })
}

/// The mean of `sure` with readings from `ordered` added while each `pulls` the mean its way:
/// ascending and pulling down gives the lowest mean any choice of them makes, descending and
/// pulling up the highest.
fn pulled_mean(
    (mut sum, mut n): (f64, usize),
    ordered: impl Iterator<Item = f64>,
    pulls: impl Fn(f64, f64) -> bool,
) -> f64 {
    for v in ordered {
        if !pulls(v, sum / n as f64) {
            break;
        }
        sum += v;
        n += 1;
    }
    sum / n as f64
}

fn stretch(
    run: &[Sample],
    gps: &[GpsSample],
    clock: Option<Clock>,
    tire_mm: Option<f64>,
    s: &Settings,
) -> Stretch {
    let (start_ms, end_ms) = (run[0].utc_ms, run[run.len() - 1].utc_ms);
    let (pcm_min, pcm_max) = min_max(run.iter().map(|p| p.kmh));
    let mut st = Stretch {
        start_ms,
        end_ms,
        pcm_samples: run.len(),
        pcm_mean: mean(run.iter().map(|p| p.kmh)),
        pcm_min,
        pcm_max,
        rtt_max_ms: run
            .iter()
            .map(|p| p.rtt_ms)
            .collect::<Option<Vec<_>>>()
            .and_then(|r| r.into_iter().max()),
        window: None,
        covered: None,
        implied: None,
        limits: Vec::new(),
    };
    if let Some(p) = run.iter().find(|p| p.taken().is_none()) {
        st.limits.push(match p.rtt_ms {
            None => Limit::NoRoundTrip,
            Some(rtt_ms) => Limit::BadRoundTrip { rtt_ms },
        });
        return st;
    }
    let readings: Vec<((i64, i64), f64)> = run
        .iter()
        .filter_map(|p| Some((p.taken()?, p.kmh)))
        .collect();
    let (first, last) = (readings[0].0, readings[readings.len() - 1].0);
    let Some(clock) = clock else {
        st.limits.push(Limit::NoFixes);
        return st;
    };
    if !clock.agrees() {
        st.limits.push(Limit::Clocks {
            least_lag_ms: clock.least_lag_ms,
            ahead_ms: clock.ahead_ms,
        });
        return st;
    }
    // A fix at phone time f was taken at desktop time f + d, d from -ahead to +least lag; it
    // counts when that whole span lies after the first reading's reply and before the last
    // reading's request.
    let (w0, w1) = (
        first.1.saturating_add(clock.ahead_ms),
        last.0.saturating_sub(clock.least_lag_ms),
    );
    let need_ms = (s.min_covered_secs * 1000.0) as i64;
    st.window = Some((w0, w1));
    if w1.saturating_sub(w0) < need_ms {
        st.limits.push(Limit::Timing {
            left_ms: w1.saturating_sub(w0),
            need_ms,
        });
        return st;
    }
    let inside: Vec<&GpsSample> = gps
        .iter()
        .filter(|g| g.utc_ms >= w0 && g.utc_ms <= w1)
        .collect();
    if inside.is_empty() {
        st.limits.push(Limit::NoFixes);
        return st;
    }
    let (a, b) = match covered_run(&inside, s) {
        Ok(run) => run,
        Err(limit) => {
            st.limits.push(limit);
            return st;
        }
    };
    let fixes = &inside[a..=b];
    let (from_ms, to_ms) = (fixes[0].utc_ms, fixes[fixes.len() - 1].utc_ms);
    let Some(pcm) = pcm_envelope(&readings, from_ms, to_ms, &clock) else {
        st.limits.push(Limit::PcmUnsure);
        return st;
    };
    let accs: Vec<f64> = fixes.iter().filter_map(|g| g.acc_kmh).collect();
    let (gps_min, gps_max) = min_max(fixes.iter().map(|g| g.kmh));
    let covered = Covered {
        from_ms,
        to_ms,
        fixes: fixes.len(),
        gps_mean: mean(fixes.iter().map(|g| g.kmh)),
        gps_min,
        gps_max,
        acc_mean: (!accs.is_empty()).then(|| mean(accs.iter().copied())),
        acc_missing: fixes.len() - accs.len(),
        pcm_samples: pcm.samples,
        pcm_low: pcm.low,
        pcm_high: pcm.high,
    };
    let spread = covered.pcm_high - covered.pcm_low;
    if spread > s.max_pcm_spread_kmh + 1e-9 {
        st.limits.push(Limit::PcmSpread {
            low: covered.pcm_low,
            high: covered.pcm_high,
        });
        st.covered = Some(covered);
        return st;
    }
    let acc = (covered.acc_missing == 0)
        .then_some(covered.acc_mean)
        .flatten();
    let edges = (covered.pcm_low, covered.pcm_high);
    match tire_mm.map(|t| implied(t, edges, covered.gps_mean, acc)) {
        Some(Err(limit)) => st.limits.push(limit),
        value => {
            st.implied = value.and_then(Result::ok);
            if covered.acc_missing > 0 {
                st.limits.push(Limit::NoAccuracy {
                    missing: covered.acc_missing,
                    of: covered.fixes,
                });
            }
        }
    }
    st.covered = Some(covered);
    st
}

/// Refuses settings, or a set circumference, that would move the bounds a value rests on.
pub fn report(entries: &[Entry], tire_mm: Option<f64>, s: &Settings) -> Result<Report, String> {
    s.check()?;
    if let Some(t) = tire_mm
        && !(t.is_finite() && t > 0.0)
    {
        return Err(format!(
            "the set tire circumference must be a positive number of mm, not {t}"
        ));
    }
    let profile = entries.iter().find_map(|e| match &e.body {
        Body::Start { profile, .. } => Some(profile.clone()),
        _ => None,
    });
    let (pcm, gps, bad_fixes) = samples(entries);
    let clock = clock(&gps, s);
    let stretches = steady_stretches(&pcm, s)
        .into_iter()
        .map(|(i, j)| stretch(&pcm[i..=j], &gps, clock, tire_mm, s))
        .collect();
    Ok(Report {
        profile,
        tire_mm,
        pcm_samples: pcm.len(),
        gps_fixes: gps.len(),
        bad_fixes,
        clock,
        stretches,
    })
}

fn hms(ms: i64) -> String {
    let iso = vt_probe::iso_timestamp(ms.div_euclid(1000));
    format!("{}.{:01}", &iso[11..19], ms.rem_euclid(1000) / 100)
}

pub fn render(r: &Report, s: &Settings) -> String {
    let mut out = String::new();
    let day = r
        .stretches
        .first()
        .map(|s| vt_probe::iso_timestamp(s.start_ms.div_euclid(1000))[..10].to_string());
    out.push_str(&format!(
        "{} PCM speed samples, {} GNSS fixes with speed{}\n",
        r.pcm_samples,
        r.gps_fixes,
        day.map_or(String::new(), |d| format!("; times UTC on {d}"))
    ));
    if r.bad_fixes > 0 {
        out.push_str(&format!(
            "{} fixes left out: a speed or speed accuracy negative or not finite\n",
            r.bad_fixes
        ));
    }
    match r.clock {
        Some(c) if c.agrees() => out.push_str(&format!(
            "fixes reached the desktop a median {} ms, at least {} ms, after their GNSS time: the phone's clock is taken as at most {} ms behind the desktop's and {} ms ahead\n",
            c.median_lag_ms, c.least_lag_ms, c.least_lag_ms, c.ahead_ms
        )),
        Some(c) => out.push_str(&format!(
            "a fix reached the desktop {} ms before its GNSS time: the clocks disagree by more than the {} ms allowed, so no tire value is implied\n",
            -c.least_lag_ms, c.ahead_ms
        )),
        None => out.push_str("no GNSS fixes with speed: the stretches have no GNSS side\n"),
    }
    match r.tire_mm {
        Some(t) => out.push_str(&format!("set tire circumference {t:.0} mm\n")),
        None => {
            out.push_str("no set tire circumference (profile or --tire-mm), so none is implied\n")
        }
    }
    if r.stretches.is_empty() {
        out.push_str("no steady stretches\n");
    }
    for (n, st) in r.stretches.iter().enumerate() {
        out.push_str(&format!(
            "stretch {}: {} to {} ({:.1} s)\n  PCM  {:.2} km/h mean, {} samples, {:.0} to {:.0}{}\n",
            n + 1,
            hms(st.start_ms),
            hms(st.end_ms),
            secs(st.end_ms - st.start_ms),
            st.pcm_mean,
            st.pcm_samples,
            st.pcm_min,
            st.pcm_max,
            st.rtt_max_ms
                .map_or(String::new(), |r| format!(", round trips up to {r} ms"))
        ));
        if let Some((w0, w1)) = st.window {
            out.push_str(&format!(
                "  fixes count from {} to {} ({:.1} s) after the timing bounds\n",
                hms(w0),
                hms(w1),
                secs(w1 - w0)
            ));
        }
        if let Some(c) = &st.covered {
            let pcm = if c.pcm_high - c.pcm_low < 0.005 {
                format!("{:.2}", c.pcm_low)
            } else {
                format!("{:.2} to {:.2}", c.pcm_low, c.pcm_high)
            };
            out.push_str(&format!(
                "  covered {} to {} ({:.1} s): PCM {pcm} km/h over {} samples; GNSS {:.2} km/h over {} fixes, {:.2} to {:.2}, speed accuracy {}\n",
                hms(c.from_ms),
                hms(c.to_ms),
                secs(c.to_ms - c.from_ms),
                c.pcm_samples,
                c.gps_mean,
                c.fixes,
                c.gps_min,
                c.gps_max,
                c.acc_mean
                    .map_or("not given".into(), |a| format!("{a:.2} km/h mean"))
            ));
        }
        match (st.implied, r.tire_mm) {
            (Some(i), Some(t)) => {
                let range = match i.range {
                    Some((lo, hi)) => format!("({lo:.0} to {hi:.0})"),
                    None => "with no range".into(),
                };
                out.push_str(&format!(
                    "  tire {:.0} mm implied {range}, {:+.0} mm ({:+.2} %) against the set {t:.0}\n",
                    i.mm,
                    i.mm - t,
                    (i.mm / t - 1.0) * 100.0
                ));
                for l in &st.limits {
                    out.push_str(&format!("  {}\n", l.text(s)));
                }
            }
            _ => {
                for l in &st.limits {
                    out.push_str(&format!("  no tire value: {}\n", l.text(s)));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::PidEntry;

    fn pcm(start_ms: i64, step_ms: i64, kmh: &[f64]) -> Vec<Sample> {
        kmh.iter()
            .enumerate()
            .map(|(i, &k)| Sample {
                utc_ms: start_ms + i as i64 * step_ms,
                kmh: k,
                rtt_ms: Some(100),
            })
            .collect()
    }

    #[test]
    fn a_stretch_needs_the_band_the_time_and_the_speed() {
        let s = Settings::default();
        // 11 s at 102-103 at 1 Hz, then a swing to 105.
        let mut k = vec![
            102.0, 103.0, 102.0, 102.0, 103.0, 103.0, 102.0, 102.0, 103.0, 102.0, 102.0, 102.0,
        ];
        k.extend([105.0, 99.0]);
        assert_eq!(steady_stretches(&pcm(0, 1000, &k), &s), vec![(0, 11)]);
        // 102 to 104 is a spread of 2: no stretch.
        let wide = [102.0, 104.0].repeat(8);
        assert!(steady_stretches(&pcm(0, 1000, &wide), &s).is_empty());
        // 9 s is too short.
        assert!(steady_stretches(&pcm(0, 1000, &[102.0; 10]), &s).is_empty());
        // Standing still is steady but says nothing.
        assert!(steady_stretches(&pcm(0, 1000, &[0.0; 30]), &s).is_empty());
    }

    #[test]
    fn a_gap_ends_a_stretch() {
        let s = Settings::default();
        let mut p = pcm(0, 1000, &[100.0; 8]);
        p.extend(pcm(10_500, 1000, &[100.0; 8]));
        assert!(
            steady_stretches(&p, &s).is_empty(),
            "two 7 s runs either side of a 3.5 s gap"
        );
        let mut p = pcm(0, 1000, &[100.0; 8]);
        p.extend(pcm(8_900, 1000, &[100.0; 8]));
        assert_eq!(steady_stretches(&p, &s), vec![(0, 15)]);
    }

    #[test]
    fn stretches_do_not_overlap_and_later_ones_are_found() {
        let s = Settings::default();
        let mut k = vec![60.0; 12];
        k.extend([70.0; 12]);
        assert_eq!(
            steady_stretches(&pcm(0, 1000, &k), &s),
            vec![(0, 11), (12, 23)]
        );
    }

    #[test]
    fn the_implied_circumference_scales_by_gnss_over_pcm() {
        // The record's 12:00 check: PCM 102, GNSS 64 mph (103.0 km/h), tire 2703.
        let i = implied(2703.0, (102.0, 102.0), 103.0, Some(0.0)).unwrap();
        assert!((i.mm - 2729.5).abs() < 0.1, "{i:?}");
        let (lo, hi) = i.range.unwrap();
        assert!(lo < i.mm && i.mm < hi);
        let (lo, hi) = implied(2703.0, (100.0, 100.0), 100.0, Some(1.0))
            .unwrap()
            .range
            .unwrap();
        assert!((lo - 2703.0 * 99.0 / 100.5).abs() < 1e-9);
        assert!((hi - 2703.0 * 101.0 / 99.5).abs() < 1e-9);
        assert_eq!(
            implied(2703.0, (100.0, 100.0), 100.0, None).unwrap().range,
            None
        );
        // An envelope widens the range by its edges and centres the value.
        let i = implied(2703.0, (99.0, 100.0), 100.0, Some(1.0)).unwrap();
        assert!((i.mm - 2703.0 * 100.0 / 99.5).abs() < 1e-9);
        let (lo, hi) = i.range.unwrap();
        assert!((lo - 2703.0 * 99.0 / 100.5).abs() < 1e-9);
        assert!((hi - 2703.0 * 101.0 / 98.5).abs() < 1e-9);
    }

    fn pid(utc_ms: i64, kmh: f64, rtt_ms: Option<i64>) -> Entry {
        Entry {
            utc_ms,
            body: Body::Pid {
                request: "010D".into(),
                outcome: "value".into(),
                values: vec![PidEntry {
                    pid: "0D".into(),
                    value: kmh,
                    unit: "km/h".into(),
                }],
                nrc: None,
                error: None,
                rtt_ms,
            },
        }
    }

    fn fix(utc_ms: i64, mps: f64, acc_mps: Option<f64>, received_ms: i64) -> Entry {
        let mut line = serde_json::json!({"type":"fix","mono_ns":1,"utc_ms":utc_ms,"lat":38.9,"lon":-94.6,"speed_mps":mps});
        if let Some(a) = acc_mps {
            line["speed_acc_mps"] = a.into();
        }
        Entry {
            utc_ms: received_ms,
            body: Body::Phone { line },
        }
    }

    #[test]
    fn the_report_pairs_fixes_over_the_interval_both_sides_cover() {
        let t0 = 1_793_275_232_000;
        let mut entries: Vec<Entry> = (0..16)
            .map(|i| pid(t0 + i * 1000, 102.0, Some(100)))
            .collect();
        // Fixes at 28.5 m/s (102.6 km/h) every second, arriving 300 ms late; one outside the stretch.
        entries.extend((0..16).map(|i| fix(t0 + i * 1000, 28.5, Some(0.25), t0 + i * 1000 + 300)));
        entries.push(fix(t0 + 30_000, 10.0, Some(0.25), t0 + 30_300));
        let s = Settings::default();
        let r = report(&entries, Some(2703.0), &s).unwrap();
        assert_eq!(r.stretches.len(), 1);
        let st = &r.stretches[0];
        // From the first reply (t0 + 51) plus 100 ms ahead, to the last request less 300 ms behind.
        assert_eq!(st.window, Some((t0 + 151, t0 + 15_000 - 50 - 300)));
        let c = st.covered.as_ref().unwrap();
        assert_eq!((c.fixes, c.from_ms, c.to_ms), (14, t0 + 1000, t0 + 14_000));
        assert!((c.gps_mean - 102.6).abs() < 1e-9);
        assert!((c.acc_mean.unwrap() - 0.9).abs() < 1e-9);
        assert_eq!(c.pcm_samples, 14);
        assert_eq!((c.pcm_low, c.pcm_high), (102.0, 102.0));
        let i = st.implied.unwrap();
        assert!((i.mm - 2703.0 * 102.6 / 102.0).abs() < 1e-6);
        assert!(i.range.is_some());
        assert!(st.limits.is_empty(), "{:?}", st.limits);
        assert_eq!(r.clock.unwrap().least_lag_ms, 300);
        let text = render(&r, &s);
        assert!(
            text.contains("stretch 1: 12:00:32.0 to 12:00:47.0 (15.0 s)"),
            "{text}"
        );
        assert!(
            text.contains("tire 2719 mm implied (2682 to 2756)"),
            "{text}"
        );
    }

    #[test]
    fn too_few_fixes_imply_nothing_and_no_tire_value_says_so() {
        let t0 = 1_000_000;
        let mut entries: Vec<Entry> = (0..12)
            .map(|i| pid(t0 + i * 1000, 90.0, Some(100)))
            .collect();
        // Four fixes 2 s apart cover 6 s: enough time, too few fixes.
        entries.extend((0..4).map(|i| {
            fix(
                t0 + 2000 + i * 2000,
                25.0,
                Some(0.2),
                t0 + 2000 + i * 2000 + 50,
            )
        }));
        let s = Settings::default();
        let r = report(&entries, Some(2703.0), &s).unwrap();
        assert_eq!(r.stretches[0].implied, None);
        assert_eq!(
            r.stretches[0].limits,
            vec![Limit::TooFewFixes { fixes: 4, need: 5 }]
        );
        assert!(render(&r, &s).contains("no tire value: 4 fixes cover it, under the 5 needed"));
        let r = report(&entries, None, &s).unwrap();
        assert!(render(&r, &s).contains("no set tire circumference"));
    }

    #[test]
    fn settings_that_would_widen_the_bounds_are_refused_for_every_caller() {
        let t0 = 1_000_000;
        let entries: Vec<Entry> = (0..12)
            .map(|i| pid(t0 + i * 1000, 90.0, Some(100)))
            .collect();
        let bad = [
            Settings {
                clock_ms: -100,
                ..Settings::default()
            },
            Settings {
                min_covered_secs: -5.0,
                ..Settings::default()
            },
            Settings {
                max_fix_gap_secs: f64::INFINITY,
                ..Settings::default()
            },
            Settings {
                band_kmh: f64::NAN,
                ..Settings::default()
            },
            Settings {
                max_pcm_spread_kmh: -0.1,
                ..Settings::default()
            },
        ];
        for s in bad {
            assert!(report(&entries, Some(2703.0), &s).is_err(), "{s:?}");
        }
        let s = Settings::default();
        for t in [f64::NAN, -2703.0, 0.0] {
            assert!(report(&entries, Some(t), &s).is_err(), "{t}");
        }
        assert!(report(&entries, Some(2703.0), &s).is_ok());
    }

    #[test]
    fn a_negative_round_trip_bounds_nothing() {
        let t0 = 1_793_275_232_000;
        assert_eq!(
            Sample {
                utc_ms: t0,
                kmh: 100.0,
                rtt_ms: Some(-500)
            }
            .taken(),
            None
        );
        let mut entries: Vec<Entry> = (0..16)
            .map(|i| pid(t0 + i * 1000, 102.0, Some(if i == 7 { -500 } else { 100 })))
            .collect();
        entries.extend((0..16).map(|i| fix(t0 + i * 1000, 28.5, Some(0.25), t0 + i * 1000 + 300)));
        let s = Settings::default();
        let r = report(&entries, Some(2703.0), &s).unwrap();
        let st = &r.stretches[0];
        assert_eq!(st.implied, None);
        assert_eq!(st.limits, vec![Limit::BadRoundTrip { rtt_ms: -500 }]);
        assert!(
            render(&r, &s).contains("no tire value: the recording gives a round trip of -500 ms")
        );
    }

    #[test]
    fn no_value_comes_from_a_pcm_edge_at_its_half_step_or_an_unbounded_result() {
        assert_eq!(
            implied(2703.0, (0.0, 0.0), 0.36, Some(0.72)),
            Err(Limit::PcmTooSlow { low: 0.0 })
        );
        assert_eq!(
            implied(2703.0, (0.5, 1.0), 10.0, Some(1.0)),
            Err(Limit::PcmTooSlow { low: 0.5 })
        );
        assert!(implied(2703.0, (0.6, 0.6), 1.0, Some(0.1)).is_ok());
        // A set value at the edge of f64 overflows; GNSS standing still gives no circumference.
        assert!(matches!(
            implied(1e308, (100.0, 100.0), 100.0, Some(1.0)),
            Err(Limit::Unbounded { .. })
        ));
        assert!(matches!(
            implied(2703.0, (100.0, 100.0), 0.0, None),
            Err(Limit::Unbounded { .. })
        ));
    }

    /// Sixteen seconds of PCM readings at `kmh` from `t0` and a fix each second at `mps`.
    fn steady(t0: i64, kmh: f64, mps: f64, acc_mps: Option<f64>) -> Vec<Entry> {
        let mut entries: Vec<Entry> = (0..16)
            .map(|i| pid(t0 + i * 1000, kmh, Some(100)))
            .collect();
        entries.extend((0..16).map(|i| fix(t0 + i * 1000, mps, acc_mps, t0 + i * 1000 + 300)));
        entries
    }

    #[test]
    fn a_stationary_stretch_with_drifting_fixes_gives_no_value() {
        // --min-kmh 0 admits standing still, and GNSS drifts above zero.
        let s = Settings {
            min_kmh: 0.0,
            ..Settings::default()
        };
        let r = report(
            &steady(1_793_275_232_000, 0.0, 0.1, Some(0.2)),
            Some(2703.0),
            &s,
        )
        .unwrap();
        let st = &r.stretches[0];
        assert_eq!(st.implied, None);
        assert_eq!(st.limits, vec![Limit::PcmTooSlow { low: 0.0 }]);
        let text = render(&r, &s);
        assert!(
            text.contains(
                "no tire value: the PCM's mean over the covered interval may be as low as 0.00 km/h"
            ),
            "{text}"
        );
        assert!(!text.contains("inf") && !text.contains("NaN"), "{text}");
    }

    #[test]
    fn a_fix_with_a_negative_or_unbounded_speed_or_accuracy_is_left_out() {
        let t0 = 1_793_275_232_000;
        let s = Settings::default();
        let r = report(&steady(t0, 102.0, 28.5, Some(-0.25)), Some(2703.0), &s).unwrap();
        assert_eq!((r.gps_fixes, r.bad_fixes), (0, 16));
        assert_eq!(r.stretches[0].implied, None);
        let text = render(&r, &s);
        assert!(
            text.contains("16 fixes left out: a speed or speed accuracy negative or not finite"),
            "{text}"
        );
        // A negative speed and one that overflows km/h are left out; the sound fixes still count.
        let mut entries = steady(t0, 102.0, 28.5, Some(0.25));
        entries.push(fix(t0 + 5_500, -28.5, Some(0.25), t0 + 5_800));
        entries.push(fix(t0 + 6_500, 1e308, Some(0.25), t0 + 6_800));
        entries.sort_by_key(|e| e.utc_ms);
        let r = report(&entries, Some(2703.0), &s).unwrap();
        assert_eq!((r.gps_fixes, r.bad_fixes), (16, 2));
        let i = r.stretches[0].implied.unwrap();
        let (lo, hi) = i.range.unwrap();
        assert!(lo <= i.mm && i.mm <= hi, "{i:?}");
    }

    // The class test: drives generated from known values, where the report must give either
    // a range that holds the true circumference, or no range and the reason.

    const TRUE_MM: f64 = 2750.0;
    const SET_MM: f64 = 2703.0;
    const T0: i64 = 1_793_275_200_000;
    const END_MS: i64 = 45_000;

    /// The truck's true speed: 60 km/h to 5 s, 100 easing up to 100.6 to 25 s, then 160.
    fn true_kmh(t: i64) -> f64 {
        match t {
            ..5_000 => 60.0,
            5_000..25_000 => 100.0 + 0.6 * (t - 5_000) as f64 / 20_000.0,
            _ => 160.0,
        }
    }

    /// The PCM's reading steps up by one just after the fixes end, at
    /// 99.05 and then 100.05 km/h of true PCM speed, from 5 s to 38 s.
    fn step_kmh(t: i64) -> f64 {
        let pcm = |k: f64| k * TRUE_MM / SET_MM;
        match t {
            ..5_000 => 60.0,
            5_000..12_000 => pcm(99.05),
            12_000..38_000 => pcm(100.05),
            _ => 160.0,
        }
    }

    #[derive(Debug, Clone)]
    struct Drive {
        true_kmh: fn(i64) -> f64,
        /// The phone's clock runs this far behind true time (negative: ahead).
        phone_behind_ms: i64,
        /// The request's way to the PCM and the reply's way back.
        up_ms: i64,
        down_ms: i64,
        round_trips: bool,
        fix_every_ms: i64,
        /// No fixes in this span of true time.
        fix_gap: Option<(i64, i64)>,
        /// Fixes only in this span.
        fix_only: Option<(i64, i64)>,
        /// Fixes at exactly these true times, in place of every `fix_every_ms`.
        fix_at: Option<&'static [i64]>,
        acc_mps: f64,
        /// Every n-th fix gives no speed accuracy; 0 for none.
        no_acc_every: usize,
        /// Phone to desktop, cycled through this span.
        latency_ms: (i64, i64),
    }

    impl Default for Drive {
        fn default() -> Self {
            Drive {
                true_kmh,
                phone_behind_ms: 0,
                up_ms: 100,
                down_ms: 100,
                round_trips: true,
                fix_every_ms: 1000,
                fix_gap: None,
                fix_only: None,
                fix_at: None,
                acc_mps: 0.2,
                no_acc_every: 0,
                latency_ms: (50, 600),
            }
        }
    }

    impl Drive {
        fn entries(&self) -> Vec<Entry> {
            let mut out = Vec::new();
            // Requests go one at a time, at most every 100 ms; the PCM reads its speed on arrival.
            let mut sent = 0;
            while sent + self.up_ms + self.down_ms < END_MS {
                let read = sent + self.up_ms;
                let back = read + self.down_ms;
                let kmh = ((self.true_kmh)(read) * SET_MM / TRUE_MM).round();
                let rtt = self.round_trips.then_some(back - sent);
                out.push(pid(T0 + sent + (back - sent) / 2, kmh, rtt));
                sent = back.max(sent + 100);
            }
            let every: Vec<i64> = (0..)
                .map(|n| 500 + n * self.fix_every_ms)
                .take_while(|t| *t < END_MS)
                .collect();
            let mut k = 0;
            for &t in self.fix_at.unwrap_or(&every) {
                let skip = self.fix_gap.is_some_and(|(a, b)| t >= a && t < b)
                    || self.fix_only.is_some_and(|(a, b)| t < a || t >= b);
                if !skip {
                    // Speed error within the stated accuracy, spread over its whole width.
                    let e = ((k * 7919) % 2001) as f64 / 1000.0 - 1.0;
                    let acc = (self.no_acc_every == 0 || k % self.no_acc_every != 0)
                        .then_some(self.acc_mps);
                    let (lo, hi) = self.latency_ms;
                    let latency = lo + (k as i64 * 37) % (hi - lo + 1);
                    out.push(fix(
                        T0 + t - self.phone_behind_ms,
                        (self.true_kmh)(t) / 3.6 + self.acc_mps * e,
                        acc,
                        T0 + t + latency,
                    ));
                    k += 1;
                }
            }
            out.sort_by_key(|e| e.utc_ms);
            out
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Expect {
        /// A range, which holds the true value.
        Range,
        /// A value with no range, for this reason.
        Unranged,
        /// No value, for a reason whose text holds this.
        Refused(&'static str),
    }

    /// Checks the class property on every stretch and returns what each gave.
    fn outcome(d: &Drive) -> (Vec<Expect>, String) {
        outcome_with(d, &Settings::default())
    }

    fn outcome_with(d: &Drive, s: &Settings) -> (Vec<Expect>, String) {
        let r = report(&d.entries(), Some(SET_MM), s).unwrap();
        let text = render(&r, s);
        let got = r
            .stretches
            .iter()
            .map(|st| match st.implied {
                Some(Implied {
                    range: Some((lo, hi)),
                    ..
                }) => {
                    assert!(
                        lo <= TRUE_MM && TRUE_MM <= hi,
                        "{lo:.1} to {hi:.1} misses {TRUE_MM} for {d:?}\n{text}"
                    );
                    Expect::Range
                }
                Some(_) => {
                    assert!(
                        st.limits
                            .iter()
                            .any(|l| matches!(l, Limit::NoAccuracy { .. })),
                        "unranged with no reason for {d:?}\n{text}"
                    );
                    Expect::Unranged
                }
                None => {
                    assert!(
                        !st.limits.is_empty(),
                        "no value and no reason for {d:?}\n{text}"
                    );
                    Expect::Refused("")
                }
            })
            .collect();
        (got, text)
    }

    fn check<const N: usize>(d: Drive, want: [Expect; N]) {
        check_with(d, &Settings::default(), want);
    }

    fn check_with<const N: usize>(d: Drive, s: &Settings, want: [Expect; N]) {
        let (got, text) = outcome_with(&d, s);
        assert_eq!(got.len(), N, "{d:?}\n{text}");
        for (g, w) in got.iter().zip(want) {
            match w {
                Expect::Refused(why) => {
                    assert_eq!(*g, Expect::Refused(""), "{d:?}\n{text}");
                    assert!(text.contains(why), "{why:?} not said for {d:?}\n{text}");
                }
                w => assert_eq!(*g, w, "{d:?}\n{text}"),
            }
        }
    }

    #[test]
    fn a_drive_with_good_inputs_gives_ranges_that_hold() {
        check(Drive::default(), [Expect::Range, Expect::Range]);
    }

    #[test]
    fn skew_a_phone_behind_is_bounded_by_the_least_arrival_lag() {
        let d = Drive {
            phone_behind_ms: 3_000,
            ..Drive::default()
        };
        check(d, [Expect::Range, Expect::Range]);
    }

    #[test]
    fn skew_a_phone_ahead_within_the_allowance_still_holds() {
        let d = Drive {
            phone_behind_ms: -80,
            ..Drive::default()
        };
        check(d, [Expect::Range, Expect::Range]);
    }

    #[test]
    fn skew_a_phone_ahead_past_the_allowance_gives_no_value() {
        let d = Drive {
            phone_behind_ms: -2_000,
            ..Drive::default()
        };
        check(
            d,
            [
                Expect::Refused("the clocks disagree"),
                Expect::Refused("the clocks disagree"),
            ],
        );
    }

    #[test]
    fn skew_too_wide_for_the_stretch_says_so() {
        let d = Drive {
            phone_behind_ms: 16_000,
            ..Drive::default()
        };
        check(
            d,
            [
                Expect::Refused("the timing bounds leave"),
                Expect::Refused("the timing bounds leave"),
            ],
        );
    }

    #[test]
    fn lag_a_slow_reply_is_bounded_by_the_round_trip() {
        let d = Drive {
            up_ms: 50,
            down_ms: 1_500,
            fix_every_ms: 200,
            ..Drive::default()
        };
        check(d, [Expect::Range, Expect::Range]);
    }

    #[test]
    fn lag_with_no_round_trip_recorded_gives_no_value() {
        let d = Drive {
            round_trips: false,
            ..Drive::default()
        };
        check(
            d,
            [
                Expect::Refused("no round trip"),
                Expect::Refused("no round trip"),
            ],
        );
    }

    #[test]
    fn clustered_fixes_do_not_cover_a_stretch() {
        let d = Drive {
            fix_every_ms: 200,
            fix_only: Some((5_000, 6_000)),
            ..Drive::default()
        };
        check(
            d,
            [
                Expect::Refused("GNSS fixes cover 0.4 s"),
                Expect::Refused("no GNSS fix with speed falls inside"),
            ],
        );
    }

    #[test]
    fn gaps_leave_the_longest_covered_interval() {
        let d = Drive {
            fix_gap: Some((10_000, 17_000)),
            ..Drive::default()
        };
        check(d, [Expect::Range, Expect::Range]);
        let d = Drive {
            fix_gap: Some((8_000, 20_000)),
            ..Drive::default()
        };
        check(
            d,
            [Expect::Refused("GNSS fixes cover 4.0 s"), Expect::Range],
        );
    }

    /// Four fixes 2 s apart span 6 s, then after a 4 s gap six
    /// fixes 1 s apart span 5 s.
    const SPARSE_THEN_DENSE: &[i64] = &[
        6_000, 8_000, 10_000, 12_000, 16_000, 17_000, 18_000, 19_000, 20_000, 21_000,
    ];

    #[test]
    fn a_longer_sparse_run_does_not_hide_a_shorter_one_that_qualifies() {
        let d = Drive {
            fix_at: Some(SPARSE_THEN_DENSE),
            ..Drive::default()
        };
        check(
            d.clone(),
            [
                Expect::Range,
                Expect::Refused("no GNSS fix with speed falls inside"),
            ],
        );
        let (_, text) = outcome(&d);
        assert!(
            text.contains("covered 12:00:16.0 to 12:00:21.0 (5.0 s)"),
            "{text}"
        );
    }

    /// Six fixes over 5 s that reach the desktop 20 s late, with
    /// a GNSS error small enough that a PCM mean taken over later driving misses the truth.
    const LATE_FIXES: &[i64] = &[6_000, 7_000, 8_000, 9_000, 10_000, 11_000];

    #[test]
    fn a_pcm_change_after_late_fixes_widens_the_envelope_never_the_value() {
        let d = Drive {
            true_kmh: step_kmh,
            fix_at: Some(LATE_FIXES),
            latency_ms: (20_000, 20_000),
            acc_mps: 0.02,
            ..Drive::default()
        };
        check(
            d.clone(),
            [Expect::Refused(
                "the PCM's mean over the covered interval lies anywhere from 99.00 to 100.00 km/h",
            )],
        );
        let wide = Settings {
            max_pcm_spread_kmh: 1.0,
            ..Settings::default()
        };
        check_with(d, &wide, [Expect::Range]);
    }

    #[test]
    fn missing_accuracy_leaves_the_value_unranged() {
        let d = Drive {
            no_acc_every: 3,
            ..Drive::default()
        };
        check(d.clone(), [Expect::Unranged, Expect::Unranged]);
        let (_, text) = outcome(&d);
        assert!(
            text.contains("range unavailable: 7 of 20 fixes give no speed accuracy"),
            "{text}"
        );
    }

    #[test]
    fn every_drive_in_the_grid_gives_a_range_that_holds_or_says_why_not() {
        let mut ranges = 0;
        let mut drives = 0;
        for phone_behind_ms in [-2_000, -80, 0, 3_000, 16_000] {
            for (up_ms, down_ms) in [(100, 100), (50, 1_500), (900, 900)] {
                for fix_every_ms in [1_000, 200] {
                    for fix_gap in [None, Some((10_000, 17_000)), Some((8_000, 20_000))] {
                        for no_acc_every in [0, 3] {
                            let d = Drive {
                                phone_behind_ms,
                                up_ms,
                                down_ms,
                                fix_every_ms,
                                fix_gap,
                                no_acc_every,
                                ..Drive::default()
                            };
                            let (got, _) = outcome(&d);
                            ranges += got.iter().filter(|g| **g == Expect::Range).count();
                            drives += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(drives, 180);
        assert!(ranges >= 60, "only {ranges} ranges: the grid tests little");
    }

    #[test]
    fn the_codex_cases_hold_across_skew_lag_and_spread() {
        let sparse = Drive {
            fix_at: Some(SPARSE_THEN_DENSE),
            ..Drive::default()
        };
        let late = Drive {
            true_kmh: step_kmh,
            fix_at: Some(LATE_FIXES),
            latency_ms: (20_000, 20_000),
            acc_mps: 0.02,
            ..Drive::default()
        };
        let mut ranges = 0;
        let mut drives = 0;
        for base in [sparse, late] {
            for phone_behind_ms in [-80, 0, 3_000] {
                for (up_ms, down_ms) in [(100, 100), (50, 1_500), (900, 900)] {
                    for max_pcm_spread_kmh in [0.5, 1.0, 2.0] {
                        let d = Drive {
                            phone_behind_ms,
                            up_ms,
                            down_ms,
                            ..base.clone()
                        };
                        let s = Settings {
                            max_pcm_spread_kmh,
                            ..Settings::default()
                        };
                        let (got, _) = outcome_with(&d, &s);
                        ranges += got.iter().filter(|g| **g == Expect::Range).count();
                        drives += 1;
                    }
                }
            }
        }
        assert_eq!(drives, 54);
        assert!(ranges >= 20, "only {ranges} ranges: the grid tests little");
    }
}
