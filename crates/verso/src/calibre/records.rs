//! `<data>/calibre.json`, owned by the calibre connection alone: what
//! calibre stored about this device, and calibre's metadata for each book it
//! sent, by the `lpath` calibre knows it under, with the file it became.
//! Calibre's book list and its metadata cache are answered from here, so a
//! book calibre sent is listed back even after Verso renamed it.
//!
//! Records of books whose file is gone (deleted or moved in Verso) are
//! dropped when the books are next listed ([`Records::prune`]): calibre then
//! sees them as gone from the device.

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
    /// Calibre's metadata, without its thumbnail (`session::strip`).
    pub metadata: Value,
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

    /// Drops the records whose file is gone. Whether any went.
    pub fn prune(&mut self) -> bool {
        let before = self.books.len();
        self.books.retain(|_, record| record.file.is_file());
        self.books.len() != before
    }
}
