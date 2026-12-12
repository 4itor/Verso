//! The catalogue feed model both OPDS parsers fill: a feed is a title,
//! page links, an optional search template and a list of entries, each a
//! navigation section or a book with its acquisitions. Local names and
//! caps live here so the Atom parser and the later OPDS 2 parser cut
//! fields the same way.
use super::opensearch::Template;
use crate::library::format::BookFormat;

/// How an acquisition link may be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Open access: the book can be downloaded.
    Free,
    /// A sample: downloadable, and labelled as a sample in the sheet.
    Sample,
    /// Buy, borrow, subscribe, or a link Verso cannot fulfil (an Adobe
    /// `.acsm` file): shown as "Not available in Verso".
    Other,
}

/// One downloadable (or once-downloadable) file of a book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Acquisition {
    /// Absolute URL of the file.
    pub href: String,
    /// The format Verso reads it as, from its MIME type (the href's
    /// extension for an `octet-stream` or missing type). `None` for a
    /// format Verso does not read (MOBI, AZW3, XHTML, …); intake's sniff
    /// has the last word on the downloaded bytes either way.
    pub format: Option<BookFormat>,
    /// The server's stated size, when it gives one.
    pub length: Option<u64>,
    pub access: Access,
    /// The link's `title` ("EPUB", "Recommended compatible epub", …).
    pub title: Option<String>,
}

impl Acquisition {
    /// Whether the book sheet offers this file for download: a format
    /// Verso reads, freely or as a sample.
    pub fn downloadable(&self) -> bool {
        self.format.is_some() && self.access != Access::Other
    }
}

/// What an entry leads to: another feed, or a book's files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Navigation { href: String },
    Publication { acquisitions: Vec<Acquisition> },
}

/// One row of a feed. `summary` is HTML (the parsers turn `text` and
/// `html` summaries into HTML and serialise `xhtml` back to HTML, for
/// `dictionary::html_blocks`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub summary: Option<String>,
    /// The series name, when the server states it as its own element.
    /// Calibre and calibre-web state it only inside their XHTML
    /// summary; the structured field is filled when a server (or the
    /// OPDS 2 parser) gives it directly.
    pub series: Option<String>,
    pub language: Option<String>,
    /// Absolute cover and thumbnail URLs (thumbnail preferred when
    /// fetching a cover).
    pub cover: Option<String>,
    pub thumbnail: Option<String>,
    pub kind: EntryKind,
}

impl Entry {
    /// The section's feed URL, for a navigation entry.
    pub fn navigation_href(&self) -> Option<&str> {
        match &self.kind {
            EntryKind::Navigation { href } => Some(href),
            EntryKind::Publication { .. } => None,
        }
    }

    /// The book's files; empty for a navigation entry.
    pub fn acquisitions(&self) -> &[Acquisition] {
        match &self.kind {
            EntryKind::Navigation { .. } => &[],
            EntryKind::Publication { acquisitions } => acquisitions,
        }
    }
}

/// How to search this catalogue: an Atom template used directly, or an
/// OpenSearch description still to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    Template(Template),
    Description(String),
}

/// One parsed feed page.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Feed {
    pub title: String,
    pub entries: Vec<Entry>,
    pub next: Option<String>,
    pub previous: Option<String>,
    pub up: Option<String>,
    pub start: Option<String>,
    pub search: Option<Search>,
    /// The OpenSearch paging numbers, when the feed gives them.
    pub total: Option<u64>,
    pub per_page: Option<u64>,
    pub start_index: Option<u64>,
    /// The feed had more than [`ENTRY_LIMIT`] entries; the rest was cut
    /// (with this note), not an error.
    pub truncated: bool,
}

/// The most entries one feed carries into the model.
pub const ENTRY_LIMIT: usize = 500;
/// The most bytes of a title, an author name or a series name.
pub const FIELD_LIMIT: usize = 512;
/// The most bytes of a summary, as HTML.
pub const SUMMARY_LIMIT: usize = 64 * 1024;

/// Cuts `text` to at most `limit` bytes, at a character boundary.
pub(crate) fn cap_bytes(text: &str, limit: usize) -> &str {
    &text[..text.floor_char_boundary(limit)]
}

