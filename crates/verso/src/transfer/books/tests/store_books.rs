//! Store books on the Books tab: their own group, read-only rows, no upload
//! destination, and `.epub` downloads.

use super::*;

#[test]
fn store_books_group_read_only_and_download_as_epub() {
    let store_root = tempfile::tempdir().unwrap();
    let kepub = store_root.path().join(".kobo/kepub");
    std::fs::create_dir_all(&kepub).unwrap();
    let path = kepub.join("2edaaf40-6f9e-4f2e");
    std::fs::write(&path, fixture_bytes("library3.epub")).unwrap();
    // The worker takes the store folder from where it's built, as on a Kobo.
    let _kobo = crate::platform::storage::override_store_books(&kepub);
    let env = Env::new();

    let started = Instant::now();
    let book = loop {
        if let Some(book) = env.worker.current().books.iter().find(|b| b.path == path && b.available).cloned() {
            break book;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the store book was not scanned");
        std::thread::sleep(Duration::from_millis(10));
    };

    // The store folder is its own section, not the hidden path it lives at.
    let label = group_label(&kepub, &[store_root.path().to_path_buf()], env.store.l10n());
    assert_eq!(label, ("Store books".to_owned(), false));

    // Its rows are read-only; ordinary rows are not.
    let filename = path.file_name().unwrap().to_string_lossy();
    let json = book_json(&book, &kepub, (&label.0, label.1), &filename, None, 0);
    assert_eq!(json["read_only"], json!(true));
    assert_eq!(json["group"], json!("Store books"));
    let mut regular = book.clone();
    regular.path = env.library_dir.join("Regular.epub");
    let json = book_json(&regular, &env.library_dir, ("Loose books", true), "Regular.epub", None, 0);
    assert_eq!(json["read_only"], json!(false));

    // The store folder is never offered as an upload destination (it is in
    // the tree, so the exclusion below is not vacuous).
    let tree = Collections::from_index(&env.worker.current(), std::slice::from_ref(&env.library_dir));
    assert!(tree.folders.contains_key(&kepub), "the store folder is in the tree");
    let (default, folders) = destination_folders(&env.worker.current(), std::slice::from_ref(&env.library_dir));
    assert_eq!(default, Some(env.library_dir.clone()));
    assert!(!folders.iter().any(|(p, _)| p.starts_with(&kepub)), "{folders:?}");

    // The download is named as the EPUB the extensionless file is, and the
    // web app refuses to delete it.
    let books = Books::new(env.store.clone(), env.worker.clone(), env.activity.clone());
    let response = books.download(&book.id);
    assert_eq!(response.status, 200);
    let disposition = response.headers.iter().find(|(name, _)| *name == "Content-Disposition").unwrap().1.clone();
    assert!(disposition.contains("2edaaf40-6f9e-4f2e.epub"), "{disposition}");
    assert_eq!(books.delete(&book.id).status, 403);
    assert!(path.exists());
    assert!(env.worker.current().books.iter().any(|b| b.id == book.id), "the book stays listed");
}
