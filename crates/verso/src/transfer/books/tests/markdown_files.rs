//! Markdown uploads: validation, metadata, clashes and download.

use super::*;

#[test]
fn markdown_upload_validation_metadata_clash_and_download() {
    let env = Env::new();
    let folder = encode(env.library_dir.to_str().unwrap());

    // Reject binary (NUL bytes) and invalid UTF-8 .md/.markdown uploads with 400.
    let (status, body) = env.upload(&env.library_dir, "binary.md", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    assert_eq!(status, 400, "{body}");
    assert!(!env.library_dir.join("binary.md").exists());
    assert!(!env.library_dir.join(".verso-upload.part").exists());

    let (status, body) = env.upload(&env.library_dir, "bad-utf8.markdown", b"hello \xff\xfe world");
    assert_eq!(status, 400, "{body}");
    assert!(!env.library_dir.join("bad-utf8.markdown").exists());
    assert!(!env.library_dir.join(".verso-upload.part").exists());

    // Invalid UTF-8 split past the first 64 KB chunk is still caught on validation and cleaned up.
    let mut late_bad = vec![b'a'; BUFFER + 16];
    late_bad[BUFFER + 8] = 0xff;
    let (status, body) = env.upload(&env.library_dir, "late-bad.md", &late_bad);
    assert_eq!(status, 400, "{body}");
    assert!(!env.library_dir.join("late-bad.md").exists());
    assert!(!env.library_dir.join(".verso-upload.part").exists());

    // Reject oversize Markdown on both check and PUT without creating a file.
    let oversize = crate::markdown::MAX_BYTES + 1;
    assert_eq!(env.json("GET", &format!("/api/books/check?folder={folder}&name=Big.md&size={oversize}"), b"").0, 413);
    let head = format!(
        "PUT /api/books?folder={folder}&name=Big.md HTTP/1.1\r\nHost: verso.local\r\nCookie: {}\r\nX-Verso-Request: 1\r\n",
        env.cookie
    );
    let (status, _, _) = env.raw(&format!("{head}Content-Length: {oversize}\r\nConnection: close\r\n\r\n"), b"");
    // Check response status directly via plan_upload via check_upload above; raw with mismatched body is closed cleanly.
    assert_eq!(status, 413);

    // Accept .md with frontmatter metadata extraction.
    let md_bytes = b"---\ntitle: Field Notes\nauthor: Ada Lovelace\nlang: en\n---\n\n# Ignored\n\nBody.\n";
    assert_eq!(
        env.json("GET", &format!("/api/books/check?folder={folder}&name=Notes.md&size={}", md_bytes.len()), b"").0,
        200
    );
    let (status, first) = env.upload(&env.library_dir, "Notes.md", md_bytes);
    assert_eq!(status, 201, "{first}");
    assert_eq!(first["title"], "Field Notes");
    assert_eq!(first["author"], "Ada Lovelace");
    assert_eq!(first["filename"], "Notes.md");

    // Clash rename preserves .md extension (Notes (2).md) and respects orphan sidecars.
    let second_bytes = b"# Second Heading\n\nSome prose.\n";
    let (status, second) = env.upload(&env.library_dir, "Notes.md", second_bytes);
    assert_eq!(status, 201, "{second}");
    assert_eq!(second["filename"], "Notes (2).md");
    assert_eq!(second["title"], "Second Heading");

    std::fs::create_dir(env.library_dir.join("Notes (3).sdr")).unwrap();
    let untitled_bytes = b"Plain prose without a heading.\n";
    let (status, fourth) = env.upload(&env.library_dir, "Notes.md", untitled_bytes);
    assert_eq!(status, 201, "{fourth}");
    assert_eq!(fourth["filename"], "Notes (4).md");
    assert_eq!(fourth["title"], "Notes (4)");

    // Accept .markdown with filename-stem title fallback and preserve extension on clash + download.
    let essay_bytes = b"Just prose in a .markdown file.\n";
    assert_eq!(
        env.json(
            "GET",
            &format!("/api/books/check?folder={folder}&name=Essay.markdown&size={}", essay_bytes.len()),
            b""
        )
        .0,
        200
    );
    let (status, essay1) = env.upload(&env.library_dir, "Essay.markdown", essay_bytes);
    assert_eq!(status, 201, "{essay1}");
    assert_eq!(essay1["title"], "Essay");
    assert_eq!(essay1["filename"], "Essay.markdown");

    let (status, essay2) = env.upload(&env.library_dir, "Essay.markdown", essay_bytes);
    assert_eq!(status, 201, "{essay2}");
    assert_eq!(essay2["filename"], "Essay (2).markdown");

    // Download preserves filename and exact bytes for .md and .markdown.
    let id_notes2 = second["id"].as_str().unwrap();
    let (status, resp_head, downloaded) = env.req("GET", &format!("/api/books/{id_notes2}"), b"");
    assert_eq!(status, 200);
    assert_eq!(downloaded, second_bytes);
    assert!(resp_head.contains("filename=\"Notes (2).md\""), "{resp_head}");

    let id_essay = essay1["id"].as_str().unwrap();
    let (status, resp_head, downloaded) = env.req("GET", &format!("/api/books/{id_essay}"), b"");
    assert_eq!(status, 200);
    assert_eq!(downloaded, essay_bytes);
    assert!(resp_head.contains("filename=\"Essay.markdown\""), "{resp_head}");
}
