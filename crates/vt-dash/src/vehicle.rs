//! The vehicles the dashboard shows: each one's profile, its saved reads, and the newest thing
//! known about every module across those reads.

use asbuilt::factory::{FactoryFile, Line, LineId, Node};
use asbuilt::model::AsBuiltMap;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vt_diag::dtc;
use vt_diag::profile::{BUILTIN, Profile};
use vt_link::replay::from_hex;
use vt_probe::Snapshot;
use vt_probe::probe::as_built_lines;

/// Where a vehicle's settings come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maker {
    /// As-built blocks, decoded by the imported map.
    Ford,
    /// No public byte map: the settings list in `docs/map/durango/settings.md`.
    Dodge,
}

pub struct Vehicle {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub maker: Maker,
    pub profile: Profile,
    pub reads: Vec<SavedRead>,
    /// None when no map has been imported; the settings are then not decoded.
    pub map: Option<AsBuiltMap>,
    pub factory: Option<FactoryFile>,
}

pub struct SavedRead {
    pub file: String,
    pub snapshot: Snapshot,
    /// Whether the read itself names this vehicle's VIN; otherwise only its profile does.
    pub confirmed: bool,
}

/// Loads every vehicle: the built-in profiles, each replaced by `<id>.json` in the data folder
/// when it is there, with the saved reads of both folders. The strings are what was left out.
pub fn load(data: &Path, state: &Path) -> Result<(Vec<Vehicle>, Vec<String>), String> {
    let mut notes = Vec::new();
    let mut vehicles = Vec::new();
    for (id, text) in BUILTIN {
        let own = data.join(format!("{id}.json"));
        let profile = if own.exists() {
            Profile::load(&own.display().to_string())
        } else {
            Profile::from_json(text)
        }
        .map_err(|e| e.to_string())?;
        let maker = if id.starts_with("ford") {
            Maker::Ford
        } else {
            Maker::Dodge
        };
        let (title, subtitle) = titles(&profile.name);
        let (map, factory) = match maker {
            Maker::Ford => {
                let map = asbuilt::model::load(&data.join("f150-2015-2020.json"))?;
                if map.is_none() {
                    notes.push(format!(
                        "no as-built map in {}: {title} settings are not decoded (README, As-built data)",
                        data.display()
                    ));
                }
                let factory = match std::fs::read_to_string(data.join("factory.ab")) {
                    Ok(t) => Some(asbuilt::factory::parse(&t)?),
                    Err(_) => None,
                };
                (map, factory)
            }
            Maker::Dodge => (None, None),
        };
        vehicles.push(Vehicle {
            id: (*id).to_string(),
            title,
            subtitle,
            maker,
            profile,
            reads: Vec::new(),
            map,
            factory,
        });
    }
    for path in read_files(&[data.join("reads"), state.join("reads")]) {
        let file = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let snapshot: Snapshot = match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        {
            Ok(s) => s,
            Err(e) => {
                notes.push(format!("{file}: not a saved read ({e})"));
                continue;
            }
        };
        if snapshot.modules.iter().all(|m| m.found_on.is_none()) {
            notes.push(format!("{file}: no module answered, so it is not used"));
            continue;
        }
        match owner(&vehicles, &snapshot) {
            Some((i, confirmed)) => vehicles[i].reads.push(SavedRead {
                file,
                snapshot,
                confirmed,
            }),
            None => notes.push(format!("{file}: not a read of a vehicle shown here")),
        }
    }
    for v in &mut vehicles {
        v.reads
            .sort_by(|a, b| a.snapshot.taken_at.cmp(&b.snapshot.taken_at));
        // The same read saved under two names counts once.
        v.reads
            .dedup_by(|a, b| a.snapshot.taken_at == b.snapshot.taken_at);
    }
    Ok((vehicles, notes))
}

fn read_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    out.sort();
    out
}

