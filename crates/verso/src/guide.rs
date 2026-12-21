//! The user guide, read as a book from outside the library. It has a fixed
//! id ([`ID`]) rather than `store::book_id`, a hash of its file that would
//! change with every release and could match a user's own copy, and fixed
//! metadata, so opening it reads no file on the UI thread. Its reading state,
//! bookmarks and highlights live under that id like any book's, but it stays
//! out of Home and the opened order, statistics, the sleep cover and the
//! finished status: the position writer (`store/position.rs`), `Books`'
//! opening and return, and the reader's end of book check [`is`].
use std::path::PathBuf;

use crate::library::{Book, Cover, Metadata, Stamp};

/// The guide's book id. Library ids are hex hashes, so it can't clash.
pub const ID: &str = "user-guide";

/// Whether `id` is the guide's.
pub fn is(id: &str) -> bool {
    id == ID
}

/// Where the installed guide is: in the `app` component under the install
/// root, or the repository's own in the simulator and tests.
pub fn path() -> PathBuf {
    match &crate::platform::storage::paths().install_root {
        Some(root) => root.join("verso/guide/user-guide.md"),
        None => PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/user-guide.md")),
    }
}

/// The guide as a book to open: English, titled from `en.ftl`.
pub fn book() -> Book {
    Book {
        path: path(),
        id: ID.into(),
        annotation_id: ID.into(),
        legacy_id: ID.into(),
        fingerprint: String::new(),
        fingerprint_attempted: false,
        stamp: Stamp::default(),
        metadata: Metadata {
            title: crate::i18n::L10n::english().t("user-guide-title").into_owned(),
            language: "en".into(),
            ..Default::default()
        },
        error: None,
        cover: Cover::Pending,
        available: true,
        metadata_pending: false,
        drm_protected: false,
    }
}
