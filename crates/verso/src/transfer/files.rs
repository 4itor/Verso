//! The Files tab API: a plain
//! browser of the device's storage (`/mnt/us`, `/mnt/onboard`) with
//! guardrails, by the device's path table (`Layout`). Every path is
//! classified on the server, ignoring ASCII case, both as given and after
//! following symlinks, and the stricter class wins. Names the classes depend
//! on must be spelled the way their folder lists them (`check_spelling`), so
//! FAT's other spellings of a folder can't pass as user content. Inside `verso` everything
//! is read-only except the folders listed as user content, so a new app file or
//! folder there is protected without changing the table. In developer mode
//! Verso's live data and app files can be written too; a write into live data
//! is noted (`Store::note_live_data_edit`) for Restart to apply.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::Activity;
use super::http::{BUFFER, Body, Request, Response, STALL, Stop};
use super::upload::{ActivitySink, UploadGuard, err, intake_error, read_json, receive, write_error};
use crate::library::intake::{self, Reservation};
use crate::library::{collections, files as names};
use crate::store::Store;

/// Jailbreak and system folders at the top of the storage: hidden, or read
/// only in developer mode. Seen on our Kindle (PW5, WinterBreak, 2026-11-20):
/// `libkh`, `mrpackages`, `system`, `.active_content_sandbox`, `.KFPM`,
/// `lost+found`, and `voice` (VoiceView's data). Lowercase.
const SYSTEM: [&str; 7] = ["libkh", "mrpackages", "system", ".active_content_sandbox", ".kfpm", "lost+found", "voice"];

/// Folders whose contents are user content but which Verso needs in place:
/// files go in and out, but they can't be renamed, moved or deleted.
const PINNED: [&[&str]; 4] = [
    &["verso", "data", "dictionaries"],
    &["verso", "data", "exports"],
    &["verso", "data", "screenshots"],
    &["verso", "sleep"],
];

/// KOReader's folders: deleting one (or a library folder) asks twice in the
/// page, and the server wants `confirm=2`.
const KOREADER: [&[&str]; 2] = [&["koreader"], &["extensions", "koreader"]];

/// Common jailbreak tools and their KUAL entries: shown, but read only
/// outside developer mode, so a stray delete or upload can't break the
/// jailbreak the user needs to run Verso at all. Lowercase.
const JAILBREAK: [&[&str]; 7] = [
    &["extensions", "kual"],
    &["extensions", "mrinstaller"],
    &["kmc"],
    &["usbnet"],
    &["linkss"],
    &["linkfonts"],
    &["python3"],
];

/// Stop counting a folder's contents for the delete question after this many
/// entries.
const COUNT_LIMIT: u64 = 100_000;

/// Who may do what with a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Read and write.
    User,
    /// `verso/data/*.json`, `books`, `annotations`, `stats`: read only; developer
    /// writes take effect after Restart to apply.
    LiveData,
    /// Everything else in `verso`, `extensions/verso`, and
    /// `documents/Verso.sh`, plus the jailbreak tools (`JAILBREAK` and
    /// `documents/KUAL*.azw2`): read only; developers may write.
    App,
    /// Jailbreak and system files: hidden, read only in developer mode.
    System,
    /// Verso's caches: always hidden.
    Cache,
}

impl Class {
    fn rank(self) -> u8 {
        match self {
            Class::User => 0,
            Class::App => 1,
            // Writable in the same cases as App, but a write needs Restart
            // to apply, so a link between the two counts as live data.
            Class::LiveData => 2,
            Class::System => 3,
            Class::Cache => 4,
        }
    }

    fn stricter(self, other: Class) -> Class {
        if other.rank() > self.rank() { other } else { self }
    }

    pub fn visible(self, developer: bool) -> bool {
        match self {
            Class::User | Class::LiveData | Class::App => true,
            Class::System => developer,
            Class::Cache => false,
        }
    }

    pub fn writable(self, developer: bool) -> bool {
        match self {
            Class::User => true,
            Class::LiveData | Class::App => developer,
            Class::System | Class::Cache => false,
        }
    }
}

fn lower(rel: &[String]) -> Vec<String> {
    rel.iter().map(|c| c.to_ascii_lowercase()).collect()
}

fn is(rel: &[String], pattern: &[&str]) -> bool {
    rel.len() == pattern.len() && rel.iter().zip(pattern).all(|(a, b)| a == b)
}

fn under(rel: &[String], pattern: &[&str]) -> bool {
    rel.len() >= pattern.len() && rel.iter().zip(pattern).all(|(a, b)| a == b)
}

/// Kobo system folders at the top of the storage: Nickel's database and
/// settings (`.kobo` holds `wpa_supplicant.conf` with the Wi-Fi passwords),
/// its cover cache, and `lost+found`. Lowercase.
const KOBO_SYSTEM: [&str; 3] = [".kobo", ".kobo-images", "lost+found"];

/// Which device's path table classifies the storage. The Kobo keeps Verso in
/// `.adds/verso`, where its folder takes the Kindle `verso`'s rules;
/// everything else in `.adds` (NickelMenu, KFMon, KOReader, Verso's entries
/// in the first two) is read only outside developer mode, as the Kindle's
/// jailbreak tools are, because Nickel's launchers run it as root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Kindle,
    Kobo,
}

impl Layout {
    /// The build's: the simulator browses a Kindle-like folder.
    pub fn current() -> Layout {
        if cfg!(feature = "kobo") { Layout::Kobo } else { Layout::Kindle }
    }

    /// The folders above Verso's own: none on the Kindle, `.adds` on the Kobo.
    fn adds(self) -> &'static [&'static str] {
        match self {
            Layout::Kindle => &[],
            Layout::Kobo => &[".adds"],
        }
    }

    /// `rel` from Verso's folder on, starting with `verso`, if it is in there.
    fn in_verso(self, rel: &[String]) -> Option<&[String]> {
        let adds = self.adds();
        (under(rel, adds) && rel.get(adds.len()).is_some_and(|c| c == "verso")).then(|| &rel[adds.len()..])
    }

    /// A path given from Verso's folder on (`verso/sleep`), from the root.
    fn verso_path(self, path: &str) -> String {
        self.adds().iter().map(|a| format!("{a}/")).collect::<String>() + path
    }

    /// KOReader's folders: deleting one asks twice.
    fn koreader(self) -> &'static [&'static [&'static str]] {
        match self {
            Layout::Kindle => &KOREADER,
            Layout::Kobo => &[&[".adds", "koreader"]],
        }
    }
}

