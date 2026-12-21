//! Folder rules in scans: empty and hidden folders, text files, cancelled
//! scans, queued edits and the shared store handle.

use super::scan::{Cancelled, fingerprint, scan_roots};
use super::*;
use crate::library::{collections::Collections, files};
#[test]
fn empty_rule_nested_hidden_sidecars_and_other_formats() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-empty-rule-{}", std::process::id()));
    for path in ["nested/Empty", ".hidden/empty", "Book.sdr/empty", "Text", "Dotfiles"] {
        std::fs::create_dir_all(root.join(path))?;
    }
    std::fs::write(root.join("Text/notes.docx"), b"text")?;
    std::fs::write(root.join("Dotfiles/.hidden"), b"hidden")?;
    std::fs::write(root.join(".hidden/book.epub"), b"hidden")?;
    std::fs::write(root.join("Book.sdr/book.epub"), b"sidecar")?;
    // The apps' own folders in the storage root, skipped as setup skips them;
    // in another library folder (`documents/KOReader`) they hold books.
    let documents = root.with_extension("documents");
    for app in ["koreader", "Verso/reports", "extensions"] {
        for folder in [&root, &documents] {
            std::fs::create_dir_all(folder.join(app))?;
            std::fs::write(folder.join(app).join("book.epub"), b"app")?;
        }
    }
    let library = |folder: &Path| {
        let folders = [folder.to_owned()];
        scan_roots(&folders, Some(&root), &Default::default(), &Default::default(), false, &|| false, |_| {}).unwrap()
    };
    let in_documents = library(&documents).index.books.len();
    std::fs::remove_dir_all(&documents)?;
    assert_eq!(in_documents, 3);
    let scan = library(&root);
    assert!(scan.index.books.is_empty());
    assert_eq!(scan.index.empty_folders, [root.join("Dotfiles"), root.join("nested/Empty")]);
    let tree = Collections::from_index(&scan.index, std::slice::from_ref(&root));
    assert!(tree.folders.contains_key(&root.join("nested")));
    assert!(!tree.folders.contains_key(&root.join("Text")));
    assert!(files::is_empty(&root.join("Dotfiles")));
    // A library folder holding only other files still shows; its folder of
    // other files doesn't.
    let kindle = root.with_extension("kindle");
    std::fs::create_dir_all(kindle.join("Text"))?;
    std::fs::write(kindle.join("book.azw3"), b"kindle")?;
    std::fs::write(kindle.join("Text/notes.docx"), b"text")?;
    let other_files = library(&kindle).index;
    std::fs::remove_dir_all(&kindle)?;
    assert_eq!(other_files.empty_folders, std::slice::from_ref(&kindle));
    let tree = Collections::from_index(&other_files, std::slice::from_ref(&kindle));
    assert!(tree.roots.contains(&kindle) && !tree.folders.contains_key(&kindle.join("Text")));
    // An app-named folder inside a child library folder is still scanned even
    // when the library root is the storage root itself.
    std::fs::create_dir_all(root.join("documents/koreader"))?;
    std::fs::write(root.join("documents/koreader/book.epub"), b"app")?;
    let nested_scan = library(&root);
    assert_eq!(
        nested_scan.index.books.iter().map(|b| b.path.as_path()).collect::<Vec<_>>(),
        [root.join("documents/koreader/book.epub").as_path()]
    );
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn an_edit_cancelling_a_scan_keeps_the_books_it_already_showed() -> Result<()> {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    let root = std::env::temp_dir().join(format!("verso-folder-checkpoint-{}", std::process::id()));
    let library = root.join("library");
    std::fs::create_dir_all(&library)?;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    for name in ["a.epub", "b.epub", "c.epub"] {
        std::fs::copy(&fixture, library.join(name))?;
    }
    let empty = files::create_folder(&library, "Empty")?;
    let store = Store::at(root.join("state"));
    // The waker consumes every publication. On the first checkpoint (new
    // books shown with filename titles), it queues a folder edit, which
    // cancels the scan before any metadata is read.
    type SharedState = Arc<SyncState>;
    let cell: Arc<OnceLock<SharedState>> = Arc::default();
    let edited = Arc::new(AtomicBool::new(false));
    let seen: Arc<Mutex<Vec<(bool, u64, usize)>>> = Arc::default();
    let waker = {
        let (cell, edited, seen, empty) = (cell.clone(), edited.clone(), seen.clone(), empty.clone());
        Waker::new(move || {
            let mut state = cell.wait().state.lock().unwrap();
            state.status = None;
            if let Some(snapshot) = state.latest.take() {
                seen.lock().unwrap().push((snapshot.partial, snapshot.revision, snapshot.index.books.len()));
                if snapshot.partial && !edited.swap(true, Ordering::SeqCst) {
                    state.revision += 1;
                    let revision = state.revision;
                    state.changes.push((revision, PathChange::AddEmpty(empty.clone()), true));
                }
            }
        })
    };
    let worker = Worker::new(store.clone(), vec![library.clone()], waker);
    cell.set(worker.inner.shared.clone()).ok();
    let deadline = Instant::now() + Duration::from_secs(10);
    // The edit's own publication is the first complete one at its revision.
    let first = loop {
        if let Some(&(_, _, books)) = seen.lock().unwrap().iter().find(|(partial, r, _)| !partial && *r >= 1) {
            break books;
        }
        assert!(Instant::now() < deadline, "the edit was never published");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(edited.load(Ordering::SeqCst));
    assert_eq!(first, 3, "the cancelled scan's books stay visible");
    drop(worker);
    let saved = store.library();
    assert_eq!(saved.books.len(), 3);
    assert!(saved.empty_folders.contains(&empty));
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn cancelled_fingerprints_are_told_apart_from_unreadable_files() -> Result<()> {
    // The identity pass retries only a cancelled read; a failed one is final.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    assert!(fingerprint(&fixture, &|| true).unwrap_err().is::<Cancelled>());
    assert!(!fingerprint(Path::new("/missing/book.epub"), &|| false).unwrap_err().is::<Cancelled>());
    assert!(!fingerprint(&fixture, &|| false)?.is_empty());
    Ok(())
}

#[test]
fn queued_mutations_interrupt_a_paused_scan_and_preserve_state_and_home() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-folder-queue-{}", std::process::id()));
    let old = root.join("library/Old");
    std::fs::create_dir_all(&old)?;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    std::fs::copy(&fixture, old.join("book.epub"))?;
    let store = Store::at(root.join("state"));
    let initial = scan(&root.join("library"), &Default::default(), false, &|| false, |_| {}).unwrap().index;
    let id = initial.books[0].id.clone();
    store.save_library(&initial)?;
    store.save_book(
        &id,
        &crate::store::BookState {
            position: crate::document::Position("anchor".into()),
            last_opened: 1,
            progress: 2500,
            ..Default::default()
        },
    )?;
    let worker = Worker::new(store.clone(), vec![root.join("library")], Waker::new(|| {}));
    worker.pause(true);
    // A mutation must wake the paused scan, rather than wait for resume.
    let renamed = files::rename_folder(&old, "Renamed")?;
    worker.move_paths(vec![(old.clone(), renamed.clone())]);
    let empty = files::create_folder(&renamed, "Empty")?;
    let queued = worker.add_empty_folder(empty.clone());
    let revision = queued[0].0;
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut published = None;
    while published.as_ref().is_none_or(|s: &Snapshot| s.revision < revision) {
        if let Some(next) = worker.take() {
            published = Some(next);
        }
        assert!(Instant::now() < deadline, "mutations blocked behind a paused scan");
        std::thread::sleep(Duration::from_millis(5));
    }
    let snapshot = published.unwrap();
    assert_eq!(snapshot.index.books[0].id, id);
    assert_eq!(snapshot.index.books[0].path, renamed.join("book.epub"));
    assert!(snapshot.index.empty_folders.contains(&empty));
    assert_eq!(store.book(&id).progress, 2500);
    let (home, home_revision) = worker.take_home().unwrap();
    assert_eq!(home_revision, revision);
    assert_eq!(home.resume().unwrap().book.path, renamed.join("book.epub"));
    assert!(files::delete_folder(&renamed, &snapshot.index, &store).error.is_none());
    let removed_revision = worker.remove_paths(vec![renamed])[0].0;
    while store.library().books.iter().any(|b| b.id == id) {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    worker.pause(false);
    // Drain through the completed restarted scan, which must keep removal.
    loop {
        if let Some(status) = worker.take_status()
            && !status.working
        {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let final_snapshot = worker.take().unwrap();
    assert!(final_snapshot.revision >= removed_revision);
    assert!(final_snapshot.index.books.is_empty());
    assert_eq!(final_snapshot.index.empty_folders, [root.join("library")]);
    // Model a batch arriving after a pass consumed `requested`, then
    // cancelled at enumeration. The remaining batch must still run a pass
    // and publish an idle status even though the flag is already false.
    let late = files::create_folder(&root.join("library"), "Late batch")?;
    {
        let mut state = worker.inner.shared.state.lock().unwrap();
        state.requested = false;
        state.revision += 1;
        let revision = state.revision;
        state.changes.push((revision, PathChange::AddEmpty(late.clone()), true));
    }
    worker.inner.shared.wake.notify_all();
    loop {
        if let Some(status) = worker.take_status()
            && !status.working
            && store.library().empty_folders.contains(&late)
        {
            break;
        }
        assert!(Instant::now() < deadline, "the final batch must complete its restarted scan");
        std::thread::sleep(Duration::from_millis(5));
    }
    let at_exit = files::create_folder(&root.join("library"), "At exit")?;
    worker.add_empty_folder(at_exit.clone());
    drop(worker);
    assert!(store.library().empty_folders.contains(&at_exit), "shutdown commits queued operations");
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn shared_store_handle_reads_current_without_emptying_take_and_adds_without_scan() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let library = dir.path().join("library");
    std::fs::create_dir_all(&library)?;
    let store = Store::at(dir.path().join("data"));
    store.save_library_folders(vec![library.clone()])?;

    let a = store.library_worker(Waker::new(|| {}));
    let b = store.clone().library_worker(Waker::new(|| {}));
    let started = Instant::now();
    loop {
        if let Some(status) = a.take_status()
            && !status.working
        {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
    }
    // Drain the initial empty snapshot so the next `take()` comes from `add_book`.
    let _ = a.take();

    // Into a new folder: Home's Library card counts it as well as the book.
    std::fs::create_dir_all(library.join("New"))?;
    let epub = library.join("New/added.epub");
    let unscanned = library.join("unscanned.epub");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    std::fs::copy(&fixture, &epub)?;
    std::fs::copy(&fixture, &unscanned)?;
    let metadata = read_metadata(&epub)?;
    let file_stamp = stamp(&std::fs::metadata(&epub)?)?;
    let fp = fingerprint_for_test(&epub)?;

    let added = b
        .add_book(Book {
            path: epub.clone(),
            id: String::new(),
            annotation_id: String::new(),
            legacy_id: crate::store::book_id(&epub)?,
            fingerprint: fp.clone(),
            fingerprint_attempted: true,
            stamp: file_stamp,
            metadata,
            error: None,
            cover: Cover::Pending,
            available: true,
            metadata_pending: false,
            drm_protected: false,
        })
        .expect("book inserted");
    assert_eq!(added.fingerprint, fp);

    // Both handles see the same updated index via `current()`, and reading
    // `current()` leaves `take()` intact for the UI screen.
    assert_eq!(a.current().books.len(), 1, "no scan pass ran");
    assert_eq!(b.current().books.len(), 1);
    assert_eq!(a.current().books[0].id, added.id);
    let snapshot = a.take().expect("current() must not empty the UI take() mailbox");
    assert_eq!(snapshot.index.books.len(), 1);
    assert_eq!(snapshot.index.books[0].id, added.id);
    assert!(!snapshot.index.books.iter().any(|book| book.path == unscanned));
    // Home after the add is what a full rebuild gives.
    let (home, opened) = (store.home_summary().unwrap(), store.opened());
    assert_eq!((home.library_root_count, home.library_folders, home.library_books), (1, 1, 1));
    assert_eq!(home.shelf(1)[0].book.id, added.id);
    store.rebuild_home_summary(&snapshot.index)?;
    assert_eq!((Some(home), opened), (store.home_summary(), store.opened()));

    // Adding an empty folder through apply_sync updates Home's folder count without scanning.
    let empty = library.join("Empty");
    std::fs::create_dir_all(&empty)?;
    b.apply_sync(vec![PathChange::AddEmpty(empty)]);
    let snapshot = a.take().expect("AddEmpty publishes the updated index");
    assert!(!snapshot.index.books.iter().any(|book| book.path == unscanned));
    let home = store.home_summary().unwrap();
    assert_eq!((home.library_root_count, home.library_folders, home.library_books), (1, 2, 1));
    Ok(())
}

#[test]
fn warm_loads_opened_ranks_in_recently_read_when_page_one_is_all_subfolders() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let library = dir.path().join("library");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    for i in 0..4 {
        let sub = library.join(format!("F{i}"));
        std::fs::create_dir_all(&sub)?;
        std::fs::copy(&fixture, sub.join("book.epub"))?;
    }
    let direct = library.join("direct.epub");
    std::fs::copy(&fixture, &direct)?;
    let store = Store::at(dir.path().join("data"));
    let scanned = scan(&library, &Default::default(), false, &|| false, |_| {}).unwrap().index;
    store.save_library(&scanned)?;
    let direct_id = scanned.books.iter().find(|b| b.path == direct).unwrap().id.clone();
    store.save_book(&direct_id, &BookState { last_opened: 100, ..Default::default() })?;
    store.rebuild_home_summary(&scanned)?;

    let worker = Worker::new(store, vec![library.clone()], Waker::new(|| {}));
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = worker.take_status()
            && !status.working
        {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }

    let wait_warm = |worker: &Worker| loop {
        if let Some(result) = worker.take_warm() {
            return result;
        }
        assert!(Instant::now() < deadline, "warm result timed out");
        std::thread::sleep(Duration::from_millis(5));
    };

    // Page 1 is 4 subfolders (no visible books), Icon mode, RecentlyRead: opened_ranks still warms.
    worker.warm(WarmRequest {
        seq: 1,
        navigation: Navigation { folder: Some(library.clone()), ..Default::default() },
        per_page: 4,
        folder_preview: FolderPreview::Icon,
        need_states: false,
        known_ranks: None,
        sort: Sort::RecentlyRead,
    });
    let warm = wait_warm(&worker);
    assert_eq!(warm.tiles.len(), 4);
    assert!(warm.tiles.iter().all(|t| matches!(t, WarmTile::Folder { .. })));
    let ranks = warm.opened_ranks.expect("opened_ranks warmed for RecentlyRead despite all-subfolder page 1");
    assert_eq!(ranks.get(&direct_id), Some(&0));

    // Title + Icon skips opened.json when page 1 is all subfolders.
    worker.warm(WarmRequest {
        seq: 2,
        navigation: Navigation { folder: Some(library.clone()), ..Default::default() },
        per_page: 4,
        folder_preview: FolderPreview::Icon,
        need_states: false,
        known_ranks: None,
        sort: Sort::Title,
    });
    let warm = wait_warm(&worker);
    assert!(warm.opened_ranks.is_none());

    // A view of groups (All books here) loads every book's state, not the
    // remembered folder's: Status reuses this request.
    worker.warm(WarmRequest {
        seq: 3,
        navigation: Navigation { folder: Some(library.join("F0")), browse: Browse::Books, ..Default::default() },
        per_page: 0,
        folder_preview: FolderPreview::Icon,
        need_states: true,
        known_ranks: None,
        sort: Sort::Title,
    });
    let states = wait_warm(&worker).states.expect("states loaded");
    assert!(states.contains_key(&direct_id), "a book outside the remembered folder");

    // A state-only request (`per_page == 0`) from Folders loads every book's
    // state too, even when the current folder has few or no direct books.
    worker.warm(WarmRequest {
        seq: 4,
        navigation: Navigation { folder: Some(library.join("F0")), browse: Browse::Folders, ..Default::default() },
        per_page: 0,
        folder_preview: FolderPreview::Icon,
        need_states: true,
        known_ranks: None,
        sort: Sort::Title,
    });
    let states = wait_warm(&worker).states.expect("states loaded");
    assert!(states.contains_key(&direct_id), "state-only folder warm loads books outside the current folder");
    Ok(())
}

#[test]
fn text_file_rule_lists_matching_files_and_hiding_keeps_reading_state() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let library = dir.path().join("library");
    std::fs::create_dir_all(&library)?;
    let novel = library.join("novel.txt");
    std::fs::write(&novel, "Once upon a time there was a bridge. ".repeat(2000))?;
    std::fs::write(library.join("README.txt"), "Build with cargo. ".repeat(4000))?;
    let note = library.join("note.txt");
    std::fs::write(&note, "A short note.")?;
    let markdown = library.join("rich.md");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rich.md"), &markdown)?;
    let store = Store::at(dir.path().join("data"));
    let worker = Worker::new(store.clone(), vec![library.clone()], Waker::new(|| {}));
    let deadline = Instant::now() + Duration::from_secs(10);
    // Waits for the index to list exactly `want`, and returns it.
    let listing = |want: &[&PathBuf]| loop {
        let index = worker.current();
        let mut listed: Vec<_> = index.books.iter().filter(|b| b.available).map(|b| &b.path).collect();
        listed.sort();
        if listed == want {
            return index;
        }
        assert!(Instant::now() < deadline, "listed {listed:?}, want {want:?}");
        std::thread::sleep(Duration::from_millis(5));
    };
    // The default rule: text files of at least 50 KB, never a README.
    let index = listing(&[&novel, &markdown]);
    let id = index.books.iter().find(|b| b.path == novel).unwrap().id.clone();
    store.save_book(&id, &BookState { progress: 2500, ..Default::default() })?;
    // Hidden: the entry stays, unavailable, and so does its reading state.
    let off = TextFiles { show: false, ..TextFiles::default() };
    assert!(worker.set_text_files(off));
    assert!(!worker.set_text_files(off), "the rule already asked for starts no pass");
    let index = listing(&[&markdown]);
    assert!(index.books.iter().any(|b| b.path == novel && b.id == id && !b.available));
    // Shown again, with every size: the same book, its state intact.
    assert!(worker.set_text_files(TextFiles { show: true, min_kb: 0 }));
    let index = listing(&[&note, &novel, &markdown]);
    assert_eq!(index.books.iter().find(|b| b.path == novel).unwrap().id, id);
    assert_eq!(store.book(&id).progress, 2500);
    Ok(())
}

#[test]
fn scans_mixed_epub_md_and_markdown_roots() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("library");
    std::fs::create_dir_all(root.join("Notes"))?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::copy(fixtures.join("library3.epub"), root.join("book.epub"))?;
    std::fs::copy(fixtures.join("rich.md"), root.join("rich.md"))?;
    std::fs::copy(fixtures.join("markdown-cover.png"), root.join("markdown-cover.png"))?;
    std::fs::copy(fixtures.join("prose.markdown"), root.join("Notes/prose.markdown"))?;
    std::fs::write(root.join("Notes/bare.MD"), "Plain text without heading.\n")?;
    std::fs::write(root.join("ignore.docx"), "not a book\n")?;

    let scanned = scan(&root, &Default::default(), false, &|| false, |_| {}).unwrap();
    assert_eq!(scanned.metadata_reads, 4);
    assert_eq!(scanned.index.books.len(), 4);
    let by_name = |name: &str| scanned.index.books.iter().find(|b| b.path.ends_with(name)).unwrap();
    assert_eq!(by_name("rich.md").metadata.title, "Field Notes on E-Ink Typography");
    assert_eq!(by_name("rich.md").metadata.authors, "Ada Lovelace, Charles Babbage");
    assert_eq!(by_name("rich.md").metadata.cover.as_deref(), Some("markdown-cover.png"));
    assert_eq!(by_name("prose.markdown").metadata.title, "Plain Prose Notes");
    assert_eq!(by_name("bare.MD").metadata.title, "bare");
    assert!(by_name("book.epub").error.is_none());
    Ok(())
}

#[test]
fn set_stretch_covers_regenerates_thumbnails_and_replaces_old_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root)?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::copy(fixtures.join("library2.epub"), root.join("book.epub"))?;
    let store = Store::at(dir.path().join("data"));
    let worker = Worker::new(store.clone(), vec![root], Waker::new(|| {}));
    let wait_key = |want_stretch: bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let index = worker.current();
            if let Some(book) = index.books.first() {
                let want = covers::key(book, store.color_mode(), want_stretch);
                if matches!(&book.cover, Cover::Ready(k) if k == &want) && store.cover_path(&want).exists() {
                    return want;
                }
            }
            assert!(Instant::now() < deadline, "cover never updated to stretch={want_stretch}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let fit_key = wait_key(false);
    assert!(!worker.set_stretch_covers(false), "same value starts no pass");
    assert!(worker.set_stretch_covers(true));
    let stretch_key = wait_key(true);
    assert_ne!(fit_key, stretch_key);
    assert!(!store.cover_path(&fit_key).exists(), "old unstretched cover removed");
    Ok(())
}

#[test]
fn added_book_gets_cover_without_full_pass_or_orphan_sweep_and_updates_home() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root)?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::copy(fixtures.join("library2.epub"), root.join("existing.epub"))?;
    let store = Store::at(dir.path().join("data"));
    let worker = Worker::new(store.clone(), vec![root.clone()], Waker::new(|| {}));

    let wait_idle = || {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = worker.take_status()
                && !status.working
            {
                return;
            }
            assert!(Instant::now() < deadline, "worker never became idle");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait_idle();
    let existing = worker.current().books[0].clone();
    let Cover::Ready(existing_key) = existing.cover else {
        panic!("expected ready cover for existing book");
    };
    assert!(store.cover_path(&existing_key).exists());

    // Plant an orphan thumbnail and delete the existing book's cached file:
    // a full cover pass would sweep the orphan and regenerate the existing book.
    let orphan = covers::in_shard(store.cover_path("deadbeef0000"));
    std::fs::write(&orphan, b"orphan")?;
    std::fs::remove_file(store.cover_path(&existing_key))?;

    let added_path = root.join("added.epub");
    std::fs::copy(fixtures.join("library3.epub"), &added_path)?;
    let added = worker
        .add_book(Book {
            path: added_path.clone(),
            id: String::new(),
            annotation_id: String::new(),
            legacy_id: crate::store::book_id(&added_path)?,
            fingerprint: fingerprint_for_test(&added_path)?,
            fingerprint_attempted: true,
            stamp: stamp(&std::fs::metadata(&added_path)?)?,
            metadata: read_metadata(&added_path)?,
            error: None,
            cover: Cover::Pending,
            available: true,
            metadata_pending: false,
            drm_protected: false,
        })
        .expect("book inserted");

    let deadline = Instant::now() + Duration::from_secs(10);
    let added_key = loop {
        let index = worker.current();
        if let Some(book) = index.books.iter().find(|b| b.id == added.id)
            && let Cover::Ready(k) = &book.cover
            && store.home_summary().is_some_and(|h| {
                h.books.iter().any(|e| e.book.id == added.id && matches!(&e.book.cover, Cover::Ready(hk) if hk == k))
            })
        {
            break k.clone();
        }
        assert!(Instant::now() < deadline, "added book cover never reached index and Home");
        std::thread::sleep(Duration::from_millis(5));
    };
    wait_idle();
    assert!(store.cover_path(&added_key).exists(), "added book thumbnail was written");
    assert!(orphan.exists(), "pending cover pass must not run sweep_orphans");
    assert!(!store.cover_path(&existing_key).exists(), "pending cover pass must not run a full cover pass");
    Ok(())
}

