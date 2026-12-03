//! `identity::identify` against a reference model, over random vehicles: the PCM and modules
//! answering their VIN, a placeholder, a malformed or non-text value, no data or a refusal;
//! modules from other trucks; replies garbled on the way; targets the adapter will not take;
//! and failures that lose the transport. It holds that:
//!
//! - the VIN named is the model's, and never the profile's for another truck;
//! - the link is at the PCM afterwards whenever the model can put it there, and says so;
//! - only a failure that leaves the link unusable ends identification; a module's never does.
//!
//! The model assumes what no rule can see past: the PCM holds its own truck's VIN, and no two
//! modules come from the same other truck.

use proptest::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::time::Duration;
use vt_diag::identity::{self, Identified};
use vt_link::{Approved, Link, Reset, Target, Transport};

const PROFILE: &str = "1FTEW1CP4GKF12345";
const ANOTHER: &str = "2C4RDJAG2GR000000";
/// VINs of trucks modules may come from, each a different one.
const DONORS: [&str; 5] = [
    "WVWZZZ1JZXW000001",
    "1G1JC5444R7252367",
    "3VWFE21C04M000001",
    "JH4KA7650MC000002",
    "5YJSA1E2XHF000003",
];
const PCM: Target = Target {
    request: 0x7E0,
    response: 0x7E8,
};
const MODULES: [Target; 5] = [
    Target {
        request: 0x7D0,
        response: 0x7D8,
    },
    Target {
        request: 0x726,
        response: 0x72E,
    },
    Target {
        request: 0x736,
        response: 0x73E,
    },
    Target {
        request: 0x720,
        response: 0x728,
    },
    Target {
        request: 0x760,
        response: 0x768,
    },
];

/// What an ECU answers to a VIN request once its garbled replies are spent.
#[derive(Debug, Clone)]
enum Kind {
    /// Its truck's VIN, in capitals or small letters.
    Own {
        small: bool,
    },
    /// The VIN of the truck it came from (modules only).
    Donor,
    Placeholder,
    /// 16 characters.
    Short,
    /// Not text at all (F190 only; the PCM's 09 02 is parsed as characters).
    NotText,
    NoData,
    Negative,
    /// The transport fails on the request.
    Lost,
}

#[derive(Debug, Clone)]
struct Answer {
    kind: Kind,
    /// Replies garbled on the way before the real one: 0, 1 (asked again and read) or 2.
    garbled: u8,
}

#[derive(Debug, Clone)]
struct Ecu {
    target: Target,
    answer: Answer,
    /// ATSH replies of `?` before the adapter takes the target.
    refusals: u8,
    /// The transport fails when this target is set.
    lost_on_aim: bool,
}

#[derive(Debug, Clone)]
struct Vehicle {
    /// Whether the truck is the profile's.
    profile_truck: bool,
    pcm: Ecu,
    /// Modules asked, in order; the PCM's own F190 may be among them.
    modules: Vec<Ecu>,
    /// The PCM's own F190 answer, when the PCM is among the modules.
    pcm_f190: Answer,
}

impl Vehicle {
    fn truck(&self) -> &'static str {
        if self.profile_truck { PROFILE } else { ANOTHER }
    }

    /// The text an answer carries, if any; donors are numbered by module order.
    fn text(&self, a: &Answer, donor: usize) -> Option<String> {
        match a.kind {
            Kind::Own { small: false } => Some(self.truck().into()),
            Kind::Own { small: true } => Some(self.truck().to_ascii_lowercase()),
            // A module from the other of the two trucks first, then the rest.
            Kind::Donor => Some(
                if donor == 0 {
                    if self.profile_truck { ANOTHER } else { PROFILE }
                } else {
                    DONORS[donor - 1]
                }
                .into(),
            ),
            Kind::Placeholder => Some("00000000000000000".into()),
            Kind::Short => Some(self.truck()[..16].into()),
            Kind::NotText | Kind::NoData | Kind::Negative | Kind::Lost => None,
        }
    }
}

