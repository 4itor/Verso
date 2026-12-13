//! The catalogue feed model both OPDS parsers fill: a feed is a title,
//! page links, an optional search template and a list of entries, each a
//! navigation section or a book with its acquisitions. Local names and
//! caps live here so the Atom parser and the OPDS 2 parser cut
//! fields the same way.
use super::opensearch::Template;
use crate::library::format::BookFormat;
use std::path::Path;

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

    /// The identity downloads are recorded under (`Key::entry`): the
    /// server's `id` when it gives one, else a stable fallback derived
    /// from the entry's own link — its first acquisition's href, or a
    /// section's href — so two books a server leaves id-less never
    /// share one record (and one book's *Open* never opens another).
    /// The same href on another page or in another session derives the
    /// same fallback, which is what makes the record findable again.
    ///
    /// Either way the result passes through [`stored_record_key`]: a
    /// key past 256 bytes is compacted to its reserved-prefix SHA-256
    /// here, at the one place every lookup derives its key, so a long
    /// id's record reloads under the same key it was recorded under
    /// (and 2,000 such records stay far under the records file's
    /// 4 MiB read cap). An already-hashed key is never hashed again.
    pub fn record_id(&self) -> String {
        let raw = if !self.id.is_empty() {
            self.id.clone()
        } else {
            let link = match &self.kind {
                EntryKind::Navigation { href } => Some(href.as_str()),
                EntryKind::Publication { acquisitions } => {
                    acquisitions.first().map(|a| a.href.as_str()).or(self.cover.as_deref())
                }
            };
            match link {
                Some(href) if !href.is_empty() => format!("{FALLBACK_PREFIX}{href}"),
                _ => String::new(),
            }
        };
        stored_record_key(&raw)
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

/// The prefix of the derived record id for an entry a server leaves
/// id-less (see [`Entry::record_id`]). Reserved like the hash prefix
/// below (a different one): a server id starting with it is not
/// expected, and the record-key space treats the prefix as opaque
/// either way.
pub(crate) const FALLBACK_PREFIX: &str = "href:";

/// On disk (and in every lookup), a record key longer than this is
/// stored compacted (see [`stored_record_key`]): the worst case is
/// then 2,000 records of a stored key (~77 bytes) plus their book ids
/// and JSON punctuation — well under the records file's 4 MiB read
/// cap however long the server's ids are, so a write can never
/// overflow it and lose every record to the next load's set-aside.
pub(crate) const STORED_KEY_LIMIT: usize = 256;
/// The reserved prefix of a compacted record key: the prefix plus the
/// lowercase hex SHA-256 of the full key's bytes. A raw server id
/// starting with it is not expected; such a raw id is itself hashed
/// (double-prefixed), never mistaken for an already-hashed key, and
/// an already-hashed key is never hashed again.
pub(crate) const HASHED_KEY_PREFIX: &str = "sha256:";

/// The compacted form of a raw record key: itself, unless it is
/// longer than [`STORED_KEY_LIMIT`] and not already a hashed key
/// (prefix + 64 lowercase hex digits), when it becomes
/// [`HASHED_KEY_PREFIX`] plus the lowercase hex SHA-256 of its
/// bytes. Idempotent — compacting a compacted key returns it — so
/// keys read back from disk, normalized once at load, and keys
/// derived by [`Entry::record_id`] agree without double hashing. A
/// raw id that merely starts with the prefix (a server id, or a
/// crafted look-alike) is hashed like any other long key, so it can
/// never collide with the hashed form of a different key. No new
/// dependency: `sha2` is already intake's, used for fingerprints.
pub(crate) fn stored_record_key(raw: &str) -> String {
    if raw.len() <= STORED_KEY_LIMIT || is_hashed_key(raw) {
        return raw.to_owned();
    }
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(raw.as_bytes());
    let mut out = String::with_capacity(HASHED_KEY_PREFIX.len() + digest.len() * 2);
    out.push_str(HASHED_KEY_PREFIX);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Whether `key` already is a compacted key: the reserved prefix
/// plus exactly 64 lowercase hex digits (a SHA-256). Anything else
/// starting with the prefix is a raw id, to be hashed like any
/// other long key.
fn is_hashed_key(key: &str) -> bool {
    let Some(hex) = key.strip_prefix(HASHED_KEY_PREFIX) else { return false };
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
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

/// The format a href's extension denotes, for an `octet-stream` or
/// missing type. The query and fragment don't count; `book.new.epub`
/// is EPUB, `book.epub` covered server-side stays the server's word.
pub(crate) fn format_from_href(href: &str) -> Option<BookFormat> {
    let path = href.split(['?', '#']).next().unwrap_or(href);
    let name = path.rsplit('/').next().unwrap_or(path);
    // Percent-decode with the real decoder: an encoded dot (`%2E`) is
    // still an extension separator, and decoding byte-wise would
    // mangle anything non-ASCII on the way through.
    let decoded = percent_encoding::percent_decode_str(name).decode_utf8_lossy();
    BookFormat::from_path(Path::new(&*decoded))
}

/// The format and access an acquisition link's outer type decides,
/// shared by both parsers: `mime` is the outer type alone (an Atom
/// link's `type`, an OPDS 2 link's `type` when it names a MIME or
/// else its first `indirectAcquisition` entry's), `has_indirect`
/// whether an `indirectAcquisition` wraps the link, and `access`
/// what the kind terms named. MIME parameters never change the
/// format. A missing or `octet-stream` outer type lets the href's
/// extension decide the format; any other outer type decides it
/// alone, so an explicit non-book outer type (`.acsm`) is never
/// given a book's format from an inner type or the href. Under an
/// `indirectAcquisition` an explicit outer type that is
/// `octet-stream` or no readable format is rejected outright
/// (`Access::Other`, never downloadable whatever the inner types
/// are); a missing outer type is not rejected, and an unwrapped
/// explicit type keeps `access` (a non-book format still makes it
/// undownloadable). The inner types themselves are never consulted.
pub(crate) fn acquisition_outer(
    mime: &str,
    href: &str,
    has_indirect: bool,
    access: Access,
) -> (Option<BookFormat>, Access) {
    let mime = mime.split(';').next().unwrap_or_default().trim();
    let octet_stream = mime.eq_ignore_ascii_case("application/octet-stream");
    let format = if mime.is_empty() || octet_stream { format_from_href(href) } else { format_for_mime(mime) };
    let rejected = has_indirect && !mime.is_empty() && (octet_stream || format.is_none());
    (format, if rejected { Access::Other } else { access })
}

/// One entry's acquisitions while a parser collects them: kepub
/// demotion and its URL-retention refund, shared by both parsers so
/// a plain EPUB displaces kepubs seen before it and a kepub after a
/// plain EPUB is dropped. `retained` is the walker's retained-URL
/// counter: [`Self::push`] refunds the hrefs it demotes away, and
/// returns whether it kept the candidate, so the caller charges
/// only kept hrefs.
#[derive(Default)]
pub(crate) struct AcquisitionList {
    items: Vec<Acquisition>,
    has_plain_epub: bool,
}

impl AcquisitionList {
    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Collects `candidate`, demoting kepubs as above. `kepub` is
    /// whether the candidate's outer type is a kepub type.
    pub(crate) fn push(&mut self, candidate: Acquisition, kepub: bool, retained: &mut usize) -> bool {
        if candidate.format == Some(BookFormat::Epub) {
            if kepub && self.has_plain_epub {
                return false;
            }
            if !kepub && !self.has_plain_epub {
                // Until the first plain EPUB, all EPUBs collected are kepubs.
                self.has_plain_epub = true;
                self.items.retain(|a| {
                    if a.format == Some(BookFormat::Epub) {
                        *retained -= a.href.len();
                        return false;
                    }
                    true
                });
            }
        }
        self.items.push(candidate);
        true
    }

    pub(crate) fn into_vec(self) -> Vec<Acquisition> {
        self.items
    }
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
    fn a_missing_id_derives_a_stable_fallback_from_the_link() {
        let book = |id: &str, href: &str| Entry {
            id: id.to_owned(),
            title: "T".into(),
            authors: vec![],
            summary: None,
            series: None,
            language: None,
            cover: None,
            thumbnail: None,
            kind: EntryKind::Publication {
                acquisitions: vec![Acquisition {
                    href: href.to_owned(),
                    format: Some(BookFormat::Epub),
                    length: None,
                    access: Access::Free,
                    title: None,
                }],
            },
        };
        // A server id stands as it is.
        assert_eq!(book("urn:1", "http://h/a.epub").record_id(), "urn:1");
        // Id-less books derive from their own acquisition link: two
        // different books never share a record, and the same book
        // derives the same fallback on another page or session.
        let first = book("", "http://h/a.epub");
        let second = book("", "http://h/b.epub");
        assert_eq!(first.record_id(), "href:http://h/a.epub");
        assert_eq!(second.record_id(), "href:http://h/b.epub");
        assert_ne!(first.record_id(), second.record_id());
        assert_eq!(first.record_id(), first.record_id());
        // A long server id (or a long derived fallback) is compacted
        // at derivation, so every lookup and the records file agree
        // on the same short key — and the raw id is never the key.
        let long_id = "x".repeat(300);
        let long_book = book(&long_id, "http://h/a.epub");
        assert_eq!(long_book.record_id(), stored_record_key(&long_id));
        assert_eq!(long_book.record_id().len(), HASHED_KEY_PREFIX.len() + 64);
        assert_ne!(long_book.record_id(), long_id);
        // Compacting a compacted key is a no-op (no double hash), and
        // a raw id starting with the reserved prefix is hashed like
        // any other long key, never kept as if already hashed.
        let hashed = long_book.record_id();
        assert_eq!(stored_record_key(&hashed), hashed);
        let prefixed = format!("{HASHED_KEY_PREFIX}{}", "q".repeat(300));
        assert_ne!(stored_record_key(&prefixed), prefixed);
        assert_eq!(stored_record_key(&stored_record_key(&prefixed)), stored_record_key(&prefixed));
        // Short keys are untouched.
        assert_eq!(stored_record_key("urn:1"), "urn:1");
        assert_eq!(stored_record_key(""), "");
        // A section derives from its href; a publication with no file
        // and no cover has no link to derive from (empty, as before).
        let section = Entry {
            id: String::new(),
            title: "S".into(),
            authors: vec![],
            summary: None,
            series: None,
            language: None,
            cover: None,
            thumbnail: None,
            kind: EntryKind::Navigation { href: "http://h/section".into() },
        };
        assert_eq!(section.record_id(), "href:http://h/section");
        let bare = Entry { kind: EntryKind::Publication { acquisitions: vec![] }, ..book("", "") };
        assert_eq!(bare.record_id(), "");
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

    #[test]
    fn acquisition_list_demotes_kepubs_and_refunds_their_urls() {
        let acq = |href: &str, format| Acquisition {
            href: href.to_owned(),
            format,
            length: None,
            access: Access::Free,
            title: None,
        };
        let epub = Some(BookFormat::Epub);
        // A kepub before any plain EPUB is kept (and charged); the
        // first plain EPUB demotes it away and refunds its bytes;
        // a kepub after that is dropped uncharged.
        let mut list = AcquisitionList::default();
        let mut retained = 0usize;
        assert!(list.push(acq("http://x/a.kepub.epub", epub), true, &mut retained));
        retained += "http://x/a.kepub.epub".len();
        assert!(list.push(acq("http://x/a.epub", epub), false, &mut retained));
        retained += "http://x/a.epub".len();
        assert_eq!(retained, "http://x/a.epub".len());
        assert!(!list.push(acq("http://x/b.kepub.epub", epub), true, &mut retained));
        assert_eq!(retained, "http://x/a.epub".len());
        let kept = list.into_vec();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].href, "http://x/a.epub");
        // A kepub alone stays, and non-EPUB files are never demoted.
        let mut list = AcquisitionList::default();
        let mut retained = 0usize;
        assert!(list.push(acq("http://x/a.kepub.epub", epub), true, &mut retained));
        retained += "http://x/a.kepub.epub".len();
        assert!(list.push(acq("http://x/a.pdf", Some(BookFormat::Pdf)), false, &mut retained));
        retained += "http://x/a.pdf".len();
        assert!(list.push(acq("http://x/a.epub", epub), false, &mut retained));
        let kept: Vec<_> = list.into_vec().into_iter().map(|a| a.href).collect();
        assert_eq!(kept, ["http://x/a.pdf", "http://x/a.epub"]);
    }
}
