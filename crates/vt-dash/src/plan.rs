//! A planned write: the block as it is, the block as it would be, and what the page shows before
//! asking. The server works the bytes out; the page only names a setting and a choice.

use crate::settings::{DigitSet, Setting, digits_at, put_digits};
use crate::store::{Change, Status};
use crate::vehicle::Merged;
use serde::Serialize;
use std::collections::BTreeSet;
use vt_link::guard::proven_write;
use vt_link::replay::{from_hex, to_hex};
use vt_probe::probe::as_built_lines;

#[derive(Debug, Clone)]
pub struct Plan {
    pub id: String,
    pub at: String,
    pub vehicle: String,
    pub setting: String,
    pub title: String,
    pub module: String,
    pub request: u16,
    pub did: u16,
    pub old_label: String,
    pub new_label: String,
    pub old_data: Vec<u8>,
    pub new_data: Vec<u8>,
    pub old_digits: Vec<DigitSet>,
    pub restores: Option<String>,
    pub notes: Vec<String>,
}

/// One as-built line before and after.
#[derive(Debug, Serialize)]
pub struct LineChange {
    pub before: String,
    pub after: String,
}

/// The modules a mistake in which could hurt someone (decision 6).
const NEED_CARE: &[(u16, &str)] = &[
    (0x737, "airbags"),
    (0x751, "airbags"),
    (0x760, "brakes"),
    (0x730, "steering"),
];

/// Why a restore of a whole block may not go to a real vehicle.
pub const OUTSIDE_PROOF: &str = "The block now differs in settings this tool has not proven it can write, so it will not put the whole block back. Another tool may have changed them.";

impl Plan {
    /// Whether a real vehicle may be sent this: the block is proven and only its proven bytes change.
    pub fn proven(&self) -> bool {
        proven_write(&self.vehicle, self.request, self.did)
            .is_some_and(|w| w.covers(&self.old_data, &self.new_data))
    }

    pub fn change_to(
        id: String,
        at: String,
        vehicle: &str,
        s: &Setting,
        key: &str,
        m: &Merged,
    ) -> Result<Plan, String> {
        if !s.writable {
            return Err(s
                .reason
                .clone()
                .unwrap_or_else(|| format!("{} cannot be changed.", s.title)));
        }
        let (new_label, sets) = s.resolve(key)?;
        let (request, did) = s
            .block()
            .ok_or_else(|| format!("{} is not held in one place", s.title))?;
        let old_data = m
            .block(request, did)
            .cloned()
            .ok_or_else(|| format!("{} has not been read", s.title))?;
        let new_data = put_digits(&old_data, &sets)?;
        if new_data == old_data {
            return Err(format!("{} is already {new_label}.", s.title));
        }
        let old_digits = sets
            .iter()
            .map(|d| {
                Some(DigitSet {
                    digits: digits_at(m, &d.address, &d.nibbles)?,
                    ..d.clone()
                })
            })
            .collect::<Option<_>>()
            .ok_or_else(|| format!("{} has not been read", s.title))?;
        Ok(Plan {
            id,
            at,
            vehicle: vehicle.to_string(),
            setting: s.id.clone(),
            title: s.title.clone(),
            module: s.module.clone(),
            request,
            did,
            old_label: s.current_text.clone(),
            new_label,
            old_data,
            new_data,
            old_digits,
            restores: None,
            notes: s.note.iter().cloned().chain(care(request)).collect(),
        })
    }

