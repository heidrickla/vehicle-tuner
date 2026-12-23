//! What the pages show and what they may ask for, apart from HTTP.

use crate::plan::Plan;
use crate::session::{Bench, Command, Opener, ReadInfo, Session, Shared, lock};
use crate::settings::{Connection, NOT_OPEN, NOT_OPEN_WHOLE, Setting, grant, mark_untried, permit};
use crate::sim::{Fault, SimTransport, SimVehicle};
use crate::store::{Change, LastLive, Store, Volts};
use crate::vehicle::{Code, Maker, Merged, ModuleState, Vehicle, module_title, vin_tail};
use crate::{durango, f150};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vt_diag::pids;
use vt_link::{Address, Transport, WriteGrant};
use vt_probe::{Options, compact_timestamp, iso_timestamp, now_unix};

pub struct Config {
    pub data: PathBuf,
    pub state: PathBuf,
    /// The adapter offered on the page.
    pub adapter: Option<String>,
    pub token_file: Option<PathBuf>,
    /// Whether other computers can reach the page. A relay address gets the relay's token and a
    /// serial one opens a device, so from there only the adapter named at the start is taken.
    pub shared: bool,
    /// How long the simulated vehicle takes over each request.
    pub pace: Duration,
    pub interval: Duration,
}

/// One set of data behind a vehicle's pages: what was read from the real one, or the simulated
/// one's copy.
#[derive(Clone)]
struct Side {
    merged: Arc<Mutex<Merged>>,
    store: Arc<Store>,
    reads: Arc<Mutex<Vec<ReadInfo>>>,
    revision: Arc<Mutex<u64>>,
}

struct Shown {
    vehicle: Vehicle,
    real: Side,
    simulated: Mutex<Option<(Arc<Mutex<SimVehicle>>, Side)>>,
}

pub struct App {
    config: Config,
    vehicles: Vec<Shown>,
    session: Mutex<Option<Session>>,
    /// Plans shown and not yet confirmed, good only for the connection they were made on.
    plans: Mutex<HashMap<String, (Plan, WriteGrant)>>,
    count: AtomicU64,
    pub notes: Vec<String>,
}

#[derive(Serialize)]
pub struct Listed {
    id: String,
    title: String,
    subtitle: String,
    vin: Option<String>,
    last_read: Option<String>,
}

#[derive(Serialize)]
pub struct Overview {
    vehicles: Vec<Listed>,
    adapter: Option<String>,
    pids: Vec<PidName>,
}

#[derive(Serialize)]
struct PidName {
    pid: u8,
    name: &'static str,
    unit: &'static str,
}

#[derive(Serialize)]
pub struct Page {
    id: String,
    title: String,
    subtitle: String,
    vin: Option<String>,
    simulated: bool,
    revision: u64,
    modules: Vec<ModuleRow>,
    /// Modules in the vehicle's list that never answered.
    silent: Vec<ModuleRow>,
    reads: Vec<ReadInfo>,
    volts: Vec<Volts>,
    supported_pids: Vec<u8>,
    last_live: Option<LastLive>,
    settings: Vec<Setting>,
    /// Why the settings are missing or hold no values, for the whole list.
    settings_note: Option<String>,
    changes: Vec<Change>,
}

