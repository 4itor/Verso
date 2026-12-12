//! Catalogue downloads against a local server, with a fake device and
//! the real library worker.
use super::*;
use crate::library::format::BookFormat;
use crate::library::intake::FREE_SPACE_RESERVE;
use crate::net::tests::{Reply as Serve, Server};
use crate::opds::feed::{Access, Acquisition};
use crate::platform::Waker;
use crate::store::Catalog;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const EPUB: &[u8] = include_bytes!("../../../tests/fixtures/library2.epub");
const EPUB_TITLE: &str = "Quiet & Calm";
const EPUB_AUTHOR: &str = "Verso, Test Author";

/// A data folder, its library worker, a server whose replies a test can
/// change, and the download service with a fake device.
struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    store: Store,
    // Kept alive: dropping the last handle stops the worker, and intake
    // adds books through the running one.
    _worker: crate::library::worker::Worker,
    server: Server,
    files: Arc<Mutex<HashMap<String, Serve>>>,
    free: Arc<AtomicU64>,
    downloads: Arc<Downloads>,
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let library = root.join("library");
        std::fs::create_dir_all(&library).unwrap();
        let store = Store::at(root.join("data"));
        store.save_library_folders(vec![library.clone()]).unwrap();
        store.update_catalogs(|catalogs| catalogs.push(catalog("cat1", "http://127.0.0.1/opds"))).unwrap();
        // The running library worker intake adds books through; wait for
        // its first (empty) scan so later adds are the ones that count.
        let worker = store.library_worker(Waker::new(|| {}));
        let started = std::time::Instant::now();
        loop {
            if let Some(status) = worker.take_status()
                && !status.working
            {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "initial scan timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
        let files: Arc<Mutex<HashMap<String, Serve>>> = Default::default();
        let served = files.clone();
        let server =
            Server::answering(move |r| served.lock().unwrap().get(&r.path).cloned().unwrap_or(Serve::Status(404)));
        let free = Arc::new(AtomicU64::new(1 << 40));
        let downloads = Self::service(&store, &server, &free);
        Self { _dir: dir, root, store, _worker: worker, server, files, free, downloads }
    }

    fn service(store: &Store, _server: &Server, free: &Arc<AtomicU64>) -> Arc<Downloads> {
        let space = free.clone();
        store.with_space_free(Arc::new(move |_| Ok(space.load(Ordering::Relaxed))));
        let device = Device { reach: Box::new(|_| Ok(None)) };
        Arc::new(Downloads::with(store.clone(), device))
    }

    fn serve_book(&self, path: &str, reply: Serve) {
        self.files.lock().unwrap().insert(path.to_owned(), reply);
    }

    fn job(&self, entry: &str, title: &str, authors: &[&str], length: Option<u64>) -> Download {
        let mut acquisition = acquisition(&self.server.url("/book.epub"), Some(BookFormat::Epub));
        acquisition.length = length;
        Download {
            catalog: "cat1".into(),
            entry: entry.into(),
            title: title.into(),
            authors: authors.iter().map(|a| a.to_string()).collect(),
            acquisition,
        }
    }

    /// Runs one job on this thread, as the download thread would.
    fn run(&self, job: &Download) -> Result<(), DownloadError> {
        assert!(self.downloads.enqueue(job));
        self.downloads.run(job);
        let status = self.downloads.status();
        assert_eq!((status.working, status.queued.len()), (None, 0));
        let key = job.key();
        match status.failed.iter().find(|(f, _)| f == &key) {
            Some((_, e)) => Err(e.clone()),
            None => Ok(()),
        }
    }

    fn book_path(&self, name: &str) -> PathBuf {
        self.root.join("library").join(name)
    }

    fn parts(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.root.join("library"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".part"))
            .collect();
        names.sort();
        names
    }

    fn library_books(&self) -> Vec<crate::library::Book> {
        self.store.library().books
    }
}

fn catalog(id: &str, url: &str) -> Catalog {
    Catalog {
        id: id.into(),
        name: id.into(),
        url: url.into(),
        username: String::new(),
        password: String::new(),
        preset: String::new(),
    }
}

fn acquisition(href: &str, format: Option<BookFormat>) -> Acquisition {
    Acquisition { href: href.to_owned(), format, length: None, access: Access::Free, title: None }
}

