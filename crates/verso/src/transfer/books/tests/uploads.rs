//! Book uploads: format checks for EPUB, PDF, FB2, text and comics, clashes,
//! interruptions, free space, names and the index update without a scan.

use super::*;

#[test]
fn epub_check_matches_the_library_and_cleans_up_part_files() {
    let env = Env::new();
    // Wrong extension: refused before reading/creating a part file.
    let (status, body) = env.upload(&env.library_dir, "notes.docx", b"plain text");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("Files tab"));

    // .epub name without zip header: refused early without a part file.
    let (status, body) = env.upload(&env.library_dir, "fake.epub", b"not a zip file at all");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("Files tab"));
    assert!(!env.library_dir.join("fake.epub.part").exists());

    // Valid zip header but invalid EPUB (missing container.xml): rejected by epub::read, part file deleted.
    let bad_zip = {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(tmp.path()).unwrap());
        z.start_file("hello.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"hi").unwrap();
        z.finish().unwrap();
        let bytes = std::fs::read(tmp.path()).unwrap();
        assert!(epub::read(tmp.path()).is_err(), "library rejects the same zip");
        bytes
    };
    let (status, body) = env.upload(&env.library_dir, "bad.epub", &bad_zip);
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("Not a valid EPUB"));
    assert!(!env.library_dir.join("bad.epub").exists());
    assert!(!env.library_dir.join("bad.epub.part").exists());

    // Broken OPF XML: rejected by both epub::read and upload, part file deleted.
    let broken_opf = {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        fixture(tmp.path(), "<package>", &[]).unwrap();
        assert!(epub::read(tmp.path()).is_err());
        std::fs::read(tmp.path()).unwrap()
    };
    let (status, _) = env.upload(&env.library_dir, "broken.epub", &broken_opf);
    assert_eq!(status, 400);
    assert!(!env.library_dir.join("broken.epub.part").exists());

    // Valid EPUB without mimetype entry: accepted by both library and upload.
    let valid = epub_bytes("Middlemarch", "George Eliot", &[]);
    let (status, book) = env.upload(&env.library_dir, "Middlemarch.epub", &valid);
    assert_eq!(status, 201);
    assert_eq!(book["title"], "Middlemarch");
    assert_eq!(book["author"], "George Eliot");
    assert!(env.library_dir.join("Middlemarch.epub").exists());
    assert!(!env.library_dir.join("Middlemarch.epub.part").exists());

    // Empty <dc:title> falls back to the final filename stem, never ".epub.part".
    let untitled = epub_bytes("", "Anon", &[]);
    let (status, book) = env.upload(&env.library_dir, "Fallback Title.epub", &untitled);
    assert_eq!(status, 201);
    assert_eq!(book["title"], "Fallback Title");
}

#[test]
fn pdf_uploads_check_the_header_and_open_like_the_library() {
    let env = Env::new();
    // No %PDF- header: refused early without a part file.
    let (status, body) = env.upload(&env.library_dir, "fake.pdf", b"PK\x03\x04 a zip, not a PDF");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("isn't a valid PDF"), "{body}");
    assert!(!env.library_dir.join(".verso-upload.part").exists());
    // A header but nothing MuPDF can open: rejected after saving, part file deleted.
    let mut late = vec![b'x'; crate::library::intake::PDF_HEADER_WITHIN - crate::library::intake::PDF_HEADER.len() + 1];
    late.extend_from_slice(b"%PDF-1.7");
    let (status, body) = env.upload(&env.library_dir, "late.pdf", &late);
    assert_eq!(status, 400, "a header past the first 1,024 bytes");
    assert!(body["error"].as_str().unwrap().contains("isn't a valid PDF"), "{body}");
    let (status, body) = env.upload(&env.library_dir, "junk.pdf", b"%PDF-1.7\nnothing else");
    assert_eq!(status, 400);
    assert!(body["error"].as_str().unwrap().contains("Not a valid PDF"), "{body}");
    assert!(!env.library_dir.join("junk.pdf").exists());
    assert!(!env.library_dir.join(".verso-upload.part").exists());
    // A real PDF: its Info title and author.
    let (status, book) = env.upload(&env.library_dir, "Quiet.PDF", &fixture_bytes("text.pdf"));
    assert_eq!(status, 201, "{book}");
    assert_eq!((book["title"].as_str(), book["author"].as_str()), (Some("A Quiet Test Book"), Some("Verso Fixtures")));
    assert!(env.library_dir.join("Quiet.PDF").exists());
    // A BOM and junk before the header: taken, and MuPDF still reads it.
    let mut prefixed = b"\xEF\xBB\xBFjunk\n".to_vec();
    prefixed.extend(fixture_bytes("text.pdf"));
    let (status, book) = env.upload(&env.library_dir, "Prefixed.pdf", &prefixed);
    assert_eq!((status, book["title"].as_str()), (201, Some("A Quiet Test Book")), "{book}");
    // Password-protected: taken, titled by its name; the reader says why it doesn't open.
    let (status, book) = env.upload(&env.library_dir, "Locked.pdf", &fixture_bytes("locked.pdf"));
    assert_eq!(status, 201, "{book}");
    assert_eq!(book["title"], "Locked");
}