    /// Puts back what a change replaced: only its own digits when it was written as asked, the
    /// whole block when the write left something nobody chose. Either way what the change left must
    /// still be there, or a later change would be lost with it. A restore that itself went wrong is
    /// put right by writing what it was to write.
    pub fn restore(
        id: String,
        at: String,
        vehicle: &str,
        c: &Change,
        m: &Merged,
    ) -> Result<Plan, String> {
        if c.restores.is_some() && c.status == Status::Verified {
            return Err("This one put an original back; there is nothing to restore.".into());
        }
        let now = m
            .block(c.request, c.did)
            .cloned()
            .ok_or("the block has not been read")?;
        let block = |hex: &str| from_hex(hex).ok_or("the saved block is not readable");
        let mut notes: Vec<String> = care(c.request).into_iter().collect();
        let new_data = match c.status {
            Status::Verified => {
                let written = block(&c.new_data)?;
                if put_digits(&written, &c.old_digits)? == written {
                    return Err("The original value was never replaced.".into());
                }
                let left = put_digits(&now, &c.old_digits)?;
                if left != now && !same_digits(&now, &written, &c.old_digits)? {
                    return Err(CHANGED_SINCE.into());
                }
                left
            }
            Status::Mismatch => {
                if c.read_back.as_deref() != Some(to_hex(&now).as_str()) {
                    return Err(CHANGED_SINCE.into());
                }
                notes.push(format!(
                    "This puts back all {} bytes of the block as saved, with every setting in it.",
                    now.len()
                ));
                block(if c.restores.is_some() {
                    &c.new_data
                } else {
                    &c.old_data
                })?
            }
            Status::Unchanged => return Err("The original value was never replaced.".into()),
            Status::Unknown | Status::Writing => {
                return Err(
                    "Connect again first: it is not known yet what the module holds.".into(),
                );
            }
        };
        if new_data == now {
            return Err("The original value is already in place.".into());
        }
        Ok(Plan {
            id,
            at,
            vehicle: vehicle.to_string(),
            setting: c.setting.clone(),
            title: c.title.clone(),
            module: c.module.clone(),
            request: c.request,
            did: c.did,
            old_label: if c.status == Status::Mismatch {
                "a value nobody chose".into()
            } else {
                c.new_label.clone()
            },
            new_label: if c.restores.is_some() {
                c.new_label.clone()
            } else {
                c.old_label.clone()
            },
            old_digits: c
                .old_digits
                .iter()
                .filter_map(|d| {
                    Some(DigitSet {
                        digits: digits_at(m, &d.address, &d.nibbles)?,
                        ..d.clone()
                    })
                })
                .collect(),
            old_data: now,
            new_data,
            restores: Some(c.id.clone()),
            notes,
        })
    }

    /// The as-built lines that change, checksums included, as FORScan writes them.
    pub fn lines(&self) -> Vec<LineChange> {
        let block = self.did - 0xDE00 + 1;
        as_built_lines(self.request, block, &self.old_data)
            .into_iter()
            .zip(as_built_lines(self.request, block, &self.new_data))
            .filter(|(a, b)| a != b)
            .map(|(before, after)| LineChange { before, after })
            .collect()
    }

    /// The record of this write as it is about to go out.
    pub fn change(&self) -> Change {
        Change {
            id: self.id.clone(),
            at: self.at.clone(),
            setting: self.setting.clone(),
            title: self.title.clone(),
            module: self.module.clone(),
            request: self.request,
            did: self.did,
            old_label: self.old_label.clone(),
            new_label: self.new_label.clone(),
            old_data: to_hex(&self.old_data),
            new_data: to_hex(&self.new_data),
            read_back: None,
            status: Status::Writing,
            detail: String::new(),
            old_digits: self.old_digits.clone(),
            backup: None,
            restores: self.restores.clone(),
            restored_by: None,
        }
    }

    /// How many bytes of the block differ.
    pub fn bytes_changed(&self) -> usize {
        let changed: BTreeSet<usize> = self
            .old_data
            .iter()
            .zip(&self.new_data)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        changed.len()
    }
}

const CHANGED_SINCE: &str = "This has been changed again since. Restore the later change first, or choose the value under Settings.";

/// Whether two blocks agree in the digits given.
fn same_digits(a: &[u8], b: &[u8], places: &[DigitSet]) -> Result<bool, String> {
    let blank: Vec<DigitSet> = places
        .iter()
        .map(|d| DigitSet {
            digits: "0".repeat(d.nibbles.len()),
            ..d.clone()
        })
        .collect();
    // Equal but for those digits once they are blanked; so compare what blanking takes away.
    let taken = |x: &[u8]| -> Result<Vec<u8>, String> {
        Ok(x.iter()
            .zip(put_digits(x, &blank)?)
            .map(|(x, y)| x ^ y)
            .collect())
    };
    Ok(taken(a)? == taken(b)?)
}

fn care(request: u16) -> Option<String> {
    NEED_CARE
        .iter()
        .find(|(r, _)| *r == request)
        .map(|(_, what)| {
            format!("This module runs the {what}. Change it only if you are sure what it does.")
        })
}
