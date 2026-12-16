//! `<data>/calibre.json`, owned by the calibre connection alone: what
//! calibre stored about this device, and calibre's metadata for each book it
//! sent, by the `lpath` calibre knows it under, with the file it became.
//! Calibre's book list and its metadata cache are answered from here, so a
//! book calibre sent is listed back even after Verso renamed it.
//!
//! Records of books whose file is gone (deleted or moved in Verso) are
//! dropped when the books are next listed ([`Records::prune`]): calibre then
//! sees them as gone from the device. Each record keeps its file's
//! [`Identity`], so a different book that later lands at the same path
//! (through Wi-Fi transfer, a download or USB) is never listed, deleted or
//! overwritten as calibre's.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "calibre.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// Calibre's `SET_CALIBRE_DEVICE_INFO`, echoed back on connecting.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub device_info: Value,
    /// By `lpath`.
    pub books: BTreeMap<String, Record>,
    /// The size and modified time of the USB `metadata.calibre` last
    /// adopted from (`library::adopt_usb`), so an unchanged one isn't read
    /// again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usb_adopted: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// The book's file in the library.
    pub file: PathBuf,
    /// The file as it was recorded. None in records saved before identities
    /// were kept: those match while the file is there, and get one at the
    /// next [`Records::prune`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
    /// Calibre's metadata, without its thumbnail (`session::strip`).
    pub metadata: Value,
}

/// A file's size and modified time: what tells the file calibre sent from
/// another one put at its path since. Whole seconds, and within FAT's two:
/// kernels before 4.19 (Kobo's) round a time to them only once the file
/// leaves the cache, so it can read a second earlier after a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub size: u64,
    /// Seconds since the Unix epoch.
    pub modified: i64,
}

impl Identity {
    fn matches(self, recorded: Self) -> bool {
        self.size == recorded.size && self.modified.abs_diff(recorded.modified) <= 2
    }

    /// The identity of what is at `path` now, or none when it can't be read.
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        let modified = meta.modified().ok()?;
        let modified = match modified.duration_since(std::time::UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        Some(Self { size: meta.len(), modified })
    }
}

impl Record {
    /// A record of `file` as it is now. Call once the file is in place.
    pub fn new(file: PathBuf, metadata: Value) -> Self {
        let identity = Identity::of(&file);
        Self { file, identity, metadata }
    }

    /// Whether something other than the recorded file is at its path now. A
    /// missing file isn't: nothing there can be harmed.
    pub fn replaced(&self) -> bool {
        self.identity.is_some_and(|recorded| Identity::of(&self.file).is_some_and(|now| !now.matches(recorded)))
    }
}

impl Records {
    pub fn path(data: &Path) -> PathBuf {
        data.join(FILE)
    }

    /// The saved records, or none yet. One that can't be read is an error:
    /// saving over it would lose what calibre knows.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        Ok(crate::store::read_to_edit(path)?.unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        crate::store::atomic_bytes(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Drops the records whose file is gone or [`Record::replaced`], and
    /// gives records saved without an identity their file's. Whether any
    /// changed.
    pub fn prune(&mut self) -> bool {
        let before = self.books.len();
        self.books.retain(|_, record| record.file.is_file() && !record.replaced());
        let mut changed = self.books.len() != before;
        for record in self.books.values_mut().filter(|record| record.identity.is_none()) {
            record.identity = Identity::of(&record.file);
            changed |= record.identity.is_some();
        }
        changed
    }
}