/// The class of a path given as its components under the storage root,
/// compared ignoring ASCII case.
pub fn classify(layout: Layout, rel: &[String]) -> Class {
    let rel = lower(rel);
    let Some(first) = rel.first() else { return Class::User };
    match layout {
        Layout::Kindle => {
            if SYSTEM.contains(&first.as_str()) {
                return Class::System;
            }
            if under(&rel, &["extensions", "verso"])
                || under(&rel, &["documents", "verso.sh"])
                || JAILBREAK.iter().any(|p| under(&rel, p))
                || (rel.len() == 2 && rel[0] == "documents" && rel[1].starts_with("kual") && rel[1].ends_with(".azw2"))
            {
                return Class::App;
            }
        }
        Layout::Kobo => {
            if KOBO_SYSTEM.contains(&first.as_str()) {
                return Class::System;
            }
            if first == ".adds" && layout.in_verso(&rel).is_none() {
                return Class::App;
            }
        }
    }
    match layout.in_verso(&rel) {
        Some(verso) => classify_verso(verso),
        None => Class::User,
    }
}

/// The class of a path in Verso's folder, given from that folder on
/// (`verso/data/settings.json`).
fn classify_verso(rel: &[String]) -> Class {
    if PINNED.iter().any(|p| under(rel, p)) {
        return Class::User;
    }
    if under(rel, &["verso", "cache"])
        || ["covers", "cre", "dictionary-cache"].iter().any(|c| under(rel, &["verso", "data", c]))
    {
        return Class::Cache;
    }
    if under(rel, &["verso", "data", "books"])
        || under(rel, &["verso", "data", "annotations"])
        || under(rel, &["verso", "data", "stats"])
        || (rel.len() == 3 && rel[1] == "data" && rel[2].ends_with(".json"))
    {
        return Class::LiveData;
    }
    Class::App
}

/// Verso's files in `verso/data` that hold credentials in plain text:
/// catalogue passwords (`catalogs.json`), the DeepL key and the sync key
/// (`settings.json`). Their own APIs never hand them back, so Files doesn't
/// either.
const SECRETS: [&str; 2] = ["catalogs.json", "settings.json"];

