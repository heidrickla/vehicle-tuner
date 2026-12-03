//! The logging run: mode 01 PIDs read from the OBD ECU in a loop, beside the phone's sensor
//! stream read from its own relay session, both written to one recording on the desktop's clock.
//! Every vehicle request passes the link's read-only guard; the phone session is attached
//! read-only, so nothing is sent to the phone either. The phone's lines wait for the recording
//! in a queue bounded by bytes, as they do in the relay attachment before it; what either drops
//! while the recording or a vehicle request lags is counted into the recording. The attachment's
//! last count is taken once its reader has stopped, so it is written before the end entry.

use crate::entry::{Body, Entry, FORMAT, ModuleVin, PidEntry, VERSION, encode};
use crate::phone::{LineSplitter, Piece};
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use vt_diag::identity::{self, Mismatch};
use vt_diag::profile::Profile;
use vt_diag::{DiagError, Read, nrc, pids};
use vt_link::queue::{Bounded, Dropped};
use vt_link::relay::RelayListener;
use vt_link::{Link, LinkError, Reset, Target, Transport};

/// A byte stream from the phone: the relay listener, or a fake in tests.
pub trait Stream: Send {
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize>;
    fn describe(&self) -> String;
    /// What the stream dropped before it was read, since the last call.
    fn take_dropped(&mut self) -> Dropped {
        Dropped::default()
    }
    /// Stops whatever fills the stream, so no drop arises after the next `take_dropped`.
    fn quiesce(&mut self) {}
}

impl Stream for RelayListener {
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        RelayListener::read(self, buf, timeout)
    }

    fn describe(&self) -> String {
        RelayListener::describe(self)
    }

    fn take_dropped(&mut self) -> Dropped {
        RelayListener::take_dropped(self)
    }

    fn quiesce(&mut self) {
        RelayListener::quiesce(self)
    }
}

/// Opens the phone stream; called again after it ends, until the run stops.
pub type Connect = Box<dyn FnMut() -> io::Result<Box<dyn Stream>> + Send>;

#[derive(Debug, Clone)]
pub struct Options {
    pub pids: Vec<u8>,
    /// From the start of one round of requests to the next.
    pub interval: Duration,
    pub duration: Option<Duration>,
    pub reset: Reset,
    pub vehicle_timeout_ms: u32,
    /// Wait before attaching to the phone session again.
    pub phone_retry: Duration,
    /// Phone lines held for the recording, by their bytes; more are dropped and counted.
    pub phone_queue_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            pids: vec![0x0D, 0x0C],
            interval: Duration::from_millis(100),
            duration: None,
            reset: Reset::Full,
            vehicle_timeout_ms: 300,
            phone_retry: Duration::from_secs(2),
            phone_queue_bytes: 4 << 20,
        }
    }
}

/// What the recording's start entry names.
#[derive(Debug, Clone)]
pub struct Info {
    pub tool: String,
    pub phone: Option<String>,
    pub replay: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    pub requests: u64,
    pub values: u64,
    pub phone_lines: u64,
    pub phone_bad: u64,
    /// Phone entries the recording's queue dropped, and bytes the relay attachment dropped.
    pub dropped_entries: u64,
    pub dropped_relay_bytes: u64,
    /// Why the run ended early, or None when it was stopped or ran its duration.
    pub aborted: Option<String>,
    /// Why the vehicle read may not be the profile's, or None when it is (or the profile names
    /// no vehicle, or the run ended before the VIN was read).
    pub vehicle: Option<Mismatch>,
}

pub fn utc_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct Sink<'a> {
    out: &'a mut dyn Write,
    totals: Totals,
}

impl Sink<'_> {
    /// Flushed per entry, so a dropped run leaves a usable recording.
    fn put(&mut self, utc_ms: i64, body: Body) -> Result<(), String> {
        match &body {
            Body::Phone { .. } => self.totals.phone_lines += 1,
            Body::PhoneBad { .. } => self.totals.phone_bad += 1,
            Body::Dropped {
                queue,
                items,
                bytes,
            } => match queue.as_str() {
                RELAY => self.totals.dropped_relay_bytes += bytes,
                _ => self.totals.dropped_entries += items,
            },
            _ => {}
        }
        writeln!(self.out, "{}", encode(&Entry { utc_ms, body }))
            .and_then(|_| self.out.flush())
            .map_err(|e| format!("writing the recording: {e}"))
    }
}

