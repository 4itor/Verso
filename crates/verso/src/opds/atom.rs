//! The OPDS 1 (Atom) feed parser: straight into [`Feed`], with no tree.
//!
//! Bytes are made UTF-8 first — a BOM, then the HTTP `charset`, then the
//! XML declaration (`encoding_rs`, as for text books) — so quick-xml
//! only ever sees UTF-8. Hrefs are resolved against the `xml:base`
//! stack ([`super::url::Base`]) rooted at the feed's final URL.
use super::feed::*;
use super::opensearch::Template;
use super::url::Base as UrlBase;
use anyhow::{Result, bail, ensure};
use encoding_rs::{Encoding, UTF_8};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// The most bytes of one feed body.
pub const FEED_LIMIT: u64 = 4 * 1024 * 1024;
/// Reject oversized links and bases. Ignoring a base can redirect relative links.
pub(crate) const URL_LIMIT: usize = 8 * 1024;
/// The most bytes of URLs retained across one feed; over this the
/// feed is rejected, bounding the memory a feed can pin however its
/// bases repeat.
pub(crate) const URLS_LIMIT: usize = 4 * 1024 * 1024;
/// Deeper nesting than any real feed has (the plan's XML cap).
pub(crate) const DEPTH_LIMIT: usize = 64;
/// The most elements one feed may have (the plan's XML cap).
pub(crate) const NODES_LIMIT: usize = 20_000;

const ACQUISITION: &str = "http://opds-spec.org/acquisition";
const ACQUISITION_OPEN: &str = "http://opds-spec.org/acquisition/open-access";
const ACQUISITION_SAMPLE: &str = "http://opds-spec.org/acquisition/sample";
const ACQUISITION_BUY: &str = "http://opds-spec.org/acquisition/buy";
const ACQUISITION_BORROW: &str = "http://opds-spec.org/acquisition/borrow";
const ACQUISITION_SUBSCRIBE: &str = "http://opds-spec.org/acquisition/subscribe";
const IMAGE: &str = "http://opds-spec.org/image";
const THUMBNAIL: &str = "http://opds-spec.org/image/thumbnail";
const COVER_REL: &str = "http://opds-spec.org/cover";
const THUMB_REL: &str = "http://opds-spec.org/thumbnail";

/// The error for a body that is not an OPDS feed at all (an HTML login
/// page, a captive portal): the catalogue page shows its own text for
/// it, so the message stays server-free and carries no URL.
#[derive(Debug)]
pub struct NotCatalog;
impl std::fmt::Display for NotCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("This address isn't an OPDS catalog")
    }
}
impl std::error::Error for NotCatalog {}

/// Whether a downloaded file is an HTML page rather than a book: its
/// type says HTML, or [`opens_html_document`]. Feeds don't use the
/// type: some servers label real feeds `text/html` (chitanka.info).
pub fn looks_like_html(content_type: &str, body: &[u8]) -> bool {
    content_type.to_ascii_lowercase().contains("html") || opens_html_document(body)
}

/// Whether the body's first non-whitespace bytes open an HTML document
/// (`<html` or `<!doctype`). Only the prefix is sniffed: a valid Atom
/// feed may carry XHTML summaries whose markup contains `<html` well
/// past the first bytes, and [`parse`] is the authority on the feed
/// itself (it also refuses a non-`feed` root, so an HTML login page
/// behind an XML prolog is refused there).
pub fn opens_html_document(body: &[u8]) -> bool {
    let start = body.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(body.len());
    let head = &body[start..];
    head.starts_with_ignore_ascii_case(b"<html") || head.starts_with_ignore_ascii_case(b"<!doctype")
}

/// Case-insensitive prefix check for ASCII needles.
trait StartsWithIgnoreAsciiCase {
    fn starts_with_ignore_ascii_case(&self, needle: &[u8]) -> bool;
}

impl StartsWithIgnoreAsciiCase for [u8] {
    fn starts_with_ignore_ascii_case(&self, needle: &[u8]) -> bool {
        self.len() >= needle.len() && self[..needle.len()].eq_ignore_ascii_case(needle)
    }
}

/// What a summary's `type` asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SummaryKind {
    /// `text` (or absent): plain text, made HTML by escaping it.
    Text,
    /// `html`: already HTML text.
    Html,
    /// `xhtml`: child elements to serialise back to HTML.
    Xhtml,
    /// An unknown type: kept as escaped text.
    Other,
}

/// One `<link>`'s attributes, as the channels below need them.
#[derive(Default)]
struct Link {
    href: Option<String>,
    rel: Option<String>,
    ty: Option<String>,
    title: Option<String>,
    length: Option<u64>,
    /// An `opds:indirectAcquisition` child was present. Its `type`
    /// is never read: the link's own (outer) type alone decides.
    indirect: bool,
}

