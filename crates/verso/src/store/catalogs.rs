//! OPDS catalogues (`catalogs.json`): the user's catalogue list, in its own
//! file so passwords stay out of `settings.json`, which people share.
//!
//! Format 1 is `{ "version": 1, "catalogs": [{ id, name, url, username,
//! password, preset }] }`, at most [`MAX_CATALOGS`] entries, an address of
//! [`MAX_CATALOG_URL_BYTES`] bytes, every other field of
//! [`MAX_CATALOG_FIELD_BYTES`] bytes, and a read of 256 KiB. Passwords are
//! plain text: Basic and Digest need the password itself, unlike kosync's
//! MD5 key. The web app never sends a password back, only whether one is
//! saved (`transfer::catalogs`).
//!
//! Writes go through [`Store::update_catalogs`], serialized like
//! `update_settings`, and through `store::atomic_bytes`. A file that doesn't
//! parse (or breaks the limits) loads empty and is set aside as
//! `catalogs.json.bad`; one from a newer format, or too large to be sure,
//! is an error and is never overwritten, so a rollback keeps it (as
//! `Installed::read_to_edit` does for dictionary packs). `Store` caches the
//! list and counts saves (`catalog_saves`), so Books can notice a catalogue
//! appearing without rereading the file. A catalogue a successful update
//! removes has its download records queued for pruning on the download
//! service (see `update_catalogs`), so every removal path — Settings, the
//! Wi-Fi transfer page — prunes through this one write.
//!
//! The readers and writers are exercised by this module's tests; the
//! Settings screen and the web app call them.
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
    /// Stored plain (see the module comment) and, with the address and the
    /// username, never shown in a `Debug`: any of the three can hold a
    /// secret (a Kavita key in the address, a credential pair in the rest).
    pub password: String,
    pub preset: String,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("url", &"<redacted>")
            .field("username", &"<redacted>")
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
    ///
    /// A catalogue this write removes has its remembered login dropped
    /// and its download records queued for pruning on the catalogue
    /// download service (off this thread: the UI never waits on the
    /// records file). The queueing happens only here, after the write
    /// lands, so a refused write prunes nothing and both removal paths
    /// (Settings and the transfer page) prune the same way.
    pub fn update_catalogs(&self, edit: impl FnOnce(&mut Vec<Catalog>)) -> Result<(u64, u64)> {
        let (before, after, removed) = {
            let _guard = self.catalogs_write.lock_unpoisoned();
            let mut catalogs = self.catalogs_to_edit_locked()?;
            let before_ids: Vec<String> = catalogs.iter().map(|c| c.id.clone()).collect();
            edit(&mut catalogs);
            validate(&catalogs)?;
            let record = Record { version: VERSION, catalogs: catalogs.clone() };
            let bytes = serde_json::to_vec(&record)?;
            // The read cap is on the escaped file, not the field lengths:
            // quotes, backslashes and control characters expand in JSON, so
            // in-limit fields can still serialize past it. Refuse here rather
            // than write a file the next read treats as oversized and leaves
            // alone, which would lose the update.
            ensure!((bytes.len() as u64) <= MAX_BYTES, "catalogues are over {MAX_BYTES} bytes as saved");
            atomic_bytes(&self.catalogs_path(), &bytes)?;
            *self.catalogs_cache.lock_unpoisoned() = Some(catalogs.clone());
            let before = self.catalog_saves.fetch_add(1, std::sync::atomic::Ordering::Release);
            let kept: std::collections::HashSet<&str> = catalogs.iter().map(|c| c.id.as_str()).collect();
            let removed: Vec<String> = before_ids.into_iter().filter(|id| !kept.contains(id.as_str())).collect();
            (before, before + 1, removed)
        };
        // The write has landed: drop each removed catalogue's login, and
        // queue its records' pruning on the download service — only if
        // the service was ever started, so removing a catalogue in a
        // session that never opened one starts no thread, and an
        // unloaded service filters the catalogue at load instead.
        if !removed.is_empty() {
            self.catalog_auths.lock_unpoisoned().retain(|id, _| !removed.iter().any(|r| r == id));
            if let Some(downloads) = self.catalog_downloads.get() {
                let downloads = downloads.clone();
                for id in &removed {
                    downloads.forget_catalog(id);
                }
            }
        }
        Ok((before, after))
    }
    /// The list to change and save again: cached like the settings, or read
    /// (see `load`). A damaged file is set aside as `.bad` and reads empty.
    ///
    /// The cold load (read, set-aside, cache fill) runs under
    /// `catalogs_write`, serialized with the writers: without it a reader
    /// that missed the empty cache can snapshot the pre-write file (or
    /// set aside the file a writer just wrote) and then cache its stale
    /// list over the writer's. The cache is rechecked after locking, since
    /// another thread may have filled it while this one waited; a warm hit
    /// never takes the write lock.
    fn catalogs_to_edit(&self) -> Result<Vec<Catalog>> {
        if let Some(cached) = self.catalogs_cache.lock_unpoisoned().as_ref() {
            return Ok(cached.clone());
        }
        let _guard = self.catalogs_write.lock_unpoisoned();
        self.catalogs_to_edit_locked()
    }
    /// [`Self::catalogs_to_edit`] with `catalogs_write` already held: cold
    /// load and cache fill, rechecked under the lock.
    fn catalogs_to_edit_locked(&self) -> Result<Vec<Catalog>> {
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

    #[test]
    fn cold_loads_and_set_aside_are_serialized_with_writers() -> Result<()> {
        // Threads race the first read (cold cache) against writers, and a
        // damaged file against a writer replacing it: no thread may cache
        // a stale snapshot over a writer's, set aside the writer's file,
        // or resurrect the damaged one.
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(5));
        let mut threads = Vec::new();
        for t in 0..4 {
            let store = store.clone();
            let barrier = barrier.clone();
            threads.push(std::thread::spawn(move || {
                barrier.wait();
                for i in 0..10 {
                    store.update_catalogs(|catalogs| catalogs.push(sample(&format!("w{t}-{i}")))).unwrap();
                    // A cold-cache reader's path: catalogs()/has_catalogs()
                    // go through catalogs_to_edit, which must not snapshot
                    // the file mid-write or cache a stale list.
                    let seen = store.catalogs();
                    assert!(
                        seen.iter().all(|c| c.id.starts_with('w')),
                        "stale or torn list cached: {:?}",
                        seen.iter().map(|c| &c.id).collect::<Vec<_>>()
                    );
                    assert_eq!(store.has_catalogs(), !seen.is_empty());
                }
            }));
        }
        barrier.wait();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(store.catalogs().len(), 40);
        assert_eq!(Store::at(dir.path().to_path_buf()).catalogs().len(), 40, "and on disk");

        // A damaged file raced against a writer: the writer's catalogue
        // must survive in the cache and on disk, never set aside.
        let dir = tempfile::tempdir()?;
        std::fs::write(path(dir.path()), "{not json")?;
        let store = Store::at(dir.path().to_path_buf());
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let mut threads = Vec::new();
        for _ in 0..2 {
            let store = store.clone();
            let barrier = barrier.clone();
            threads.push(std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..20 {
                    let _ = store.catalogs();
                }
            }));
        }
        barrier.wait();
        store.update_catalogs(|catalogs| catalogs.push(sample("home")))?;
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(store.catalogs(), [sample("home")], "the writer's catalogue kept");
        assert_eq!(Store::at(dir.path().to_path_buf()).catalogs(), [sample("home")], "and on disk, not set aside");
        Ok(())
    }

    #[test]
    fn debug_redacts_the_address_username_and_password() {
        let catalog = sample("home");
        let shown = format!("{catalog:?}");
        assert!(!shown.contains(&catalog.url), "{shown}");
        assert!(!shown.contains(&catalog.username), "{shown}");
        assert!(!shown.contains(&catalog.password), "{shown}");
        assert!(shown.contains("<redacted>"), "{shown}");
        assert!(shown.contains("home") && shown.contains("Home"), "id and name stay: {shown}");
    }

    #[test]
    fn a_write_that_serializes_over_the_read_cap_is_refused() -> Result<()> {
        // Every field is within its byte limit, but JSON escaping expands
        // them (\" twofold, \u00XX sixfold), so the file can pass 256 KiB
        // and reload as oversized (left alone, update lost). The write
        // must refuse instead.
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        // Fields at the limit with plain characters serialize well under
        // the cap; the same fields as quotes do not.
        let plain: Vec<Catalog> = (0..MAX_CATALOGS)
            .map(|i| {
                let mut c = sample(&format!("c{i}"));
                c.name = "x".repeat(MAX_CATALOG_FIELD_BYTES);
                c.password = "x".repeat(MAX_CATALOG_FIELD_BYTES);
                c
            })
            .collect();
        store.update_catalogs(|catalogs| catalogs.extend(plain))?;
        store.update_catalogs(|catalogs| catalogs.clear())?;
        // Quotes expand twofold in JSON; even every field at its limit
        // as quotes (50 catalogues, url at 1,024) stays under the cap.
        let field = "\"".repeat(MAX_CATALOG_FIELD_BYTES);
        store.update_catalogs(|catalogs| {
            catalogs.extend((0..MAX_CATALOGS).map(|i| {
                let mut c = sample(&format!("c{i}"));
                c.name = field.clone();
                c.password = field.clone();
                c.url = "\"".repeat(MAX_CATALOG_URL_BYTES);
                c
            }))
        })?;
        store.update_catalogs(|catalogs| catalogs.clear())?;
        // Control characters expand sixfold (\u00XX): a password of
        // control characters at the field limit, across the catalogue
        // count, serializes well past the cap while every field stays
        // within its own limit. That write is refused, writes nothing,
        // and leaves the previous (empty) list alone.
        assert!(
            store
                .update_catalogs(|catalogs| {
                    catalogs.extend((0..MAX_CATALOGS).map(|i| {
                        let mut c = sample(&format!("k{i}"));
                        c.name = "\u{1}".repeat(MAX_CATALOG_FIELD_BYTES);
                        c.password = "\u{1}".repeat(MAX_CATALOG_FIELD_BYTES);
                        c.url = "\u{1}".repeat(MAX_CATALOG_URL_BYTES);
                        c
                    }))
                })
                .is_err(),
            "a control-expanded file over the read cap is refused"
        );
        assert!(store.catalogs().is_empty(), "a refused write left the list alone");
        assert!((std::fs::metadata(path(dir.path()))?.len() as u64) <= MAX_BYTES, "and nothing oversized reached disk");
        // A single catalogue's worth of the same fields is refused too
        // once the expansion crosses the cap on its own: name, password
        // and url all controls at their limits serialize past 256 KiB
        // only in aggregate, so check the boundary by count instead --
        // 50 refuse, a handful save.
        store.update_catalogs(|catalogs| {
            catalogs.extend((0..5).map(|i| {
                let mut c = sample(&format!("k{i}"));
                c.password = "\u{1}".repeat(MAX_CATALOG_FIELD_BYTES);
                c
            }))
        })?;
        assert_eq!(store.catalogs().len(), 5);
        Ok(())
    }
}
