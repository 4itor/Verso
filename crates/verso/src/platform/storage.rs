//! Where things live on the device, and how its storage behaves. Every
//! device path outside `platform/` comes from [`paths`]; the `VERSO_*`
//! development overrides stay with the code that reads each path.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::Result;

/// The device's folders. Built once per process.
#[derive(Clone, Debug)]
pub struct DevicePaths {
    /// The user's storage (`/mnt/us`): setup walks it for books, folders are
    /// shown relative to it. On the desktop `$VERSO_STORAGE` plays it when
    /// set; None otherwise.
    pub storage: Option<PathBuf>,
    /// The same storage under another mount (`/mnt/base-us`, the ext4
    /// partition under the Kindle's FUSE `/mnt/us`). KOReader can name
    /// folders through it; [`on_storage`] spells them under `storage`.
    pub storage_alias: Option<PathBuf>,
    /// The root that release components install relative to; None in the
    /// simulator and in unit tests (also those built for the Kindle, which
    /// must not touch its real state).
    pub install_root: Option<PathBuf>,
    /// The library folders before the user changes them.
    pub library_folders: Vec<PathBuf>,
    /// Folders of `storage` that belong to the device or to apps, lowercase:
    /// the library scan and setup's discovery skip them when a library folder
    /// is the storage root itself (`library::discovery::is_app_folder`).
    /// Elsewhere such names are ordinary folders, as the Kindle's are on a
    /// Kobo, whose library is the whole storage.
    pub app_folders: &'static [&'static str],
    /// The folder picker never goes above `browse_root` and starts at
    /// `browse_start`.
    pub browse_root: PathBuf,
    pub browse_start: PathBuf,
    /// Verso's data folder.
    pub data: PathBuf,
    /// Word-form packs.
    pub wordforms: PathBuf,
    /// Downloaded dictionary packs, one folder each, outside `data` so
    /// backups stay small (they can be downloaded again).
    pub dictionary_downloads: PathBuf,
    /// crengine's CSS files and `hyph/` patterns.
    pub engine_data: PathBuf,
    /// crengine's document cache.
    pub cache: PathBuf,
    /// Folders scanned for fonts.
    pub font_dirs: Vec<PathBuf>,
    /// The folder in `font_dirs` whose subfolders are font packs, installed
    /// from Settings → Updates & downloads → Downloads as
    /// `verso/fonts/<pack>/`: each is scanned too. Only Verso's own folder:
    /// subfolders of the user's `/mnt/us/fonts` would register fonts nobody
    /// set up and lay every book out again.
    pub font_packs: Option<PathBuf>,
    /// The device's own font folder in `font_dirs`: the font menus list
    /// only the fonts from it they know (`screens::text_sheet`).
    pub system_fonts: Option<PathBuf>,
    /// The Scripts download's folder (`fonts-scripts`): the interface falls
    /// back to it for scripts the Kindle lacks, and the font menus list its
    /// fonts only over a book in their script.
    pub script_fonts: Option<PathBuf>,
    /// KOReader's folder, where it would be installed; None where there is
    /// no KOReader to import from (the simulator).
    pub koreader: Option<PathBuf>,
    /// The device store's own book folder, whose extensionless books Verso
    /// shows as read-only EPUBs: the Kobo's `.kobo/kepub`. None where the
    /// device has no such store; read it through [`store_books`], which
    /// honors the development and test overrides.
    pub store_books: Option<PathBuf>,
    /// Scratch files that must not outlive a reboot (crash markers).
    pub temp: PathBuf,
    /// The user's sleep pictures, and the copies prepared for the screen.
    pub sleep: PathBuf,
    pub sleep_cache: PathBuf,
}

impl DevicePaths {
    /// Verso's own folder on a device (`/mnt/us/verso`, `.adds/verso`):
    /// the one above `data`, holding the binary, `bin/`, `tools/` and
    /// `ssh/`.
    pub fn app(&self) -> &Path {
        self.data.parent().unwrap_or(&self.data)
    }
}

