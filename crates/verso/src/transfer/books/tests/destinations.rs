//! Upload destinations: library folders only, new folders, and the default
//! folder.

use super::*;

#[test]
fn enforces_destinations_inside_library_folders_and_supports_new_folder() {
    let env = Env::new();
    let bytes = epub_bytes("Valid", "Author", &[]);
    // Outside library root.
    assert_eq!(env.upload(&env.outside_dir, "a.epub", &bytes).0, 403);
    // Traversal via `..`.
    let traversal = env.library_dir.join("../outside");
    assert_eq!(env.upload(&traversal, "a.epub", &bytes).0, 403);
    // Hidden folder and .sdr folder inside library root.
    let hidden = env.library_dir.join(".hidden");
    let sidecar = env.library_dir.join("Book.sdr");
    std::fs::create_dir(&hidden).unwrap();
    std::fs::create_dir(&sidecar).unwrap();
    assert_eq!(env.upload(&hidden, "a.epub", &bytes).0, 403);
    assert_eq!(env.upload(&sidecar, "a.epub", &bytes).0, 403);
    // The same folder on FAT, which drops the trailing dot.
    let alias = env.library_dir.join("Book.sdr.");
    std::fs::create_dir(&alias).unwrap();
    assert_eq!(env.upload(&alias, "a.epub", &bytes).0, 403);
    // Symlink inside library pointing outside.
    #[cfg(unix)]
    {
        let escape = env.library_dir.join("escape");
        std::os::unix::fs::symlink(&env.outside_dir, &escape).unwrap();
        assert_eq!(env.upload(&escape, "a.epub", &bytes).0, 403);
    }
    // Missing folder.
    assert_eq!(env.upload(&env.library_dir.join("Missing"), "a.epub", &bytes).0, 404);

    // New folder validates parent and name rules.
    let (status, _) = env.json(
        "POST",
        "/api/books/mkdir",
        serde_json::to_vec(&json!({ "parent": env.outside_dir, "name": "Nope" })).unwrap().as_slice(),
    );
    assert_eq!(status, 403);
    let (status, _) = env.json(
        "POST",
        "/api/books/mkdir",
        serde_json::to_vec(&json!({ "parent": env.library_dir, "name": ".secret" })).unwrap().as_slice(),
    );
    assert_eq!(status, 400);
    let (status, created) = env.json(
        "POST",
        "/api/books/mkdir",
        serde_json::to_vec(&json!({ "parent": env.library_dir, "name": "Literature" })).unwrap().as_slice(),
    );
    assert_eq!(status, 201);
    let lit = env.library_dir.join("Literature");
    assert_eq!(created["path"], lit.to_str().unwrap());
    assert_eq!(created["label"], "Literature");
    // Duplicate folder returns 409.
    let (status, _) = env.json(
        "POST",
        "/api/books/mkdir",
        serde_json::to_vec(&json!({ "parent": env.library_dir, "name": "Literature" })).unwrap().as_slice(),
    );
    assert_eq!(status, 409);

    // Uploading into the new folder works and enters it in the index.
    let (status, book) = env.upload(&lit, "Middlemarch.epub", &bytes);
    assert_eq!(status, 201);
    assert_eq!(book["folder"], lit.to_str().unwrap());
    assert_eq!(book["group"], "Literature");
}

/// On FAT storage `HIDDEN~1` is another spelling of `.hidden`, and
/// `canonicalize` keeps it. The test storage can't make them one folder, so
/// the listing leaves out names holding `~`, as FAT's listing would.
#[test]
fn destinations_must_be_spelled_as_their_folder_lists_them() {
    fn fat_listing(dir: &Path) -> io::Result<Vec<String>> {
        Ok(crate::library::intake::list_names(dir)?.into_iter().filter(|n| !n.contains('~')).collect())
    }
    let env = Env::new();
    let roots = [env.library_dir.clone()];
    std::fs::create_dir_all(env.library_dir.join("HIDDEN~1/data")).unwrap();
    std::fs::create_dir_all(env.library_dir.join("Novels/Old~1")).unwrap();
    for folder in ["HIDDEN~1", "HIDDEN~1/data", "Novels/Old~1"] {
        let path = env.library_dir.join(folder);
        let refused = crate::library::intake::validate_destination(path.to_str().unwrap(), &roots, fat_listing);
        assert!(matches!(refused, Err(crate::library::intake::Error::Destination(400, _))), "{folder}");
    }
    // A link spelled as listed still leads to the unlisted spelling.
    std::os::unix::fs::symlink(env.library_dir.join("HIDDEN~1"), env.library_dir.join("Shelf")).unwrap();
    let shelf = env.library_dir.join("Shelf");
    assert!(matches!(
        crate::library::intake::validate_destination(shelf.to_str().unwrap(), &roots, fat_listing),
        Err(crate::library::intake::Error::Destination(400, _))
    ));
    let novels = env.library_dir.join("Novels");
    assert_eq!(
        crate::library::intake::validate_destination(novels.to_str().unwrap(), &roots, fat_listing).unwrap(),
        novels
    );
}

#[test]
fn uploads_go_to_the_library_folder_with_the_most_books_by_default() {
    let env = Env::new();
    let roots = [env.outside_dir.join("missing"), env.outside_dir.clone(), env.library_dir.clone()];
    let default = || destination_folders(&env.worker.current(), &roots[1..]).0;
    assert_eq!(default(), Some(env.outside_dir.clone()), "the first one in an empty library");
    assert_eq!(
        destination_folders(&env.worker.current(), &[roots[0].clone(), roots[2].clone()]).0,
        Some(env.library_dir.clone())
    );
    // Books in subfolders count.
    let sub = env.library_dir.join("Novels");
    std::fs::create_dir(&sub).unwrap();
    assert_eq!(env.upload(&sub, "Anna.epub", &epub_bytes("Anna Karenina", "Leo Tolstoy", &[])).0, 201);
    assert_eq!(default(), Some(env.library_dir.clone()));
}
