//! The OPDS 1 (Atom) feed parser: straight into [`Feed`], with no tree.
//!
//! Bytes are made UTF-8 first — a BOM, then the HTTP `charset`, then the
//! XML declaration (`encoding_rs`, as for text books) — so quick-xml
//! only ever sees UTF-8. Hrefs are resolved against the `xml:base`
//! stack ([`super::url::Base`]) rooted at the feed's final URL.
use super::feed::*;
use super::opensearch::Template;
use super::url::Base as UrlBase;
use crate::library::format::BookFormat;
use anyhow::{Result, bail, ensure};
use encoding_rs::{Encoding, UTF_8};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::path::Path;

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

/// Whether an answer is an HTML document rather than a feed: its type
/// says HTML, or the body's first non-whitespace bytes open an HTML
/// document (`<html` or `<!doctype`). Only the prefix is sniffed: a
/// valid Atom feed may carry XHTML summaries whose markup contains
/// `<html` well past the first bytes, and [`parse`] is the authority
/// on the feed itself (it also refuses a non-`feed` root, so an HTML
/// login page behind an XML prolog is refused there).
pub fn looks_like_html(content_type: &str, body: &[u8]) -> bool {
    if content_type.to_ascii_lowercase().contains("html") {
        return true;
    }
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
    /// An `opds:indirectAcquisition` child was present.
    indirect: bool,
    /// That child's `type` (the innermost type wins).
    indirect_type: Option<String>,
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
    acquisitions: Vec<Acquisition>,
    has_plain_epub: bool,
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
            EntryKind::Publication { acquisitions: self.acquisitions }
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

fn local_name(name: &[u8]) -> String {
    String::from_utf8_lossy(name.rsplit(|&b| b == b':').next().unwrap_or_default()).into_owned()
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
    e.attributes().flatten().find(|a| local_name(a.key.as_ref()) == key).and_then(|a| {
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
                    if let Some(t) = attr(e, decoder, "type") {
                        pending.link.indirect_type = Some(t);
                    }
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
                    self.feed.title = cap_field(&self.text.clone(), FIELD_LIMIT);
                }
            }
            Capture::EntryTitle => {
                if let Some(d) = &mut self.draft {
                    d.title = cap_field(&self.text.clone(), FIELD_LIMIT);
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
                let name = cap_field(&self.text.clone(), FIELD_LIMIT);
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
                    let series = cap_field(&self.text.clone(), FIELD_LIMIT);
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
                        let raw = self.text.clone();
                        // Kavita's `content type="text"` holds the MIME
                        // type, not a summary; drop a bare MIME type.
                        let looks_like_mime = self.summary_kind == SummaryKind::Text
                            && format_for_mime(raw.trim()).is_some()
                            && !raw.trim().contains(' ');
                        if looks_like_mime { String::new() } else { escape_html_capped(&raw, SUMMARY_LIMIT) }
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
        // MIME parameters never change the format, and an explicit
        // undecided type never falls through to the inner one.
        let kepub = is_kepub_mime(mime);
        let mime_missing_or_octet = mime.is_empty() || mime.eq_ignore_ascii_case("application/octet-stream");
        let format = if mime_missing_or_octet { format_from_href(&href) } else { format_for_mime(mime) };
        // An indirectAcquisition wraps the real file: the link's own
        // type is the outer one (`.acsm` for a licence file, whose
        // children name the locked book inside). Never infer the
        // format from an inner type — the outer type alone decides,
        // so an explicit non-book outer type (`.acsm`, `octet-stream`
        // over a bookish href) is never downloadable however bookish
        // the inner types are. Only a missing outer type lets the
        // href's extension decide.
        let _ = link.indirect_type.as_deref();
        let indirect_bad = link.indirect && !mime.is_empty() && (format.is_none() || mime_missing_or_octet);
        let access = if indirect_bad || access == Access::Other { Access::Other } else { access };
        if let Some(nav) = draft.navigation.take() {
            self.urls_retained -= nav.len();
        }
        if format == Some(BookFormat::Epub) {
            if kepub && draft.has_plain_epub {
                return Ok(());
            }
            if !kepub && !draft.has_plain_epub {
                // Until the first plain EPUB, all EPUBs in the draft are kepubs.
                draft.has_plain_epub = true;
                draft.acquisitions.retain(|a| {
                    if a.format == Some(BookFormat::Epub) {
                        self.urls_retained -= a.href.len();
                        return false;
                    }
                    true
                });
            }
        }
        draft.acquisitions.push(Acquisition {
            href,
            format,
            length: link.length,
            access,
            title: link.title.as_ref().map(|t| cap_field(t, FIELD_LIMIT)).filter(|t| !t.is_empty()),
        });
        charge(&mut self.urls_retained)
    }
}

fn read_link(e: &BytesStart<'_>, decoder: quick_xml::encoding::Decoder) -> Link {
    let mut link = Link::default();
    for a in e.attributes().flatten() {
        let key = local_name(a.key.as_ref());
        let value = a
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
            .map_or_else(|_| String::new(), |v| v.into_owned());
        match key.as_str() {
            "href" => link.href = Some(value),
            "rel" => link.rel = Some(value),
            "type" => link.ty = Some(value),
            "title" => link.title = Some(value),
            "length" => link.length = value.trim().parse().ok(),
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
                    ensure!(!root, "feed has more than one root");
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
mod tests {
    use super::*;
    use crate::library::format::BookFormat;

    const BASE: &str = "http://192.168.1.20:8080/opds";

    fn parse_str(body: &str) -> Feed {
        parse(body.as_bytes(), BASE, None).expect("feed")
    }

    fn feed_with(entries: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><feed xmlns="http://www.w3.org/2005/Atom" xmlns:opds="http://opds-spec.org/2010/catalog" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:opensearch="http://a9.com/-/spec/opensearch/1.1/"><id>urn:x</id><title>Catalogue</title><updated>2026-01-01T00:00:00Z</updated>{entries}</feed>"#
        )
    }

    fn only_book(feed: &Feed) -> &Entry {
        feed.entries.iter().find(|e| matches!(e.kind, EntryKind::Publication { .. })).expect("a book")
    }

    #[test]
    fn html_body_is_not_a_catalogue() {
        let err = parse(b"<html><head><title>Login</title></head><body>x</body></html>", BASE, None).unwrap_err();
        assert!(err.to_string().contains("OPDS"), "{err}");
        let err = parse(b"<?xml version=\"1.0\"?><html/>", BASE, None).unwrap_err();
        assert!(err.to_string().contains("OPDS"), "{err}");
    }

    #[test]
    fn text_html_and_xhtml_summaries_become_html() {
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>Text book</title><summary type="text">A &amp; B &lt;tag&gt;</summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="a.epub"/></entry><entry><id>2</id><title>Html book</title><summary type="html">&lt;p&gt;Hi&lt;/p&gt;</summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry><entry><id>3</id><title>Xhtml book</title><summary type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>One &amp; two</p><br/></div></summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="c.epub"/></entry><entry><id>4</id><title>Content book</title><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>From content</p></div></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="d.epub"/></entry>"#,
        ));
        let by_id: std::collections::HashMap<&str, &Entry> = feed.entries.iter().map(|e| (e.id.as_str(), e)).collect();
        assert_eq!(by_id["1"].summary.as_deref(), Some("A &amp; B &lt;tag&gt;"));
        assert_eq!(by_id["2"].summary.as_deref(), Some("<p>Hi</p>"));
        let xhtml = by_id["3"].summary.as_deref().expect("xhtml summary");
        assert!(xhtml.contains("<p>One &amp; two</p>"), "{xhtml}");
        assert!(xhtml.contains("<br"), "{xhtml}");
        assert!(by_id["4"].summary.as_deref().is_some_and(|s| s.contains("From content")), "{:?}", by_id["4"].summary);
    }

    #[test]
    fn buy_borrow_and_indirect_acsm_are_not_downloadable() {
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>Shop book</title><link rel="http://opds-spec.org/acquisition/buy" type="application/epub+zip" href="buy.epub"/><link rel="http://opds-spec.org/acquisition/borrow" type="application/pdf" href="borrow.pdf"/><link rel="http://opds-spec.org/acquisition/subscribe" type="application/epub+zip" href="sub.epub"/><link rel="http://opds-spec.org/acquisition" type="application/vnd.adobe.acsm+xml" href="book.acsm"><opds:indirectAcquisition type="application/epub+zip"/></link><link rel="http://opds-spec.org/acquisition/open-access" type="application/epub+zip" href="free.epub"/></entry>"#,
        ));
        let book = only_book(&feed);
        let got: Vec<_> = book.acquisitions().iter().map(|a| (a.href.as_str(), a.access, a.downloadable())).collect();
        assert_eq!(got.len(), 5);
        assert!(!got[0].2 && !got[1].2 && !got[2].2, "{got:?}");
        assert_eq!(got[3].1, Access::Other);
        assert!(!got[3].2, "{got:?}");
        assert!(got[4].2, "{got:?}");
    }

    #[test]
    fn kepub_counts_only_without_a_plain_epub() {
        let with_plain = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition/open-access" type="application/kepub+zip" href="t.kepub.epub"/><link rel="http://opds-spec.org/acquisition/open-access" type="application/epub+zip" href="t.epub"/></entry>"#,
        ));
        let book = only_book(&with_plain);
        assert_eq!(book.acquisitions().len(), 1, "{:?}", book.acquisitions());
        assert_eq!(book.acquisitions()[0].href, "http://192.168.1.20:8080/t.epub");

        let only_kepub = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition/open-access" type="application/kepub+zip" href="t.kepub.epub"/></entry>"#,
        ));
        let book = only_book(&only_kepub);
        assert_eq!(book.acquisitions().len(), 1);
        assert_eq!(book.acquisitions()[0].format, Some(BookFormat::Epub));
        assert!(book.acquisitions()[0].downloadable());
    }

    #[test]
    fn octet_stream_and_missing_type_fall_back_to_the_extension() {
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition" type="application/octet-stream" href="story.pdf?dl=1"/><link rel="http://opds-spec.org/acquisition" href="tale.fb2.zip"/><link rel="http://opds-spec.org/acquisition" type="application/octet-stream" href="book.bin"/></entry>"#,
        ));
        let book = only_book(&feed);
        let formats: Vec<_> = book.acquisitions().iter().map(|a| a.format).collect();
        assert_eq!(formats, [Some(BookFormat::Pdf), Some(BookFormat::Fb2), None], "{:?}", book.acquisitions());
    }

    #[test]
    fn relative_hrefs_resolve_against_xml_base() {
        let feed = parse(
            feed_with(
                r#"<entry xml:base="author/1/"><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="book.epub"/><link rel="http://opds-spec.org/image/thumbnail" type="image/jpeg" href="../cover.jpg"/></entry>"#,
            )
            .as_bytes(),
            "http://x/opds/",
            None,
        )
        .unwrap();
        let book = only_book(&feed);
        assert_eq!(book.acquisitions()[0].href, "http://x/opds/author/1/book.epub");
        assert_eq!(book.thumbnail.as_deref(), Some("http://x/opds/author/cover.jpg"));
    }

    #[test]
    fn caps_hold_and_entries_truncate() {
        let long_title = "é".repeat(400);
        let long_summary = "s".repeat(SUMMARY_LIMIT + 100);
        let mut entries = format!(
            r#"<entry><id>0</id><title>{long_title}</title><author><name>{}</name></author><summary type="html">{long_summary}</summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b0.epub"/></entry>"#,
            "a".repeat(600)
        );
        for i in 1..=ENTRY_LIMIT {
            entries.push_str(&format!(
                r#"<entry><id>{i}</id><title>B{i}</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b{i}.epub"/></entry>"#
            ));
        }
        let feed = parse_str(&feed_with(&entries));
        assert_eq!(feed.entries.len(), ENTRY_LIMIT);
        assert!(feed.truncated);
        assert!(
            feed.entries[0].title.len() <= FIELD_LIMIT
                && feed.entries[0].title.is_char_boundary(feed.entries[0].title.len())
        );
        assert!(feed.entries[0].authors[0].len() <= FIELD_LIMIT);
        assert_eq!(feed.entries[0].summary.as_ref().map(String::len), Some(SUMMARY_LIMIT));
    }

    #[test]
    fn oversized_and_entity_feeds_fail() {
        let huge = vec![b'x'; FEED_LIMIT as usize + 1];
        assert!(parse(&huge, BASE, None).is_err());
        let entities = feed_with(r#"<entry><id>1</id><title>T</title></entry>"#);
        let mut with_doctype = b"<!DOCTYPE feed [<!ENTITY x 'boom'>]>".to_vec();
        with_doctype.extend_from_slice(entities.as_bytes());
        assert!(parse(&with_doctype, BASE, None).is_err());
        let deep = format!("<feed>{}</feed>", "<a>".repeat(DEPTH_LIMIT + 10));
        assert!(parse(deep.as_bytes(), BASE, None).is_err());
        // Exactly DEPTH_LIMIT nested elements parse (balanced XML);
        // one more fails.
        fn nested(n: usize) -> String {
            format!("<feed>{}{}</feed>", "<a>".repeat(n), "</a>".repeat(n))
        }
        assert!(parse(nested(DEPTH_LIMIT - 1).as_bytes(), BASE, None).is_ok(), "64 nested elements");
        assert!(parse(nested(DEPTH_LIMIT).as_bytes(), BASE, None).is_err(), "65 nested elements");
    }

    #[test]
    fn paging_and_search_links() {
        let feed = parse_str(&feed_with(
            r#"<link rel="search" type="application/atom+xml" href="/opds/search/{searchTerms}"/><link rel="next" type="application/atom+xml;profile=opds-catalog" href="page2"/><link rel="previous" href="page0"/><link rel="up" href="up"/><link rel="start" href="start"/><opensearch:totalResults>42</opensearch:totalResults><opensearch:itemsPerPage>10</opensearch:itemsPerPage><opensearch:startIndex>11</opensearch:startIndex><entry><id>1</id><title>S</title><link rel="subsection" type="application/atom+xml;profile=opds-catalog" href="sub"/></entry>"#,
        ));
        assert_eq!(feed.next.as_deref(), Some("http://192.168.1.20:8080/page2"));
        assert_eq!(feed.previous.as_deref(), Some("http://192.168.1.20:8080/page0"));
        assert_eq!(feed.up.as_deref(), Some("http://192.168.1.20:8080/up"));
        assert_eq!(feed.start.as_deref(), Some("http://192.168.1.20:8080/start"));
        assert_eq!(feed.total, Some(42));
        assert_eq!(feed.per_page, Some(10));
        assert_eq!(feed.start_index, Some(11));
        match &feed.search {
            Some(Search::Template(t)) => assert_eq!(t.as_str(), "http://192.168.1.20:8080/opds/search/{searchTerms}"),
            other => panic!("search: {other:?}"),
        }
        assert_eq!(feed.entries[0].navigation_href(), Some("http://192.168.1.20:8080/sub"));
    }

    #[test]
    fn opensearch_description_link_is_not_a_template() {
        let feed = parse_str(&feed_with(
            r#"<link rel="search" type="application/opensearchdescription+xml" href="osd.xml"/><entry><id>1</id><title>S</title><link rel="subsection" href="sub"/></entry>"#,
        ));
        assert_eq!(feed.search, Some(Search::Description("http://192.168.1.20:8080/osd.xml".to_owned())));
    }

    #[test]
    fn series_and_language_are_kept() {
        // Series comes from the entry's own `<series>` element when a
        // server sends one (Calibre-web puts it in the XHTML content,
        // which stays in the summary text).
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><series>Example Series</series><dcterms:language>en</dcterms:language><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry><entry><id>2</id><title>U</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="c.epub"/></entry>"#,
        ));
        let book = only_book(&feed);
        assert_eq!(book.language.as_deref(), Some("en"));
        assert_eq!(book.series.as_deref(), Some("Example Series"));
        let plain = feed.entries.iter().find(|e| e.id == "2").expect("second entry");
        assert_eq!(plain.series, None);
    }

    #[test]
    fn url_limit_checks_the_resolved_base_and_link() {
        let base = format!("http://x/{}/", "a".repeat(URL_LIMIT - "http://x//".len()));
        assert!(parse(b"<feed/>", &base, None).is_ok());
        assert!(parse(b"<feed/>", &format!("{base}x"), None).is_err());
        for child in [r#"<entry xml:base="x/"/>"#, r#"<link rel="next" href="x"/>"#] {
            let xml = format!(r#"<feed xml:base="{base}">{child}</feed>"#);
            assert!(parse(xml.as_bytes(), BASE, None).is_err());
        }
        let xml = format!(r#"<feed xml:base="{base}x"/>"#);
        assert!(parse(xml.as_bytes(), BASE, None).is_err());
    }

    #[test]
    fn only_retained_urls_count_toward_the_feed_limit() {
        let base = format!("http://x/{}/", "a".repeat(URL_LIMIT - "http://x//x".len()));
        let epub = r#"<link rel="enclosure" type="application/epub+zip" href="x"/>"#;
        let links = epub.repeat(URLS_LIMIT / URL_LIMIT);
        let xml = format!(
            r#"<feed xml:base="{base}"><entry>
            <link rel="subsection" href="s"/>
            <link rel="enclosure" type="application/kepub+zip" href="k"/>
            {links}
            <link rel="enclosure" type="application/kepub+zip" href="k"/>
            <link rel="related" href="r"/>
            </entry></feed>"#
        );
        let feed = parse_str(&xml);
        assert_eq!(only_book(&feed).acquisitions().len(), URLS_LIMIT / URL_LIMIT);
        let over = xml.replace("</entry>", &format!("{epub}</entry>"));
        assert!(over.len() < FEED_LIMIT as usize);
        assert!(parse(over.as_bytes(), BASE, None).is_err());
    }

    #[test]
    fn link_xml_base_applies_once() {
        let feed = parse(
            feed_with(
                r#"<entry><id>1</id><title>T</title><link xml:base="sub/" rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="book.epub"/></entry>"#,
            )
            .as_bytes(),
            "http://x/opds/",
            None,
        )
        .unwrap();
        let book = only_book(&feed);
        assert_eq!(book.acquisitions()[0].href, "http://x/opds/sub/book.epub");
    }

    #[test]
    fn nested_fields_do_not_overwrite_the_entry() {
        // A nested source's `<id>`/`<title>`/`<link>` cannot overwrite
        // the entry's own; a grandchild `<name>` under `<author>` and
        // indirect nesting are still read, and skipped children of a
        // swallowed content keep the stack balanced.
        let feed = parse_str(&feed_with(
            r#"<entry><id>real-id</id><title>Real Title</title><source><id>nested-id</id><title>Nested Title</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="nested.epub"/></source><author><name>Real Author</name></author><wrap><author><name>Nested Author</name></author></wrap><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="real.epub"/></entry><entry><id>2</id><title>Second</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry>"#,
        ));
        let book = only_book(&feed);
        assert_eq!(book.id, "real-id");
        assert_eq!(book.title, "Real Title");
        assert_eq!(book.authors, ["Real Author"]);
        assert_eq!(book.acquisitions().len(), 1, "{:?}", book.acquisitions());
        assert!(book.acquisitions()[0].href.ends_with("real.epub"), "{:?}", book.acquisitions());
        assert_eq!(feed.entries.len(), 2);
    }

    #[test]
    fn invalid_or_static_search_templates_are_ignored() {
        // An invalid template and a static (non-template) search href
        // must not block the later valid template.
        let feed = parse_str(&feed_with(
            r#"<link rel="search" href="/search/{searchTerms}+{unknown}"/><link rel="search" type="application/atom+xml" href="/static-search"/><link rel="search" href="/search/{searchTerms}"/><entry><id>1</id><title>S</title><link rel="subsection" href="sub"/></entry>"#,
        ));
        match &feed.search {
            Some(Search::Template(t)) => assert_eq!(t.as_str(), "http://192.168.1.20:8080/search/{searchTerms}"),
            other => panic!("search: {other:?}"),
        }
    }

    #[test]
    fn text_html_content_keeps_its_markup_and_summary_wins() {
        // COPS-style `text/html` content: nested markup and `<br/>`
        // paragraph breaks survive into the HTML; an escaped-HTML
        // content reads the same way.
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>Cops</title><content type="text/html"><strong>Series:</strong>Book<br /><p class="description">A collection.</p></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="a.epub"/></entry><entry><id>2</id><title>Escaped</title><content type="text">&lt;p&gt;Escaped break&lt;/p&gt;</content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry><entry><id>3</id><title>Priority</title><content type="text/html"><p>From content</p></content><summary type="text">Explicit summary</summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="c.epub"/></entry><entry><id>4</id><title>Priority2</title><summary type="text">Explicit first</summary><content type="text/html"><p>From content later</p></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="d.epub"/></entry>"#,
        ));
        let by_id: std::collections::HashMap<&str, &Entry> = feed.entries.iter().map(|e| (e.id.as_str(), e)).collect();
        let cops = by_id["1"].summary.as_deref().expect("cops content");
        assert!(cops.contains("<strong>Series:</strong>"), "{cops}");
        assert!(cops.contains("Book<br"), "{cops}");
        assert!(cops.contains("<p class=\"description\">A collection.</p>"), "{cops}");
        // Escaped HTML in a `text` content stays escaped text.
        assert_eq!(by_id["2"].summary.as_deref(), Some("&lt;p&gt;Escaped break&lt;/p&gt;"));
        // An explicit `<summary>` outranks content in either order.
        assert_eq!(by_id["3"].summary.as_deref(), Some("Explicit summary"));
        assert_eq!(by_id["4"].summary.as_deref(), Some("Explicit first"));
    }

    #[test]
    fn empty_elements_inside_serialised_summaries_stay_balanced() {
        // An empty `<br/>` inside XHTML serialises once (no synthetic
        // close), and an empty `<entry/>` after such a summary still
        // finishes cleanly.
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><summary type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>One<br/>Two</p><p>Three<br/>Four</p></div></summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="a.epub"/></entry><entry/><entry><id>3</id><title>After</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="c.epub"/></entry>"#,
        ));
        assert_eq!(feed.entries.len(), 3);
        let summary = feed.entries[0].summary.as_deref().expect("summary");
        assert!(summary.contains("<p>One<br/>Two</p><p>Three<br/>Four</p>"), "{summary}");
        assert!(!summary.contains("</br>"), "{summary}");
        assert_eq!(feed.entries[1].title, "");
    }

    #[test]
    fn only_a_real_declaration_supplies_the_encoding() {
        // No declaration at all: UTF-8, so the windows-1251 bytes fail
        // to decode as the Cyrillic title (no sniffing of comments or
        // body text for "encoding").
        let mut bytes = b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>".to_vec();
        bytes.extend_from_slice(&[0xCA, 0xE0, 0xF2, 0xE0, 0xEB, 0xEE, 0xE3]);
        bytes.extend_from_slice(b"</title><entry><id>1</id><title>Book</title></entry></feed>");
        let feed = parse(&bytes, BASE, None).unwrap();
        assert_ne!(feed.title, "Каталог", "no declaration, no windows-1251");

        // A comment mentioning encoding is not a declaration.
        let mut bytes =
            b"<!-- encoding=\"windows-1251\" --><feed xmlns=\"http://www.w3.org/2005/Atom\"><title>".to_vec();
        bytes.extend_from_slice(&[0xCA, 0xE0, 0xF2, 0xE0, 0xEB, 0xEE, 0xE3]);
        bytes.extend_from_slice(b"</title><entry><id>1</id><title>Book</title></entry></feed>");
        let feed = parse(&bytes, BASE, None).unwrap();
        assert_ne!(feed.title, "Каталог", "a comment is not a declaration");
    }

    #[test]
    fn indirect_inner_type_never_makes_a_file_downloadable() {
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition" type="application/vnd.adobe.acsm+xml" href="book.acsm"><opds:indirectAcquisition type="application/epub+zip"/></link><link rel="http://opds-spec.org/acquisition" type="application/octet-stream" href="licence.bin"><opds:indirectAcquisition type="application/epub+zip"/></link><link rel="http://opds-spec.org/acquisition" href="plain.epub"><opds:indirectAcquisition type="application/epub+zip"/></link><link rel="http://opds-spec.org/acquisition" type="application/epub+zip; charset=utf-8" href="params.epub"/><link rel="http://opds-spec.org/acquisition" type="application/octet-stream" href="licence.epub"><opds:indirectAcquisition type="application/epub+zip"/></link></entry>"#,
        ));
        let book = only_book(&feed);
        let got: Vec<_> =
            book.acquisitions().iter().map(|a| (a.href.as_str(), a.format, a.access, a.downloadable())).collect();
        assert_eq!(got.len(), 5, "{got:?}");
        // Explicit non-book outer type: never downloadable, whatever
        // the inner type says, and access is Other.
        assert_eq!(got[0].1, None);
        assert_eq!(got[0].2, Access::Other);
        assert!(!got[0].3, "{got:?}");
        // An explicit octet-stream outer type is undecided on its own;
        // with an indirect child it must not borrow the inner EPUB.
        assert_eq!(got[1].1, None);
        assert!(!got[1].3, "{got:?}");
        // A missing outer type lets the href extension decide.
        assert_eq!(got[2].1, Some(BookFormat::Epub));
        assert!(got[2].3, "{got:?}");
        // MIME parameters are ignored.
        assert_eq!(got[3].1, Some(BookFormat::Epub));
        assert!(got[3].3, "{got:?}");
        // An explicit octet-stream over a bookish href, under an
        // indirectAcquisition, is never downloadable either.
        assert_eq!(got[4].1, Some(BookFormat::Epub));
        assert_eq!(got[4].2, Access::Other);
        assert!(!got[4].3, "{got:?}");
    }

    #[test]
    fn encoded_extension_fallback_decodes_the_dot() {
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><link rel="http://opds-spec.org/acquisition" href="book%2Eepub"/><link rel="http://opds-spec.org/acquisition" type="application/octet-stream" href="tale%2Epdf"/></entry>"#,
        ));
        let book = only_book(&feed);
        let formats: Vec<_> = book.acquisitions().iter().map(|a| a.format).collect();
        assert_eq!(formats, [Some(BookFormat::Epub), Some(BookFormat::Pdf)], "{:?}", book.acquisitions());
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opds").join(name))
            .expect("fixture")
    }

    /// Regression: a valid Atom feed whose XHTML summary contains
    /// `<html` markup (as ElementTree-style serialisation of an XHTML
    /// summary produces) must not be refused as an HTML login page.
    /// The whole-body sniff used to reject exactly this; the shared
    /// prefix sniff + the parser decide instead.
    #[test]
    fn xhtml_summaries_containing_html_markup_are_not_refused() {
        let body = br#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:html="http://www.w3.org/1999/xhtml"><title>T</title><id>urn:t</id><updated>2026-01-01T00:00:00Z</updated><entry><title>Book</title><id>urn:b</id><author><name>A</name></author><updated>2026-01-01T00:00:00Z</updated><content type="xhtml"><html:div>About <html:p>this book</html:p></html:div><html:html><html:body>nested</html:body></html:html></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="http://x/b.epub"/></entry></feed>"#;
        assert!(!looks_like_html("application/atom+xml", body), "an XHTML summary is not an HTML document");
        let feed = parse(body, "http://x/feed", Some("application/atom+xml")).expect("the feed parses");
        assert_eq!(feed.entries.len(), 1);
        assert!(feed.entries[0].acquisitions().iter().next().is_some_and(|a| a.downloadable()));
        // The login-page handling stands: an HTML type, or a body
        // opening with an HTML document, is still refused before parsing,
        // and a non-feed root behind an XML prolog is refused by parse.
        assert!(looks_like_html("text/html", b"<p>login</p>"));
        assert!(looks_like_html("", b"  \n<HTML><body>login</body></HTML>"));
        assert!(looks_like_html("", b"<!DOCTYPE html><html>login</html>"));
        assert!(parse(b"<?xml version=\"1.0\"?><html><body>login</body></html>", "http://x/", None).is_err());
    }

    #[test]
    fn gutenberg_book_fixture() {
        let feed =
            parse(&fixture("gutenberg-book.opds.xml"), "https://www.gutenberg.org/ebooks/84.opds", Some("utf-8"))
                .unwrap();
        assert!(feed.title.starts_with("Frankenstein"), "{}", feed.title);
        assert_eq!(feed.entries.len(), 2);
        match &feed.search {
            Some(Search::Template(template)) => assert_eq!(
                template.search_url("Jane Austen").as_deref(),
                Some("https://www.gutenberg.org/ebooks/search.opds/?query=Jane%20Austen")
            ),
            other => panic!("search: {other:?}"),
        }
        let book = only_book(&feed);
        assert_eq!(book.language.as_deref(), Some("en"));
        assert_eq!(book.authors, ["Shelley, Mary Wollstonecraft"]);
        assert!(book.summary.as_ref().is_some_and(|s| s.contains("Frankenstein")), "{:?}", book.summary);
        let formats: Vec<_> = book.acquisitions().iter().map(|a| a.format).collect();
        assert!(formats.contains(&Some(BookFormat::Epub)), "{formats:?}");
        assert!(book.acquisitions().iter().any(|a| a.downloadable()), "{:?}", book.acquisitions());
        assert!(book.cover.is_some() && book.thumbnail.is_some(), "{book:?}");
    }

    #[test]
    fn gutenberg_search_fixture_is_navigation() {
        let feed = parse(
            &fixture("gutenberg-search.opds.xml"),
            "https://www.gutenberg.org/ebooks/search.opds/",
            Some("utf-8"),
        )
        .unwrap();
        assert_eq!(feed.title, "All Books");
        assert_eq!(feed.per_page, Some(25));
        assert_eq!(feed.start_index, Some(1));
        assert!(!feed.entries.is_empty());
        assert!(feed.entries.iter().all(|e| e.navigation_href().is_some()), "{:?}", feed.entries[0].kind);
        assert_eq!(
            feed.entries[0].title,
            "The philosophical and mathematical commentaries of Proclus on the first book of Euclid's elements (Vol. 1 of 2) : To which are added, A history of the restoration of Platonic theology, by the latter Platonists: And a translation from the Greek of Proclus's Theological elements"
        );
    }

    #[test]
    fn calibre_fixture() {
        let feed =
            parse(&fixture("calibre.opds.xml"), "http://192.168.1.20:8080/opds/category/authors/x", None).unwrap();
        match &feed.search {
            Some(Search::Template(t)) => assert_eq!(t.as_str(), "http://192.168.1.20:8080/opds/search/{searchTerms}"),
            other => panic!("search: {other:?}"),
        }
        assert_eq!(feed.up.as_deref(), Some("http://192.168.1.20:8080/opds/navcatalog/authors"));
        assert_eq!(feed.next.as_deref(), Some("http://192.168.1.20:8080/opds/category/authors/I1%3Aauthors?offset=0"));
        assert_eq!(feed.entries.len(), 2);
        assert!(feed.entries[0].navigation_href().is_some(), "{:?}", feed.entries[0]);
        let book = only_book(&feed);
        assert_eq!(book.title, "The Left Hand of Darkness");
        assert_eq!(book.authors, ["Ursula K. Le Guin"]);
        let formats: Vec<_> = book.acquisitions().iter().map(|a| a.format).collect();
        assert_eq!(formats, [Some(BookFormat::Epub), Some(BookFormat::Pdf)], "{:?}", book.acquisitions());
        assert_eq!(book.acquisitions()[0].length, Some(123456));
    }

    #[test]
    fn calibre_web_fixture() {
        let feed = parse(&fixture("calibre-web.opds.xml"), "http://192.168.1.30:8083/opds", None).unwrap();
        assert!(feed.entries[0].navigation_href().is_some(), "{:?}", feed.entries[0]);
        let book = only_book(&feed);
        assert_eq!(book.language.as_deref(), Some("en"));
        assert!(book.summary.as_ref().is_some_and(|s| s.contains("SERIES")), "{:?}", book.summary);
        assert_eq!(book.acquisitions().len(), 2);
        assert!(book.acquisitions().iter().all(|a| a.downloadable()));
    }

    #[test]
    fn cops_fixture() {
        let feed = parse(&fixture("cops.opds.xml"), "http://example.com/feed.php?page=5&id=A", None).unwrap();
        assert_eq!(feed.total, Some(2));
        assert_eq!(feed.per_page, Some(50));
        assert!(feed.entries[0].navigation_href().is_some(), "{:?}", feed.entries[0]);
        let book = only_book(&feed);
        assert_eq!(book.authors, ["Arthur Conan Doyle"]);
        assert_eq!(book.language.as_deref(), Some("English"));
        assert!(book.summary.as_ref().is_some_and(|s| s.contains("Series:")), "{:?}", book.summary);
        assert_eq!(book.acquisitions()[0].format, Some(BookFormat::Epub));
        assert!(book.acquisitions()[0].href.ends_with(".epub"), "{}", book.acquisitions()[0].href);
    }

    #[test]
    fn kavita_fixture() {
        let feed = parse(&fixture("kavita.opds.xml"), "http://example.com/api/opds/example-key", None).unwrap();
        assert!(feed.entries[0].navigation_href().is_some(), "{:?}", feed.entries[0]);
        let book = only_book(&feed);
        assert_eq!(book.acquisitions()[0].format, Some(BookFormat::Comic));
        assert!(book.acquisitions()[0].downloadable());
        // The bare-MIME content is no summary.
        assert_eq!(book.summary.as_deref(), Some("File Type: x-cbz - 12 MB"), "{:?}", book.summary);
    }

    #[test]
    fn standard_ebooks_fixture() {
        let feed =
            parse(&fixture("standard-ebooks.opds.xml"), "https://standardebooks.org/feeds/opds/new-releases", None)
                .unwrap();
        match &feed.search {
            Some(Search::Description(url)) => assert_eq!(url, "https://standardebooks.org/opensearch"),
            other => panic!("search: {other:?}"),
        }
        let book = only_book(&feed);
        assert_eq!(book.authors, ["Example Author"]);
        // Plain epub + kepub present: the kepub is demoted away.
        let hrefs: Vec<_> = book.acquisitions().iter().map(|a| a.href.as_str()).collect();
        assert!(hrefs.iter().any(|h| h.ends_with("example.epub")), "{hrefs:?}");
        assert!(!hrefs.iter().any(|h| h.contains("kepub")), "{hrefs:?}");
        assert!(
            book.acquisitions().iter().any(|a| a.format.is_none() && !a.downloadable()),
            "{:?}",
            book.acquisitions()
        );
    }

    #[test]
    fn windows_1251_and_utf16_feeds_convert() {
        let feed = parse(&fixture("windows-1251.opds.xml"), "http://x/opds", None).unwrap();
        let book = only_book(&feed);
        assert_eq!(book.title, "Мастер и Маргарита");
        assert_eq!(book.authors, ["Михаил Булгаков"]);

        let feed = parse(&fixture("utf16.opds.xml"), "http://x/opds", None).unwrap();
        let book = only_book(&feed);
        assert_eq!(book.title, "Café Society");
        assert_eq!(book.authors, ["René Ångström"]);
    }

    #[test]
    fn direct_template_wins_over_description_regardless_of_order() {
        // calibre-web writes a description link first and the direct
        // template second (see the fixture); a valid direct template
        // displaces the description, and a later description never
        // displaces a template.
        let feed = parse_str(&feed_with(
            r#"<link rel="search" type="application/opensearchdescription+xml" href="osd.xml"/><link rel="search" href="/search/{searchTerms}"/><entry><id>1</id><title>S</title><link rel="subsection" href="sub"/></entry>"#,
        ));
        match &feed.search {
            Some(Search::Template(t)) => assert_eq!(t.as_str(), "http://192.168.1.20:8080/search/{searchTerms}"),
            other => panic!("search: {other:?}"),
        }
        let feed = parse_str(&feed_with(
            r#"<link rel="search" href="/search/{searchTerms}"/><link rel="search" type="application/opensearchdescription+xml" href="osd.xml"/><entry><id>1</id><title>S</title><link rel="subsection" href="sub"/></entry>"#,
        ));
        match &feed.search {
            Some(Search::Template(t)) => assert_eq!(t.as_str(), "http://192.168.1.20:8080/search/{searchTerms}"),
            other => panic!("search: {other:?}"),
        }
        // An invalid template displaces nothing: the description stands.
        let feed = parse_str(&feed_with(
            r#"<link rel="search" type="application/opensearchdescription+xml" href="osd.xml"/><link rel="search" href="/search/{searchTerms}+{unknown}"/><entry><id>1</id><title>S</title><link rel="subsection" href="sub"/></entry>"#,
        ));
        assert_eq!(feed.search, Some(Search::Description("http://192.168.1.20:8080/osd.xml".to_owned())));
    }

    #[test]
    fn displaced_search_url_bytes_are_released() {
        // The description's bytes come back when the direct template
        // displaces it, so a feed at the limit does not gain the
        // template's bytes on top of the description's.
        let base = format!("http://x/{}/", "a".repeat(URL_LIMIT - "http://x//osd.xml".len() - 20));
        let epub = r#"<link rel="enclosure" type="application/epub+zip" href="x"/>"#;
        let links = epub.repeat(URLS_LIMIT / URL_LIMIT);
        let xml = format!(
            r#"<feed xml:base="{base}"><link rel="search" type="application/opensearchdescription+xml" href="osd.xml"/><link rel="search" href="/s/{{searchTerms}}"/><entry>{links}</entry></feed>"#
        );
        let feed = parse_str(&xml);
        assert_eq!(only_book(&feed).acquisitions().len(), URLS_LIMIT / URL_LIMIT);
        match &feed.search {
            Some(Search::Template(_)) => {}
            other => panic!("search: {other:?}"),
        }
    }

    #[test]
    fn html_summary_escaped_and_cdata_markup_is_kept_verbatim() {
        // An `html` summary's escaped markup, and `text/html`
        // content in CDATA, are HTML already: kept as written. Real
        // nested elements serialise, with their own text escaped.
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>Escaped</title><summary type="html">&lt;p&gt;Hi &amp; bye&lt;/p&gt;</summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="a.epub"/></entry><entry><id>2</id><title>Cdata</title><content type="html"><![CDATA[<p>Hi & bye</p>]]></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry><entry><id>3</id><title>Nested</title><summary type="html"><p>One &amp; two</p></summary><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="c.epub"/></entry><entry><id>4</id><title>NestedContent</title><content type="text/html"><p>One &amp; two</p></content><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="d.epub"/></entry>"#,
        ));
        let by_id: std::collections::HashMap<&str, &Entry> = feed.entries.iter().map(|e| (e.id.as_str(), e)).collect();
        assert_eq!(by_id["1"].summary.as_deref(), Some("<p>Hi & bye</p>"), "{:?}", by_id["1"].summary);
        assert_eq!(by_id["2"].summary.as_deref(), Some("<p>Hi & bye</p>"), "{:?}", by_id["2"].summary);
        assert_eq!(by_id["3"].summary.as_deref(), Some("<p>One &amp; two</p>"), "{:?}", by_id["3"].summary);
        assert_eq!(by_id["4"].summary.as_deref(), Some("<p>One &amp; two</p>"), "{:?}", by_id["4"].summary);
    }

    #[test]
    fn http_charset_wins_over_the_declaration() {
        // The declaration says UTF-8; the HTTP charset says windows-1251,
        // and the bytes really are windows-1251 (К = 0xCA there).
        let mut bytes =
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><title>".to_vec();
        bytes.extend_from_slice(&[0xCA, 0xE0, 0xF2, 0xE0, 0xEB, 0xEE, 0xE3]);
        bytes.extend_from_slice(b"</title><entry><id>1</id><title>Book</title><link rel=\"http://opds-spec.org/acquisition\" type=\"application/epub+zip\" href=\"b.epub\"/></entry></feed>");
        let feed = parse(&bytes, BASE, Some("windows-1251")).unwrap();
        assert_eq!(feed.title, "Каталог");
    }
}