/// A link being read, held until its `indirectAcquisition` children
/// have been seen.
struct PendingLink {
    link: Link,
    /// Stack depth of the link element (its own index in the stack).
    depth: usize,
}

#[derive(Default)]
struct EntryDraft {
    id: String,
    title: String,
    authors: Vec<String>,
    series: Option<String>,
    summary: Option<String>,
    language: Option<String>,
    cover: Option<String>,
    thumbnail: Option<String>,
    acquisitions: AcquisitionList,
    navigation: Option<String>,
}

impl EntryDraft {
    fn finish(self) -> Entry {
        let kind = if self.acquisitions.is_empty() {
            match self.navigation {
                Some(href) => EntryKind::Navigation { href },
                // No acquisition and no subsection link (a related or
                // alternate link only): not a section we can open, and
                // not a book. Keep it as a publication with no files —
                // the sheet says "Not available in Verso".
                None => EntryKind::Publication { acquisitions: Vec::new() },
            }
        } else {
            EntryKind::Publication { acquisitions: self.acquisitions.into_vec() }
        };
        Entry {
            id: self.id,
            title: self.title,
            authors: self.authors,
            summary: self.summary,
            series: self.series,
            language: self.language,
            cover: self.cover,
            thumbnail: self.thumbnail,
            kind,
        }
    }
}

/// The element whose text is being collected, and how.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    None,
    FeedTitle,
    EntryId,
    EntryTitle,
    AuthorName,
    Series,
    Language,
    Total,
    PerPage,
    StartIndex,
    SummaryText,
    /// A `text/html` (or `html`) content's markup, serialised like
    /// XHTML: the elements are real HTML, not escaped text.
    SummaryHtml,
    SummaryXhtml,
}

struct Walker {
    base: UrlBase,
    feed: Feed,
    /// Element stack (local names). Length is the depth.
    stack: Vec<String>,
    /// `xml:base` on each open element, when it pushed one.
    bases: Vec<bool>,
    /// Depth of the open `<entry>` (its index in `stack`), if any.
    entry_depth: Option<usize>,
    draft: Option<EntryDraft>,
    pending_link: Option<PendingLink>,
    capture: Capture,
    /// Stack depth at which the captured element opened.
    capture_depth: usize,
    text: String,
    /// Serialised XHTML of a summary being captured.
    xhtml: String,
    summary_kind: SummaryKind,
    /// Depth of a `content` element that is not a summary of record
    /// while inside an entry (kept so its nested markup isn't mistaken
    /// for fields), or of feed-level `content` outside an entry.
    skip_depth: Option<usize>,
    /// Bytes of URLs retained in the feed so far (see `URLS_LIMIT`).
    urls_retained: usize,
    /// A `content` summary held until the entry closes: an explicit
    /// `<summary>` anywhere in the entry outranks it, wherever each
    /// appears.
    content_help: Option<String>,
    content_text: Option<String>,
    /// The live summary capture came from a `<content>`, so its text
    /// is a fallback, not a summary of record.
    capture_from_content: bool,
}

/// The part of a prefixed name after its last `:` (the whole name
/// when it has no prefix), as a slice: attribute matching needs no
/// allocation for it.
fn local_part(name: &[u8]) -> &[u8] {
    name.rsplit(|&b| b == b':').next().unwrap_or_default()
}

fn local_name(name: &[u8]) -> String {
    String::from_utf8_lossy(local_part(name)).into_owned()
}

/// The encoding of `bytes` under the plan's priority: a BOM, then the
/// HTTP `charset`, then the XML declaration, then UTF-8.
fn feed_encoding(bytes: &[u8], charset: Option<&str>) -> &'static Encoding {
    if let Some((encoding, _)) = Encoding::for_bom(bytes) {
        return encoding;
    }
    if let Some(label) = charset.and_then(|c| Encoding::for_label(c.trim().as_bytes())) {
        return label;
    }
    // The declaration is ASCII-compatible in every encoding a feed
    // plausibly arrives in; scan only the `<?xml …?>` prolog, as lossy
    // text (a comment mentioning "encoding" must not be mistaken for it).
    // Anything that does not open with the declaration has none to read.
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    let Some(head) = text.trim_start().strip_prefix("<?xml") else { return UTF_8 };
    let head = head.split("?>").next().unwrap_or(head).to_ascii_lowercase();
    if let Some(at) = head.find("encoding") {
        let rest = head[at + "encoding".len()..].trim_start();
        let rest = rest.strip_prefix('=').map(str::trim_start).unwrap_or("");
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
        if let Some(q) = quote {
            let value = &rest[q.len_utf8()..];
            let end = value.find(q).unwrap_or(value.len());
            if let Some(encoding) = Encoding::for_label(value[..end].trim().as_bytes()) {
                return encoding;
            }
        }
    }
    UTF_8
}

