//! Vehicle profiles: the buses a vehicle's connector exposes, its modules with their request
//! and response IDs, and the DIDs a first read asks each module for. Profiles are JSON data;
//! the built-in ones live in `profiles/`.

use crate::identity::{self, Mismatch};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;

pub const BUILTIN: &[(&str, &str)] = &[
    (
        "ford-f150-2016",
        include_str!("../profiles/ford-f150-2016.json"),
    ),
    (
        "dodge-durango-2016",
        include_str!("../profiles/dodge-durango-2016.json"),
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Where the profile's facts come from.
    pub sources: Vec<String>,
    /// The one vehicle the profile describes, where it describes one. A profile that holds a
    /// vehicle's own facts, such as its tire value, names it.
    pub vin: Option<String>,
    pub buses: Vec<Bus>,
    pub obd: ObdEcu,
    pub identification_dids: Vec<u16>,
    pub as_built_first_did: u16,
    pub as_built_max_blocks: u16,
    pub modules: Vec<Module>,
    /// The rolling circumference the vehicle is set to, in mm, where known; speedometer checks
    /// compare against it.
    pub tire_circumference_mm: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bus {
    pub id: String,
    pub name: String,
    pub pins: String,
    /// STN protocol preset (STP).
    pub preset: u8,
    /// Bit rates to use, in order; more than one means the probe listens first to choose.
    pub bauds: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObdEcu {
    pub request: u16,
    pub response: u16,
    pub bus: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    /// The map's abbreviation, or None where the map names no module at this address.
    pub name: Option<String>,
    pub request: u16,
    pub response: u16,
    /// The bus the map places it on; None means unknown, and the probe tries each bus in turn.
    pub bus: Option<String>,
    /// Identification DIDs beyond the profile's common list.
    pub extra_identification_dids: Vec<u16>,
    pub source: String,
}

impl Module {
    /// The identification DIDs to read, the common list first, without repeats.
    pub fn identification_dids(&self, common: &[u16]) -> Vec<u16> {
        let mut out: Vec<u16> = Vec::new();
        for d in common.iter().chain(&self.extra_identification_dids) {
            if !out.contains(d) {
                out.push(*d);
            }
        }
        out
    }

    pub fn label(&self) -> String {
        match &self.name {
            Some(n) => format!("{n} {:03X}", self.request),
            None => format!("{:03X}", self.request),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileError(pub String);

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "profile: {}", self.0)
    }
}

impl std::error::Error for ProfileError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfile {
    id: String,
    name: String,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    vin: Option<String>,
    buses: Vec<RawBus>,
    obd: RawObd,
    identification_dids: Vec<String>,
    as_built: RawAsBuilt,
    modules: Vec<RawModule>,
    #[serde(default)]
    tire_circumference_mm: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBus {
    id: String,
    name: String,
    pins: String,
    preset: u8,
    bauds: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawObd {
    request: String,
    response: String,
    bus: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAsBuilt {
    first_did: String,
    max_blocks: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModule {
    name: Option<String>,
    request: String,
    response: String,
    bus: Option<String>,
    #[serde(default)]
    extra_identification_dids: Vec<String>,
    source: String,
}

impl Profile {
    /// A built-in profile by id, or a JSON file by path.
    pub fn load(name_or_path: &str) -> Result<Profile, ProfileError> {
        if let Some((_, text)) = BUILTIN.iter().find(|(id, _)| *id == name_or_path) {
            return Profile::from_json(text);
        }
        let text = std::fs::read_to_string(name_or_path).map_err(|e| {
            ProfileError(format!(
                "{name_or_path:?} is neither a built-in profile ({}) nor a readable file: {e}",
                BUILTIN
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        Profile::from_json(&text)
    }

    pub fn from_json(text: &str) -> Result<Profile, ProfileError> {
        let raw: RawProfile =
            serde_json::from_str(text).map_err(|e| ProfileError(e.to_string()))?;
        let bus_ids: BTreeSet<&str> = raw.buses.iter().map(|b| b.id.as_str()).collect();
        if bus_ids.len() != raw.buses.len() || raw.buses.is_empty() {
            return Err(ProfileError("bus ids must be present and unique".into()));
        }
        for b in &raw.buses {
            if b.bauds.is_empty() {
                return Err(ProfileError(format!("bus {} has no bit rate", b.id)));
            }
        }
        let known_bus = |b: &str| {
            bus_ids
                .contains(b)
                .then_some(())
                .ok_or_else(|| ProfileError(format!("unknown bus {b:?}")))
        };
        known_bus(&raw.obd.bus)?;
        let mut modules = Vec::new();
        let mut seen = BTreeSet::new();
        for m in raw.modules {
            if let Some(b) = &m.bus {
                known_bus(b)?;
            }
            let request = can_id(&m.request)?;
            if !seen.insert(request) {
                return Err(ProfileError(format!(
                    "module {request:03X} is listed twice"
                )));
            }
            modules.push(Module {
                name: m.name,
                request,
                response: can_id(&m.response)?,
                bus: m.bus,
                extra_identification_dids: dids(&m.extra_identification_dids)?,
                source: m.source,
            });
        }
        if let Some(v) = &raw.vin
            && !identity::is_vin(v)
        {
            return Err(ProfileError(format!("{v:?} is not a well-formed VIN")));
        }
        if raw.tire_circumference_mm.is_some() && raw.vin.is_none() {
            return Err(ProfileError(
                "a tire value belongs to one vehicle, so the profile names its vin".into(),
            ));
        }
        let identification_dids = dids(&raw.identification_dids)?;
        if identification_dids.is_empty() {
            return Err(ProfileError("no identification DIDs".into()));
        }
        Ok(Profile {
            id: raw.id,
            name: raw.name,
            sources: raw.sources,
            // Kept in capitals, the form `identity::vin_of` names a vehicle in.
            vin: raw.vin.map(|v| v.to_ascii_uppercase()),
            buses: raw
                .buses
                .into_iter()
                .map(|b| Bus {
                    id: b.id,
                    name: b.name,
                    pins: b.pins,
                    preset: b.preset,
                    bauds: b.bauds,
                })
                .collect(),
            obd: ObdEcu {
                request: can_id(&raw.obd.request)?,
                response: can_id(&raw.obd.response)?,
                bus: raw.obd.bus,
            },
            identification_dids,
            as_built_first_did: did(&raw.as_built.first_did)?,
            as_built_max_blocks: raw.as_built.max_blocks,
            modules,
            tire_circumference_mm: raw.tire_circumference_mm,
        })
    }
}

impl Profile {
    /// Whether a vehicle whose VIN read is `read` is the one this profile describes. A profile
    /// that names no vehicle holds none of a vehicle's own facts, so any vehicle may use it.
    pub fn check_vehicle(&self, read: Option<&str>) -> Result<(), Mismatch> {
        match &self.vin {
            Some(v) => identity::check(v, read),
            None => Ok(()),
        }
    }
}

fn can_id(s: &str) -> Result<u16, ProfileError> {
    u16::from_str_radix(s, 16)
        .ok()
        .filter(|v| s.len() == 3 && *v <= 0x7FF)
        .ok_or_else(|| ProfileError(format!("{s:?} is not an 11-bit CAN ID")))
}

fn did(s: &str) -> Result<u16, ProfileError> {
    u16::from_str_radix(s, 16)
        .ok()
        .filter(|_| s.len() == 4)
        .ok_or_else(|| ProfileError(format!("{s:?} is not a 2-byte DID")))
}

fn dids(v: &[String]) -> Result<Vec<u16>, ProfileError> {
    v.iter().map(|s| did(s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_f150_profile_holds_the_factory_module_list() {
        let p = Profile::load("ford-f150-2016").unwrap();
        let ids: Vec<String> = p
            .modules
            .iter()
            .map(|m| format!("{:03X}", m.request))
            .collect();
        assert_eq!(
            ids,
            [
                "7A7", "7D0", "716", "720", "724", "726", "727", "730", "736", "737", "740", "741",
                "746", "751", "756", "760", "765", "791", "7E0"
            ]
        );
        assert!(p.modules.iter().all(|m| m.response == m.request + 8));
        assert!(!p.modules.iter().any(|m| m.request == 0x7E1), "no TCM");
        assert_eq!(
            p.buses.iter().map(|b| b.preset).collect::<Vec<_>>(),
            [33, 53]
        );
        assert_eq!(p.buses[1].bauds, [125_000, 500_000]);
        assert_eq!(p.as_built_first_did, 0xDE00);
        assert_eq!(p.tire_circumference_mm, Some(2703));
        assert_eq!(p.vin.as_deref(), Some("1FTEW1CP4GKF12345"));
        assert!(p.check_vehicle(Some("1FTEW1CP4GKF12345")).is_ok());
        assert!(p.check_vehicle(Some("2C4RDJAG2GR000000")).is_err());
        assert!(p.check_vehicle(None).is_err());
        let bcm = p.modules.iter().find(|m| m.request == 0x726).unwrap();
        let ids = bcm.identification_dids(&p.identification_dids);
        for d in [0xF110, 0xF111, 0xF113, 0xF124, 0xF188, 0xF18C] {
            assert!(ids.contains(&d), "{d:04X}");
        }
        assert_eq!(ids.len(), ids.iter().collect::<BTreeSet<_>>().len());
    }

    #[test]
    fn the_durango_profile_names_no_vehicle_and_asks_for_no_as_built_blocks() {
        let p = Profile::load("dodge-durango-2016").unwrap();
        assert_eq!(p.vin, None);
        assert_eq!(p.as_built_max_blocks, 0, "as-built blocks are Ford's");
        assert_eq!(p.modules.len(), 36);
        assert_eq!(
            p.buses
                .iter()
                .map(|b| b.bauds.as_slice())
                .collect::<Vec<_>>(),
            [&[500_000][..], &[125_000]]
        );
    }

    #[test]
    fn bad_profiles_are_refused() {
        let good = BUILTIN[0].1;
        assert!(Profile::from_json(&good.replace("\"bus\": \"hs\"", "\"bus\": \"xx\"")).is_err());
        assert!(Profile::from_json(&good.replace("\"7E8\"", "\"7E8F\"")).is_err());
        assert!(Profile::from_json("{}").is_err());
        assert!(
            Profile::from_json(&good.replace("1FTEW1CP4GKF12345\"", "1FTEW1CP4GKF1234\"")).is_err()
        );
        assert!(
            Profile::from_json(&good.replace("1FTEW1CP4GKF12345\"", "00000000000000000\""))
                .is_err(),
            "a placeholder"
        );
        // A European VIN, and one in small letters, name a vehicle as well as any.
        let european = Profile::from_json(&good.replace("1FTEW1CP4GKF12345", "WVWZZZ1JZXW000001"));
        assert!(
            european
                .unwrap()
                .check_vehicle(Some("WVWZZZ1JZXW000001"))
                .is_ok()
        );
        let small =
            Profile::from_json(&good.replace("1FTEW1CP4GKF12345", "1ftew1cp4gkf12345")).unwrap();
        assert_eq!(small.vin.as_deref(), Some("1FTEW1CP4GKF12345"));
        let unnamed = good.replace("\"vin\": \"1FTEW1CP4GKF12345\",", "");
        assert!(
            Profile::from_json(&unnamed).is_err(),
            "a tire value with no vin"
        );
        assert!(Profile::load("no-such-profile").is_err());
    }
}
