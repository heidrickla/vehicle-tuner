//! Lexers shared by the layout parsers: block addresses, masks, value lists and year ranges.

use std::sync::LazyLock;

use regex::Regex;

use crate::model::{ValueMeaning, YearRange};

/// A block address such as "726-01-01", or "7C4/7C6-01-01" for one block shared by two modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub prefixes: Vec<String>,
    /// The "01-01" part.
    pub block: String,
}

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9A-F]{3}(?:/[0-9A-F]{3})*)-([0-9]{2}-[0-9]{2})$").expect("address regex")
});

impl Address {
    pub fn parse(text: &str) -> Option<Address> {
        let caps = ADDRESS.captures(text.trim())?;
        Some(Address {
            prefixes: caps[1].split('/').map(str::to_string).collect(),
            block: caps[2].to_string(),
        })
    }

    pub fn full(&self, prefix: &str) -> String {
        format!("{prefix}-{}", self.block)
    }
}

static BLOCK_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9A-F]{3}(?:/[0-9A-F]{3})*-[0-9]{2}-xx$").expect("block range regex")
});

/// "754-03-xx": a heading for a run of blocks, with no field layout of its own.
pub fn is_block_range(text: &str) -> bool {
    BLOCK_RANGE.is_match(text.trim())
}