fn answer(pcm: bool) -> impl Strategy<Value = Answer> {
    let kind = if pcm {
        prop_oneof![
            4 => any::<bool>().prop_map(|small| Kind::Own { small }),
            1 => Just(Kind::Placeholder),
            1 => Just(Kind::Short),
            2 => Just(Kind::NoData),
            1 => Just(Kind::Negative),
            1 => Just(Kind::Lost),
        ]
        .boxed()
    } else {
        prop_oneof![
            4 => any::<bool>().prop_map(|small| Kind::Own { small }),
            2 => Just(Kind::Donor),
            1 => Just(Kind::Placeholder),
            1 => Just(Kind::Short),
            1 => Just(Kind::NotText),
            2 => Just(Kind::NoData),
            1 => Just(Kind::Negative),
            1 => Just(Kind::Lost),
        ]
        .boxed()
    };
    (
        kind,
        prop_oneof![6 => Just(0u8), 2 => Just(1u8), 1 => Just(2u8)],
    )
        .prop_map(|(kind, garbled)| Answer { kind, garbled })
}

fn ecu(target: Target, pcm: bool) -> impl Strategy<Value = Ecu> {
    (
        answer(pcm),
        prop_oneof![6 => Just(0u8), 2 => Just(1u8), 1 => Just(2u8), 1 => Just(3u8)],
        prop::bool::weighted(0.05),
    )
        .prop_map(move |(answer, refusals, lost_on_aim)| Ecu {
            target,
            answer,
            refusals,
            lost_on_aim,
        })
}

fn vehicle() -> impl Strategy<Value = Vehicle> {
    (
        any::<bool>(),
        ecu(PCM, true),
        prop::sample::subsequence(MODULES.to_vec(), 0..=MODULES.len()),
        any::<bool>(),
        answer(false),
    )
        .prop_flat_map(|(profile_truck, pcm, targets, with_pcm, pcm_f190)| {
            let ecus: Vec<_> = targets.into_iter().map(|t| ecu(t, false)).collect();
            (ecus, any::<prop::sample::Index>()).prop_map(move |(mut modules, at)| {
                if with_pcm {
                    // The PCM's own F190 is asked like a module's, from the same ECU.
                    let i = at.index(modules.len() + 1);
                    modules.insert(i, pcm.clone());
                }
                Vehicle {
                    profile_truck,
                    pcm: pcm.clone(),
                    modules,
                    pcm_f190: Answer {
                        // The PCM holds its own truck's VIN, never another's.
                        kind: match &pcm_f190.kind {
                            Kind::Donor => Kind::Own { small: false },
                            k => k.clone(),
                        },
                        garbled: pcm_f190.garbled,
                    },
                }
            })
        })
}

/// An adapter in front of the vehicle: OK for every setting, the ECU at the current header for a
/// request, with its refusals and garbled replies used up as they are asked for.
struct Adapter {
    vehicle: Vehicle,
    header: u16,
    refusals: HashMap<u16, u8>,
    garbled: HashMap<(u16, &'static str), u8>,
    pending: Vec<u8>,
}

impl Adapter {
    fn new(vehicle: Vehicle) -> Self {
        let mut refusals = HashMap::new();
        let mut garbled = HashMap::new();
        refusals.insert(PCM.request, vehicle.pcm.refusals);
        garbled.insert((PCM.request, "0902"), vehicle.pcm.answer.garbled);
        garbled.insert((PCM.request, "22F190"), vehicle.pcm_f190.garbled);
        for m in &vehicle.modules {
            if m.target != PCM {
                refusals.insert(m.target.request, m.refusals);
                garbled.insert((m.target.request, "22F190"), m.answer.garbled);
            }
        }
        Adapter {
            vehicle,
            header: 0x7DF,
            refusals,
            garbled,
            pending: Vec::new(),
        }
    }

    fn ecu(&self, request: u16) -> Option<(&Ecu, usize)> {
        if request == PCM.request {
            return Some((&self.vehicle.pcm, 0));
        }
        let donors = |i: usize| {
            self.vehicle.modules[..i]
                .iter()
                .filter(|m| m.target != PCM && matches!(m.answer.kind, Kind::Donor))
                .count()
        };
        self.vehicle
            .modules
            .iter()
            .enumerate()
            .find(|(_, m)| m.target.request == request)
            .map(|(i, m)| (m, donors(i)))
    }