/// This device's folders.
pub fn paths() -> &'static DevicePaths {
    static PATHS: LazyLock<DevicePaths> = LazyLock::new(device);
    &PATHS
}

/// The folder holding the device store's own books, if it has one
/// ([`DevicePaths::store_books`]). `$VERSO_STORE_BOOKS` names one on desktop
/// builds, for development and the simulator, like `VERSO_KOREADER`; tests
/// override it per thread with [`override_store_books`]. Read through this
/// rather than the field: the overrides don't change [`paths`].
pub fn store_books() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = STORE_BOOKS.with(|dir| dir.borrow().clone()) {
        return Some(dir);
    }
    #[cfg(feature = "desktop")]
    if let Some(dir) = std::env::var_os("VERSO_STORE_BOOKS") {
        return Some(PathBuf::from(dir));
    }
    paths().store_books.clone()
}

#[cfg(test)]
thread_local! {
    /// The store-books folder for this thread, so tests can exercise store
    /// books in a desktop build, which has none.
    static STORE_BOOKS: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Overrides the store-books folder for this thread until the returned guard
/// drops, for tests: [`store_books`] returns it, so `BookFormat` and sync
/// see the folder a Kobo would have.
#[cfg(test)]
#[must_use = "the override ends when the guard drops"]
pub fn override_store_books(dir: impl Into<PathBuf>) -> StoreBooksOverride {
    let previous = STORE_BOOKS.with(|slot| slot.replace(Some(dir.into())));
    StoreBooksOverride(previous)
}

/// Restores the thread's previous store-books folder when dropped; see
/// [`override_store_books`].
#[cfg(test)]
pub struct StoreBooksOverride(Option<PathBuf>);

#[cfg(test)]
impl Drop for StoreBooksOverride {
    fn drop(&mut self) {
        STORE_BOOKS.with(|slot| slot.replace(self.0.take()));
    }
}

#[cfg(feature = "kobo")]
fn device() -> DevicePaths {
    let mut paths = kobo(Path::new("/mnt/onboard"));
    // Unit tests built for the Kobo must not touch its real state.
    if cfg!(test) {
        paths.install_root = None;
    }
    paths
}

/// The Kobo's folders on its storage at `onboard`. Verso keeps everything in
/// `.adds/verso`, the usual place for apps (KOReader is in `.adds/koreader`);
/// the library is the whole storage, whose dot folders the scan skips.
/// Components install relative to `.adds`, so `verso/` is that folder.
#[cfg(any(feature = "kobo", test))]
pub(crate) fn kobo(onboard: &Path) -> DevicePaths {
    let adds = onboard.join(".adds");
    let verso = adds.join("verso");
    DevicePaths {
        storage: Some(onboard.into()),
        storage_alias: None,
        install_root: Some(adds.clone()),
        library_folders: vec![onboard.into()],
        // Its apps keep to dot folders, which the scan skips anyway.
        app_folders: &["fonts", "lost+found"],
        browse_root: onboard.into(),
        browse_start: onboard.into(),
        data: verso.join("data"),
        wordforms: verso.join("wordforms"),
        dictionary_downloads: verso.join("dictionaries"),
        engine_data: verso.join("data/cre"),
        cache: verso.join("cache"),
        // Kobo's own folder for sideloaded fonts.
        font_dirs: vec![verso.join("fonts"), onboard.join("fonts")],
        font_packs: Some(verso.join("fonts")),
        // No system font folder in `font_dirs` on the Kobo.
        system_fonts: None,
        script_fonts: Some(verso.join("fonts/scripts")),
        koreader: Some(adds.join("koreader")),
        store_books: Some(onboard.join(".kobo/kepub")),
        temp: "/tmp".into(),
        sleep: verso.join("sleep"),
        sleep_cache: verso.join("cache/sleep"),
    }
}

/// The Kindle's own and its apps' folders in `/mnt/us`.
#[cfg(not(feature = "kobo"))]
const KINDLE_APP_FOLDERS: [&str; 12] = [
    "system",
    "extensions",
    "koreader",
    "verso",
    "fonts",
    "audible",
    "voice",
    "screenshots",
    "lost+found",
    "mrpackages",
    "libkh",
    // KPM's database and unpacked packages, Verso's guide and licenses among them.
    "kmc",
];

#[cfg(feature = "kindle")]
fn device() -> DevicePaths {
    let us = Path::new("/mnt/us");
    DevicePaths {
        storage: Some(us.into()),
        storage_alias: Some("/mnt/base-us".into()),
        install_root: (!cfg!(test)).then(|| us.into()),
        library_folders: vec![us.join("documents")],
        app_folders: &KINDLE_APP_FOLDERS,
        browse_root: us.into(),
        browse_start: us.into(),
        data: us.join("verso/data"),
        wordforms: us.join("verso/wordforms"),
        dictionary_downloads: us.join("verso/dictionaries"),
        engine_data: us.join("verso/data/cre"),
        cache: us.join("verso/cache"),
        font_dirs: vec![us.join("verso/fonts"), "/usr/java/lib/fonts".into(), us.join("fonts")],
        font_packs: Some(us.join("verso/fonts")),
        system_fonts: Some("/usr/java/lib/fonts".into()),
        script_fonts: Some(us.join("verso/fonts/scripts")),
        koreader: Some(us.join("koreader")),
        store_books: None,
        temp: "/tmp".into(),
        sleep: us.join("verso/sleep"),
        sleep_cache: us.join("verso/cache/sleep"),
    }
}

#[cfg(feature = "desktop")]
fn device() -> DevicePaths {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let storage = std::env::var_os("VERSO_STORAGE").map(|s| {
        let p = PathBuf::from(s);
        let abs = if p.is_relative() { std::env::current_dir().map_or(p.clone(), |cwd| cwd.join(&p)) } else { p };
        crate::library::collections::normalize(&abs)
    });
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.clone().unwrap_or_default().join(".local/share"));
    DevicePaths {
        library_folders: vec![storage.as_ref().map_or_else(|| repo.join("testbooks"), |s| s.join("documents"))],
        storage,
        storage_alias: None,
        install_root: None,
        // `$VERSO_STORAGE` plays the Kindle's storage.
        app_folders: &KINDLE_APP_FOLDERS,
        browse_root: "/".into(),
        browse_start: home.unwrap_or_else(|| "/".into()),
        data: data_home.join("verso"),
        // The packs `scripts/build-wordforms.sh` writes.
        wordforms: repo.join("target/wordforms"),
        dictionary_downloads: data_home.join("verso-dictionaries"),
        engine_data: repo.join("third_party/crengine/cr3gui/data"),
        cache: std::env::temp_dir().join("verso-cache"),
        font_dirs: vec![
            repo.join("assets/fonts"),
            repo.join("assets/fonts/sim-scripts"),
            repo.join("assets/font-packs/scripts"),
            "/usr/share/fonts/liberation-serif-fonts".into(),
            "/usr/share/fonts/liberation-mono-fonts".into(),
        ],
        font_packs: None,
        // Stand-ins for the Kindle's script fonts, under the same names.
        system_fonts: Some(repo.join("assets/fonts/sim-scripts")),
        script_fonts: Some(repo.join("assets/font-packs/scripts")),
        koreader: None,
        store_books: None,
        temp: std::env::temp_dir().join("verso-simulator"),
        // Inside Verso's own folders, not loose in the XDG data folder.
        sleep: data_home.join("verso/sleep"),
        sleep_cache: std::env::temp_dir().join("verso-cache/sleep"),
    }
}