/// One nibble position of a mask as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nibble {
    /// `x`: left as it is.
    Keep,
    /// `*`: the field's variable part.
    Variable,
    /// `-`: not part of the block's editable data.
    Absent,
    /// A literal hex digit to write or that was observed.
    Literal(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub groups: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskKind {
    /// At least one `*`.
    Variable,
    /// Literal digits among `x`: a value for some positions.
    Partial,
    /// Literal digits only: a whole block value.
    Raw,
    /// Only `x` and `-`.
    Blank,
}

impl Mask {
    pub fn is_group(text: &str) -> bool {
        let t = text.trim();
        (1..=4).contains(&t.chars().count())
            && t.chars()
                .all(|c| matches!(c, 'x' | 'X' | '*' | '-') || c.is_ascii_hexdigit())
    }

    pub fn from_groups<S: AsRef<str>>(groups: &[S]) -> Mask {
        Mask {
            groups: groups
                .iter()
                .map(|g| g.as_ref().trim().to_string())
                .collect(),
        }
    }

    /// Splits "xxxx 0A7F xxxx" or "xxxx-0A1C-xxxx" into groups; None if any piece is not a group.
    pub fn parse_inline(text: &str) -> Option<Mask> {
        let groups: Vec<&str> = text
            .split(|c: char| c.is_whitespace() || c == '-')
            .filter(|g| !g.is_empty())
            .collect();
        if groups.is_empty() || groups.len() > 3 || !groups.iter().all(|g| Mask::is_group(g)) {
            return None;
        }
        Some(Mask::from_groups(&groups))
    }

    pub fn written(&self) -> String {
        self.groups.join(" ")
    }

    pub fn nibbles(&self) -> Vec<Nibble> {
        self.groups
            .iter()
            // BCM (BdyCM)-old row 58: "Change ABCD to the calculated value", so ABCD is a placeholder.
            .flat_map(|g| {
                let placeholder = g.eq_ignore_ascii_case("ABCD");
                g.chars().map(move |c| if placeholder { '*' } else { c })
            })
            .map(|c| match c {
                'x' | 'X' => Nibble::Keep,
                '*' => Nibble::Variable,
                '-' => Nibble::Absent,
                d => Nibble::Literal(d.to_ascii_uppercase()),
            })
            .collect()
    }

    pub fn kind(&self) -> MaskKind {
        let n = self.nibbles();
        let any = |f: fn(&Nibble) -> bool| n.iter().any(f);
        if any(|x| matches!(x, Nibble::Variable)) {
            MaskKind::Variable
        } else if any(|x| matches!(x, Nibble::Literal(_))) {
            if any(|x| matches!(x, Nibble::Keep)) {
                MaskKind::Partial
            } else {
                MaskKind::Raw
            }
        } else {
            MaskKind::Blank
        }
    }

    fn positions(&self, pick: impl Fn(&Nibble) -> bool) -> Vec<u8> {
        self.nibbles()
            .iter()
            .enumerate()
            .filter(|(_, n)| pick(n))
            .map(|(i, _)| i as u8)
            .collect()
    }

    pub fn variable_positions(&self) -> Vec<u8> {
        self.positions(|n| matches!(n, Nibble::Variable))
    }

    pub fn literal_positions(&self) -> Vec<u8> {
        self.positions(|n| matches!(n, Nibble::Literal(_)))
    }

    /// Every position that holds data, for blank masks that name a whole block.
    pub fn data_positions(&self) -> Vec<u8> {
        self.positions(|n| !matches!(n, Nibble::Absent))
    }

    /// Positions written by a change: everything not `x` or `-`.
    pub fn written_positions(&self) -> Vec<u8> {
        self.positions(|n| matches!(n, Nibble::Variable | Nibble::Literal(_)))
    }

    /// The literal digits in nibble order.
    pub fn literal_digits(&self) -> String {
        self.nibbles()
            .iter()
            .filter_map(|n| match n {
                Nibble::Literal(d) => Some(*d),
                _ => None,
            })
            .collect()
    }

    /// The same mask with literal digits replaced by `*`, the shape of an observed field.
    pub fn as_field_shape(&self) -> String {
        self.groups
            .iter()
            .map(|g| {
                g.chars()
                    .map(|c| if c.is_ascii_hexdigit() { '*' } else { c })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

static VALUE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[,;\n])\s*([0-9A-F]{1,4}(?:\s*-\s*[0-9A-F]{1,4})?)\s*(=|-[A-Z])")
        .expect("key regex")
});

fn key_fits(key: &str, width: usize) -> bool {
    key.split('-').all(|side| side.trim().len() <= width)
}

/// How a value list may separate a key from its meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Separator {
    /// "0=Disabled" only.
    Equals,
    /// Also "6-RF disable", a typing slip the value rows carry; never used for name cells,
    /// where "A-Pillar" is prose.
    EqualsOrDash,
}

/// Parses "0=Disabled, 1=Enabled" when every key fits a field `width` nibbles wide.
/// Returns None unless the text starts with a key, so prose stays prose.
pub fn parse_value_list(text: &str, width: usize, sep: Separator) -> Option<Vec<ValueMeaning>> {
    let text = text.trim();
    let keys: Vec<(usize, usize, String)> = VALUE_KEY
        .captures_iter(text)
        .filter_map(|c| {
            let whole = c.get(0)?;
            let key = c.get(1)?.as_str().replace(' ', "");
            let mark = c.get(2)?;
            let dash = mark.as_str().starts_with('-');
            if dash && sep == Separator::Equals {
                return None;
            }
            // A dash separator consumed the meaning's first letter; give it back.
            let end = if dash { mark.start() + 1 } else { whole.end() };
            key_fits(&key, width).then_some((whole.start(), end, key))
        })
        .collect();
    let first = keys.first()?;
    if first.0 != 0 {
        return None;
    }
    let mut out = Vec::new();
    for (i, (_, end, key)) in keys.iter().enumerate() {
        let stop = keys.get(i + 1).map_or(text.len(), |next| next.0);
        let meaning = text[*end..stop].trim().trim_end_matches([',', ';']).trim();
        out.push(ValueMeaning {
            value: key.clone(),
            meaning: meaning.to_string(),
            row: None,
        });
    }
    Some(out)
}

/// Splits "Tire Size: 0=Reserved, 1=17/18" into a name and its values.
/// A cell that is only a value list gives no name.
pub fn split_name_values(text: &str, width: usize) -> (Option<String>, Vec<ValueMeaning>) {
    if let Some(values) = parse_value_list(text, width, Separator::Equals) {
        return (None, values);
    }
    for (i, _) in text.match_indices(':') {
        if let Some(values) = parse_value_list(&text[i + 1..], width, Separator::Equals) {
            let name = text[..i].trim();
            let name = (!name.is_empty()).then(|| name.to_string());
            return (name, values);
        }
    }
    (Some(text.trim().to_string()), Vec::new())
}

/// A bare code cell such as "0E" or "0014", the left half of a code and meaning pair.
pub fn is_code(text: &str, width: usize) -> bool {
    let t = text.trim();
    !t.is_empty()
        && t.len() <= width
        && t.chars()
            .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
}

static YEAR_SPAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(20\d\d)\s*-\s*(20\d\d|\d\d|present)s?\b").expect("year span regex")
});
static YEAR_ONLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((20\d\d)s?(?: F150s)? only\)").expect("year only regex"));
static YEAR_PLUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(20\d\d)\+").expect("year plus regex"));

