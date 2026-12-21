//! Problem and crash reports.
//!
//! Reports are built by `verso/tools/report.sh` (POSIX sh + BusyBox awk) so the
//! same script works from Settings, from KUAL when Verso can't start, and from
//! the launcher after a crash.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};

use crate::platform::Waker;
use crate::update::Paths;

/// A crash report written since the user last dismissed one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashNotice {
    /// File name under `verso/reports/`, e.g. `crash-20261122-123000.txt`.
    pub filename: String,
}

impl CrashNotice {
    /// Where the user finds the report over USB ([`shown_path`]).
    pub fn display_path(&self) -> String {
        shown_path(&self.filename)
    }
}

/// The report `filename` as the user finds it over USB, from the root of
/// the device's storage: `verso/reports/…` on the Kindle,
/// `.adds/verso/reports/…` on the Kobo.
pub fn shown_path(filename: &str) -> String {
    shown_path_in(crate::platform::storage::paths(), filename)
}

/// [`shown_path`] with `paths`. Verso's folder outside the storage (the
/// simulator's) shows as the Kindle's.
fn shown_path_in(paths: &crate::platform::storage::DevicePaths, filename: &str) -> String {
    let app = paths.storage.as_deref().and_then(|s| paths.app().strip_prefix(s).ok());
    let app = app.map_or("verso".into(), |a| a.to_string_lossy());
    format!("{app}/reports/{filename}")
}

/// Where crash and problem reports live (`<storage_root>/verso/reports`).
pub fn reports_dir(data: &Path) -> PathBuf {
    Paths::for_device(data).root.join("verso/reports")
}

/// The marker file recording the newest crash report already seen by the user.
fn seen_path(data: &Path) -> PathBuf {
    data.join("crash-seen.txt")
}

/// Returns the newest crash report if the user hasn't dismissed it yet.
pub fn newest_unseen_crash(data: &Path) -> Option<CrashNotice> {
    let dir = reports_dir(data);
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut crashes: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if name.starts_with("crash-") && name.ends_with(".txt") && e.file_type().ok()?.is_file() {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    // Filenames are crash-YYYYMMDD-HHMMSS[_NN].txt; reverse lexical order is newest first.
    crashes.sort();
    let newest = crashes.pop()?;
    let seen = std::fs::read_to_string(seen_path(data)).ok().map(|s| s.trim().to_owned());
    if seen.as_deref() == Some(newest.as_str()) {
        return None;
    }
    Some(CrashNotice { filename: newest })
}

/// Marks `filename` as seen so the Home notice isn't shown again for this crash.
pub fn dismiss_crash(data: &Path, filename: &str) -> Result<()> {
    crate::store::atomic_bytes(&seen_path(data), format!("{filename}\n").as_bytes())
}

/// Locates `report.sh`: installed under `<storage_root>/verso/tools/report.sh`,
/// with a checkout fallback on desktop so the simulator can run it too.
fn report_script(storage_root: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    let installed = storage_root.join("verso/tools/report.sh");
    if installed.is_file() {
        return Some((installed, None));
    }
    #[cfg(feature = "desktop")]
    {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = repo_root.join("dist/kindle/verso/tools/report.sh");
        let collector = repo_root.join("scripts/collect-diagnostics.sh");
        if script.is_file() {
            return Some((script, collector.is_file().then_some(collector)));
        }
    }
    None
}

/// A problem report being built on its own `verso-report` thread (from
/// Settings → Help or the Top Drawer), so the UI thread never waits on it.
pub struct Building(Receiver<Result<String>>);

/// True while a report waits for the main loop to log what the platform has
/// only counted so far (`Platform::before_report`), so the report has it.
static LOG_ASKED: Mutex<bool> = Mutex::new(false);
static LOGGED: Condvar = Condvar::new();
/// How long a report waits for that; the main loop answers within a frame.
const LOG_WAIT: Duration = Duration::from_secs(1);

/// True from a report's start until `platform_logged`: the main loop
/// should call `Platform::before_report`, then `platform_logged`.
pub fn log_requested() -> bool {
    LOG_ASKED.lock().is_ok_and(|asked| *asked)
}

/// The platform's lines are in the log: the waiting report can read it.
pub fn platform_logged() {
    if let Ok(mut asked) = LOG_ASKED.lock() {
        *asked = false;
        LOGGED.notify_all();
    }
}

fn wait_for_platform_log() {
    if let Ok(asked) = LOG_ASKED.lock() {
        let _ = LOGGED.wait_timeout_while(asked, LOG_WAIT, |asked| *asked);
    }
}

impl Building {
    /// Starts `create_report`; `waker` is woken when it ends.
    pub fn start(data: PathBuf, waker: Waker) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Ok(mut asked) = LOG_ASKED.lock() {
            *asked = true;
        }
        let spawned = std::thread::Builder::new().name("verso-report".into()).spawn(move || {
            wait_for_platform_log();
            let _ = tx.send(create_report(&data));
            waker.wake();
        });
        if let Err(e) = spawned {
            log::error!("starting the report thread: {e}");
        }
        Self(rx)
    }

    /// The report's file name (under `verso/reports/`) once it's done.
    pub fn finished(&self) -> Option<Result<String>> {
        match self.0.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(anyhow!("the report thread ended"))),
        }
    }

    /// Already done, for tests.
    #[cfg(test)]
    pub fn done(result: Result<String>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(result).unwrap();
        Self(rx)
    }
}

