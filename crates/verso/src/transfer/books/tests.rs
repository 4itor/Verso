//! Shared helpers for the Books tab tests: `Env` (a real server over a
//! temporary library), recorded activity and EPUB bytes. The tests are in
//! `tests/`.

use super::*;
use crate::annotations::{Annotation, Collection};
use crate::document::{Position, TextRange};
use crate::library::epub::tests::fixture;
use crate::library::intake::FREE_SPACE_RESERVE;
use crate::platform::Waker;
use crate::transfer::api::{Api, Context};
use crate::transfer::auth::Auth;
use crate::transfer::server::{Server, Timeouts};
use std::net::TcpStream;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

mod destinations;
mod highlight_exports;
mod listing;
mod markdown_files;
mod store_books;
mod uploads;

#[derive(Default)]
struct RecordedActivity {
    events: Mutex<Vec<String>>,
    next: AtomicU64,
    receiving: AtomicU64,
}

impl ActivitySink for RecordedActivity {
    fn begin_receiving(&self, name: String) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.receiving.fetch_add(1, Ordering::SeqCst);
        self.events.lock().unwrap().push(format!("begin:{id}:{name}"));
        id
    }

    fn finish_receiving(&self, id: u64, received: Option<Activity>) {
        self.receiving.fetch_sub(1, Ordering::SeqCst);
        self.events.lock().unwrap().push(format!("finish:{id}:{received:?}"));
    }

    fn push(&self, activity: Activity) {
        self.events.lock().unwrap().push(format!("push:{activity:?}"));
    }
}

struct Env {
    _dir: tempfile::TempDir,
    library_dir: PathBuf,
    outside_dir: PathBuf,
    store: Store,
    worker: library::worker::Worker,
    _pause: Option<library::worker::CoverPause>,
    server: Server,
    cookie: String,
    free_bytes: Arc<AtomicU64>,
    activity: Arc<RecordedActivity>,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let library_dir = dir.path().join("library");
        let outside_dir = dir.path().join("outside");
        std::fs::create_dir_all(&library_dir).unwrap();
        std::fs::create_dir_all(&outside_dir).unwrap();
        let store = Store::at(dir.path().join("data"));
        store.save_library_folders(vec![library_dir.clone()]).unwrap();
        let worker = store.library_worker(Waker::new(|| {}));
        // Wait for the initial empty startup scan to finish so later tests
        // can prove PathChange::Add runs no scan pass.
        let started = Instant::now();
        loop {
            if let Some(status) = worker.take_status()
                && !status.working
            {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "initial scan timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
        let pause = Some(worker.pause_covers());
        let free_bytes = Arc::new(AtomicU64::new(500 * 1024 * 1024));
        let activity = Arc::new(RecordedActivity::default());
        store.with_space_free(Arc::new({
            let free = free_bytes.clone();
            move |_| Ok(free.load(Ordering::SeqCst))
        }));
        let books = Books::new(store.clone(), worker.clone(), activity.clone());
        let api = Arc::new(Api::new(
            Auth::with_code("4827".into()),
            Context {
                port: 80,
                names: Box::new(|| vec!["verso.local".into()]),
                status: Box::new(|| json!({ "name": "verso.local" })),
                changed: Box::new(|| {}),
                books: Some(books),
                dictionaries: None,
                files: None,
                translate: None,
                screenshots: None,
                progress_sync: None,
                catalogs: None,
            },
        ));
        let server = Server::start("127.0.0.1:0".parse().unwrap(), api, Timeouts::default()).unwrap();
        let mut env = Self {
            _dir: dir,
            library_dir,
            outside_dir,
            store,
            worker,
            _pause: pause,
            server,
            cookie: String::new(),
            free_bytes,
            activity,
        };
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
        let status = head[9..12].parse().unwrap();
        (status, head, raw[split + 4..].to_vec())
    }

    fn req(&self, method: &str, target: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
        let head = format!(
            "{method} {target} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\n",
            self.cookie
        );
        self.raw(&head, body)
    }

    fn json(&self, method: &str, target: &str, body: &[u8]) -> (u16, Value) {
        let (status, _, body) = self.req(method, target, body);
        (
            status,
            serde_json::from_slice(&body)
                .unwrap_or_else(|e| panic!("status {status}, body {:?}: {e}", String::from_utf8_lossy(&body))),
        )
    }

    fn upload(&self, folder: &Path, name: &str, bytes: &[u8]) -> (u16, Value) {
        let target = format!("/api/books?folder={}&name={}", encode(folder.to_str().unwrap()), encode(name));
        self.json("PUT", &target, bytes)
    }
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn epub_bytes(title: &str, author: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let opf = format!(
        r#"<package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title><dc:creator>{author}</dc:creator></metadata></package>"#
    );
    fixture(tmp.path(), &opf, extra).unwrap();
    std::fs::read(tmp.path()).unwrap()
}

fn fixture_bytes(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}