/// The model years a recipe or step names: "(2015-2017s)", "(2017-present)", "(2015 F150s only)".
pub fn years_in(text: &str) -> Option<YearRange> {
    if let Some(c) = YEAR_SPAN.captures(text) {
        let from: u16 = c[1].parse().ok()?;
        let to = match &c[2] {
            "present" => None,
            two if two.len() == 2 => Some(2000 + two.parse::<u16>().ok()?),
            four => Some(four.parse().ok()?),
        };
        return Some(YearRange { from, to });
    }
    if let Some(c) = YEAR_ONLY.captures(text) {
        let y: u16 = c[1].parse().ok()?;
        return Some(YearRange {
            from: y,
            to: Some(y),
        });
    }
    if let Some(c) = YEAR_PLUS.captures(text) {
        return Some(YearRange {
            from: c[1].parse().ok()?,
            to: None,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abcd_is_a_placeholder_not_a_value() {
        let m = Mask::from_groups(&["xxxx", "ABCD", "xxxx"]);
        assert_eq!(m.kind(), MaskKind::Variable);
        assert_eq!(m.variable_positions(), vec![4, 5, 6, 7]);
        let real = Mask::from_groups(&["xxxx", "0A7F", "xxxx"]);
        assert_eq!(real.kind(), MaskKind::Partial);
    }

    #[test]
    fn value_list_respects_width() {
        let v = parse_value_list("0=Disabled, 1=Enabled, 2=Inop", 1, Separator::Equals).unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[2].value, "2");
        assert_eq!(v[2].meaning, "Inop");
        assert!(parse_value_list("ACC=adaptive cruise control", 1, Separator::Equals).is_none());
        assert!(parse_value_list("HEX=DECx1+100=Value (cm)", 4, Separator::Equals).is_none());
        assert!(parse_value_list("0-7=Not Used", 1, Separator::Equals).is_some());
    }

    #[test]
    fn commas_inside_a_meaning_stay() {
        let v = parse_value_list(
            "0=DSP Disabled, AAM Disabled, SDARS Disabled",
            1,
            Separator::Equals,
        )
        .unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].meaning, "DSP Disabled, AAM Disabled, SDARS Disabled");
    }

    #[test]
    fn dash_slip_only_where_allowed() {
        assert!(parse_value_list("6-RF disable, AT reserved", 1, Separator::Equals).is_none());
        let v = parse_value_list("6-RF disable, AT reserved", 1, Separator::EqualsOrDash).unwrap();
        assert_eq!(v[0].value, "6");
        assert_eq!(v[0].meaning, "RF disable, AT reserved");
        let r = parse_value_list("0-7=Not Used", 1, Separator::EqualsOrDash).unwrap();
        assert_eq!(r[0].value, "0-7");
    }

    #[test]
    fn years() {
        assert_eq!(
            years_in("Hill Descent Control enabled (2015-2017s)"),
            Some(YearRange {
                from: 2015,
                to: Some(2017)
            })
        );
        assert_eq!(
            years_in("Auto Relock enable (2017-present)"),
            Some(YearRange {
                from: 2017,
                to: None
            })
        );
        assert_eq!(
            years_in("Enables stereo (2015 F150s only)"),
            Some(YearRange {
                from: 2015,
                to: Some(2015)
            })
        );
        assert_eq!(years_in("(absent in some 2018 F150s)"), None);
    }

    #[test]
    fn shared_address() {
        let a = Address::parse("7C4/7C6-01-01").unwrap();
        assert_eq!(a.prefixes, vec!["7C4", "7C6"]);
        assert_eq!(a.full("7C6"), "7C6-01-01");
        assert!(Address::parse("726-12-01 xxxx 0A7F xxxx").is_none());
    }
}