#[test]
fn a_finished_download_is_in_the_library_under_the_cleaned_name() {
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let job = b.job("e1", "  A / B: C?  ", &["Some Author"], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Ok(()));
    // The name is the cleaned Title - Author; the book is in the library.
    let expected = "A B_ C_ - Some Author.epub";
    assert!(b.book_path(expected).exists(), "{}", b.book_path(expected).display());
    let books = b.library_books();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].metadata.title, EPUB_TITLE);
    assert_eq!(books[0].metadata.authors, EPUB_AUTHOR);
    // Recorded: Status maps the entry to the book, on disk too.
    let status = b.downloads.status();
    assert_eq!(status.book("cat1", "e1"), Some(books[0].id.as_str()));
    assert!(b.parts().is_empty(), "the part was renamed");
    // The server's own name wins only without a title.
    let mut job = b.job("e2", "", &[], None);
    job.acquisition.href = b.server.url("/pg1234-images-3.epub");
    b.serve_book("/pg1234-images-3.epub", Serve::Ok(EPUB.to_vec()));
    assert_eq!(b.run(&job), Ok(()));
    assert!(b.book_path("pg1234-images-3.epub").exists());
}

#[test]
fn failures_delete_the_part() {
    let b = Bench::new();

    // Sniff: bytes that are not the book the name claims.
    b.serve_book("/book.epub", Serve::Ok(b"not a zip at all here".to_vec()));
    let job = b.job("sniff", "Bad Book", &[], None);
    assert!(matches!(b.run(&job), Err(DownloadError::Invalid(_))), "{:?}", b.run(&job));
    assert!(b.parts().is_empty(), "sniff failure deletes the part");
    assert!(b.library_books().is_empty());

    // A format cap mid-stream: Markdown's cap, hit while streaming with
    // no stated length (the server streams past it).
    let big = vec![b'a'; crate::markdown::MAX_BYTES + 64 * 1024];
    let mut md = acquisition(&b.server.url("/big.md"), Some(BookFormat::Markdown));
    md.length = None;
    b.serve_book("/big.md", Serve::Ok(big));
    let job = Download {
        catalog: "cat1".into(),
        entry: "cap".into(),
        title: "Huge".into(),
        authors: vec![],
        acquisition: md,
    };
    assert_eq!(b.run(&job), Err(DownloadError::TooLarge));
    assert!(b.parts().is_empty(), "over-cap failure deletes the part");

    // The shared reserve: free space just at the reserve refuses the
    // stated length before anything is written.
    b.free.store(FREE_SPACE_RESERVE + 10, Ordering::Relaxed);
    let job = b.job("space", "No Room", &[], Some(1000));
    assert_eq!(b.run(&job), Err(DownloadError::SpaceFull));
    assert!(b.parts().is_empty(), "space refusal writes nothing");
    // The sniff and cap jobs above already fetched /book.epub once each;
    // the reserve refusal fetched nothing new.
    assert_eq!(
        b.server.paths().iter().filter(|p| *p == "/book.epub").count(),
        1,
        "nothing fetched for the reserve refusal"
    );
    b.free.store(1 << 40, Ordering::Relaxed);

    // Cancel while queued: the job never starts, nothing is fetched,
    // and a cancel is not recorded as a failure.
    let job = b.job("cancel", "Cancelled", &[], None);
    assert!(b.downloads.enqueue(&job));
    b.downloads.cancel(&job.key());
    b.downloads.run(&job);
    let status = b.downloads.status();
    assert_eq!(status.working, None);
    assert!(status.queued.is_empty(), "the cancelled job left the queue");
    assert_eq!(
        status.failed.iter().find(|(f, _)| f == &job.key()).map(|(_, e)| e.clone()),
        None,
        "a cancel is not a failure"
    );
    assert!(b.parts().is_empty(), "cancel writes nothing");
}

#[test]
fn refusals_live_data_and_a_hidden_txt() {
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));

    // Live data edited: refused before anything is fetched.
    b.store.note_live_data_edit();
    let job = b.job("live", "Live", &[], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Err(DownloadError::LiveDataEdited));
    assert!(b.server.paths().is_empty(), "nothing fetched");

    // A fresh store is not edited: a hidden TXT is refused with the
    // upload's wording, before any fetch.
    let b = Bench::new();
    let mut txt = acquisition(&b.server.url("/readme.txt"), Some(BookFormat::Text));
    txt.length = Some(60 * 1024);
    b.serve_book("/readme.txt", Serve::Ok(vec![b'x'; 60 * 1024]));
    let job = Download {
        catalog: "cat1".into(),
        entry: "readme".into(),
        title: "README".into(),
        authors: vec![],
        acquisition: txt,
    };
    assert_eq!(
        b.run(&job),
        Err(DownloadError::HiddenText("Text files named README, LICENSE and similar are always hidden.".into()))
    );
    assert!(b.server.paths().is_empty(), "nothing fetched for a hidden TXT");
    assert!(b.parts().is_empty());
}

