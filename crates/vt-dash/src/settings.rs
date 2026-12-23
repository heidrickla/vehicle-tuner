//! The settings model: what a control shows, the choices it offers and the digits each choice
//! writes. `f150` generates the Ford's from the as-built map, `durango` the Dodge's from its
//! settings list.

use crate::store::{Change, Status};
use crate::vehicle::{Merged, line_place};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use vt_link::WriteGrant;
use vt_link::guard::{WRITABLE_VEHICLES, locked_module};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Two choices, one of them "on".
    Toggle,
    Select,
    /// A whole number the map gives the unit of.
    Number,
    /// A value with no list of choices.
    Info,
}

/// The digits one choice puts at some positions of one as-built line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DigitSet {
    /// The line's label, such as `726-27-01`.
    pub address: String,
    /// Zero-based digit positions in the line's data.
    pub nibbles: Vec<u8>,
    pub digits: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub key: String,
    pub label: String,
    #[serde(skip)]
    pub sets: Vec<DigitSet>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NumberRange {
    pub min: u32,
    pub max: u32,
    pub unit: String,
    #[serde(skip)]
    pub slots: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Setting {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    /// The module that holds it, in plain words, and its request ID.
    pub module: String,
    pub module_id: String,
    /// Where in the vehicle's data it sits, for whoever wants to check it.
    pub place: String,
    pub kind: Kind,
    pub choices: Vec<Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<NumberRange>,
    /// The key of the choice in force.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    pub current_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factory_text: Option<String>,
    /// Whether the vehicle differs from how it left the factory.
    pub changed: bool,
    /// Its place among the settings shown first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured: Option<usize>,
    /// Whether it can be changed on this connection.
    pub writable: bool,
    /// Whether it can be changed at all, once a vehicle is connected.
    pub open: bool,
    /// Whether an open one has never been changed on the real vehicle from here.
    pub untried: bool,
    /// Why it cannot be changed, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Something to know before changing it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
}

/// What a control may do, by what the dashboard is connected to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    None,
    Vehicle,
    Simulated,
}

pub const NOT_CONNECTED: &str = "Connect to the vehicle to change this.";
const NOT_THIS_VEHICLE: &str = "The tool does not change settings on this vehicle.";
const SEVERAL_BLOCKS: &str =
    "This is kept in more than one block, and the tool changes one block at a time.";
/// Why a write may not go: it would touch what is locked.
pub const NOT_OPEN: &str =
    "This would change settings that are locked, so the tool will not write it.";
pub const NOT_OPEN_WHOLE: &str = "The block now differs in settings that are locked as well, so the tool will not put the whole of it back. The original is in the backups folder.";
/// Why nothing is written to a vehicle nobody has told apart from the next.
pub const NO_VIN: &str = "Neither the vehicle's profile nor a saved read names its VIN, so it is not certain that this is the right one.";

/// Decides whether each setting can be changed, and whether on this connection. A reason already
/// set is a fact of the setting itself, so it stands.
pub fn permit(settings: &mut [Setting], vehicle: &str, connection: Connection) {
    for s in settings {
        if s.reason.is_none() && s.kind != Kind::Info {
            s.reason = if !WRITABLE_VEHICLES.contains(&vehicle) {
                Some(NOT_THIS_VEHICLE.into())
            } else {
                match s.block() {
                    None => Some(SEVERAL_BLOCKS.into()),
                    Some((request, _)) => locked_module(request).map(|what| {
                        format!("This module runs the {what}, so the tool does not change it.")
                    }),
                }
            };
            s.open = s.reason.is_none();
        }
        s.writable = s.open && connection != Connection::None;
        if s.open && !s.writable {
            s.reason = Some(NOT_CONNECTED.into());
        }
    }
}

