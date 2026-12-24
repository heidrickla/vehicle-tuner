//! One connection to a vehicle, real or simulated. A thread owns the link: it reads the live
//! values in turn and, between them, does what the page asks. What it finds goes into the shared
//! state the web layer shows.
//!
//! A write checks that the vehicle is the right one, that it stands still and that the block still
//! holds what the page showed, opens the module's extended session, unlocks the module where it wants that and
//! its key is known, saves the block, records the write, sends it, and reads the block back. What the module holds afterwards
//! decides the outcome, not what it answered.

use crate::plan::Plan;
use crate::sim::SimVehicle;
use crate::store::{Change, LastLive, Status, Store, Volts};
use crate::vehicle::Merged;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use vt_diag::profile::Profile;
use vt_diag::{DiagError, Read, identity, nrc, obd, pids, uds};
use vt_link::elm::SPLIT_LONG_REQUESTS;
use vt_link::guard::{configuration_key, unlocks};
use vt_link::isotp::FrameError;
use vt_link::replay::{from_hex, to_hex};
use vt_link::{Link, LinkError, Reset, Target, Transport, WriteGrant};
use vt_probe::{Options, RunInfo, Snapshot, iso_timestamp, now_unix};

pub type Opener = Box<dyn FnOnce() -> Result<Box<dyn Transport>, String> + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Connecting,
    Live,
    /// The page ended it and the thread has not let go of the adapter yet.
    Closing,
    /// Ended by the page.
    Closed,
    /// Ended by itself; `Shared::detail` says why.
    Lost,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    /// "read" or "write".
    pub kind: &'static str,
    pub detail: String,
}

/// What the page is told about the connection.
#[derive(Debug, Clone, Serialize)]
pub struct Shared {
    pub phase: Phase,
    pub detail: String,
    pub adapter: Option<String>,
    pub volts: Option<f64>,
    pub volts_at: Option<String>,
    /// PID to its last value and when it was read.
    pub values: BTreeMap<u8, (f64, String)>,
    /// Whether the engine computer answers.
    pub engine_computer: bool,
    pub job: Option<Job>,
    /// The outcome of the last finished job, until the next one starts.
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub text: String,
    /// The change a write recorded.
    pub change: Option<String>,
}

pub enum Command {
    Read,
    /// A plan the page confirmed, and what the guard may let through for it.
    Write(Box<Plan>, WriteGrant),
    Close,
}

/// One saved read, as the page lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReadInfo {
    pub file: String,
    pub at: String,
    pub volts: Option<f64>,
    pub modules: usize,
    pub stopped_early: bool,
    pub confirmed: bool,
}

impl ReadInfo {
    pub fn new(file: &str, s: &Snapshot, confirmed: bool) -> ReadInfo {
        ReadInfo {
            file: file.to_string(),
            at: s.taken_at.clone(),
            volts: s
                .adapter
                .as_ref()
                .and_then(|a| a.voltage.as_deref())
                .and_then(volts),
            modules: s.modules.iter().filter(|m| m.found_on.is_some()).count(),
            stopped_early: s.aborted.is_some(),
            confirmed,
        }
    }
}

/// STVR's answer, such as `12.48`, with or without its unit.
fn volts(answer: &str) -> Option<f64> {
    answer
        .trim()
        .trim_end_matches(['V', 'v'])
        .trim()
        .parse()
        .ok()
}

/// Everything a session works on.
pub struct Bench {
    pub profile: Profile,
    pub merged: Arc<Mutex<Merged>>,
    pub store: Arc<Store>,
    /// Where a full read of a real vehicle is saved.
    pub reads: Option<PathBuf>,
    pub read_list: Arc<Mutex<Vec<ReadInfo>>>,
    /// Counts what changed in `merged` or `store`, so the page knows to load again.
    pub revision: Arc<Mutex<u64>>,
    /// How long between rounds of live values.
    pub interval: Duration,
    pub options: Options,
}