/// Runs `report.sh report` and returns the created report's filename (under
/// `verso/reports/`).
pub fn create_report(data: &Path) -> Result<String> {
    let storage_root = Paths::for_device(data).root;
    let (script, collector) = report_script(&storage_root)
        .context("report.sh not found; reinstall Verso to restore verso/tools/report.sh")?;
    let mut cmd = Command::new("sh");
    cmd.arg(&script).arg("report").env("VERSO_STORAGE_ROOT", &storage_root).env("VERSO_DATA", data);
    if let Some(c) = collector {
        cmd.env("VERSO_COLLECTOR", c);
    }
    let out = cmd.output().with_context(|| format!("running {}", script.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("report.sh failed ({}): {}", out.status, err.trim());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let created =
        stdout.lines().last().map(str::trim).filter(|s| !s.is_empty()).context("report.sh printed no path")?;
    let name = Path::new(created)
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .context("invalid report filename")?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn script_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/kindle/verso/tools/report.sh")
    }

    fn write_fake_collector(dir: &Path) -> PathBuf {
        let p = dir.join("collect-diagnostics.sh");
        fs::write(&p, "#!/bin/sh\necho 'Verso device diagnostics - format 1'\necho 'Fake hardware ok'\n").unwrap();
        p
    }

    #[test]
    fn report_paths_show_from_the_storage_root() {
        let kobo = crate::platform::storage::kobo(Path::new("/mnt/onboard"));
        assert_eq!(shown_path_in(&kobo, "crash-1.txt"), ".adds/verso/reports/crash-1.txt");
        let outside = crate::platform::storage::DevicePaths { storage: None, ..kobo };
        assert_eq!(shown_path_in(&outside, "crash-1.txt"), "verso/reports/crash-1.txt");
    }

    #[test]
    fn problem_report_has_all_sections_in_order_and_redacts_books() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        let update = app.join("update");
        let prev = update.join("previous");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&prev).unwrap();
        let sleep = app.join("sleep");
        fs::create_dir_all(sleep.join("Holiday Photos")).unwrap();
        for name in ["a.JPG", "b.jpeg", "c.png", "d.webp", "._a.JPG", "Holiday Photos/e.jpg", "Holiday Photos/f.jpg"] {
            fs::write(sleep.join(name), "").unwrap();
        }

        fs::write(app.join("installed.json"), r#"{"format":1,"version":"0.1.0","dev":true,"components":[]}"#).unwrap();
        fs::write(
            data.join("settings.json"),
            r#"{
                "tap_zones": "halves",
                "library_folders": ["/mnt/us/documents", "/mnt/us/Secret Shelf"],
                "catalog_folder": "/mnt/us/Secret Shelf/Downloads",
                "page_flash": 6,
                "hostname": "my-private-kindle",
                "translate_provider": "deepl",
                "deepl_api_key": "12345678-1234-1234-1234-1234567890ab:fx",
                "progress_sync": {"on": true, "check": "manual", "send": "automatic", "check_on_open": true, "send_every": 15, "wifi": "battery_10", "preset": "readest", "readest": {"username": "readest-account@example.com", "key": "fedcba9876543210fedcba9876543210", "key_id": "abcdef01-2345-6789-abcd-ef0123456789"}, "address": "http://sync.example.lan:3000", "username": "shelf}owner", "key": "0123456789abcdef0123456789abcdef", "matching": "filename", "send_details": {"book_orbit": false, "koreader": false, "crosspoint": true, "readest": true, "other": true}},
                "calibre": {"address": "calibre-host.lan:9090", "password": "calibre}secret", "folder": "/mnt/us/Secret Shelf/Calibre"},
                "orientation": "portrait",
                "sleep_show": "pictures"
            }"#,
        )
        .unwrap();
        // A catalogue with a Kavita-style key in its address, a username and
        // password, and one whose address is short. catalogs.json is never
        // copied into the report; its secrets are scrubbed from the logs.
        // The extra catalogues are the regression cases for the secret
        // scrubber: credentials holding quotes and backslashes (in the
        // decoded, JSON-escaped and Debug-escaped spellings a log can
        // take), a password that contains another secret (the longest
        // match at a position must win), and a password holding a "}" that
        // would break a regex-only scrubber out of its JSON value. The
        // shortest credentials get their own test below, so their
        // characters cannot rewrite this fixture's expected lines.
        fs::write(
            data.join("catalogs.json"),
            r#"{"version":1,"catalogs":[
                {"id":"home","name":"Home Shelf","url":"http://server.lan:8080/api/opds/SECRETKEY123","username":"shelf-keeper","password":"correct horse battery staple","preset":"kavita"},
                {"id":"short","name":"Short","url":"http://h/opds","username":"ab","password":"xq7k","preset":""},
                {"id":"special","name":"Special","url":"http://s/opds","username":"quo\"te","password":"back\\slash\"and\"quote","preset":""},
                {"id":"nested","name":"Nested","url":"http://n/opds","username":"outer-user","password":"outer-user-secret","preset":""},
                {"id":"bracey","name":"Bracey","url":"http://b/opds","username":"brace-user","password":"close}brace","preset":""}
            ]}"#,
        )
        .unwrap();
        fs::write(prev.join("plan.txt"), "verso-plan\t1\nversion\t0.1.0\nfrom\t0.0.9\n").unwrap();
        fs::write(
            update.join("rollback.json"),
            r#"{"format":1,"from":"0.2.0","to":"0.1.0","reason":"exit","status":139,"time":1700000000,"log":["reading /mnt/us/Secret Shelf/Sub","opening /mnt/us/Secret Shelf/Private Book.epub"]}"#,
        )
        .unwrap();

        let old_log = (1..=600)
            .map(|i| format!("[old {i}] reading /mnt/us/documents/Tolkien/The Hobbit.epub"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(app.join("verso.log.old"), format!("{old_log}\n")).unwrap();

        let cur_log = [
            "[2026-11-22T08:00:00.000Z INFO  verso] === Verso session ===",
            "    version: 0.1.0 (abc1234)",
            "    device: Paperwhite 6 (bellatrix, mt8110, id=0x1234)",
            "    === end session ===",
            "session frontlight: flIntensity=yes, currentAmberLevel=yes",
            "2026-11-22T08:00:01Z launcher: launched from library (waited 3 of 50 times for Home)",
            "2026-11-22T08:00:01Z launcher: pausing the Kindle UI",
            "[2026-11-22T08:00:01.500Z INFO  verso] battery: launch percent=85 charging=false charge_now=1234000",
            "[2026-11-22T08:00:02.000Z INFO  verso] frame check 2.0 s after the launch frame: framebuffer intact",
            "[2026-11-22T08:00:03.000Z INFO  verso] screen: Library",
            "2026-11-22T08:00:04Z launcher: Verso ended: bye (code 0) (after 3s, 100B logged)",
            "2026-11-22T08:00:09Z launcher: Nickel is still running after 4 s; not starting Verso (pid 1234)",
            "deleted /mnt/us/documents/Tolkien/The Hobbit.epub",
            "deleting /mnt/us/Secret Shelf/Война и мир.epub: Permission denied",
            "open book removed: Some(\"/mnt/us/documents/Tolkien/The Hobbit.epub\")",
            "moved /mnt/us/documents/A.epub to /mnt/us/documents/B.epub",
            "opened /mnt/us/documents/Gwynne, John - Malice [Gwynne, John] (2024).epub: parse 186 ms",
            "ERROR ldomDocCache::openExisting - File Gwynne_John_Malice.epub.571d7876.0.cr3 is not found",
            "book \"The Secret Title\", authors \"Jane Doe\", language \"EN-US\"",
            "library folders changed: [\"/mnt/us/Secret Shelf\"]",
        ]
        .join("\n");
        // Lines and what the report shows of them, earlier versions' included.
        let redacted = [
            // Where a path ends: quotes, colons, commas and arrows don't end it.
            ("opened /mnt/us/documents/The Hitchhiker's Guide.epub: parse 1 ms", "opened <book 6>: parse 1 ms"),
            ("opened /mnt/us/documents/The Hitchhiker's Guide.epub: bad zip", "opened <book 6>: bad zip"),
            (r#"removed Some("/mnt/us/documents/O'Brian")"#, r#"removed Some("<book 7>")"#),
            (r#"removed Some("/mnt/us/documents/Sci-Fi: Best, of")"#, r#"removed Some("<book 8>")"#),
            (r#"removed Some("/mnt/us/documents/Say \"Hi\".epub")"#, r#"removed Some("<book 9>")"#),
            ("read /mnt/us/documents/Sci-Fi: Two: Denied (os error 13)", "read <book 10>: Denied (os error 13)"),
            ("moved /mnt/us/documents/D1 to /mnt/us/documents/D2", "moved <book 11> to <book 12>"),
            ("deleted /mnt/us/documents/Own.epub/Chapter.txt (files)", "deleted <book 13> (files)"),
            // Library folders themselves, and one whose name only starts like one.
            (
                r#"collection switch Some("/mnt/us/Secret Shelf"): 3 ms"#,
                r#"collection switch Some("<library folder>"): 3 ms"#,
            ),
            (r#"collection switch Some("/mnt/us/Cafe\u{301}"): 3 ms"#, r#"collection switch Some("<book 14>"): 3 ms"#),
            (
                "Couldn't read /mnt/us/Secret Shelf: Denied (os error 13)",
                "Couldn't read <library folder>: Denied (os error 13)",
            ),
            (
                "Couldn't read /mnt/us/documents: Denied (os error 13)",
                "Couldn't read /mnt/us/documents: Denied (os error 13)",
            ),
            ("opened /mnt/us/Secret Shelf 2/Two.epub: parse", "opened <book 15>: parse"),
            // Names outside library folders.
            ("web app: received Up.epub → /mnt/us/documents/Up.epub (id 1)", "web app: received <book 16> (id 1)"),
            (
                "web app: received A → B → C.epub → /mnt/us/documents/C.epub (id 2)",
                "web app: received <book 17> (id 2)",
            ),
            ("web app: received /mnt/us/Outside/Title.epub (files)", "web app: received <book 18> (files)"),
            ("web app: moved /mnt/us/Outside/E1 → /mnt/us/Outside/E2", "web app: moved <book 19> → <book 20>"),
            (
                "web app: deleted /mnt/us/verso/data/dictionaries/x.ifo",
                "web app: deleted /mnt/us/verso/data/dictionaries/x.ifo",
            ),
            ("loading /mnt/us/fonts/Font.ttf: bad", "loading /mnt/us/fonts/Font.ttf: bad"),
            ("[x] listing /mnt/us/Browsed: Denied (os error 13)", "[x] listing <book 21>: Denied (os error 13)"),
            (
                "web app: writing highlights zip entry Zip (1).md: full",
                "web app: writing highlights zip entry <redacted>: full",
            ),
            (
                "web app: refusing Ref in X.epub in /mnt/us/documents: not",
                "web app: refusing a name in /mnt/us/documents: not",
            ),
            ("File ABC_.epub_noname.571d7876.0.cr3 is not", "File <cache> is not"),
            // crengine naming a book's insides: raw, %-encoded and bare names.
            (
                "[x ERROR crengine] Cannot open stream by name images/01. Secret Map - Frontispiece.jpg",
                "[x ERROR crengine] Cannot open stream by name <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot open stream by name images/01.%20Secret%20Map%20-%20Frontispiece.jpg",
                "[x ERROR crengine] Cannot open stream by name <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot open stream by name V01A%20-%20Front%20Cover.jpg",
                "[x ERROR crengine] Cannot open stream by name <redacted>",
            ),
            (
                "[x ERROR crengine prelayout] Cannot open stream by name revolution.jpg",
                "[x ERROR crengine prelayout] Cannot open stream by name <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot open archive file /mnt/us/documents/My Novels/Secret Book.zip",
                "[x ERROR crengine] Cannot open archive file <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot read archive contents from OEBPS/content.opf",
                "[x ERROR crengine] Cannot read archive contents from <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot open archive file item stream chapter1.html",
                "[x ERROR crengine] Cannot open archive file <redacted>",
            ),
            (
                "[x ERROR crengine] Cannot open coverpage image from images/cover photo.jpg",
                "[x ERROR crengine] Cannot open coverpage image from <redacted>",
            ),
            // The device's name and addresses.
            ("mDNS: advertising my-private-kindle.local", "mDNS: advertising <redacted>"),
            (
                r#"Wi-Fi transfer: Ready at Some(192.168.1.23) as Some("my-private-kindle")"#,
                "Wi-Fi transfer: Ready at <redacted> as <redacted>",
            ),
            ("web app: preparing a connection from 192.168.1.23:5000: bad", "web app: preparing a connection: bad"),
            // Stored API keys and DeepL authorization headers never leak.
            (
                "Authorization: DeepL-Auth-Key 99999999-aaaa-bbbb-cccc-ddddeeeeffff:fx",
                "Authorization: DeepL-Auth-Key <redacted>",
            ),
            ("debug key 12345678-1234-1234-1234-1234567890ab:fx leaked", "debug key <redacted> leaked"),
            // So does the progress sync login, shared and Readest.
            (
                "sync: shelf}owner at http://sync.example.lan:3000 key 0123456789abcdef0123456789abcdef",
                "sync: <redacted> at <redacted> key <redacted>",
            ),
            (
                "sync: readest-account@example.com key fedcba9876543210fedcba9876543210 id abcdef01-2345-6789-abcd-ef0123456789",
                "sync: <redacted> key <redacted> id <redacted>",
            ),
            (
                "calibre: connecting to calibre-host.lan:9090 with calibre}secret",
                "calibre: connecting to <redacted> with <redacted>",
            ),
            // So do catalogue addresses (with a Kavita key), usernames and
            // passwords, at any length: a short address still holds a key,
            // and a short username or password is still a credential. The
            // second catalogue's 2-character username and 4-character
            // password are scrubbed too.
            (
                "opds: shelf-keeper at http://server.lan:8080/api/opds/SECRETKEY123 pw correct horse battery staple",
                "opds: <redacted> at <redacted> pw <redacted>",
            ),
            ("opds2: ab at http://h/opds xq7k", "opds2: <redacted> at <redacted> <redacted>"),
            // Credentials holding quotes and backslashes, in every spelling
            // a log line can take: decoded (raw bytes), JSON-escaped (as in
            // a JSON fragment) and Rust-Debug-escaped (as in {:?}), plus the
            // structural pass blanking a JSON value whatever it holds. The
            // JSON form is the file's own text: "back\\slash\"and\"quote".
            (r#"opds3: quo"te pw back\slash"and"quote raw"#, "opds3: <redacted> pw <redacted> raw"),
            (
                r#"opds4: {"username":"quo\"te","password":"back\\slash\"and\"quote"}"#,
                r#"opds4: {"username":"<redacted>","password":"<redacted>"}"#,
            ),
            (
                // Rust Debug of the same strings: the quote is \" too, the
                // backslash is \\, and the whole thing sits inside quotes.
                r#"opds5: "quo\"te" "back\\slash\"and\"quote""#,
                r#"opds5: "<redacted>" "<redacted>""#,
            ),
            // A secret inside a longer secret: the longest match at the
            // position wins, so "outer-user-secret" blanks as one.
            ("opds6: login outer-user-secret done", "opds6: login <redacted> done"),
            // A password holding "}": the structural scan respects the
            // string boundary, so the value blanks whole and the JSON
            // after it stays readable.
            (r#"opds7: {"password":"close}brace","name":"kept"}"#, r#"opds7: {"password":"<redacted>","name":"kept"}"#),
            // Malformed JSON: an unterminated value ends the structural
            // scan instead of looping, the rest of the line passes
            // through the structural pass untouched (the plain scan finds
            // no stored secret in it), and a later well-formed value on
            // its own line still blanks.
            (
                r#"opds8: {"password":"unterminated tail with no stored secret in it"#,
                r#"opds8: {"password":"unterminated tail with no stored secret in it"#,
            ),
            (r#"opds9: {"password":"xq7k"} tail"#, r#"opds9: {"password":"<redacted>"} tail"#),
            // Markdown (.md and .markdown) book paths and cache files.
            ("opened /mnt/us/documents/Field Notes.md: parse 3 ms", "opened <book 22>: parse 3 ms"),
            ("opened /mnt/us/documents/Long Essay.markdown: parse 5 ms", "opened <book 23>: parse 5 ms"),
            ("writing /mnt/us/documents/Draft.md.part: full", "writing <book 24>: full"),
            ("moved /mnt/us/documents/A.md to /mnt/us/documents/B.markdown", "moved <book 25> to <book 26>"),
            ("deleted /mnt/us/documents/Own.md/note.txt (files)", "deleted <book 27> (files)"),
            ("File Field_Notes.md.571d7876.0.cr3 is not", "File <cache> is not"),
            // PDF book paths.
            ("opened /mnt/us/documents/Tax Return 2025.PDF: crop", "opened <book 28>: crop"),
            ("writing /mnt/us/documents/Scan.pdf.part: full", "writing <book 29>: full"),
            // Comics.
            ("opened /mnt/us/documents/Saga 12.CBZ: crop", "opened <book 30>: crop"),
            ("writing /mnt/us/documents/Manga.cbt.part: full", "writing <book 31>: full"),
            // FB2 and TXT books; Verso's own report names stay readable.
            ("opened /mnt/us/documents/War and Peace.FB2: parse 9 ms", "opened <book 32>: parse 9 ms"),
            ("writing /mnt/us/documents/Tale.fb2.zip.part: full", "writing <book 33>: full"),
            ("opened /mnt/us/documents/Tale 2.fbz: parse", "opened <book 34>: parse"),
            ("opened /mnt/us/documents/Diary, 1999.txt: parse 2 ms", "opened <book 35>: parse 2 ms"),
            (
                "opened /mnt/us/documents/A.txt, crash report /mnt/us/verso/reports/crash-20261122-120000.txt",
                "opened <book 36>, crash report /mnt/us/verso/reports/crash-20261122-120000.txt",
            ),
            (
                "web app: received /mnt/us/documents/B.txt (files) /mnt/us/verso/reports/report-20261122-120000.txt",
                "web app: received <book 37> (files) /mnt/us/verso/reports/report-20261122-120000.txt",
            ),
        ];
        let lines: String = redacted.iter().map(|(line, _)| format!("{line}\n")).collect();
        fs::write(app.join("verso.log"), format!("{cur_log}\n{lines}")).unwrap();

        // Also create a crash report first so section 3 includes it.
        let collector = write_fake_collector(root);
        let crash_out = Command::new("sh")
            .arg(script_path())
            .args(["crash", "crash (SIGSEGV, code 139)"])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .output()
            .unwrap();
        assert!(crash_out.status.success(), "{}", String::from_utf8_lossy(&crash_out.stderr));

        let out_file = root.join("out-report.txt");
        let rep = Command::new("sh")
            .arg(script_path())
            .args(["report", "--output", out_file.to_str().unwrap()])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", &collector)
            .output()
            .unwrap();
        assert!(rep.status.success(), "{}", String::from_utf8_lossy(&rep.stderr));

        let text = fs::read_to_string(&out_file).unwrap();

        // 1. All 5 sections present and in exact order.
        let sessions = text.find("== Sessions (newest last) ==").expect("sessions");
        let s1 = text.find("== 1. Verso version and settings ==").expect("section 1");
        let s2 = text.find("== 2. Update state ==").expect("section 2");
        let s3 = text.find("== 3. Crash reports ==").expect("section 3");
        let s4 = text.find("== 4. Logs (up to 10000 lines, book names redacted) ==").expect("section 4");
        let s5 = text.find("== 5. Hardware diagnostics ==").expect("section 5");
        assert!(sessions < s1 && s1 < s2 && s2 < s3 && s3 < s4 && s4 < s5, "sections out of order");

        // The summary has the sessions' key lines and nothing else.
        let summary: Vec<_> = text[sessions..s1].lines().filter(|l| !l.is_empty()).skip(1).collect();
        assert_eq!(summary.len(), 5, "{summary:?}");
        for (line, part) in summary.iter().zip([
            "launched from library",
            "battery: launch percent=85 charging=false charge_now=1234000",
            "frame check",
            "Verso ended: bye",
            "not starting Verso",
        ]) {
            assert!(line.contains(part), "{line}");
        }

        // 2. Version, commit, settings summary without library folders, hostname or API keys.
        assert!(text.contains("Installed version: 0.1.0"));
        assert!(text.contains("Last session version: 0.1.0 (abc1234)"));
        assert!(text.contains("tap_zones: \"halves\""));
        assert!(text.contains("page_flash: 6"));
        assert!(text.contains("sleep_show: \"pictures\""));
        // The sleep folder as counts, without its names.
        assert!(
            text.contains(
                "Sleep folder (counts only): 2 JPEG, 1 PNG, 1 other; 1 dotfile(s); 1 subfolder(s) holding 2 file(s)"
            ),
            "{text}"
        );
        assert!(!text.contains("Holiday"), "{text}");
        assert!(text.contains("translate_provider: \"deepl\""));
        assert!(text.contains("deepl_api_key: <redacted>"));
        assert!(
            text.contains(
                r#"progress_sync: {"on": true, "check": "manual", "send": "automatic", "send_every": 15, "wifi": "battery_10", "preset": "readest", "matching": "filename", "send_details": true} (address, username and key redacted)"#
            ),
            "{text}"
        );
        for login in [
            "sync.example.lan",
            "shelf}owner",
            "0123456789abcdef",
            "readest-account@example.com",
            "fedcba9876543210",
            "abcdef01-2345-6789-abcd-ef0123456789",
        ] {
            assert!(!text.contains(login), "progress sync login leaked into report:\n{text}");
        }
        assert!(text.contains("calibre: {address set, password set, folder set}"), "{text}");
        for secret in ["calibre-host", "calibre}secret"] {
            assert!(!text.contains(secret), "calibre setting leaked into report:\n{text}");
        }
        assert!(!text.contains("12345678-1234-1234-1234-1234567890ab"), "DeepL API key leaked into report:\n{text}");
        assert!(!text.contains("99999999-aaaa-bbbb"), "DeepL-Auth-Key header leaked into report:\n{text}");
        assert!(!text.contains("Secret Shelf"), "library folder leaked into report:\n{text}");
        assert!(!text.contains("catalog_folder"), "catalogue folder leaked into report:\n{text}");
        assert!(!text.contains("Downloads"), "catalogue folder leaked into report:\n{text}");
        for secret in ["SECRETKEY123", "shelf-keeper", "correct horse battery", "Home Shelf"] {
            assert!(!text.contains(secret), "catalogue secret leaked into report:\n{text}");
        }
        assert!(!text.contains("my-private-kindle"), "hostname leaked into report");

        // 3. Update state present.
        assert!(text.contains("Previous version (available to go back): 0.0.9"));
        assert!(text.contains("\"reason\":\"exit\""));
        assert!(!text.contains("Private Book.epub"), "book in rollback.json leaked");
        assert!(text.contains("\"opening <book 2>"), "a folder's path ended past its own log line:\n{text}");

        // 4. Crash report listed and included.
        assert!(text.contains("--- Newest crash report: crash-"));
        assert!(text.contains("Ended: crash (SIGSEGV, code 139)"));
        assert!(text.contains("session frontlight: flIntensity=yes, currentAmberLevel=yes"));

        // 5. Book names redacted consistently; same book keeps same number.
        assert!(!text.contains("The Hobbit.epub"), "book name leaked");
        assert!(!text.contains("Война и мир.epub"), "Cyrillic book name leaked");
        assert!(!text.contains("A.epub") && !text.contains("B.epub"), "moved book names leaked");
        assert!(!text.contains("Gwynne"), "comma/paren/cache book name leaked:\n{text}");
        assert!(text.contains("deleted <book 1>"));
        assert!(text.contains("open book removed: Some(\"<book 1>\")"));
        assert!(text.contains("deleting <book 2>: Permission denied"));
        assert!(text.contains("moved <book 3> to <book 4>"));
        assert!(text.contains("opened <book 5>: parse 186 ms"));
        assert!(text.contains("File <cache> is not found"));
        assert!(!text.contains("The Secret Title") && !text.contains("Jane Doe"), "metadata log leaked:\n{text}");
        assert!(text.contains("book <redacted>, language \"EN-US\""));
        assert!(text.contains("library folders changed: [<redacted>]"));

        let shown: String = redacted.iter().map(|(_, shown)| format!("{shown}\n")).collect();
        let start = text[s4..].find("opened <book 6>").map(|i| s4 + i).expect("first line of the table");
        assert!(text[start..].starts_with(&shown), "expected:\n{shown}\ngot:\n{}", &text[start..s5]);

        // 6. Diagnostics output included.
        assert!(text.contains("Fake hardware ok"));

        // A crash report of an earlier version, with part of a title left.
        let old = "Verso crash report - format 1\nEnded: old\n== Last 300 log lines ==\nopened <book 1>'s Guide.epub\n";
        fs::write(app.join("reports/crash-29990101-000000.txt"), old).unwrap();
        let rep = Command::new("sh")
            .arg(script_path())
            .args(["report", "--output", out_file.to_str().unwrap()])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", &collector)
            .output()
            .unwrap();
        assert!(rep.status.success());
        let text = fs::read_to_string(&out_file).unwrap();
        assert!(text.contains("Ended: old") && !text.contains("'s Guide"), "old crash report:\n{text}");

        // 7. Original log on device still has real book names.
        let raw_log = fs::read_to_string(app.join("verso.log")).unwrap();
        assert!(raw_log.contains("The Hobbit.epub"));
        assert!(raw_log.contains("Война и мир.epub"));
    }

    #[test]
    fn short_credentials_neither_loop_nor_break_storage_paths() {
        // Regression: a 1-character password ("a") looped forever in the
        // old per-secret loop -- its replacement "<redacted>" contains an
        // "a", which matched again and again. A username of "us" scrubbed
        // first broke every /mnt/us path into /mnt/<redacted>. Both must
        // now terminate promptly and scrub where they stand. The plain
        // scan is deliberately indiscriminate about a 1-2 character
        // match: with the password "a" it blanks that letter inside
        // ordinary words too ("parse" loses its "a"). That is the
        // documented cost of keeping every credential at any length, and
        // it is contained: the structural pass runs first (a JSON value
        // blanks whole), generated placeholders are never matched, and
        // paths are recognised before the plain scan, so a book path
        // stays exactly one <book N> token and a bare folder stays the
        // folder, its "us" blanked in place rather than promoted into a
        // different path. Separate fixture, so these characters cannot
        // rewrite the main test's expected lines.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(app.join("installed.json"), r#"{"format":1,"version":"0.1.0","dev":true,"components":[]}"#).unwrap();
        // Readest's fallback account name is no secret: the log names the
        // preset with it.
        fs::write(
            data.join("settings.json"),
            r#"{"library_folders":["/mnt/us/documents"],"progress_sync":{"readest":{"username":"Readest","key":"0f0f0f0f","key_id":"1e1e1e1e"}}}"#,
        )
        .unwrap();
        fs::write(
            data.join("catalogs.json"),
            r#"{"version":1,"catalogs":[{"id":"tiny","name":"Tiny","url":"http://t/opds","username":"us","password":"a","preset":""}]}"#,
        )
        .unwrap();
        let log = [
            // The 1-character password and the 2-character username in
            // prose: each occurrence blanks where it stands.
            "tiny creds user us pw a end",
            // A book path: recognised (and numbered) before the plain
            // scan, so it is one token whatever its name holds -- the
            // "a" in "Name" and the "us" in the path never split it.
            "deleted /mnt/us/documents/Name With a Cat.epub",
            // A bare library folder: kept as the folder, its "us" blanked
            // in place by the plain scan (the documented cost of keeping
            // every credential at any length) -- never broken into a
            // different path.
            "Couldn't read /mnt/us/documents: Denied (os error 13)",
            "opened /mnt/us/documents/Plain.epub: parse 1 ms",
            // A JSON fragment: structured values blank whole.
            r#"{"username":"us","password":"a"}"#,
            "auth us for /mnt/us/documents/Plain.epub pw a",
            "Readest 0f0f0f0f 1e1e1e1e",
        ]
        .join("\n");
        fs::write(app.join("verso.log"), format!("{log}\n")).unwrap();

        let out_file = root.join("out-report.txt");
        let rep = Command::new("sh")
            .arg(script_path())
            .args(["report", "--output", out_file.to_str().unwrap()])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", write_fake_collector(root))
            .output()
            .unwrap();
        // Reaching here at all (promptly, with a success status) is half
        // the regression: the old loop never finished.
        assert!(rep.status.success(), "{}", String::from_utf8_lossy(&rep.stderr));
        let text = fs::read_to_string(&out_file).unwrap();
        // No credential survives in its own right: every "a" and "us" the
        // scan could reach is blanked, and paths ran before it, so a book
        // path is still exactly one <book N> token.
        assert!(text.contains("deleted <book 1>"), "one book, un-split:\n{text}");
        assert!(text.contains("opened <book 2>"), "{text}");
        // The JSON keys themselves lose their "a"s to the plain scan, so
        // assert on the values: blanked whole by the structural pass, no
        // credential text survives between the quotes.
        assert!(
            text.contains(r#"":"<redacted>",""#) && text.contains(r#"":"<redacted>""#),
            "structural values blank whole:\n{text}"
        );
        assert!(text.contains("pw <redacted> end"), "{text}");
        assert!(
            text.contains("Re<redacted>dest <redacted> <redacted>"),
            "only the password \"a\" blanks in it:\n{text}"
        );
        assert!(!text.contains("user us pw a"), "prose credentials scrubbed:\n{text}");
        // A bare folder keeps its shape ("/mnt/.../documents"), only its
        // "us" blanked in place.
        assert!(text.contains("/mnt/<redacted>/documents: Denied"), "{text}");
        assert!(!text.contains("/mnt/us/documents"), "{text}");
        // The loop regression, pinned exactly: with password "a" the old
        // loop spun on the "a" inside its own "<redacted>". Here every
        // generated placeholder survives whole -- had the scan rescanned
        // one, its "a" would have been eaten and the text would not
        // contain "<redacted>" intact next to the book tokens.
        assert!(text.contains("<book 1>"), "{text}");
        assert!(text.contains("<redacted>"), "{text}");
        assert!(!text.contains("<redacted>dacted>"), "a placeholder was rescanned:\n{text}");
    }

    #[test]
    fn large_catalogues_do_not_break_the_report_log() {
        // Regression: 50 in-limit catalogues expand to ~141 KiB of secret
        // spellings, over the 128 KiB limit on one environment string.
        // Passing them to awk that way stopped awk starting ("Argument
        // list too long") and left the report's log section empty -- the
        // report still "succeeded", minus the one section a problem
        // report exists for. Secrets now travel on the redactor's stdin,
        // framed ahead of the log itself; there is no limit on their
        // total size, and the log is always present and redacted.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(app.join("installed.json"), r#"{"format":1,"version":"0.1.0","dev":true,"components":[]}"#).unwrap();
        fs::write(data.join("settings.json"), r#"{"library_folders":["/mnt/us/documents"]}"#).unwrap();
        // Each field at its limit: a 1,024-byte address holding a key, a
        // 256-byte username, and a password of 255 z's plus a quote (256
        // bytes decoded; its JSON- and Debug-escaped spellings, with the
        // quote escaped, are longer still).
        let password_json = format!("{}\\\"", "z".repeat(255));
        let password = format!("{}\"", "z".repeat(255));
        let escaped = format!("{}\\\"", "z".repeat(255));
        let catalogs: Vec<String> = (0..50)
            .map(|i| {
                format!(
                    r##"{{"id":"c{i}","name":"C{i}","url":"https://host/{i}/{}","username":"{}","password":"{}","preset":""}}"##,
                    "x".repeat(1008),
                    "y".repeat(256),
                    password_json,
                )
            })
            .collect();
        fs::write(data.join("catalogs.json"), format!(r#"{{"version":1,"catalogs":[{}]}}"#, catalogs.join(",")))
            .unwrap();
        let log = [
            "hello log line with https://host/0/ and end".to_owned(),
            format!("opds pw {password} tail"),
            format!("opds pw2 {escaped} tail"),
            "unrelated line that should pass through unchanged".to_owned(),
            "deleted /mnt/us/documents/Some Book.epub".to_owned(),
        ]
        .join("\n");
        fs::write(app.join("verso.log"), format!("{log}\n")).unwrap();

        let out_file = root.join("out-report.txt");
        let rep = Command::new("sh")
            .arg(script_path())
            .args(["report", "--output", out_file.to_str().unwrap()])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", write_fake_collector(root))
            .output()
            .unwrap();
        assert!(rep.status.success(), "{}", String::from_utf8_lossy(&rep.stderr));
        let text = fs::read_to_string(&out_file).unwrap();
        // The log section is there, in full...
        assert!(text.contains("hello log line with https://host/0/ and end"), "{text}");
        assert!(text.contains("unrelated line that should pass through unchanged"), "{text}");
        assert!(text.contains("deleted <book 1>"), "{text}");
        // ...and every secret spelling is scrubbed from it.
        assert!(text.contains("opds pw <redacted> tail"), "{text}");
        assert!(text.contains("opds pw2 <redacted> tail"), "{text}");
        assert!(!text.contains(&"z".repeat(20)), "password leaked:\n{text}");
        assert!(!text.contains(&"x".repeat(20)), "address leaked:\n{text}");
        assert!(!text.contains("verso-redact-header-end"), "framing leaked into the report:\n{text}");
    }

    #[test]
    fn secret_extraction_decodes_hex_escapes_and_the_scan_handles_odd_secrets() {
        // Regressions around the secrets' own shapes, through the same
        // stdin framing as above (the plan, Decision: report.sh scrubs
        // catalogue secrets...):
        // - hexval turned \uXXXX escapes with a-f digits into negative
        //   code points (awk converts a letter to 0, so the old
        //   arithmetic gave -87 for "a"): a password stored as
        //   `abcdef` must still be recognised.
        // - A decoded secret holding a newline arrives as physical
        //   lines; its JSON-escaped spelling is what a log line holds.
        // - Secrets that look like generated placeholders, or are
        //   purely numeric, obscure nothing and loop on nothing.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(app.join("installed.json"), r#"{"format":1,"version":"0.1.0","dev":true,"components":[]}"#).unwrap();
        fs::write(data.join("settings.json"), r#"{"library_folders":["/mnt/us/documents"]}"#).unwrap();
        fs::write(
            data.join("catalogs.json"),
            concat!(
                r#"{"version":1,"catalogs":["#,
                r#"{"id":"hex","name":"Hex","url":"http://h/opds","username":"u\u0061ser","password":"\u0061bcdef","preset":""},"#,
                r#"{"id":"nl","name":"Nl","url":"http://n/opds","username":"nl-user","password":"line1\nline2","preset":""},"#,
                r#"{"id":"ph","name":"Ph","url":"http://p/opds","username":"ph-user","password":"<redacted>","preset":""},"#,
                r#"{"id":"num","name":"Num","url":"http://m/opds","username":"007","password":"7","preset":""}"#,
                r#"]}"#,
            ),
        )
        .unwrap();
        let log = [
            "pw abcdef and user uaser end",
            r"json line1\nline2 here",
            "x <redacted> y book z",
            "code 007 and 7 end",
            "deleted /mnt/us/documents/Novel.epub",
        ]
        .join("\n");
        fs::write(app.join("verso.log"), format!("{log}\n")).unwrap();

        let out_file = root.join("out-report.txt");
        let rep = Command::new("sh")
            .arg(script_path())
            .args(["report", "--output", out_file.to_str().unwrap()])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", write_fake_collector(root))
            .output()
            .unwrap();
        assert!(rep.status.success(), "{}", String::from_utf8_lossy(&rep.stderr));
        let text = fs::read_to_string(&out_file).unwrap();
        assert!(text.contains("pw <redacted> and user <redacted> end"), "{text}");
        assert!(text.contains(r"json <redacted> here"), "{text}");
        // The word "book" is not itself a secret here and stays; the
        // generated-looking placeholder in the original line is copied
        // through whole, neither matched nor looped on.
        assert!(text.contains("x <redacted> y book z"), "{text}");
        assert!(text.contains("code <redacted> and <redacted> end"), "{text}");
        assert!(text.contains("deleted <book 1>"), "{text}");
    }

    #[test]
    fn crash_reports_rotate_to_newest_five_and_unseen_notice_tracks_dismissal() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(app.join("verso.log"), "=== Verso session ===\nversion: 0.1.0 (deadbee)\n=== end session ===\n")
            .unwrap();

        let mut created = Vec::new();
        for i in 1..=7 {
            let out = Command::new("sh")
                .arg(script_path())
                .args(["crash", &format!("crash #{i}")])
                .env("VERSO_STORAGE_ROOT", root)
                .env("VERSO_DATA", &data)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            created.push(String::from_utf8_lossy(&out.stdout).trim().to_owned());
        }

        let reports: Vec<_> = fs::read_dir(app.join("reports"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().into_string().unwrap())
            .filter(|n| n.starts_with("crash-") && n.ends_with(".txt"))
            .collect();
        assert_eq!(reports.len(), 5, "should keep only 5 crash reports: {reports:?}");

        // Newest unseen crash is detected, then dismissed.
        // Point VERSO_STORAGE_ROOT via direct helper test using reports dir.
        let mut sorted = reports.clone();
        sorted.sort();
        let newest = sorted.last().unwrap().clone();
        // Verify newest file contains crash #7.
        let body = fs::read_to_string(app.join("reports").join(&newest)).unwrap();
        assert!(body.contains("Ended: crash #7"), "newest crash body:\n{body}");
        assert!(body.contains("version: 0.1.0 (deadbee)"));

        // Verify seen marker logic directly on a data dir whose device root has reports.
        let dev_reports = data.join("device/verso/reports");
        fs::create_dir_all(&dev_reports).unwrap();
        fs::write(dev_reports.join("crash-20261122-120000.txt"), "old").unwrap();
        fs::write(dev_reports.join("crash-20261122-120005.txt"), "new").unwrap();
        let notice = newest_unseen_crash(&data).expect("unseen crash");
        assert_eq!(notice.filename, "crash-20261122-120005.txt");
        dismiss_crash(&data, &notice.filename).unwrap();
        assert_eq!(newest_unseen_crash(&data), None);

        // A newer crash shows the notice again.
        fs::write(dev_reports.join("crash-20261122-120010.txt"), "newer").unwrap();
        let notice2 = newest_unseen_crash(&data).expect("newer unseen crash");
        assert_eq!(notice2.filename, "crash-20261122-120010.txt");
    }

    #[test]
    fn diagnostics_and_crash_report_identify_kindle_model_without_leaking_serial() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let app = root.join("verso");
        let data = app.join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(app.join("installed.json"), r#"{"format":1,"version":"0.1.0-beta.5","dev":false}"#).unwrap();
        fs::write(app.join("verso.log"), "2026-11-24 19:47:47 launcher: starting Verso (0.1.0-beta.5)\n").unwrap();

        let usid = root.join("usid");
        let pv = root.join("prettyversion.txt");
        // Modern base32 serial: "11L" -> 0x434 (Kindle Oasis 3); trailing digits must never appear.
        fs::write(&usid, "G0011L9876543210\n").unwrap();
        fs::write(&pv, "Kindle 5.18.2.1.1 (4358970010)\n").unwrap();

        let collector = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/collect-diagnostics.sh");

        let id_out = Command::new("sh")
            .arg(&collector)
            .arg("--identity")
            .env("VERSO_USID_FILE", &usid)
            .env("VERSO_PRETTYVERSION_FILE", &pv)
            .output()
            .unwrap();
        assert!(id_out.status.success(), "{}", String::from_utf8_lossy(&id_out.stderr));
        let id_text = String::from_utf8_lossy(&id_out.stdout);
        assert!(id_text.contains("Kindle model: Kindle Oasis 3 (2019) (code 11L, id=0x434)"), "{id_text}");
        assert!(id_text.contains("Kindle firmware: Kindle 5.18.2.1.1 (4358970010)"), "{id_text}");
        assert!(id_text.contains("host libc: "), "{id_text}");
        assert!(!id_text.contains("9876543210"), "serial digits leaked:\n{id_text}");

        // Legacy hex serial: B0[17]... -> 0x17 (Kindle Paperwhite 2).
        let legacy_usid = root.join("usid-legacy");
        fs::write(&legacy_usid, "B017987654321012\n").unwrap();
        // A placeholder the firmware never filled in is dropped, the version kept.
        fs::write(&pv, "Kindle 5.18.5.0.1 (~~otaVersion~~)\n").unwrap();
        let leg_out = Command::new("sh")
            .arg(&collector)
            .arg("--identity")
            .env("VERSO_USID_FILE", &legacy_usid)
            .env("VERSO_PRETTYVERSION_FILE", &pv)
            .output()
            .unwrap();
        assert!(leg_out.status.success());
        let leg_text = String::from_utf8_lossy(&leg_out.stdout);
        assert!(leg_text.contains("Kindle model: Kindle Paperwhite 2 (2013) (code 17, id=0x17)"), "{leg_text}");
        assert!(leg_text.contains("Kindle firmware: Kindle 5.18.5.0.1\n"), "{leg_text}");
        assert!(!leg_text.contains("987654321012"), "legacy serial digits leaked:\n{leg_text}");

        // A Kobo: model from the version file's last three characters, no Kindle lines, no serial.
        let kobo_version = root.join("kobo-version");
        fs::write(&kobo_version, "N4181234567890,4.9.77,4.46.23852,4.9.77,4.9.77,00000000-0000-0000-0000-000000000391")
            .unwrap();
        let kobo_out = Command::new("sh")
            .arg(&collector)
            .arg("--identity")
            .env("VERSO_KOBO_VERSION_FILE", &kobo_version)
            .env("VERSO_USID_FILE", &usid)
            .output()
            .unwrap();
        let kobo_text = String::from_utf8_lossy(&kobo_out.stdout);
        assert!(
            kobo_text.contains("Kobo model: Kobo Clara BW (2024) (id 391)\nKobo firmware: 4.46.23852\n"),
            "{kobo_text}"
        );
        assert!(!kobo_text.contains("Kindle") && !kobo_text.contains("1234567890"), "{kobo_text}");
        fs::write(&pv, "Kindle 5.18.2.1.1 (4358970010)\n").unwrap();

        // Crash report embeds Installed version + Device identity even with no session header.
        let crash = Command::new("sh")
            .arg(script_path())
            .args(["crash", "crash (SIGSEGV, code 139)"])
            .env("VERSO_STORAGE_ROOT", root)
            .env("VERSO_DATA", &data)
            .env("VERSO_COLLECTOR", &collector)
            .env("VERSO_USID_FILE", &usid)
            .env("VERSO_PRETTYVERSION_FILE", &pv)
            .output()
            .unwrap();
        assert!(crash.status.success(), "{}", String::from_utf8_lossy(&crash.stderr));
        let crash_path = String::from_utf8_lossy(&crash.stdout).trim().to_owned();
        let crash_text = fs::read_to_string(&crash_path).unwrap();
        assert!(crash_text.contains("Installed version: 0.1.0-beta.5"), "{crash_text}");
        assert!(crash_text.contains("Kindle model: Kindle Oasis 3 (2019) (code 11L, id=0x434)"), "{crash_text}");
        assert!(crash_text.contains("Kindle firmware: Kindle 5.18.2.1.1 (4358970010)"), "{crash_text}");
        assert!(crash_text.contains("host libc: "), "{crash_text}");
        assert!(!crash_text.contains("9876543210"), "serial digits leaked into crash report:\n{crash_text}");
    }
}