/// Marks the open settings no write to the real vehicle has ever changed, from the changes made to
/// it from here.
pub fn mark_untried(settings: &mut [Setting], changes: &[Change]) {
    let tried: BTreeSet<(&str, u8)> = changes
        .iter()
        .filter(|c| c.status == Status::Verified)
        .flat_map(|c| &c.old_digits)
        .flat_map(|d| d.nibbles.iter().map(|n| (d.address.as_str(), *n)))
        .collect();
    for s in settings {
        s.untried = s.open
            && !s
                .digits()
                .all(|(a, nibbles)| nibbles.iter().all(|n| tried.contains(&(a, *n))));
    }
}

/// What the guard may let through for one write to a block: the bits of the setting named, or
/// of every open setting in the block when it is to be put back whole.
pub fn grant(
    settings: &[Setting],
    vehicle: &str,
    vin: Option<&str>,
    (request, did): (u16, u16),
    only: Option<&str>,
) -> Result<WriteGrant, String> {
    let mut grant = WriteGrant::new(vehicle, vin.ok_or(NO_VIN)?).ok_or(NO_VIN)?;
    for s in settings
        .iter()
        .filter(|s| s.open && only.is_none_or(|id| s.id == id))
    {
        for ((address, n), bits) in s.bits() {
            match line_place(address) {
                Some((r, d, offset)) if (r, d) == (request, did) => {
                    grant.open_digit(request, did, offset * 2 + usize::from(n), bits);
                }
                _ => {}
            }
        }
    }
    Ok(grant)
}

impl Setting {
    /// Every place a choice can change, as a line's label and digits of its data.
    pub fn digits(&self) -> impl Iterator<Item = (&str, &[u8])> {
        let choices = self
            .choices
            .iter()
            .flat_map(|c| c.sets.iter().map(|d| (d.address.as_str(), &d.nibbles[..])));
        let slots = self.number.iter().flat_map(|n| {
            n.slots
                .iter()
                .map(|(a, nibbles)| (a.as_str(), &nibbles[..]))
        });
        choices.chain(slots)
    }

    /// The bits of each digit that differ between the choices, so a setting that shares a digit
    /// opens its own part of it alone. All of a digit's, where the value now is not a choice.
    fn bits(&self) -> BTreeMap<(&str, u8), u8> {
        let mut seen: BTreeMap<(&str, u8), Vec<u8>> = BTreeMap::new();
        for d in self.choices.iter().flat_map(|c| &c.sets) {
            for (n, digit) in d.nibbles.iter().zip(d.digits.chars()) {
                let digit = digit.to_digit(16).unwrap_or_default() as u8;
                seen.entry((&d.address, *n)).or_default().push(digit);
            }
        }
        let known = self.number.is_none() && self.current.is_some();
        self.digits()
            .flat_map(|(a, nibbles)| nibbles.iter().map(move |n| (a, *n)))
            .map(|at| {
                let bits = match seen.get(&at) {
                    Some(v) if known => v.iter().fold(0, |b, d| b | (d ^ v[0])),
                    _ => 0xF,
                };
                (at, bits)
            })
            .collect()
    }

    /// The one block every choice writes to, as its module's request ID and its DID.
    pub fn block(&self) -> Option<(u16, u16)> {
        let mut found = None;
        for (address, _) in self.digits() {
            let (request, did, _) = line_place(address)?;
            if *found.get_or_insert((request, did)) != (request, did) {
                return None;
            }
        }
        found
    }

    /// The label and digits a control's value stands for.
    pub fn resolve(&self, key: &str) -> Result<(String, Vec<DigitSet>), String> {
        if let Some(c) = self.choices.iter().find(|c| c.key == key) {
            return Ok((c.label.clone(), c.sets.clone()));
        }
        let n = self
            .number
            .as_ref()
            .ok_or_else(|| format!("{} has no choice {key:?}", self.title))?;
        let value: u32 = key
            .parse()
            .ok()
            .filter(|v| (n.min..=n.max).contains(v))
            .ok_or_else(|| {
                format!(
                    "{} takes a whole number from {} to {}",
                    self.title, n.min, n.max
                )
            })?;
        let sets = n
            .slots
            .iter()
            .map(|(address, nibbles)| DigitSet {
                address: address.clone(),
                nibbles: nibbles.clone(),
                digits: format!("{value:0width$X}", width = nibbles.len()),
            })
            .collect();
        Ok((with_unit(value, &n.unit), sets))
    }
}