    fn reply(&mut self, cmd: &str) -> io::Result<String> {
        if cmd == "ATZ" || cmd == "ATWS" {
            return Ok("ELM327 v1.4b".into());
        }
        if let Some(h) = cmd.strip_prefix("ATSH") {
            let h = u16::from_str_radix(h, 16).unwrap();
            if let Some((e, _)) = self.ecu(h)
                && e.lost_on_aim
            {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "adapter gone"));
            }
            let left = self.refusals.entry(h).or_insert(0);
            if *left > 0 {
                *left -= 1;
                return Ok("?".into());
            }
            self.header = h;
            return Ok("OK".into());
        }
        if cmd.starts_with("AT") || cmd.starts_with("ST") {
            return Ok("OK".into());
        }
        let key: &'static str = match cmd {
            "0902" => "0902",
            "22F190" => "22F190",
            other => panic!("identify sent {other:?}"),
        };
        let resp = self.header + 8;
        let Some((ecu, donor)) = self.ecu(self.header) else {
            return Ok("NO DATA".into());
        };
        let answer = if key == "22F190" && self.header == PCM.request {
            self.vehicle.pcm_f190.clone()
        } else if key == "0902" && self.header != PCM.request {
            return Ok("NO DATA".into());
        } else {
            ecu.answer.clone()
        };
        let text = self.vehicle.text(&answer, donor);
        let left = self.garbled.entry((self.header, key)).or_insert(0);
        let garble = *left > 0;
        if garble {
            *left -= 1;
        }
        let data = match (&answer.kind, key) {
            (Kind::Lost, _) => {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "adapter gone"));
            }
            (Kind::NoData, _) => return Ok("NO DATA".into()),
            (Kind::Negative, "0902") => vec![0x7F, 0x09, 0x31],
            (Kind::Negative, _) => vec![0x7F, 0x22, 0x31],
            (Kind::NotText, "0902") => unreachable!("the PCM's answers are text"),
            (Kind::NotText, _) => [[0x62, 0xF1, 0x90].as_slice(), &[0x01; 17], &[0; 7]].concat(),
            (_, "0902") => [[0x49, 0x02, 0x01].as_slice(), text.unwrap().as_bytes()].concat(),
            (_, _) => [
                [0x62, 0xF1, 0x90].as_slice(),
                text.unwrap().as_bytes(),
                &[0; 7],
            ]
            .concat(),
        };
        let lines = frames(resp, &data);
        // A lost carriage return glues the frames into a line that is no frame.
        Ok(if garble && lines.len() > 1 {
            lines.concat()
        } else if garble {
            format!("{}{}", lines[0], lines[0])
        } else {
            lines.join("\r")
        })
    }
}

fn frames(id: u16, data: &[u8]) -> Vec<String> {
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02X}")).collect::<String>();
    if data.len() <= 7 {
        return vec![format!("{id:03X}{:02X}{}", data.len(), hex(data))];
    }
    let mut out = vec![format!("{id:03X}1{:03X}{}", data.len(), hex(&data[..6]))];
    for (i, c) in data[6..].chunks(7).enumerate() {
        let mut b = c.to_vec();
        b.resize(7, 0);
        out.push(format!("{id:03X}2{:X}{}", (i + 1) % 16, hex(&b)));
    }
    out
}

impl Transport for Adapter {
    fn write(&mut self, line: &Approved) -> io::Result<()> {
        let text = String::from_utf8_lossy(line.as_bytes()).into_owned();
        let reply = self.reply(text.trim_end_matches('\r'))?;
        self.pending
            .extend_from_slice(format!("{reply}\r\r>").as_bytes());
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], _timeout: Duration) -> io::Result<usize> {
        let n = self.pending.len().min(buf.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }

    fn describe(&self) -> String {
        "model".into()
    }
}

/// What identify should find, written apart from it.
#[derive(Debug, PartialEq)]
struct Expected {
    vin: Option<String>,
    failed: bool,
    at_pcm: bool,
}

