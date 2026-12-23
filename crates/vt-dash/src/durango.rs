//! The Dodge's settings, read from `docs/map/durango/settings.md`. No byte of them has been found
//! yet, so each shows its options and why it can be neither read nor changed here.

use crate::settings::{Choice, Kind, Setting, on_off};

const LIST: &str = include_str!("../../../docs/map/durango/settings.md");

const BAMBI: &str = "Fog lamp dropout with high beams";

/// The settings shown first, by their names in the list.
const FEATURED: &[&str] = &[
    "Program Tire Size",
    "Auto stop/start",
    BAMBI,
    "DRL dropout with turn signal",
    "DRL configuration and lamp location",
    "Tilt Side Mirrors in Reverse",
    "ParkSense",
    "Rear ParkSense Braking Assist",
    "Remote start present",
    "Windows down from the fob (Global Down)",
    "Headlight Off Delay",
    "Auto Unlock On Exit",
];

const NOT_MAPPED: &str = "Where the vehicle keeps this has not been found yet, so the tool can neither read it nor change it.";
const ON_SCREEN: &str = "Change this on the vehicle's own screen, under Settings. The tool does not know yet where the vehicle keeps it, so it cannot show the value.";
const NO_SETTING: &str = "No setting for this has been found on this vehicle.";
const PROCEDURE: &str = "This is a procedure the vehicle runs, not a value to set, and the tool does not run procedures.";

pub fn settings() -> Vec<Setting> {
    parse(LIST)
}

/// Section 2 holds tables of setting, what it does and options under a heading per category;
/// section 3 holds one table of group, setting and options.
fn parse(text: &str) -> Vec<Setting> {
    let mut section = 0;
    let mut category = String::new();
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            section = h
                .split('.')
                .next()
                .and_then(|n| n.trim().parse().ok())
                .unwrap_or(0);
        } else if let Some(h) = line.strip_prefix("### ") {
            category = h.trim().to_string();
        }
        let Some(cells) = row(line) else { continue };
        let [a, b, c] = cells.as_slice() else {
            continue;
        };
        if a == "Setting" || a == "Group" || a.starts_with("---") {
            continue;
        }
        match section {
            2 => out.push(setting(a, b, c, &category, false)),
            3 => out.push(setting(
                b,
                &format!("In the {a} menu on the vehicle's screen."),
                c,
                a,
                true,
            )),
            _ => {}
        }
    }
    out
}

fn row(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(|c| c.trim().to_string()).collect())
}

fn setting(title: &str, does: &str, options: &str, category: &str, on_screen: bool) -> Setting {
    let (options, note) = split_note(options);
    let labels = choices(&options);
    let toggle = labels.len() == 2
        && labels.iter().any(|l| on_off(l) == Some(true))
        && labels.iter().any(|l| on_off(l) == Some(false));
    let choices = labels
        .iter()
        .map(|l| Choice {
            key: match (toggle, on_off(l)) {
                (true, Some(true)) => "on".into(),
                (true, _) => "off".into(),
                (false, _) => l.to_ascii_lowercase(),
            },
            label: l.clone(),
            sets: Vec::new(),
        })
        .collect();
    let reason = match options.as_str() {
        "not available" => NO_SETTING,
        o if o.starts_with("procedure") => PROCEDURE,
        _ if on_screen => ON_SCREEN,
        _ => NOT_MAPPED,
    };
    let id: String = format!("{category} {title}")
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Setting {
        id,
        title: title.to_string(),
        description: if title == BAMBI {
            format!("{does} Keeping them on is what people call Bambi mode.")
        } else {
            does.to_string()
        },
        category: category.to_string(),
        module: if on_screen {
            "Uconnect screen"
        } else {
            "Not mapped"
        }
        .into(),
        module_id: String::new(),
        place: "docs/map/durango/settings.md".into(),
        kind: match labels.len() {
            _ if toggle => Kind::Toggle,
            0 | 1 => Kind::Info,
            _ => Kind::Select,
        },
        choices,
        number: None,
        current: None,
        current_text: match reason {
            NO_SETTING => "Not available".into(),
            PROCEDURE => "Not a value".into(),
            _ => "Not known".into(),
        },
        factory_text: None,
        changed: false,
        featured: FEATURED.iter().position(|f| *f == title),
        writable: false,
        open: false,
        untried: false,
        reason: Some(reason.into()),
        note: match (note, labels.is_empty() && reason == NOT_MAPPED) {
            (Some(n), _) => Some(n),
            (None, true) => Some(format!("Options: {options}")),
            (None, false) => None,
        },
        read_at: None,
    }
}

