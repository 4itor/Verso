//! The screenshots API through the real server: listing, which names and
//! files count, inline and download responses, delete, and the zip.

use super::*;
use crate::library::intake::FREE_SPACE_RESERVE;
use crate::transfer::api::{Api, Context};
use crate::transfer::auth::Auth;
use crate::transfer::device::FreeSpace;
use crate::transfer::server::{Server, Timeouts};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Recorded(Mutex<Vec<Activity>>);

impl ActivitySink for Recorded {
    fn begin_receiving(&self, _name: String) -> u64 {
        1
    }
    fn finish_receiving(&self, _id: u64, _received: Option<Activity>) {}
    fn push(&self, activity: Activity) {
        self.0.lock().unwrap().push(activity);
    }
}

struct Env {
    _dir: tempfile::TempDir,
    store: Store,
    server: Server,
    cookie: String,
    activity: Arc<Recorded>,
}

const GIB: u64 = 1024 * 1024 * 1024;

impl Env {
    fn new() -> Self {
        Self::with_free(Arc::new(|_| Ok(10 * GIB)))
    }

    fn with_free(free: FreeSpace) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let activity = Arc::new(Recorded::default());
        store.with_space_free(free);
        let screenshots = Screenshots::new(store.clone(), activity.clone());
        let api = Arc::new(Api::new(
            Auth::with_code("4827".into()),
            Context {
                port: 80,
                names: Box::new(|| vec!["verso.local".into()]),
                status: Box::new(|| json!({})),
                changed: Box::new(|| {}),
                books: None,
                dictionaries: None,
                files: None,
                screenshots: Some(screenshots),
                translate: None,
                progress_sync: None,
                catalogs: None,
            },
        ));
        let server = Server::start("127.0.0.1:0".parse().unwrap(), api, Timeouts::default()).unwrap();
        let mut env = Self { _dir: dir, store, server, cookie: String::new(), activity };
        let (status, head, _) =
            env.raw("POST /api/login HTTP/1.1\r\nHost: verso.local\r\nX-Verso-Request: 1\r\n", br#"{"code":"4827"}"#);
        assert_eq!(status, 200);
        env.cookie =
            head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap().to_owned();
        env
    }