#[test]
fn fb2_and_text_uploads_check_their_content_and_the_text_files_rule() {
    let env = Env::new();
    let refused = |name: &str, body: &[u8], what: &str| {
        let (status, reply) = env.upload(&env.library_dir, name, body);
        assert_eq!(status, 400, "{name}: {reply}");
        assert!(reply["error"].as_str().unwrap().contains(what), "{name}: {reply}");
        assert!(!env.library_dir.join(name).exists() && !env.library_dir.join(".verso-upload.part").exists());
    };
    let accepted = |name: &str, body: &[u8]| {
        let (status, book) = env.upload(&env.library_dir, name, body);
        assert_eq!(status, 201, "{name}: {book}");
        book
    };
    let fb2 = fixture_bytes("tale.fb2");
    // Mislabelled FB2s: not XML, XML of another kind, plain XML named as zipped.
    refused("fake.fb2", b"just some words", "isn't a valid FB2");
    refused("feed.fb2", b"<?xml version=\"1.0\"?><rss></rss>", "Not a valid FB2 book");
    refused("plain.fbz", &fb2, "isn't a valid FB2");
    refused("plain.fb2.zip", &fb2, "isn't a valid FB2");
    // Each extension, read like the library reads it (after a BOM too);
    // a clash keeps .fb2.zip whole.
    let mut bom = b"\xEF\xBB\xBF\n".to_vec();
    bom.extend(&fb2);
    let zipped = fixture_bytes("tale.fbz");
    for (name, body, saved) in [
        ("Tale.fb2", &fb2, "Tale.fb2"),
        ("Bom.fb2", &bom, "Bom.fb2"),
        ("Tale.fbz", &zipped, "Tale.fbz"),
        ("Tale.fb2.zip", &zipped, "Tale.fb2.zip"),
        ("Tale.fb2.zip", &zipped, "Tale (2).fb2.zip"),
    ] {
        let book = accepted(name, body);
        assert_eq!((book["title"].as_str(), book["filename"].as_str()), (Some("Сказка о мостах"), Some(saved)));
    }
    // A plain FB2 or TXT over 256 MB is refused before its body is sent.
    let over = library::fb2::XML_LIMIT + 1;
    let folder = encode(env.library_dir.to_str().unwrap());
    for name in ["Big.fb2", "Big.txt"] {
        let check = format!("/api/books/check?folder={folder}&name={name}&size={over}");
        assert_eq!(
            env.json("GET", &check, b""),
            (413, json!({ "error": "FB2 and text files can be at most 256 MB." }))
        );
    }
    // Without a book-title, the name without its whole extension.
    let mut untitled = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    untitled.start_file("u.fb2", zip::write::SimpleFileOptions::default()).unwrap();
    untitled.write_all(b"<FictionBook><description><title-info/></description><body/></FictionBook>").unwrap();
    let untitled = untitled.finish().unwrap().into_inner();
    assert_eq!(accepted("Untitled.fb2.zip", &untitled)["title"], "Untitled");

    // TXT: shown only as the Text files rule says, checked before the body.
    let prose = fixture_bytes("prose.txt");
    let under = "Text files under 50 KB are hidden. Change this in Settings → Library → Text files.";
    refused("Prose.txt", &prose, under);
    let check =
        format!("/api/books/check?folder={}&name=Prose.txt&size=1000", encode(env.library_dir.to_str().unwrap()));
    assert_eq!(env.json("GET", &check, b""), (400, json!({ "error": under })));
    env.store.update_settings(|s| s.text_files_min_kb = 0).unwrap();
    refused("README.txt", &prose, "always hidden");
    refused("binary.txt", b"MZ\x90\0\x03\0\0\0", "isn't a text file");
    assert_eq!(accepted("Prose.txt", &prose)["title"], "Prose");
    assert_eq!(accepted("Война.txt", &fixture_bytes("russian.txt"))["title"], "Война");
    env.store.update_settings(|s| s.text_files = false).unwrap();
    refused("Other.txt", &prose, "Text files are hidden.");
}