/// A closing remark in parentheses, such as "(needs the rain sensor at the mirror)", is about the
/// setting and not one of its options.
fn split_note(options: &str) -> (String, Option<String>) {
    const REMARKS: &[&str] = &[
        "needs",
        "fitted",
        "not fitted",
        "not seen",
        "no blind-spot",
        "only where",
        "the test vehicle",
        "\"global",
        "also turn",
    ];
    if let Some(at) = options.rfind(" (")
        && let Some(inside) = options[at + 2..].strip_suffix(')')
        && REMARKS
            .iter()
            .any(|r| inside.to_ascii_lowercase().starts_with(r))
    {
        let mut c = inside.chars();
        let note = c
            .next()
            .map(|f| f.to_uppercase().chain(c).collect::<String>() + ".");
        return (options[..at].trim().to_string(), note);
    }
    (options.trim().to_string(), None)
}

/// The options when they are a plain list, as "Off / Lights / Lights & Chime" is.
fn choices(options: &str) -> Vec<String> {
    let options = options.strip_suffix(" each").unwrap_or(options);
    if options.contains([';', ':']) || options.contains(". ") {
        return Vec::new();
    }
    let parts: Vec<String> = options.split(" / ").map(|p| p.trim().to_string()).collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || p.len() > 60) {
        return Vec::new();
    }
    // "0 / 30 / 60 / 90 sec" gives the unit once.
    match parts.last().and_then(|l| l.split_once(' ')) {
        Some((n, unit))
            if n.parse::<u32>().is_ok()
                && parts[..parts.len() - 1]
                    .iter()
                    .all(|p| p.parse::<u32>().is_ok()) =>
        {
            parts
                .iter()
                .map(|p| format!("{} {unit}", p.split(' ').next().unwrap_or(p)))
                .collect()
        }
        _ => parts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(all: &[Setting], title: &str) -> Setting {
        all.iter().find(|s| s.title == title).cloned().unwrap()
    }

    #[test]
    fn every_row_of_the_list_becomes_a_read_only_setting() {
        let all = settings();
        let rows = |section: &str| {
            LIST.split(section)
                .nth(1)
                .unwrap()
                .split("\n## ")
                .next()
                .unwrap()
                .lines()
                .filter(|l| {
                    l.starts_with('|')
                        && !l.starts_with("|---")
                        && !l.starts_with("| Setting ")
                        && !l.starts_with("| Group ")
                })
                .count()
        };
        assert_eq!(all.len(), rows("\n## 2.") + rows("\n## 3."));
        assert!(all.len() > 60);
        assert!(all.iter().all(|s| !s.writable && s.reason.is_some()));
        let ids: std::collections::BTreeSet<&str> = all.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), all.len(), "ids are unique");
        for f in FEATURED {
            assert!(all.iter().any(|s| s.title == *f), "{f} is not in the list");
        }
    }

    #[test]
    fn options_pick_the_control() {
        let all = settings();
        let fog = find(&all, "Fog lamp dropout with high beams");
        assert_eq!(fog.kind, Kind::Toggle);
        assert_eq!(fog.choices[1].label, "No (fogs stay on)");
        let delay = find(&all, "Headlight Off Delay");
        assert_eq!(delay.kind, Kind::Select);
        assert_eq!(delay.choices[0].label, "0 sec");
        assert_eq!(delay.reason.as_deref(), Some(ON_SCREEN));
        let rain = find(&all, "Rain sensor present");
        assert_eq!(rain.kind, Kind::Toggle);
        assert_eq!(
            rain.note.as_deref(),
            Some("Needs the rain sensor at the mirror.")
        );
        let stop = find(&all, "Auto stop/start");
        assert_eq!(
            (stop.kind, stop.reason.as_deref()),
            (Kind::Info, Some(NO_SETTING))
        );
        assert_eq!(
            find(&all, "ABS initialization").reason.as_deref(),
            Some(PROCEDURE)
        );
    }
}