fn attr<'a>(e: &'a BytesStart<'a>, decoder: quick_xml::encoding::Decoder, key: &str) -> Option<String> {
    e.attributes().flatten().find(|a| local_part(a.key.as_ref()) == key.as_bytes()).and_then(|a| {
        a.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder).ok().map(|v| v.into_owned())
    })
}

fn attr_raw<'a>(e: &'a BytesStart<'a>, decoder: quick_xml::encoding::Decoder, key: &[u8]) -> Option<String> {
    // `xml:base` keeps its prefix; match it before the local-name cut.
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| a.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder).ok())
        .map(|v| v.into_owned())
}

/// Escapes `text` for HTML, stopping once `limit` bytes are out: a
/// summary of nothing but `&` would otherwise grow fivefold before
/// the HTML is capped.
pub(crate) fn escape_html_capped(text: &str, limit: usize) -> String {
    let mut out = String::with_capacity(text.len().min(limit));
    for c in text.chars() {
        let escaped = match c {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&#39;",
            _ => "",
        };
        if escaped.is_empty() {
            if out.len() + c.len_utf8() > limit {
                break;
            }
            out.push(c);
        } else {
            if out.len() + escaped.len() > limit {
                break;
            }
            out.push_str(escaped);
        }
    }
    out
}

/// Bytes a serialisation may still gain before it outgrows a summary.
fn html_room(current: usize) -> usize {
    SUMMARY_LIMIT.saturating_sub(current)
}

/// One element serialised back to HTML, the way `dictionary::html_blocks`
/// reads it: lowercased name, double-quoted escaped attributes.
fn serialise_open(name: &str, e: &BytesStart<'_>, decoder: quick_xml::encoding::Decoder, empty: bool) -> String {
    let mut out = String::from("<");
    out.push_str(&name.to_ascii_lowercase());
    for a in e.attributes().flatten() {
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let value = a
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
            .map_or_else(|_| String::new(), |v| v.into_owned());
        out.push(' ');
        out.push_str(&key);
        out.push_str("=\"");
        out.push_str(&escape_html_capped(&value, SUMMARY_LIMIT));
        out.push('"');
    }
    if empty {
        out.push_str("/>");
    } else {
        out.push('>');
    }
    out
}

impl Walker {
    fn new(final_url: &str) -> Self {
        Self {
            base: UrlBase::new(final_url),
            feed: Feed::default(),
            stack: Vec::new(),
            bases: Vec::new(),
            entry_depth: None,
            draft: None,
            pending_link: None,
            capture: Capture::None,
            capture_depth: 0,
            text: String::new(),
            xhtml: String::new(),
            summary_kind: SummaryKind::Text,
            skip_depth: None,
            urls_retained: 0,
            content_help: None,
            content_text: None,
            capture_from_content: false,
        }
    }

    fn in_entry(&self) -> bool {
        self.entry_depth.is_some()
    }

    /// Whether the element at `depth` is a direct child of the entry
    /// (stack depth `entry_depth + 1`): only direct children supply
    /// entry fields and links, so a nested source's `<id>` or `<link>`
    /// cannot overwrite the entry's own. An `<author>`'s `<name>` is
    /// the one sanctioned grandchild.
    fn direct_child(&self, depth: usize) -> bool {
        self.entry_depth.is_some_and(|entry| depth == entry + 1)
    }

    /// Whether an element inside a serialised summary or a
    /// `text/html` content should be serialised rather than read as
    /// feed structure.
    fn serialising(&self) -> bool {
        self.in_entry() && matches!(self.capture, Capture::SummaryXhtml | Capture::SummaryHtml)
    }

    fn start_capture(&mut self, capture: Capture, depth: usize) {
        self.capture = capture;
        self.capture_depth = depth;
        self.text.clear();
        self.xhtml.clear();
        // Only the `<content>` branch sets this, just before starting
        // its capture; every other capture is a summary of record.
        self.capture_from_content = false;
    }