#[test]
fn comic_uploads_check_the_header_for_their_archive_kind() {
    let env = Env::new();
    let (zip, tar) = (fixture_bytes("comic.cbz"), fixture_bytes("comic.cbt"));
    let refused = |name: &str, body: &[u8], what: &str| {
        let (status, reply) = env.upload(&env.library_dir, name, body);
        assert_eq!(status, 400, "{name}: {reply}");
        assert!(reply["error"].as_str().unwrap().contains(what), "{reply}");
        assert!(!env.library_dir.join(name).exists() && !env.library_dir.join(".verso-upload.part").exists());
    };
    // Each kind has its own header: a TAR isn't a CBZ, a ZIP isn't a CBT.
    refused("tar.cbz", &tar, "isn't a valid comic");
    refused("zip.cbt", &zip, "isn't a valid comic");
    // The header is right but no page opens: refused after saving.
    refused("empty.cbz", &fixture_bytes("no-images.cbz"), "Not a valid comic");
    // Real ones, by their ComicInfo.xml.
    let (status, book) = env.upload(&env.library_dir, "Keeper.CBZ", &zip);
    assert_eq!(status, 201, "{book}");
    assert_eq!(
        (book["title"].as_str(), book["author"].as_str()),
        (Some("The Lighthouse Keeper"), Some("Ana Writer, Ben Writer"))
    );
    let (status, book) = env.upload(&env.library_dir, "Harbour.cbt", &tar);
    assert_eq!(status, 201, "{book}");
    assert_eq!(book["title"], "Harbour Lights 3");
    assert_eq!(
        env.json("GET", &format!("/api/books/check?folder={}&name=Saga.cbz&size=512", env.library_dir.display()), b"")
            .0,
        200
    );
}

#[test]
fn clashes_never_overwrite_and_respect_orphan_sidecars() {
    let env = Env::new();
    let first = epub_bytes("Book One", "Author A", &[]);
    let second = epub_bytes("Book Two", "Author B", &[]);
    let third = epub_bytes("Book Three", "Author C", &[]);

    let (s1, b1) = env.upload(&env.library_dir, "Same.epub", &first);
    assert_eq!(s1, 201);
    assert_eq!(b1["filename"], "Same.epub");

    // Second upload with the same name becomes Same (2).epub.
    let (s2, b2) = env.upload(&env.library_dir, "Same.epub", &second);
    assert_eq!(s2, 201);
    assert_eq!(b2["filename"], "Same (2).epub");
    assert_eq!(std::fs::read(env.library_dir.join("Same.epub")).unwrap(), first);
    assert_eq!(std::fs::read(env.library_dir.join("Same (2).epub")).unwrap(), second);

    // An orphan sidecar blocks Same (3).epub, so the next upload takes Same (4).epub.
    std::fs::create_dir(env.library_dir.join("Same (3).sdr")).unwrap();
    let (s3, b3) = env.upload(&env.library_dir, "Same.epub", &third);
    assert_eq!(s3, 201);
    assert_eq!(b3["filename"], "Same (4).epub");
}

