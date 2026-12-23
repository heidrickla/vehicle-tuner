//! Every choice of every setting, applied to the block and decoded again: the setting must then
//! say what was chosen, and no other setting may have moved.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use vt_dash::f150;
use vt_dash::settings::{Setting, put_digits};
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

fn check(data: &Path) -> (usize, usize) {
    let nowhere = Path::new("/nonexistent");
    let (vehicles, _) = load(data, nowhere).unwrap();
    let v = vehicles.iter().find(|v| v.id.starts_with("ford")).unwrap();
    let mut m = Merged::new(&v.profile);
    for r in &v.reads {
        m.absorb(&r.snapshot);
    }
    let mut by_block: BTreeMap<(u16, u16), Vec<Setting>> = BTreeMap::new();
    for s in f150::settings(v, &m) {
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
                let (settings, choices, wrong) = check_block(v, &m, *at, here);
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
    assert!(settings > 1000 && choices > 2500, "{settings} {choices}");
}