/// Whether `rel` is one of `SECRETS` or a copy beside it with a suffix
/// (`.bad` from `store::set_aside`, `.tmp` from `atomic_bytes`), which
/// hold the same credentials; compared ignoring ASCII case.
fn is_secret(layout: Layout, rel: &[String]) -> bool {
    let rel = lower(rel);
    layout.in_verso(&rel).is_some_and(|verso| match verso {
        [dir, data, name] if dir == "verso" && data == "data" => {
            SECRETS.iter().any(|s| name.strip_prefix(s).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
        }
        _ => false,
    })
}

/// Whether `rel` is, or holds, a path that must stay: Verso's folder, its
/// launcher entries (the KUAL extension and `documents`, which holds
/// `Verso.sh`, on the Kindle; NickelMenu's and KFMon's on the Kobo), the
/// system folders, the pinned folders (and `verso/data`, which holds them) and
/// the root. Classes depend only on paths, so comparing against these
/// locations checks everything inside a folder without walking it.
fn holds_protected(layout: Layout, rel: &[String]) -> bool {
    let rel = lower(rel);
    let prefix_of = |loc: &[&str]| rel.len() <= loc.len() && rel.iter().zip(loc).all(|(a, b)| a == b);
    let adds = layout.adds();
    let in_verso = |p: &[&str]| prefix_of(&[adds, p].concat());
    let launchers = match layout {
        Layout::Kindle => {
            prefix_of(&["extensions", "verso"]) || prefix_of(&["documents"]) || SYSTEM.iter().any(|s| prefix_of(&[s]))
        }
        Layout::Kobo => {
            prefix_of(&[".adds", "nm", "verso"])
                || prefix_of(&[".adds", "kfmon", "config", "verso.ini"])
                || KOBO_SYSTEM.iter().any(|s| prefix_of(&[s]))
        }
    };
    rel.is_empty() || launchers || in_verso(&["verso"]) || PINNED.iter().any(|p| in_verso(p))
}

/// How many leading parts of `rel` decide its class by their spelling: the
/// storage root's names (`verso`, `extensions`, `documents`, the system
/// folders), the names in `extensions` and `documents`, and in `verso` the
/// next two (`verso/data/settings.json`, `verso/data/covers`): developers may
/// write app files, so `verso/data./settings.json` must not pass as one. On
/// the Kobo, `.adds` and the next three (`.adds/verso/data/settings.json`,
/// `.adds/kfmon/config/verso.ini`). Deeper names and names elsewhere don't
/// change classes.
fn spelling_checked(layout: Layout, rel: &[String]) -> usize {
    let checked = match (layout, rel.first()) {
        (Layout::Kindle, Some(first))
            if first.eq_ignore_ascii_case("extensions") || first.eq_ignore_ascii_case("documents") =>
        {
            2
        }
        (Layout::Kindle, Some(first)) if first.eq_ignore_ascii_case("verso") => 3,
        (Layout::Kobo, Some(first)) if first.eq_ignore_ascii_case(".adds") => 4,
        _ => 1,
    };
    checked.min(rel.len())
}

/// Whether `name` in `dir` reaches an entry that `dir` (as `list` reads
/// it) doesn't list under that spelling, ASCII case aside: a FAT short name
/// or a name with trailing dots. See `Files::alias`. (In `library::intake`,
/// shared with book destinations.)
pub(super) fn unlisted_alias(list: fn(&Path) -> io::Result<Vec<String>>, dir: &Path, name: &str) -> io::Result<bool> {
    intake::unlisted_alias(list, dir, name)
}

/// The names a folder lists.
pub(super) fn list_names(dir: &Path) -> io::Result<Vec<String>> {
    intake::list_names(dir)
}

/// The part file uploads write to, in `library::intake`.
pub(super) use crate::library::intake::UPLOAD_PART;

/// The shared name rules (`library::files::check_name`), plus no `.`, `..`,
/// or reserved internal upload-part names.
fn check_name(name: &str) -> Result<&str, Response> {
    let name = name.trim();
    if name.is_empty() {
        return Err(err(400, "Enter a name."));
    }
    if name == "." || name == ".." || intake::is_upload_part(name) {
        return Err(err(400, "That name isn't allowed."));
    }
    names::check_name(name).map_err(|e| err(400, &format!("{e:#}.")))?;
    Ok(name)
}

/// Splits a path from the page (`documents/Russian`, relative to the storage
/// root; a leading `/` is ignored) into its parts, refusing `.`, `..` and NUL.
fn parse_rel(raw: &str) -> Result<Vec<String>, Response> {
    if raw.contains('\0') {
        return Err(err(400, "Invalid path."));
    }
    let mut parts = Vec::new();
    for part in raw.split('/').filter(|p| !p.is_empty()) {
        if part == "." || part == ".." {
            return Err(err(400, "Paths can't contain . or .. parts."));
        }
        parts.push(part.to_owned());
    }
    Ok(parts)
}

fn join(rel: &[String]) -> String {
    rel.join("/")
}

/// An existing path, checked.
struct Target {
    /// As given, under the root.
    rel: Vec<String>,
    /// After following symlinks, under the root.
    canon_rel: Vec<String>,
    path: PathBuf,
    canon: PathBuf,
    class: Class,
    /// The path table it was classified by.
    layout: Layout,
    /// The path itself is a symlink.
    link: bool,
    /// What it is, following symlinks.
    dir: bool,
    len: u64,
}

impl Target {
    /// Can be renamed, moved or deleted.
    fn movable(&self, developer: bool) -> bool {
        self.class.writable(developer)
            && !holds_protected(self.layout, &self.rel)
            && !holds_protected(self.layout, &self.canon_rel)
    }

    fn name(&self) -> &str {
        self.rel.last().map_or("", String::as_str)
    }
}

/// Everything the Files API handlers need.
pub struct Files {
    root: PathBuf,
    store: Store,
    activity: Arc<dyn ActivitySink>,
    developer: bool,
    /// Which path table classifies the storage.
    layout: Layout,
    /// Set when a change may have touched a library folder: Done rescans.
    library_changed: Arc<AtomicBool>,
    /// Set when a change may have touched a dictionary folder.
    dictionaries_changed: Arc<AtomicBool>,
    /// `list_names`; tests list FAT-like folders.
    list: fn(&Path) -> io::Result<Vec<String>>,
}

impl Files {
    pub fn new(
        root: PathBuf,
        store: Store,
        activity: Arc<dyn ActivitySink>,
        developer: bool,
        library_changed: Arc<AtomicBool>,
        dictionaries_changed: Arc<AtomicBool>,
    ) -> Self {
        let layout = Layout::current();
        Self { root, store, activity, developer, layout, library_changed, dictionaries_changed, list: list_names }
    }
    /// Lists folders with `list` instead of reading them.
    #[cfg(test)]
    pub(super) fn listing_with(mut self, list: fn(&Path) -> io::Result<Vec<String>>) -> Self {
        self.list = list;
        self
    }

    /// Whether `name` in `dir` reaches an entry that `dir` lists under
    /// another spelling (ASCII case aside). Linux's FAT driver drops trailing
    /// dots (`verso.` is `verso`) and finds 8.3 short names (`EXTENS~1` is
    /// `extensions`); exFAT also folds case beyond ASCII. A name that is
    /// neither listed nor there is a new one.
    fn alias(&self, dir: &Path, name: &str) -> Result<bool, Response> {
        unlisted_alias(self.list, dir, name).map_err(|e| {
            log::warn!("web app: listing {}: {e}", dir.display());
            err(500, "Couldn't read that.")
        })
    }

    /// Refuses a path (`rel` under `base`) whose class-deciding parts
    /// (`spelling_checked`) are spelled in a way their folder doesn't list.
    /// Matched by name, `verso./data/settings.json` or `EXTENS~1/verso` on FAT
    /// storage would pass as user content. The page only sends listed names.
    /// Comparing protected folders by device and inode was the other way, but
    /// a FUSE layer (the Kindle's `/mnt/us` is `fuse.fsp`) may give one file
    /// a different inode number per name.
    fn check_spelling(&self, base: &Path, rel: &[String]) -> Result<(), Response> {
        let mut dir = base.to_path_buf();
        for name in &rel[..spelling_checked(self.layout, rel)] {
            if self.alias(&dir, name)? {
                log::info!("web app: refusing a name in {}: not spelled as listed", dir.display());
                return Err(err(400, "Use the name as the folder lists it."));
            }
            dir.push(name);
        }
        Ok(())
    }

    /// `check_spelling` for a new name in `folder`: an upload or rename to
    /// `voice.` would otherwise reach `voice`.
    fn check_new_name(&self, folder: &Target, name: &str) -> Result<(), Response> {
        let checked = |rel: &[String]| {
            let mut rel = rel.to_vec();
            rel.push(name.to_owned());
            spelling_checked(self.layout, &rel) == rel.len()
        };
        if (checked(&folder.rel) || checked(&folder.canon_rel)) && self.alias(&folder.canon, name)? {
            return Err(err(409, "Something with that name is already there."));
        }
        Ok(())
    }

    fn canon_root(&self) -> Result<PathBuf, Response> {
        fs::canonicalize(&self.root).map_err(|e| {
            log::warn!("web app: opening {}: {e}", self.root.display());
            err(500, &format!("Couldn't open the {}'s storage.", crate::platform::device_name()))
        })
    }

    /// Resolves an existing path: inside the root after following symlinks,
    /// and visible to this user.
    fn existing(&self, raw: &str) -> Result<Target, Response> {
        let rel = parse_rel(raw)?;
        let canon_root = self.canon_root()?;
        self.resolve(rel, &canon_root)
    }

    /// `existing` for parts already split, with the root resolved.
    fn resolve(&self, rel: Vec<String>, canon_root: &Path) -> Result<Target, Response> {
        let path = rel.iter().fold(self.root.clone(), |p, c| p.join(c));
        let link = match fs::symlink_metadata(&path) {
            Ok(meta) => meta.file_type().is_symlink(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(err(404, "That no longer exists.")),
            Err(e) => {
                log::warn!("web app: reading {}: {e}", path.display());
                return Err(err(500, "Couldn't read that."));
            }
        };
        // A broken link has nowhere to go: treated as missing.
        let canon = fs::canonicalize(&path).map_err(|_| err(404, "That no longer exists."))?;
        let Ok(inside) = canon.strip_prefix(canon_root) else {
            return Err(err(403, &format!("That is outside the {}'s storage.", crate::platform::device_name())));
        };
        let canon_rel: Vec<String> =
            inside.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        self.check_spelling(&self.root, &rel)?;
        if canon_rel != rel {
            self.check_spelling(canon_root, &canon_rel)?;
        }
        let class = classify(self.layout, &rel).stricter(classify(self.layout, &canon_rel));
        if !class.visible(self.developer) {
            return Err(err(404, "That no longer exists."));
        }
        let meta = fs::metadata(&canon).map_err(|_| err(404, "That no longer exists."))?;
        Ok(Target {
            rel,
            canon_rel,
            path,
            canon,
            class,
            layout: self.layout,
            link,
            dir: meta.is_dir(),
            len: meta.len(),
        })
    }

    /// An existing folder that new things may go in.
    fn writable_folder(&self, raw: &str) -> Result<Target, Response> {
        let folder = self.existing(raw)?;
        if !folder.dir {
            return Err(err(400, "Choose a folder."));
        }
        if !folder.class.writable(self.developer) {
            return Err(err(403, "This folder is read-only."));
        }
        Ok(folder)
    }

    /// A new name in `folder`: its class both ways must allow writing.
    fn child_class(folder: &Target, name: &str) -> Class {
        let with = |rel: &[String]| {
            let mut rel = rel.to_vec();
            rel.push(name.to_owned());
            classify(folder.layout, &rel)
        };
        with(&folder.rel).stricter(with(&folder.canon_rel))
    }

    /// `folder` and a new `name` in it, checked: the name's class must
    /// allow writing (`read_only` is that refusal's error) and no entry
    /// may hide under the name's other spellings. Returns the folder and
    /// the name's class.
    fn writable_child(&self, folder: Target, name: &str, read_only: &str) -> Result<(Target, Class), Response> {
        let class = Self::child_class(&folder, name);
        if !class.writable(self.developer) {
            return Err(err(403, read_only));
        }
        self.check_new_name(&folder, name)?;
        Ok((folder, class))
    }

    fn library_roots(&self) -> Vec<PathBuf> {
        collections::distinct_roots(&self.store.library_folders())
            .into_iter()
            .filter_map(|r| fs::canonicalize(r).ok())
            .collect()
    }

    fn dictionary_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.store.dictionary_dir()];
        roots.extend(self.store.dictionary_folders().folders);
        roots.into_iter().filter_map(|r| fs::canonicalize(r).ok()).collect()
    }

    /// Which of Verso's views a change at these (canonical) paths affects.
    /// Read before the change: a deleted library folder can't be resolved
    /// afterwards.
    fn affects(&self, paths: &[&Path]) -> Affects {
        let related =
            |roots: Vec<PathBuf>| paths.iter().any(|p| roots.iter().any(|r| p.starts_with(r) || r.starts_with(p)));
        Affects { library: related(self.library_roots()), dictionaries: related(self.dictionary_roots()) }
    }

    /// Has the dictionary service close the dictionaries at or under
    /// `paths` before they're deleted, as the Dictionaries tab does: open
    /// files are trouble on the Kindle's FUSE storage. Their ids and `.ifo`
    /// paths, to remove their cached indexes once they're gone.
    fn close_dictionaries(&self, paths: &[&Path]) -> Vec<(String, PathBuf)> {
        let service = self.store.dictionary_service.get();
        let folders = self.store.dictionary_folders();
        let catalog =
            match crate::dictionary::discover_catalog(&self.store.dictionary_dir(), &folders.folders, &[], &|| true) {
                Ok(catalog) => catalog,
                Err(e) => {
                    log::warn!("web app: discovering dictionaries before a delete: {e:#}");
                    return Vec::new();
                }
            };
        let inside =
            |d: &Path| paths.iter().any(|p| d.starts_with(p) || fs::canonicalize(d).is_ok_and(|d| d.starts_with(p)));
        catalog
            .dictionaries
            .into_iter()
            .filter(|d| inside(&d.path))
            .map(|d| {
                if let Some(service) = service {
                    service.close_sync(&d.id);
                }
                (d.id, d.path)
            })
            .collect()
    }

    /// Notes a write into Verso's live data (developer mode): Done offers
    /// Restart to apply, and the Books tab turns read-only.
    fn wrote(&self, classes: &[Class]) {
        if classes.contains(&Class::LiveData) {
            self.store.note_live_data_edit();
        }
    }

    /// Notes a change for Done: the library rescans, or the dictionary
    /// catalog.
    fn changed(&self, affects: Affects) {
        if affects.library {
            self.library_changed.store(true, Ordering::SeqCst);
        }
        if affects.dictionaries {
            self.dictionaries_changed.store(true, Ordering::SeqCst);
        }
    }

    /// Who needs a folder where it is, for the warnings in the page:
    /// `koreader` (KOReader's folders), `library` (a library folder, or one
    /// holding one) and `documents` (the Kindle's own). Empty for files and
    /// links: changing a link leaves what it points to alone.
    fn needs(target: &Target, library_roots: &[PathBuf]) -> Vec<&'static str> {
        let mut needs = Vec::new();
        if !target.dir || target.link {
            return needs;
        }
        let (rel, canon_rel) = (lower(&target.rel), lower(&target.canon_rel));
        let at = |p: &[&str]| is(&rel, p) || is(&canon_rel, p);
        if target.layout.koreader().iter().any(|p| at(p)) {
            needs.push("koreader");
        }
        if library_roots.iter().any(|r| r.starts_with(&target.canon)) {
            needs.push("library");
        }
        if target.layout == Layout::Kindle && at(&["documents"]) {
            needs.push("documents");
        }
        needs
    }

    /// Deleting the whole of KOReader or a library folder asks twice.
    fn ask_twice(needs: &[&str]) -> bool {
        needs.iter().any(|n| matches!(*n, "koreader" | "library"))
    }

    fn entry_json(&self, target: &Target, library_roots: &[PathBuf]) -> Value {
        let needs = Self::needs(target, library_roots);
        json!({
            "name": target.name(),
            "path": join(&target.rel),
            "dir": target.dir,
            "size": (!target.dir).then_some(target.len),
            "writable": target.movable(self.developer),
            // Shown with a lock.
            "readonly": !target.class.writable(self.developer),
            // Files go in, but it stays where it is (`documents`, a pinned
            // folder): shown with an info icon.
            "protected": target.class.writable(self.developer) && !target.movable(self.developer),
            "link": target.link,
            "twice": Self::ask_twice(&needs),
            "needs": needs,
        })
    }

    /// `GET /api/files?path=…[&hidden=1]`. The root and the library folders
    /// are resolved once, and an entry that isn't a link takes its real path
    /// from its folder's, so a large folder costs one `lstat` per entry.
    pub fn list(&self, request: &Request) -> Response {
        let canon_root = match self.canon_root() {
            Ok(root) => root,
            Err(response) => return response,
        };
        let folder = match parse_rel(&request.param("path").unwrap_or_default())
            .and_then(|rel| self.resolve(rel, &canon_root))
        {
            Ok(folder) => folder,
            Err(response) => return response,
        };
        if !folder.dir {
            return err(400, "That is a file, not a folder.");
        }
        let hidden = request.param("hidden").as_deref() == Some("1");
        let read = match fs::read_dir(&folder.path) {
            Ok(read) => read,
            Err(e) => {
                log::warn!("web app: listing {}: {e}", folder.path.display());
                return err(500, "Couldn't read this folder.");
            }
        };
        let library_roots = self.library_roots();
        let mut entries = Vec::new();
        for entry in read.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                log::info!("web app: skipping a name that isn't UTF-8 in {}", folder.path.display());
                continue;
            };
            if name.starts_with('.') && !hidden && !intake::is_upload_part(&name) {
                continue;
            }
            // Not followed: a link's own date, and everything else needs.
            let Ok(meta) = entry.metadata() else { continue };
            if intake::is_upload_part(&name) {
                if folder.class.writable(self.developer) && meta.is_file() {
                    remove_stale_part_file(&folder.canon.join(&name), &meta);
                }
                continue;
            }
            let mut rel = folder.rel.clone();
            rel.push(name);
            let child = if meta.file_type().is_symlink() {
                // Hidden classes, broken links and links out of the storage are left out.
                match self.resolve(rel, &canon_root) {
                    Ok(child) => child,
                    Err(_) => continue,
                }
            } else {
                match self.plain_child(&folder, rel, &meta) {
                    Some(child) => child,
                    None => continue,
                }
            };
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs());
            let mut value = self.entry_json(&child, &library_roots);
            value["modified"] = json!(modified);
            entries.push((child.dir, child.name().to_lowercase(), value));
        }
        entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut crumbs = vec![json!({ "name": crate::platform::device_name(), "path": "" })];
        for i in 0..folder.rel.len() {
            crumbs.push(json!({ "name": folder.rel[i], "path": join(&folder.rel[..=i]) }));
        }
        Response::json(
            200,
            &json!({
                "path": join(&folder.rel),
                "writable": folder.class.writable(self.developer),
                // Which reason the page gives for a read-only entry.
                "developer": self.developer,
                // Developer mode: changes here apply after a restart.
                "live": folder.class == Class::LiveData,
                "crumbs": crumbs,
                "entries": entries.into_iter().map(|(_, _, v)| v).collect::<Vec<_>>(),
                "shortcuts": self.shortcuts(&canon_root, &library_roots),
            }),
        )
    }

    /// An entry of `folder` that isn't a link, from its `lstat`: its real
    /// path is the folder's plus its name, so it needs no lookup of its own.
    /// None for a hidden class.
    fn plain_child(&self, folder: &Target, rel: Vec<String>, meta: &fs::Metadata) -> Option<Target> {
        let name = rel.last()?.clone();
        let mut canon_rel = folder.canon_rel.clone();
        canon_rel.push(name.clone());
        let class = classify(self.layout, &rel).stricter(classify(self.layout, &canon_rel));
        if !class.visible(self.developer) {
            return None;
        }
        Some(Target {
            path: folder.path.join(&name),
            canon: folder.canon.join(&name),
            rel,
            canon_rel,
            class,
            layout: self.layout,
            link: false,
            dir: meta.is_dir(),
            len: meta.len(),
        })
    }

    /// Books · Fonts · Dictionaries · Exports · Screenshots · Sleep pictures · Reports ·
    /// Everything, where they exist.
    fn shortcuts(&self, canon_root: &Path, library_roots: &[PathBuf]) -> Vec<Value> {
        let mut out = Vec::new();
        let books = library_roots.iter().find_map(|r| {
            let rel = r.strip_prefix(canon_root).ok()?;
            Some(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>())
        });
        let l10n = self.store.l10n();
        if let Some(books) = books {
            out.push(json!({ "label": l10n.t("web-files-shortcut-books"), "path": join(&books) }));
        }
        for (label, path) in [
            ("web-files-shortcut-fonts", "fonts".to_owned()),
            ("web-files-shortcut-dictionaries", self.layout.verso_path("verso/data/dictionaries")),
            ("web-files-shortcut-exports", self.layout.verso_path("verso/data/exports")),
            ("web-files-shortcut-screenshots", self.layout.verso_path("verso/data/screenshots")),
            ("web-files-shortcut-sleep", self.layout.verso_path("verso/sleep")),
            ("web-files-shortcut-reports", self.layout.verso_path("verso/reports")),
        ] {
            if self.root.join(&path).is_dir() {
                out.push(json!({ "label": l10n.t(label), "path": path }));
            }
        }
        out.push(json!({ "label": l10n.t("web-files-shortcut-everything"), "path": "" }));
        out
    }

    /// `GET /api/files/download?path=…`: always as an attachment, so an
    /// `.html` or `.svg` file never opens under the page's origin.
    pub fn download(&self, request: &Request) -> Response {
        let target = match self.existing(&request.param("path").unwrap_or_default()) {
            Ok(target) => target,
            Err(response) => return response,
        };
        if target.dir {
            return err(400, "Folders can't be downloaded.");
        }
        // Checked on the resolved path too, so a link to one is refused.
        if is_secret(self.layout, &target.rel) || is_secret(self.layout, &target.canon_rel) {
            return err(403, "This file holds passwords and can't be downloaded.");
        }
        match open_regular(&target.canon, true) {
            // The length of the file that was opened, even if it was replaced since.
            Ok(Some((file, len))) => Response::file(file, len, target.name()),
            Ok(None) => err(400, "Only regular files can be downloaded."),
            Err(e) => {
                log::warn!("web app: opening {} for download: {e}", target.path.display());
                err(500, "Couldn't open the file.")
            }
        }
    }

    /// `GET /api/files/info?path=…`: what a delete would remove, for the
    /// question in the page.
    pub fn info(&self, request: &Request, stop: &Stop) -> Response {
        let target = match self.existing(&request.param("path").unwrap_or_default()) {
            Ok(target) => target,
            Err(response) => return response,
        };
        let (mut files, mut folders, mut bytes, mut more) = (0u64, 0u64, 0u64, false);
        if target.dir && !target.link {
            let mut stack = vec![target.path.clone()];
            'walk: while let Some(dir) = stack.pop() {
                let Ok(read) = fs::read_dir(&dir) else { continue };
                if stop.check().is_err() {
                    return err(503, "Wi-Fi transfer is stopping.");
                }
                for entry in read.flatten() {
                    if files + folders >= COUNT_LIMIT {
                        more = true;
                        break 'walk;
                    }
                    let Ok(kind) = entry.file_type() else { continue };
                    if kind.is_dir() {
                        folders += 1;
                        stack.push(entry.path());
                    } else {
                        files += 1;
                        bytes += entry.metadata().map_or(0, |m| m.len());
                    }
                }
            }
        } else {
            files = 1;
            bytes = target.len;
        }
        let mut value = self.entry_json(&target, &self.library_roots());
        value["files"] = json!(files);
        value["folders"] = json!(folders);
        value["bytes"] = json!(bytes);
        value["more"] = json!(more);
        Response::json(200, &value)
    }

    /// The checks an upload passes before any of its body is read: the
    /// destination folder, the file name, what is there now and free space
    /// for `size` bytes. Shared with `GET /api/files/check`, which the page
    /// asks first: an answer sent before a large body is read can reach the
    /// browser as a reset connection instead of the answer.
    fn plan_upload(
        &self,
        raw: &str,
        size: u64,
        overwrite: bool,
    ) -> Result<(Target, String, PathBuf, Reservation), Response> {
        let rel = parse_rel(raw)?;
        let Some((name, parent)) = rel.split_last() else {
            return Err(err(400, "Missing file name."));
        };
        let name = check_name(name)?.to_owned();
        let folder = self.writable_folder(&join(parent))?;
        let (folder, _) = self.writable_child(folder, &name, "This folder is read-only.")?;
        let target = folder.canon.join(&name);
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.is_dir() => return Err(err(409, "A folder with that name is already there.")),
            Ok(meta) if !meta.is_file() => return Err(err(409, "Something with that name is already there.")),
            Ok(_) if !overwrite => return Err(conflict("A file with that name is already there.")),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(write_error("Couldn't check the name", e)),
        }
        let reserved = self.store.space().reserve(&folder.canon, size).map_err(intake_error)?;
        Ok((folder, name, target, reserved))
    }

    /// `GET /api/files/check?path=…&size=…[&overwrite=1]`: `200` if a `PUT`
    /// with these would be taken, or the answer it would get.
    pub fn check_upload(&self, request: &Request) -> Response {
        let Some(size) = request.param("size").and_then(|s| s.parse::<u64>().ok()) else {
            return err(400, "Missing size.");
        };
        let overwrite = request.param("overwrite").as_deref() == Some("1");
        match self.plan_upload(&request.param("path").unwrap_or_default(), size, overwrite) {
            Ok(_) => Response::json(200, &json!({ "ok": true })),
            Err(response) => response,
        }
    }

    /// `PUT /api/files?path=…[&overwrite=1]`: `path` names the new file.
    /// An existing file is replaced only with `overwrite=1` (`409` otherwise).
    pub fn upload(&self, request: &Request, body: &mut Body<'_>) -> Response {
        let overwrite = request.param("overwrite").as_deref() == Some("1");
        let raw = request.param("path").unwrap_or_default();
        let (folder, name, target, mut reserved) = match self.plan_upload(&raw, request.content_length, overwrite) {
            Ok(plan) => plan,
            Err(response) => return response,
        };

        let guard = UploadGuard::start(&*self.activity, name.clone());
        // A hidden part name: it never shows up in a listing, and a 255-byte
        // name still fits. One left by a crash is removed by a later listing.
        let mut part = match intake::create_part(&folder.canon, UPLOAD_PART) {
            Ok(part) => part,
            Err(e) => return write_error("Couldn't start saving the file", e),
        };
        if let Err(response) = receive(body, &mut part, &mut vec![0u8; BUFFER], "the file", &mut reserved, |_| {}) {
            return response;
        }
        let finished = if overwrite {
            // The overwrite was asked for; rename replaces in one step.
            match fs::symlink_metadata(&target) {
                Ok(meta) if !meta.is_file() => return err(409, "Something with that name is already there."),
                _ => part.finish(&target),
            }
        } else {
            part.try_finish_noreplace(&target)
        };
        match finished {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return conflict("A file with that name is already there.");
            }
            Err(e) => return write_error("Couldn't save the file", e),
        }
        self.wrote(&[Self::child_class(&folder, &name)]);
        self.changed(self.affects(&[&target]));
        let folder_name = folder.rel.last().cloned().unwrap_or_else(|| crate::platform::device_name().into());
        guard.finish(Activity::Received { name: name.clone(), folder: folder_name });
        log::info!("web app: received {} (files)", target.display());
        let mut rel = folder.rel.clone();
        rel.push(name);
        match self.existing(&join(&rel)) {
            Ok(saved) => Response::json(201, &self.entry_json(&saved, &self.library_roots())),
            Err(_) => Response::json(201, &json!({ "path": join(&rel) })),
        }
    }

    /// `POST /api/files/mkdir` with `{"path": parent, "name": …}`
    pub fn mkdir(&self, body: &mut Body<'_>) -> Response {
        #[derive(serde::Deserialize)]
        struct Input {
            path: String,
            name: String,
        }
        let input: Input = match read_input(body) {
            Ok(input) => input,
            Err(response) => return response,
        };
        let name = match check_name(&input.name) {
            Ok(name) => name.to_owned(),
            Err(response) => return response,
        };
        let folder = match self.writable_folder(&input.path) {
            Ok(folder) => folder,
            Err(response) => return response,
        };
        let (folder, class) = match self.writable_child(folder, &name, "This folder is read-only.") {
            Ok(child) => child,
            Err(response) => return response,
        };
        let target = folder.canon.join(&name);
        match fs::create_dir(&target) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return err(409, "That name is already taken."),
            Err(e) => return write_error("Couldn't create the folder", e),
        }
        self.wrote(&[class]);
        self.changed(self.affects(&[&target]));
        let mut rel = folder.rel.clone();
        rel.push(name);
        Response::json(201, &json!({ "path": join(&rel) }))
    }

    /// Something that may be renamed, moved or deleted.
    fn movable(&self, raw: &str) -> Result<Target, Response> {
        let target = self.existing(raw)?;
        if target.rel.is_empty() {
            return Err(err(
                403,
                &format!("The {}'s storage itself can't be changed.", crate::platform::device_name()),
            ));
        }
        if !target.movable(self.developer) {
            return Err(err(
                403,
                &if target.class.writable(self.developer) {
                    format!(
                        "Verso and the {} need this folder; it can't be renamed, moved or deleted.",
                        crate::platform::device_name()
                    )
                } else {
                    "This is read-only.".to_owned()
                },
            ));
        }
        Ok(target)
    }

    /// `POST /api/files/rename` with `{"path": …, "name": …}`
    pub fn rename(&self, body: &mut Body<'_>) -> Response {
        #[derive(serde::Deserialize)]
        struct Input {
            path: String,
            name: String,
        }
        let input: Input = match read_input(body) {
            Ok(input) => input,
            Err(response) => return response,
        };
        let source = match self.movable(&input.path) {
            Ok(source) => source,
            Err(response) => return response,
        };
        let name = match check_name(&input.name) {
            Ok(name) => name.to_owned(),
            Err(response) => return response,
        };
        let parent_rel = &source.rel[..source.rel.len() - 1];
        let parent = match self.writable_folder(&join(parent_rel)) {
            Ok(parent) => parent,
            Err(response) => return response,
        };
        if name == source.name() {
            return Response::json(200, &self.entry_json(&source, &self.library_roots()));
        }
        let read_only = format!("That name belongs to Verso or the {}.", crate::platform::device_name());
        let (parent, class) = match self.writable_child(parent, &name, &read_only) {
            Ok(child) => child,
            Err(response) => return response,
        };
        let from = parent.canon.join(source.name());
        let to = parent.canon.join(&name);
        if name.to_lowercase() != source.name().to_lowercase() {
            return self.finish_move(&from, &to, &parent.rel, &name, [source.class, class], intake::rename_noreplace);
        }
        // Only the letter case changes: refused only if storage that tells
        // case apart has both names.
        match (self.list)(&parent.canon) {
            Ok(listed) if listed.contains(&name) => err(409, "That name is already taken there."),
            Ok(_) => self.finish_move(&from, &to, &parent.rel, &name, [source.class, class], recase),
            Err(e) => {
                log::warn!("web app: listing {}: {e}", parent.canon.display());
                err(500, "Couldn't read that.")
            }
        }
    }

    /// `POST /api/files/move` with `{"path": …, "to": folder}`
    pub fn move_to(&self, body: &mut Body<'_>) -> Response {
        #[derive(serde::Deserialize)]
        struct Input {
            path: String,
            to: String,
        }
        let input: Input = match read_input(body) {
            Ok(input) => input,
            Err(response) => return response,
        };
        let source = match self.movable(&input.path) {
            Ok(source) => source,
            Err(response) => return response,
        };
        let destination = match self.writable_folder(&input.to) {
            Ok(destination) => destination,
            Err(response) => return response,
        };
        let parent_rel = &source.rel[..source.rel.len() - 1];
        let parent = match self.existing(&join(parent_rel)) {
            Ok(parent) => parent,
            Err(response) => return response,
        };
        if destination.canon == parent.canon {
            return err(400, "It's already in that folder.");
        }
        if source.dir && !source.link && destination.canon.starts_with(&source.canon) {
            return err(400, "A folder can't be moved inside itself.");
        }
        let name = source.name().to_owned();
        let (destination, class) = match self.writable_child(destination, &name, "That folder is read-only.") {
            Ok(child) => child,
            Err(response) => return response,
        };
        let from = parent.canon.join(&name);
        let to = destination.canon.join(&name);
        self.finish_move(&from, &to, &destination.rel, &name, [source.class, class], intake::rename_noreplace)
    }

    /// Renames `from` to `to` with `rename`; `classes` are the source's
    /// and the new path's.
    fn finish_move(
        &self,
        from: &Path,
        to: &Path,
        folder: &[String],
        name: &str,
        classes: [Class; 2],
        rename: fn(&Path, &Path) -> io::Result<()>,
    ) -> Response {
        let affects = self.affects(&[from, to]);
        match rename(from, to) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return err(409, "That name is already taken there."),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return err(404, "That no longer exists."),
            Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
                return err(400, "That can't be moved to another storage area.");
            }
            Err(e) => return write_error("Couldn't move it", e),
        }
        log::info!("web app: moved {} → {}", from.display(), to.display());
        self.wrote(&classes);
        self.changed(affects);
        let mut rel = folder.to_vec();
        rel.push(name.to_owned());
        match self.existing(&join(&rel)) {
            Ok(moved) => Response::json(200, &self.entry_json(&moved, &self.library_roots())),
            Err(_) => Response::json(200, &json!({ "path": join(&rel) })),
        }
    }

    /// `DELETE /api/files?path=…[&confirm=2]`: KOReader and library folders
    /// need `confirm=2` (asked twice in the page), `428` otherwise.
    pub fn delete(&self, request: &Request, stop: &Stop) -> Response {
        let target = match self.movable(&request.param("path").unwrap_or_default()) {
            Ok(target) => target,
            Err(response) => return response,
        };
        if Self::ask_twice(&Self::needs(&target, &self.library_roots()))
            && request.param("confirm").as_deref() != Some("2")
        {
            return Response::json(428, &json!({ "error": "This folder needs a second confirmation.", "twice": true }));
        }
        let parent_rel = &target.rel[..target.rel.len() - 1];
        let parent = match self.existing(&join(parent_rel)) {
            Ok(parent) => parent,
            Err(response) => return response,
        };
        // The entry itself, never what a link points to.
        let path = parent.canon.join(target.name());
        let affects = self.affects(&[&target.canon, &path]);
        let closed = if affects.dictionaries { self.close_dictionaries(&[&target.canon, &path]) } else { Vec::new() };
        let removed = if target.dir && !target.link { remove_tree(&path, stop) } else { fs::remove_file(&path) };
        // Even a partial delete changed things.
        self.wrote(&[target.class]);
        self.changed(affects);
        // As in the Dictionaries tab: closed again once gone, in case a
        // lookup opened one meanwhile, and then the cached index goes.
        let cache = self.store.dictionary_cache();
        for (id, ifo) in closed.iter().filter(|(_, ifo)| !ifo.exists()) {
            if let Some(service) = self.store.dictionary_service.get() {
                service.close_sync(id);
            }
            crate::dictionary::remove_cache(ifo, &cache);
        }
        match removed {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => return err(404, "That no longer exists."),
            Err(e) => {
                log::warn!("web app: deleting {}: {e}", path.display());
                return err(500, &format!("Couldn't delete it completely: {e}"));
            }
        }
        log::info!("web app: deleted {} (files)", path.display());
        self.activity.push(Activity::Deleted { name: target.name().to_owned() });
        Response::json(200, &json!({ "ok": true }))
    }
}