#[test]
fn interrupted_upload_deletes_part_file_and_clears_receiving_activity() {
    let env = Env::new();
    let target =
        format!("/api/books?folder={}&name={}", encode(env.library_dir.to_str().unwrap()), encode("Halfway.epub"));
    let mut stream = TcpStream::connect(env.server.addr()).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let head = format!(
        "PUT {target} HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\nContent-Length: 500000\r\n\r\n",
        env.cookie
    );
    stream.write_all(head.as_bytes()).unwrap();
    let mut partial = Vec::from(*crate::library::intake::ZIP_HEADER);
    partial.extend(vec![0u8; 100_000]);
    stream.write_all(&partial).unwrap();
    let part = env.library_dir.join(".verso-upload.part");
    let started = Instant::now();
    while !part.exists() {
        assert!(started.elapsed() < Duration::from_secs(5), "part file never created");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(env.activity.receiving.load(Ordering::SeqCst), 1);
    // Drop the client mid-upload: the server cleans up the part file and activity row.
    drop(stream);
    let started = Instant::now();
    while part.exists() || env.activity.receiving.load(Ordering::SeqCst) > 0 {
        assert!(started.elapsed() < Duration::from_secs(5), "part file wasn't cleaned up");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!env.library_dir.join("Halfway.epub").exists());
    assert!(env.worker.current().books.is_empty());
}

#[test]
fn checks_free_space_before_writing_a_part_file() {
    let env = Env::new();
    let bytes = epub_bytes("Too Big", "Author", &[]);
    // Leave 1 byte less than needed (bytes + 50 MiB reserve).
    env.free_bytes.store(FREE_SPACE_RESERVE + bytes.len() as u64 - 1, Ordering::SeqCst);
    let (status, body) = env.upload(&env.library_dir, "TooBig.epub", &bytes);
    assert_eq!(status, 507);
    assert!(body["error"].as_str().unwrap().contains("free space"));
    assert!(!env.library_dir.join("TooBig.epub").exists());
    assert!(!env.library_dir.join("TooBig.epub.part").exists());

    // Exactly enough space succeeds.
    env.free_bytes.store(FREE_SPACE_RESERVE + bytes.len() as u64, Ordering::SeqCst);
    let (status, _) = env.upload(&env.library_dir, "TooBig.epub", &bytes);
    assert_eq!(status, 201);
}

#[test]
fn updates_index_without_a_scan_pauses_covers_until_resumed_and_matches_scan_fingerprint() {
    let mut env = Env::new();
    // Drop an unindexed EPUB directly onto disk; a scan would discover it,
    // while PathChange::Add must not.
    let bytes = fixture_bytes("library3.epub");
    std::fs::write(env.library_dir.join("unscanned.epub"), &bytes).unwrap();

    let (status, uploaded) = env.upload(&env.library_dir, "uploaded.epub", &bytes);
    assert_eq!(status, 201);
    let id = uploaded["id"].as_str().unwrap().to_owned();

    let current = env.worker.current();
    assert_eq!(current.books.len(), 1, "no scan pass ran: unscanned.epub stayed unseen");
    let added = &current.books[0];
    assert_eq!(added.id, id);
    assert_eq!(added.path, env.library_dir.join("uploaded.epub"));
    assert!(added.fingerprint_attempted && !added.fingerprint.is_empty());

    // Fingerprint hashed while streaming equals a scan's fingerprint.
    let scanned = library::worker::scan(&env.library_dir, &LibraryIndex::default(), false, &|| false, |_| {}).unwrap();
    let scan_fp = library::worker::fingerprint_for_test(&env.library_dir.join("uploaded.epub")).unwrap();
    assert_eq!(added.fingerprint, scan_fp);
    assert_eq!(scanned.index.books.len(), 2, "a real scan sees both files");

    // While CoverPause is held, cover work stays paused (Cover::Pending).
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(env.worker.current().books[0].cover, Cover::Pending);

    // Releasing CoverPause generates the cover for the added book without a scan pass.
    env._pause = None;
    let started = Instant::now();
    loop {
        let idx = env.worker.current();
        assert_eq!(idx.books.len(), 1, "resuming cover work must not trigger a scan pass");
        if matches!(idx.books[0].cover, Cover::Ready(_)) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "cover wasn't generated after unpausing");
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn second_copy_of_a_book_gets_its_own_id_and_annotation_id() {
    let env = Env::new();
    let sub = env.library_dir.join("Copies");
    std::fs::create_dir(&sub).unwrap();
    let bytes = epub_bytes("Anna Karenina", "Leo Tolstoy", &[]);

    let (s1, b1) = env.upload(&env.library_dir, "Anna.epub", &bytes);
    assert_eq!(s1, 201);
    let id1 = b1["id"].as_str().unwrap().to_owned();

    // Same filename and same bytes in a different folder: same legacy_id and same fingerprint.
    let (s2, b2) = env.upload(&sub, "Anna.epub", &bytes);
    assert_eq!(s2, 201);
    let id2 = b2["id"].as_str().unwrap().to_owned();
    assert_ne!(id1, id2, "a second copy must never take the existing book's id");

    // Same folder (clash -> Anna (2).epub) with same bytes: also gets its own id.
    let (s3, b3) = env.upload(&env.library_dir, "Anna.epub", &bytes);
    assert_eq!(s3, 201);
    let id3 = b3["id"].as_str().unwrap().to_owned();
    assert_ne!(id1, id3);
    assert_ne!(id2, id3);

    let idx = env.worker.current();
    assert_eq!(idx.books.len(), 3);
    let orig = idx.books.iter().find(|b| b.path == env.library_dir.join("Anna.epub")).unwrap();
    assert_eq!(orig.id, id1, "the first copy keeps its original id");
    let ann_ids: HashSet<_> = idx.books.iter().map(|b| &b.annotation_id).collect();
    assert_eq!(ann_ids.len(), 3, "every copy gets its own annotation id");
}

#[test]
fn multi_chunk_upload_fingerprint_and_streaming_download_match_byte_for_byte() {
    let env = Env::new();
    // > 2 * 64 KB of incompressible bytes so both upload hashing and
    // download streaming span multiple chunks.
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let payload: Vec<u8> = (0..180_000usize)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state & 0xff) as u8
        })
        .collect();
    let bytes = epub_bytes("Big Book", "Author", &[("OPS/blob.bin", &payload)]);
    assert!(bytes.len() > 2 * BUFFER, "test EPUB spans multiple 64 KB chunks ({})", bytes.len());

    let (status, book) = env.upload(&env.library_dir, "Big.epub", &bytes);
    assert_eq!(status, 201);
    let id = book["id"].as_str().unwrap().to_owned();
    let indexed = env.worker.current().books.iter().find(|b| b.id == id).cloned().unwrap();
    let scan_fp = library::worker::fingerprint_for_test(&env.library_dir.join("Big.epub")).unwrap();
    assert_eq!(indexed.fingerprint, scan_fp);

    let (status, _, downloaded) = env.req("GET", &format!("/api/books/{id}"), b"");
    assert_eq!(status, 200);
    assert_eq!(downloaded, bytes);
}