const RELAY: &str = "relay";
const RECORDER: &str = "recorder";

/// Between the phone's reader thread and the recording.
struct PhoneQueue {
    entries: Bounded<(i64, Body)>,
    /// What the relay attachment dropped, folded in by the reader thread.
    relay: Mutex<Dropped>,
}

impl PhoneQueue {
    /// An entry costs its line's length: the text, not the parsed value, which is a few times
    /// larger, so the bound holds memory to a fixed multiple of it.
    fn push(&self, at: i64, body: Body, bytes: usize) -> bool {
        self.entries.push((at, body), bytes)
    }

    fn count_relay(&self, lost: Dropped) {
        if lost.any() {
            let mut relay = self.relay.lock().unwrap_or_else(|p| p.into_inner());
            relay.items += lost.items;
            relay.bytes += lost.bytes;
        }
    }

    /// Writes what is queued, then what was dropped since the last time, so the recording
    /// accounts for every line.
    fn drain(&self, sink: &mut Sink) -> Result<(), String> {
        while let Some((at, body)) = self.entries.try_pop() {
            sink.put(at, body)?;
        }
        let relay = std::mem::take(&mut *self.relay.lock().unwrap_or_else(|p| p.into_inner()));
        for (queue, d) in [(RELAY, relay), (RECORDER, self.entries.take_dropped())] {
            if d.any() {
                let body = Body::Dropped {
                    queue: queue.into(),
                    items: d.items,
                    bytes: d.bytes,
                };
                sink.put(utc_ms(), body)?;
            }
        }
        Ok(())
    }
}

/// Runs until `stop` is set, the duration passes or the vehicle link fails. The recording
/// always gets its start and end entries.
pub fn run<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    phone: Option<Connect>,
    options: &Options,
    info: Info,
    out: &mut dyn Write,
    stop: Arc<AtomicBool>,
) -> Result<Totals, String> {
    let mut sink = Sink {
        out,
        totals: Totals::default(),
    };
    sink.put(
        utc_ms(),
        Body::Start {
            format: FORMAT.into(),
            version: VERSION,
            tool: info.tool,
            profile: profile.id.clone(),
            transport: link.transport().describe(),
            phone: info.phone,
            pids: options.pids.iter().map(|p| format!("{p:02X}")).collect(),
            replay: info.replay,
        },
    )?;
    let queue = Arc::new(PhoneQueue {
        entries: Bounded::new(options.phone_queue_bytes),
        relay: Mutex::new(Dropped::default()),
    });
    let reader = phone.map(|connect| {
        let stop = stop.clone();
        let retry = options.phone_retry;
        let queue = queue.clone();
        thread::Builder::new()
            .name("vt-log-phone".into())
            .spawn(move || phone_loop(connect, &queue, &stop, retry))
            .map_err(|e| format!("cannot start the phone reader: {e}"))
    });
    let reader = reader.transpose()?;
    let why = vehicle_loop(link, profile, options, &queue, &mut sink, &stop);
    stop.store(true, Ordering::SeqCst);
    if let Some(r) = reader {
        let _ = r.join();
    }
    queue.drain(&mut sink)?;
    let why = why?;
    sink.put(utc_ms(), Body::End { why: why.clone() })?;
    sink.totals.aborted = why;
    Ok(sink.totals)
}

