//! Supported book file formats and extension matching.
//!
//! A zipped FB2 is named `.fb2.zip`, a two-part extension that
//! `Path::extension` reads as `zip`, so formats match on the lowercased file
//! name and [`split_name`] keeps the whole extension when a name is split.
//!
//! Store books (the device store's own downloads; see [`is_store_book`]) are
//! extensionless files directly inside their folder, and are EPUBs by their
//! place, not their name.
//!
//! [`TextFiles`] is the rule for which `.txt` files are books, so READMEs,
//! licences and notes stay out of the library.

use std::path::Path;

/// A book format Verso can index, inspect, and open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BookFormat {
    Epub,
    Markdown,
    Pdf,
    /// A ZIP (`.cbz`) or TAR (`.cbt`) archive of page images, opened by MuPDF.
    Comic,
    /// FictionBook: `.fb2`, or zipped as `.fbz` or `.fb2.zip`.
    Fb2,
    /// Plain text (`.txt`).
    Text,
}

/// Extensions and their formats, longest first so `fb2.zip` wins over a bare
/// `zip` (which is never a book).
const EXTENSIONS: [(&str, BookFormat); 10] = [
    ("fb2.zip", BookFormat::Fb2),
    ("markdown", BookFormat::Markdown),
    ("epub", BookFormat::Epub),
    ("md", BookFormat::Markdown),
    ("pdf", BookFormat::Pdf),
    ("cbz", BookFormat::Comic),
    ("cbt", BookFormat::Comic),
    ("fb2", BookFormat::Fb2),
    ("fbz", BookFormat::Fb2),
    ("txt", BookFormat::Text),
];

/// The book extension `name` ends with (in its own spelling, without the
/// dot) and its format. The stem before it must not be empty.
fn matched(name: &str) -> Option<(&str, BookFormat)> {
    EXTENSIONS.iter().find_map(|&(ext, format)| {
        let at = name.len().checked_sub(ext.len() + 1)?;
        let (stem, tail) = (name.get(..at)?, name.get(at..)?);
        (!stem.is_empty() && tail.starts_with('.') && tail[1..].eq_ignore_ascii_case(ext)).then(|| (&tail[1..], format))
    })
}

/// Whether `path` is a store book under `store_dir`: a direct child file of
/// the folder (not below a subfolder), with a name that is neither empty nor
/// a dotfile and has no `.` at all. The device store's downloads (Kobo's
/// `.kobo/kepub`) are named like this and are EPUBs.
pub fn is_store_book_in(path: &Path, store_dir: &Path) -> bool {
    path.parent() == Some(store_dir)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| !name.is_empty() && !name.starts_with('.') && !name.contains('.'))
}

/// Whether `path` is one of the device's store books, directly inside its
/// store folder ([`crate::platform::storage::store_books`]).
pub fn is_store_book(path: &Path) -> bool {
    crate::platform::storage::store_books().is_some_and(|dir| is_store_book_in(path, &dir))
}

/// Splits a file name into stem and extension, keeping a book's two-part
/// extension whole: `Book.fb2.zip` gives (`Book`, `fb2.zip`). Other names
/// split like `Path::file_stem` and `Path::extension`.
pub fn split_name(name: &str) -> (&str, Option<&str>) {
    if let Some((ext, _)) = matched(name) {
        return (&name[..name.len() - ext.len() - 1], Some(ext));
    }
    match name.rfind('.') {
        Some(at) if at > 0 => (&name[..at], Some(&name[at + 1..])),
        _ => (name, None),
    }
}

impl BookFormat {
    /// Classifies `path` by its file name's extension (case-insensitive). A
    /// store book (see [`is_store_book`]) is an EPUB: its name has no
    /// extension at all.
    pub fn from_path(path: &Path) -> Option<Self> {
        // A known extension first: a store book's name has none, and this
        // keeps the store folder's lookup off the common path.
        match matched(path.file_name()?.to_str()?) {
            Some((_, format)) => Some(format),
            None => is_store_book(path).then_some(Self::Epub),
        }
    }

    /// True if `path` has a supported book extension.
    pub fn is_book(path: &Path) -> bool {
        Self::from_path(path).is_some()
    }