pub struct Session {
    pub vehicle: String,
    pub simulated: Option<Arc<Mutex<SimVehicle>>>,
    pub shared: Arc<Mutex<Shared>>,
    commands: Sender<Command>,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The live values shown, the quick ones first: they are read every round, the rest every fifth.
const QUICK: &[u8] = &[0x0C, 0x0D, 0x04, 0x0B, 0x11, 0x0E];
const SLOW: &[u8] = &[
    0x05, 0x0F, 0x46, 0x2F, 0x42, 0x33, 0x1F, 0x31, 0x21, 0x5C, 0xA6,
];
const SPEED: u8 = 0x0D;
const RPM: u8 = 0x0C;
/// How often a voltage goes into the history.
const HISTORY_EVERY: Duration = Duration::from_secs(60);

impl Session {
    pub fn start(
        vehicle: &str,
        simulated: Option<Arc<Mutex<SimVehicle>>>,
        open: Opener,
        bench: Bench,
    ) -> Session {
        let shared = Arc::new(Mutex::new(Shared {
            phase: Phase::Connecting,
            detail: "Opening the connection".into(),
            adapter: None,
            volts: None,
            volts_at: None,
            values: BTreeMap::new(),
            engine_computer: false,
            job: None,
            outcome: None,
        }));
        let (commands, inbox) = channel();
        let state = Arc::clone(&shared);
        std::thread::spawn(move || {
            let end = open().and_then(|t| Worker::new(t, bench, Arc::clone(&state), inbox).run());
            let mut s = lock(&state);
            s.job = None;
            match end {
                Ok(()) => {
                    s.phase = Phase::Closed;
                    s.detail = "Disconnected".into();
                }
                Err(why) => {
                    s.phase = Phase::Lost;
                    s.detail = why;
                }
            }
        });
        Session {
            vehicle: vehicle.to_string(),
            simulated,
            shared,
            commands,
        }
    }

    pub fn send(&self, c: Command) -> Result<(), String> {
        let gone = || "The connection has ended. Connect again first.".to_string();
        if let Command::Read | Command::Write(..) = c {
            let mut s = lock(&self.shared);
            if s.phase != Phase::Live {
                return Err(gone());
            }
            if s.job.is_some() {
                return Err("Wait for the current job to finish.".into());
            }
            // Taken here, not by the worker, so a second request cannot slip in behind it.
            s.job = Some(Job {
                kind: if matches!(c, Command::Read) {
                    "read"
                } else {
                    "write"
                },
                detail: "Starting".into(),
            });
            s.outcome = None;
        }
        self.commands.send(c).map_err(|_| gone())
    }

    pub fn live(&self) -> bool {
        matches!(lock(&self.shared).phase, Phase::Live | Phase::Connecting)
    }

    /// Asks the thread to end. The adapter is free once `ended` says so.
    pub fn close(&self) {
        let mut s = lock(&self.shared);
        if matches!(s.phase, Phase::Live | Phase::Connecting) {
            s.phase = Phase::Closing;
            s.detail = "Disconnecting".into();
        }
        let _ = self.commands.send(Command::Close);
    }

    pub fn ended(&self) -> bool {
        matches!(lock(&self.shared).phase, Phase::Closed | Phase::Lost)
    }
}

struct Worker {
    link: Link<Box<dyn Transport>>,
    bench: Bench,
    shared: Arc<Mutex<Shared>>,
    inbox: Receiver<Command>,
    pids: Vec<u8>,
    /// The bus the adapter is on.
    bus: Option<String>,
}

/// An error that ends the session: the adapter or the way to it is gone.
type Fatal = String;

/// How long a write with no final answer may take to show in the block.
const LATE_WRITE: Duration = Duration::from_secs(3);

/// Why the link has no answer to a write, with the adapter still in step.
fn unsent(e: &DiagError) -> &'static str {
    match e {
        DiagError::Link(LinkError::Adapter { sent, .. }) if sent == SPLIT_LONG_REQUESTS => {
            "The adapter cannot send a message this long."
        }
        DiagError::Link(LinkError::Adapter { lines, .. })
            if lines.iter().any(|l| l == "FC RX TIMEOUT") =>
        {
            "The module did not let the adapter send the rest of the message."
        }
        DiagError::Link(LinkError::Frame {
            error: FrameError::FlowControl { .. },
            ..
        }) => "The module has no room for a message this long.",
        _ => "The module's answer to the write made no sense.",
    }
}

