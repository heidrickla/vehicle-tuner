//! Every choice of every setting, applied to the block and decoded again: the setting must then
//! say what was chosen, no other setting may have moved, and the guard must let it through.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use vt_dash::f150;
use vt_dash::plan::Plan;
use vt_dash::settings::{Connection, Setting, grant, permit, put_digits};
use vt_dash::vehicle::{Merged, Vehicle, load};

/// The vehicle's data with one block alone, so that decoding it again is quick.
fn only(v: &Vehicle, m: &Merged, request: u16, did: u16, data: Vec<u8>) -> Merged {
    let mut one = Merged::new(&v.profile);
    let from = m.module(request).unwrap();
    let to = one.module_mut(request).unwrap();
    to.ids = from.ids.clone();
    to.read_at = from.read_at.clone();
    to.blocks.insert(did, data);
    one.vin = m.vin.clone();
    one
}

fn check_block(
    v: &Vehicle,
    m: &Merged,
    (request, did): (u16, u16),
    here: &[Setting],
) -> (usize, usize, Vec<String>) {
    let (mut settings, mut choices) = (0, 0);
    let mut wrong = Vec::new();
    let old = m.block(request, did).unwrap();
    let places = |s: &Setting| -> Vec<(String, u8)> {
        let sets = s
            .choices
            .first()
            .map(|c| c.sets.clone())
            .unwrap_or_default();
        let slots = s.number.iter().flat_map(|n| n.slots.clone());
        sets.into_iter()
            .map(|d| (d.address, d.nibbles))
            .chain(slots)
            .flat_map(|(a, n)| n.into_iter().map(move |n| (a.clone(), n)))
            .collect()
    };
    for s in here.iter().filter(|s| s.reason.is_none()) {
        settings += 1;
        let keys: Vec<String> = match &s.number {
            Some(n) => vec![n.min.to_string(), n.max.to_string()],
            None => s.choices.iter().map(|c| c.key.clone()).collect(),
        };
        for key in keys {
            choices += 1;
            let (label, sets) = s.resolve(&key).unwrap();
            let new = put_digits(old, &sets).unwrap();
            let through = grant(here, &v.id, m.vin.as_deref(), (request, did), Some(&s.id));
            if !through.unwrap().covers(request, did, old, &new) {
                wrong.push(format!("{} set to {label:?} is held back", s.id));
            }
            let after = f150::settings(v, &only(v, m, request, did, new));
            let find = |id: &str| after.iter().find(|a| a.id == id);
            match find(&s.id) {
                Some(a) if a.current_text == label => {}
                a => wrong.push(format!(
                    "{} set to {label:?} reads {:?}",
                    s.id,
                    a.map(|a| &a.current_text)
                )),
            }
            let mine = places(s);
            for o in here.iter().filter(|o| o.id != s.id) {
                // A friendly setting, or a second name for the same digits, moves with it;
                // so does a locked description of a wider place.
                let theirs = places(o);
                let shared = theirs.iter().any(|p| mine.contains(p));
                let several = |s: &Setting| {
                    s.choices.first().is_some_and(|c| c.sets.len() > 1)
                        || s.number.as_ref().is_some_and(|n| n.slots.len() > 1)
                };
                // One control for every key moves with each key's own.
                let parts = |s: &Setting| {
                    !several(s) && (s.id.matches('.').count() == 2 || s.featured.is_some())
                };
                if shared
                    && !(parts(s) && parts(o))
                    && (theirs == mine || o.reason.is_some() || several(s) || several(o))
                {
                    continue;
                }
                let now = find(&o.id).map(|a| &a.current_text);
                if now != Some(&o.current_text) {
                    wrong.push(format!(
                        "{} set to {label:?} moved {} from {:?} to {now:?}",
                        s.id, o.id, o.current_text
                    ));
                }
            }
        }
    }
    (settings, choices, wrong)
}

fn ford(data: &Path) -> (Vehicle, Merged, Vec<Setting>) {
    let (vehicles, _) = load(data, Path::new("/nonexistent")).unwrap();
    let v = vehicles.into_iter().find(|v| v.id.starts_with("ford"));
    let v = v.unwrap();
    let mut m = Merged::new(&v.profile);
    for r in &v.reads {
        m.absorb(&r.snapshot);
    }
    let mut all = f150::settings(&v, &m);
    permit(&mut all, &v.id, Connection::Vehicle);
    (v, m, all)
}

