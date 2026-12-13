//! Catalogue downloads against a local server, with a fake device and
//! the real library worker. The restart, load and prune tests go
//! through the public paths — a service's `download`/`activate`, a new
//! service over the same store, and a real catalogue removal through
//! `Store::update_catalogs` — rather than priming the in-memory
//! records directly.
use super::*;
use crate::library::format::BookFormat;
use crate::library::intake::FREE_SPACE_RESERVE;
use crate::net::tests::{Gate, Reply as Serve, Server};
use crate::opds::feed::{Access, Acquisition, Entry, EntryKind};
use crate::platform::Waker;
use crate::store::Catalog;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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
    /// How often the free-space hook was asked (see `service`).
    probes: Arc<AtomicU64>,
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
        let probes = Arc::new(AtomicU64::new(0));
        let downloads = Self::service(&store, &server, &free, &probes);
        Self { _dir: dir, root, store, _worker: worker, server, files, free, probes, downloads }
    }

    fn service(store: &Store, _server: &Server, free: &Arc<AtomicU64>, probes: &Arc<AtomicU64>) -> Arc<Downloads> {
        let space = free.clone();
        let probes = probes.clone();
        store.with_space_free(Arc::new(move |_| {
            probes.fetch_add(1, Ordering::Relaxed);
            Ok(space.load(Ordering::Relaxed))
        }));
        let device = Device { reach: Box::new(|_| Ok(None)) };
        let service = Arc::new(Downloads::with(store.clone(), device));
        // Register it as the store's service, as `catalog_downloads()`
        // would have: `update_catalogs`'s removal hook reaches the
        // started service through the lock, and the bench's direct
        // construction must be findable there for the prune tests (and
        // the real service is, in production).
        store.install_catalog_downloads(service.clone());
        service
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
        let queued = self.downloads.enqueue(job.clone()).expect("the job queued");
        self.downloads.run(&queued);
        let status = self.downloads.status();
        assert_eq!((status.working, status.queued.len()), (None, 0));
        let key = job.key();
        match status.failed.iter().find(|(f, _)| f == &key) {
            Some((_, e)) => Err(e.clone()),
            None => Ok(()),
        }
    }

    /// Runs the public path: `download()` starts the service's thread
    /// (which loads the records first) and this waits for the job to
    /// settle, reporting its failure entry as `run` does.
    fn download_and_wait(&self, service: &Arc<Downloads>, job: &Download) -> Result<(), DownloadError> {
        service.download(job.clone(), &Waker::new(|| {}));
        let started = std::time::Instant::now();
        loop {
            let status = service.status();
            if status.working.is_none() && status.queued.is_empty() {
                let key = job.key();
                return match status.failed.iter().find(|(f, _)| f == &key) {
                    Some((_, e)) => Err(e.clone()),
                    None => Ok(()),
                };
            }
            assert!(started.elapsed() < Duration::from_secs(10), "the download never settled: {status:?}");
            std::thread::sleep(Duration::from_millis(5));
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
    // A sample enters the library too, but is not recorded for its
    // entry: the catalogue still offers the book itself.
    let mut job = b.job("e3", "Sample Book", &[], None);
    job.acquisition.access = Access::Sample;
    assert_eq!(b.run(&job), Ok(()));
    assert!(b.book_path("Sample Book.epub").exists());
    assert!(b.library_books().iter().any(|book| book.path.ends_with("Sample Book.epub")));
    assert_eq!(b.downloads.status().book("cat1", "e3"), None);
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

    // An HTML page answering a text or Markdown download (a captive
    // portal, an expired login) is refused by its type or its first
    // bytes, though any bytes would pass as text.
    for (path, format, reply) in [
        (
            "/portal.txt",
            BookFormat::Text,
            Serve::Answer(200, "Content-Type: text/html\r\n".into(), vec![b'x'; 60 * 1024]),
        ),
        ("/portal.md", BookFormat::Markdown, Serve::Ok(b"\n<!DOCTYPE html><html>Sign in</html>".to_vec())),
    ] {
        b.serve_book(path, reply);
        let job = Download {
            catalog: "cat1".into(),
            entry: path.into(),
            title: "Portal".into(),
            authors: vec![],
            acquisition: acquisition(&b.server.url(path), Some(format)),
        };
        assert!(matches!(b.run(&job), Err(DownloadError::Invalid(_))), "{path}: {:?}", b.run(&job));
        assert!(b.parts().is_empty(), "{path}: an HTML page deletes the part");
    }
    assert!(b.library_books().is_empty());

    // A format cap mid-stream, for real: Markdown's cap, hit while
    // streaming a chunked body with no stated length (there is no
    // Content-Length to stop on early).
    let big = vec![b'a'; crate::markdown::MAX_BYTES + 64 * 1024];
    let mut md = acquisition(&b.server.url("/big.md"), Some(BookFormat::Markdown));
    md.length = None;
    b.serve_book("/big.md", Serve::Chunked(big));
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
    let queued = b.downloads.enqueue(job.clone()).expect("the job queued");
    b.downloads.cancel(&job.key());
    b.downloads.run(&queued);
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

    // Survives a restart: a new store over the same data folder (a
    // process restart) makes its service through the public accessor,
    // activated the way a page would, and reads the map back off disk.
    // A fresh store keeps this test's service the one the removal hook
    // reaches, as in production; the bench's own service above is a
    // test-only construction.
    let restarted_store = Store::at(b.root.join("data"));
    restarted_store.with_space_free({
        let free = b.free.clone();
        Arc::new(move |_| Ok(free.load(Ordering::Relaxed)))
    });
    // A fresh store's library-worker slot is empty (the bench's worker
    // is registered on the bench's store): point the restarted store
    // at it, so its downloads add books through the running worker the
    // way a restarted process's would.
    restarted_store.install_library_worker(&b._worker);
    let restarted = restarted_store.catalog_downloads();
    let seen = Arc::new(AtomicUsize::new(0));
    let seen_waker = {
        let seen = seen.clone();
        Waker::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        })
    };
    restarted.activate(&seen_waker);
    let started = std::time::Instant::now();
    loop {
        if let Some(book) = restarted.status().book("cat1", "e1") {
            assert!(!book.is_empty(), "the record survived the restart");
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the load never landed: {:?}", restarted.status());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(seen.load(Ordering::SeqCst) > 0, "the page was woken when the records landed");

    // A second catalogue's record, made the real way (a finished
    // download of its own), then cat1's removal through the public
    // write path prunes only cat1's — off that thread's queue, so the
    // test waits for the prune to land on status and disk.
    let cat2 = catalog("cat2", &b.server.url("/opds"));
    restarted_store.update_catalogs(|catalogs| catalogs.push(cat2)).unwrap();
    let mut other = b.job("other", "Other Book", &[], Some(EPUB.len() as u64));
    other.catalog = "cat2".into();
    assert_eq!(b.download_and_wait(&restarted, &other), Ok(()));
    assert!(restarted.status().book("cat2", "other").is_some());
    assert!(restarted.status().book("cat1", "e1").is_some());

    restarted_store.update_catalogs(|catalogs| catalogs.retain(|c| c.id != "cat1")).unwrap();
    let started = std::time::Instant::now();
    loop {
        let status = restarted.status();
        let on_disk: Vec<(String, String, String)> =
            serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
        if status.book("cat1", "e1").is_none()
            && !on_disk.iter().any(|r| r.0 == "cat1")
            && on_disk.iter().any(|r| r.0 == "cat2")
            && status.book("cat2", "other").is_some()
        {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the prune never landed: {status:?} {on_disk:?}");
        std::thread::sleep(Duration::from_millis(5));
    }

    // Capped at the most recent records: the cap is a property of the
    // records file, so load one of RECORDS_LIMIT + 5 records (written
    // as another service would have left them — the ordered list,
    // oldest first) and read it back through a fresh service's
    // activation — one write, not one per record.
    let capped: Vec<(String, String, String)> =
        (0..(RECORDS_LIMIT + 5)).map(|i| ("cat1".to_owned(), format!("e{i}"), format!("b{i}"))).collect();
    restarted_store.update_catalogs(|catalogs| catalogs.push(catalog("cat1", &b.server.url("/opds")))).unwrap();
    crate::store::atomic_bytes(&b.store.root().join(FILE), &serde_json::to_vec(&capped).unwrap()).unwrap();
    let capped_service = Store::at(b.root.join("data")).catalog_downloads();
    capped_service.activate(&Waker::new(|| {}));
    let started = std::time::Instant::now();
    loop {
        if capped_service.status().books.len() == RECORDS_LIMIT {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the capped load never landed: {} books",
            capped_service.status().books.len()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let status = capped_service.status();
    assert_eq!(status.books.len(), RECORDS_LIMIT);
    assert_eq!(status.book("cat1", "e0"), None, "the oldest fell off");
    assert!(status.book("cat1", &format!("e{}", RECORDS_LIMIT + 4)).is_some());
    // The over-cap load persisted its filtered snapshot: the file on
    // disk is the capped ordered list, oldest kept first, not the
    // oversized one it read.
    let started = std::time::Instant::now();
    loop {
        let on_disk: Vec<(String, String, String)> =
            serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
        if on_disk.len() == RECORDS_LIMIT
            && on_disk[0].1 == "e5"
            && on_disk[RECORDS_LIMIT - 1].1 == format!("e{}", RECORDS_LIMIT + 4)
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the filtered snapshot was never persisted: {} records on disk",
            on_disk.len()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn records_keep_their_chronology_across_a_restart_for_eviction() {
    // The cap evicts the oldest record — but only if the file still
    // knows the order after a restart. These records are deliberately
    // nonlexical in both keys: chronology runs `zcat/e9` (oldest),
    // `acat/e0`, `mcat/e5`, … while a sorted map would order them
    // `acat` first and `zcat` last, evicting the newest-looking
    // catalogue's oldest first. Written as a service would leave
    // them (the ordered list, oldest first), read back through a
    // fresh service, then pushed past the cap one at a time: each
    // eviction must take the chronologically oldest record left,
    // whatever its catalogue or entry name sorts as.
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    for id in ["acat", "mcat", "zcat"] {
        b.store
            .update_catalogs(|catalogs| {
                if !catalogs.iter().any(|c| c.id == id) {
                    catalogs.push(catalog(id, &b.server.url("/opds")));
                }
            })
            .unwrap();
    }
    // Chronological order, oldest first, deliberately scrambled
    // against every sorted order (catalogue-major and entry-major).
    let mut records: Vec<(String, String, String)> = (0..RECORDS_LIMIT)
        .map(|i| {
            let catalog = ["zcat", "acat", "mcat"][i % 3].to_owned();
            let entry = format!("e{}", (i * 7919) % RECORDS_LIMIT);
            (catalog, entry, format!("b{i}"))
        })
        .collect();
    assert_eq!(records.len(), RECORDS_LIMIT);
    // The scramble is a permutation: no duplicate (catalog, entry).
    let distinct: std::collections::HashSet<(&String, &String)> = records.iter().map(|(c, e, _)| (c, e)).collect();
    assert_eq!(distinct.len(), RECORDS_LIMIT, "the scrambled order is a permutation");
    crate::store::atomic_bytes(&b.store.root().join(FILE), &serde_json::to_vec(&records).unwrap()).unwrap();

    let restarted_store = Store::at(b.root.join("data"));
    restarted_store.with_space_free({
        let free = b.free.clone();
        Arc::new(move |_| Ok(free.load(Ordering::Relaxed)))
    });
    restarted_store.install_library_worker(&b._worker);
    let restarted = restarted_store.catalog_downloads();
    restarted.activate(&Waker::new(|| {}));
    let started = std::time::Instant::now();
    loop {
        if restarted.status().books.len() == RECORDS_LIMIT {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the load never landed: {} books",
            restarted.status().books.len()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(restarted.status().books.len(), RECORDS_LIMIT);
    for (catalog, entry, book) in &records {
        assert_eq!(restarted.status().book(catalog, entry), Some(book.as_str()), "{catalog}/{entry}");
    }

    // Three new downloads, each evicting exactly the then-oldest
    // record — the head of the on-disk order, not the lexically
    // first key — through the restarted service itself (the public
    // path, as a restarted process would run them).
    for n in 0..3 {
        let (oldest_catalog, oldest_entry, _) = records.remove(0);
        let job = b.job(&format!("new-{n}"), &format!("New {n}"), &[], Some(EPUB.len() as u64));
        assert_eq!(b.download_and_wait(&restarted, &job), Ok(()), "new download {n}");
        assert_eq!(
            restarted.status().book(&oldest_catalog, &oldest_entry),
            None,
            "eviction {n} took {oldest_catalog}/{oldest_entry}, not the chronological oldest"
        );
        assert!(restarted.status().book("cat1", &format!("new-{n}")).is_some());
        assert_eq!(restarted.status().books.len(), RECORDS_LIMIT);
        // Every surviving record still resolves to its own book.
        for (catalog, entry, book) in &records {
            assert_eq!(restarted.status().book(catalog, entry), Some(book.as_str()), "{catalog}/{entry}");
        }
    }
    // And the file on disk is still the ordered list, oldest first:
    // the three evicted heads are gone, the survivors keep their
    // relative order, and the new records end it.
    let on_disk: Vec<(String, String, String)> =
        serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
    assert_eq!(on_disk.len(), RECORDS_LIMIT);
    assert_eq!(&on_disk[..RECORDS_LIMIT - 3], records.as_slice());
    assert_eq!(on_disk[RECORDS_LIMIT - 3].1, "new-0");
    assert_eq!(on_disk[RECORDS_LIMIT - 2].1, "new-1");
    assert_eq!(on_disk[RECORDS_LIMIT - 1].1, "new-2");
}

#[test]
fn a_cold_load_persists_the_filtered_snapshot_for_a_removed_catalogue() {
    // A catalogue removed while Verso was off leaves records in the
    // file: the cold load drops them from the map AND writes the
    // filtered snapshot back, so the next start never reads them again.
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let job = b.job("e1", "First", &[], Some(EPUB.len() as u64));
    assert_eq!(b.run(&job), Ok(()));
    // cat2's record exists only in the file (written as another
    // service would have left it); cat2 is then removed before the
    // fresh service ever loads.
    let mut seeded: Vec<(String, String, String)> =
        serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
    seeded.push(("cat2".into(), "x1".into(), "bx".into()));
    crate::store::atomic_bytes(&b.store.root().join(FILE), &serde_json::to_vec(&seeded).unwrap()).unwrap();
    assert!(seeded.iter().any(|r| r.0 == "cat2") && seeded.iter().any(|r| r.0 == "cat1"), "both records are on disk");
    let fresh_store = Store::at(b.root.join("data"));
    fresh_store.with_space_free({
        let free = b.free.clone();
        Arc::new(move |_| Ok(free.load(Ordering::Relaxed)))
    });
    fresh_store.install_library_worker(&b._worker);
    let fresh = fresh_store.catalog_downloads();
    fresh.activate(&Waker::new(|| {}));
    let started = std::time::Instant::now();
    loop {
        let status = fresh.status();
        let on_disk: Vec<(String, String, String)> =
            serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap();
        if status.book("cat1", "e1").is_some()
            && status.book("cat2", "x1").is_none()
            && !on_disk.iter().any(|r| r.0 == "cat2")
            && on_disk.iter().any(|r| r.0 == "cat1")
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the removed catalogue's records were never pruned from disk: {status:?} {on_disk:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_unreadable_records_file_is_neither_set_aside_nor_written_over() {
    use std::os::unix::fs::PermissionsExt;
    // A records file that exists but can't be read (a permission error,
    // not a broken file) may hold every record: a later download must
    // not replace it with this session's records alone.
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    assert_eq!(b.run(&b.job("e1", "First", &[], Some(EPUB.len() as u64))), Ok(()));
    let path = b.store.root().join(FILE);
    let before = std::fs::read(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // Root reads through any mode: nothing to show here.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let fresh_store = Store::at(b.root.join("data"));
    fresh_store.with_space_free({
        let free = b.free.clone();
        Arc::new(move |_| Ok(free.load(Ordering::Relaxed)))
    });
    fresh_store.install_library_worker(&b._worker);
    let fresh = fresh_store.catalog_downloads();
    // The thread loads the records ahead of the job, then the job
    // finishes and would record.
    let job = b.job("e2", "Second", &[], Some(EPUB.len() as u64));
    assert_eq!(b.download_and_wait(&fresh, &job), Ok(()));
    assert!(fresh.status().book("cat1", "e2").is_some(), "the session still shows its own download");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file was not written over");
    assert!(!path.with_extension("json.bad").exists(), "the file was not set aside");
}

#[test]
fn jobs_run_one_at_a_time() {
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let first = b.job("e1", "First", &[], Some(EPUB.len() as u64));
    let second = b.job("e2", "Second", &[], Some(EPUB.len() as u64));
    let first_queued = b.downloads.enqueue(first.clone()).expect("the first job queued");
    let second_queued = b.downloads.enqueue(second.clone()).expect("the second job queued");
    // A duplicate is refused while queued.
    assert!(b.downloads.enqueue(first.clone()).is_none());
    let _waker = Waker::new(|| {});
    // Both wait in order; only one runs at a time.
    let status = b.downloads.status();
    assert_eq!(status.queued.len(), 2);
    assert_eq!(status.queued[0].entry, "e1");
    assert_eq!(status.queued[1].entry, "e2");
    b.downloads.run(&first_queued);
    b.downloads.run(&second_queued);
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
    let queued = downloads.enqueue(job.clone()).expect("the job queued");
    downloads.run(&queued);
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

#[test]
fn a_real_download_cancelled_while_queued_never_steals_a_retry() {
    // The real `download()` worker serializes jobs on its channel. A job
    // cancelled while queued behind a gated one is removed from the
    // queue itself, so the stale copy in the channel cannot run as the
    // retry queued behind it (same entry, another format).
    let b = Bench::new();
    let gate = Gate::new();
    b.serve_book("/book.epub", Serve::Gated(EPUB.to_vec(), 512, gate.clone()));
    let blocker = b.job("blocker", "Blocker", &[], Some(EPUB.len() as u64));

    let waker = Waker::new(|| {});
    b.downloads.download(blocker, &waker);
    // Wait until the gated first response is streaming.
    let started = std::time::Instant::now();
    loop {
        let status = b.downloads.status();
        if status.working.is_some()
            && status.working.as_ref().is_some_and(|(_, s)| matches!(s, Step::Downloading { .. }))
        {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the gated download never started");
        std::thread::sleep(Duration::from_millis(5));
    }
    // Queue the entry's epub job, cancel it, then retry the same entry
    // as another format (a TXT here: its failure is the observable).
    let epub_job = b.job("e1", "Same Entry", &["Author"], Some(EPUB.len() as u64));
    let key = epub_job.key();
    b.downloads.download(epub_job, &waker);
    b.downloads.cancel(&key);
    let mut txt = acquisition(&b.server.url("/book.txt"), Some(BookFormat::Text));
    txt.length = Some(60);
    b.serve_book("/book.txt", Serve::Ok(vec![b'x'; 60]));
    let txt_job = Download {
        catalog: "cat1".into(),
        entry: "e1".into(),
        title: "Same Entry".into(),
        authors: vec!["Author".into()],
        acquisition: txt,
    };
    b.downloads.download(txt_job, &waker);
    gate.open();
    // Let the worker drain: the blocker finishes, the cancelled epub
    // skips, the txt retry fails as a hidden txt (60 bytes, under the
    // text-files rule's floor) — the epub never returns.
    let started = std::time::Instant::now();
    loop {
        let status = b.downloads.status();
        if status.working.is_none() && status.queued.is_empty() && status.failed.iter().any(|(f, _)| f == &key) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the queue never drained: {status:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = b.downloads.status();
    assert_eq!(
        status.failed.iter().find(|(f, _)| f == &key).map(|(_, e)| e.clone()),
        Some(DownloadError::HiddenText(
            "Text files under 50 KB are hidden. Change this in Settings → Library → Text files.".into()
        )),
        "the retry ran as the txt job, not the cancelled epub"
    );
    assert!(!b.book_path("Same Entry - Author.epub").exists(), "the cancelled epub never ran");
    assert!(b.book_path("Blocker.epub").exists(), "the gated download finished");
}

#[test]
fn cancelling_midstream_after_actual_part_bytes_is_cancelled_and_cleaned() {
    // A cancel while the gated body is paused, after actual part bytes
    // arrived, reports Cancelled (not a fetch or space word) and the
    // part is deleted.
    let b = Bench::new();
    let gate = Gate::new();
    b.serve_book("/book.epub", Serve::Gated(EPUB.to_vec(), 512, gate.clone()));
    let job = b.job("mid", "Midstream", &[], Some(EPUB.len() as u64));
    let key = job.key();
    let downloads = b.downloads.clone();
    let waker = Waker::new(|| {});
    downloads.download(job, &waker);
    // Wait until actual bytes are on the part file (the write is
    // buffered only by the OS page cache, so the size shows at once).
    let started = std::time::Instant::now();
    loop {
        let arrived = b
            .parts()
            .iter()
            .any(|name| std::fs::metadata(b.root.join("library").join(name)).is_ok_and(|m| m.len() >= 512));
        if arrived {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no part bytes arrived; parts={:?} status={:?}",
            b.parts(),
            downloads.status().working
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    downloads.cancel(&key);
    gate.open();
    let started = std::time::Instant::now();
    loop {
        let status = downloads.status();
        if status.working.is_none() && status.queued.is_empty() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the cancelled download never stopped");
        std::thread::sleep(Duration::from_millis(10));
    }
    let status = downloads.status();
    assert!(
        status.failed.iter().find(|(f, _)| f == &key).is_none()
            || matches!(status.failed.iter().find(|(f, _)| f == &key).map(|(_, e)| e), Some(DownloadError::Cancelled)),
        "a cancel mid-stream reports Cancelled: {status:?}"
    );
    assert!(b.parts().is_empty(), "the cancelled part was deleted");
    assert!(b.library_books().is_empty());
}

#[test]
fn an_underreported_length_is_reserved_before_each_chunk() {
    // The feed declares 1 byte; the server sends a whole book. The
    // excess over the declared length is reserved before each chunk is
    // written, so with room only for the reserve the download refuses
    // as SpaceFull — while the book itself would fit the cap.
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let declares_one = FREE_SPACE_RESERVE + 100;
    b.free.store(declares_one, Ordering::Relaxed);
    let mut job = b.job("under", "Underreported", &[], Some(1));
    job.acquisition.href = b.server.url("/book.epub");
    assert_eq!(b.run(&job), Err(DownloadError::SpaceFull));
    assert!(b.parts().is_empty(), "the refusing chunk was never written past the reserve");
    // With room to spare the same download succeeds.
    b.free.store(1 << 40, Ordering::Relaxed);
    assert_eq!(b.run(&job), Ok(()));
    assert!(b.book_path("Underreported.epub").exists());
}

#[test]
fn a_competing_reservation_between_check_and_write_finds_the_room_held() {
    // The excess over the declared length is reserved in the chunk
    // check and held across the write: a competing receive that reserves
    // in between (the before-write hook runs exactly there) finds the
    // room already held and is refused, and the download completes. The
    // room beyond the reserve covers the book plus a little; the feed
    // declares 1 byte, so the whole book is "excess".
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    b.free.store(FREE_SPACE_RESERVE + EPUB.len() as u64 + 1000, Ordering::Relaxed);
    let space = b.store.space().clone();
    let dir = b.root.join("library");
    let room = EPUB.len() as u64 + 999;
    let outcome: Arc<Mutex<Option<bool>>> = Arc::new(Mutex::new(None));
    let held: Arc<Mutex<Option<intake::Reservation>>> = Arc::new(Mutex::new(None));
    let outcome_hook = outcome.clone();
    let held_hook = held.clone();
    b.downloads.set_before_write(Arc::new(move || {
        let mut slot = outcome_hook.lock().unwrap();
        if slot.is_none() {
            match space.reserve(&dir, room) {
                Ok(hold) => {
                    *held_hook.lock().unwrap() = Some(hold);
                    *slot = Some(true);
                }
                Err(_) => *slot = Some(false),
            }
        }
    }));
    let mut job = b.job("held", "Held Room", &[], Some(1));
    job.acquisition.href = b.server.url("/book.epub");
    assert_eq!(b.run(&job), Ok(()), "the download itself had room");
    assert_eq!(
        *outcome.lock().unwrap(),
        Some(false),
        "the competing reservation found the chunk's room held across the write"
    );
}

#[test]
fn an_unknown_length_download_probes_free_space_per_stride_not_per_chunk() {
    // No stated length: the room is held in strides across chunks, so a
    // multi-megabyte body asks the free-space hook once for the initial
    // (zero) reservation and once per stride — not once per 64 KiB chunk
    // (which would be ~40 probes here).
    let b = Bench::new();
    let body_len = 2 * SPACE_STRIDE + SPACE_STRIDE / 2;
    b.serve_book("/big.md", Serve::Chunked(vec![b'a'; body_len as usize]));
    let job = Download {
        catalog: "cat1".into(),
        entry: "stride".into(),
        title: "Stride".into(),
        authors: vec![],
        acquisition: acquisition(&b.server.url("/big.md"), Some(BookFormat::Markdown)),
    };
    let before = b.probes.load(Ordering::Relaxed);
    assert_eq!(b.run(&job), Ok(()));
    let probes = b.probes.load(Ordering::Relaxed) - before;
    assert!(
        probes <= body_len / SPACE_STRIDE + 2,
        "{probes} probes for {body_len} bytes (one per stride plus the initial reservation, at most)"
    );
    assert!(b.book_path("Stride.md").exists(), "the unknown-length download landed");

    // When less than one stride fits beside the reserve, the download
    // falls back to reserving each chunk's exact bytes and still lands.
    let small_len = 80 * 1024;
    b.serve_book("/tight.md", Serve::Chunked(vec![b'b'; small_len]));
    b.free.store(FREE_SPACE_RESERVE + 100 * 1024, Ordering::Relaxed);
    let tight = Download {
        catalog: "cat1".into(),
        entry: "stride-fallback".into(),
        title: "Stride Fallback".into(),
        authors: vec![],
        acquisition: acquisition(&b.server.url("/tight.md"), Some(BookFormat::Markdown)),
    };
    assert_eq!(b.run(&tight), Ok(()));
    assert!(b.book_path("Stride Fallback.md").exists(), "the fallback download landed");
}

#[test]
fn compound_subtypes_from_the_url_stand_and_conflicts_fall_back() {
    fn job_named(href: &str, format: BookFormat, title: &str) -> Download {
        Download {
            catalog: "cat1".into(),
            entry: "e".into(),
            title: title.into(),
            authors: vec![],
            acquisition: acquisition(href, Some(format)),
        }
    }
    // Kept (in their spelling) only when they are the format's own:
    // the bytes are sniffed and read as that format, so the saved
    // name must end in that format's spelling.
    for (href, format, ext) in [
        ("http://h/tale.fb2.zip", BookFormat::Fb2, "fb2.zip"),
        ("http://h/tale.FBZ", BookFormat::Fb2, "FBZ"),
        ("http://h/tale.cbt", BookFormat::Comic, "cbt"),
        ("http://h/tale.cbz", BookFormat::Comic, "cbz"),
        ("http://h/tale.epub", BookFormat::Epub, "epub"),
    ] {
        let job = job_named(href, format, "Tale");
        assert_eq!(build_name(&job, format, None).unwrap(), format!("Tale.{ext}"), "{href}");
    }
    // A conflicting server extension never stands, in either
    // direction: validated EPUB with a `.pdf` server name ends in
    // `.epub`, and a compound subtype over other bytes falls back
    // whole. Only a name that isn't a book does the same.
    for (href, format) in [
        ("http://h/tale.epub", BookFormat::Fb2),
        ("http://h/tale.fb2.zip", BookFormat::Epub),
        ("http://h/tale.txt", BookFormat::Epub),
        ("http://h/tale.cbt", BookFormat::Epub),
        ("http://h/tale.pdf", BookFormat::Epub),
        ("http://h/tale.bin", BookFormat::Epub),
        ("http://h/tale", BookFormat::Epub),
    ] {
        let job = job_named(href, format, "Tale");
        assert_eq!(build_name(&job, format, None).unwrap(), format!("Tale.{}", format.extension()), "{href}");
    }
    // Titleless: the same rule on the server's own name — a matching
    // subtype stands (spelling included), a conflicting one (a
    // `.fb2.zip` name over EPUB bytes, a `.pdf` name over EPUB bytes)
    // falls back to the format's extension, exactly as titled.
    for (server, format, expected) in [
        ("pg1.fb2.zip", BookFormat::Fb2, "pg1.fb2.zip"),
        ("pg1.fb2.zip", BookFormat::Epub, "pg1.epub"),
        ("pg1.FBZ", BookFormat::Epub, "pg1.epub"),
        ("pg1.cbt", BookFormat::Comic, "pg1.cbt"),
        ("pg1.epub", BookFormat::Fb2, "pg1.fb2"),
        ("pg1.pdf", BookFormat::Epub, "pg1.epub"),
        ("pg1.bin", BookFormat::Epub, "pg1.epub"),
        ("pg1", BookFormat::Epub, "pg1.epub"),
    ] {
        let job = job_named("http://h/download", format, "");
        assert_eq!(build_name(&job, format, Some(server.to_owned())).unwrap(), expected, "{server}");
    }
    // The planned subtype is kept through the final rename: the
    // titleless planned name (from the href) and the final name
    // (from a Content-Disposition) agree, so the cap picked from
    // the planned name (no plain-FB2 XML cap over zipped bytes) is
    // the one the renamed file needs; a conflicting final name
    // falls back to the format's extension instead of reintroducing
    // a subtype the cap never saw.
    let job = job_named("http://h/pg1.fb2.zip", BookFormat::Fb2, "");
    let planned = build_name(&job, BookFormat::Fb2, href_server_name(&job.acquisition.href)).unwrap();
    assert_eq!(planned, "pg1.fb2.zip");
    assert_eq!(format_cap(BookFormat::Fb2, &planned), HARD_CAP);
    let final_name = build_name(&job, BookFormat::Fb2, Some("pg1.fb2.zip".into())).unwrap();
    assert_eq!(final_name, planned);
    let conflicted = build_name(&job, BookFormat::Epub, Some("pg1.fb2.zip".into())).unwrap();
    assert_eq!(conflicted, "pg1.epub");
}

#[test]
fn id_less_entries_record_under_their_own_links_not_one_shared_key() {
    // Two books a server leaves id-less (both `id == ""`): their
    // downloads record under fallbacks derived from each book's own
    // acquisition link, so the second download cannot overwrite the
    // first's record — and *Open* on one can never open the other.
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    b.serve_book("/other.epub", Serve::Ok(EPUB.to_vec()));
    let mut first = b.job("", "First Idless", &[], Some(EPUB.len() as u64));
    first.acquisition.href = b.server.url("/book.epub");
    let mut second = b.job("", "Second Idless", &[], Some(EPUB.len() as u64));
    second.acquisition.href = b.server.url("/other.epub");
    let first_key = "href:".to_owned() + &first.acquisition.href;
    let second_key = "href:".to_owned() + &second.acquisition.href;
    // Build the jobs the sheet way: through `Download::from_entry` on
    // id-less feed entries, as the catalogue page does.
    let entry_of = |job: &Download| Entry {
        id: String::new(),
        title: job.title.clone(),
        authors: vec![],
        summary: None,
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication { acquisitions: vec![job.acquisition.clone()] },
    };
    let first_job = Download::from_entry("cat1", &entry_of(&first), &first.acquisition);
    let second_job = Download::from_entry("cat1", &entry_of(&second), &second.acquisition);
    assert_eq!(first_job.key().entry, first_key);
    assert_eq!(second_job.key().entry, second_key);
    assert_ne!(first_job.key(), second_job.key());
    assert_eq!(b.run(&first_job), Ok(()));
    assert_eq!(b.run(&second_job), Ok(()));
    let status = b.downloads.status();
    let first_book = status.book("cat1", &first_key).expect("the first id-less book recorded");
    let second_book = status.book("cat1", &second_key).expect("the second id-less book recorded");
    assert_ne!(first_book, second_book, "each book keeps its own record");
    assert_eq!(status.book("cat1", ""), None, "no shared empty-key record");
    assert_eq!(b.library_books().len(), 2);
}

#[test]
fn oversized_entry_keys_are_compacted_at_derivation_and_round_trip() {
    // A server id (or derived fallback) longer than the stored-key
    // limit is compacted to its reserved-prefix SHA-256 inside
    // `Entry::record_id` — the one place every lookup derives its
    // key — so 2,000 of them stay far under the 4 MiB read cap
    // instead of overflowing it (overflowing meant the next load set
    // the whole file aside and every record was lost), and a long
    // id's record is findable again after a restart by the raw id.
    use crate::opds::feed::{HASHED_KEY_PREFIX, stored_record_key};
    let short = "e1";
    let long_a = "x".repeat(300);
    let long_b = "y".repeat(300);
    let stored_a = stored_record_key(&long_a);
    let stored_b = stored_record_key(&long_b);
    assert_eq!(stored_record_key(short), short);
    assert!(stored_a.starts_with(HASHED_KEY_PREFIX), "{stored_a}");
    assert_eq!(stored_a.len(), HASHED_KEY_PREFIX.len() + 64);
    assert_ne!(stored_a, stored_b, "distinct long ids compact distinctly");
    assert_eq!(stored_record_key(&long_a), stored_a, "and stably");
    // No double hash: a compacted key compacts to itself, so a key
    // read back from disk and re-derived agree.
    assert_eq!(stored_record_key(&stored_a), stored_a, "never double-hashed");
    // A raw id that merely starts with the reserved prefix (a server
    // id, or a crafted look-alike) is hashed like any long key, never
    // mistaken for an already-hashed key.
    let prefixed = format!("{HASHED_KEY_PREFIX}{}", "q".repeat(300));
    let stored_prefixed = stored_record_key(&prefixed);
    assert_ne!(stored_prefixed, prefixed, "a prefixed raw id is hashed, not kept");
    assert!(stored_prefixed.starts_with(HASHED_KEY_PREFIX));
    assert_eq!(stored_record_key(&stored_prefixed), stored_prefixed);
    assert_ne!(stored_prefixed, stored_a);

    // The sheet's way: jobs built from feed entries, so the record
    // key is `Entry::record_id`'s compacted form, and the raw long
    // id never reaches disk.
    let entry_of = |id: &str, href: &str| Entry {
        id: id.to_owned(),
        title: "T".into(),
        authors: vec![],
        summary: None,
        series: None,
        language: None,
        cover: None,
        thumbnail: None,
        kind: EntryKind::Publication { acquisitions: vec![acquisition(href, Some(BookFormat::Epub))] },
    };
    let b = Bench::new();
    b.serve_book("/book.epub", Serve::Ok(EPUB.to_vec()));
    let long_entry = entry_of(&long_a, &b.server.url("/book.epub"));
    assert_eq!(long_entry.record_id(), stored_a, "record_id compacts at derivation");
    let long_job = Download::from_entry("cat1", &long_entry, &long_entry.acquisitions()[0]);
    assert_eq!(long_job.key().entry, stored_a);
    assert_eq!(b.run(&long_job), Ok(()));
    let short_entry = entry_of(short, &b.server.url("/book.epub"));
    let short_job = Download::from_entry("cat1", &short_entry, &short_entry.acquisitions()[0]);
    assert_eq!(short_job.key().entry, short);
    assert_eq!(b.run(&short_job), Ok(()));

    let path = b.store.root().join(FILE);
    let bytes = std::fs::read(&path).unwrap();
    assert!((bytes.len() as u64) <= RECORDS_MAX_BYTES, "the write fits the read cap");
    let on_disk: Vec<(String, String, String)> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(on_disk.len(), 2);
    assert!(on_disk.iter().any(|r| r.0 == "cat1" && r.1 == short), "short keys stored as-is: {on_disk:?}");
    assert!(on_disk.iter().any(|r| r.0 == "cat1" && r.1 == stored_a), "the long key stored compacted: {on_disk:?}");
    assert!(!on_disk.iter().any(|r| r.1 == long_a), "the raw long key never reaches disk");

    // Real round trip: after a restart, the raw long id finds its
    // record again — through `Entry::record_id`, exactly as the
    // catalogue page looks it up — because derivation and load agree
    // on the compacted key, and neither double-hashes it.
    let restarted_store = Store::at(b.root.join("data"));
    restarted_store.with_space_free({
        let free = b.free.clone();
        Arc::new(move |_| Ok(free.load(Ordering::Relaxed)))
    });
    restarted_store.install_library_worker(&b._worker);
    let restarted = restarted_store.catalog_downloads();
    restarted.activate(&Waker::new(|| {}));
    let started = std::time::Instant::now();
    loop {
        let status = restarted.status();
        let found_long = status.book("cat1", &long_entry.record_id());
        let found_short = status.book("cat1", &short_entry.record_id());
        if found_long.is_some() && found_short.is_some() {
            assert_ne!(found_long, found_short, "each book keeps its own long/short record");
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the long-id record never landed by its raw id: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!path.with_extension("json.bad").exists(), "the file was not set aside");
    assert_eq!(restarted.status().books.len(), 2);
    // And the raw long id itself is not a stored key: only its
    // record_id derivation is.
    assert_eq!(restarted.status().book("cat1", &long_a), None);

    // The pathological case the limit exists for: 2,000 maximum-length
    // keys, compacted as derivation compacts them. Even then the
    // serialized form fits the cap with room to spare (a hashed key
    // is ~77 bytes; a book id and punctuation alongside still leave
    // the total near 200 KiB).
    let mut records = Records::default();
    for i in 0..RECORDS_LIMIT {
        let entry = "z".repeat(2000) + &i.to_string();
        records.record(&Key { catalog: "cat1".into(), entry: stored_record_key(&entry) }, "book-id");
    }
    let serialized = serde_json::to_vec(&records.snapshot()).unwrap();
    assert!(
        (serialized.len() as u64) <= RECORDS_MAX_BYTES,
        "2,000 oversized keys serialize to {} bytes, over the {} cap",
        serialized.len(),
        RECORDS_MAX_BYTES
    );

    // Read compatibility: the previous nested format (plain short
    // keys, and a plain long key another writer left) loads as an
    // ordered list with the long key normalized to its compacted
    // form — findable by that derivation, its record intact. The
    // map's own order (catalogue, then entry) is all a nested file
    // has left of chronology; the load keeps what there is.
    let legacy: BTreeMap<String, BTreeMap<String, String>> = [(
        "cat1".to_owned(),
        [(short.to_owned(), "b1".to_owned()), (long_a.clone(), "b2".to_owned())].into_iter().collect(),
    )]
    .into_iter()
    .collect();
    let legacy_path = b.store.root().join("legacy.json");
    crate::store::atomic_bytes(&legacy_path, &serde_json::to_vec(&legacy).unwrap()).unwrap();
    let back = load_records(&legacy_path).unwrap();
    let book_of = |entry: &str| back.iter().find(|r| r.1 == entry).map(|r| r.2.as_str());
    assert_eq!(book_of(short), Some("b1"));
    assert_eq!(book_of(&stored_a), Some("b2"), "a raw long key normalizes at load");
    assert_eq!(book_of(&long_a), None, "and does not survive raw");
    // An already-hashed key in an old file is left alone (no double
    // hash), and a raw prefixed long key normalizes by hashing.
    let hashed_file: BTreeMap<String, BTreeMap<String, String>> = [(
        "cat1".to_owned(),
        [(stored_a.clone(), "b3".to_owned()), (prefixed.clone(), "b4".to_owned())].into_iter().collect(),
    )]
    .into_iter()
    .collect();
    let hashed_path = b.store.root().join("hashed.json");
    crate::store::atomic_bytes(&hashed_path, &serde_json::to_vec(&hashed_file).unwrap()).unwrap();
    let back = load_records(&hashed_path).unwrap();
    let book_of = |entry: &str| back.iter().find(|r| r.1 == entry).map(|r| r.2.as_str());
    assert_eq!(book_of(&stored_a), Some("b3"), "an already-hashed key is kept, not re-hashed");
    assert_eq!(book_of(&stored_prefixed), Some("b4"), "a raw prefixed key hashes at load");
    assert_eq!(book_of(&prefixed), None);
}

#[test]
fn downloads_and_fetches_share_one_catalogue_login() {
    // One `Auth` per catalogue, shared: a download that learns the
    // Digest login leaves the scheme remembered for the catalogue's
    // client, so a later fetch logs in at once (its first request
    // carries Authorization) instead of answering a fresh challenge.
    let b = Bench::new();
    // Digest server: bare requests get a 401 challenge; answered ones
    // (any Authorization) get the book.
    let server = Server::answering(|r| {
        if r.authorization.is_empty() {
            Serve::Answer(
                401,
                "WWW-Authenticate: Digest realm=\"catalogue\", nonce=\"abc123\", qop=auth, algorithm=MD5\r\n".into(),
                vec![],
            )
        } else {
            Serve::Ok(EPUB.to_vec())
        }
    });
    // The bench's catalogue is cat1 at its own bogus address; point this
    // bench's downloads at the Digest server by saving it there, with
    // credentials (the bench's own catalogue has none, and a
    // credential-less login refuses a challenge at once).
    let digest_catalog = Catalog {
        id: "cat1".into(),
        name: "cat1".into(),
        url: server.base.clone(),
        username: "user".into(),
        password: "pass".into(),
        preset: String::new(),
    };
    b.store
        .update_catalogs(|catalogs| {
            catalogs.clear();
            catalogs.push(digest_catalog.clone());
        })
        .unwrap();
    let mut job = b.job("digest", "Digest Book", &[], Some(EPUB.len() as u64));
    job.acquisition.href = server.url("/book.epub");
    job.acquisition.format = Some(BookFormat::Epub);
    assert_eq!(b.run(&job), Ok(()));
    assert!(b.book_path("Digest Book.epub").exists());
    // A fetch over the shared login goes out authenticated at once.
    let auth = b.store.catalog_auth(&digest_catalog);
    let client = crate::opds::client::CatalogueClient::new(&server.base, auth);
    let answer = client.get(&server.url("/book.epub"), 10_000_000).expect("the fetch answers");
    assert_eq!(answer.status, 200);
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].authorization.is_empty(), "the first request went bare");
    assert!(
        requests.iter().skip(1).all(|r| !r.authorization.is_empty()),
        "every later request logged in at once: {:?}",
        requests.iter().map(|r| &r.authorization).collect::<Vec<_>>()
    );
}

#[test]
fn a_download_queued_when_its_catalogue_is_removed_never_records() {
    // A job queued behind a running one, whose catalogue is removed
    // while it waits: the prune queued behind it refuses it at claim,
    // so its finished bytes never recreate the removed catalogue's
    // record (the book file itself is a library scan's business).
    let b = Bench::new();
    let gate = Gate::new();
    b.serve_book("/book.epub", Serve::Gated(EPUB.to_vec(), 512, gate.clone()));
    let waker = Waker::new(|| {});
    let downloads = b.downloads.clone();
    downloads.download(b.job("blocker", "Blocker", &[], Some(EPUB.len() as u64)), &waker);
    let started = std::time::Instant::now();
    loop {
        if downloads.status().working.is_some() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the blocker never started");
        std::thread::sleep(Duration::from_millis(5));
    }
    let victim = b.job("victim", "Victim", &[], Some(EPUB.len() as u64));
    let key = victim.key();
    downloads.download(victim, &waker);
    assert!(downloads.status().queued.contains(&key), "the victim waits queued");
    // The public removal path: the catalogue goes, the prune queues
    // behind the victim on the download thread.
    b.store.update_catalogs(|catalogs| catalogs.retain(|c| c.id != "cat1")).unwrap();
    gate.open();
    let started = std::time::Instant::now();
    loop {
        let status = downloads.status();
        let settled = status.working.is_none()
            && status.queued.is_empty()
            && status.failed.iter().any(|(f, _)| f == &key)
            && status.book("cat1", "victim").is_none();
        if settled {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the victim never settled: {status:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    let status = downloads.status();
    assert_eq!(
        status.failed.iter().find(|(f, _)| f == &key).map(|(_, e)| e.clone()),
        Some(DownloadError::UnknownCatalog),
        "the queued job was refused for its removed catalogue"
    );
    assert_eq!(status.book("cat1", "victim"), None, "no record was recreated");
    assert!(!b.book_path("Victim.epub").exists(), "the refused job never fetched its book");
    assert!(b.book_path("Blocker.epub").exists(), "the running download finished");
}

#[test]
fn a_running_download_records_then_the_queued_prune_drops_it() {
    // A download already running when its catalogue is removed
    // finishes and records; the prune queued behind it on the same
    // thread then drops the record from status and disk.
    let b = Bench::new();
    let gate = Gate::new();
    b.serve_book("/book.epub", Serve::Gated(EPUB.to_vec(), 512, gate.clone()));
    let waker = Waker::new(|| {});
    let downloads = b.downloads.clone();
    let job = b.job("runner", "Runner", &[], Some(EPUB.len() as u64));
    downloads.download(job, &waker);
    // Wait until actual part bytes arrived, so the job is well inside
    // its transfer when the removal lands.
    let started = std::time::Instant::now();
    loop {
        let arrived = b
            .parts()
            .iter()
            .any(|name| std::fs::metadata(b.root.join("library").join(name)).is_ok_and(|m| m.len() >= 512));
        if arrived {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "no part bytes arrived; parts={:?}", b.parts());
        std::thread::sleep(Duration::from_millis(5));
    }
    b.store.update_catalogs(|catalogs| catalogs.retain(|c| c.id != "cat1")).unwrap();
    gate.open();
    // The prune wakes the page (status) before it saves the file, so
    // "off disk" is its own condition to wait for, not implied by status.
    let on_disk = || -> Vec<(String, String, String)> {
        serde_json::from_slice(&std::fs::read(b.store.root().join(FILE)).unwrap()).unwrap()
    };
    let started = std::time::Instant::now();
    loop {
        let status = downloads.status();
        if status.working.is_none()
            && status.queued.is_empty()
            && status.book("cat1", "runner").is_none()
            && !on_disk().iter().any(|r| r.0 == "cat1")
        {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the prune never landed: {status:?} {:?}", on_disk());
        std::thread::sleep(Duration::from_millis(5));
    }
    let status = downloads.status();
    assert_eq!(status.book("cat1", "runner"), None, "the queued prune dropped the record it just made");
    assert!(status.failed.iter().find(|(f, _)| f.catalog == "cat1" && f.entry == "runner").is_none());
    assert!(b.book_path("Runner.epub").exists(), "the book itself stays (a scan's business)");
    // The catalogue's remembered login went with the removal: asking
    // for it afterwards rebuilds it, a different login than the cached
    // one from before. (Cat1 went above; save it again so this removal
    // is the one that drops its login.)
    let cat1 = catalog("cat1", &b.server.base);
    b.store.update_catalogs(|catalogs| catalogs.push(cat1.clone())).unwrap();
    let learned = b.store.catalog_auth(&cat1);
    assert!(Arc::ptr_eq(&learned, &b.store.catalog_auth(&cat1)), "the login was cached");
    b.store.update_catalogs(|catalogs| catalogs.retain(|c| c.id != "cat1")).unwrap();
    let fresh = b.store.catalog_auth(&cat1);
    assert!(!Arc::ptr_eq(&learned, &fresh), "the removal dropped the remembered login");
}

#[test]
fn a_store_made_service_drops_with_its_last_store() {
    // The service's held Store is stripped of the service's own
    // OnceLock (`catalog_context`): dropping the last outside handle
    // drops the service — and, through its held store's weak library
    // worker slot, the running worker goes with it — rather than the
    // cycle keeping store, service and worker alive.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let library = root.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()]).unwrap();
    store.update_catalogs(|catalogs| catalogs.push(catalog("cat1", "http://127.0.0.1/opds"))).unwrap();
    let worker = store.library_worker(Waker::new(|| {}));
    let service = store.catalog_downloads();
    // The service holds a stripped clone, whose library-worker slot is
    // the running worker's weak handle: `running_library_worker` on it
    // sees the worker while the service lives.
    assert!(service.store.running_library_worker().is_some(), "the stripped store still finds the worker");
    let weak = Arc::downgrade(&service);
    assert!(weak.upgrade().is_some());
    drop(service);
    drop(worker);
    drop(store);
    // The lock's own Arc was the last holder: the service must be gone.
    assert!(weak.upgrade().is_none(), "the service still lives after its last store dropped");
}

#[test]
fn a_with_service_drops_with_its_store() {
    // The test-constructor path passes an already-stripped store
    // (`Bench::service` clones the bench's store, whose lock was never
    // primed by that clone's service): dropping the store and the
    // service drops both, with no cycle through the lock.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let library = root.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let store = Store::at(root.join("data"));
    store.save_library_folders(vec![library.clone()]).unwrap();
    store.update_catalogs(|catalogs| catalogs.push(catalog("cat1", "http://127.0.0.1/opds"))).unwrap();
    let service = Arc::new(Downloads::with(store.catalog_context(), Device { reach: Box::new(|_| Ok(None)) }));
    let weak = Arc::downgrade(&service);
    drop(service);
    drop(store);
    assert!(weak.upgrade().is_none(), "the service still lives after its store dropped");
}
