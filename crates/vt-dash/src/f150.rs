//! The Ford's settings, generated from the imported as-built map: every field the map describes
//! for this truck's modules becomes a control. `catalog.json` adds friendly names to the ones
//! people ask for; it holds no digits, only where in the map to look and which of the map's own
//! words mean on and off.

use crate::settings::{Choice, DigitSet, Kind, NumberRange, Setting, digits_at, on_off, with_unit};
use crate::vehicle::{Maker, Merged, Vehicle, module_title};
use asbuilt::decode::{Meaning, decode, meaning_of};
use asbuilt::factory::FactoryFile;
use asbuilt::model::{AsBuiltMap, ConflictDetail, Field, Highlight, Recipe, Status};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const UNNAMED: &str = "Unnamed setting";
const CATALOG: &str = include_str!("catalog.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    key: String,
    title: String,
    category: String,
    description: String,
    #[serde(default)]
    note: Option<String>,
    from: Source,
    /// Line label and digit positions; several are set together.
    at: Vec<(String, Vec<u8>)>,
    /// The abbreviation, or the end of the name, of one part of a field that holds several.
    #[serde(default)]
    part: Option<String>,
    /// The map's word for on and for off, where they are not plain on and off.
    #[serde(default)]
    on: Option<String>,
    #[serde(default)]
    off: Option<String>,
    #[serde(default)]
    unit: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    /// The field's listed values.
    Values,
    /// The map's tire size table.
    Tires,
    /// The map's recipes that write these digits.
    Recipes,
    Number,
}

/// One field of the map as it applies to this truck.
struct Spot<'m> {
    address: String,
    field: &'m Field,
    digits: String,
    fixed: Option<String>,
}

const NO_OTHER: &str = "The map lists no other value for this.";
const NO_OTHER_BESIDE: &str =
    "The map lists no value that changes this alone; it shares a digit with other settings.";

pub fn settings(v: &Vehicle, m: &Merged) -> Vec<Setting> {
    let Some(map) = &v.map else {
        return Vec::new();
    };
    let file = m.as_factory();
    let spots = spots(map, &file);
    let factory = |address: &str, nibbles: &[u8]| -> Option<String> {
        let line = v.factory.as_ref()?.line(address)?.digits();
        nibbles
            .iter()
            .map(|&n| line.chars().nth(usize::from(n)))
            .collect()
    };
    let mut out = Vec::new();
    let mut named: BTreeSet<String> = BTreeSet::new();
    let catalog: Vec<Entry> = serde_json::from_str(CATALOG).unwrap_or_default();
    for (i, e) in catalog.iter().enumerate() {
        if let Some(mut s) = curated(e, map, &spots, m, &factory, file.model_year()) {
            s.featured = Some(i);
            compare_with_factory(&mut s, &factory);
            if let [(address, nibbles)] = e.at.as_slice() {
                named.insert(spot_id(address, nibbles, e.part.as_deref()));
            }
            out.push(s);
        }
    }
    let mut ids = BTreeSet::new();
    for spot in &spots {
        for mut s in generated(spot, m, &factory) {
            let shown_first = catalog.iter().any(|e| {
                e.part.as_deref().is_some_and(|p| s.title.ends_with(p))
                    && matches!(e.at.as_slice(), [(a, n)] if *a == spot.address && *n == spot.field.nibbles)
            });
            if shown_first || named.contains(&s.id) {
                continue;
            }
            if !ids.insert(s.id.clone()) {
                s.id = format!("{}-row{}", s.id, spot.field.source.row);
                if !ids.insert(s.id.clone()) {
                    continue;
                }
            }
            compare_with_factory(&mut s, &factory);
            out.push(s);
        }
    }
    out
}

fn spot_id(address: &str, nibbles: &[u8], part: Option<&str>) -> String {
    let n: Vec<String> = nibbles.iter().map(u8::to_string).collect();
    match part {
        Some(p) => format!("{address}.{}.{}", n.join("-"), p.to_ascii_lowercase()),
        None => format!("{address}.{}", n.join("-")),
    }
}

/// The map's fields on the lines this truck has, each with its digits and any reason it may not
/// be changed.
fn spots<'m>(map: &'m AsBuiltMap, file: &FactoryFile) -> Vec<Spot<'m>> {
    let decoding = decode(map, file);
    let sheets: BTreeMap<&str, &[String]> = decoding
        .choices
        .iter()
        .map(|c| (c.module.as_str(), c.sheets.as_slice()))
        .collect();
    let mut out = Vec::new();
    for d in &decoding.fields {
        let Some(digits) = &d.digits else { continue };
        if matches!(d.meaning, Meaning::Continuation { .. }) || holds_vin(d.field) {
            continue;
        }
        let chosen = sheets.get(d.module.as_str()).copied().unwrap_or_default();
        out.push(Spot {
            address: d.label.clone(),
            field: d.field,
            digits: digits.clone(),
            fixed: fixed_reason(d.field, digits, chosen),
        });
    }
    let shared: Vec<bool> = out.iter().map(|a| overwrites_another(a, &out)).collect();
    for (spot, shared) in out.iter_mut().zip(shared) {
        if shared && spot.fixed.is_none() {
            spot.fixed = Some("The map keeps other settings in the same digits.".into());
        }
    }
    out
}

fn overlap(a: &[u8], b: &[u8]) -> bool {
    a.iter().any(|n| b.contains(n))
}