#[derive(Serialize)]
struct ModuleRow {
    name: Option<String>,
    title: String,
    request: String,
    bus: Option<String>,
    read_at: Option<String>,
    ids: Vec<(&'static str, String)>,
    blocks: usize,
    codes: Option<CodesRow>,
}

#[derive(Serialize)]
struct CodesRow {
    at: String,
    stored: Vec<Code>,
    supported: usize,
}

#[derive(Serialize)]
pub struct LiveState {
    connection: Option<LiveConnection>,
    /// Vehicle to the number of the data its page shows.
    revisions: HashMap<String, u64>,
}

#[derive(Serialize)]
struct LiveConnection {
    vehicle: String,
    simulated: bool,
    fault: Option<Fault>,
    #[serde(flatten)]
    shared: Shared,
}

#[derive(Serialize)]
pub struct PlanView {
    id: String,
    title: String,
    module: String,
    old: String,
    new: String,
    lines: Vec<crate::plan::LineChange>,
    bytes_changed: usize,
    notes: Vec<String>,
    simulated: bool,
    restores: bool,
}

/// Identification DIDs worth showing. The VIN and the serial numbers are not among them.
const ID_NAMES: &[(&str, &str)] = &[
    ("F187", "Part number"),
    ("F111", "Hardware"),
    ("F113", "Assembly"),
    ("F188", "Software"),
    ("F124", "Calibration"),
    ("F191", "Hardware"),
];

const DURANGO_NOTE: &str = "No byte map of this vehicle's settings has been published or worked out yet, so their values are not known and none can be changed from here. The list shows what exists and its options.";
const NO_MAP_NOTE: &str = "No as-built map has been imported, so the settings cannot be decoded. The README says how to build it.";
const NO_READ_NOTE: &str = "No read of this vehicle has been saved yet. Connect and read everything, and its settings appear here.";

impl App {
    pub fn load(config: Config) -> Result<App, String> {
        let (vehicles, notes) = crate::vehicle::load(&config.data, &config.state)?;
        let mut shown = Vec::new();
        for vehicle in vehicles {
            let mut merged = Merged::new(&vehicle.profile);
            for r in &vehicle.reads {
                merged.absorb(&r.snapshot);
            }
            let store = Store::open(&config.state.join(&vehicle.id))?;
            // What a write left behind is newer than the reads taken before it.
            for c in store.changes() {
                if let Some(data) = c.read_back.as_deref().and_then(vt_link::replay::from_hex)
                    && let Some(m) = merged.module_mut(c.request)
                    && m.read_at.as_ref().is_none_or(|at| *at < c.at)
                {
                    m.blocks.insert(c.did, data);
                }
            }
            let reads = vehicle
                .reads
                .iter()
                .map(|r| ReadInfo::new(&r.file, &r.snapshot, r.confirmed))
                .collect();
            shown.push(Shown {
                real: Side {
                    merged: Arc::new(Mutex::new(merged)),
                    store: Arc::new(store),
                    reads: Arc::new(Mutex::new(reads)),
                    revision: Arc::default(),
                },
                vehicle,
                simulated: Mutex::new(None),
            });
        }
        Ok(App {
            config,
            vehicles: shown,
            session: Mutex::new(None),
            plans: Mutex::default(),
            count: AtomicU64::new(0),
            notes,
        })
    }

    fn shown(&self, id: &str) -> Result<&Shown, String> {
        self.vehicles
            .iter()
            .find(|v| v.vehicle.id == id)
            .ok_or_else(|| format!("no vehicle {id:?}"))
    }

    /// The data a vehicle's page shows now, and what it is connected to.
    fn side(&self, shown: &Shown) -> (Side, Connection) {
        let session = lock(&self.session);
        let here = session.as_ref().filter(|s| s.vehicle == shown.vehicle.id);
        match here {
            Some(s) if s.simulated.is_some() => {
                let connection = if s.live() {
                    Connection::Simulated
                } else {
                    Connection::None
                };
                match &*lock(&shown.simulated) {
                    Some((_, side)) => (side.clone(), connection),
                    None => (shown.real.clone(), Connection::None),
                }
            }
            Some(s) if s.live() => (shown.real.clone(), Connection::Vehicle),
            _ => (shown.real.clone(), Connection::None),
        }
    }

    pub fn overview(&self) -> Overview {
        Overview {
            vehicles: self
                .vehicles
                .iter()
                .map(|s| Listed {
                    id: s.vehicle.id.clone(),
                    title: s.vehicle.title.clone(),
                    subtitle: s.vehicle.subtitle.clone(),
                    vin: lock(&s.real.merged).vin.as_deref().map(vin_tail),
                    last_read: lock(&s.real.reads).last().map(|r| r.at.clone()),
                })
                .collect(),
            adapter: self.config.adapter.clone(),
            pids: pids::known()
                .map(|p| PidName {
                    pid: p.pid,
                    name: p.name,
                    unit: p.unit,
                })
                .collect(),
        }
    }