/// `path` spelled under the storage (`DevicePaths::storage`) when it names
/// a place through `storage_alias`, so one folder has one path: two
/// spellings would list it twice and scan its books twice.
pub fn on_storage(path: &Path) -> PathBuf {
    let p = paths();
    respelled(path, p.storage.as_deref(), p.storage_alias.as_deref())
}

fn respelled(path: &Path, storage: Option<&Path>, alias: Option<&Path>) -> PathBuf {
    match (storage, alias.and_then(|alias| path.strip_prefix(alias).ok())) {
        (Some(storage), Some(rest)) if rest.as_os_str().is_empty() => storage.to_path_buf(),
        (Some(storage), Some(rest)) => storage.join(rest),
        _ => path.to_path_buf(),
    }
}

/// Flushes data written under `dir` to its storage. On the Kindle,
/// `syncfs(fd)` on FUSE is a no-op on Linux < 5.13 (PW4 4.1, Oasis 3 /
/// PW5 4.9) and whenever Amazon's FUSE daemon omits `FUSE_SYNCFS`, so
/// `sync(2)` flushes the backing filesystem. On Linux desktop, `syncfs(dir)`
/// avoids syncing unrelated host disks.
pub fn sync_storage(dir: &Path) -> Result<()> {
    #[cfg(all(feature = "desktop", target_os = "linux"))]
    {
        use std::os::fd::AsRawFd;
        let folder = std::fs::File::open(dir)?;
        // SAFETY: folder is a valid open file descriptor for the duration of the call.
        if unsafe { libc::syncfs(folder.as_raw_fd()) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    }
    #[cfg(not(all(feature = "desktop", target_os = "linux")))]
    {
        let _ = dir;
        // SAFETY: sync(2) takes no arguments and cannot fail.
        unsafe { libc::sync() };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_storage_alias_is_spelled_under_the_storage() {
        let (us, base) = (Some(Path::new("/mnt/us")), Some(Path::new("/mnt/base-us")));
        for (path, expected) in [
            ("/mnt/base-us/FB2", "/mnt/us/FB2"),
            ("/mnt/base-us", "/mnt/us"),
            ("/mnt/us/FB2", "/mnt/us/FB2"),
            // Whole components only.
            ("/mnt/base-usb/FB2", "/mnt/base-usb/FB2"),
        ] {
            assert_eq!(respelled(Path::new(path), us, base), Path::new(expected), "{path}");
        }
        assert_eq!(respelled(Path::new("/mnt/base-us/FB2"), us, None), Path::new("/mnt/base-us/FB2"));
    }

    #[test]
    fn kobo_keeps_verso_in_its_app_folder_and_reads_books_from_all_storage() {
        let onboard = Path::new("/mnt/onboard");
        let p = kobo(onboard);
        assert_eq!(p.storage.as_deref(), Some(onboard));
        assert_eq!(p.library_folders, [onboard]);
        assert!(!p.app_folders.contains(&"extensions"), "the Kindle's folder names are the user's on a Kobo");
        assert_eq!((p.browse_root.as_path(), p.browse_start.as_path()), (onboard, onboard));
        let verso = Path::new("/mnt/onboard/.adds/verso");
        for dir in [&p.data, &p.wordforms, &p.dictionary_downloads, &p.engine_data, &p.cache, &p.sleep, &p.sleep_cache]
        {
            assert!(dir.starts_with(verso), "{}", dir.display());
        }
        assert_eq!(p.font_packs.as_deref(), Some(verso.join("fonts").as_path()));
        assert_eq!(p.koreader.as_deref(), Some(Path::new("/mnt/onboard/.adds/koreader")));
        assert_eq!(p.store_books.as_deref(), Some(Path::new("/mnt/onboard/.kobo/kepub")));
        assert_eq!(p.install_root.as_deref(), Some(Path::new("/mnt/onboard/.adds")));
        assert_eq!(p.app(), verso, "components installed to verso/ are Verso's folder");
    }
}