/// Whether choosing a value here would overwrite something another field describes: a wider field
/// over a narrower one, or a plain one over a digit that packs several settings.
fn overwrites_another(a: &Spot, all: &[Spot]) -> bool {
    let packs = |s: &Spot| split(s.field, &listed(s.field)).is_some();
    let (mine, plain) = (&a.field.nibbles, !packs(a));
    all.iter()
        .filter(|b| b.address == a.address && !std::ptr::eq(a.field, b.field))
        .filter(|b| overlap(mine, &b.field.nibbles))
        .any(|b| !mine.iter().all(|n| b.field.nibbles.contains(n)) || (plain && packs(b)))
}

/// The VIN is stored in some modules; it is neither a setting nor something to show.
/// Why a setting outside the locked modules is locked as they are, by the map's name for it: it can
/// lock the steering, let another computer steer or brake, or keep the truck from starting.
fn safety_lock(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    let word = |w: &str| {
        name.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|x| x == w)
    };
    // ESCL is Ford's electronic steering column lock; SAS is a steering angle sensor.
    if name.contains("steering column lock") || word("escl") {
        Some("This belongs to the steering column lock, so the tool does not change it.")
    } else if name.contains("brake control allow") || name.contains("steer control allow") {
        Some(
            "This decides whether another computer may steer or brake, so the tool does not change it.",
        )
    } else if (word("rsas") || word("asas") || word("sas")) && !word("cal") {
        Some("This says which steering angle sensor is fitted, so the tool does not change it.")
    } else if name.contains("immobilizer transceiver") {
        Some("A wrong value could keep the truck from starting, so the tool does not change it.")
    } else {
        None
    }
}

fn holds_vin(f: &Field) -> bool {
    f.name
        .as_deref()
        .is_some_and(|n| n.trim_start().to_ascii_uppercase().starts_with("VIN"))
}

fn fixed_reason(f: &Field, digits: &str, chosen: &[String]) -> Option<String> {
    let contradicted = f.status == Status::Conflicting
        && f.conflicts.iter().any(|c| {
            chosen.contains(&c.with.sheet) && matches!(c.detail, ConflictDetail::Meaning { .. })
        });
    Some(
        match f.highlight {
            Some(Highlight::RedFill) => "The map marks this one do not change.",
            Some(Highlight::RedText) => "The map says this does not work on an F-150.",
            Some(Highlight::YellowFill) => "The map warns that this one is not decoded correctly.",
            None if contradicted => "The map describes this in two ways that disagree.",
            None if digits.len() != f.nibbles.len() => {
                "This value runs over two lines, which the tool does not change."
            }
            None if f.name.as_deref().is_some_and(|n| {
                let n = n.to_ascii_lowercase();
                n.contains("transit lock")
            }) =>
            {
                "Forum reports say this can be written only once."
            }
            // A digit that packs several settings is judged setting by setting.
            None if split(f, &listed(f)).is_none() => safety_lock(f.name.as_deref()?)?,
            None => return None,
        }
        .to_string(),
    )
}

/// A meaning the map lists that is no real choice. "Not Used" marks a value nothing uses;
/// "not used", in small letters, is a circuit's own off.
fn is_filler(meaning: &str) -> bool {
    let m = meaning.trim();
    m.is_empty() || m.to_ascii_lowercase().starts_with("reserved") || m == "Not Used"
}

/// The listed values of a field as (digits, meaning), padded to the field's width. Ranges,
/// reserved values and ones too wide are left out; two meanings of one value are joined.
fn listed(f: &Field) -> Vec<(String, String)> {
    let width = f.nibbles.len();
    let mut out: Vec<(String, String)> = Vec::new();
    for v in &f.values {
        let raw = v.value.trim();
        let meaning = one_line(&v.meaning);
        if raw.is_empty()
            || raw.len() > width
            || !raw.bytes().all(|b| b.is_ascii_hexdigit())
            || is_filler(&meaning)
        {
            continue;
        }
        let digits = format!("{:0>width$}", raw.to_ascii_uppercase());
        match out.iter_mut().find(|(d, _)| *d == digits) {
            Some((_, m)) if *m != meaning => m.push_str(&format!(" / {meaning}")),
            Some(_) => {}
            None => out.push((digits, meaning)),
        }
    }
    out
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One of several settings packed into a field: its name and what each listed value says of it.
struct Part {
    abbreviation: Option<String>,
    title: String,
    /// Each listed value's digits with this part's state in it.
    states: Vec<(String, String)>,
}

impl Part {
    fn state_of(&self, digits: &str) -> Option<String> {
        self.states
            .iter()
            .find(|(d, _)| d == digits)
            .map(|(_, s)| s.clone())
    }
}

/// Splits a field whose every meaning lists the same number of parts, such as
/// "AHB disabled, AD enabled". The map lists every combination, so a part changes by moving to
/// the listed value that differs in that part alone.
fn split(f: &Field, values: &[(String, String)]) -> Option<Vec<Part>> {
    let name = one_line(f.name.as_deref()?);
    if values.len() < 2 {
        return None;
    }
    for sep in ['&', ',', '/'] {
        let cells: Vec<Vec<String>> = values.iter().map(|(_, m)| cut(m, sep)).collect();
        let n = cells[0].len();
        if n < 2 || cells.iter().any(|c| c.len() != n) {
            continue;
        }
        let names = ['&', ',', '/']
            .iter()
            .map(|s| cut(&name, *s))
            .find(|parts| parts.len() == n)?;
        let parts = (0..n)
            .map(|i| {
                let abbreviation = abbreviation(&names[i]);
                let column: Vec<&str> = cells
                    .iter()
                    .map(|c| own_words(&c[i], abbreviation.as_deref()))
                    .collect();
                let drop = shared_lead(&column, abbreviation.as_deref());
                Part {
                    title: pretty(&names[i]),
                    abbreviation,
                    states: values
                        .iter()
                        .map(|(digits, _)| digits.clone())
                        .zip(plain_states(&column, drop))
                        .collect(),
                }
            })
            .collect();
        return Some(parts);
    }
    None
}

/// A cell without the part's own abbreviation in front, which some cells of a column carry.
fn own_words<'a>(cell: &'a str, abbreviation: Option<&str>) -> &'a str {
    match cell.split_once([' ', ':']) {
        Some((first, rest)) if Some(first) == abbreviation => rest.trim(),
        _ => cell,
    }
}