#[test]
fn replaced_book_removes_old_cover_and_keeps_new_cover() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root)?;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let path = root.join("book.epub");
    std::fs::copy(fixtures.join("library2.epub"), &path)?;
    let store = Store::at(dir.path().join("data"));
    let worker = Worker::new(store.clone(), vec![root], Waker::new(|| {}));

    let wait_ready = || {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(book) = worker.current().books.first()
                && let Cover::Ready(k) = &book.cover
                && store.cover_path(k).exists()
            {
                return k.clone();
            }
            assert!(Instant::now() < deadline, "cover never became ready");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let old_key = wait_ready();

    // Replace the file at the same path with a different book (new stamp/key).
    std::fs::copy(fixtures.join("library3.epub"), &path)?;
    let replacement = Book {
        path: path.clone(),
        id: String::new(),
        annotation_id: String::new(),
        legacy_id: crate::store::book_id(&path)?,
        fingerprint: fingerprint_for_test(&path)?,
        fingerprint_attempted: true,
        stamp: stamp(&std::fs::metadata(&path)?)?,
        metadata: read_metadata(&path)?,
        error: None,
        cover: Cover::Pending,
        available: true,
        metadata_pending: false,
        drm_protected: false,
    };
    worker.add_book(replacement.clone()).expect("replacement inserted");
    assert!(!store.cover_path(&old_key).exists(), "replaced book's old cover must be removed");

    let new_key = wait_ready();
    assert_ne!(old_key, new_key);
    assert!(store.cover_path(&new_key).exists(), "new book's cover must exist");

    // Re-adding the same book with the same key keeps its cover on disk.
    worker.add_book(replacement).expect("same book re-inserted");
    assert!(store.cover_path(&new_key).exists(), "re-added book with unchanged key keeps its cover");
    Ok(())
}
