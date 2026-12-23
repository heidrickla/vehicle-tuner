//! What the dashboard keeps: the voltage history, a backup of every block before it is written,
//! and a record of every change. A real vehicle's go to the state folder; a simulated one's stay
//! in memory.

use crate::settings::DigitSet;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Recorded before the write goes out; still so after a crash.
    Writing,
    /// Read back as written.
    Verified,
    /// The module still holds the old value.
    Unchanged,
    /// The module holds something else.
    Mismatch,
    /// The connection was lost, so what the module holds is not known. Settled on the next
    /// connection.
    Unknown,
}

/// One write, from its first record to its last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: String,
    pub at: String,
    pub setting: String,
    pub title: String,
    pub module: String,
    pub request: u16,
    pub did: u16,
    pub old_label: String,
    pub new_label: String,
    /// The whole block before and after, as hex.
    pub old_data: String,
    pub new_data: String,
    /// What the block held when it was read back.
    pub read_back: Option<String>,
    pub status: Status,
    pub detail: String,
    /// The digits that put the old value back without touching the rest of the block.
    pub old_digits: Vec<DigitSet>,
    pub backup: Option<String>,
    /// The change this one takes back.
    pub restores: Option<String>,
    /// The change that took this one back.
    #[serde(default)]
    pub restored_by: Option<String>,
}

/// A battery voltage and when it was read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Volts {
    pub at: String,
    pub volts: f64,
    /// Whether the engine was running, where it is known.
    #[serde(default)]
    pub running: Option<bool>,
}

/// The last live readings, so the gauges have something to show when nothing is connected.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LastLive {
    pub at: String,
    pub values: Vec<(u8, f64)>,
}

pub struct Store {
    dir: Option<PathBuf>,
    changes: Mutex<Vec<Change>>,
    volts: Mutex<Vec<Volts>>,
    last: Mutex<Option<LastLive>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    pub fn in_memory() -> Store {
        Store {
            dir: None,
            changes: Mutex::default(),
            volts: Mutex::default(),
            last: Mutex::default(),
        }
    }

    /// Opens a vehicle's folder. A folder not there yet is made at the first thing kept.
    pub fn open(dir: &Path) -> Result<Store, String> {
        for file in ["changes.jsonl", "voltage.jsonl"] {
            mend(&dir.join(file))?;
        }
        let mut changes: Vec<Change> = Vec::new();
        for c in read_lines::<Change>(&dir.join("changes.jsonl"))? {
            match changes.iter_mut().find(|k| k.id == c.id) {
                Some(k) => *k = c,
                None => changes.push(c),
            }
        }
        for c in changes.iter_mut().filter(|c| c.status == Status::Writing) {
            c.status = Status::Unknown;
            c.detail = "The dashboard stopped during this write.".into();
        }
        let last = std::fs::read_to_string(dir.join("last-live.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        Ok(Store {
            volts: Mutex::new(read_lines(&dir.join("voltage.jsonl"))?),
            changes: Mutex::new(changes),
            last: Mutex::new(last),
            dir: Some(dir.to_path_buf()),
        })
    }

    pub fn changes(&self) -> Vec<Change> {
        lock(&self.changes).clone()
    }

    pub fn change(&self, id: &str) -> Option<Change> {
        lock(&self.changes).iter().find(|c| c.id == id).cloned()
    }

    pub fn volts(&self) -> Vec<Volts> {
        lock(&self.volts).clone()
    }

    pub fn last_live(&self) -> Option<LastLive> {
        lock(&self.last).clone()
    }

    /// Writes the block to a file of its own, on the disk before this returns. A write goes out
    /// only after it.
    pub fn back_up(&self, change: &Change) -> Result<Option<String>, String> {
        #[derive(Serialize)]
        struct Backup<'a> {
            taken_at: &'a str,
            module: String,
            did: String,
            data_hex: &'a str,
            before: &'a str,
        }
        let Some(dir) = &self.dir else {
            return Ok(None);
        };
        let name = format!(
            "{}-{:03X}-{:04X}.json",
            change.id, change.request, change.did
        );
        let backup = Backup {
            taken_at: &change.at,
            module: format!("{:03X}", change.request),
            did: format!("{:04X}", change.did),
            data_hex: &change.old_data,
            before: &change.title,
        };
        let text = serde_json::to_string_pretty(&backup).map_err(|e| e.to_string())?;
        let folder = dir.join("backups");
        std::fs::create_dir_all(&folder)
            .and_then(|()| {
                let mut f = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(folder.join(&name))?;
                f.write_all(text.as_bytes())?;
                f.sync_all()
            })
            .map_err(|e| format!("cannot save the backup {name}: {e}"))?;
        Ok(Some(format!("backups/{name}")))
    }

    /// Records a change as it now stands; the file keeps every state it went through.
    pub fn record(&self, change: &Change) -> Result<(), String> {
        {
            let mut all = lock(&self.changes);
            match all.iter_mut().find(|c| c.id == change.id) {
                Some(c) => *c = change.clone(),
                None => all.push(change.clone()),
            }
        }
        self.append("changes.jsonl", change, true)
    }

    pub fn add_volts(&self, v: Volts) -> Result<(), String> {
        let r = self.append("voltage.jsonl", &v, false);
        lock(&self.volts).push(v);
        r
    }

    pub fn set_last_live(&self, l: LastLive) -> Result<(), String> {
        let r = match &self.dir {
            Some(dir) => serde_json::to_string(&l)
                .map_err(|e| e.to_string())
                .and_then(|t| {
                    std::fs::create_dir_all(dir)
                        .and_then(|()| std::fs::write(dir.join("last-live.json"), t))
                        .map_err(|e| e.to_string())
                }),
            None => Ok(()),
        };
        *lock(&self.last) = Some(l);
        r
    }

    fn append<T: Serialize>(&self, file: &str, value: &T, sync: bool) -> Result<(), String> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let mut text = serde_json::to_string(value).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::create_dir_all(dir)
            .and_then(|()| {
                let mut f = OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(dir.join(file))?;
                let before = f.metadata()?.len();
                if let Err(e) = f.write_all(text.as_bytes()) {
                    // Half a line would spoil the next one.
                    let _ = f.set_len(before);
                    return Err(e);
                }
                if sync { f.sync_all() } else { Ok(()) }
            })
            .map_err(|e| format!("cannot write {file}: {e}"))
    }
}

/// Cuts off a last line that a crash left short, so that the next one starts on a line of its own.
fn mend(path: &Path) -> Result<(), String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let whole = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    if whole == bytes.len() {
        return Ok(());
    }
    OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|f| f.set_len(whole as u64).and_then(|()| f.sync_all()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The entries of a JSON Lines file, none when there is no file.
fn read_lines<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Vec<T>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    text.lines()
        .enumerate()
        .map(|(i, l)| {
            serde_json::from_str(l).map_err(|e| format!("{} line {}: {e}", path.display(), i + 1))
        })
        .collect()
}