    fn raw(&self, head: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
        let mut stream = TcpStream::connect(self.server.addr()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let req = format!("{head}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        stream.write_all(req.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8(raw[..split].to_vec()).unwrap();
        (head[9..12].parse().unwrap(), head, raw[split + 4..].to_vec())
    }

    fn get(&self, target: &str) -> (u16, String, Vec<u8>) {
        self.raw(&format!("GET {target} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\n", self.cookie), b"")
    }

    fn delete(&self, target: &str) -> (u16, String, Vec<u8>) {
        let head = format!(
            "DELETE {target} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\n",
            self.cookie
        );
        self.raw(&head, b"")
    }

    fn dir(&self) -> std::path::PathBuf {
        self.store.screenshot_dir()
    }

    /// Writes `name` into the folder, modified `secs` after the epoch.
    fn shot(&self, name: &str, body: &[u8], secs: u64) {
        fs::create_dir_all(self.dir()).unwrap();
        let file = File::create(self.dir().join(name)).unwrap();
        (&file).write_all(body).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    fn names(&self) -> Vec<String> {
        let (status, _, body) = self.get("/api/screenshots");
        assert_eq!(status, 200);
        let list: Value = serde_json::from_slice(&body).unwrap();
        list["screenshots"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_owned()).collect()
    }
}

/// Every value of the response header `name`, in order.
fn header_values<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    head.lines().filter_map(|l| l.strip_prefix(name)?.strip_prefix(": ")).collect()
}

#[test]
fn lists_newest_first_with_name_size_and_time() {
    let env = Env::new();
    assert_eq!(env.names(), Vec::<String>::new(), "a folder that isn't there lists as empty");
    env.shot("2026-12-08 14-03-21.png", b"old", 1000);
    env.shot("2026-12-08 14-03-22.png", b"newer!", 2000);
    env.shot("2026-12-08 14-03-22 (2).png", b"same time", 2000);
    // Last by name, but older than all: time decides before the name.
    env.shot("zzz.png", b"oldest", 500);
    let (_, _, body) = env.get("/api/screenshots");
    let list: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        list["screenshots"],
        json!([
            { "name": "2026-12-08 14-03-22.png", "size": 6, "modified": 2000 },
            { "name": "2026-12-08 14-03-22 (2).png", "size": 9, "modified": 2000 },
            { "name": "2026-12-08 14-03-21.png", "size": 3, "modified": 1000 },
            { "name": "zzz.png", "size": 6, "modified": 500 },
        ]),
        "newest first; equal times fall back to the name, newest first"
    );
    assert!(list.get("folder").is_none(), "the page never needs the Files tab's path: {list}");
    let get = |host: &str, cookie: &str| {
        env.raw(&format!("GET /api/screenshots HTTP/1.1\r\nHost: {host}\r\n{cookie}"), b"").0
    };
    assert_eq!(get("verso.local", &format!("Cookie: {}\r\n", env.cookie)), 200);
    assert_eq!(get("evil.example", &format!("Cookie: {}\r\n", env.cookie)), 403);
    assert_eq!(get("verso.local", ""), 401);
}

#[test]
fn leaves_out_temp_other_non_utf8_and_linked_files() {
    use std::os::unix::ffi::OsStringExt;
    let env = Env::new();
    env.shot("a.png", b"png", 10);
    env.shot("b.PNG", b"png", 20);
    env.shot("c.png.tmp", b"half", 30);
    env.shot("d.jpg", b"jpg", 30);
    env.shot("e.txt", b"txt", 30);
    env.shot(".png", b"no stem", 30);
    fs::create_dir(env.dir().join("folder.png")).unwrap();
    let fifo = std::ffi::CString::new(env.dir().join("pipe.png").as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let outside = env.dir().join("..").join("secret.png");
    fs::write(&outside, b"secret").unwrap();
    std::os::unix::fs::symlink(&outside, env.dir().join("link.png")).unwrap();
    let odd = std::ffi::OsString::from_vec(b"bad-\xff.png".to_vec());
    fs::write(env.dir().join(odd), b"png").unwrap();
    assert_eq!(env.names(), ["b.PNG", "a.png"]);

    // A folder that is itself a link isn't followed either.
    let real = env.dir().with_file_name("screenshots-real");
    fs::rename(env.dir(), &real).unwrap();
    std::os::unix::fs::symlink(&real, env.dir()).unwrap();
    assert_eq!(env.names(), Vec::<String>::new());
    assert_eq!(env.get("/api/screenshots/file?name=a.png").0, 404);
}

#[test]
fn serves_one_inline_as_a_fixed_image_and_refuses_bad_names() {
    let env = Env::new();
    env.shot("2026-12-08 14-03-21 (2).png", b"\x89PNG not really", 10);
    env.shot("a+b.png", b"plus", 10);
    let target = "/api/screenshots/file?name=2026-12-08%2014-03-21%20(2).png";
    let (status, head, body) = env.get(target);
    assert_eq!((status, body.as_slice()), (200, &b"\x89PNG not really"[..]));
    for (name, value) in [
        ("Content-Type", "image/png"),
        ("X-Content-Type-Options", "nosniff"),
        ("Content-Security-Policy", "sandbox; frame-ancestors 'none'"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
        ("Cache-Control", "private, no-store"),
    ] {
        assert_eq!(header_values(&head, name), [value], "{name} in {head}");
    }
    assert!(header_values(&head, "Content-Disposition").is_empty(), "inline: {head}");

    let (status, head, body) = env.get(&format!("{target}&download=1"));
    assert_eq!((status, body.as_slice()), (200, &b"\x89PNG not really"[..]));
    let disposition = header_values(&head, "Content-Disposition");
    assert!(disposition.len() == 1 && disposition[0].starts_with("attachment"), "{head}");
    assert!(header_values(&head, "Cross-Origin-Resource-Policy").is_empty(), "{head}");
    assert_eq!(env.get("/api/screenshots/file?name=missing.png&download=1").0, 404);
    assert_eq!(env.get("/api/screenshots/file?name=a%2Bb.png").2, b"plus");
    assert_eq!(env.get(target).0, 200);
    let (status, ..) =
        env.raw(&format!("GET {target} HTTP/1.1\r\nHost: evil.example\r\nCookie: {}\r\n", env.cookie), b"");
    assert_eq!(status, 403);
    assert_eq!(env.raw(&format!("GET {target} HTTP/1.1\r\nHost: verso.local\r\n"), b"").0, 401);

    // Not a plain `.png` name in the folder.
    fs::write(env.dir().join("..").join("secret.png"), b"secret").unwrap();
    std::os::unix::fs::symlink(env.dir().join("..").join("secret.png"), env.dir().join("link.png")).unwrap();
    std::os::unix::fs::symlink(env.dir().join("a+b.png"), env.dir().join("alias.png")).unwrap();
    fs::create_dir(env.dir().join("dir.png")).unwrap();
    env.shot("note.txt", b"txt", 10);
    let fifo = std::ffi::CString::new(env.dir().join("pipe.png").as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    env.shot("locked.png", b"png", 10);
    fs::set_permissions(env.dir().join("locked.png"), std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    let long = format!("{}.png", "a".repeat(251));
    let too_long = format!("{}.png", "a".repeat(252));
    for (name, status) in [
        ("../secret.png", 400),
        ("..%2Fsecret.png", 400),
        ("sub%2Fa.png", 400),
        ("sub%5Ca.png", 400),
        ("%2Fetc%2Fpasswd.png", 400),
        ("a%00.png", 400),
        ("a%0Ab.png", 400),
        ("a%E2%80%AEgnp.png", 400),
        ("..", 400),
        (".png", 400),
        ("", 400),
        ("note.txt", 400),
        ("a+b.png.tmp", 400),
        ("link.png", 404),
        ("alias.png", 404),
        ("dir.png", 404),
        ("pipe.png", 404),
        ("missing.png", 404),
        (&long, 404),
        (&too_long, 400),
        // What the storage refuses to open answers "not found", not an OS error.
        ("locked.png", 404),
    ] {
        let (got, _, body) = env.get(&format!("/api/screenshots/file?name={name}"));
        assert_eq!(got, status, "{name}");
        assert!(!String::from_utf8_lossy(&body).contains("secret"), "{name}");
        assert!(!String::from_utf8_lossy(&body).contains("os error"), "{name}");
        assert_eq!(env.delete(&format!("/api/screenshots/file?name={name}")).0, status, "delete {name}");
    }
    assert_eq!(env.get("/api/screenshots/file").0, 400);
}

#[test]
fn the_zip_holds_every_screenshot_stored_and_an_empty_folder_is_404() {
    let env = Env::new();
    assert_eq!(env.get("/api/screenshots.zip").0, 404, "no folder");
    fs::create_dir_all(env.dir()).unwrap();
    assert_eq!(env.get("/api/screenshots.zip").0, 404, "empty folder");
    env.shot("one.png", &[1; 500], 10);
    env.shot("two (2).png", &[2; 700], 20);
    env.shot("one.png.tmp", b"half", 30);
    std::os::unix::fs::symlink(env.dir().join("one.png"), env.dir().join("link.png")).unwrap();
    let (status, head, body) = env.get("/api/screenshots.zip");
    assert_eq!(status, 200);
    assert!(head.contains("verso-screenshots.zip"), "{head}");
    let mut zip = zip::ZipArchive::new(io::Cursor::new(body)).unwrap();
    assert_eq!(zip.len(), 2);
    for (name, byte, len) in [("two (2).png", 2u8, 700usize), ("one.png", 1, 500)] {
        let mut entry = zip.by_name(name).unwrap();
        assert_eq!(entry.compression(), zip::CompressionMethod::Stored, "{name}");
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, vec![byte; len], "{name}");
    }
    // No scratch file remains.
    assert!(
        fs::read_dir(env.store.root()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("scratch"))
    );
}

#[test]
fn deleting_removes_that_file_only_reports_it_and_needs_the_write_header() {
    let env = Env::new();
    env.shot("a.png", b"a", 10);
    env.shot("b.png", b"b", 20);
    let target = "/api/screenshots/file?name=a.png";
    let bare = |method: &str| {
        let head = format!("{method} {target} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\n", env.cookie);
        env.raw(&head, b"").0
    };
    assert_eq!(bare("DELETE"), 403, "no X-Verso-Request");
    assert_eq!(bare("PUT"), 403);
    assert_eq!(bare("POST"), 403);
    assert_eq!(env.names(), ["b.png", "a.png"]);
    let head =
        format!("DELETE {target} HTTP/1.1\r\nHost: evil.example\r\nCookie: {}\r\nX-Verso-Request: 1\r\n", env.cookie);
    assert_eq!(env.raw(&head, b"").0, 403);
    let head = format!("DELETE {target} HTTP/1.1\r\nHost: verso.local\r\nX-Verso-Request: 1\r\n");
    assert_eq!(env.raw(&head, b"").0, 401);

    assert_eq!(env.delete(target).0, 200);
    assert_eq!(env.names(), ["b.png"], "only that file");
    assert_eq!(*env.activity.0.lock().unwrap(), [Activity::Deleted { name: "a.png".into() }]);
    assert_eq!(env.delete(target).0, 404, "already gone");
    assert_eq!(env.delete("/api/screenshots/file").0, 400);
    // A link is not a screenshot.
    std::os::unix::fs::symlink(env.dir().join("b.png"), env.dir().join("link.png")).unwrap();
    assert_eq!(env.delete("/api/screenshots/file?name=link.png").0, 404);
    assert!(env.dir().join("link.png").symlink_metadata().is_ok() && env.dir().join("b.png").exists());
    let head = format!(
        "POST /api/screenshots HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\n",
        env.cookie
    );
    assert_eq!(env.raw(&head, b"").0, 404);
}

#[test]
fn the_zip_needs_a_login_and_this_host() {
    let env = Env::new();
    env.shot("a.png", b"a", 10);
    let target = "/api/screenshots.zip";
    let head = format!("GET {target} HTTP/1.1\r\nHost: evil.example\r\nCookie: {}\r\n", env.cookie);
    assert_eq!(env.raw(&head, b"").0, 403);
    assert_eq!(env.raw(&format!("GET {target} HTTP/1.1\r\nHost: verso.local\r\n"), b"").0, 401);
}

#[test]
fn the_zip_reserves_its_space_and_gives_it_back() {
    // Room for exactly one archive of this fixture (a 500-byte file).
    let room = FREE_SPACE_RESERVE + 500 + entry_overhead("a.png") + ARCHIVE_END;
    let env = Env::with_free(Arc::new(move |_| Ok(room)));
    env.shot("a.png", &[1; 500], 10);
    assert_eq!(env.get("/api/screenshots.zip").0, 200);
    assert_eq!(env.get("/api/screenshots.zip").0, 200, "the first build's reservation was released");
    env.shot("b.png", &[1; 1], 20);
    let (status, _, body) = env.get("/api/screenshots.zip");
    assert_eq!(status, 507, "a second file doesn't fit");
    assert!(String::from_utf8_lossy(&body).contains("Not enough free space"));
    // Listing and viewing need no reservation.
    assert_eq!(env.get("/api/screenshots/file?name=a.png").0, 200);
}

#[test]
fn a_file_that_grew_since_the_listing_is_reserved_for_beside_the_archive() {
    // Grow on the first free-space reading; the second, for the growth, must
    // see the first reservation held.
    let calls = Arc::new(AtomicUsize::new(0));
    let grow: Arc<Mutex<Option<std::path::PathBuf>>> = Arc::default();
    let (c, g) = (calls.clone(), grow.clone());
    let env = Env::with_free(Arc::new(move |_| {
        if c.fetch_add(1, Ordering::SeqCst) == 0 {
            let path = g.lock().unwrap().clone().unwrap();
            fs::OpenOptions::new().append(true).open(path).unwrap().write_all(&[2; 100]).unwrap();
            return Ok(10 * GIB);
        }
        // Room for the growth alone, not beside the archive's reservation.
        Ok(FREE_SPACE_RESERVE + 100)
    }));
    env.shot("a.png", &[1; 500], 10);
    *grow.lock().unwrap() = Some(env.dir().join("a.png"));
    let (status, ..) = env.get("/api/screenshots.zip");
    assert_eq!(calls.load(Ordering::SeqCst), 2, "the growth was reserved for");
    assert_eq!(status, 507);
}

#[test]
fn a_stopping_server_ends_the_zip_with_503() {
    let env = Env::new();
    env.shot("a.png", &[1; 500], 10);
    env.store.with_space_free(Arc::new(|_| Ok(10 * GIB)));
    let shots = Screenshots::new(env.store.clone(), env.activity.clone());
    assert_eq!(shots.zip(&Stop::stopped()).status, 503);
    assert!(
        fs::read_dir(env.store.root()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("scratch"))
    );
}