fn check(data: &Path) -> (usize, usize) {
    let (v, m, all) = ford(data);
    let mut by_block: BTreeMap<(u16, u16), Vec<Setting>> = BTreeMap::new();
    for s in all {
        if let Some(b) = s.block() {
            by_block.entry(b).or_default().push(s);
        }
    }
    let blocks: Vec<_> = by_block.into_iter().collect();
    let next = AtomicUsize::new(0);
    let done = std::thread::scope(|scope| {
        let work = || {
            let mut sum = (0, 0, Vec::new());
            while let Some((at, here)) = blocks.get(next.fetch_add(1, Ordering::Relaxed)) {
                let (settings, choices, wrong) = check_block(&v, &m, *at, here);
                sum.0 += settings;
                sum.1 += choices;
                sum.2.extend(wrong);
            }
            sum
        };
        let all: Vec<_> = (0..6).map(|_| scope.spawn(work)).collect();
        all.into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    let settings = done.iter().map(|d| d.0).sum();
    let choices = done.iter().map(|d| d.1).sum();
    let wrong: Vec<String> = done.into_iter().flat_map(|d| d.2).collect();
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    (settings, choices)
}

#[test]
fn every_choice_of_the_demo_map_reads_back_as_chosen() {
    let (settings, choices) = check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("demo"));
    assert!(settings > 60 && choices > 150, "{settings} {choices}");
}

#[test]
#[ignore = "needs the as-built map and reads in data/source (README, As-built data)"]
fn every_choice_of_the_real_map_reads_back_as_chosen() {
    let (settings, choices) =
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/source"));
    assert!(settings > 900 && choices > 2300, "{settings} {choices}");
}

#[test]
#[ignore = "needs the as-built map and reads in data/source (README, As-built data)"]
fn the_real_map_opens_what_it_may_and_nothing_locked() {
    let (v, m, all) = ford(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/source"));
    let find = |id: &str| all.iter().find(|s| s.id == id).unwrap();
    for id in ["tire-size", "auto-stop-start", "bambi-mode"] {
        assert!(find(id).open, "{id}");
    }
    for id in [
        "726-14-01.7",
        "726-14-01.9",
        "726-22-02.5",
        "724-01-01.2.rs",
        "724-01-01.2.as",
        "724-01-01.2.ns",
        "736-04-01.6.bca",
        "736-04-01.7.sca",
        "726-41-01.9",
    ] {
        let s = find(id);
        assert!(!s.open, "{id}");
        for c in &s.choices {
            let at = "2026-04-01T00:00:00Z".to_string();
            let plan = Plan::change_to("p".into(), at, &v.id, s, &c.key, &m);
            assert_eq!(plan.unwrap_err(), *s.reason.as_ref().unwrap());
        }
    }
    // The brake and steer bits share digits with open settings, whose grants must not reach them.
    let block = (0x736, 0xDE03);
    let old = m.block(block.0, block.1).unwrap();
    let whole = grant(&all, &v.id, m.vin.as_deref(), block, None).unwrap();
    for (byte, bit) in [(3, 0x20), (3, 0x08)] {
        let mut new = old.clone();
        new[byte] ^= bit;
        assert!(!whole.covers(block.0, block.1, old, &new), "{bit:02X}");
    }
    let mut gear = old.clone();
    gear[3] ^= 0x40;
    assert!(whole.covers(block.0, block.1, old, &gear));
    assert!(
        all.iter()
            .filter(|s| ["730", "737", "751", "760"].contains(&s.module_id.as_str()))
            .all(|s| !s.open)
    );
    // A place reads "726-12-01 digits 5, 6", counted from 1.
    let digits = |s: &Setting| -> Vec<(String, u8)> {
        let (address, digits) = s.place.split_once(' ').unwrap();
        digits
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|d| Some((address.to_string(), d.parse::<u8>().ok()? - 1)))
            .collect()
    };
    let never = [
        "do not change",
        "does not work",
        "not decoded",
        "disagree",
        "only once",
        "steering column lock",
        "keep the truck from starting",
    ];
    let shut: Vec<_> = all
        .iter()
        .filter(|s| {
            let why = s.reason.as_deref().unwrap_or_default();
            never.iter().any(|n| why.contains(n))
        })
        .flat_map(digits)
        .collect();
    assert!(shut.len() > 10);
    for s in all.iter().filter(|s| s.open) {
        for (address, nibbles) in s.digits() {
            let touched = nibbles.iter().map(|n| (address.to_string(), *n));
            assert!(!touched.into_iter().any(|p| shut.contains(&p)), "{}", s.id);
        }
    }
}