    fn on_start(
        &mut self,
        name: &str,
        e: &BytesStart<'_>,
        decoder: quick_xml::encoding::Decoder,
        empty: bool,
    ) -> Result<()> {
        let depth = self.stack.len(); // index this element will occupy
        let xml_base = attr_raw(e, decoder, b"xml:base");
        let pushed = if let Some(b) = xml_base {
            ensure!(b.len() <= URL_LIMIT, "xml:base is too long");
            let pushed = self.base.push(&b);
            ensure!(self.base.current().len() <= URL_LIMIT, "resolved xml:base is too long");
            pushed
        } else {
            false
        };
        self.bases.push(pushed);
        // Every element below records exactly one stack slot (or, for
        // an empty element, one already-popped `bases` entry): the
        // push/pop bookkeeping stays balanced however the element is
        // treated, so no path needs to undo it.
        macro_rules! enter {
            () => {
                if !empty {
                    self.stack.push(name.to_owned());
                }
            };
        }

        // Inside a serialised summary or `text/html` content:
        // serialise, don't interpret, and never let the output pass
        // the summary cap.
        if self.serialising() {
            enter!();
            if self.xhtml.len() < SUMMARY_LIMIT {
                self.xhtml.push_str(&serialise_open(name, e, decoder, empty));
            }
            if empty {
                self.bases.pop();
                if pushed {
                    self.base.pop();
                }
            }
            return Ok(());
        }
        // Inside a skipped `content` (Kavita's file type, a content
        // already outranked by a summary): swallow, balanced.
        if self.skip_depth.is_some() && self.in_entry() {
            enter!();
            if empty {
                self.bases.pop();
                if pushed {
                    self.base.pop();
                }
            }
            return Ok(());
        }

        let direct = self.direct_child(depth);
        macro_rules! capture {
            ($kind:expr) => {{
                self.start_capture($kind, depth);
                enter!();
                if empty {
                    self.close_capture();
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                }
            }};
        }

        match name {
            "entry" if depth == 1 && self.entry_depth.is_none() && self.capture == Capture::None => {
                self.entry_depth = Some(depth);
                self.draft = Some(EntryDraft::default());
                enter!();
                if empty {
                    self.finish_entry()?;
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                }
                return Ok(());
            }
            "title" if depth == 1 && self.capture == Capture::None => capture!(Capture::FeedTitle),
            "title"
                if direct
                    && self.capture == Capture::None
                    && self.draft.as_ref().is_some_and(|d| d.title.is_empty()) =>
            {
                capture!(Capture::EntryTitle)
            }
            "id" if direct && self.capture == Capture::None => capture!(Capture::EntryId),
            "name"
                if self.in_entry()
                    && self.capture == Capture::None
                    && self.direct_child(depth - 1)
                    && self.stack.get(depth.wrapping_sub(1)).is_some_and(|n| n == "author") =>
            {
                capture!(Capture::AuthorName)
            }
            "language" if direct && self.capture == Capture::None => capture!(Capture::Language),
            "series" if direct && self.capture == Capture::None => capture!(Capture::Series),
            "totalResults" if depth == 1 => capture!(Capture::Total),
            "itemsPerPage" if depth == 1 => capture!(Capture::PerPage),
            "startIndex" if depth == 1 => capture!(Capture::StartIndex),
            "summary" if direct => {
                let ty = attr(e, decoder, "type").unwrap_or_default();
                // A `rel`-less absent type is text; a `text/html` type is
                // HTML (COPS writes book summaries that way).
                self.summary_kind = match ty.trim().to_ascii_lowercase().as_str() {
                    // Atom's default for `summary` is `text`.
                    "" | "text" => SummaryKind::Text,
                    "html" | "text/html" => SummaryKind::Html,
                    "xhtml" => SummaryKind::Xhtml,
                    _ => SummaryKind::Other,
                };
                match self.summary_kind {
                    SummaryKind::Xhtml => capture!(Capture::SummaryXhtml),
                    // An `html` summary's markup arrives escaped (or
                    // in CDATA) in the text, kept verbatim; real
                    // child elements serialise like XHTML, with
                    // their text escaped (see `on_text`).
                    SummaryKind::Html => capture!(Capture::SummaryHtml),
                    _ => capture!(Capture::SummaryText),
                }
            }
            "content" if direct => {
                // Kavita writes the MIME type here; Gutenberg writes the
                // book's summary as XHTML content with no `<summary>`.
                // COPS writes `text/html` content whose markup is real
                // XML, serialised back to HTML like XHTML. A content
                // only ever fills the summary slot (`content_text` /
                // `content_help` at close, `summary` when no explicit
                // one exists), and an explicit `<summary>` in the
                // entry always outranks it.
                let ty = attr(e, decoder, "type").unwrap_or_default();
                let ty = ty.trim();
                if ty.eq_ignore_ascii_case("xhtml") {
                    self.summary_kind = SummaryKind::Xhtml;
                    capture!(Capture::SummaryXhtml);
                    // Set after `start_capture` (which clears it): the
                    // capture is a fallback, not a summary of record.
                    self.capture_from_content = true;
                } else if ty.eq_ignore_ascii_case("html") || ty.eq_ignore_ascii_case("text/html") {
                    self.summary_kind = SummaryKind::Html;
                    capture!(Capture::SummaryHtml);
                    self.capture_from_content = true;
                } else if ty.is_empty() || ty.eq_ignore_ascii_case("text") {
                    // A `text` content is a fallback only if it doesn't
                    // look like Kavita's MIME type; handled at close.
                    self.summary_kind = SummaryKind::Text;
                    capture!(Capture::SummaryText);
                    self.capture_from_content = true;
                } else if ty.contains('/') {
                    // A MIME type (Kavita's file type): not a summary.
                    self.skip_depth = Some(depth);
                    enter!();
                    if empty {
                        self.skip_depth = None;
                        self.bases.pop();
                        if pushed {
                            self.base.pop();
                        }
                    }
                } else {
                    // An unknown type: kept as escaped text fallback.
                    self.summary_kind = SummaryKind::Other;
                    capture!(Capture::SummaryText);
                    self.capture_from_content = true;
                }
            }
            "content" if !self.in_entry() => {
                self.skip_depth = Some(depth);
                enter!();
                if empty {
                    self.skip_depth = None;
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                }
            }
            // Only direct-child links supply feed or entry links: a
            // nested source's `<link>` is not the entry's.
            "link" if self.capture == Capture::None && (direct || (!self.in_entry() && depth == 1)) => {
                let link = read_link(e, decoder);
                if empty {
                    // The element's own `xml:base` was pushed once
                    // above and is on the stack now: resolve against
                    // it (no second application).
                    self.apply_link(link)?;
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                } else {
                    self.pending_link = Some(PendingLink { link, depth });
                    self.stack.push(name.to_owned());
                }
            }
            "indirectAcquisition"
                if self.capture == Capture::None
                    && self.pending_link.as_ref().is_some_and(|p| p.depth + 1 == depth) =>
            {
                if let Some(pending) = &mut self.pending_link {
                    pending.link.indirect = true;
                }
                enter!();
                if empty {
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                }
            }
            _ => {
                enter!();
                if empty {
                    self.bases.pop();
                    if pushed {
                        self.base.pop();
                    }
                }
            }
        }
        Ok(())
    }