    /// Canonical lowercase extension (without leading dot).
    pub fn extension(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Markdown => "md",
            Self::Pdf => "pdf",
            Self::Comic => "cbz",
            Self::Fb2 => "fb2",
            Self::Text => "txt",
        }
    }

    /// The format's name in capitals, as catalogues and Details show it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Epub => "EPUB",
            Self::Markdown => "MD",
            Self::Pdf => "PDF",
            Self::Comic => "CBZ",
            Self::Fb2 => "FB2",
            Self::Text => "TXT",
        }
    }

    /// The name of the format of the book at `path`, a comic by its own
    /// extension (CBZ or CBT). A store book is an EPUB by its place.
    pub fn label(path: &Path) -> Option<&'static str> {
        let Some((ext, format)) = matched(path.file_name()?.to_str()?) else {
            return is_store_book(path).then(|| Self::Epub.name());
        };
        Some(if format == Self::Comic && ext.eq_ignore_ascii_case("cbt") { "CBT" } else { format.name() })
    }

    /// All recognized extensions (lowercase, without leading dot).
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL_EXTENSIONS: [&'static str; 10] =
        ["epub", "md", "markdown", "pdf", "cbz", "cbt", "fb2", "fbz", "fb2.zip", "txt"];

    /// Whether the library lists the file at `path`: every book format, a
    /// text file only when `text` does. `size` is asked for text files only;
    /// `None` (unknown) leaves the size check to whoever reads it later.
    pub fn listed(path: &Path, text: &TextFiles, size: impl FnOnce() -> Option<u64>) -> bool {
        match Self::from_path(path) {
            Some(Self::Text) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                text.names(&name) && size().is_none_or(|size| text.size(size))
            }
            Some(_) => true,
            None => false,
        }
    }
}

/// Stems of text files that are never books, alone or followed by `-`, `_`,
/// `.` or a space (`LICENSE-OFL`, `readme_ru`), in any case. `My Clippings` is
/// the Kindle's own highlights file in `documents`.
const IGNORED_STEMS: [&str; 11] = [
    "readme",
    "license",
    "licence",
    "copying",
    "changelog",
    "changes",
    "notice",
    "authors",
    "install",
    "ofl",
    "my clippings",
];

/// Which `.txt` files are books (Settings → Library → Text files): text
/// files are on, the file is at least the minimum size, and its stem isn't
/// an [`IGNORED_STEMS`] name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFiles {
    pub show: bool,
    /// In KB of 1024 bytes; 0 lists every size.
    pub min_kb: u32,
}
impl TextFiles {
    pub const DEFAULT_MIN_KB: u32 = 50;
    pub const MAX_MIN_KB: u32 = 100_000;