/// A column's states. When it has two that differ only in on and off, only that word is kept, so
/// a state reads the same whatever choices are open beside it.
fn plain_states(column: &[&str], drop: usize) -> Vec<String> {
    let states: Vec<String> = column.iter().map(|c| tidy(&state(c, drop))).collect();
    let mut kinds: Vec<&String> = Vec::new();
    for s in &states {
        if !kinds.iter().any(|k| k.eq_ignore_ascii_case(s)) {
            kinds.push(s);
        }
    }
    if let [a, b] = kinds.as_slice()
        && let Some((_, x, y)) = shared_words(a, b)
    {
        let first = (*a).clone();
        return states
            .iter()
            .map(|s| {
                if s.eq_ignore_ascii_case(&first) {
                    x.clone()
                } else {
                    y.clone()
                }
            })
            .collect();
    }
    states
}

/// Cuts at a separator, but not inside parentheses or brackets.
fn cut(text: &str, sep: char) -> Vec<String> {
    let mut depth = 0i32;
    let mut out = vec![String::new()];
    for c in text.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        if c == sep && depth <= 0 {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.iter().map(|s| s.trim().to_string()).collect()
}

/// `(AHB)` in "AutoHighBeam Control (AHB)".
fn abbreviation(name: &str) -> Option<String> {
    name.split('(').skip(1).find_map(|s| {
        let a = s.split(')').next()?.trim();
        (is_abbreviation(a)).then(|| a.to_string())
    })
}

fn is_abbreviation(a: &str) -> bool {
    (1..=6).contains(&a.len())
        && a.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// How many leading words every cell of a column shares as its label.
fn shared_lead(column: &[&str], abbreviation: Option<&str>) -> usize {
    let first = |c: &str| c.split([' ', ':']).next().unwrap_or_default().to_string();
    let lead = first(column[0]);
    let same = column.iter().all(|c| first(c) == lead && c.contains(' '));
    let labelled = abbreviation == Some(lead.as_str()) || is_abbreviation(&lead);
    usize::from(same && labelled)
}

fn state(cell: &str, drop: usize) -> String {
    let rest = if drop == 1 {
        cell.split_once([' ', ':']).map_or(cell, |(_, r)| r)
    } else {
        cell
    };
    rest.trim_start_matches([':', ' ']).trim().to_string()
}

/// The controls one field gives: one, or one per part when it packs several.
fn generated(spot: &Spot, m: &Merged, factory: &Factory) -> Vec<Setting> {
    let f = spot.field;
    let values = listed(f);
    if f.name.is_none() && values.is_empty() || unassigned(f) {
        return Vec::new();
    }
    let parts = split(f, &values)
        // A value the map does not list says nothing about any part, so the field is shown whole.
        .filter(|p| p.iter().all(|p| p.state_of(&spot.digits).is_some()));
    if let Some(parts) = parts {
        return parts
            .iter()
            .map(|p| {
                let mut s = base(spot, m, &p.title);
                if s.reason.is_none() {
                    s.reason = safety_lock(&p.title).map(Into::into);
                }
                let key = p.abbreviation.as_deref().unwrap_or(&p.title);
                s.id = spot_id(&spot.address, &f.nibbles, Some(&key.replace(' ', "-")));
                offer(
                    &mut s,
                    part_choices(spot, &parts, p),
                    p.state_of(&spot.digits),
                );
                s.factory_text = factory(&spot.address, &f.nibbles)
                    .and_then(|d| p.state_of(&d))
                    .map(|t| said(&t, s.kind, &s.current_text));
                if s.kind == Kind::Info && s.reason.as_deref() == Some(NO_OTHER) {
                    s.reason = Some(NO_OTHER_BESIDE.into());
                }
                describe(s)
            })
            .collect();
    }
    let title = pretty(f.name.as_deref().unwrap_or(UNNAMED));
    let mut s = base(spot, m, &title);
    if values.is_empty() {
        number(&mut s, spot, unit_in(f.name.as_deref().unwrap_or_default()));
    } else {
        let current = match meaning_of(f, &spot.digits) {
            Meaning::Listed(m) => Some(one_line(&m)),
            _ => None,
        };
        if split(f, &values).is_some() {
            s.reason.get_or_insert_with(|| {
                "Several settings share this digit, and the map does not list its value.".into()
            });
        }
        offer(&mut s, plain_choices(spot, &values), current);
    }
    vec![describe(s)]
}

fn plain_choices(spot: &Spot, values: &[(String, String)]) -> Vec<Choice> {
    values
        .iter()
        .map(|(digits, meaning)| Choice {
            key: digits.clone(),
            label: tidy(meaning),
            sets: vec![set(spot, digits)],
        })
        .collect()
}

fn set(spot: &Spot, digits: &str) -> DigitSet {
    DigitSet {
        address: spot.address.clone(),
        nibbles: spot.field.nibbles.clone(),
        digits: digits.to_string(),
    }
}

type Factory<'a> = dyn Fn(&str, &[u8]) -> Option<String> + 'a;

/// A state in the words the control uses: its shared lead gone when the control dropped it.
fn said(state: &str, kind: Kind, current: &str) -> String {
    let t = tidy(state);
    match kind {
        Kind::Toggle if t.len() > current.len() => t
            .split_whitespace()
            .rev()
            .collect::<Vec<_>>()
            .iter()
            .scan(String::new(), |tail, w| {
                *tail = if tail.is_empty() {
                    (*w).to_string()
                } else {
                    format!("{w} {tail}")
                };
                Some(tail.clone())
            })
            .filter(|tail| on_off(tail).is_some())
            .last()
            .map_or(t, |tail| capital(&tail)),
        _ => t,
    }
}

/// Fields the map names only to say nothing is there.
fn unassigned(f: &Field) -> bool {
    f.name.as_deref().is_some_and(|n| {
        let n = n.trim().to_ascii_lowercase();
        ["reserved", "not defined", "not used", "unused"].contains(&n.as_str())
    })
}

/// For each state a part can take, the listed value that holds it and leaves every other part
/// as it is now. None when the value in force is not one the map lists.
fn part_choices(spot: &Spot, parts: &[Part], p: &Part) -> Vec<Choice> {
    let Some(now) = p.states.iter().position(|(d, _)| *d == spot.digits) else {
        return Vec::new();
    };
    // Two listed values can mean the same and differ in a bit the map does not describe, so of
    // those the one that moves the fewest bits stands.
    let moved = |digits: &str| {
        let value = |d: &str| u32::from_str_radix(d, 16).unwrap_or_default();
        (value(digits) ^ value(&spot.digits)).count_ones()
    };
    let mut out: Vec<Choice> = Vec::new();
    for (row, (digits, state)) in p.states.iter().enumerate() {
        let others_stay = parts
            .iter()
            .filter(|q| !std::ptr::eq(*q, p))
            .all(|q| q.states[row].1 == q.states[now].1);
        if !others_stay || is_filler(state) {
            continue;
        }
        let choice = Choice {
            key: digits.clone(),
            label: tidy(state),
            sets: vec![set(spot, digits)],
        };
        match out.iter_mut().find(|c| c.label == choice.label) {
            Some(c) if moved(digits) < moved(&c.key) => *c = choice,
            Some(_) => {}
            None => out.push(choice),
        }
    }
    out
}

/// The map's words for a state, tidied for reading.
fn tidy(meaning: &str) -> String {
    let t = meaning
        .replace('_', " ")
        .replace("Disabed", "Disabled")
        .replace("enaabled", "enabled");
    let mut out = String::new();
    for (i, c) in t.char_indices() {
        let unit = ["min", "sec", "ms"].iter().any(|u| t[i..].starts_with(u));
        if unit && out.ends_with(|c: char| c.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
    }
    capital(&out)
}

/// The words two labels both start with, when what is left says on and off: "Fan Repeater" for
/// "Fan Repeater On" and "Fan Repeater Off". "No X" against "X" counts too.
fn shared_words(a: &str, b: &str) -> Option<(String, String, String)> {
    let (x, y): (Vec<&str>, Vec<&str>) = (
        a.split_whitespace().collect(),
        b.split_whitespace().collect(),
    );
    let same = x
        .iter()
        .zip(&y)
        .take_while(|(p, q)| p.eq_ignore_ascii_case(q))
        .count();
    let (p, q) = (x[same..].join(" "), y[same..].join(" "));
    (same > 0 && on_off(&p)? != on_off(&q)?)
        .then(|| (x[..same].join(" "), capital(&p), capital(&q)))
}

/// Puts choices on a setting and works out which control it is.
fn offer(s: &mut Setting, mut choices: Vec<Choice>, current: Option<String>) {
    let inoperative = |c: &Choice| c.label.eq_ignore_ascii_case("inop");
    let mut now = current.map(|c| tidy(&c));
    if let [a, b] = choices.as_mut_slice()
        && let Some((lead, x, y)) = shared_words(&a.label, &b.label)
    {
        for (c, short) in [(a, x), (b, y)] {
            if now.as_ref() == Some(&c.label) {
                now = Some(short.clone());
            }
            c.label = short;
        }
        if s.title == UNNAMED {
            s.title = lead;
        }
    }
    // "1 flash", "4 flashes", "2 flashes" read better in order.
    let count = |c: &Choice| {
        c.label
            .split(' ')
            .next()
            .and_then(|n| n.parse::<u32>().ok())
    };
    if choices.iter().all(|c| count(c).is_some()) {
        choices.sort_by_key(count);
    }
    let current_key = choices
        .iter()
        .find(|c| Some(&c.label) == now.as_ref())
        .map(|c| c.key.clone());
    choices.retain(|c| !inoperative(c) || Some(&c.key) == current_key.as_ref());
    let states: Vec<Option<bool>> = choices.iter().map(|c| on_off(&c.label)).collect();
    s.kind = if choices.len() == 2 && states.contains(&Some(true)) && states.contains(&Some(false))
    {
        for (c, on) in choices.iter_mut().zip(&states) {
            c.key = if *on == Some(true) { "on" } else { "off" }.into();
        }
        Kind::Toggle
    } else if choices.len() > 1 {
        Kind::Select
    } else {
        Kind::Info
    };
    s.current = choices
        .iter()
        .find(|c| Some(&c.label) == now.as_ref())
        .map(|c| c.key.clone());
    s.choices = choices;
    match now {
        Some(n) => s.current_text = n,
        None => {
            s.current_text = format!("{} (not a value the map lists)", s.current_text);
        }
    }
    if s.kind == Kind::Info {
        s.reason.get_or_insert_with(|| NO_OTHER.into());
    }
}

/// A field with no listed values: a number when its name gives the unit, else only its digits.
fn number(s: &mut Setting, spot: &Spot, unit: Option<&str>) {
    s.kind = Kind::Info;
    let (Some(unit), Ok(value)) = (unit, u32::from_str_radix(&spot.digits, 16)) else {
        s.current_text = format!("{} hex", spot.digits);
        s.reason.get_or_insert_with(|| {
            "The map names this but does not say what its values mean.".into()
        });
        return;
    };
    s.current_text = with_unit(value, unit);
    if spot.digits.len() == spot.field.nibbles.len() {
        s.kind = Kind::Number;
        s.current = Some(value.to_string());
        s.number = Some(NumberRange {
            min: 0,
            max: 16u32
                .checked_pow(spot.digits.len() as u32)
                .map_or(u32::MAX, |n| n - 1),
            unit: unit.into(),
            slots: vec![(spot.address.clone(), spot.field.nibbles.clone())],
        });
    }
}

/// The unit a field's name gives its plain number in.
fn unit_in(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    if n.contains("(seconds converted to hex)") {
        Some("seconds")
    } else if n.contains("(convert p.s.i. to hex)") {
        Some("psi")
    } else if n.contains("(degrees f converted to hex)") {
        Some("°F")
    } else if n.contains("(%)") {
        Some("%")
    } else {
        None
    }
}

fn base(spot: &Spot, m: &Merged, title: &str) -> Setting {
    let request = spot.address.get(..3).unwrap_or_default().to_string();
    let module = u16::from_str_radix(&request, 16)
        .ok()
        .and_then(|r| m.module(r));
    let abbreviation = module.and_then(|m| m.name.clone()).unwrap_or_default();
    let full = module_title(Maker::Ford, &abbreviation).unwrap_or(&abbreviation);
    let digits: Vec<String> = spot
        .field
        .nibbles
        .iter()
        .map(|n| (n + 1).to_string())
        .collect();
    Setting {
        id: spot_id(&spot.address, &spot.field.nibbles, None),
        title: title.to_string(),
        description: String::new(),
        category: category(title, &abbreviation).to_string(),
        module: full.to_string(),
        module_id: request,
        place: format!(
            "{} digit{} {}",
            spot.address,
            if digits.len() == 1 { "" } else { "s" },
            digits.join(", ")
        ),
        kind: Kind::Info,
        choices: Vec::new(),
        number: None,
        current: None,
        current_text: spot.digits.clone(),
        factory_text: None,
        changed: false,
        featured: None,
        writable: false,
        open: false,
        untried: false,
        reason: spot.fixed.clone(),
        note: spot
            .field
            .notes
            .iter()
            .map(|n| one_line(n))
            .find(|n| !n.is_empty() && n.len() < 300),
        read_at: module.and_then(|m| m.read_at.clone()),
    }
}

fn describe(mut s: Setting) -> Setting {
    let title = &s.title;
    let labels: Vec<String> = s
        .choices
        .iter()
        .map(|c| c.label.to_ascii_lowercase())
        .collect();
    let any = |words: &[&str]| labels.iter().any(|l| words.contains(&l.as_str()));
    s.description = match s.kind {
        Kind::Toggle if any(&["present", "used", "connected", "available"]) => format!(
            "Tells the {} whether the truck has: {title}.",
            lower_first(&s.module)
        ),
        Kind::Toggle => format!("Turns {title} on or off."),
        Kind::Select => format!("Chooses {title}: {} choices.", s.choices.len()),
        Kind::Number => format!("Sets {title}."),
        Kind::Info => format!("{}, as the {} holds it.", s.title, lower_first(&s.module)),
    };
    s
}

/// The factory's value in the same words, from the factory file when there is one.
fn compare_with_factory(s: &mut Setting, factory: &Factory) {
    let of = |sets: &[DigitSet]| {
        sets.iter()
            .all(|d| factory(&d.address, &d.nibbles).as_ref() == Some(&d.digits))
    };
    let text = if s.factory_text.is_some() {
        s.factory_text.take()
    } else if let Some(n) = &s.number {
        n.slots
            .first()
            .and_then(|(a, p)| factory(a, p))
            .and_then(|d| u32::from_str_radix(&d, 16).ok())
            .map(|v| with_unit(v, &n.unit))
    } else {
        s.choices
            .iter()
            .find(|c| !c.sets.is_empty() && of(&c.sets))
            .map(|c| c.label.clone())
    };
    s.changed = text.as_ref().is_some_and(|t| *t != s.current_text);
    s.factory_text = text;
}

/// A catalog entry with its values looked up in the map; None when this truck's map or reads do
/// not hold it.
fn curated(
    e: &Entry,
    map: &AsBuiltMap,
    spots: &[Spot],
    m: &Merged,
    factory: &Factory,
    year: Option<u16>,
) -> Option<Setting> {
    let find = |address: &str, nibbles: &[u8]| {
        spots
            .iter()
            .find(|s| s.address == address && s.field.nibbles == nibbles)
    };
    let (address, nibbles) = e.at.first()?;
    let now: Vec<String> =
        e.at.iter()
            .map(|(a, n)| digits_at(m, a, n))
            .collect::<Option<_>>()?;
    let field = find(address, nibbles);
    let module = u16::from_str_radix(address.get(..3)?, 16).ok()?;
    let module = m.module(module)?;
    let abbreviation = module.name.clone().unwrap_or_default();
    let mut s = Setting {
        id: e.key.clone(),
        title: e.title.clone(),
        description: e.description.clone(),
        category: e.category.clone(),
        module: module_title(Maker::Ford, &abbreviation)
            .unwrap_or(&abbreviation)
            .to_string(),
        module_id: address.get(..3)?.to_string(),
        place: e
            .at
            .iter()
            .map(|(a, n)| {
                let n: Vec<String> = n.iter().map(|n| (n + 1).to_string()).collect();
                format!("{a} digit {}", n.join(", "))
            })
            .collect::<Vec<_>>()
            .join("; "),
        kind: Kind::Info,
        choices: Vec::new(),
        number: None,
        current: None,
        current_text: now.join(" "),
        factory_text: None,
        changed: false,
        featured: None,
        writable: false,
        open: false,
        untried: false,
        reason: e.at.iter().find_map(|(a, n)| {
            spots
                .iter()
                .filter(|s| s.address == *a && overlap(n, &s.field.nibbles))
                .find_map(|s| s.fixed.clone())
        }),
        note: e.note.clone(),
        read_at: module.read_at.clone(),
    };
    // The same digits at every place the entry names.
    let everywhere = |digits: &str| -> Vec<DigitSet> {
        e.at.iter()
            .map(|(a, n)| DigitSet {
                address: a.clone(),
                nibbles: n.clone(),
                digits: digits.to_string(),
            })
            .collect()
    };
    // Who each place belongs to, from its field's name: "[person1]" is the first key.
    let holders: Vec<String> =
        e.at.iter()
            .enumerate()
            .map(|(i, (a, n))| {
                let name = find(a, n).and_then(|s| s.field.name.as_deref());
                let person = name.and_then(|n| n.split("[person").nth(1)?.chars().next());
                match person {
                    Some(p) => format!("key {p}"),
                    None if name.is_some_and(|n| n.contains("[vehicle]")) => "no key".into(),
                    None => format!("place {}", i + 1),
                }
            })
            .collect();
    let by_key = |now: &[String], word: &dyn Fn(&str) -> String| -> String {
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for (digits, who) in now.iter().zip(&holders) {
            let said = word(digits);
            match groups.iter_mut().find(|(w, _)| *w == said) {
                Some((_, g)) => g.push(who),
                None => groups.push((said, vec![who])),
            }
        }
        groups
            .iter()
            .map(|(w, g)| format!("{w} ({})", g.join(", ").replace(", key ", ", ")))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut choices: Vec<Choice> = match e.from {
        Source::Number => {
            let unit = e.unit.clone()?;
            let value = u32::from_str_radix(&now[0], 16).ok()?;
            s.kind = Kind::Number;
            s.number = Some(NumberRange {
                min: 0,
                max: 16u32.checked_pow(nibbles.len() as u32)? - 1,
                unit: unit.clone(),
                slots: e.at.clone(),
            });
            if now.iter().all(|d| *d == now[0]) {
                s.current = Some(value.to_string());
                s.current_text = with_unit(value, &unit);
            } else {
                s.current_text = by_key(&now, &|d| {
                    u32::from_str_radix(d, 16).map_or(d.into(), |v| with_unit(v, &unit))
                });
            }
            return Some(s);
        }
        Source::Tires => tires(map, address, nibbles),
        Source::Recipes => recipes(map, address, nibbles, year),
        Source::Values => {
            let spot = field?;
            let values = listed(spot.field);
            match &e.part {
                Some(abbreviation) => {
                    let parts = split(spot.field, &values)?;
                    let p = parts.iter().find(|p| {
                        p.abbreviation.as_ref() == Some(abbreviation)
                            || p.title.ends_with(abbreviation)
                    })?;
                    s.factory_text = factory(address, nibbles).and_then(|d| p.state_of(&d));
                    part_choices(spot, &parts, p)
                }
                None => plain_choices(spot, &values),
            }
        }
    };
    for c in &mut choices {
        if let [set] = c.sets.as_slice() {
            c.sets = everywhere(&set.digits);
        }
    }
    let matches = |c: &Choice| {
        c.sets
            .iter()
            .zip(&now)
            .all(|(want, have)| want.digits == *have)
    };
    let current = choices.iter().find(|c| matches(c)).map(|c| c.label.clone());
    let mixed = current.is_none();
    offer(&mut s, choices, current);
    if let (Some(on), Some(off)) = (&e.on, &e.off) {
        // The catalog says which of the map's words is on, so the control is a toggle.
        let mut pair = Vec::new();
        for (key, word) in [("on", on), ("off", off)] {
            let c = s
                .choices
                .iter()
                .find(|c| c.label.eq_ignore_ascii_case(word))?;
            pair.push(Choice {
                key: key.into(),
                label: capital(key),
                sets: c.sets.clone(),
            });
        }
        s.kind = Kind::Toggle;
        s.current = pair.iter().find(|c| matches(c)).map(|c| c.key.clone());
        s.choices = pair;
    }
    if s.kind == Kind::Toggle {
        for c in &mut s.choices {
            c.label = capital(&c.key);
        }
        s.factory_text = s
            .factory_text
            .and_then(|t| on_off(&t))
            .map(|on| if on { "On" } else { "Off" }.into());
    }
    if let Some(c) = s.choices.iter().find(|c| matches(c)) {
        s.current = Some(c.key.clone());
        s.current_text = c.label.clone();
    } else if mixed {
        s.current_text = match e.from {
            Source::Tires => u32::from_str_radix(&now[0], 16)
                .map(|mm| format!("{mm} mm around, not a size in the list"))
                .ok()?,
            _ if e.at.len() > 1 => by_key(&now, &|d| {
                s.choices
                    .iter()
                    .find(|c| c.sets.first().is_some_and(|x| x.digits == d))
                    .map_or(d.into(), |c| c.label.clone())
            }),
            _ => format!("{} (not a value the map lists)", now[0]),
        };
    }
    (s.choices.len() > 1).then_some(s)
}

/// The tire sizes of the map, one choice per value: the same circumference on two tires is the
/// same setting.
fn tires(map: &AsBuiltMap, address: &str, nibbles: &[u8]) -> Vec<Choice> {
    struct Tire {
        digits: String,
        sizes: Vec<String>,
        models: Vec<String>,
    }
    let mut by_value: BTreeMap<u32, Tire> = BTreeMap::new();
    for t in &map.tire_sizes {
        if t.change.address != address || t.change.nibbles != nibbles {
            continue;
        }
        let Some(digits) = t.change.value.clone().filter(|d| d.len() == nibbles.len()) else {
            continue;
        };
        let Ok(mm) = u32::from_str_radix(&digits, 16) else {
            continue;
        };
        let model = format!("{} {}", one_line(&t.manufacturer), one_line(&t.model));
        let entry = by_value.entry(mm).or_insert(Tire {
            digits,
            sizes: Vec::new(),
            models: Vec::new(),
        });
        for (list, word) in [
            (&mut entry.sizes, one_line(&t.size)),
            (&mut entry.models, model.replace('"', "").trim().to_string()),
        ] {
            if !word.is_empty() && !list.contains(&word) {
                list.push(word);
            }
        }
    }
    by_value
        .into_iter()
        .map(
            |(
                mm,
                Tire {
                    digits,
                    sizes,
                    models,
                },
            )| Choice {
                key: digits.clone(),
                label: format!("{} ({mm} mm): {}", sizes.join(", "), models.join(", ")),
                sets: vec![DigitSet {
                    address: address.into(),
                    nibbles: nibbles.to_vec(),
                    digits,
                }],
            },
        )
        .collect()
}

/// What the map's recipes write at this place, each value named by the recipes that use it.
fn recipes(map: &AsBuiltMap, address: &str, nibbles: &[u8], year: Option<u16>) -> Vec<Choice> {
    let mut by_value: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let applies = |r: &&Recipe| {
        r.status == Status::Current
            && r.years
                .is_none_or(|y| year.is_none_or(|year| y.contains(year)))
    };
    for r in map.recipes.iter().filter(applies) {
        for step in &r.steps {
            let c = &step.change;
            if let Some(v) = &c.value
                && c.address == address
                && c.nibbles == nibbles
            {
                let name = one_line(&r.name);
                let name = name
                    .split_once(" - ")
                    .map_or(name.as_str(), |(_, n)| n)
                    .trim_end_matches(" only")
                    .to_string();
                let names = by_value.entry(v.to_ascii_uppercase()).or_default();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    by_value
        .into_iter()
        .map(|(digits, names)| Choice {
            key: digits.clone(),
            label: names.join(", or "),
            sets: vec![DigitSet {
                address: address.into(),
                nibbles: nibbles.to_vec(),
                digits,
            }],
        })
        .collect()
}

/// The map's field names are the module's own identifiers; this makes them readable.
fn pretty(name: &str) -> String {
    let mut t = one_line(name).replace('_', " ");
    for (from, to) in [
        ("[person1]", ", key 1"),
        ("[person2]", ", key 2"),
        ("[person3]", ", key 3"),
        ("[person4]", ", key 4"),
        ("[vehicle]", ", no key"),
        ("FeatLst to BCM ", "Starting value: "),
        ("Initital Value", ""),
        ("Initial Value", ""),
        ("Init Value", ""),
        ("InitVal", ""),
        ("Feature Cfg ", ""),
        ("Feat Cfg ", ""),
        ("Slave Exists ", "Fitted: "),
        ("Avail Cfg", "module"),
        ("Avail cfg", "module"),
        ("Ckt", "circuit"),
        ("Circuit Cfg", "circuit"),
        ("Present Cfg", ""),
        ("Enable Cfg", ""),
        ("InCar", "in car"),
        ("LSoff", "load shed off"),
        ("OneTwo Stage", "one or two stage"),
        ("OneTwoStage", "one or two stage"),
    ] {
        t = t.replace(from, to);
    }
    // Notes on units and changes in the name are the reader's, and abbreviations are used only
    // to match the values.
    let mut out = String::new();
    let mut rest = t.as_str();
    while let Some(at) = rest.find('(') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find(')').map_or(rest.len(), |e| at + e + 1);
        let inside = rest[at + 1..end].trim_end_matches(')').trim();
        let lower = inside.to_ascii_lowercase();
        if !(is_abbreviation(inside)
            || lower.contains("to hex")
            || lower == "%"
            || lower.contains("speedometer calibration"))
        {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    let out = out.split("**").next().unwrap_or(&out);
    let words: Vec<&str> = out
        .split_whitespace()
        .filter(|w| !matches!(*w, "Cfg" | "cfg" | "Config" | "Cfg:"))
        .collect();
    let t = words.join(" ").replace(" ,", ",").replace("Cfg,", ",");
    let t = t.trim_matches([' ', ',', ':', '-']).to_string();
    if t.is_empty() {
        one_line(name)
    } else {
        capital(&t)
    }
}

fn capital(s: &str) -> String {
    let mut c = s.trim().chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Lowers the first letter unless the word is an abbreviation or a name in capitals.
fn lower_first(s: &str) -> String {
    let second_is_capital = s
        .chars()
        .nth(1)
        .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit());
    let mut c = s.chars();
    match c.next() {
        Some(f) if !second_is_capital => f.to_lowercase().chain(c).collect(),
        _ => s.to_string(),
    }
}

fn category(title: &str, module: &str) -> &'static str {
    if matches!(module, "RCM" | "ABS" | "PSCM" | "OCS") {
        return "Airbags, brakes and steering";
    }
    let t = title.to_ascii_lowercase();
    // Whose key a setting is for says nothing about what it does.
    let title = title
        .split(", key ")
        .next()
        .unwrap_or(title)
        .trim_end_matches(", no key");
    // Matched at the start of a word, with "AutoWipe" taken as two.
    let mut spaced = String::from(" ");
    for c in title.chars() {
        if c.is_uppercase() && spaced.ends_with(|p: char| p.is_lowercase()) || !c.is_alphanumeric()
        {
            spaced.push(' ');
        }
        if c.is_alphanumeric() {
            spaced.extend(c.to_lowercase());
        }
    }
    let has = |words: &[&str]| {
        words
            .iter()
            .any(|w| spaced.contains(&format!(" {w}")) || w.contains('/') && t.contains(w))
    };
    if has(&["tire", "tpms", "axle", "speedometer"]) {
        "Tires and speed"
    } else if t.starts_with("starting value") {
        "Starting values"
    } else if t.ends_with("module")
        || t.starts_with("fitted")
        || t.ends_with("circuit")
        || has(&["dtc"])
    {
        "What is fitted"
    } else if has(&[
        "remote start",
        "secure idle",
        "stop/start",
        "start stop",
        "startstop",
        "start/stop",
    ]) {
        "Starting and idling"
    } else if has(&["bms", "battery", "power point", "load shed", "sleep"]) {
        "Battery and power"
    } else if has(&[
        "wipe",
        "wash",
        "rain",
        "window",
        "global open",
        "global close",
        "mirror",
        "fold",
    ]) {
        "Windows, wipers and mirrors"
    } else if has(&[
        "lock", "alarm", "panic", "key", "rke", "fob", "horn", "door", "liftgate", "decklid",
        "pase", "tailgate",
    ]) {
        "Doors, keys and alarm"
    } else if has(&[
        "lamp", "light", "drl", "beam", "fog", "ambient", "dimming", "puddle", "turn", "led",
        "nli", "courtesy",
    ]) {
        "Lighting"
    } else {
        match module {
            "IPC" => "Cluster",
            "APIM" | "ACM" => "SYNC and radio",
            "FCIM" => "Climate",
            "PAM" => "Parking aid",
            "TRM" => "Trailer",
            "DDM" | "PDM" => "Windows, wipers and mirrors",
            _ => "Everything else",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_steer_brake_or_strand_is_known_by_its_names() {
        for name in [
            "ESCL Enable Cfg",
            "ESCL Factory Lock Cfg",
            "Slave Exists SCL (Steering Column Lock) Cfg",
        ] {
            assert!(safety_lock(name).unwrap().contains("column lock"), "{name}");
        }
        for (name, why) in [
            ("RSAS Present Cfg", "angle sensor"),
            ("ASAS Present Cfg", "angle sensor"),
            ("No SAS Present Cfg", "angle sensor"),
            ("Brake Control Allow", "steer or brake"),
            ("Steer Control Allow", "steer or brake"),
            ("Immobilizer Transceiver Type Cfg", "starting"),
        ] {
            assert!(safety_lock(name).unwrap().contains(why), "{name}");
        }
        for name in [
            "Collapsible Steering Column Present",
            "Descloud",
            "Speed Control Allow",
            "ASAS Cal MinDiff (deg)",
        ] {
            assert_eq!(safety_lock(name), None, "{name}");
        }
    }

    #[test]
    fn names_read_as_words() {
        for (from, to) in [
            (
                "Feature Cfg Auto Lamps Delay[person1] (seconds converted to hex)",
                "Auto Lamps Delay, key 1",
            ),
            ("Front Fog with High Beams Cfg", "Front Fog with High Beams"),
            ("AutoHighBeam Control (AHB)", "AutoHighBeam Control"),
            ("Slave Exists BMS Cfg", "Fitted: BMS"),
            ("Cfg", "Cfg"),
        ] {
            assert_eq!(pretty(from), to);
        }
    }

    #[test]
    fn the_catalog_parses_and_names_one_block_per_entry() {
        let catalog: Vec<Entry> = serde_json::from_str(CATALOG).unwrap();
        let mut keys = BTreeSet::new();
        for e in &catalog {
            assert!(keys.insert(&e.key), "{} twice", e.key);
            let blocks: BTreeSet<_> =
                e.at.iter()
                    .map(|(a, _)| crate::vehicle::line_place(a).map(|(m, d, _)| (m, d)))
                    .collect();
            assert_eq!(blocks.len(), 1, "{}", e.key);
            assert!(blocks.iter().all(Option::is_some), "{}", e.key);
            assert_eq!(e.on.is_some(), e.off.is_some(), "{}", e.key);
        }
    }

    #[test]
    fn cutting_respects_parentheses() {
        assert_eq!(cut("A (x, y), B", ','), ["A (x, y)", "B"]);
        assert_eq!(abbreviation("Autolamp Delay (AD)").as_deref(), Some("AD"));
        assert_eq!(abbreviation("Volts (at rest)"), None);
    }
}