pub fn with_unit(value: u32, unit: &str) -> String {
    if unit == "%" {
        format!("{value}%")
    } else {
        format!("{value} {unit}")
    }
}

/// The digits now at some positions of a line; None when the line or position was not read.
pub fn digits_at(m: &Merged, address: &str, nibbles: &[u8]) -> Option<String> {
    let (request, did, offset) = line_place(address)?;
    let data = m.block(request, did)?;
    // A line holds five data bytes, ten digits.
    nibbles
        .iter()
        .map(|&n| {
            let byte = data.get(offset + usize::from(n / 2)).filter(|_| n < 10)?;
            let digit = if n % 2 == 0 { byte >> 4 } else { byte & 0x0F };
            char::from_digit(u32::from(digit), 16).map(|c| c.to_ascii_uppercase())
        })
        .collect()
}

/// The block data with the digits put in; everything else stays as it was.
pub fn put_digits(data: &[u8], sets: &[DigitSet]) -> Result<Vec<u8>, String> {
    let mut out = data.to_vec();
    for s in sets {
        let (_, _, offset) =
            line_place(&s.address).ok_or_else(|| format!("{} is not a line", s.address))?;
        if s.digits.len() != s.nibbles.len() {
            return Err(format!("{}: digits and positions differ", s.address));
        }
        for (&n, d) in s.nibbles.iter().zip(s.digits.chars()) {
            let d = d
                .to_digit(16)
                .and_then(|d| u8::try_from(d).ok())
                .ok_or_else(|| format!("{}: {:?} is not hex", s.address, s.digits))?;
            let byte = out
                .get_mut(offset + usize::from(n / 2))
                .filter(|_| n < 10)
                .ok_or_else(|| format!("{} position {n} was not read", s.address))?;
            *byte = if n % 2 == 0 {
                (*byte & 0x0F) | (d << 4)
            } else {
                (*byte & 0xF0) | d
            };
        }
    }
    Ok(out)
}