/// Ok(None) when stopped, Ok(Some(why)) when the link failed; Err only when the recording fails.
fn vehicle_loop<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
    phone: &PhoneQueue,
    sink: &mut Sink,
    stop: &AtomicBool,
) -> Result<Option<String>, String> {
    if let Err(e) = setup(link, profile, options) {
        return Ok(Some(e));
    }
    let pcm = Target {
        request: profile.obd.request,
        response: profile.obd.response,
    };
    // Modules the profile places on the OBD bus answer F190 when the PCM gives no VIN.
    let modules: Vec<Target> = profile
        .modules
        .iter()
        .filter(|m| m.bus.as_deref() == Some(profile.obd.bus.as_str()))
        .map(|m| Target {
            request: m.request,
            response: m.response,
        })
        .collect();
    let (at, _, found) = timed(utc_ms, || identity::identify(link, pcm, &modules));
    let (outcome, error) = match &found.pcm {
        Ok(Read::Value(v)) if !identity::is_vin(&v.text) => (
            "value",
            Some(format!("the PCM's VIN {} is not well formed", v.text)),
        ),
        Ok(r) => (outcome(r), None),
        Err(e) => ("error", Some(e.clone())),
    };
    let vin = found.vin.clone();
    sink.put(
        at,
        Body::Vehicle {
            outcome: outcome.into(),
            vin: vin.clone(),
            error,
            modules: found
                .modules
                .iter()
                .map(|(t, r)| ModuleVin {
                    id: format!("{:03X}", t.response),
                    vin: r.as_ref().ok().cloned(),
                    error: r.as_ref().err().cloned(),
                })
                .collect(),
        },
    )?;
    // A module's failure is in its entry; only a link left unusable, or not at the PCM, ends the run.
    if let Some(e) = found.failed {
        return Ok(Some(e.to_string()));
    }
    if !found.at_pcm {
        return Ok(Some(
            "the link could not be aimed at the PCM after reading the VIN".into(),
        ));
    }
    sink.totals.vehicle = profile.check_vehicle(vin.as_deref()).err();
    let started = Instant::now();
    let done = |now: Instant| {
        stop.load(Ordering::SeqCst) || options.duration.is_some_and(|d| now - started >= d)
    };
    loop {
        let round = Instant::now();
        if done(round) {
            return Ok(None);
        }
        for chunk in options.pids.chunks(pids::MAX_PER_REQUEST) {
            let (at, rtt, read) = timed(utc_ms, || pids::read(link, chunk));
            sink.totals.requests += 1;
            let request = format!(
                "01{}",
                chunk.iter().map(|p| format!("{p:02X}")).collect::<String>()
            );
            let body = match read {
                Ok(r) => pid_body(request, r, rtt, &mut sink.totals),
                // A reply cut short leaves the adapter at its prompt; any other link failure does not.
                Err(DiagError::Link(e @ LinkError::Frame { .. })) => {
                    pid_error(request, e.to_string(), rtt)
                }
                Err(DiagError::Link(e)) => return Ok(Some(e.to_string())),
                Err(e) => pid_error(request, e.to_string(), rtt),
            };
            sink.put(at, body)?;
        }
        // Each exchange is in the replay recording already; the link keeps none.
        link.drain_log();
        let next = round + options.interval;
        loop {
            let now = Instant::now();
            if now >= next || done(now) {
                break;
            }
            match phone.entries.pop(next - now) {
                Some((at, body)) => sink.put(at, body)?,
                None => break,
            }
        }
        phone.drain(sink)?;
    }
}

/// Runs `f` and stamps it on the wall clock at the middle of its run. The round trip is taken
/// on the monotonic clock, so a wall-clock step during the request cannot make it negative.
fn timed<R>(wall: impl Fn() -> i64, f: impl FnOnce() -> R) -> (i64, i64, R) {
    let before = wall();
    let started = Instant::now();
    let r = f();
    let rtt = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
    (before.saturating_add(rtt / 2), rtt, r)
}

fn setup<T: Transport>(
    link: &mut Link<T>,
    profile: &Profile,
    options: &Options,
) -> Result<(), String> {
    let bus = profile
        .buses
        .iter()
        .find(|b| b.id == profile.obd.bus)
        .ok_or("the profile's OBD bus is not among its buses")?;
    let [baud] = bus.bauds[..] else {
        return Err(format!(
            "the OBD bus {} lists several bit rates; the logger needs one",
            bus.name
        ));
    };
    let step = |r: Result<_, LinkError>| r.map_err(|e| e.to_string());
    step(link.init(options.reset).map(|_| ()))?;
    step(link.select_protocol(bus.preset, baud))?;
    step(link.set_vehicle_timeout(options.vehicle_timeout_ms))?;
    step(link.set_target(Target {
        request: profile.obd.request,
        response: profile.obd.response,
    }))
}

fn outcome<T>(r: &Read<T>) -> &'static str {
    match r {
        Read::Value(_) => "value",
        Read::NoData => "no-data",
        Read::Negative(_) => "negative",
        Read::PendingUnresolved => "pending-unresolved",
    }
}