    fn on_end(&mut self, name: &str) -> Result<()> {
        let depth = self.stack.len().saturating_sub(1);
        let pushed = self.bases.pop().unwrap_or(false);
        if self.serialising() && self.capture_depth < depth {
            // quick-xml reports an empty element once (`Empty`, no
            // following End), so every end seen here closes an open
            // that was serialised as an open tag.
            if self.xhtml.len() < SUMMARY_LIMIT {
                self.xhtml.push_str(&format!("</{}>", name.to_ascii_lowercase()));
            }
            self.stack.pop();
            if pushed {
                self.base.pop();
            }
            return Ok(());
        }
        if self.skip_depth.is_some_and(|d| d < depth) && self.in_entry() {
            self.stack.pop();
            if pushed {
                self.base.pop();
            }
            return Ok(());
        }
        if self.capture != Capture::None && self.capture_depth == depth {
            self.close_capture();
        }
        if self.pending_link.as_ref().is_some_and(|p| p.depth == depth) {
            let pending = self.pending_link.take().unwrap();
            // The link's own `xml:base` is still on the stack here;
            // it is popped below at element close.
            self.apply_link(pending.link)?;
        }
        if self.skip_depth == Some(depth) {
            self.skip_depth = None;
        }
        if self.entry_depth == Some(depth) && name == "entry" {
            self.finish_entry()?;
        }
        self.stack.pop();
        if pushed {
            self.base.pop();
        }
        Ok(())
    }

    fn on_text(&mut self, text: &str) {
        match self.capture {
            Capture::SummaryXhtml | Capture::SummaryHtml if self.in_entry() => {
                // Text at the capturing element's own depth is the
                // escaped (or CDATA) markup itself: kept verbatim.
                // Text deeper inside - the text of a nested tag -
                // is escaped, so it stays text.
                let at_capture = self.stack.len().saturating_sub(1) == self.capture_depth;
                let room = html_room(self.xhtml.len());
                if room > 0 {
                    if at_capture {
                        self.xhtml.push_str(cap_bytes(text, room));
                    } else {
                        self.xhtml.push_str(&escape_html_capped(text, room));
                    }
                }
            }
            Capture::None => {}
            // Field text is capped at collection time so a huge
            // element cannot grow the buffer without bound; the
            // summary's escaping is capped the same way below.
            _ => {
                let remaining = (SUMMARY_LIMIT * 2).saturating_sub(self.text.len());
                if remaining > 0 {
                    let take = cap_bytes(text, text.len().min(remaining));
                    self.text.push_str(take);
                }
            }
        }
    }