/// The vehicle a read belongs to: the one whose VIN it names, or, where one of the two names no
/// VIN, the one whose profile it was taken with.
fn owner(vehicles: &[Vehicle], s: &Snapshot) -> Option<(usize, bool)> {
    let vin = s.vehicle_vin();
    if let Some(vin) = &vin
        && let Some(i) = vehicles
            .iter()
            .position(|v| v.profile.vin.as_ref() == Some(vin))
    {
        return Some((i, true));
    }
    let i = vehicles.iter().position(|v| v.id == s.profile_id)?;
    (vin.is_none() || vehicles[i].profile.vin.is_none()).then_some((i, false))
}

/// "2016 Ford F-150 XLT Sport 2.7L EcoBoost (…)" as a title and the rest. What stands in
/// parentheses is the owner's own note (a VIN, a name) and is not shown.
fn titles(name: &str) -> (String, String) {
    let plain = name.split('(').next().unwrap_or(name).trim();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let at = words.len().min(3);
    (words[..at].join(" "), words[at..].join(" "))
}

/// The last characters of a VIN, enough to tell two vehicles apart on the page.
pub fn vin_tail(vin: &str) -> String {
    let skip = vin.chars().count().saturating_sub(4);
    format!("…{}", vin.chars().skip(skip).collect::<String>())
}