#[test]
fn validates_book_names() {
    for bad in [
        "",
        " ",
        ".",
        "..",
        ".hidden.epub",
        ".hidden.md",
        "a/b.epub",
        "a\\b.md",
        "a\x01b.markdown",
        "book.docx",
        "archive.zip",
        ".fb2.zip",
        "x.sdr.fb2.zip",
        ".hidden.pdf",
        ".epub",
        ".md",
        ".markdown",
        "x.sdr.epub",
        "x.sdr.md",
        "x.sdr.pdf",
    ] {
        assert!(crate::library::intake::sanitize_book_name(bad).is_err(), "{bad:?}");
    }
    assert_eq!(crate::library::intake::sanitize_book_name("Dune: Messiah?.epub").unwrap(), "Dune_ Messiah_.epub");
    assert_eq!(crate::library::intake::sanitize_book_name("Граф Монте-Кристо.EPUB").unwrap(), "Граф Монте-Кристо.EPUB");
    assert_eq!(crate::library::intake::sanitize_book_name("Notes: Draft?.md").unwrap(), "Notes_ Draft_.md");
    assert_eq!(crate::library::intake::sanitize_book_name("Заметки.MARKDOWN").unwrap(), "Заметки.MARKDOWN");
    assert_eq!(crate::library::intake::sanitize_book_name("Paper: v2.PDF").unwrap(), "Paper_ v2.PDF");
    assert_eq!(crate::library::intake::sanitize_book_name("Saga: 1?.CBZ").unwrap(), "Saga_ 1_.CBZ");
    assert_eq!(crate::library::intake::sanitize_book_name("Tale: 2?.fb2.zip").unwrap(), "Tale_ 2_.fb2.zip");
    assert!(crate::library::intake::sanitize_book_name("Saga.cbr").is_err(), "RAR comics aren't supported");
    let _ = auth::COOKIE;
}

#[test]
fn check_upload_matches_early_refusals() {
    let env = Env::new();
    env.free_bytes.store(FREE_SPACE_RESERVE + 1024, Ordering::SeqCst);
    let folder = env.library_dir.to_str().unwrap();
    let query = |name: &str, size: u64| format!("/api/books/check?folder={folder}&name={name}&size={size}");
    assert_eq!(env.json("GET", &query("Book.epub", 512), b"").0, 200);
    assert_eq!(env.json("GET", &query("Notes.md", 512), b"").0, 200);
    assert_eq!(env.json("GET", &query("Essay.markdown", 512), b"").0, 200);
    assert_eq!(env.json("GET", &query("Book.epub", 2048), b"").0, 507);
    assert_eq!(env.json("GET", &query("Notes.md", 2048), b"").0, 507);
    assert_eq!(env.json("GET", &query("Huge.md", markdown::MAX_BYTES as u64 + 1), b"").0, 413);
    assert_eq!(env.json("GET", &query("Paper.pdf", 512), b"").0, 200);
    assert_eq!(env.json("GET", &query("Book.txt", 512), b"").0, 400);
    assert_eq!(env.json("GET", "/api/books/check?name=Book.epub", b"").0, 400);
    env.store.note_live_data_edit();
    let (status, body) = env.json("GET", &query("Book.epub", 512), b"");
    assert_eq!((status, body["restart"].clone()), (409, json!(true)));
}
