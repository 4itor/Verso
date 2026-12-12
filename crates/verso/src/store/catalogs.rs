//! OPDS catalogues (`catalogs.json`): the user's catalogue list, in its own
//! file so passwords stay out of `settings.json`, which people share.
//!
//! Format 1 is `{ "version": 1, "catalogs": [{ id, name, url, username,
//! password, preset }] }`, at most [`MAX_CATALOGS`] entries, an address of
//! [`MAX_CATALOG_URL_BYTES`] bytes, every other field of
//! [`MAX_CATALOG_FIELD_BYTES`] bytes, and a read of 256 KiB. Passwords are
//! plain text: Basic and Digest need the password itself, unlike kosync's
//! MD5 key. The web app never sends a password back (Phase 12).
//!
//! Writes go through [`Store::update_catalogs`], serialized like
//! `update_settings`, and through `store::atomic_bytes`. A file that doesn't
//! parse (or breaks the limits) loads empty and is set aside as
//! `catalogs.json.bad`; one from a newer format, or too large to be sure,
//! is an error and is never overwritten, so a rollback keeps it (as
//! `Installed::read_to_edit` does for dictionary packs). `Store` caches the
//! list and counts saves (`catalog_saves`), so Books can notice a catalogue
//! appearing without rereading the file.
//!
//! The readers and writers are exercised by this module's tests; the
//! Settings and web-app callers land in later phases.
#![cfg_attr(not(test), allow(dead_code))]
use super::{Store, atomic_bytes, set_aside};
use crate::lock::MutexExt;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::Read;
use std::path::Path;

/// The most catalogues Verso keeps.
pub const MAX_CATALOGS: usize = 50;
/// The longest catalogue address, in bytes (a Kavita address holds its API
/// key, so it gets more room than the other fields).
pub const MAX_CATALOG_URL_BYTES: usize = 1024;
/// The longest id, name, username, password or preset, in bytes.
pub const MAX_CATALOG_FIELD_BYTES: usize = 256;
const VERSION: u32 = 1;
const MAX_BYTES: u64 = 256 * 1024;
const FILE: &str = "catalogs.json";

/// One catalogue: where it is, how to log in, and the preset it was added
/// from (empty for *Other*). Missing fields in a hand-edited file read as
/// empty rather than failing the whole list.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub id: String,
    pub name: String,
    pub url: String,
    pub username: String,
    /// Stored plain (see the module comment) and never shown in a `Debug`.
    pub password: String,
    pub preset: String,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("preset", &self.preset)
            .finish()
    }
}

/// `catalogs.json` as written.
#[derive(Serialize, Deserialize)]
struct Record {
    version: u32,
    catalogs: Vec<Catalog>,
}

/// What `catalogs.json` held when it was read.
enum Recorded {
    Found(Vec<Catalog>),
    Missing,
    /// It doesn't parse, or breaks the limits: lost either way. The parse
    /// error itself is dropped, not logged: it can quote a mistyped secret.
    Damaged,
}

impl Store {
    fn catalogs_path(&self) -> std::path::PathBuf {
        self.root.join(FILE)
    }
    /// The catalogue list to show. A broken file loads empty (and is set
    /// aside); a newer or unreadable one loads empty without being touched
    /// and without being cached, so the next call reads it again.
    pub fn catalogs(&self) -> Vec<Catalog> {
        self.catalogs_to_edit().unwrap_or_else(|e| {
            static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::error!("reading catalogues, using none: {e:#}");
            }
            Vec::new()
        })
    }
    /// Whether any catalogue exists, from the cached list: the Catalogs icon
    /// in Books' top bar follows this (Phase 8).
    pub fn has_catalogs(&self) -> bool {
        if let Some(cached) = self.catalogs_cache.lock_unpoisoned().as_ref() {
            return !cached.is_empty();
        }
        !self.catalogs().is_empty()
    }
    /// Changes whenever catalogues were saved through this store and its
    /// clones; compare to notice edits, like `settings_saves`.
    pub fn catalog_saves(&self) -> u64 {
        self.catalog_saves.load(std::sync::atomic::Ordering::Acquire)
    }
    /// Serialized read-modify-write of `catalogs.json`, returning the
    /// `(before, after)` `catalog_saves` counters for this write. The result
    /// must keep the limits (see the module comment); a file from a newer
    /// format is refused, never overwritten. Settings and the web app both
    /// write through here.
    pub fn update_catalogs(&self, edit: impl FnOnce(&mut Vec<Catalog>)) -> Result<(u64, u64)> {
        let _guard = self.catalogs_write.lock_unpoisoned();
        let mut catalogs = self.catalogs_to_edit()?;
        edit(&mut catalogs);
        validate(&catalogs)?;
        let record = Record { version: VERSION, catalogs: catalogs.clone() };
        atomic_bytes(&self.catalogs_path(), &serde_json::to_vec(&record)?)?;
        *self.catalogs_cache.lock_unpoisoned() = Some(catalogs);
        let before = self.catalog_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
        Ok((before, before + 1))
    }
    /// The list to change and save again: cached like the settings, or read
    /// (see `load`). A damaged file is set aside as `.bad` and reads empty.
    fn catalogs_to_edit(&self) -> Result<Vec<Catalog>> {
        if let Some(cached) = self.catalogs_cache.lock_unpoisoned().as_ref() {
            return Ok(cached.clone());
        }
        let path = self.catalogs_path();
        let catalogs = match load(&path)? {
            Recorded::Found(catalogs) => catalogs,
            Recorded::Missing => Vec::new(),
            Recorded::Damaged => {
                set_aside(&path, &"invalid catalogues file")?;
                Vec::new()
            }
        };
        *self.catalogs_cache.lock_unpoisoned() = Some(catalogs.clone());
        Ok(catalogs)
    }
}