fn pid_body(request: String, r: Read<Vec<pids::PidValue>>, rtt: i64, totals: &mut Totals) -> Body {
    let (outcome, values, nrc) = match r {
        Read::Value(v) => {
            totals.values += v.len() as u64;
            let values = v
                .iter()
                .map(|v| PidEntry {
                    pid: format!("{:02X}", v.pid),
                    value: v.value,
                    unit: pids::info(v.pid).map_or("", |i| i.unit).into(),
                })
                .collect();
            ("value", values, None)
        }
        Read::NoData => ("no-data", Vec::new(), None),
        Read::Negative(n) => (
            "negative",
            Vec::new(),
            Some(format!("{n:02X} {}", nrc::name(n))),
        ),
        Read::PendingUnresolved => ("pending-unresolved", Vec::new(), None),
    };
    Body::Pid {
        request,
        outcome: outcome.into(),
        values,
        nrc,
        error: None,
        rtt_ms: Some(rtt),
    }
}

fn pid_error(request: String, error: String, rtt: i64) -> Body {
    Body::Pid {
        request,
        outcome: "error".into(),
        values: Vec::new(),
        nrc: None,
        error: Some(error),
        rtt_ms: Some(rtt),
    }
}

fn note(queue: &PhoneQueue, text: String) {
    let n = text.len();
    queue.push(utc_ms(), Body::Note { text }, n);
}

fn phone_loop(mut connect: Connect, queue: &PhoneQueue, stop: &AtomicBool, retry: Duration) {
    let mut last_failure = String::new();
    while !stop.load(Ordering::SeqCst) {
        match connect() {
            Ok(mut s) => {
                last_failure.clear();
                note(queue, format!("phone stream attached: {}", s.describe()));
                let why = read_stream(s.as_mut(), queue, stop);
                // The attachment can drop frames until its producer stops, so its last count
                // is taken after that and reaches the recording before its end entry.
                s.quiesce();
                queue.count_relay(s.take_dropped());
                note(queue, format!("phone stream ended: {why}"));
            }
            // A relay that stays away is noted once, not every retry.
            Err(e) => {
                let why = e.to_string();
                if why != last_failure {
                    let text = format!(
                        "phone stream not attached: {why}; trying again every {} s",
                        retry.as_secs()
                    );
                    note(queue, text);
                    last_failure = why;
                }
            }
        }
        let until = Instant::now() + retry;
        while !stop.load(Ordering::SeqCst) && Instant::now() < until {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Reads one attachment until it fails or the run stops; returns why it ended. Lines are
/// stamped as they are read, before they wait in the queue.
fn read_stream(s: &mut dyn Stream, queue: &PhoneQueue, stop: &AtomicBool) -> String {
    let mut split = LineSplitter::default();
    let mut buf = vec![0u8; 16 * 1024];
    while !stop.load(Ordering::SeqCst) {
        let read = s.read(&mut buf, Duration::from_millis(200));
        queue.count_relay(s.take_dropped());
        let n = match read {
            Ok(n) => n,
            Err(e) => return e.to_string(),
        };
        let at = utc_ms();
        for piece in split.feed(&buf[..n]) {
            let (body, bytes) = match piece {
                Piece::Line(text) => {
                    let bytes = text.len();
                    let body = match serde_json::from_str::<serde_json::Value>(&text) {
                        Ok(line @ serde_json::Value::Object(_)) => Body::Phone { line },
                        _ => Body::PhoneBad {
                            why: "not a JSON object".into(),
                            start: text.chars().take(80).collect(),
                        },
                    };
                    (body, bytes)
                }
                Piece::Bad { why, start } => {
                    let bytes = start.len();
                    let body = Body::PhoneBad {
                        why: why.into(),
                        start,
                    };
                    (body, bytes)
                }
            };
            queue.push(at, body, bytes);
        }
    }
    "the run stopped".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_wall_clock_step_during_a_request_never_makes_its_round_trip_negative() {
        // The wall clock steps back 10 s each time it is read, as a time sync might.
        let wall = Cell::new(1_000_000);
        let read_wall = || {
            let t = wall.get();
            wall.set(t - 10_000);
            t
        };
        let (at, rtt, ()) = timed(read_wall, || thread::sleep(Duration::from_millis(30)));
        assert!((30..5_000).contains(&rtt), "round trip {rtt} ms");
        assert_eq!(at, 1_000_000 + rtt / 2);
    }
}