    /// The switch and the name, for a text file's name (`notes.txt`).
    pub fn names(&self, name: &str) -> bool {
        let stem = split_name(name).0;
        self.show
            && !IGNORED_STEMS.iter().any(|ignored| {
                stem.get(..ignored.len()).is_some_and(|start| start.eq_ignore_ascii_case(ignored))
                    && stem[ignored.len()..].chars().next().is_none_or(|c| matches!(c, '-' | '_' | '.' | ' '))
            })
    }
    /// The size, in bytes.
    pub fn size(&self, size: u64) -> bool {
        size >= u64::from(self.min_kb) * 1024
    }
}
impl Default for TextFiles {
    fn default() -> Self {
        Self { show: true, min_kb: Self::DEFAULT_MIN_KB }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_files_rule() {
        let on = TextFiles::default();
        let any = TextFiles { min_kb: 0, ..on };
        let off = TextFiles { show: false, ..on };
        let kb = 1024;
        for (rule, name, size, listed) in [
            (on, "novel.txt", 50 * kb, true),
            (on, "novel.txt", 50 * kb - 1, false),
            (on, "Novel.TXT", 900 * kb, true),
            (any, "tiny.txt", 0, true),
            (off, "novel.txt", 900 * kb, false),
            (off, "novel.txt", 0, false),
            // Ignored names, alone or with a suffix, in any case.
            (any, "README.txt", 900 * kb, false),
            (any, "readme_ru.txt", 900 * kb, false),
            (any, "LICENSE-OFL.txt", 900 * kb, false),
            (any, "Licence.txt", 900 * kb, false),
            (any, "copying.lib.txt", 900 * kb, false),
            (any, "ChangeLog 2024.txt", 900 * kb, false),
            (any, "changes.txt", 900 * kb, false),
            (any, "NOTICE.txt", 900 * kb, false),
            (any, "authors.txt", 900 * kb, false),
            (any, "INSTALL.txt", 900 * kb, false),
            (any, "OFL.txt", 900 * kb, false),
            (any, "My Clippings.txt", 900 * kb, false),
            (any, "my clippings-old.txt", 900 * kb, false),
            // A name that only starts with one is a book.
            (any, "Readmes of Old.txt", 900 * kb, true),
            (any, "Authorship.txt", 900 * kb, true),
            (any, "The Notice.txt", 900 * kb, true),
            (any, "My Clippingsworth.txt", 900 * kb, true),
        ] {
            assert_eq!(BookFormat::listed(Path::new(name), &rule, || Some(size)), listed, "{name} {size} {rule:?}");
        }
        // Other formats ignore the rule; an unknown size leaves only the name.
        assert!(BookFormat::listed(Path::new("README.epub"), &off, || unreachable!()));
        assert!(!BookFormat::listed(Path::new("notes.docx"), &on, || unreachable!()));
        assert!(BookFormat::listed(Path::new("novel.txt"), &on, || None));
        assert!(!BookFormat::listed(Path::new("readme.txt"), &on, || None));
    }

    #[test]
    fn classifies_supported_extensions_case_insensitively() {
        for (path, expected) in [
            ("book.epub", Some(BookFormat::Epub)),
            ("Book.EPUB", Some(BookFormat::Epub)),
            ("notes.md", Some(BookFormat::Markdown)),
            ("README.MD", Some(BookFormat::Markdown)),
            ("essay.markdown", Some(BookFormat::Markdown)),
            ("Essay.MarkDown", Some(BookFormat::Markdown)),
            ("paper.pdf", Some(BookFormat::Pdf)),
            ("Scan.PDF", Some(BookFormat::Pdf)),
            ("saga.cbz", Some(BookFormat::Comic)),
            ("Saga.CBT", Some(BookFormat::Comic)),
            ("tale.fb2", Some(BookFormat::Fb2)),
            ("Tale.FBZ", Some(BookFormat::Fb2)),
            ("tale.fb2.zip", Some(BookFormat::Fb2)),
            ("Tale.Fb2.ZIP", Some(BookFormat::Fb2)),
            ("notes.txt", Some(BookFormat::Text)),
            ("NOTES.TXT", Some(BookFormat::Text)),
            ("archive.zip", None),
            ("fb2.zip", None),
            (".txt", None),
            ("saga.cbr", None),
            ("pdf.epub", Some(BookFormat::Epub)),
            ("no_extension", None),
            ("dir.epub/readme", None),
        ] {
            let path = Path::new(path);
            assert_eq!(BookFormat::from_path(path), expected, "{}", path.display());
            assert_eq!(BookFormat::is_book(path), expected.is_some());
        }
        for (name, split) in [
            ("Book.fb2.zip", ("Book", Some("fb2.zip"))),
            ("Book (2).FB2.Zip", ("Book (2)", Some("FB2.Zip"))),
            ("a.b.epub", ("a.b", Some("epub"))),
            ("archive.zip", ("archive", Some("zip"))),
            ("fb2.zip", ("fb2", Some("zip"))),
            (".hidden", (".hidden", None)),
            ("plain", ("plain", None)),
        ] {
            assert_eq!(split_name(name), split, "{name}");
        }
        for (name, label) in [
            ("book.epub", Some("EPUB")),
            ("saga.cbz", Some("CBZ")),
            ("Saga.CBT", Some("CBT")),
            ("Tale.fb2.zip", Some("FB2")),
            ("essay.markdown", Some("MD")),
            ("archive.zip", None),
        ] {
            assert_eq!(BookFormat::label(Path::new(name)), label, "{name}");
        }
        assert_eq!(BookFormat::Epub.extension(), "epub");
        assert_eq!(BookFormat::Markdown.extension(), "md");
        assert_eq!(BookFormat::Pdf.extension(), "pdf");
        assert_eq!(BookFormat::Comic.extension(), "cbz");
        assert_eq!(BookFormat::Fb2.extension(), "fb2");
        assert_eq!(BookFormat::Text.extension(), "txt");
        assert_eq!(
            BookFormat::ALL_EXTENSIONS,
            ["epub", "md", "markdown", "pdf", "cbz", "cbt", "fb2", "fbz", "fb2.zip", "txt"]
        );
        let mut listed: Vec<_> = EXTENSIONS.iter().map(|(e, _)| *e).collect();
        listed.sort();
        let mut all = BookFormat::ALL_EXTENSIONS.to_vec();
        all.sort();
        assert_eq!(listed, all);
    }

    #[test]
    fn store_books_are_epubs_by_their_place() {
        let store = Path::new("/mnt/onboard/.kobo/kepub");
        for (path, store_book) in [
            ("/mnt/onboard/.kobo/kepub/2edaaf40-6f9e-4f2e", true),
            ("/mnt/onboard/.kobo/kepub/.part", false),
            ("/mnt/onboard/.kobo/kepub/sub/book", false),
            ("/mnt/onboard/.kobo/kepub/book.epub", false),
            ("/mnt/onboard/.kobo/kepub/book.zip", false),
            ("/mnt/onboard/books/2edaaf40-6f9e-4f2e", false),
            ("/mnt/onboard/.kobo/kepub", false),
        ] {
            assert_eq!(is_store_book_in(Path::new(path), store), store_book, "{path}");
        }
        let _store = crate::platform::storage::override_store_books(store);
        let book = Path::new("/mnt/onboard/.kobo/kepub/2edaaf40-6f9e-4f2e");
        assert_eq!(BookFormat::from_path(book), Some(BookFormat::Epub));
        assert_eq!(BookFormat::label(book), Some("EPUB"));
        // Only the store folder's own direct children are store books.
        assert_eq!(BookFormat::from_path(Path::new("/mnt/onboard/.kobo/kepub/sub/book")), None);
        assert_eq!(BookFormat::from_path(Path::new("/mnt/onboard/.kobo/kepub/book.zip")), None);
        assert_eq!(BookFormat::label(Path::new("/mnt/onboard/.kobo/kepub/.part")), None);
        assert_eq!(BookFormat::from_path(Path::new("/mnt/onboard/books/plain")), None);
    }
}