/// What a module does, in plain words.
pub fn module_title(maker: Maker, name: &str) -> Option<&'static str> {
    Some(match (maker, name) {
        (_, "PCM") => "Engine computer",
        (_, "TCM") => "Transmission",
        (_, "ABS") => "Brakes and stability",
        (_, "IPC") => "Instrument cluster",
        (_, "BCM") => "Body computer",
        (_, "SCCM") => "Steering column",
        (_, "DDM") => "Driver door",
        (_, "PDM") => "Passenger door",
        (Maker::Ford, "APIM") => "SYNC screen",
        (Maker::Ford, "ACM") => "Radio",
        (Maker::Ford, "FCIM") => "Climate and radio buttons",
        (Maker::Ford, "GWM") => "Gateway",
        (Maker::Ford, "PSCM") => "Power steering",
        (Maker::Ford, "PAM") => "Parking aid",
        (Maker::Ford, "RCM") => "Airbags",
        (Maker::Ford, "OCS") => "Passenger seat sensor",
        (Maker::Ford, "TRM") => "Trailer lights",
        (Maker::Dodge, "ORC") => "Airbags",
        (Maker::Dodge, "EPS") => "Power steering",
        (Maker::Dodge, "ACC") => "Adaptive cruise radar",
        (Maker::Dodge, "FFCM") => "Forward camera",
        (Maker::Dodge, "RFH") => "Keys and tire pressure receiver",
        (Maker::Dodge, "TPM") => "Tire pressure (separate module)",
        (Maker::Dodge, "ESM") => "Rotary shifter",
        (Maker::Dodge, "DTCM") => "AWD transfer case",
        (Maker::Dodge, "ITBM") => "Trailer brake",
        (Maker::Dodge, "ADCM") => "Active damping",
        (Maker::Dodge, "PTS") => "Park assist",
        (Maker::Dodge, "OCM") => "Passenger seat sensor",
        (Maker::Dodge, "AHLM") => "Headlamp leveling",
        (Maker::Dodge, "VSIM") => "Vehicle system interface",
        (Maker::Dodge, "HVAC") => "Front climate",
        (Maker::Dodge, "HVACR") => "Rear climate",
        (Maker::Dodge, "MSM") => "Memory seat",
        (Maker::Dodge, "HSM") => "Heated seats",
        (Maker::Dodge, "PLGM") => "Power liftgate",
        (Maker::Dodge, "LBSS") => "Left blind spot",
        (Maker::Dodge, "RBSS") => "Right blind spot",
        (Maker::Dodge, "ITM") => "Intrusion alarm",
        (Maker::Dodge, "RADIO") => "Radio",
        (Maker::Dodge, "ICS") => "Center stack switches",
        (Maker::Dodge, "AMP") => "Amplifier",
        (Maker::Dodge, "EDM") => "Rear entertainment",
        (Maker::Dodge, "VES2" | "VES3") => "Rear screen",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Code {
    pub code: String,
    pub status: String,
    pub failing_now: bool,
    pub confirmed: bool,
    pub meaning: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModuleState {
    pub name: Option<String>,
    pub request: u16,
    pub response: u16,
    pub bus: Option<String>,
    /// When the module last answered.
    pub read_at: Option<String>,
    /// Identification DIDs with a text value.
    pub ids: BTreeMap<String, String>,
    pub blocks: BTreeMap<u16, Vec<u8>>,
    pub codes: Option<Codes>,
}

/// A module's stored codes, and how many more it can report.
#[derive(Debug, Clone, Default)]
pub struct Codes {
    pub at: String,
    pub stored: Vec<Code>,
    pub supported: usize,
    /// Every record as it came, for the simulator to give back.
    pub raw: Vec<(String, String)>,
}

/// The newest thing known about every module, whichever read it came from.
#[derive(Debug, Clone, Default)]
pub struct Merged {
    pub modules: Vec<ModuleState>,
    /// The PCM's supported PIDs and the read they came from.
    pub pids: Vec<u8>,
    pub vin: Option<String>,
}

impl Merged {
    pub fn new(profile: &Profile) -> Merged {
        Merged {
            modules: profile
                .modules
                .iter()
                .map(|m| ModuleState {
                    name: m.name.clone(),
                    request: m.request,
                    response: m.response,
                    ..ModuleState::default()
                })
                .collect(),
            pids: Vec::new(),
            vin: profile.vin.clone(),
        }
    }

    pub fn module(&self, request: u16) -> Option<&ModuleState> {
        self.modules.iter().find(|m| m.request == request)
    }

    pub fn module_mut(&mut self, request: u16) -> Option<&mut ModuleState> {
        self.modules.iter_mut().find(|m| m.request == request)
    }

    pub fn block(&self, request: u16, did: u16) -> Option<&Vec<u8>> {
        self.module(request)?.blocks.get(&did)
    }

    /// Lays a later read over what is known. A module that did not answer keeps its older data.
    pub fn absorb(&mut self, s: &Snapshot) {
        if let Some(vin) = s.vehicle_vin() {
            self.vin = Some(vin);
        }
        if let Some(p) = &s.pcm_supported_pids
            && !p.pids.is_empty()
        {
            self.pids = p.pids.iter().filter_map(|p| hex_u8(p)).collect();
        }
        for r in s.modules.iter().filter(|m| m.found_on.is_some()) {
            let (Some(request), Some(response)) = (hex_u16(&r.request_id), hex_u16(&r.response_id))
            else {
                continue;
            };
            if self.module(request).is_none() {
                self.modules.push(ModuleState {
                    name: r.name.clone(),
                    request,
                    response,
                    ..ModuleState::default()
                });
            }
            let Some(m) = self.module_mut(request) else {
                continue;
            };
            m.bus = r
                .found_on
                .as_ref()
                .and_then(|id| s.buses.iter().find(|b| b.id == *id))
                .map(|b| b.name.clone())
                .or_else(|| r.found_on.clone());
            m.read_at = Some(s.taken_at.clone());
            for id in &r.identification {
                if let (Some(did), Some(text)) = (&id.did, &id.value_text) {
                    m.ids.insert(did.clone(), text.clone());
                }
            }
            for b in &r.as_built {
                if let (Some(did), Some(data)) = (hex_u16(&b.did), from_hex(&b.data_hex)) {
                    m.blocks.insert(did, data);
                }
            }
            if let Some(d) = r.dtcs.as_ref().filter(|d| d.answer.outcome == "positive") {
                m.codes = Some(Codes {
                    at: s.taken_at.clone(),
                    supported: d.records.len(),
                    stored: d
                        .records
                        .iter()
                        .filter_map(|e| code(&e.code, &e.status))
                        .collect(),
                    raw: d
                        .records
                        .iter()
                        .map(|e| (e.code.clone(), e.status.clone()))
                        .collect(),
                });
            }
        }
    }

    /// What is known in the form of a factory file, which the as-built decoder reads.
    pub fn as_factory(&self) -> FactoryFile {
        let mut lines = Vec::new();
        let mut nodes = Vec::new();
        for m in &self.modules {
            for (did, data) in &m.blocks {
                let block = did.wrapping_sub(0xDE00) + 1;
                for text in as_built_lines(m.request, block, data) {
                    if let Ok(l) = asbuilt::diff::parse_read_line(&text) {
                        lines.push(l);
                    }
                }
            }
            nodes.push(Node {
                module: format!("{:03X}", m.request),
                dids: m.ids.iter().map(|(d, v)| (d.clone(), v.clone())).collect(),
            });
        }
        FactoryFile {
            vin: self.vin.clone().unwrap_or_default(),
            lines,
            nodes,
            errors: Vec::new(),
        }
    }
}

/// A stored code with what is known about it; None for one the module only supports.
fn code(code: &str, status: &str) -> Option<Code> {
    let bits = hex_u8(status).filter(|s| dtc::stored(*s))?;
    let (base, ftb) = code.split_once('-').unwrap_or((code, "00"));
    let failure = hex_u8(ftb).and_then(dtc::failure_type);
    let meaning = match (dtc::describe(base), failure) {
        (Some(d), Some(f)) => Some(format!("{d}: {f}")),
        (Some(d), None) => Some(d.to_string()),
        (None, Some(f)) => Some(format!("Maker's own code: {f}")),
        (None, None) => None,
    };
    Some(Code {
        code: code.to_string(),
        status: status.to_string(),
        failing_now: bits & dtc::FAILING_NOW != 0,
        confirmed: bits & dtc::CONFIRMED != 0,
        meaning,
    })
}

/// The module, DID and byte offset an as-built line label such as `726-12-01` names.
pub fn line_place(label: &str) -> Option<(u16, u16, usize)> {
    let line: Line = asbuilt::factory::line(label.to_string(), vec!["0000".into()]).ok()?;
    let LineId::Module {
        module,
        block,
        line,
    } = line.id
    else {
        return None;
    };
    // The label's digits are decimal; the parsed id holds them read as hex.
    let dec = |b: u8| u16::from(b >> 4) * 10 + u16::from(b & 0x0F);
    let did = 0xDE00u16.checked_add(dec(block).checked_sub(1)?)?;
    Some((module, did, usize::from(dec(line).checked_sub(1)?) * 5))
}

pub fn hex_u16(s: &str) -> Option<u16> {
    u16::from_str_radix(s, 16).ok()
}

pub fn hex_u8(s: &str) -> Option<u8> {
    u8::from_str_radix(s, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_label_names_its_block_and_offset() {
        assert_eq!(line_place("726-12-01"), Some((0x726, 0xDE0B, 0)));
        assert_eq!(line_place("726-01-02"), Some((0x726, 0xDE00, 5)));
        assert_eq!(line_place("7D0-10-04"), Some((0x7D0, 0xDE09, 15)));
        assert_eq!(line_place("PCM 1"), None);
        assert_eq!(line_place("726-00-01"), None);
    }

    #[test]
    fn an_owners_note_is_not_shown() {
        assert_eq!(
            titles("2016 Dodge Durango 3.6L Pentastar (somebody's)"),
            (
                "2016 Dodge Durango".to_string(),
                "3.6L Pentastar".to_string()
            )
        );
        assert_eq!(vin_tail("1FTEW1CP4GKF12345"), "…2345");
    }

    #[test]
    fn codes_say_what_is_known_about_them() {
        assert_eq!(code("U0140-00", "50"), None, "supported, not stored");
        let c = code("U0140-00", "2F").unwrap();
        assert!(c.failing_now && c.confirmed);
        assert_eq!(
            c.meaning.as_deref(),
            Some("Lost communication with the body computer")
        );
        assert_eq!(
            code("B1D4A-2A", "28").unwrap().meaning.as_deref(),
            Some("Maker's own code: signal stuck in range")
        );
    }
}