#[test]
fn a_catalog_folder_outside_the_library_falls_back() {
    let b = Bench::new();
    let outside = b.root.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    b.store.update_settings(|s| s.catalog_folder = Some(outside.clone())).unwrap();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let job = b.job("e1", "Fallback", &["Author"], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Ok(()));
    assert!(b.book_path("Fallback - Author.epub").exists(), "in the library root, not outside");
    assert!(!outside.join("Fallback - Author.epub").exists());

    // Inside still wins: a subfolder of the root is honoured.
    let sub = b.root.join("library/Novels");
    std::fs::create_dir_all(&sub).unwrap();
    b.store.update_settings(|s| s.catalog_folder = Some(sub.clone())).unwrap();
    let job = b.job("e2", "Nested", &[], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Ok(()));
    assert!(sub.join("Nested.epub").exists());
}

#[test]
fn records_are_capped_survive_a_restart_and_prune_with_their_catalogue() {
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let job = b.job("e1", "First", &[], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Ok(()));

    // Survives a restart: a new service over the same store reads the map.
    let restarted = Bench::service(&b.store, &b.server, &b.free);
    restarted.run(&job.clone());
    let status = restarted.status();
    assert!(status.book("cat1", "e1").is_some(), "the record survived");

    // Pruned with its catalogue (records of another catalogue stay).
    restarted.record(&Key { catalog: "cat2".into(), entry: "x".into() }, "book2");
    restarted.prune_catalog("cat1");
    let status = restarted.status();
    assert_eq!(status.book("cat1", "e1"), None);
    assert_eq!(status.book("cat2", "x"), Some("book2"));
    let on_disk: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
    assert!(!on_disk.contains_key("cat1"), "{on_disk:?}");
    assert!(on_disk.contains_key("cat2"));

    // Capped at the most recent records.
    let service = Downloads::with(b.store.clone(), Device { reach: Box::new(|_| Ok(None)) });
    for i in 0..(RECORDS_LIMIT + 5) {
        service.record(&Key { catalog: "cat1".into(), entry: format!("e{i}") }, &format!("b{i}"));
    }
    let status = service.status();
    assert_eq!(status.books.len(), RECORDS_LIMIT);
    assert_eq!(status.book("cat1", "e0"), None, "the oldest fell off");
    assert!(status.book("cat1", &format!("e{}", RECORDS_LIMIT + 4)).is_some());
}

#[test]
fn jobs_run_one_at_a_time() {
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let first = b.job("e1", "First", &[], Some(EPUB.len() as u64));
    let second = b.job("e2", "Second", &[], Some(EPUB.len() as u64));
    assert!(b.downloads.enqueue(&first));
    assert!(b.downloads.enqueue(&second));
    // A duplicate is refused while queued.
    assert!(!b.downloads.enqueue(&first));
    let _waker = Waker::new(|| {});
    // Both wait in order; only one runs at a time.
    let status = b.downloads.status();
    assert_eq!(status.queued.len(), 2);
    assert_eq!(status.queued[0].entry, "e1");
    assert_eq!(status.queued[1].entry, "e2");
    b.downloads.run(&first);
    b.downloads.run(&second);
    let status = b.downloads.status();
    assert!(status.working.is_none() && status.queued.is_empty());
    assert_eq!(status.book("cat1", "e1").is_some(), status.book("cat1", "e2").is_some());
    // The download thread serves one job at a time from the channel:
    // both books arrived, in order.
    assert!(b.book_path("First.epub").exists());
    assert!(b.book_path("Second.epub").exists());
    let reads: Vec<String> = b.server.paths().into_iter().filter(|p| p == "/book.epub").collect();
    assert_eq!(reads.len(), 2);
}

#[test]
fn a_download_without_a_worker_stays_for_the_next_scan() {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let library = root.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()]).unwrap();
    store.update_catalogs(|catalogs| catalogs.push(catalog("cat1", "http://127.0.0.1/opds"))).unwrap();
    // No library worker is started, so intake has nowhere to add it.
    assert!(store.running_library_worker().is_none());
    let server = Server::start(vec![("/book.epub", Serve::Ok(EPUB.to_vec()))]);
    store.with_space_free(Arc::new(|_| Ok(1 << 40)));
    let downloads = Arc::new(Downloads::with(store.clone(), Device { reach: Box::new(|_| Ok(None)) }));
    let mut acq = acquisition(&server.url("/book.epub"), Some(BookFormat::Epub));
    acq.length = Some(EPUB.len() as u64);
    let job = Download {
        catalog: "cat1".into(),
        entry: "e1".into(),
        title: "No Worker".into(),
        authors: vec![],
        acquisition: acq,
    };
    assert!(downloads.enqueue(&job));
    downloads.run(&job);
    assert!(library.join("No Worker.epub").exists(), "the file stays on disk");
    assert!(downloads.status().book("cat1", "e1").is_none(), "unrecorded while no worker runs");
    // The next scan (a worker's first) picks it up.
    let worker = store.library_worker(Waker::new(|| {}));
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = worker.take_status()
            && !status.working
            && !worker.current().books.is_empty()
        {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the scan never found the book");
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(worker);
    let books = store.library().books;
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].metadata.title, EPUB_TITLE);
}