    fn settings(&self, v: &Vehicle, m: &Merged, connection: Connection) -> Vec<Setting> {
        let mut all = match v.maker {
            Maker::Ford => f150::settings(v, m),
            Maker::Dodge => durango::settings(),
        };
        permit(&mut all, &v.id, connection);
        all
    }

    pub fn page(&self, id: &str) -> Result<Page, String> {
        let shown = self.shown(id)?;
        let v = &shown.vehicle;
        let (side, connection) = self.side(shown);
        // Taken before the data, so a change in between makes the page load again.
        let revision = *lock(&side.revision);
        let merged = lock(&side.merged).clone();
        let mut settings = self.settings(v, &merged, connection);
        mark_untried(&mut settings, &shown.real.store.changes());
        let settings_note = match v.maker {
            Maker::Dodge => Some(DURANGO_NOTE),
            Maker::Ford if v.map.is_none() => Some(NO_MAP_NOTE),
            Maker::Ford if settings.is_empty() => Some(NO_READ_NOTE),
            Maker::Ford => None,
        };
        let reads = lock(&side.reads).clone();
        let mut volts: Vec<Volts> = reads
            .iter()
            .filter_map(|r| {
                Some(Volts {
                    at: r.at.clone(),
                    volts: r.volts?,
                    running: None,
                })
            })
            .chain(side.store.volts())
            .collect();
        volts.sort_by(|a, b| a.at.cmp(&b.at));
        let (modules, silent) = merged
            .modules
            .iter()
            .partition::<Vec<&ModuleState>, _>(|m| m.read_at.is_some());
        let rows = |list: Vec<&ModuleState>| list.iter().map(|m| row(v.maker, m)).collect();
        let mut changes = side.store.changes();
        changes.reverse();
        Ok(Page {
            id: v.id.clone(),
            title: v.title.clone(),
            subtitle: v.subtitle.clone(),
            vin: merged.vin.as_deref().map(vin_tail),
            simulated: !Arc::ptr_eq(&side.merged, &shown.real.merged),
            revision,
            modules: rows(modules),
            silent: rows(silent),
            reads,
            volts,
            supported_pids: merged.pids.clone(),
            last_live: side.store.last_live(),
            settings,
            settings_note: settings_note.map(Into::into),
            changes,
        })
    }

    pub fn live(&self) -> LiveState {
        let revisions = self
            .vehicles
            .iter()
            .map(|s| {
                let (side, _) = self.side(s);
                (s.vehicle.id.clone(), *lock(&side.revision))
            })
            .collect();
        let session = lock(&self.session);
        LiveState {
            revisions,
            connection: session.as_ref().map(|s| LiveConnection {
                vehicle: s.vehicle.clone(),
                simulated: s.simulated.is_some(),
                fault: s.simulated.as_ref().map(|v| lock(v).fault),
                shared: lock(&s.shared).clone(),
            }),
        }
    }

