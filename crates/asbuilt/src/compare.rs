//! Whether two sheets' meanings for the same value disagree. The sheets reword freely
//! ("absent" and "Not Present", "RSEM" and "Rear Seat Entertainment"), so meanings are
//! compared as three parts: state words in order, numbers, and the remaining words.
//! They disagree when the state words differ in order, or when each side holds a state,
//! number or word the other lacks; one side adding detail is not a disagreement.

/// The polarity a state word asserts. The sheets use "enabled", "present", "with" and "yes"
/// for the same claim, so only the polarity is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Positive,
    Negative,
}

const POSITIVE: &[&str] = &[
    "enabled",
    "enable",
    "on",
    "true",
    "yes",
    "active",
    "allow",
    "allowed",
    "present",
    "with",
    "available",
    "configured",
    "equipped",
];
const NEGATIVE: &[&str] = &[
    "disabled",
    "disable",
    "off",
    "false",
    "no",
    "inactive",
    "inhibit",
    "inhibited",
    "absent",
    "without",
    "none",
    "unavailable",
];

impl State {
    /// A state word, or an abbreviation of one at least four letters long ("inhib", "avail").
    fn of(word: &str) -> Option<State> {
        let hit = |list: &[&str]| {
            list.iter()
                .any(|w| *w == word || (word.len() >= 4 && w.starts_with(word)))
        };
        if hit(POSITIVE) {
            Some(State::Positive)
        } else if hit(NEGATIVE) {
            Some(State::Negative)
        } else {
            None
        }
    }

    fn negated(self) -> State {
        match self {
            State::Positive => State::Negative,
            State::Negative => State::Positive,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct Parts {
    states: Vec<State>,
    numbers: Vec<String>,
    words: Vec<String>,
}

/// Lowercase words, with letter and digit runs split ("20mins" is "20" and "mins").
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let text = text
        .to_lowercase()
        .replace("don't", "do not")
        .replace("dont", "do not");
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        let mut current = String::new();
        for ch in raw.chars() {
            let boundary = current
                .chars()
                .last()
                .is_some_and(|last| last.is_ascii_digit() != ch.is_ascii_digit());
            if boundary {
                out.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

const STOP_WORDS: &[&str] = &["the", "a", "an", "and", "or", "of", "to", "is", "in", "w"];

fn stem(word: &str) -> String {
    let w = word.strip_suffix("ed").unwrap_or(word);
    let w = w.strip_suffix('e').unwrap_or(w);
    w.strip_suffix('s').unwrap_or(w).to_string()
}

fn parts(text: &str) -> Parts {
    let all = words(text);
    let mut p = Parts::default();
    let mut i = 0;
    while i < all.len() {
        let w = all[i].as_str();
        let next_state = all.get(i + 1).and_then(|n| State::of(n));
        if matches!(w, "not" | "non")
            && let Some(s) = next_state
        {
            p.states.push(s.negated());
            i += 2;
            continue;
        }
        if let Some(s) = State::of(w) {
            p.states.push(s);
        } else if w.chars().all(|c| c.is_ascii_digit()) {
            p.numbers.push(w.trim_start_matches('0').to_string());
        } else if !STOP_WORDS.contains(&w) {
            p.words.push(stem(w));
        }
        i += 1;
    }
    p
}

fn word_match(a: &str, b: &str) -> bool {
    a == b || (a.len() >= 3 && b.len() >= 3 && (a.starts_with(b) || b.starts_with(a)))
}

/// Words of `a` that `b` neither contains nor abbreviates, nor that abbreviate a run in `b`.
fn unmatched<'a>(a: &'a [String], b: &[String]) -> Vec<&'a String> {
    a.iter()
        .filter(|x| !b.iter().any(|y| word_match(x, y)) && !abbreviates(x, b))
        .collect()
}

/// "rsem" abbreviates "rear seat entertainment ...": its letters start a run's initials.
fn abbreviates(word: &str, others: &[String]) -> bool {
    if word.len() < 2 {
        return false;
    }
    (0..others.len()).any(|start| {
        let initials: String = others[start..]
            .iter()
            .filter_map(|w| w.chars().next())
            .take(word.len())
            .collect();
        initials.len() >= 2 && (word.starts_with(&initials) || initials.starts_with(word))
    })
}

fn is_subsequence(short: &[State], long: &[State]) -> bool {
    let mut it = long.iter();
    short.iter().all(|s| it.any(|l| l == s))
}

/// Whether `a` holds a state, number or word that `b` lacks.
fn has_extra(a: &Parts, b: &Parts) -> bool {
    a.states.iter().any(|s| !b.states.contains(s))
        || a.numbers.iter().any(|n| !b.numbers.contains(n))
        || !unmatched(&a.words, &b.words).is_empty()
}

/// "Reserved" or "Not Used": the sheet had no meaning for the value, so a newer meaning
/// fills a gap instead of contradicting it.
fn is_placeholder(text: &str) -> bool {
    const PLACEHOLDERS: &[&str] = &[
        "reserved",
        "unknown",
        "not used",
        "not defined",
        "n/a",
        "na",
        "blank",
        "spare",
        "none",
        "unused",
    ];
    let t = text
        .trim()
        .trim_end_matches(['.', '*'])
        .trim()
        .to_lowercase();
    PLACEHOLDERS.contains(&t.as_str())
}

pub fn meanings_disagree(a: &str, b: &str) -> bool {
    if is_placeholder(a) || is_placeholder(b) {
        return false;
    }
    let pa = parts(a);
    let pb = parts(b);
    let reordered =
        !is_subsequence(&pa.states, &pb.states) && !is_subsequence(&pb.states, &pa.states);
    reordered || (has_extra(&pa, &pb) && has_extra(&pb, &pa))
}

#[cfg(test)]
mod tests {
    use super::meanings_disagree;

    #[test]
    fn rewording_is_not_a_conflict() {
        assert!(!meanings_disagree(
            "FT absent & CS : North American & ANC absent & USB absent",
            "FT Not Present, CS: North American, ANC Not Present, USB Not Present"
        ));
        assert!(!meanings_disagree(
            "DSP Enabled, AAM Disabled, SDARS Disabled, RSEM Enabled",
            "DSP Enabled, AAM Disabled, SDARS Disabled, Rear Seat Entertainment Enabled"
        ));
        assert!(!meanings_disagree(
            "RDD inhib, LFD norm, RFP norm, LFP norm",
            "RDD Inhibit, LFD Normal, RFP Normal, LFP Normal"
        ));
        assert!(!meanings_disagree(
            "CC don't check for open & AAM absent",
            "CC Do Not Check for Open, AAM Not Present"
        ));
        assert!(!meanings_disagree(
            "EP On, EPT 20mins, CM APIM (NA Market CGEA 1.2), MC Disabled, SWC SWMT",
            "EP On, EPT 20 minutes, CM APIM (NA Market CGEA 1.2), MC Disabled, SWC SWMT - C1MCA and CGEA 1.3"
        ));
    }

    #[test]
    fn different_claims_conflict() {
        assert!(meanings_disagree("enabled", "Build"));
        assert!(meanings_disagree("8Channel", "4 Channel"));
        assert!(meanings_disagree("enable", "Inhibit"));
        assert!(meanings_disagree("US40", "US47"));
        assert!(!meanings_disagree(
            "Reserved",
            "Climate Domain On (Automatic)"
        ));
    }
}