fn expected(v: &Vehicle) -> Expected {
    let mut refusals: HashMap<u16, u8> = HashMap::new();
    let mut at: Option<u16> = None;
    let lost = |failed: bool| Expected {
        vin: None,
        failed,
        at_pcm: false,
    };
    // Aims at an ECU, asking twice: Some(true) set, Some(false) refused, None transport lost.
    let mut aim = |e: &Ecu, at: &mut Option<u16>| -> Option<bool> {
        if *at == Some(e.target.request) {
            return Some(true);
        }
        *at = None;
        if e.lost_on_aim {
            return None;
        }
        let left = refusals.entry(e.target.request).or_insert(e.refusals);
        for _ in 0..2 {
            if *left == 0 {
                *at = Some(e.target.request);
                return Some(true);
            }
            *left -= 1;
        }
        Some(false)
    };
    // Reads an answer, asking twice: Some(the vote, if any) or None transport lost.
    let read = |a: &Answer, text: Option<String>| -> Option<Option<String>> {
        if matches!(a.kind, Kind::Lost) {
            return None;
        }
        if a.garbled >= 2 || matches!(a.kind, Kind::NoData | Kind::Negative) {
            return Some(None);
        }
        Some(
            text.map(|t| t.to_ascii_uppercase())
                .filter(|t| t.len() == 17 && t != "00000000000000000"),
        )
    };
    let pcm_vote = match aim(&v.pcm, &mut at) {
        None => return lost(true),
        Some(false) => None,
        Some(true) => match read(&v.pcm.answer, v.text(&v.pcm.answer, 0)) {
            None => return lost(true),
            Some(t) => t,
        },
    };
    let mut votes: Vec<(u16, String)> = Vec::new();
    if pcm_vote.is_none() && !v.modules.is_empty() {
        let mut donors = 0;
        for m in &v.modules {
            let is_pcm = m.target == PCM;
            let answer = if is_pcm { &v.pcm_f190 } else { &m.answer };
            let text = v.text(answer, donors);
            if !is_pcm && matches!(m.answer.kind, Kind::Donor) {
                donors += 1;
            }
            match aim(m, &mut at) {
                None => return lost(true),
                Some(false) => continue,
                Some(true) => {}
            }
            match read(answer, text) {
                None => return lost(true),
                Some(Some(t)) => votes.push((m.target.response, t)),
                Some(None) => {}
            }
        }
        if aim(&v.pcm, &mut at).is_none() {
            return lost(true);
        }
    }
    let all: BTreeSet<&String> = pcm_vote
        .iter()
        .chain(votes.iter().map(|(_, t)| t))
        .collect();
    let voters: BTreeSet<u16> = votes.iter().map(|(k, _)| *k).collect();
    let vin = (all.len() == 1 && (pcm_vote.is_some() || voters.len() >= 2))
        .then(|| (*all.iter().next().unwrap()).clone());
    Expected {
        vin,
        failed: false,
        at_pcm: at == Some(PCM.request),
    }
}

fn identify(v: &Vehicle) -> (Identified, Option<Target>) {
    let mut link = Link::new(Adapter::new(v.clone()));
    link.init(Reset::Full).unwrap();
    let targets: Vec<Target> = v.modules.iter().map(|m| m.target).collect();
    let found = identity::identify(&mut link, PCM, &targets);
    let at = link.target();
    (found, at)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 4096, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn identify_names_only_the_vehicle_the_model_names_and_leaves_the_link_at_the_pcm(
        v in vehicle()
    ) {
        let (found, at) = identify(&v);
        let want = expected(&v);
        let got = Expected {
            vin: found.vin.clone(),
            failed: found.failed.is_some(),
            at_pcm: found.at_pcm,
        };
        prop_assert_eq!(&got, &want, "{:?}", found);
        if found.vin.as_deref() == Some(PROFILE) {
            prop_assert!(v.profile_truck, "another truck named the profile's");
        }
        if found.at_pcm {
            prop_assert_eq!(at, Some(PCM));
        }
        // Only a lost transport ends it; nothing a module answers or refuses does.
        let lost_somewhere = matches!(v.pcm.answer.kind, Kind::Lost)
            || v.pcm.lost_on_aim
            || v.modules.iter().any(|m| m.lost_on_aim || matches!(m.answer.kind, Kind::Lost))
            || matches!(v.pcm_f190.kind, Kind::Lost);
        if found.failed.is_some() {
            prop_assert!(lost_somewhere);
        }
    }
}