/// Whether a word in a list of choices means on or off.
pub fn on_off(word: &str) -> Option<bool> {
    let w = word.trim().to_ascii_lowercase();
    let w = w.split(" (").next().unwrap_or(&w).trim();
    Some(match w {
        "on" | "yes" | "enable" | "enabled" | "present" | "used" | "active" | "configured"
        | "true" | "connected" | "activated" | "available" => true,
        "off" | "no" | "disable" | "disabled" | "disabed" | "absent" | "not present"
        | "not used" | "unused" | "inactive" | "not active" | "not configured" | "not config"
        | "false" | "not connected" | "deactivated" | "not available" | "not supported" => false,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merged(data: &[u8]) -> Merged {
        let profile = vt_diag::profile::Profile::load("ford-f150-2016").unwrap();
        let mut m = Merged::new(&profile);
        m.module_mut(0x726)
            .unwrap()
            .blocks
            .insert(0xDE0B, data.to_vec());
        m
    }

    #[test]
    fn digits_are_read_and_put_back_where_the_line_label_says() {
        let data = [0x01, 0x4B, 0x0A, 0x8F, 0x56, 0x82];
        let m = merged(&data);
        assert_eq!(
            digits_at(&m, "726-12-01", &[4, 5, 6, 7]).as_deref(),
            Some("0A8F")
        );
        assert_eq!(digits_at(&m, "726-12-02", &[1]).as_deref(), Some("2"));
        assert_eq!(digits_at(&m, "726-12-02", &[2]), None, "past the data");
        assert_eq!(digits_at(&m, "726-12-01", &[10]), None, "past the line");
        assert_eq!(digits_at(&m, "726-13-01", &[0]), None, "not read");
        let set = |address: &str, nibbles: &[u8], digits: &str| DigitSet {
            address: address.into(),
            nibbles: nibbles.to_vec(),
            digits: digits.into(),
        };
        assert_eq!(
            put_digits(
                &data,
                &[
                    set("726-12-01", &[4, 5, 6, 7], "0933"),
                    set("726-12-02", &[1], "4")
                ]
            )
            .unwrap(),
            [0x01, 0x4B, 0x09, 0x33, 0x56, 0x84]
        );
        assert!(put_digits(&data, &[set("726-12-02", &[2], "1")]).is_err());
        assert!(put_digits(&data, &[set("726-12-01", &[1, 2], "1")]).is_err());
        assert!(put_digits(&data, &[set("726-12-01", &[1], "G")]).is_err());
    }

    #[test]
    fn a_setting_opens_unless_its_module_or_the_map_locks_it() {
        const FORD: &str = "ford-f150-2016";
        let at = |slots: &[(&str, &[u8])], reason: Option<&str>| Setting {
            id: "x".into(),
            title: "X".into(),
            description: String::new(),
            category: String::new(),
            module: String::new(),
            module_id: "726".into(),
            place: String::new(),
            kind: Kind::Number,
            choices: Vec::new(),
            number: Some(NumberRange {
                min: 0,
                max: 255,
                unit: "seconds".into(),
                slots: slots
                    .iter()
                    .map(|(a, n)| ((*a).into(), n.to_vec()))
                    .collect(),
            }),
            current: None,
            current_text: String::new(),
            factory_text: None,
            changed: false,
            featured: None,
            writable: false,
            open: false,
            untried: false,
            reason: reason.map(Into::into),
            note: None,
            read_at: None,
        };
        let delay: (&str, &[u8]) = ("726-14-02", &[0, 1]);
        let mut s = vec![
            at(&[delay], None),
            at(&[delay], Some("the map marks it")),
            at(&[("737-02-01", &[0, 1])], None),
            at(&[delay, ("726-15-02", &[0, 1])], None),
        ];
        let shut = |s: &[Setting]| -> Vec<String> {
            assert!(s[1..].iter().all(|s| !s.writable && !s.open));
            s[1..].iter().filter_map(|s| s.reason.clone()).collect()
        };
        permit(&mut s, FORD, Connection::Vehicle);
        assert!(s[0].writable && s[0].open && s[0].reason.is_none());
        let why = shut(&s);
        assert_eq!(why[0], "the map marks it");
        assert!(why[1].contains("airbags") && why[2] == SEVERAL_BLOCKS);
        permit(&mut s, FORD, Connection::None);
        assert!(s[0].open && !s[0].writable);
        assert_eq!(s[0].reason.as_deref(), Some(NOT_CONNECTED));
        assert_eq!(shut(&s), why);
        let mut other = [at(&[delay], None)];
        permit(&mut other, "dodge-durango-2016", Connection::Vehicle);
        assert_eq!(other[0].reason.as_deref(), Some(NOT_THIS_VEHICLE));

        // Byte 5 of the block and nothing beside it; every open setting's digits when put back.
        let vin = Some("1FTEW1CP4GKF12345");
        let block = (0x726, 0xDE0D);
        s[0].id = "delay".into();
        let old = [0u8; 10];
        let with = |byte: usize| {
            let mut new = old;
            new[byte] = 0x1E;
            new
        };
        for only in [Some("delay"), None] {
            let g = grant(&s, FORD, vin, block, only).unwrap();
            let open = |byte| g.covers(block.0, block.1, &old, &with(byte));
            assert_eq!((0..10).filter(|b| open(*b)).collect::<Vec<_>>(), [5]);
        }
        let g = grant(&s, FORD, vin, block, Some("x")).unwrap();
        assert!(!g.covers(block.0, block.1, &old, &with(5)));
        assert_eq!(grant(&s, FORD, None, block, None).unwrap_err(), NO_VIN);
        let (label, sets) = s[0].resolve("20").unwrap();
        assert_eq!(
            (label.as_str(), sets[0].digits.as_str()),
            ("20 seconds", "14")
        );
        assert!(s[0].resolve("256").is_err() && s[0].resolve("-1").is_err());
        assert_eq!(s[0].block(), Some((0x726, 0xDE0D)));
    }
}