/// What a module's refusal means, and its name for whoever looks it up.
fn refusal(code: u8) -> String {
    let why = match code {
        0x33 => "it wants a security unlock, and this tool has no key it takes",
        0x35 => "it did not take the unlock key",
        0x36 | 0x37 => "it takes no unlock key for now, after a wrong one",
        0x22 => "it says the conditions are not right for it now",
        0x7E | 0x7F => "it does not take this in the session it is in",
        0x31 => "it does not take this value or this block",
        0x13 => "it expects a message of another length",
        0x72 => "it could not store the value",
        0x11 | 0x12 => "it does not know the request",
        _ => "it gave a reason this tool has no words for",
    };
    format!("{why} ({}, {code:02X})", nrc::name(code))
}

fn plain(e: &DiagError) -> String {
    match e {
        DiagError::Link(LinkError::Io(e)) => format!("The connection was lost: {e}"),
        DiagError::Link(LinkError::Timeout { .. }) => "The adapter stopped answering.".into(),
        // The error's own words can hold the frames received, a VIN among them.
        _ => "The adapter's answer made no sense.".into(),
    }
}

impl Worker {
    fn new(
        transport: Box<dyn Transport>,
        bench: Bench,
        shared: Arc<Mutex<Shared>>,
        inbox: Receiver<Command>,
    ) -> Worker {
        Worker {
            link: Link::new(transport),
            bench,
            shared,
            inbox,
            pids: Vec::new(),
            bus: None,
        }
    }

    fn tell(&self, f: impl FnOnce(&mut Shared)) {
        f(&mut lock(&self.shared));
    }

    fn say(&self, detail: &str) {
        self.tell(|s| match &mut s.job {
            Some(j) => j.detail = detail.into(),
            None => s.detail = detail.into(),
        });
    }

    fn changed(&self) {
        *lock(&self.bench.revision) += 1;
    }