    pub fn connect(
        &self,
        id: &str,
        simulated: bool,
        reset: bool,
        address: Option<&str>,
    ) -> Result<(), String> {
        let shown = self.shown(id)?;
        let mut options = Options::default();
        let (open, side, sim, reads): (Opener, Side, _, _) = if simulated {
            // Its buses carry a frame at once, so there is nothing to wait for.
            options.listen = Duration::from_millis(60);
            let mut slot = lock(&shown.simulated);
            if reset {
                *slot = None;
            }
            let (vehicle, side) = slot.get_or_insert_with(|| self.simulate(shown)).clone();
            let (behind, pace) = (Arc::clone(&vehicle), self.config.pace);
            (
                Box::new(move || Ok(Box::new(SimTransport::new(behind, pace)) as _)),
                side,
                Some(vehicle),
                None,
            )
        } else {
            let text = address
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .or(self.config.adapter.as_deref())
                .ok_or("Give the adapter's address, such as relay:host/session or tcp:host:port.")?
                .to_string();
            let address = Address::parse(&text)?;
            if matches!(address, Address::Replay(_)) {
                return Err("A recording is not an adapter; its read is shown when saved.".into());
            }
            if self.config.shared
                && !matches!(address, Address::Tcp(_))
                && self.config.adapter.as_deref() != Some(text.as_str())
            {
                return Err("From another device only the adapter given to vt-dash with --adapter can be used, or a tcp: one.".into());
            }
            let token = self.config.token_file.clone();
            (
                Box::new(move || -> Result<Box<dyn Transport>, String> {
                    vt_link::open(&address, token.as_deref())
                        .map_err(|e| format!("The adapter could not be reached: {e}"))
                }),
                shown.real.clone(),
                None,
                Some(self.config.state.join("reads")),
            )
        };
        let mut session = lock(&self.session);
        match session.as_ref() {
            Some(s) if s.live() => return Err("Disconnect first.".into()),
            Some(s) if !s.ended() => {
                return Err("Still disconnecting. Try again in a moment.".into());
            }
            _ => {}
        }
        lock(&self.plans).clear();
        let bench = Bench {
            profile: shown.vehicle.profile.clone(),
            merged: side.merged,
            store: side.store,
            reads,
            read_list: side.reads,
            revision: side.revision,
            interval: self.config.interval,
            options,
        };
        *session = Some(Session::start(id, sim, open, bench));
        Ok(())
    }

    fn simulate(&self, shown: &Shown) -> (Arc<Mutex<SimVehicle>>, Side) {
        let known = lock(&shown.real.merged).clone();
        let vehicle = SimVehicle::new(&shown.vehicle.profile, &known);
        (
            Arc::new(Mutex::new(vehicle)),
            Side {
                merged: Arc::new(Mutex::new(known)),
                store: Arc::new(Store::in_memory()),
                reads: Arc::new(Mutex::new(lock(&shown.real.reads).clone())),
                revision: Arc::default(),
            },
        )
    }

    /// Ends the connection. A lost or closed one is taken off the page; one still busy with a read
    /// stays, disconnecting, until its thread lets go of the adapter.
    pub fn disconnect(&self) -> Result<(), String> {
        let mut session = lock(&self.session);
        if let Some(s) = session.as_ref() {
            if lock(&s.shared)
                .job
                .as_ref()
                .is_some_and(|j| j.kind == "write")
                && s.live()
            {
                return Err("Wait for the write to finish.".into());
            }
            s.close();
            if s.ended() {
                *session = None;
            }
        }
        lock(&self.plans).clear();
        Ok(())
    }

    /// Whether the last connection has let go of the adapter.
    pub fn disconnected(&self) -> bool {
        let mut session = lock(&self.session);
        if session.as_ref().is_some_and(Session::ended) {
            *session = None;
        }
        session.is_none()
    }

    pub fn read(&self) -> Result<(), String> {
        lock(&self.session)
            .as_ref()
            .ok_or("Connect first.")?
            .send(Command::Read)
    }

    pub fn fault(&self, fault: Fault) -> Result<(), String> {
        let session = lock(&self.session);
        let vehicle = session
            .as_ref()
            .and_then(|s| s.simulated.as_ref())
            .ok_or("Connect to the simulated vehicle first.")?;
        lock(vehicle).fault = fault;
        Ok(())
    }

    fn stamp(&self) -> (String, String) {
        let now = now_unix();
        let n = self.count.fetch_add(1, Ordering::Relaxed);
        (
            format!("{}-{n}", compact_timestamp(now)),
            iso_timestamp(now),
        )
    }

