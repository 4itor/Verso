//! Highlight exports: one book as a file and all books as a zip.

use super::*;

#[test]
fn highlights_export_one_book_and_zip_in_saved_order() {
    let env = Env::new();
    let (_, b1) = env.upload(&env.library_dir, "Marked.epub", &epub_bytes("Война и мир", "Лев Толстой", &[]));
    let (_, b2) = env.upload(&env.library_dir, "Plain.epub", &epub_bytes("Plain", "Nobody", &[]));
    let (_, b3) = env.upload(&env.library_dir, "Gone.epub", &epub_bytes("Gone", "Somebody", &[]));
    let id1 = b1["id"].as_str().unwrap().to_owned();
    let id2 = b2["id"].as_str().unwrap().to_owned();
    let id3 = b3["id"].as_str().unwrap().to_owned();
    let annotation_id =
        |id: &str| env.worker.current().books.iter().find(|b| b.id == id).unwrap().annotation_id.clone();
    let add = |ann: &str, quotes: &[(&str, &str)]| {
        let mut col = Collection::load(&env.store, ann).unwrap();
        for (id, quote) in quotes {
            col.add(Annotation {
                version: 1,
                kind: crate::annotations::Kind::Highlight,
                style: Default::default(),
                color: Default::default(),
                id: (*id).into(),
                book: ann.into(),
                fingerprint: "fp".into(),
                range: TextRange { start: Position("a".into()), end: Position("b".into()) },
                quotation: (*quote).into(),
                created: "2026-11-20".into(),
                chapter: "Глава 1".into(),
                note: (*id == "z").then(|| "a note".into()),
                provenance: None,
            });
        }
        col.commit(&env.store, ann).unwrap();
    };
    // Saved order, not alphabetical: "z" was saved before "a".
    let ann1 = annotation_id(&id1);
    add(&ann1, &[("z", "Second in the text"), ("a", "First in the text")]);
    let ann3 = annotation_id(&id3);
    add(&ann3, &[("g", "From a deleted book")]);
    assert_eq!(env.json("DELETE", &format!("/api/books/{id3}"), b"").0, 200);

    let (_, list) = env.json("GET", "/api/books", b"");
    let first = list["books"].as_array().unwrap().iter().find(|b| b["id"] == id1).unwrap().clone();
    assert_eq!(first["highlight_count"], 2);

    let (status, head, body) = env.req("GET", &format!("/api/highlights/{id1}"), b"");
    assert_eq!(status, 200);
    assert!(head.contains("Content-Type: application/octet-stream"));
    assert!(head.contains("Content-Disposition: attachment;") && head.contains(".md"));
    assert!(head.contains("Content-Security-Policy: sandbox"));
    let md = String::from_utf8(body).unwrap();
    assert!(md.starts_with("# Война и мир\n\nЛев Толстой\n\n*2 highlights · 1 note"), "{md}");
    let (second, first_q) = (md.find("Second in the text").unwrap(), md.find("First in the text").unwrap());
    assert!(second < first_q, "saved order is kept");
    assert!(md.contains("**Note:** a note"));
    // The preview has the same records, in the same order, as JSON.
    let (status, preview) = env.json("GET", &format!("/api/highlights/{id1}/preview"), b"");
    assert_eq!(status, 200);
    assert_eq!(preview["title"], "Война и мир");
    let quotes: Vec<_> = preview["records"].as_array().unwrap().iter().map(|r| r["quotation"].clone()).collect();
    assert_eq!(quotes, ["Second in the text", "First in the text"]);
    assert_eq!(preview["records"][0]["note"], "a note");
    assert_eq!(preview["records"][0]["color"], "yellow");
    assert_eq!(env.req("GET", &format!("/api/highlights/{id2}/preview"), b"").0, 404, "no highlights");
    assert_eq!(env.req("GET", &format!("/api/highlights/{id2}"), b"").0, 404, "no highlights");
    assert_eq!(env.req("GET", &format!("/api/highlights/{id3}"), b"").0, 404, "deleted books aren't listed");

    // A book whose annotation_id differs from its library id: replacing a
    // file at the same path with different content keeps the old
    // annotation_id while assigning a new library id.
    let (_, b_split) = env.upload(&env.library_dir, "Split.epub", &epub_bytes("Old", "Nobody", &[]));
    let old_split_id = b_split["id"].as_str().unwrap().to_owned();
    let old_split_ann = annotation_id(&old_split_id);
    let mut replacement = env.worker.current().books.iter().find(|b| b.id == old_split_id).unwrap().clone();
    replacement.legacy_id = "new-split-legacy-id".into();
    replacement.fingerprint = "different-fingerprint".into();
    replacement.metadata.identifier = "different-identifier".into();
    replacement.metadata.title = "Alpha".into();
    replacement.metadata.authors = "Author A".into();
    env.worker.apply_sync(vec![PathChange::Add(Box::new(replacement))]);
    let split_book =
        env.worker.current().books.iter().find(|b| b.path == env.library_dir.join("Split.epub")).unwrap().clone();
    assert_ne!(split_book.id, split_book.annotation_id, "library id and annotation id differ");
    assert_eq!(split_book.annotation_id, old_split_ann);
    add(&split_book.annotation_id, &[("s", "Under another annotation id")]);

    // An unavailable book with highlights (file removed on disk, rescanned):
    // stays in the index as an unavailable tombstone, left out of /api/highlights.
    let (_, b_unavail) = env.upload(&env.library_dir, "Unavail.epub", &epub_bytes("Unavail", "Ghost", &[]));
    let unavail_id = b_unavail["id"].as_str().unwrap().to_owned();
    let unavail_ann = annotation_id(&unavail_id);
    add(&unavail_ann, &[("u", "From an unavailable book")]);
    std::fs::remove_file(env.library_dir.join("Unavail.epub")).unwrap();
    env.worker.rescan();
    let started = Instant::now();
    loop {
        if env.worker.current().books.iter().any(|b| b.id == unavail_id && !b.available) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "rescan didn't mark book unavailable");
        std::thread::sleep(Duration::from_millis(10));
    }

    // GET /api/highlights: JSON list of every available book's highlights in
    // title order, keyed by library id (even when annotation_id differs),
    // records equal to /preview, omitting deleted and unavailable books.
    let (status, head, body) = env.req("GET", "/api/highlights", b"");
    assert_eq!(status, 200);
    assert!(head.contains("Content-Type: application/json"), "{head}");
    assert!(!head.contains("Content-Disposition"), "JSON response is not an attachment: {head}");
    let all: Value = serde_json::from_slice(&body).unwrap();
    let all_books = all["books"].as_array().unwrap();
    assert_eq!(all_books.len(), 2, "only available books with highlights: {all}");
    assert_eq!(all_books[0]["id"], split_book.id, "listed under library id, not annotation id");
    assert_eq!(all_books[0]["title"], "Alpha");
    assert_eq!(all_books[0]["author"], "Author A");
    assert_eq!(all_books[0]["filename"], "Split.epub");
    assert_eq!(all_books[0]["records"][0]["quotation"], "Under another annotation id");
    assert_eq!(all_books[1]["id"], id1);
    assert_eq!(all_books[1]["title"], "Война и мир");
    assert_eq!(all_books[1]["author"], "Лев Толстой");
    assert_eq!(all_books[1]["filename"], "Marked.epub");
    assert_eq!(all_books[1]["records"], preview["records"]);

    // Remove the synthetic split book before checking the single-entry zip below.
    env.worker.apply_sync(vec![PathChange::Remove(env.library_dir.join("Split.epub"))]);

    let (status, head, body) = env.req("GET", "/api/highlights.zip", b"");
    assert_eq!(status, 200);
    assert!(head.contains("verso-highlights.zip"));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(body)).unwrap();
    assert_eq!(zip.len(), 1, "only library books with highlights");
    let mut entry = zip.by_index(0).unwrap();
    assert_eq!(entry.name().unwrap(), export::file_name("Война и мир", &ann1));
    let mut zipped = String::new();
    entry.read_to_string(&mut zipped).unwrap();
    let strip = |s: &str| s.lines().filter(|l| !l.contains("exported from Verso")).collect::<Vec<_>>().join("\n");
    assert_eq!(strip(&zipped), strip(&md));

    // The scratch archive goes once the response is sent (the server
    // drops it just after the last byte), and with an error.
    let scratch = || {
        std::fs::read_dir(env.store.root())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(SCRATCH_PREFIX))
            .count()
    };
    let started = Instant::now();
    while scratch() > 0 {
        assert!(started.elapsed() < Duration::from_secs(5), "scratch file left after streaming");
        std::thread::sleep(Duration::from_millis(10));
    }
    // A stopping server ends the build between books, leaving no scratch file.
    let books = Books::new(env.store.clone(), env.worker.clone(), env.activity.clone());
    assert_eq!(books.highlights_zip(&crate::transfer::http::Stop::stopped()).status, 503);
    assert_eq!(books.highlights_all(&crate::transfer::http::Stop::stopped()).status, 503);
    assert_eq!(scratch(), 0);
    env.free_bytes.store(FREE_SPACE_RESERVE - 1, Ordering::SeqCst);
    assert_eq!(env.req("GET", "/api/highlights.zip", b"").0, 507);
    assert_eq!(env.req("GET", "/api/highlights", b"").0, 507);
    env.free_bytes.store(500 * 1024 * 1024, Ordering::SeqCst);
    assert_eq!(env.json("DELETE", &format!("/api/books/{id1}"), b"").0, 200);
    assert_eq!(env.req("GET", "/api/highlights.zip", b"").0, 404, "nothing to zip");
    let (status, empty_all) = env.json("GET", "/api/highlights", b"");
    assert_eq!(status, 200);
    assert_eq!(empty_all["books"], json!([]));
    assert_eq!(scratch(), 0);
    // One a crash left is swept as the server starts.
    std::fs::write(env.store.root().join(".verso-scratch-1-0.tmp"), b"x").unwrap();
    sweep_scratch(&env.store.root());
    assert_eq!(scratch(), 0);
}