/// `fs::remove_dir_all` that gives up when the server stops: a large
/// folder takes a while on the Kindle's storage, and Done waits for it.
/// Walks with its own stack, not recursion: connection threads have little
/// stack, and folders can nest a thousand deep.
fn remove_tree(root: &Path, stop: &Stop) -> io::Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.last() {
        let mut subdirs = Vec::new();
        for entry in fs::read_dir(dir)? {
            stop.check()?;
            let entry = entry?;
            // Not followed: a link inside goes, not what it points to.
            if entry.file_type()?.is_dir() {
                subdirs.push(entry.path());
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        // Emptied: gone. Otherwise looked at again once its folders are.
        if subdirs.is_empty() {
            fs::remove_dir(dir)?;
            stack.pop();
        } else {
            stack.extend(subdirs);
        }
    }
    Ok(())
}

/// Renames `from` to `to`, a name that differs only in letter case.
/// Storage that doesn't tell case apart (the Kindle's) finds `to` taken by
/// `from` itself, so the name changes through a temporary one.
fn recase(from: &Path, to: &Path) -> io::Result<()> {
    match intake::rename_noreplace(from, to) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        done => return done,
    }
    let step = from.with_file_name(".verso-rename");
    intake::rename_noreplace(from, &step)?;
    fs::rename(&step, to).inspect_err(|_| {
        let _ = fs::rename(&step, from);
    })
}