    /// Holds a plan until the page confirms it, with what the guard may let through for it.
    fn keep(
        &self,
        plan: Plan,
        settings: &[Setting],
        vin: Option<&str>,
        simulated: bool,
    ) -> Result<PlanView, String> {
        let only = (!plan.whole).then_some(plan.setting.as_str());
        let block = (plan.request, plan.did);
        let grant = grant(settings, &plan.vehicle, vin, block, only)?;
        if !grant.covers(plan.request, plan.did, &plan.old_data, &plan.new_data) {
            return Err(if plan.whole { NOT_OPEN_WHOLE } else { NOT_OPEN }.into());
        }
        let view = PlanView {
            id: plan.id.clone(),
            title: plan.title.clone(),
            module: plan.module.clone(),
            old: plan.old_label.clone(),
            new: plan.new_label.clone(),
            lines: plan.lines(),
            bytes_changed: plan.bytes_changed(),
            notes: plan.notes.clone(),
            simulated,
            restores: plan.restores.is_some(),
        };
        let mut plans = lock(&self.plans);
        // One question is on the page at a time.
        plans.clear();
        plans.insert(plan.id.clone(), (plan, grant));
        Ok(view)
    }

    pub fn plan(&self, id: &str, setting: &str, choice: &str) -> Result<PlanView, String> {
        let shown = self.shown(id)?;
        let (side, connection) = self.side(shown);
        let merged = lock(&side.merged).clone();
        let all = self.settings(&shown.vehicle, &merged, connection);
        let s = all
            .iter()
            .find(|s| s.id == setting)
            .ok_or_else(|| format!("no setting {setting:?}"))?;
        let (plan_id, at) = self.stamp();
        let plan = Plan::change_to(plan_id, at, id, s, choice, &merged)?;
        self.keep(
            plan,
            &all,
            merged.vin.as_deref(),
            connection == Connection::Simulated,
        )
    }

    pub fn restore(&self, id: &str, change: &str) -> Result<PlanView, String> {
        let shown = self.shown(id)?;
        let (side, connection) = self.side(shown);
        let c = side
            .store
            .change(change)
            .ok_or_else(|| format!("no change {change:?}"))?;
        if connection == Connection::None {
            return Err("Connect first.".into());
        }
        let merged = lock(&side.merged).clone();
        let (plan_id, at) = self.stamp();
        let plan = Plan::restore(plan_id, at, id, &c, &merged)?;
        self.keep(
            plan,
            &self.settings(&shown.vehicle, &merged, connection),
            merged.vin.as_deref(),
            connection == Connection::Simulated,
        )
    }

    /// Sends a plan the page has confirmed. Each is good once.
    pub fn write(&self, plan: &str) -> Result<(), String> {
        let session = lock(&self.session);
        let s = session.as_ref().ok_or("Connect first.")?;
        let (plan, grant) = lock(&self.plans)
            .remove(plan)
            .ok_or("That question has expired. Choose again.")?;
        if s.vehicle != plan.vehicle {
            return Err("That was for the other vehicle. Choose again.".into());
        }
        if let Some(v) = &s.simulated {
            let mut v = lock(v);
            if v.fault == Fault::ChangedElsewhere {
                v.flip(plan.request, plan.did);
            }
        }
        s.send(Command::Write(Box::new(plan), grant))
    }
}

fn row(maker: Maker, m: &ModuleState) -> ModuleRow {
    let request = format!("{:03X}", m.request);
    ModuleRow {
        title: m
            .name
            .as_deref()
            .and_then(|n| module_title(maker, n))
            .map_or_else(|| format!("Unnamed module {request}"), Into::into),
        name: m.name.clone(),
        request,
        bus: m.bus.clone(),
        read_at: m.read_at.clone(),
        ids: ID_NAMES
            .iter()
            .filter_map(|(did, name)| Some((*name, m.ids.get(*did)?.clone())))
            .collect(),
        blocks: m.blocks.len(),
        codes: m.codes.as_ref().map(|c| CodesRow {
            at: c.at.clone(),
            stored: c.stored.clone(),
            supported: c.supported,
        }),
    }
}