/// The count and field limits. The messages name no values: a field can be
/// a password.
fn validate(catalogs: &[Catalog]) -> Result<()> {
    ensure!(catalogs.len() <= MAX_CATALOGS, "too many catalogues (at most {MAX_CATALOGS})");
    for catalog in catalogs {
        ensure!(
            catalog.url.len() <= MAX_CATALOG_URL_BYTES,
            "a catalogue address is over {MAX_CATALOG_URL_BYTES} bytes"
        );
        for field in [&catalog.id, &catalog.name, &catalog.username, &catalog.password, &catalog.preset] {
            ensure!(
                field.len() <= MAX_CATALOG_FIELD_BYTES,
                "a catalogue field is over {MAX_CATALOG_FIELD_BYTES} bytes"
            );
        }
    }
    Ok(())
}

fn load(path: &Path) -> Result<Recorded> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let file = match std::fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Recorded::Missing),
        file => file.with_context(|| format!("reading {}", path.display()))?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    // Too large to be a catalogues file of this format, and perhaps of a
    // newer one: an error, so the file is left alone rather than set aside.
    ensure!(bytes.len() as u64 <= MAX_BYTES, "{} is too large", path.display());
    // The version first: a newer file may not parse as this one.
    let version = match serde_json::from_slice::<Version>(&bytes) {
        Ok(version) => version.version,
        Err(_) => return Ok(Recorded::Damaged),
    };
    ensure!(version == VERSION, "{} is from a newer Verso (format {version})", path.display());
    Ok(match serde_json::from_slice::<Record>(&bytes) {
        Ok(record) if validate(&record.catalogs).is_ok() => Recorded::Found(record.catalogs),
        _ => Recorded::Damaged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str) -> Catalog {
        Catalog {
            id: id.into(),
            name: "Home".into(),
            url: "http://192.168.1.50:8080/opds".into(),
            username: "reader".into(),
            // A throwaway value, never a real credential.
            password: "test-only-password".into(),
            preset: "calibre".into(),
        }
    }
    fn path(dir: &Path) -> std::path::PathBuf {
        dir.join(FILE)
    }

    #[test]
    fn catalogues_round_trip_and_the_flag_and_counter_follow() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        assert!(!store.has_catalogs());
        assert_eq!(store.catalog_saves(), 0);

        let home = sample("home");
        assert_eq!(store.update_catalogs(|catalogs| catalogs.push(home.clone()))?, (0, 1));
        assert!(store.has_catalogs());
        assert!(store.catalogs() == [home.clone()]);
        assert_eq!(Store::at(dir.path().to_path_buf()).catalogs(), [home], "read back from disk");
        let text = std::fs::read_to_string(path(dir.path()))?;
        assert!(text.contains(r#""version":1"#), "{text}");
        assert!(text.contains(r#""preset":"calibre""#), "{text}");

        // Clones share the cache and the counter, as with the settings.
        let clone = store.clone();
        assert_eq!(clone.update_catalogs(|catalogs| catalogs.clear())?, (1, 2));
        assert!(!store.has_catalogs());
        assert_eq!(store.catalog_saves(), 2);
        Ok(())
    }

    #[test]
    fn broken_catalogues_are_set_aside_and_a_newer_file_is_left_alone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        std::fs::write(path(dir.path()), "{not json")?;
        assert!(store.catalogs().is_empty(), "a broken file loads empty");
        assert_eq!(std::fs::read(path(dir.path()).with_extension("json.bad"))?, b"{not json");
        assert!(!path(dir.path()).exists(), "set aside, not left in place");

        // Saving again starts from the empty list the broken file read as.
        store.update_catalogs(|catalogs| catalogs.push(sample("home")))?;
        assert_eq!(store.catalogs().len(), 1);

        // A newer format reads as nothing and is never overwritten, even
        // when its catalogues don't parse as this format's.
        for newer in [
            r#"{"version":2,"catalogs":[{"id":"x","name":"New","url":"http://h/opds","username":"u","password":"p","preset":""}]}"#,
            r#"{"version":2,"catalogs":"bogus"}"#,
        ] {
            let dir = tempfile::tempdir()?;
            std::fs::write(path(dir.path()), newer)?;
            let store = Store::at(dir.path().to_path_buf());
            assert!(store.catalogs().is_empty(), "{newer}");
            assert!(store.update_catalogs(|catalogs| catalogs.push(sample("home"))).is_err(), "{newer}");
            assert_eq!(std::fs::read_to_string(path(dir.path()))?, newer, "left alone for a rollback");
            assert!(!path(dir.path()).with_extension("json.bad").exists(), "{newer}");
        }
        Ok(())
    }

    #[test]
    fn catalogue_limits_hold_on_writes_and_reads() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let save_one = |store: &Store, make: &dyn Fn(&mut Catalog)| {
            store.update_catalogs(|catalogs| {
                let mut catalog = sample("one");
                make(&mut catalog);
                catalogs.push(catalog);
            })
        };
        // At the count limit saves; one more is refused and writes nothing.
        let many: Vec<Catalog> = (0..MAX_CATALOGS).map(|i| sample(&format!("c{i}"))).collect();
        store.update_catalogs(|catalogs| catalogs.extend(many))?;
        assert!(store.update_catalogs(|catalogs| catalogs.push(sample("extra"))).is_err());
        assert_eq!(store.catalogs().len(), MAX_CATALOGS);
        store.update_catalogs(|catalogs| catalogs.clear())?;

        // The address limit, in bytes.
        save_one(&store, &|c| c.url = "x".repeat(MAX_CATALOG_URL_BYTES))?;
        store.update_catalogs(|catalogs| catalogs.clear())?;
        assert!(save_one(&store, &|c| c.url = "x".repeat(MAX_CATALOG_URL_BYTES + 1)).is_err());
        assert!(store.catalogs().is_empty(), "a refused write left the list alone");
        // The other fields, counted in bytes: 128 two-byte characters fit,
        // 129 do not; a long password is refused like any long field.
        save_one(&store, &|c| c.name = "é".repeat(MAX_CATALOG_FIELD_BYTES / 2))?;
        store.update_catalogs(|catalogs| catalogs.clear())?;
        assert!(save_one(&store, &|c| c.name = "é".repeat(MAX_CATALOG_FIELD_BYTES / 2 + 1)).is_err());
        assert!(save_one(&store, &|c| c.password = "p".repeat(MAX_CATALOG_FIELD_BYTES + 1)).is_err());
        assert!(store.catalogs().is_empty());

        // A saved file over a limit reads as broken: empty, and set aside.
        let dir = tempfile::tempdir()?;
        let too_many =
            Record { version: VERSION, catalogs: (0..=MAX_CATALOGS).map(|i| sample(&format!("c{i}"))).collect() };
        std::fs::write(path(dir.path()), serde_json::to_vec(&too_many)?)?;
        let store = Store::at(dir.path().to_path_buf());
        assert!(store.catalogs().is_empty());
        assert!(path(dir.path()).with_extension("json.bad").exists());

        // A file over the read limit is left alone, like a newer one: it may
        // be a newer format's, and only its size says so here.
        let dir = tempfile::tempdir()?;
        let oversized = format!(r#"{{"version":1,"catalogs":[],"pad":"{}"}}"#, "x".repeat(MAX_BYTES as usize));
        std::fs::write(path(dir.path()), &oversized)?;
        let store = Store::at(dir.path().to_path_buf());
        assert!(store.catalogs().is_empty());
        assert!(store.update_catalogs(|catalogs| catalogs.push(sample("home"))).is_err());
        assert_eq!(std::fs::read_to_string(path(dir.path()))?, oversized);
        assert!(!path(dir.path()).with_extension("json.bad").exists());
        Ok(())
    }

    #[test]
    fn concurrent_catalogue_updates_lose_nothing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let rounds = 10usize;
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let mut threads = Vec::new();
        for t in 0..3 {
            let store = store.clone();
            let barrier = barrier.clone();
            threads.push(std::thread::spawn(move || {
                barrier.wait();
                (0..rounds)
                    .map(|i| store.update_catalogs(|catalogs| catalogs.push(sample(&format!("c{t}-{i}")))).unwrap())
                    .collect::<Vec<_>>()
            }));
        }
        let mut befores: Vec<u64> = Vec::new();
        for thread in threads {
            befores.extend(thread.join().unwrap().iter().map(|&(before, after)| {
                assert_eq!(after, before + 1);
                before
            }));
        }
        befores.sort_unstable();
        assert_eq!(befores, (0..3 * rounds as u64).collect::<Vec<_>>());
        assert_eq!(store.catalog_saves(), (3 * rounds) as u64);

        let ids: std::collections::HashSet<String> = store.catalogs().iter().map(|c| c.id.clone()).collect();
        assert_eq!(ids.len(), 3 * rounds, "every thread's catalogues kept");
        for t in 0..3 {
            for i in 0..rounds {
                assert!(ids.contains(&format!("c{t}-{i}")), "c{t}-{i}");
            }
        }
        assert_eq!(Store::at(dir.path().to_path_buf()).catalogs().len(), 3 * rounds, "and on disk");
        Ok(())
    }
}