#[derive(Clone, Copy)]
struct Affects {
    library: bool,
    dictionaries: bool,
}

/// Opens `path` without blocking on FIFOs or other special files, and verifies
/// the opened descriptor is a regular file. `Ok(None)` means it is not regular.
/// Without `follow_links`, a link as the last component fails with `ELOOP`.
pub(super) fn open_regular(path: &Path, follow_links: bool) -> io::Result<Option<(File, u64)>> {
    use std::os::unix::fs::OpenOptionsExt;
    let flags = if follow_links { libc::O_NONBLOCK } else { libc::O_NONBLOCK | libc::O_NOFOLLOW };
    let file = fs::OpenOptions::new().read(true).custom_flags(flags).open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Ok(None);
    }
    Ok(Some((file, meta.len())))
}

/// Removes a part file that no upload has written to for a long time,
/// logging it; one this process is writing stays, whatever its date.
fn remove_stale_part_file(path: &Path, meta: &fs::Metadata) {
    let age = meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok());
    if age.is_none_or(|age| age < STALE_PART_AGE) {
        return;
    }
    match intake::remove_stale_part(path) {
        Ok(true) => log::info!("web app: removed an unfinished upload, {}", path.display()),
        Ok(false) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("web app: removing {}: {e}", path.display()),
    }
}

