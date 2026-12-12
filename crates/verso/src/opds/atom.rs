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
/// Deeper nesting than any real feed has (the plan's XML cap).
const DEPTH_LIMIT: usize = 64;
/// The most elements one feed may have (the plan's XML cap).
const NODES_LIMIT: usize = 20_000;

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
    summary: Option<String>,
    language: Option<String>,
    cover: Option<String>,
    thumbnail: Option<String>,
    acquisitions: Vec<Acquisition>,
    /// A kepub acquisition is dropped when a plain EPUB is present; this
    /// remembers which are kepub while the book is read.
    kepub: Vec<bool>,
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
            let has_epub = self
                .acquisitions
                .iter()
                .zip(&self.kepub)
                .any(|(a, &kepub)| a.format == Some(BookFormat::Epub) && !kepub);
            let acquisitions = self
                .acquisitions
                .into_iter()
                .zip(&self.kepub)
                .filter(|&(ref a, &kepub)| !(kepub && has_epub && a.format == Some(BookFormat::Epub)))
                .map(|(a, _)| a)
                .collect();
            EntryKind::Publication { acquisitions }
        };
        Entry {
            id: self.id,
            title: self.title,
            authors: self.authors,
            summary: self.summary,
            series: None,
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
    Language,
    Total,
    PerPage,
    StartIndex,
    SummaryText,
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
    let head = cap_bytes(&String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]), 1024).to_ascii_lowercase();
    let head = head.trim_start().strip_prefix("<?xml").unwrap_or(&head);
    let head = head.split("?>").next().unwrap_or(head);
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

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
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
        out.push_str(&escape_html(&value));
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
        }
    }

    fn in_entry(&self) -> bool {
        self.entry_depth.is_some()
    }

    fn resolve(&self, href: &str) -> Option<String> {
        self.base.resolve(href)
    }

    /// The current `xml:base` for a link about to be read: the element's
    /// own `xml:base` takes effect for its attributes.
    fn resolve_with(&self, xml_base: Option<&str>, href: &str) -> Option<String> {
        match xml_base {
            Some(b) => super::url::resolve(self.base.current(), b).and_then(|r| super::url::resolve(&r, href)),
            None => self.resolve(href),
        }
    }

    fn start_capture(&mut self, capture: Capture, depth: usize) {
        self.capture = capture;
        self.capture_depth = depth;
        self.text.clear();
        self.xhtml.clear();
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
        let pushed = xml_base.is_some();
        if let Some(b) = &xml_base {
            self.base.push(b);
        }
        self.bases.push(pushed);

        // Inside an XHTML summary: serialise, don't interpret.
        if self.capture == Capture::SummaryXhtml && self.in_entry() {
            if !empty {
                self.stack.push(name.to_owned());
            }
            self.xhtml.push_str(&serialise_open(name, e, decoder, empty));
            return Ok(());
        }
        // Inside a non-summary `content` (Kavita's file type): swallow.
        if self.skip_depth.is_some() && self.in_entry() {
            if !empty {
                self.stack.push(name.to_owned());
            }
            return Ok(());
        }

        match name {
            "entry" if depth == 1 && self.entry_depth.is_none() => {
                self.entry_depth = Some(depth);
                self.draft = Some(EntryDraft::default());
                if !empty {
                    self.stack.push(name.to_owned());
                } else {
                    self.finish_entry();
                }
                return Ok(());
            }
            "title" if depth == 1 => self.start_capture(Capture::FeedTitle, depth),
            "title"
                if self.in_entry()
                    && self.draft.as_ref().is_some_and(|d| d.title.is_empty())
                    && self.capture == Capture::None =>
            {
                self.start_capture(Capture::EntryTitle, depth)
            }
            "id" if self.in_entry() => self.start_capture(Capture::EntryId, depth),
            "name" if self.in_entry() && self.stack.get(depth.wrapping_sub(1)).is_some_and(|n| n == "author") => {
                self.start_capture(Capture::AuthorName, depth)
            }
            "language" if self.in_entry() => self.start_capture(Capture::Language, depth),
            "totalResults" if depth == 1 => self.start_capture(Capture::Total, depth),
            "itemsPerPage" if depth == 1 => self.start_capture(Capture::PerPage, depth),
            "startIndex" if depth == 1 => self.start_capture(Capture::StartIndex, depth),
            "summary" if self.in_entry() => {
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
                if self.summary_kind == SummaryKind::Xhtml {
                    self.start_capture(Capture::SummaryXhtml, depth);
                } else {
                    self.start_capture(Capture::SummaryText, depth);
                }
            }
            "content" if self.in_entry() => {
                // Kavita writes the MIME type here; Gutenberg writes the
                // book's summary as XHTML content with no `<summary>`.
                // A content is a summary only when no summary was read.
                let already = self.draft.as_ref().is_some_and(|d| d.summary.is_some());
                let ty = attr(e, decoder, "type").unwrap_or_default();
                if !already && ty.trim().eq_ignore_ascii_case("xhtml") {
                    self.summary_kind = SummaryKind::Xhtml;
                    self.start_capture(Capture::SummaryXhtml, depth);
                } else if !already
                    && (ty.trim().eq_ignore_ascii_case("html") || ty.trim().eq_ignore_ascii_case("text/html"))
                {
                    self.summary_kind = SummaryKind::Html;
                    self.start_capture(Capture::SummaryText, depth);
                } else if !already && ty.trim().eq_ignore_ascii_case("text") && !ty.trim().is_empty() {
                    // A `text` content is a fallback only if it doesn't
                    // look like Kavita's MIME type; handled at close.
                    self.summary_kind = SummaryKind::Text;
                    self.start_capture(Capture::SummaryText, depth);
                } else if !already && ty.trim().is_empty() {
                    self.summary_kind = SummaryKind::Text;
                    self.start_capture(Capture::SummaryText, depth);
                } else {
                    self.skip_depth = Some(depth);
                }
            }
            "content" if !self.in_entry() => {
                self.skip_depth = Some(depth);
            }
            "link" => {
                let link = read_link(e, decoder);
                if empty {
                    self.apply_link(link, xml_base.as_deref(), true);
                } else {
                    self.pending_link = Some(PendingLink { link, depth });
                }
            }
            "indirectAcquisition" if self.pending_link.is_some() => {
                if let Some(pending) = &mut self.pending_link {
                    pending.link.indirect = true;
                    if let Some(t) = attr(e, decoder, "type") {
                        pending.link.indirect_type = Some(t);
                    }
                }
            }
            _ => {}
        }
        if !empty {
            self.stack.push(name.to_owned());
        } else {
            // An empty-element capture (e.g. `<title/>`) closes at once.
            if self.capture != Capture::None && self.capture_depth == depth {
                self.close_capture();
            }
            if self.skip_depth == Some(depth) {
                self.skip_depth = None;
            }
            if pushed {
                self.base.pop();
            }
            self.bases.pop();
        }
        Ok(())
    }

    fn on_end(&mut self, name: &str) -> Result<()> {
        let depth = self.stack.len().saturating_sub(1);
        let pushed = self.bases.pop().unwrap_or(false);
        if self.capture == Capture::SummaryXhtml && self.in_entry() && self.capture_depth < depth {
            self.xhtml.push_str(&format!("</{}>", name.to_ascii_lowercase()));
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
            // The link's own xml:base has been popped? No: it is popped
            // below at element close; resolve now while still pushed.
            self.apply_link_inner(pending.link, None);
        }
        if self.skip_depth == Some(depth) {
            self.skip_depth = None;
        }
        if self.entry_depth == Some(depth) && name == "entry" {
            self.finish_entry();
        }
        self.stack.pop();
        if pushed {
            self.base.pop();
        }
        Ok(())
    }

    fn on_text(&mut self, text: &str) {
        match self.capture {
            Capture::SummaryXhtml if self.in_entry() => {
                self.xhtml.push_str(&escape_html(text));
            }
            Capture::None => {}
            _ => {
                if self.text.len() < SUMMARY_LIMIT * 2 {
                    self.text.push_str(text);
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
            Capture::SummaryText | Capture::SummaryXhtml => {
                let raw =
                    if capture == Capture::SummaryXhtml { std::mem::take(&mut self.xhtml) } else { self.text.clone() };
                let looks_like_mime = capture == Capture::SummaryText
                    && self.summary_kind == SummaryKind::Text
                    && format_for_mime(raw.trim()).is_some();
                let html = match self.summary_kind {
                    SummaryKind::Text | SummaryKind::Other => escape_html(&raw),
                    SummaryKind::Html => raw,
                    SummaryKind::Xhtml => raw,
                };
                let html = cap_bytes(&html, SUMMARY_LIMIT).to_owned();
                if let Some(d) = &mut self.draft
                    && d.summary.is_none()
                    && !html.is_empty()
                {
                    // Kavita's `content type="text"` holds the MIME type,
                    // not a summary: it arrives before any real summary,
                    // but a later `<summary>` still wins because this
                    // check only fills an empty slot… except the MIME
                    // text would fill it first. Drop a bare MIME type.
                    if !looks_like_mime {
                        d.summary = Some(html);
                    }
                }
            }
            Capture::None => {}
        }
    }

    fn finish_entry(&mut self) {
        self.entry_depth = None;
        if let Some(draft) = self.draft.take() {
            if self.feed.entries.len() < ENTRY_LIMIT {
                self.feed.entries.push(draft.finish());
            } else {
                self.feed.truncated = true;
            }
        }
    }

    fn apply_link(&mut self, link: Link, xml_base: Option<&str>, _empty: bool) {
        self.apply_link_inner(link, xml_base);
    }

    fn apply_link_inner(&mut self, link: Link, xml_base: Option<&str>) {
        let Some(href_raw) = link.href.as_deref().map(str::trim).filter(|h| !h.is_empty()) else { return };
        let href = self.resolve_with(xml_base, href_raw).unwrap_or_else(|| href_raw.to_owned());
        let rel = link.rel.as_deref().unwrap_or("").trim().to_owned();
        let ty = link.ty.unwrap_or_default();

        if !self.in_entry() {
            // Feed-level links. `rel` may be absent (Atom's default is
            // "alternate"); such a link is none of these.
            match rel.as_str() {
                "next" if self.feed.next.is_none() => self.feed.next = Some(href),
                "previous" | "prev" if self.feed.previous.is_none() => self.feed.previous = Some(href),
                "up" if self.feed.up.is_none() => self.feed.up = Some(href),
                "start" if self.feed.start.is_none() => self.feed.start = Some(href),
                "search" if self.feed.search.is_none() => {
                    let type_part = ty.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
                    if href.contains('{') {
                        // An Atom search template, used directly.
                        self.feed.search = Some(Search::Template(Template::new(&href)));
                    } else if type_part.contains("opensearchdescription") {
                        self.feed.search = Some(Search::Description(href));
                    } else if type_part.contains("atom") || type_part.is_empty() {
                        self.feed.search = Some(Search::Template(Template::new(&href)));
                    }
                }
                _ => {}
            }
            return;
        }

        let Some(draft) = &mut self.draft else { return };
        // Covers: the thumbnail link is preferred for fetching, so both
        // are kept; the plain image goes to `cover`.
        if matches!(rel.as_str(), IMAGE | THUMBNAIL) {
            if rel == IMAGE && draft.cover.is_none() {
                draft.cover = Some(href);
            } else if rel == THUMBNAIL && draft.thumbnail.is_none() {
                draft.thumbnail = Some(href);
            }
            return;
        }
        if rel == COVER_REL && draft.cover.is_none() {
            draft.cover = Some(href);
            return;
        }
        if rel == THUMB_REL && draft.thumbnail.is_none() {
            draft.thumbnail = Some(href);
            return;
        }

        let access = access_for(&rel);
        let is_acquisition_rel = access.is_some() || rel == ACQUISITION;
        // Standard Ebooks' Atom twin uses `rel="enclosure"` for files.
        let is_enclosure = rel == "enclosure";

        if rel == "subsection" {
            if draft.navigation.is_none() && draft.acquisitions.is_empty() {
                draft.navigation = Some(href);
            }
            return;
        }
        // COPS and Calibre navigation entries carry no `rel` at all
        // (Atom's default `alternate`): an atom link with no acquisition
        // yet is the section to open.
        if rel.is_empty()
            && ty.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/atom+xml")
        {
            if draft.navigation.is_none() && draft.acquisitions.is_empty() {
                draft.navigation = Some(href);
            }
            return;
        }
        if !is_acquisition_rel && !is_enclosure {
            return;
        }

        let access = access.unwrap_or(Access::Free);
        let mime = ty.trim();
        let kepub = is_kepub_mime(mime);
        let format = if mime.is_empty() || mime.eq_ignore_ascii_case("application/octet-stream") {
            format_from_href(&href)
        } else {
            format_for_mime(mime)
        };
        // An indirectAcquisition wraps the real file: the link's own
        // type is the outer one (`.acsm` for a licence file, whose
        // children name the locked book inside). An outer type that is
        // no book format can never be downloaded directly — Verso
        // would fetch the licence, not the book — so it shows "Not
        // available in Verso" however bookish the inner types are.
        // With no explicit outer type the inner types decide instead.
        let outer_is_book = format.is_some();
        let inner_format =
            link.indirect_type.as_deref().map(str::trim).filter(|t| !t.is_empty()).and_then(format_for_mime);
        let mime_explicit = !(mime.is_empty() || mime.eq_ignore_ascii_case("application/octet-stream"));
        let indirect_bad = link.indirect && !outer_is_book && mime_explicit;
        let format = if outer_is_book || mime_explicit { format } else { inner_format.or(format) };
        let access = if indirect_bad || access == Access::Other { Access::Other } else { access };
        draft.acquisitions.push(Acquisition {
            href,
            format,
            length: link.length,
            access,
            title: link.title.as_ref().map(|t| cap_field(t, FIELD_LIMIT)).filter(|t| !t.is_empty()),
        });
        draft.kepub.push(kepub);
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
fn format_from_href(href: &str) -> Option<BookFormat> {
    let path = href.split(['?', '#']).next().unwrap_or(href);
    let name = path.rsplit('/').next().unwrap_or(path);
    // Percent-decode just enough for an extension check.
    let mut decoded = String::with_capacity(name.len());
    let mut bytes = name.bytes().peekable();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let h1 = bytes.next();
            let h2 = bytes.next();
            match (h1, h2) {
                (Some(a), Some(c)) => match ((a as char).to_digit(16), (c as char).to_digit(16)) {
                    (Some(x), Some(y)) => {
                        decoded.push(char::from_digit(x * 16 + y, 16).map_or('%', |_| (x * 16 + y) as u8 as char))
                    }
                    _ => {
                        decoded.push('%');
                        if let Some(a) = h1 {
                            decoded.push(a as char);
                        }
                        if let Some(c) = h2 {
                            decoded.push(c as char);
                        }
                    }
                },
                (Some(a), None) => {
                    decoded.push('%');
                    decoded.push(a as char);
                }
                _ => decoded.push('%'),
            }
        } else {
            decoded.push(b as char);
        }
    }
    BookFormat::from_path(Path::new(&decoded))
}

/// Parses one OPDS 1 feed body. `final_url` is the URL after redirects,
/// `charset` the HTTP `Content-Type` charset, if any. An HTML body
/// (a login page, a captive portal) fails with [`NotCatalog`]; other
/// malformed XML fails as an ordinary error.
pub fn parse(bytes: &[u8], final_url: &str, charset: Option<&str>) -> Result<Feed> {
    ensure!(bytes.len() as u64 <= FEED_LIMIT, "feed is too large");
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
                ensure!(nodes <= NODES_LIMIT && walker.stack.len() <= DEPTH_LIMIT, "feed is too complex");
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
        walker.apply_link_inner(pending.link, None);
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
        // Series comes from the entry's own elements when a server sends
        // them (Calibre-web puts it in the XHTML content); the model's
        // series field is filled by later phases' parsers too.
        let feed = parse_str(&feed_with(
            r#"<entry><id>1</id><title>T</title><dcterms:language>en</dcterms:language><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry>"#,
        ));
        let book = only_book(&feed);
        assert_eq!(book.language.as_deref(), Some("en"));
        assert_eq!(book.series, None);
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opds").join(name))
            .expect("fixture")
    }

    #[test]
    fn gutenberg_book_fixture() {
        let feed =
            parse(&fixture("gutenberg-book.opds.xml"), "https://www.gutenberg.org/ebooks/84.opds", Some("utf-8"))
                .unwrap();
        assert!(feed.title.starts_with("Frankenstein"), "{}", feed.title);
        assert_eq!(feed.entries.len(), 2);
        match &feed.search {
            Some(Search::Description(url)) => assert_eq!(url, "https://www.gutenberg.org/catalog/osd-books.xml"),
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