    fn run(mut self) -> Result<(), Fatal> {
        self.connect()?;
        let mut round = 0u32;
        let mut history: Option<Instant> = None;
        loop {
            if round.is_multiple_of(5) || history.is_none() {
                self.read_volts()?;
            }
            self.read_values(round)?;
            if history.is_none_or(|t| t.elapsed() >= HISTORY_EVERY) {
                self.keep_history();
                history = Some(Instant::now());
            }
            round = round.wrapping_add(1);
            // The page needs none of the exchanges, so none pile up.
            self.link.drain_log();
            match self.inbox.recv_timeout(self.bench.interval) {
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) | Ok(Command::Close) => {
                    self.keep_history();
                    return Ok(());
                }
                Ok(Command::Read) => {
                    let outcome = self.read_everything()?;
                    self.finish(outcome);
                }
                Ok(Command::Write(plan, grant)) => {
                    let outcome = self.write(&plan, grant)?;
                    self.finish(outcome);
                }
            }
        }
    }

    fn finish(&self, outcome: Outcome) {
        self.changed();
        self.tell(|s| {
            s.job = None;
            s.outcome = Some(outcome);
        });
    }

    /// Resets the adapter, names the vehicle and learns which live values it has.
    fn connect(&mut self) -> Result<(), Fatal> {
        self.say("Finding the adapter");
        let id = self
            .link
            .init(Reset::Full)
            .map_err(|e| plain(&DiagError::Link(e)))?;
        self.tell(|s| s.adapter = id.device.clone().or(id.firmware.clone()).or(id.elm.clone()));
        self.say("Checking which vehicle this is");
        self.go_to_engine()?;
        let modules: Vec<Target> = self
            .bench
            .profile
            .modules
            .iter()
            .filter(|m| {
                m.bus
                    .as_ref()
                    .is_none_or(|b| *b == self.bench.profile.obd.bus)
            })
            .map(|m| Target {
                request: m.request,
                response: m.response,
            })
            .collect();
        let engine = self.engine();
        let found = identity::identify(&mut self.link, engine, &modules);
        if let Some(e) = found.failed {
            return Err(plain(&DiagError::Link(e)));
        }
        // The mismatch itself names both VINs, which the page does not show.
        if self
            .bench
            .profile
            .check_vehicle(found.vin.as_deref())
            .is_err()
        {
            return Err(match &found.vin {
                None => "No module gave a VIN, so it is not certain which vehicle this is. Turn the ignition on and connect again.",
                Some(_) => "This is a different vehicle from the one picked. Pick the right one and connect again.",
            }
            .into());
        }
        // A profile that names no VIN fits any vehicle, but the saved reads are of one.
        let known = lock(&self.bench.merged).vin.clone();
        if let (Some(now), Some(before)) = (&found.vin, &known)
            && !now.eq_ignore_ascii_case(before)
        {
            return Err(
                "This is not the vehicle the saved reads are of. Pick the right one and connect again."
                    .into(),
            );
        }
        if found.vin.is_some() {
            lock(&self.bench.merged).vin = found.vin;
        }
        let known = lock(&self.bench.merged).pids.clone();
        let supported = match self.soft(obd::supported_pids)? {
            Some(Read::Value(p)) => {
                lock(&self.bench.merged).pids = p.clone();
                p
            }
            _ => known,
        };
        self.pids = supported;
        self.settle_unknown()?;
        self.go_to_engine()?;
        self.changed();
        self.tell(|s| {
            if s.phase == Phase::Connecting {
                s.phase = Phase::Live;
                s.detail = "Connected".into();
            }
        });
        Ok(())
    }

    fn engine(&self) -> Target {
        Target {
            request: self.bench.profile.obd.request,
            response: self.bench.profile.obd.response,
        }
    }

    /// Puts the adapter on a bus of the profile, unless it is there. False when the bus is silent:
    /// its speed is then not known, and a request at the wrong one would disturb it.
    fn go_to_bus(&mut self, id: &str) -> Result<bool, Fatal> {
        if self.bus.as_deref() == Some(id) {
            return Ok(true);
        }
        let bus = self
            .bench
            .profile
            .buses
            .iter()
            .find(|b| b.id == id)
            .cloned()
            .ok_or_else(|| format!("no bus {id}"))?;
        self.bus = None;
        let record = vt_probe::select_bus(&mut self.link, &bus, &self.bench.options)
            .map_err(|_| "The adapter stopped answering while it changed networks.")?;
        if record.baud.is_none() {
            return Ok(false);
        }
        self.link
            .set_vehicle_timeout(self.bench.options.vehicle_timeout_ms)
            .map_err(|e| plain(&DiagError::Link(e)))?;
        self.bus = Some(id.to_string());
        Ok(true)
    }

    fn go_to_engine(&mut self) -> Result<(), Fatal> {
        let bus = self.bench.profile.obd.bus.clone();
        if !self.go_to_bus(&bus)? {
            return Err("The vehicle is silent. Turn the ignition on and connect again.".into());
        }
        let engine = self.engine();
        self.link
            .set_target(engine)
            .map_err(|e| plain(&DiagError::Link(e)))
    }

    /// Runs one read; `None` is a reply that made no sense, an error the end of the link.
    fn soft<R>(
        &mut self,
        step: impl FnMut(&mut Link<Box<dyn Transport>>) -> Result<R, DiagError>,
    ) -> Result<Option<R>, Fatal> {
        match identity::twice(&mut self.link, step) {
            Ok(r) => Ok(Some(r)),
            Err(e) if identity::content_error(&self.link, &e) => Ok(None),
            Err(e) => Err(plain(&e)),
        }
    }

    fn read_volts(&mut self) -> Result<(), Fatal> {
        let answer = self
            .link
            .query("STVR")
            .map_err(|e| plain(&DiagError::Link(e)))?;
        let volts = answer.as_deref().and_then(volts);
        self.tell(|s| {
            if volts.is_some() {
                s.volts = volts;
                s.volts_at = Some(iso_timestamp(now_unix()));
            }
        });
        Ok(())
    }

    fn read_values(&mut self, round: u32) -> Result<(), Fatal> {
        let mut groups: Vec<&[u8]> = vec![QUICK];
        if round.is_multiple_of(5) {
            groups.extend(SLOW.chunks(pids::MAX_PER_REQUEST));
        }
        let mut answered = false;
        for group in groups {
            let ask: Vec<u8> = group
                .iter()
                .copied()
                .filter(|p| self.pids.contains(p))
                .collect();
            if ask.is_empty() {
                continue;
            }
            if let Some(Read::Value(values)) = self.soft(|l| pids::read(l, &ask))? {
                answered = true;
                let at = iso_timestamp(now_unix());
                self.tell(|s| {
                    for v in values {
                        s.values.insert(v.pid, (v.value, at.clone()));
                    }
                });
            }
        }
        self.tell(|s| {
            s.engine_computer = answered;
        });
        Ok(())
    }

    fn keep_history(&self) {
        let (volts, last) = {
            let s = lock(&self.shared);
            let running = s
                .engine_computer
                .then(|| s.values.get(&RPM).map(|(r, _)| *r > 0.0))
                .flatten();
            let volts =
                s.volts
                    .zip(s.volts_at.clone())
                    .map(|(volts, at)| Volts { at, volts, running });
            let last = s
                .values
                .values()
                .map(|(_, at)| at)
                .max()
                .map(|at| LastLive {
                    at: at.clone(),
                    values: s.values.iter().map(|(p, (v, _))| (*p, *v)).collect(),
                });
            (volts, last)
        };
        let kept = volts
            .map_or(Ok(()), |v| self.bench.store.add_volts(v))
            .and(last.map_or(Ok(()), |l| self.bench.store.set_last_live(l)));
        if let Err(e) = kept {
            self.tell(|s| s.detail = format!("Connected, but the history is not being kept: {e}"));
        }
    }

    /// The full read vt-probe does: every module, its blocks and its codes.
    fn read_everything(&mut self) -> Result<Outcome, Fatal> {
        self.link.drain_log();
        let now = now_unix();
        let info = RunInfo {
            taken_at: iso_timestamp(now),
            tool: format!("vt-dash {}", env!("CARGO_PKG_VERSION")),
            recording: None,
        };
        let shared = Arc::clone(&self.shared);
        let mut progress = |what: &str| {
            if let Some(j) = &mut lock(&shared).job {
                j.detail = format!("Reading {what}");
            }
        };
        self.bus = None;
        let snapshot = vt_probe::run_with(
            &mut self.link,
            &self.bench.profile,
            &self.bench.options,
            info,
            &mut progress,
        );
        let answered = snapshot
            .modules
            .iter()
            .filter(|m| m.found_on.is_some())
            .count();
        let right = self
            .bench
            .profile
            .check_vehicle(snapshot.vehicle_vin().as_deref())
            .is_ok();
        let mut saved = Ok(());
        if right && answered > 0 {
            lock(&self.bench.merged).absorb(&snapshot);
            if let Some(dir) = &self.bench.reads {
                let name = format!(
                    "{}-{}.json",
                    self.bench.profile.id,
                    vt_probe::compact_timestamp(now)
                );
                saved = std::fs::create_dir_all(dir)
                    .map_err(|e| e.to_string())
                    .and_then(|()| {
                        std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(dir.join(&name))
                            .map_err(|e| e.to_string())
                    })
                    .and_then(|f| {
                        serde_json::to_writer_pretty(f, &snapshot).map_err(|e| e.to_string())
                    });
                lock(&self.bench.read_list).push(ReadInfo::new(&name, &snapshot, true));
            }
            self.changed();
        }
        if snapshot.aborted.is_some() && self.link.out_of_step().is_some() {
            return Err("The read stopped early: the adapter stopped answering.".into());
        }
        self.link.drain_log();
        self.go_to_engine()?;
        let (ok, text) = if !right {
            (
                false,
                "The read did not name this vehicle, so it is not used.".to_string(),
            )
        } else if let Err(e) = saved {
            (
                false,
                format!("{answered} modules read, but the read could not be saved: {e}"),
            )
        } else if snapshot.aborted.is_some() {
            (
                false,
                format!("{answered} modules read, then an answer made no sense and it stopped."),
            )
        } else {
            (true, format!("{answered} modules read."))
        };
        Ok(Outcome {
            ok,
            text,
            change: None,
        })
    }

    /// Goes to a module, on the bus it answered on or, failing that, the profile's. False when
    /// that bus is silent.
    fn go_to_module(&mut self, request: u16) -> Result<bool, Fatal> {
        let known = {
            let m = lock(&self.bench.merged);
            m.module(request).map(|m| (m.response, m.bus.clone()))
        };
        let (response, bus) = known.ok_or("the vehicle has no such module")?;
        let id = bus
            .and_then(|name| self.bench.profile.buses.iter().find(|b| b.name == name))
            .map(|b| b.id.clone())
            .or_else(|| {
                self.bench
                    .profile
                    .modules
                    .iter()
                    .find(|m| m.request == request)
                    .and_then(|m| m.bus.clone())
            })
            .unwrap_or_else(|| self.bench.profile.obd.bus.clone());
        if !self.go_to_bus(&id)? {
            return Ok(false);
        }
        self.link
            .set_target(Target { request, response })
            .map_err(|e| plain(&DiagError::Link(e)))?;
        Ok(true)
    }

    fn read_block(&mut self, request: u16, did: u16) -> Result<Option<Vec<u8>>, Fatal> {
        if !self.go_to_module(request)? {
            return Ok(None);
        }
        Ok(match self.soft(|l| uds::read_did(l, did))? {
            Some(Read::Value(v)) => Some(v),
            _ => None,
        })
    }

    fn hold(&self, request: u16, did: u16, data: &[u8]) {
        if let Some(m) = lock(&self.bench.merged).module_mut(request) {
            m.blocks.insert(did, data.to_vec());
            m.read_at = Some(iso_timestamp(now_unix()));
        }
    }

    fn write(&mut self, plan: &Plan, grant: WriteGrant) -> Result<Outcome, Fatal> {
        self.link.grant_writes(Some(grant));
        let outcome = self.write_checked(plan);
        self.link.grant_writes(None);
        let outcome = outcome?;
        if let Err(why) = self.go_to_engine() {
            // The write is settled even if the connection is not.
            self.finish(outcome);
            return Err(why);
        }
        Ok(outcome)
    }

    fn write_checked(&mut self, plan: &Plan) -> Result<Outcome, Fatal> {
        let refused = |text: String| {
            Ok(Outcome {
                ok: false,
                text: format!("Nothing was written. {text}"),
                change: None,
            })
        };
        self.say("Checking the vehicle");
        self.go_to_engine()?;
        let vin = match self.soft(obd::vin)? {
            Some(Read::Value(v)) => Some(v.text),
            _ => None,
        };
        if vin.is_none() || vin != lock(&self.bench.merged).vin {
            return refused(
                "The engine computer did not name this vehicle. Is the ignition on?".into(),
            );
        }
        self.say("Checking that it stands still");
        match self.soft(|l| pids::read(l, &[SPEED]))? {
            Some(Read::Value(v)) if v.iter().all(|v| v.value == 0.0) => {}
            Some(Read::Value(_)) => {
                return refused("The vehicle is moving. Park it first.".into());
            }
            _ => {
                return refused(
                    "The speed could not be read, so it is not certain that the vehicle is parked. Is the ignition on?"
                        .into(),
                );
            }
        }
        self.say("Reading the current value");
        let now = self.read_block(plan.request, plan.did)?;
        if let Some(now) = &now {
            // An earlier write whose outcome is open must not be judged by what this one leaves.
            for open in self.unsettled(plan.request, plan.did) {
                self.settle(open, now);
            }
        }
        match now {
            Some(now) if now == plan.old_data => {}
            Some(now) => {
                self.hold(plan.request, plan.did, &now);
                return refused(
                    "The vehicle's value has changed since the page read it. Look at it again and choose once more."
                        .into(),
                );
            }
            None => return refused(format!("The {} did not answer.", plan.module)),
        }
        self.say("Opening the session a write needs");
        if let Err(why) = self.step(uds::extended_session)? {
            return refused(format!(
                "The {} did not open the session a write needs: {why}.",
                plan.module
            ));
        }
        if unlocks(plan.request) {
            self.say("Unlocking the module");
            if let Err(why) = self.unlock(plan.request)? {
                return refused(format!("The {} did not unlock: {why}.", plan.module));
            }
        }
        let mut change = plan.change();
        self.say("Saving the original value");
        match self.bench.store.back_up(&change) {
            Ok(name) => change.backup = name,
            Err(e) => return refused(e),
        }
        if let Err(e) = self.bench.store.record(&change) {
            return refused(e);
        }
        self.say("Writing");
        let answer = uds::write_did(&mut self.link, plan.did, &plan.new_data);
        let said = match &answer {
            Ok(Read::Value(())) => None,
            Ok(Read::Negative(n)) => Some(format!(
                "The {} refused the write: {}.",
                plan.module,
                refusal(*n)
            )),
            Ok(Read::NoData) => Some("The module did not answer the write.".into()),
            Ok(Read::PendingUnresolved) => {
                Some("The module asked for more time and then said nothing.".into())
            }
            Err(DiagError::Link(LinkError::Refused { refusal, .. })) => {
                change.status = Status::Unchanged;
                change.detail = format!("The tool held it back: {refusal}.");
                return self.close_change(change);
            }
            Err(e) if identity::content_error(&self.link, e) => Some(unsent(e).into()),
            Err(e) => {
                let why = plain(e);
                self.lose_track(change, &why);
                return Err(why);
            }
        };
        self.say("Reading it back");
        // Without a final answer the module may still be storing the write.
        let open = matches!(answer, Ok(Read::NoData | Read::PendingUnresolved));
        let give_up = Instant::now() + LATE_WRITE;
        let mut held = self.read_block(plan.request, plan.did);
        while open
            && Instant::now() < give_up
            && matches!(&held, Ok(h) if h.as_ref().is_none_or(|now| *now == plan.old_data))
        {
            std::thread::sleep(LATE_WRITE / 8);
            held = self.read_block(plan.request, plan.did);
        }
        match held {
            Ok(Some(now)) => self.judge(&mut change, &now, said.as_deref()),
            Ok(None) => {
                change.status = Status::Unknown;
                change.detail = "The module did not answer when the value was read back.".into();
            }
            Err(why) => {
                self.lose_track(change, &why);
                return Err(why);
            }
        }
        self.close_change(change)
    }

    /// One step towards a write, or why the module or the guard did not let it happen.
    fn step<R>(
        &mut self,
        ask: impl FnMut(&mut Link<Box<dyn Transport>>) -> Result<Read<R>, DiagError>,
    ) -> Result<Result<R, String>, Fatal> {
        Ok(match identity::twice(&mut self.link, ask) {
            Ok(Read::Value(v)) => Ok(v),
            Ok(Read::Negative(n)) => Err(refusal(n)),
            Ok(Read::NoData | Read::PendingUnresolved) => Err("it did not answer".into()),
            Err(DiagError::Link(LinkError::Refused { refusal, .. })) => {
                Err(format!("the tool held it back, as {refusal}"))
            }
            Err(e) if identity::content_error(&self.link, &e) => {
                Err("its answer made no sense".into())
            }
            Err(e) => return Err(plain(&e)),
        })
    }

    /// The configuration unlock, which lasts as long as the extended session.
    fn unlock(&mut self, request: u16) -> Result<Result<(), String>, Fatal> {
        let seed = match self.step(uds::configuration_seed)? {
            Ok(seed) => seed,
            Err(why) => return Ok(Err(why)),
        };
        if seed == [0; 3] {
            return Ok(Ok(()));
        }
        match configuration_key(request, seed) {
            Some(key) => self.step(|l| uds::configuration_key(l, key)),
            None => Ok(Err("this tool has no key for it".into())),
        }
    }

    /// What the block holds now decides what became of the write.
    fn judge(&self, change: &mut Change, now: &[u8], said: Option<&str>) {
        self.hold(change.request, change.did, now);
        change.read_back = Some(to_hex(now));
        let is = |hex: &str| from_hex(hex).as_deref() == Some(now);
        (change.status, change.detail) = if is(&change.new_data) {
            (
                Status::Verified,
                "Written, and read back the same.".to_string(),
            )
        } else if is(&change.old_data) {
            (
                Status::Unchanged,
                format!(
                    "{} It still holds the old value.",
                    said.unwrap_or("The module accepted the write and did not keep it.")
                ),
            )
        } else {
            (
                Status::Mismatch,
                "The module holds something other than what was written. Restore the original."
                    .to_string(),
            )
        };
    }

    fn close_change(&self, change: Change) -> Result<Outcome, Fatal> {
        let kept = self.bench.store.record(&change);
        if change.status == Status::Verified {
            // A restore that went wrong and was put right settles the change it was for as well.
            let mut next = change.restores.clone();
            while let Some(mut first) = next.and_then(|id| self.bench.store.change(&id)) {
                first.restored_by = Some(change.id.clone());
                let _ = self.bench.store.record(&first);
                next = first.restores;
            }
        }
        let mut text = change.detail.clone();
        if let Err(e) = kept {
            text.push_str(&format!(" The record of it could not be saved: {e}"));
        }
        Ok(Outcome {
            ok: change.status == Status::Verified,
            text,
            change: Some(change.id),
        })
    }

    /// The connection went during a write: what the module holds is unknown until it is read.
    fn lose_track(&self, mut change: Change, why: &str) {
        change.status = Status::Unknown;
        let why = why.trim_end_matches('.');
        change.detail = format!(
            "{why}. It is not known whether the module took the write. Connect again and it will be read."
        );
        let id = change.id.clone();
        let text = change.detail.clone();
        let _ = self.bench.store.record(&change);
        self.changed();
        self.tell(|s| {
            s.outcome = Some(Outcome {
                ok: false,
                text,
                change: Some(id),
            });
        });
    }

    /// Reads back every write an earlier connection lost track of.
    fn settle_unknown(&mut self) -> Result<(), Fatal> {
        let changes = self.bench.store.changes();
        for change in changes.into_iter().filter(|c| c.status == Status::Unknown) {
            self.say(&format!("Checking an interrupted change: {}", change.title));
            if let Some(now) = self.read_block(change.request, change.did)? {
                self.settle(change, &now);
            }
        }
        Ok(())
    }

    fn unsettled(&self, request: u16, did: u16) -> Vec<Change> {
        let mut all = self.bench.store.changes();
        all.retain(|c| c.status == Status::Unknown && (c.request, c.did) == (request, did));
        all
    }

    fn settle(&self, mut change: Change, now: &[u8]) {
        self.judge(&mut change, now, Some("The write did not arrive."));
        let _ = self.close_change(change);
        self.changed();
    }
}