    fn close_capture(&mut self) {
        let capture = std::mem::replace(&mut self.capture, Capture::None);
        match capture {
            Capture::FeedTitle => {
                if self.feed.title.is_empty() {
                    self.feed.title = cap_field(&self.text, FIELD_LIMIT);
                }
            }
            Capture::EntryTitle => {
                if let Some(d) = &mut self.draft {
                    d.title = cap_field(&self.text, FIELD_LIMIT);
                }
            }
            Capture::EntryId => {
                if let Some(d) = &mut self.draft {
                    d.id = cap_bytes(self.text.trim(), FIELD_LIMIT).to_owned();
                    // An id may be longer than a title; keep more of it.
                    if self.text.trim().len() > FIELD_LIMIT {
                        d.id = self.text.trim().to_owned();
                    }
                }
            }
            Capture::AuthorName => {
                let name = cap_field(&self.text, FIELD_LIMIT);
                if !name.is_empty()
                    && let Some(d) = &mut self.draft
                    && !d.authors.contains(&name)
                {
                    d.authors.push(name);
                }
            }
            Capture::Series => {
                if let Some(d) = &mut self.draft
                    && d.series.is_none()
                {
                    let series = cap_field(&self.text, FIELD_LIMIT);
                    if !series.is_empty() {
                        d.series = Some(series);
                    }
                }
            }
            Capture::Language => {
                if let Some(d) = &mut self.draft
                    && d.language.is_none()
                {
                    let language = cap_bytes(self.text.trim(), FIELD_LIMIT).to_owned();
                    if !language.is_empty() {
                        d.language = Some(language);
                    }
                }
            }
            Capture::Total => self.feed.total = self.text.trim().parse().ok(),
            Capture::PerPage => self.feed.per_page = self.text.trim().parse().ok(),
            Capture::StartIndex => self.feed.start_index = self.text.trim().parse().ok(),
            Capture::SummaryText | Capture::SummaryHtml | Capture::SummaryXhtml => {
                // A `<summary>`'s own markup fills the summary slot;
                // a `<content>`'s goes to a fallback slot, so the
                // explicit summary wins wherever it appears. Which of
                // the two this capture was is recorded in
                // `capture_from_content` when the capture starts.
                let html: String = match capture {
                    Capture::SummaryText => {
                        let raw = &self.text;
                        // Kavita's `content type="text"` holds the MIME
                        // type, not a summary; drop a bare MIME type.
                        let looks_like_mime = self.summary_kind == SummaryKind::Text
                            && format_for_mime(raw.trim()).is_some()
                            && !raw.trim().contains(' ');
                        if looks_like_mime { String::new() } else { escape_html_capped(raw, SUMMARY_LIMIT) }
                    }
                    Capture::SummaryHtml | Capture::SummaryXhtml => {
                        cap_bytes(&std::mem::take(&mut self.xhtml), SUMMARY_LIMIT).to_owned()
                    }
                    _ => unreachable!(),
                };
                if !html.is_empty() {
                    if self.capture_from_content {
                        if capture == Capture::SummaryText {
                            if self.content_text.is_none() {
                                self.content_text = Some(html);
                            }
                        } else if self.content_help.is_none() {
                            self.content_help = Some(html);
                        }
                    } else if let Some(d) = &mut self.draft
                        && d.summary.is_none()
                    {
                        d.summary = Some(html);
                        // An explicit summary outranks every content
                        // fallback, whenever each appeared.
                        self.content_help = None;
                        self.content_text = None;
                    }
                }
            }
            Capture::None => {}
        }
    }

    fn finish_entry(&mut self) -> Result<()> {
        self.entry_depth = None;
        let help = self.content_help.take();
        let text = self.content_text.take();
        if let Some(mut draft) = self.draft.take() {
            if draft.summary.is_none() {
                draft.summary = help.or(text);
            }
            if self.feed.entries.len() < ENTRY_LIMIT {
                self.feed.entries.push(draft.finish());
            } else {
                self.feed.truncated = true;
            }
        }
        Ok(())
    }

