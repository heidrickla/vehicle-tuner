//! The settings model: what a control shows, the choices it offers and the digits each choice
//! writes. `f150` generates the Ford's from the as-built map, `durango` the Dodge's from its
//! settings list.

use crate::vehicle::{Merged, line_place};
use serde::{Deserialize, Serialize};
use vt_link::guard::proven_write;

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
    pub writable: bool,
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

pub const NOT_PROVEN: &str = "This has not been changed from here on the real vehicle yet, so it is locked until a write of it has been tried and read back. You can try it on the simulated vehicle.";
pub const NOT_CONNECTED: &str = "Connect to the vehicle to change this.";

/// Decides whether each setting can be changed on this connection. A reason already set is a fact
/// of the setting itself, so it stands on any connection.
pub fn permit(settings: &mut [Setting], vehicle: &str, connection: Connection) {
    for s in settings {
        if s.reason.is_some() || s.kind == Kind::Info {
            s.writable = false;
            continue;
        }
        let proven = s.block().is_some_and(|(request, did)| {
            proven_write(vehicle, request, did).is_some_and(|w| s.within(w.bytes))
        });
        (s.writable, s.reason) = match connection {
            Connection::Simulated => (true, None),
            _ if !proven => (false, Some(NOT_PROVEN.into())),
            Connection::Vehicle => (true, None),
            Connection::None => (false, Some(NOT_CONNECTED.into())),
        };
    }
}

impl Setting {
    fn places(&self) -> impl Iterator<Item = &str> {
        self.choices
            .iter()
            .flat_map(|c| c.sets.iter().map(|s| s.address.as_str()))
            .chain(
                self.number
                    .iter()
                    .flat_map(|n| n.slots.iter().map(|(a, _)| a.as_str())),
            )
    }

    /// The one block every choice writes to, as its module's request ID and its DID.
    pub fn block(&self) -> Option<(u16, u16)> {
        let mut found = None;
        for address in self.places() {
            let (request, did, _) = line_place(address)?;
            if *found.get_or_insert((request, did)) != (request, did) {
                return None;
            }
        }
        found
    }

    /// Whether every digit a choice can change lies in these bytes of the block.
    fn within(&self, bytes: &[usize]) -> bool {
        let choices = self
            .choices
            .iter()
            .flat_map(|c| c.sets.iter().map(|d| (d.address.as_str(), &d.nibbles)));
        let slots = self
            .number
            .iter()
            .flat_map(|n| n.slots.iter().map(|(a, nibbles)| (a.as_str(), nibbles)));
        choices.chain(slots).all(|(address, nibbles)| {
            line_place(address).is_some_and(|(_, _, offset)| {
                nibbles
                    .iter()
                    .all(|n| bytes.contains(&(offset + usize::from(n / 2))))
            })
        })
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
    fn a_real_vehicle_unlocks_only_proven_writes() {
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
            reason: reason.map(Into::into),
            note: None,
            read_at: None,
        };
        let delay: (&str, &[u8]) = ("726-14-02", &[0, 1]);
        let setting = |reason| at(&[delay], reason);
        // The rest of the proven block, a control that reaches into it, another block.
        let shut: [&[(&str, &[u8])]; 4] = [
            &[("726-14-01", &[0, 1])],
            &[("726-14-01", &[9])],
            &[delay, ("726-14-01", &[8, 9])],
            &[("726-15-02", &[0, 1])],
        ];
        for connection in [Connection::None, Connection::Vehicle] {
            let mut s: Vec<_> = shut.iter().map(|slots| at(slots, None)).collect();
            permit(&mut s, "ford-f150-2016", connection);
            for s in &s {
                assert!(!s.writable);
                assert_eq!(s.reason.as_deref(), Some(NOT_PROVEN));
            }
            let mut other = [setting(None)];
            permit(&mut other, "dodge-durango-2016", connection);
            assert_eq!(other[0].reason.as_deref(), Some(NOT_PROVEN));
        }
        let mut s = [setting(None), setting(Some("the map marks it"))];
        permit(&mut s, "ford-f150-2016", Connection::Vehicle);
        assert!(s[0].writable && !s[1].writable);
        let mut s = [setting(None)];
        permit(&mut s, "ford-f150-2016", Connection::None);
        assert_eq!(s[0].reason.as_deref(), Some(NOT_CONNECTED));
        let mut s = [setting(None), setting(Some("the map marks it"))];
        permit(&mut s, "ford-f150-2016", Connection::Simulated);
        assert!(s[0].writable && !s[1].writable);
        let (label, sets) = s[0].resolve("20").unwrap();
        assert_eq!(
            (label.as_str(), sets[0].digits.as_str()),
            ("20 seconds", "14")
        );
        assert!(s[0].resolve("256").is_err() && s[0].resolve("-1").is_err());
        assert_eq!(s[0].block(), Some((0x726, 0xDE0D)));
    }
}
