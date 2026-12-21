//! Scan, discovery, cover and checkpoint tests for the library worker.

use super::scan::{Scan, fingerprint, fingerprint_status, scan_roots};
use super::*;
use crate::library::epub::tests::fixture;
#[test]
fn fingerprint_read_error_is_retryable() {
    let missing = Path::new("/this/verso-fingerprint-fixture-does-not-exist.epub");
    let mut errors = Vec::new();
    let (fingerprint, attempted) = fingerprint_status(missing, fingerprint(missing, &|| false), &mut errors);
    assert!(fingerprint.is_empty());
    assert!(!attempted);
    assert!(errors.iter().any(|e| e.contains("Couldn't fingerprint")));
    let (fingerprint, attempted) = fingerprint_status(missing, Ok("digest".into()), &mut errors);
    assert_eq!(fingerprint, "digest");
    assert!(attempted);
}
#[test]
fn multiple_folders_spaces_overlaps_and_partial_failure() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-multi-folders-{}", std::process::id()));
    let documents = root.join("documents");
    let library = root.join("My Library");
    std::fs::create_dir_all(&documents)?;
    std::fs::create_dir_all(&library)?;
    fixture(&documents.join("same.epub"), "<package/>", &[])?;
    fixture(&library.join("same.epub"), "<package/>", &[])?;
    let roots = vec![root.clone(), documents, library.clone()];
    let first =
        scan_roots(&roots, None, &TextFiles::default(), None, &Default::default(), false, &|| false, |_| {}).unwrap();
    assert_eq!(first.index.books.len(), 2);
    assert_ne!(first.index.books[0].id, first.index.books[1].id);
    assert!(first.missing.is_empty());
    std::fs::rename(&library, root.join("offline"))?;
    // Enumerate only the original roots: the inaccessible one retains its entry.
    let next =
        scan_roots(&roots[1..], None, &TextFiles::default(), None, &first.index, false, &|| false, |_| {}).unwrap();
    assert_eq!(next.index.books.iter().filter(|b| b.available).count(), 2);
    assert!(!next.errors.is_empty());
    assert_eq!(next.missing, [library], "a folder that's gone is reported as missing");
    std::fs::remove_dir_all(root)?;
    Ok(())
}
fn run(root: &Path, old: &LibraryIndex, retry: bool) -> Scan {
    let mut result = scan(root, old, retry, &|| false, |_| {}).unwrap();
    for book in &mut result.index.books {
        if book.available && book.fingerprint.is_empty() {
            book.fingerprint = fingerprint(&book.path, &|| false).unwrap_or_default();
        }
    }
    result
}
#[test]
fn incremental_discovery_failures_moves_and_missing_subtrees() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-scan-{}", std::process::id()));
    std::fs::create_dir_all(root.join("nested"))?;
    let a = root.join("nested/one.EPUB");
    fixture(
        &a,
        r#"<package unique-identifier="id"><metadata><identifier id="id">one</identifier></metadata></package>"#,
        &[],
    )?;
    std::fs::write(root.join("bad.epub"), b"broken")?;
    let mut initial_checkpoints = Vec::new();
    let mut initial =
        scan(&root, &LibraryIndex::default(), false, &|| false, |index| initial_checkpoints.push(index.clone()))
            .unwrap();
    for book in &mut initial.index.books {
        if book.available && book.fingerprint.is_empty() {
            book.fingerprint = fingerprint(&book.path, &|| false).unwrap_or_default();
        }
    }
    assert_eq!(initial_checkpoints.len(), 1, "newly discovered books emit an initial checkpoint before reading EPUBs");
    assert!(initial_checkpoints[0].books.iter().all(|b| b.metadata_pending));
    assert_eq!(initial.metadata_reads, 2);
    assert_eq!(initial.index.books.len(), 2);
    assert!(initial.index.books.iter().any(|b| b.error.is_some()));
    let unchanged = run(&root, &initial.index, false);
    assert_eq!(unchanged.metadata_reads, 0);
    assert_eq!(run(&root, &unchanged.index, true).metadata_reads, 1);
    // A book read by an older metadata version is read once more in the
    // background without an initial pre-read checkpoint, keeping its
    // identity and cover. The broken one isn't retried.
    let mut older = unchanged.index.clone();
    for b in &mut older.books {
        b.metadata.version = Metadata::VERSION - 1;
        b.metadata.title = "Shown".into();
        b.cover = Cover::Ready("cover".into());
    }
    let mut version_checkpoints = 0;
    let refreshed = scan(&root, &older, false, &|| false, |_| version_checkpoints += 1).unwrap();
    assert_eq!(version_checkpoints, 0, "version-only re-read must not emit a redundant initial checkpoint");
    assert_eq!(refreshed.metadata_reads, 1);
    let one = refreshed.index.books.iter().find(|b| b.path == a).unwrap();
    let before = unchanged.index.books.iter().find(|b| b.path == a).unwrap();
    assert_eq!(
        (one.metadata.version, one.metadata.title.as_str(), &one.id, &one.cover),
        (Metadata::VERSION, "one", &before.id, &Cover::Ready("cover".into()))
    );
    assert_eq!(run(&root, &refreshed.index, false).metadata_reads, 0);
    let id = initial.index.books.iter().find(|b| b.path == a).unwrap().id.clone();
    let moved_path = root.join("renamed.epub");
    std::fs::rename(&a, &moved_path)?;
    let moved = run(&root, &initial.index, false);
    assert_eq!(moved.metadata_reads, 1);
    assert_eq!(moved.index.books.iter().find(|b| b.path == moved_path).unwrap().id, id);
    assert!(!moved.index.books.iter().any(|b| b.path == a));
    fixture(
        &moved_path,
        r#"<package unique-identifier="id"><metadata><identifier id="id">one</identifier><title>Edited</title></metadata></package>"#,
        &[],
    )?;
    let changed = run(&root, &moved.index, false);
    assert_eq!(changed.metadata_reads, 1);
    assert_eq!(changed.index.books.iter().find(|b| b.path == moved_path).unwrap().id, id);
    // A changed book whose metadata can't be read keeps what was shown.
    std::fs::write(&moved_path, b"broken mid-edit")?;
    let unreadable = run(&root, &changed.index, false);
    let book = unreadable.index.books.iter().find(|b| b.path == moved_path).unwrap();
    assert_eq!((book.metadata.title.as_str(), book.error.is_some()), ("Edited", true));
    let hidden_root = root.with_extension("unavailable");
    std::fs::rename(&root, &hidden_root)?;
    let inaccessible = run(&root, &changed.index, false);
    assert!(!inaccessible.errors.is_empty());
    assert_eq!(inaccessible.index.books.iter().filter(|b| b.available).count(), 2);
    std::fs::rename(&hidden_root, &root)?;
    std::fs::remove_file(&moved_path)?;
    let missing = run(&root, &changed.index, false);
    assert!(!missing.index.books.iter().find(|b| b.path == moved_path).unwrap().available);
    // A new book unlike the missing one's size isn't hashed in the scan:
    // fingerprinting it waits until metadata and covers are shown.
    let added = root.join("added.epub");
    std::fs::write(&added, b"not the missing book")?;
    let scanned = scan(&root, &missing.index, false, &|| false, |_| {}).unwrap();
    assert!(!scanned.index.books.iter().find(|b| b.path == added).unwrap().fingerprint_attempted);
    std::fs::remove_file(&added)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, root.join("nested/loop"))?;
        assert_eq!(run(&root, &missing.index, false).metadata_reads, 0);
    }
    assert!(scan(&root, &missing.index, false, &|| true, |_| {}).is_none());
    std::fs::remove_dir_all(root)?;
    Ok(())
}
#[test]
fn large_offline_index_retains_identities_and_cancels_before_publishing() {
    use std::cell::Cell;
    let root = std::env::temp_dir().join(format!("verso-offline-search-{}", std::process::id()));
    let previous = LibraryIndex {
        books: (0..10_000)
            .map(|i| {
                let mut b = crate::library::selection_tests::book(i);
                b.path = root.join(format!("Group{}/Book{i}.epub", i % 20));
                b
            })
            .collect(),
        ..Default::default()
    };
    let scanned =
        scan_roots(std::slice::from_ref(&root), None, &TextFiles::default(), None, &previous, false, &|| false, |_| {})
            .unwrap();
    assert_eq!(scanned.metadata_reads, 0);
    assert_eq!(scanned.index.books.len(), previous.books.len());
    for (new, old) in scanned.index.books.iter().zip(&previous.books) {
        assert!(new.available);
        assert_eq!(new.id, old.id);
    }
    let checks = Cell::new(0);
    let published = Cell::new(false);
    let cancelled = || {
        checks.set(checks.get() + 1);
        checks.get() > 20
    };
    assert!(
        scan_roots(&[root], None, &TextFiles::default(), None, &previous, false, &cancelled, |_| published.set(true))
            .is_none()
    );
    assert!(!published.get(), "a cancelled retained-index rebuild must not publish a checkpoint");
}