    fn apply_link(&mut self, link: Link) -> Result<()> {
        let Some(href_raw) = link.href.as_deref().map(str::trim).filter(|h| !h.is_empty()) else {
            return Ok(());
        };
        // The element's own `xml:base`, when it has one, was pushed
        // exactly once when the element opened (empty elements push
        // before this runs), so resolving against the current base
        // applies it once — never twice.
        let Some(href) = self.base.resolve(href_raw) else { return Ok(()) };
        ensure!(href.len() <= URL_LIMIT, "resolved URL is too long");
        let rel = link.rel.as_deref().unwrap_or("").trim();
        let ty = link.ty.unwrap_or_default();
        let mime = ty.split(';').next().unwrap_or_default().trim();
        // Charge only links we store, including those in the current
        // draft, so even a single entry cannot grow without bound.
        let len = href.len();
        let charge = |total: &mut usize| -> Result<()> {
            *total += len;
            ensure!(*total <= URLS_LIMIT, "feed URLs are too large");
            Ok(())
        };
        if !self.in_entry() {
            // A direct search template outranks a description link
            // wherever each appears (calibre-web writes both), so a
            // valid template displaces a description already taken
            // and a description never displaces a template; an invalid
            // template displaces nothing.
            match rel {
                "search" => {
                    let new = if href.contains('{') {
                        let template = Template::new(&href);
                        (template.search_url("x").is_some()).then_some(Search::Template(template))
                    } else if mime.to_ascii_lowercase().contains("opensearchdescription") {
                        Some(Search::Description(href))
                    } else {
                        None
                    };
                    let replace = matches!(
                        (&new, &self.feed.search),
                        (Some(Search::Template(_)), Some(Search::Description(_))) | (Some(_), None)
                    );
                    if replace && let Some(new) = new {
                        if let Some(old) = self.feed.search.replace(new) {
                            self.urls_retained -= match &old {
                                Search::Template(t) => t.as_str().len(),
                                Search::Description(u) => u.len(),
                            };
                        }
                        // Measure the charge on the stored href, so a
                        // replaced-out description's bytes are
                        // released exactly once.
                        let stored_len = match &self.feed.search {
                            Some(Search::Template(t)) => t.as_str().len(),
                            Some(Search::Description(u)) => u.len(),
                            None => 0,
                        };
                        self.urls_retained += stored_len;
                        ensure!(self.urls_retained <= URLS_LIMIT, "feed URLs are too large");
                    }
                    return Ok(());
                }
                "next" if self.feed.next.is_none() => self.feed.next = Some(href),
                "previous" | "prev" if self.feed.previous.is_none() => self.feed.previous = Some(href),
                "up" if self.feed.up.is_none() => self.feed.up = Some(href),
                "start" if self.feed.start.is_none() => self.feed.start = Some(href),
                _ => return Ok(()),
            }
            return charge(&mut self.urls_retained);
        }
        if self.feed.entries.len() >= ENTRY_LIMIT {
            return Ok(());
        }
        let Some(draft) = &mut self.draft else { return Ok(()) };
        let slot = match rel {
            IMAGE | COVER_REL => Some(&mut draft.cover),
            THUMBNAIL | THUMB_REL => Some(&mut draft.thumbnail),
            "subsection" if draft.acquisitions.is_empty() => Some(&mut draft.navigation),
            "" if draft.acquisitions.is_empty() && mime.eq_ignore_ascii_case("application/atom+xml") => {
                Some(&mut draft.navigation)
            }
            _ => None,
        };
        if let Some(slot) = slot {
            if slot.is_none() {
                *slot = Some(href);
                charge(&mut self.urls_retained)?;
            }
            return Ok(());
        }

        let access = access_for(rel);
        let is_acquisition_rel = access.is_some() || rel == ACQUISITION;
        // Standard Ebooks' Atom twin uses `rel="enclosure"` for files.
        let is_enclosure = rel == "enclosure";

        if !is_acquisition_rel && !is_enclosure {
            return Ok(());
        }

        let access = access.unwrap_or(Access::Free);
        // The link's own type is the outer one (`.acsm` for a licence
        // file, whose children name the locked book inside): it alone
        // decides the format and the rejection, as in the JSON parser
        // (see `acquisition_outer`). MIME parameters never change the
        // format.
        let (format, access) = acquisition_outer(mime, &href, link.indirect, access);
        let kepub = is_kepub_mime(mime);
        if let Some(nav) = draft.navigation.take() {
            self.urls_retained -= nav.len();
        }
        let kept = draft.acquisitions.push(
            Acquisition {
                href,
                format,
                length: link.length,
                access,
                title: link.title.as_ref().map(|t| cap_field(t, FIELD_LIMIT)).filter(|t| !t.is_empty()),
            },
            kepub,
            &mut self.urls_retained,
        );
        if !kept {
            return Ok(());
        }
        charge(&mut self.urls_retained)
    }
}