/// How long a part file may go unwritten before a listing removes it. A
/// running upload writes at least every `STALL`.
const STALE_PART_AGE: Duration = Duration::from_secs(10 * 60);
const _: () = assert!(STALE_PART_AGE.as_secs() > 4 * STALL.as_secs());

/// A file of that name is there: the page offers to replace it.
fn conflict(message: &str) -> Response {
    Response::json(409, &json!({ "error": message, "exists": true }))
}

fn read_input<T: serde::de::DeserializeOwned>(body: &mut Body<'_>) -> Result<T, Response> {
    read_json(body, 8192, "Unexpected request.")
}

/// The simulator's Files root (VERSO_SIM_FILES, or a folder in the temporary
/// folder), never `/`. A new one gets a small Kindle-like layout.
#[cfg(not(any(feature = "kindle", feature = "kobo")))]
pub fn simulator_root() -> PathBuf {
    if let Some(root) = std::env::var_os("VERSO_SIM_FILES") {
        return PathBuf::from(root);
    }
    let root = std::env::temp_dir().join("verso-simulator-files");
    if !root.exists() {
        for dir in [
            "documents",
            "fonts",
            "screenshots",
            "koreader",
            "extensions/verso",
            "verso/data/dictionaries",
            "verso/sleep",
        ] {
            let _ = fs::create_dir_all(root.join(dir));
        }
        let _ = fs::create_dir_all(root.join("verso/data/exports"));
        let _ = fs::write(root.join("verso/data/settings.json"), "{}\n");
        let _ = fs::write(root.join("verso/verso.log"), "");
    }
    root
}

#[cfg(test)]
mod tests;