#[test]
fn drawn_cover_sizes_get_tiles_for_every_book_and_the_oldest_size_goes() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-tile-sizes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let books = root.join("books");
    std::fs::create_dir_all(&books)?;
    for name in ["a", "b"] {
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"),
            books.join(format!("{name}.epub")),
        )?;
    }
    let store = Store::at(root.join("data"));
    let wait = |done: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(20), "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let keys = || -> Vec<String> {
        store
            .library()
            .books
            .iter()
            .filter_map(|b| match &b.cover {
                Cover::Ready(key) => Some(key.clone()),
                _ => None,
            })
            .collect()
    };
    let tiles = |size: (u32, u32)| keys().iter().filter(|k| store.tile_cover_path(k, size.0, size.1).exists()).count();
    let worker = Worker::new(store.clone(), vec![books.clone()], Waker::new(|| {}));
    wait(&|| keys().len() == 2);
    // Small and full sizes get no tiles of their own.
    let sizes: Vec<_> = (0..covers::TILE_SIZES as u32).map(|i| (200 + i, 300 + i)).collect();
    worker.drew_cover_sizes(vec![(100, 150), (covers::WIDTH, covers::HEIGHT), sizes[0]]);
    wait(&|| tiles(sizes[0]) == 2);
    assert_eq!(covers::tile_sizes(&store), [sizes[0]]);
    worker.drew_cover_sizes(sizes[1..].to_vec());
    wait(&|| sizes.iter().all(|&s| tiles(s) == 2));
    // One more drops the least recently drawn size and its files.
    worker.drew_cover_sizes(vec![(250, 375)]);
    wait(&|| tiles((250, 375)) == 2 && tiles(sizes[0]) == 0);
    let kept = covers::tile_sizes(&store);
    assert_eq!((kept.len(), kept[0]), (covers::TILE_SIZES, (250, 375)));
    assert!(!kept.contains(&sizes[0]));
    drop(worker);
    // A later session reads the kept sizes and backfills a missing tile.
    let key = keys()[0].clone();
    std::fs::remove_file(store.tile_cover_path(&key, 250, 375))?;
    let worker = Worker::new(store.clone(), vec![books.clone()], Waker::new(|| {}));
    wait(&|| store.tile_cover_path(&key, 250, 375).exists());
    drop(worker);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn home_gets_its_covers_at_once_before_the_rest_of_the_library() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let books = dir.path().join("books");
    std::fs::create_dir_all(&books)?;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub");
    // The shelf is the newest books, the last ones by name.
    for i in 0..10 {
        let path = books.join(format!("{i}.epub"));
        std::fs::copy(&fixture, &path)?;
        std::fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + i))?;
    }
    let store = Store::at(dir.path().join("state"));
    // What Home could show at each wake: covers of the shelf, and in all.
    let seen = Arc::new(Mutex::new(Vec::new()));
    let waker = {
        let (seen, store) = (seen.clone(), store.clone());
        Waker::new(move || {
            let home = store.home_summary().unwrap_or_default();
            let ready = home.books.iter().filter(|e| matches!(e.book.cover, Cover::Ready(_))).count();
            let made = covers::Listing::of(&store).count();
            seen.lock().unwrap().push((ready, made));
        })
    };
    let worker = Worker::new(store.clone(), vec![books], waker);
    let started = Instant::now();
    while !worker.take_status().is_some_and(|s| !s.working) {
        assert!(started.elapsed().as_secs() < 20, "worker timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(worker);
    let seen = seen.lock().unwrap();
    let all = seen.iter().map(|(_, made)| *made).max().unwrap();
    let shelf: Vec<_> = seen.iter().filter(|(ready, _)| *ready > 0).collect();
    assert!(shelf.iter().all(|(ready, _)| *ready == super::super::home::SHELF), "all at once: {seen:?}");
    assert!(shelf[0].1 < all, "before the last covers: {seen:?}");
    Ok(())
}

#[test]
fn unchanged_covers_skip_decoding_and_visible_failures_repair_once() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-cover-repair-{}", std::process::id()));
    let books = root.join("books");
    std::fs::create_dir_all(&books)?;
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), books.join("book.epub"))?;
    let store = Store::at(root.join("state"));
    fn wait(mut done: impl FnMut() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed().as_secs() < 20, "worker timed out");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    // Returns the last published snapshot (if any) and the final status.
    let finished = |worker: &Worker| {
        let (mut content, mut status) = (None, None);
        wait(|| {
            if let Some(snapshot) = worker.take() {
                content = Some(snapshot);
            }
            if let Some(next) = worker.take_status() {
                let done = !next.working;
                status = Some(next);
                return done;
            }
            false
        });
        // Content published just before the final status is already queued.
        if let Some(snapshot) = worker.take() {
            content = Some(snapshot);
        }
        (content, status.unwrap())
    };
    let worker = Worker::new(store.clone(), vec![books.clone()], Waker::new(|| {}));
    let index = finished(&worker).0.expect("a new library publishes its index").index;
    let book = index.books[0].clone();
    let Cover::Ready(key) = book.cover.clone() else { panic!("fixture cover missing") };
    assert!(covers::load_small(&store, &key).is_ok_and(|s| s.width() == covers::SMALL_WIDTH));
    drop(worker);
    // A cache from before small thumbnails is backfilled by the next pass.
    std::fs::remove_file(store.small_cover_path(&key))?;
    // An older installation with a reading record but no Home summary is
    // migrated on the worker without changing the authoritative record.
    let reading = crate::store::BookState {
        position: crate::document::Position("exact anchor".into()),
        progress: 2500,
        last_opened: 5,
        ..Default::default()
    };
    store.save_book(&book.id, &reading)?;
    let _ = std::fs::remove_file(root.join("state/home.json"));
    let _ = std::fs::remove_file(root.join("state/opened.json"));
    let record = std::fs::read(root.join("state/books").join(format!("{}.json", book.id)))?;
    let worker = Worker::new(store.clone(), vec![books.clone()], Waker::new(|| {}));
    finished(&worker);
    let (migrated, _) = worker.take_home().expect("a missing summary is rebuilt and published");
    assert!(migrated.complete && migrated.resume().is_some_and(|e| e.book.id == book.id));
    assert_eq!(store.home_summary(), Some(migrated));
    // The same reads build the opened order for folder previews.
    let opened = store.opened().expect("the opened order is rebuilt with Home");
    assert!(opened.complete && opened.leader() == Some(book.id.as_str()));
    assert!(worker.take_opened_changed() && !worker.take_opened_changed());
    assert_eq!(std::fs::read(root.join("state/books").join(format!("{}.json", book.id)))?, record);
    assert!(covers::load_small(&store, &key).is_ok_and(|s| s.width() == covers::SMALL_WIDTH));
    drop(worker);
    // A complete summary saved without its Library scope is rebuilt once at
    // start, so Home trusts its counts again.
    let legacy = crate::library::home::Summary { library_scope: None, ..store.home_summary().unwrap() };
    std::fs::write(root.join("state/home.json"), serde_json::to_vec(&legacy)?)?;
    let worker = Worker::new(store.clone(), vec![books.clone()], Waker::new(|| {}));
    finished(&worker);
    let (rebuilt, _) = worker.take_home().expect("a summary without a scope is rebuilt");
    assert!(rebuilt.library_scope.is_some());
    assert!(!rebuilt.library_counts_stale(&store.settings().library_scope(std::slice::from_ref(&books))));
    assert_eq!(store.home_summary(), Some(rebuilt));
    drop(worker);
    // Changing roots across a restart without changing the book list still
    // rebuilds Home so library_scope and library_root_count stay current.
    let roots = vec![books.clone(), root.join("missing")];
    let worker = Worker::new(store.clone(), roots.clone(), Waker::new(|| {}));
    finished(&worker);
    let (rebuilt, _) = worker.take_home().expect("stale library_scope across restart is rebuilt");
    assert!(!rebuilt.library_counts_stale(&store.settings().library_scope(&roots)));
    assert_eq!(rebuilt.library_scope.as_ref().map(|s| &s.roots), Some(&roots));
    assert_eq!(store.home_summary(), Some(rebuilt));
    drop(worker);
    // A corrupt, current cache file is reused by the unchanged pass without
    // decoding. The pass writes no library file and hands over the saved
    // index only marked unchanged, with its hierarchy, so browsing needn't
    // read it again. It still delivers completion and errors (here an
    // unreadable extra folder).
    std::fs::write(crate::library::covers::in_shard(store.cover_path(&key)), b"corrupt")?;
    std::fs::write(crate::library::covers::in_shard(store.small_cover_path(&key)), b"corrupt")?;
    let library_file = root.join("state/library.json");
    let written = std::fs::metadata(&library_file)?.modified()?;
    let home_file = root.join("state/home.json");
    let home_written = std::fs::metadata(&home_file)?.modified()?;
    let worker = Worker::new(store.clone(), roots.clone(), Waker::new(|| {}));
    let (content, status) = finished(&worker);
    let content = content.expect("the first pass hands over the saved index");
    assert!(content.cached && !content.partial && *content.index == store.library());
    let (built_for, tree) = content.collections.expect("with its hierarchy");
    assert_eq!(built_for, roots);
    assert_eq!(tree.folders[&books].count, 1);
    assert!(content.groups.is_some_and(|g| !g.authors.is_empty()), "and its groups");
    assert!(worker.take_home().is_none(), "a complete summary is not rebuilt");
    assert_eq!(std::fs::metadata(&home_file)?.modified()?, home_written, "nor rewritten");
    assert!(!status.scanning && status.errors.iter().any(|e| e.contains("missing")));
    assert_eq!(std::fs::metadata(&library_file)?.modified()?, written, "an unchanged pass saves nothing");
    assert_eq!(store.library().books[0].cover, Cover::Ready(key.clone()));
    assert!(covers::load(&store.cover_path(&key), crate::gfx::ColorMode::Gray8).is_err());
    // A visible-load failure regenerates it once, outside a pass.
    worker.repair(["unknown".to_owned(), book.id.clone()]);
    wait(|| !worker.take_repaired().is_empty());
    assert!(covers::load(&store.cover_path(&key), crate::gfx::ColorMode::Gray8).is_ok());
    assert!(covers::load_small(&store, &key).is_ok(), "the same repair redoes the small thumbnail");
    std::fs::write(crate::library::covers::in_shard(store.cover_path(&key)), b"corrupt")?;
    worker.repair([book.id.clone()]);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(worker.take_repaired().is_empty(), "a key is repaired at most once per session");
    assert!(worker.take().is_none(), "an unchanged repair publishes no index");
    assert_eq!(std::fs::metadata(&library_file)?.modified()?, written);
    drop(worker);
    // A changed book file gets a new cover key; the stale thumbnail is not reused.
    let file = std::fs::File::options().write(true).open(books.join("book.epub"))?;
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))?;
    drop(file);
    let worker = Worker::new(store.clone(), roots.clone(), Waker::new(|| {}));
    let changed = finished(&worker).0.expect("a changed book publishes the index").index;
    let Cover::Ready(new_key) = changed.books[0].cover.clone() else { panic!("changed cover missing") };
    assert_ne!(new_key, key);
    assert!(covers::load(&store.cover_path(&new_key), crate::gfx::ColorMode::Gray8).is_ok());
    assert!(store.small_cover_path(&new_key).exists());
    assert_eq!(store.book(&book.id).position, reading.position, "changed files keep reading state");
    drop(worker);
    // New and removed files are still discovered and published.
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library2.epub"),
        books.join("added.epub"),
    )?;
    let worker = Worker::new(store.clone(), roots.clone(), Waker::new(|| {}));
    let added = finished(&worker).0.expect("an added book publishes the index").index;
    assert_eq!(added.books.iter().filter(|b| b.available).count(), 2);
    // The same books are saved; fingerprints may be saved after publishing.
    let listed = |index: &LibraryIndex| index.books.iter().map(|b| (b.id.clone(), b.available)).collect::<Vec<_>>();
    assert_eq!(listed(&store.library()), listed(&added));
    drop(worker);
    std::fs::remove_file(books.join("added.epub"))?;
    let worker = Worker::new(store.clone(), roots, Waker::new(|| {}));
    let removed = finished(&worker).0.expect("a removed book publishes the index").index;
    assert_eq!(removed.books.iter().filter(|b| b.available).count(), 1);
    // A new folder list applies without restarting the worker. Books in a
    // removed folder stay indexed as unavailable and return when re-added.
    let other = root.join("other");
    std::fs::create_dir_all(&other)?;
    worker.set_roots(vec![other.clone()]);
    let moved = finished(&worker).0.expect("a changed folder list publishes the index").index;
    assert!(moved.books.iter().all(|b| !b.available) && !moved.books.is_empty());
    worker.set_roots(vec![books.clone()]);
    let back = finished(&worker).0.expect("re-adding the folder publishes the index").index;
    assert_eq!(back.books.iter().filter(|b| b.available).count(), 1);
    assert_eq!(store.book(&book.id).position, reading.position, "reading state survives");
    drop(worker);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn passes_publish_sleep_pictures_and_a_settings_change_asks_for_one() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let books = dir.path().join("books");
    std::fs::create_dir_all(&books)?;
    let store = Store::at(dir.path().join("data")).with_panel((30, 40));
    std::fs::create_dir_all(store.sleep_dir())?;
    image::GrayImage::new(10, 10).save(store.sleep_dir().join("a.png"))?;
    let worker = Worker::new(store.clone(), vec![books], Waker::new(|| {}));
    let wait = |ready: usize| {
        let started = Instant::now();
        while worker.sleep_pictures().ready.len() != ready {
            assert!(started.elapsed().as_secs() < 20, "worker timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    // Book cover: the launch pass prepares nothing.
    while worker.take_status().is_none_or(|s| s.working) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(worker.sleep_pictures().ready.len(), 0);
    store.update_settings(|s| s.sleep_show = crate::store::SleepShow::Pictures)?;
    worker.prepare_sleep_pictures();
    wait(1);
    Ok(())
}

#[test]
fn sleep_covers_prepare_while_reading_pauses_the_library() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let books = dir.path().join("books");
    std::fs::create_dir_all(&books)?;
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), books.join("book.epub"))?;
    let index = scan(&books, &LibraryIndex::default(), false, &|| false, |_| {}).unwrap().index;
    let book = index.books[0].clone();
    let store = Store::at(dir.path().join("data")).with_panel((60, 80));
    store.save_library(&index)?;
    store.save_book(&book.id, &BookState { last_opened: 10, ..Default::default() })?;
    store.rebuild_home_summary(&index)?;
    let worker = Worker::new(store.clone(), vec![books], Waker::new(|| {}));
    worker.pause(true);
    worker.prepare_sleep_cover(book.clone());
    let fit = covers::sleep_path(
        &store,
        &covers::key(&book, store.color_mode(), false),
        60,
        80,
        false,
        crate::store::SleepBackground::Black,
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while !fit.exists() {
        assert!(Instant::now() < deadline, "paused worker never prepared the opening book's cover");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(worker.paused());
    assert!(covers::load_sleep(&fit, 60, 80, store.color_mode()).is_ok());
    assert!(
        !covers::prepare_sleep(&book, &store, 60, 80, false, crate::store::SleepBackground::Black)?,
        "a valid cache is not rendered again"
    );

    // Launch and the cover-fit setting use the last-read Home entry.
    store.update_settings(|settings| settings.sleep_cover_fit = crate::store::SleepFit::Fill)?;
    worker.prepare_last_sleep_cover();
    let fill = covers::sleep_path(
        &store,
        &covers::key(&book, store.color_mode(), false),
        60,
        80,
        true,
        crate::store::SleepBackground::Black,
    );
    while !fill.exists() {
        assert!(Instant::now() < deadline, "paused worker never prepared the last-read book's cover");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(covers::load_sleep(&fill, 60, 80, store.color_mode()).is_ok());

    // Only with a cover prepared: the background comes from the settings
    // too. (Library3's 2:3 cover leaves bars at 60x80: corners carry it.)
    store.update_settings(|settings| {
        settings.sleep_cover_fit = crate::store::SleepFit::Fit;
        settings.sleep_cover_background = crate::store::SleepBackground::White;
    })?;
    worker.prepare_last_sleep_cover();
    let white = covers::sleep_path(
        &store,
        &covers::key(&book, store.color_mode(), false),
        60,
        80,
        false,
        crate::store::SleepBackground::White,
    );
    while !white.exists() {
        assert!(Instant::now() < deadline, "paused worker never prepared the white last-read cover");
        std::thread::sleep(Duration::from_millis(10));
    }
    let white = covers::load_sleep(&white, 60, 80, store.color_mode())?;
    let covers::CoverImage::Gray(white) = white else { panic!("the white sleep cover should be gray") };
    assert_eq!(white.get_pixel(0, 0)[0], 255, "the white cover's bars are white");
    Ok(())
}

#[test]
fn the_idle_cover_branch_finishes_the_startup_identity_work() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let books = dir.path().join("books");
    std::fs::create_dir_all(&books)?;
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library3.epub"), books.join("book.epub"))?;
    let mut index = scan(&books, &LibraryIndex::default(), false, &|| false, |_| {}).unwrap().index;
    index.books[0].fingerprint.clear();
    index.books[0].fingerprint_attempted = false;
    let id = index.books[0].id.clone();
    let store = Store::at(dir.path().join("data"));
    store.save_library(&index)?;
    // Finished books are named in the statistics when they are synced.
    store.save_book(&id, &BookState { finished: true, status_at: 1_700_000_000, ..Default::default() })?;
    // As after a startup pass interrupted by a sleep cover request: its
    // cover work done, the identity step and what follows it left to idle.
    let shared = Arc::new(SyncState {
        state: Mutex::new(Shared { wanted: vec![books.clone()], ..Shared::default() }),
        wake: Condvar::new(),
        applied: Condvar::new(),
    });
    let channel = Channel { shared: shared.clone(), waker: Waker::new(|| {}), waited: Default::default() };
    let background = Background {
        channel,
        store: store.clone(),
        roots: vec![books],
        text_files: store.settings().text_files(),
        store_books: None,
        show_store_books: true,
        stretch_covers: false,
        tile_sizes: Vec::new(),
        index,
        index_unread: None,
        unpublished: false,
        unsaved: false,
        home_stale: false,
        covers_needed: true,
        pending_covers: VecDeque::new(),
        status: Status::default(),
        last_errors: Vec::new(),
        missing: Vec::new(),
        attempted: HashSet::new(),
        startup: Some(Instant::now()),
        revision: 0,
        published: false,
        collections: None,
        groups: None,
        roots_changed: false,
        sleep: sleep::Sleep::default(),
        sleep_needed: false,
        identities_owed: true,
        startup_listing: None,
    };
    let thread = std::thread::spawn(|| background.run());
    let deadline = Instant::now() + Duration::from_secs(20);
    let named = |id: &str| {
        crate::stats::store::read_books(store.root().as_path()).books.get(id).is_some_and(|b| !b.title.is_empty())
    };
    while !named(&id) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    // Stop the worker before asserting, so a failure doesn't hang the test binary.
    shared.state.lock().unwrap().stop = true;
    shared.wake.notify_all();
    thread.join().unwrap();
    assert!(named(&id), "idle cover work never named the books in the statistics");
    assert!(!store.library_to_edit()?.books[0].fingerprint.is_empty());
    Ok(())
}

#[test]
fn checkpoints_can_resume_and_worker_stops_without_consuming_results() -> Result<()> {
    let root = std::env::temp_dir().join(format!("verso-scan-worker-{}", std::process::id()));
    std::fs::create_dir_all(&root)?;
    for i in 0..70 {
        fixture(&root.join(format!("{i}.epub")), "<package/>", &[])?;
    }
    let mut checkpoints = Vec::new();
    let full =
        scan(&root, &LibraryIndex::default(), false, &|| false, |index| checkpoints.push(index.clone())).unwrap();
    assert_eq!(full.metadata_reads, 70);
    assert_eq!(checkpoints.len(), 2, "new books emit initial pre-read checkpoint plus 64-book checkpoint");
    assert!(checkpoints[0].books.iter().all(|b| b.metadata_pending));
    assert_eq!(run(&root, checkpoints.last().unwrap(), false).metadata_reads, 6);
    // A version-only upgrade skips the pre-read checkpoint and checkpoints only after 64 reads.
    let mut older = full.index.clone();
    for b in &mut older.books {
        b.metadata.version = Metadata::VERSION - 1;
    }
    let mut upgrade_checkpoints = Vec::new();
    let upgraded = scan(&root, &older, false, &|| false, |index| upgrade_checkpoints.push(index.clone())).unwrap();
    assert_eq!(upgraded.metadata_reads, 70);
    assert_eq!(upgrade_checkpoints.len(), 1);
    assert_eq!(upgrade_checkpoints[0].books.iter().filter(|b| b.metadata.version == Metadata::VERSION).count(), 64);
    assert!(upgrade_checkpoints[0].books.iter().all(|b| !b.metadata_pending));
    let worker = Worker::new(Store::at(root.join("state")), vec![root.clone()], Waker::new(|| {}));
    worker.pause(true);
    for _ in 0..100 {
        worker.rescan();
    }
    drop(worker); // Does not block on an unconsumed result channel.
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn an_index_that_cant_be_read_is_never_saved_over() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let library = dir.path().join("library");
    std::fs::create_dir_all(&library)?;
    fixture(&library.join("book.epub"), "<package/>", &[])?;
    let store = Store::at(dir.path().join("state"));
    let saved = dir.path().join("state/library.json");
    std::fs::create_dir_all(saved.parent().unwrap())?;
    // A newer Verso's index, which doesn't parse as this one.
    let newer = br#"{"version":99,"books":[{"renamed":true}]}"#;
    std::fs::write(&saved, newer)?;
    let worker = Worker::new(store.clone(), vec![library.clone()], Waker::new(|| {}));
    let finished = |errors: bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = worker.take_status()
                && !status.working
                && status.errors.is_empty() != errors
            {
                return status;
            }
            assert!(Instant::now() < deadline, "the pass never finished");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let status = finished(true);
    assert!(status.errors.iter().any(|e| e.contains("Couldn't read the library index")), "{:?}", status.errors);
    assert_eq!(std::fs::read(&saved)?, newer, "neither the checkpoint nor the pass saved");
    // Nor Home: a scan without the index can give books other ids.
    assert!(store.home_summary().is_none() && store.opened().is_none());
    // The next pass reads the file again; gone now, the scan is saved.
    std::fs::remove_file(&saved)?;
    worker.rescan();
    finished(false);
    drop(worker);
    assert_eq!(store.library().books.len(), 1);
    assert!(store.home_summary().is_some_and(|s| s.complete), "and Home rebuilt");
    Ok(())
}

#[test]
fn yield_point_cancels_in_progress_scan_when_roots_change() {
    let worker = Worker::stub();
    let channel = Channel { shared: worker.inner.shared.clone(), waker: Waker::new(|| {}), waited: Default::default() };
    assert!(!channel.yield_point(), "no pending changes or root updates");
    assert!(worker.set_roots(vec![PathBuf::from("/new-library")]));
    assert!(channel.yield_point(), "set_roots cancels an in-progress scan at the next yield point");
    assert!(worker.state().requested, "cancelled scan stays requested for the new roots");
    let worker = Worker::stub();
    let channel = Channel { shared: worker.inner.shared.clone(), waker: Waker::new(|| {}), waited: Default::default() };
    assert!(worker.set_show_store_books(true));
    assert!(channel.yield_point(), "so does showing or hiding store books");
}