fn read_link(e: &BytesStart<'_>, decoder: quick_xml::encoding::Decoder) -> Link {
    let mut link = Link::default();
    for a in e.attributes().flatten() {
        let decode = || {
            a.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
                .map_or_else(|_| String::new(), |v| v.into_owned())
        };
        match local_part(a.key.as_ref()) {
            b"href" => link.href = Some(decode()),
            b"rel" => link.rel = Some(decode()),
            b"type" => link.ty = Some(decode()),
            b"title" => link.title = Some(decode()),
            b"length" => link.length = decode().trim().parse().ok(),
            _ => {}
        }
    }
    link
}

fn access_for(rel: &str) -> Option<Access> {
    match rel {
        ACQUISITION | ACQUISITION_OPEN => Some(Access::Free),
        ACQUISITION_SAMPLE => Some(Access::Sample),
        ACQUISITION_BUY | ACQUISITION_BORROW | ACQUISITION_SUBSCRIBE => Some(Access::Other),
        _ if rel.starts_with(ACQUISITION) => Some(Access::Other),
        _ => None,
    }
}

/// Parses one OPDS 1 feed body. `final_url` is the URL after redirects,
/// `charset` the HTTP `Content-Type` charset, if any. An HTML body
/// (a login page, a captive portal) fails with [`NotCatalog`]; other
/// malformed XML fails as an ordinary error.
pub fn parse(bytes: &[u8], final_url: &str, charset: Option<&str>) -> Result<Feed> {
    ensure!(bytes.len() as u64 <= FEED_LIMIT, "feed is too large");
    ensure!(final_url.trim().len() <= URL_LIMIT, "feed URL is too long");
    let encoding = feed_encoding(bytes, charset);
    let (text, _, _) = encoding.decode(bytes);
    // `from_str`, not `from_reader`: the text is already UTF-8, and a
    // byte reader would re-decode it from the declaration a second time.
    let mut reader = Reader::from_str(&text);
    reader.config_mut().trim_text(false);
    let mut walker = Walker::new(final_url);
    let mut root = false;
    let mut nodes = 0usize;
    loop {
        let event = reader.read_event()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                nodes += 1;
                // An element at depth D occupies stack index D-1, so
                // exactly DEPTH_LIMIT nested elements are allowed:
                // the (DEPTH_LIMIT+1)-th is refused.
                ensure!(nodes <= NODES_LIMIT && walker.stack.len() < DEPTH_LIMIT, "feed is too complex");
                let name = local_name(e.name().as_ref());
                if walker.stack.is_empty() {
                    if name != "feed" {
                        bail!(NotCatalog);
                    }
                    root = true;
                }
                walker.on_start(&name, &e, reader.decoder(), empty)?;
            }
            Event::End(e) => {
                let name = local_name(e.name().as_ref());
                ensure!(!walker.stack.is_empty(), "unexpected XML end in feed");
                walker.on_end(&name)?;
            }
            Event::Text(e) => {
                let text = e.xml_content(quick_xml::XmlVersion::Implicit1_0)?;
                walker.on_text(&text);
            }
            Event::CData(e) => {
                let text = e.xml_content(quick_xml::XmlVersion::Implicit1_0)?;
                walker.on_text(&text);
            }
            Event::GeneralRef(e) => {
                let value = e.decode()?;
                let entity = format!("&{value};");
                let replacement =
                    quick_xml::escape::unescape(&entity).map_or_else(|_| entity.clone(), |s| s.into_owned());
                walker.on_text(&replacement);
            }
            Event::DocType(e) => ensure!(!e.contains(&b'['), "feed declares entities"),
            Event::Eof => break,
            _ => {}
        }
        // The feed ends with its root: Cloudflare appends a `<script>`
        // after `</feed>` (chitanka.info), which isn't XML, so stop here.
        if root && walker.stack.is_empty() {
            break;
        }
    }
    ensure!(root, "not a feed");
    ensure!(walker.stack.is_empty(), "unclosed feed");
    if let Some(pending) = walker.pending_link.take() {
        walker.apply_link(pending.link)?;
    }
    // Gutenberg advertises a missing OpenSearch document (HTTP 404).
    // Keep any direct template the feed supplies in preference to this workaround.
    if final_url.starts_with("https://www.gutenberg.org/")
        && matches!(&walker.feed.search, Some(Search::Description(url)) if url == "https://www.gutenberg.org/catalog/osd-books.xml")
    {
        walker.feed.search =
            Some(Search::Template(Template::new("https://www.gutenberg.org/ebooks/search.opds/?query={searchTerms}")));
    }
    Ok(walker.feed)
}
#[cfg(test)]
mod tests;
