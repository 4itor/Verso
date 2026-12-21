//! The Continue reading card's synopsis excerpt: one derived record in the
//! store root, keyed by the book's id and file stamp. The read thread writes
//! it through `atomic_bytes`; Home reads it without touching the book file.
use super::{Store, atomic_bytes, read};
use crate::library::Stamp;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// A saved record over this many bytes reads as none (read again).
const MAX_BYTES: u64 = 8 * 1024;

/// What `home-synopsis.json` holds: the excerpt and the file it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Synopsis {
    pub id: String,
    pub stamp: Stamp,
    /// The plain text; empty when the book has none or could not be read,
    /// so the same id and stamp is not read again in a loop.
    pub text: String,
}

impl Store {
    /// The saved excerpt; a missing, broken or oversized file is none.
    /// Whether it is for the book in hand is the caller's check (id and
    /// stamp).
    pub fn home_synopsis(&self) -> Option<Synopsis> {
        let path = self.root.join("home-synopsis.json");
        if std::fs::metadata(&path).ok()?.len() > MAX_BYTES {
            return None;
        }
        read(&path)
    }

    /// Saves the excerpt read from the book with id `id` at `stamp`.
    pub fn save_home_synopsis(&self, id: &str, stamp: &Stamp, text: &str) -> Result<()> {
        let record = Synopsis { id: id.to_owned(), stamp: stamp.clone(), text: text.to_owned() };
        atomic_bytes(&self.root.join("home-synopsis.json"), &serde_json::to_vec(&record)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_synopsis_excerpt_is_read_back_only_for_its_id_and_stamp() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().join("data"));
        assert_eq!(store.home_synopsis(), None, "nothing saved yet");
        let stamp = Stamp { size: 3, modified_secs: 10, modified_nanos: 0 };
        store.save_home_synopsis("a", &stamp, "A short excerpt.")?;
        let saved = store.home_synopsis().expect("saved");
        assert_eq!(
            (saved.id.as_str(), saved.stamp.clone(), saved.text.as_str()),
            ("a", stamp.clone(), "A short excerpt.")
        );
        // Another book or an older file is the caller's check, not the read's.
        assert_ne!(saved.stamp, Stamp { modified_secs: 11, ..stamp.clone() });
        // A broken record, an oversized one and a missing one read as none.
        std::fs::write(store.root().join("home-synopsis.json"), b"{")?;
        assert_eq!(store.home_synopsis(), None);
        std::fs::write(store.root().join("home-synopsis.json"), vec![b' '; 8 * 1024 + 1])?;
        assert_eq!(store.home_synopsis(), None);
        std::fs::remove_file(store.root().join("home-synopsis.json"))?;
        assert_eq!(store.home_synopsis(), None);
        // An empty text is a record too: the book is not read again.
        store.save_home_synopsis("b", &stamp, "")?;
        let empty = store.home_synopsis().expect("saved empty");
        assert_eq!((empty.id.as_str(), empty.text.as_str()), ("b", ""));
        Ok(())
    }
}