/// Collapses runs of whitespace into single spaces, trims the ends and
/// caps the result (see [`library::squash`], which has no byte cap).
pub(crate) fn cap_field(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.len() >= limit {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() > limit {
            let cut = out.floor_char_boundary(limit);
            out.truncate(cut);
            break;
        }
    }
    out
}

/// The book format a MIME type denotes, ignoring parameters and case.
/// A kepub type counts as EPUB here; the parser demotes it again when
/// the same book also offers a plain EPUB.
pub(crate) fn format_for_mime(mime: &str) -> Option<BookFormat> {
    let mime = mime.split(';').next().unwrap_or_default().trim();
    let format = match mime.to_ascii_lowercase().as_str() {
        "application/epub+zip" | "application/kepub+zip" => BookFormat::Epub,
        "application/pdf" => BookFormat::Pdf,
        "application/x-cbz" | "application/vnd.comicbook+zip" | "application/x-cbt" => BookFormat::Comic,
        "text/fb2+xml" | "application/x-fictionbook+xml" => BookFormat::Fb2,
        "text/plain" => BookFormat::Text,
        "text/markdown" | "text/x-markdown" => BookFormat::Markdown,
        _ => return None,
    };
    Some(format)
}

/// Whether `mime` is a kepub type (see [`format_for_mime`]).
pub(crate) fn is_kepub_mime(mime: &str) -> bool {
    mime.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/kepub+zip")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_types_map_in_one_table() {
        for (mime, expected) in [
            ("application/epub+zip", Some(BookFormat::Epub)),
            ("application/kepub+zip", Some(BookFormat::Epub)),
            ("Application/EPUB+ZIP; charset=utf-8", Some(BookFormat::Epub)),
            (" application/pdf ", Some(BookFormat::Pdf)),
            ("application/x-cbz", Some(BookFormat::Comic)),
            ("application/vnd.comicbook+zip", Some(BookFormat::Comic)),
            ("application/x-cbt", Some(BookFormat::Comic)),
            ("text/fb2+xml", Some(BookFormat::Fb2)),
            ("application/x-fictionbook+xml", Some(BookFormat::Fb2)),
            ("text/plain", Some(BookFormat::Text)),
            ("text/markdown", Some(BookFormat::Markdown)),
            ("text/x-markdown", Some(BookFormat::Markdown)),
            // Formats Verso does not read, and the undecided ones.
            ("application/x-mobipocket-ebook", None),
            ("application/xhtml+xml", None),
            ("application/vnd.adobe.acsm+xml", None),
            ("application/octet-stream", None),
            ("", None),
            ("image/jpeg", None),
        ] {
            assert_eq!(format_for_mime(mime), expected, "{mime}");
        }
        assert!(is_kepub_mime("application/kepub+zip"));
        assert!(is_kepub_mime("Application/Kepub+Zip; charset=x"));
        assert!(!is_kepub_mime("application/epub+zip"));
    }

    #[test]
    fn caps_cut_at_character_boundaries() {
        // 300 two-byte characters: 512 bytes holds 256 of them exactly.
        let title = "é".repeat(300);
        let capped = cap_field(&title, FIELD_LIMIT);
        assert_eq!(capped.len(), FIELD_LIMIT);
        assert!(capped.is_char_boundary(capped.len()));
        // Spaces count against the cap, and the cut never splits a word
        // mid-character.
        let words = cap_field("a éééé b", 4);
        assert!(words.len() <= 4 && "a éééé b".starts_with(&words));
        assert_eq!(cap_bytes("héllo", 2), "h");
        assert_eq!(cap_bytes("héllo", 3), "hé");
    }

    #[test]
    fn downloadable_needs_a_readable_free_or_sample_file() {
        let acquisition =
            |format, access| Acquisition { href: "http://x/b".to_owned(), format, length: None, access, title: None };
        assert!(acquisition(Some(BookFormat::Epub), Access::Free).downloadable());
        assert!(acquisition(Some(BookFormat::Epub), Access::Sample).downloadable());
        assert!(!acquisition(Some(BookFormat::Epub), Access::Other).downloadable());
        assert!(!acquisition(None, Access::Free).downloadable());
    }
}
