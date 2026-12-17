//! The OPDS 2 (JSON) feed parser: straight into [`Feed`], mirroring the
//! Atom parser's rules so both fill the same model the same way.
//!
//! The body is decoded like an Atom feed's — a BOM first, then the HTTP
//! `charset` — and a counting pre-scan bounds it (the feed size, the
//! node and depth caps) before serde builds anything from it, so the
//! retained-URL accounting in the walk refuses a hostile feed the way
//! Atom's does. Hrefs are resolved against the feed's final URL after
//! redirects (OPDS 2 has no `xml:base`).
use super::atom::{DEPTH_LIMIT, FEED_LIMIT, NODES_LIMIT, NotCatalog, URL_LIMIT, URLS_LIMIT};
use super::feed::*;
use super::opensearch::Template;
use super::url::resolve as resolve_url;
use anyhow::{Result, ensure};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value as J;
use std::fmt;

/// The content type an OPDS 2 feed declares (parameters ignored).
pub const CONTENT_TYPE: &str = "application/opds+json";

/// What a feed fetch asks for: OPDS 2 first, then the Atom types the
/// older catalogues still serve.
pub const ACCEPT: &str = "application/opds+json, application/atom+xml;profile=opds-catalog, application/atom+xml";

const TYPE_IMAGE: &str = "http://opds-spec.org/type/image";
const TYPE_THUMBNAIL: &str = "http://opds-spec.org/type/image/thumbnail";
const TYPE_SEARCH: &str = "http://opds-spec.org/type/search";
const TYPE_NEXT: &str = "http://opds-spec.org/type/page/next";
const TYPE_PREVIOUS: &str = "http://opds-spec.org/type/page/previous";
const TYPE_UP: &str = "http://opds-spec.org/type/page/up";
const TYPE_START: &str = "http://opds-spec.org/type/page/start";
const TYPE_ACQUISITION: &str = "http://opds-spec.org/type/acquisition";
const TYPE_ACQUISITION_OPEN: &str = "http://opds-spec.org/type/acquisition/open-access";
const TYPE_ACQUISITION_SAMPLE: &str = "http://opds-spec.org/type/acquisition/sample";
const TYPE_ACQUISITION_BUY: &str = "http://opds-spec.org/type/acquisition/buy";
const TYPE_ACQUISITION_BORROW: &str = "http://opds-spec.org/type/acquisition/borrow";
const TYPE_ACQUISITION_SUBSCRIBE: &str = "http://opds-spec.org/type/acquisition/subscribe";

/// Parses one OPDS 2 feed body into [`Feed`]. `final_url` is the URL
/// after redirects, `charset` the HTTP `Content-Type` charset, if any.
/// A body that is not an OPDS 2 feed at all (an HTML login page, a
/// captive portal, an Atom feed) fails with [`NotCatalog`]; other
/// malformed JSON fails as an ordinary error.
pub fn parse(bytes: &[u8], final_url: &str, charset: Option<&str>) -> Result<Feed> {
    ensure!(bytes.len() as u64 <= FEED_LIMIT, "feed is too large");
    ensure!(final_url.trim().len() <= URL_LIMIT, "feed URL is too long");
    let encoding = match encoding_rs::Encoding::for_bom(bytes) {
        Some((e, _)) => e,
        None => {
            charset.and_then(|c| encoding_rs::Encoding::for_label(c.trim().as_bytes())).unwrap_or(encoding_rs::UTF_8)
        }
    };
    let (text, _, _) = encoding.decode(bytes);
    budget_check(&text)?;
    let draft: RootDraft = serde_json::from_str(&text)?;
    let mut walker = Walker { base: final_url.trim().to_owned(), feed: Feed::default(), urls_retained: 0 };
    draft.apply(&mut walker)?;
    Ok(walker.feed)
}

/// Counts the document's values — every string (key or value), number,
/// literal and container — and its container depth, refusing past the
/// Atom parser's caps ([`NODES_LIMIT`], [`DEPTH_LIMIT`]) before serde
/// builds anything. Malformed JSON still counts here (strings and
/// structure only); the parse that follows refuses it properly.
fn budget_check(text: &str) -> Result<()> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut nodes = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                nodes += 1;
                ensure!(nodes <= NODES_LIMIT, "feed is too complex");
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
            }
            b'{' | b'[' => {
                nodes += 1;
                depth += 1;
                ensure!(nodes <= NODES_LIMIT && depth <= DEPTH_LIMIT, "feed is too complex");
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'-' | b'0'..=b'9' => {
                nodes += 1;
                ensure!(nodes <= NODES_LIMIT, "feed is too complex");
                i += 1;
                while i < bytes.len() && matches!(bytes[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                    i += 1;
                }
            }
            b't' | b'f' | b'n' => {
                nodes += 1;
                ensure!(nodes <= NODES_LIMIT, "feed is too complex");
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    Ok(())
}

/// Whether `content_type` names OPDS 2 (parameters ignored, case aside).
pub fn is_json_content_type(content_type: &str) -> bool {
    content_type.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case(CONTENT_TYPE)
}

/// The feed a body holds: OPDS 2 when its type says so, else OPDS 1 —
/// and when the type says neither, by the body's first non-whitespace
/// byte (`{` is JSON, `<` is XML). A body that opens an HTML document
/// (a login page, a captive portal) is [`NotCatalog`] before either
/// parser sees it. An HTML *type* is not: some servers label real
/// feeds `text/html` (chitanka.info), and the parsers refuse any body
/// that isn't a feed.
pub fn parse_any(bytes: &[u8], final_url: &str, content_type: &str) -> Result<Feed> {
    ensure!(!super::atom::opens_html_document(bytes), NotCatalog);
    if is_json_content_type(content_type) {
        return parse(bytes, final_url, charset_of(content_type));
    }
    if is_atom_content_type(content_type) {
        return super::atom::parse(bytes, final_url, charset_of(content_type));
    }
    match bytes.iter().find(|b| !b.is_ascii_whitespace()) {
        Some(b'{') => parse(bytes, final_url, charset_of(content_type)),
        _ => super::atom::parse(bytes, final_url, charset_of(content_type)),
    }
}

/// The `charset` parameter of a content type, when it has one.
fn charset_of(content_type: &str) -> Option<&str> {
    content_type.split(';').skip(1).find_map(|p| {
        let (name, value) = p.trim().split_once('=')?;
        name.trim().eq_ignore_ascii_case("charset").then(|| value.trim().trim_matches('"'))
    })
}

/// Whether `content_type` names an Atom feed (parameters ignored).
fn is_atom_content_type(content_type: &str) -> bool {
    matches!(
        content_type.split(';').next().unwrap_or_default().trim().to_ascii_lowercase().as_str(),
        "application/atom+xml" | "application/xml" | "text/xml"
    )
}

struct Walker {
    base: String,
    feed: Feed,
    urls_retained: usize,
}

impl Walker {
    /// Charges a resolved URL the feed retains (see `URLS_LIMIT`):
    /// over the cap the feed is rejected.
    fn charge(&mut self, href: &str) -> Result<()> {
        self.urls_retained += href.len();
        ensure!(self.urls_retained <= URLS_LIMIT, "feed URLs are too large");
        Ok(())
    }

    /// Makes `href` absolute against the feed URL; `None` when it is
    /// blank or cannot be made absolute. An overlong result is an
    /// error, as for an Atom link's resolved href.
    fn resolve(&self, href: &str) -> Result<Option<String>> {
        let href = href.trim();
        if href.is_empty() {
            return Ok(None);
        }
        let Some(resolved) = resolve_url(&self.base, href) else { return Ok(None) };
        ensure!(resolved.len() <= URL_LIMIT, "resolved URL is too long");
        Ok(Some(resolved))
    }

    fn push(&mut self, entry: Option<Entry>) -> bool {
        if self.feed.entries.len() >= ENTRY_LIMIT {
            self.feed.truncated = true;
            return false;
        }
        if let Some(entry) = entry {
            self.feed.entries.push(entry);
        }
        true
    }
}

fn access_rank(access: Access) -> u8 {
    match access {
        Access::Other => 3,
        Access::Sample => 2,
        Access::Free => 1,
    }
}

/// The most restrictive access named by an acquisition term: the
/// historic `http://opds-spec.org/type/acquisition…` type and the
/// standard `http://opds-spec.org/acquisition…` (or OPDS 2's bare
/// `acquisition`, `preview`, `buy`, `borrow`, `subscribe`, `download`)
/// relation spell the same kinds. `buy`/`borrow`/`subscribe` and any
/// other acquisition subtype are `Other`; a sample is `Sample`;
/// open access and a bare acquisition are free. When several terms
/// name a link at once the most restrictive wins, so a buy link never
/// reads as a free download beside its readable MIME.
fn access_for_term(term: &str) -> Option<Access> {
    let term = term.trim();
    let acquisition = match term {
        TYPE_ACQUISITION | "http://opds-spec.org/acquisition" | "acquisition" => {
            return Some(Access::Free);
        }
        TYPE_ACQUISITION_OPEN | "http://opds-spec.org/acquisition/open-access" | "download" => {
            return Some(Access::Free);
        }
        TYPE_ACQUISITION_SAMPLE | "http://opds-spec.org/acquisition/sample" | "preview" => {
            return Some(Access::Sample);
        }
        TYPE_ACQUISITION_BUY
        | TYPE_ACQUISITION_BORROW
        | TYPE_ACQUISITION_SUBSCRIBE
        | "http://opds-spec.org/acquisition/buy"
        | "http://opds-spec.org/acquisition/borrow"
        | "http://opds-spec.org/acquisition/subscribe"
        | "buy"
        | "borrow"
        | "subscribe" => return Some(Access::Other),
        _ if term.starts_with(TYPE_ACQUISITION) || term.starts_with("http://opds-spec.org/acquisition") => {
            Access::Other
        }
        _ => return None,
    };
    Some(acquisition)
}

/// Whether `term` names an acquisition kind at all (even an unknown
/// subtype, which is `Other`), by its bare or URI spelling.
fn is_acquisition_term(term: &str) -> bool {
    access_for_term(term).is_some()
}

/// A summary: OPDS 2 `description` text is already HTML markup (an
/// Atom `html` summary's decoded text), kept verbatim under the
/// summary cap with no escaping — the sheet reads markup as markup,
/// so escaping here would show the tags as text.
fn summary_html(value: &str) -> String {
    cap_bytes(value, SUMMARY_LIMIT).to_owned()
}

/// A string field capped the way the Atom parser caps its element
/// text: titles, authors and series collapse whitespace and stop at
/// [`FIELD_LIMIT`]; ids keep their spaces but stop at the same cap
/// unless longer (kept whole, as Atom keeps them).
fn field_text(value: &str) -> String {
    cap_field(value, FIELD_LIMIT)
}

fn id_text(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() > FIELD_LIMIT { trimmed.to_owned() } else { cap_bytes(trimmed, FIELD_LIMIT).to_owned() }
}

fn u64_of(value: &J) -> Option<u64> {
    value.as_u64().or_else(|| value.as_i64().filter(|n| *n >= 0).map(|n| n as u64))
}

/// The outer type an `indirectAcquisition` names: the first entry's
/// `type` (an object, or a bare string), in an array or a lone object.
fn indirect_outer(properties: Option<&J>) -> Option<String> {
    let value = properties?.get("indirectAcquisition")?;
    let first = match value {
        J::Array(items) => items.first()?,
        other => other,
    };
    match first {
        J::Object(_) => first.get("type").and_then(J::as_str).map(str::to_owned),
        J::String(s) => Some(s.clone()),
        _ => None,
    }
}

fn has_indirect(properties: Option<&J>) -> bool {
    properties.is_some_and(|p| p.get("indirectAcquisition").is_some_and(|v| !v.is_null()))
}

fn author_names(value: &J) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let items: Vec<&J> = match value {
        J::Array(items) => items.iter().collect(),
        other => vec![other],
    };
    for item in items {
        let name = match item {
            J::Object(_) => item.get("name").and_then(J::as_str),
            J::String(s) => Some(s.as_str()),
            _ => None,
        };
        if let Some(name) = name.map(field_text).filter(|n| !n.is_empty())
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    out
}

fn series_name(value: &J) -> Option<String> {
    let items: Vec<&J> = match value {
        J::Array(items) => items.iter().collect(),
        other => vec![other],
    };
    for item in items {
        let name = match item {
            J::Object(_) => item.get("name").and_then(J::as_str),
            J::String(s) => Some(s.as_str()),
            _ => None,
        };
        if let Some(name) = name.map(field_text).filter(|n| !n.is_empty()) {
            return Some(name);
        }
    }
    None
}

fn language_text(value: &J) -> Option<String> {
    let text = match value {
        J::String(s) => Some(cap_bytes(s.trim(), FIELD_LIMIT).to_owned()),
        J::Array(items) => items.first().and_then(J::as_str).map(|s| cap_bytes(s.trim(), FIELD_LIMIT).to_owned()),
        _ => None,
    };
    text.filter(|t| !t.is_empty())
}

/// A lenient optional string field: a non-string value reads as absent,
/// as a malformed Atom element would leave the field empty.
fn lenient_string<'de, D>(deserializer: D) -> std::result::Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<J>::deserialize(deserializer)?.and_then(|v| v.as_str().map(str::to_owned)))
}

/// A lenient `rel`: a string, or the spec's array of relations (a link
/// may carry several at once, as pagination's `["first", "previous"]`
/// does). Strings only; anything else reads as absent.
fn lenient_rel<'de, D>(deserializer: D) -> std::result::Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<J>::deserialize(deserializer)?;
    Ok(match value {
        Some(J::String(s)) => vec![s],
        Some(J::Array(items)) => items.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    })
}

/// One link object, as every link kind shares it. `properties` stays a
/// value: its fields (`numberOfBytes`, `indirectAcquisition`) are read
/// leniently and the pre-scan has already bounded the subtree.
#[derive(Deserialize, Default)]
struct Link {
    #[serde(default, deserialize_with = "lenient_string")]
    href: Option<String>,
    #[serde(rename = "type", default, deserialize_with = "lenient_string")]
    ty: Option<String>,
    #[serde(default, deserialize_with = "lenient_rel")]
    rel: Vec<String>,
    #[serde(default, deserialize_with = "lenient_string")]
    title: Option<String>,
    #[serde(default)]
    properties: Option<J>,
}

impl Link {
    fn ty(&self) -> &str {
        self.ty.as_deref().unwrap_or_default()
    }

    /// Whether any of the link's relations is `term`.
    fn has_rel(&self, term: &str) -> bool {
        self.rel.iter().any(|r| r.trim() == term)
    }

    /// The access this link advertises: every relation and the `type`,
    /// the most restrictive winning, so `preview`/`buy` beside a
    /// readable MIME — or a buy beside an open-access type — never
    /// reads as the freer kind.
    fn access(&self) -> Option<Access> {
        let mut best: Option<Access> = access_for_term(self.ty());
        for rel in &self.rel {
            if let Some(access) = access_for_term(rel)
                && best.is_none_or(|b| access_rank(access) > access_rank(b))
            {
                best = Some(access);
            }
        }
        best
    }

    fn bytes(&self) -> Option<u64> {
        self.properties.as_ref().and_then(|p| p.get("numberOfBytes")).and_then(u64_of)
    }
}

#[derive(Deserialize, Default)]
struct Nav {
    #[serde(default, deserialize_with = "lenient_string")]
    href: Option<String>,
    #[serde(default, deserialize_with = "lenient_string")]
    title: Option<String>,
    #[serde(default, deserialize_with = "lenient_string")]
    identifier: Option<String>,
}

#[derive(Deserialize, Default)]
struct Pub {
    #[serde(default, deserialize_with = "lenient_string")]
    identifier: Option<String>,
    #[serde(default)]
    metadata: Option<J>,
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    images: Vec<Link>,
}

/// One member of a group, kept in document order.
enum GroupItem {
    Nav(Nav),
    Pub(Pub),
}

#[derive(Default)]
struct Group {
    items: Vec<GroupItem>,
}

impl<'de> Deserialize<'de> for Group {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct GroupVisitor;

        impl<'de> Visitor<'de> for GroupVisitor {
            type Value = Group;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an OPDS 2 group object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Group, A::Error> {
                let mut group = Group::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "navigation" => {
                            for nav in map.next_value::<Vec<Nav>>()? {
                                group.items.push(GroupItem::Nav(nav));
                            }
                        }
                        "publications" => {
                            for pub_ in map.next_value::<Vec<Pub>>()? {
                                group.items.push(GroupItem::Pub(pub_));
                            }
                        }
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(group)
            }
        }

        deserializer.deserialize_map(GroupVisitor)
    }
}

/// The feed document's drafts, in document order where it matters
/// (groups), then read into the model by [`RootDraft::apply`].
#[derive(Default)]
struct RootDraft {
    metadata: Option<J>,
    links: Vec<Link>,
    navigation: Vec<Nav>,
    publications: Vec<Pub>,
    groups: Vec<Group>,
    saw_feed: bool,
}

impl<'de> Deserialize<'de> for RootDraft {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct RootVisitor;

        impl<'de> Visitor<'de> for RootVisitor {
            type Value = RootDraft;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an OPDS 2 feed object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<RootDraft, A::Error> {
                let mut draft = RootDraft::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "metadata" => draft.metadata = map.next_value()?,
                        "links" => draft.links = map.next_value()?,
                        "navigation" => {
                            draft.saw_feed = true;
                            draft.navigation = map.next_value()?;
                        }
                        "publications" => {
                            draft.saw_feed = true;
                            draft.publications = map.next_value()?;
                        }
                        "groups" => {
                            draft.saw_feed = true;
                            draft.groups = map.next_value()?;
                        }
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(draft)
            }
        }

        deserializer.deserialize_map(RootVisitor)
    }
}

impl RootDraft {
    /// Reads the document into the model: navigation, then
    /// publications, then groups flattened in order, with the
    /// feed-level paging and search links. A document with none of
    /// them is [`NotCatalog`].
    fn apply(&self, walker: &mut Walker) -> Result<()> {
        ensure!(self.saw_feed, NotCatalog);
        let metadata = self.metadata.as_ref();
        walker.feed.title =
            metadata.and_then(|m| m.get("title")).and_then(J::as_str).map(field_text).unwrap_or_default();
        walker.feed.total = metadata.and_then(|m| m.get("numberOfItems")).and_then(u64_of);
        walker.feed.per_page = metadata.and_then(|m| m.get("itemsPerPage")).and_then(u64_of);
        // OPDS 2 pages by number (`currentPage`); the model's counter
        // counts from a start index, so a current page becomes the
        // first index of that page against the stated page size.
        walker.feed.start_index =
            match (metadata.and_then(|m| m.get("currentPage")).and_then(u64_of), walker.feed.per_page) {
                (Some(page), Some(per)) if page > 0 && per > 0 => page.checked_mul(per).map(|p| p - per + 1),
                _ => None,
            };

        for link in &self.links {
            let Some(href_raw) = link.href.as_deref() else { continue };
            let kind = if link.ty() == TYPE_SEARCH || link.has_rel("search") {
                FeedLink::Search
            } else if link.ty() == TYPE_NEXT || link.has_rel("next") {
                FeedLink::Next
            } else if link.ty() == TYPE_PREVIOUS || link.has_rel("previous") || link.has_rel("prev") {
                FeedLink::Previous
            } else if link.ty() == TYPE_UP || link.has_rel("up") {
                FeedLink::Up
            } else if link.ty() == TYPE_START || link.has_rel("start") {
                FeedLink::Start
            } else {
                continue;
            };
            match kind {
                FeedLink::Search => {
                    if walker.feed.search.is_some() {
                        continue;
                    }
                    let Some(resolved) = walker.resolve(href_raw)? else { continue };
                    // OPDS 2 templates spell the terms `{query}`; the
                    // shared template fills `{searchTerms}`.
                    if !resolved.contains('{') {
                        continue;
                    }
                    let stored = resolved
                        .replace("{?query}", "?{searchTerms}")
                        .replace("{query}", "{searchTerms}")
                        .replace("{query?}", "{searchTerms?}");
                    let candidate = Template::new(&stored);
                    if candidate.search_url("x").is_some() {
                        walker.feed.search = Some(Search::Template(candidate));
                        walker.charge(&stored)?;
                    }
                }
                FeedLink::Next if walker.feed.next.is_none() => {
                    if let Some(resolved) = walker.resolve(href_raw)? {
                        walker.feed.next = Some(resolved.clone());
                        walker.charge(&resolved)?;
                    }
                }
                FeedLink::Previous if walker.feed.previous.is_none() => {
                    if let Some(resolved) = walker.resolve(href_raw)? {
                        walker.feed.previous = Some(resolved.clone());
                        walker.charge(&resolved)?;
                    }
                }
                FeedLink::Up if walker.feed.up.is_none() => {
                    if let Some(resolved) = walker.resolve(href_raw)? {
                        walker.feed.up = Some(resolved.clone());
                        walker.charge(&resolved)?;
                    }
                }
                FeedLink::Start if walker.feed.start.is_none() => {
                    if let Some(resolved) = walker.resolve(href_raw)? {
                        walker.feed.start = Some(resolved.clone());
                        walker.charge(&resolved)?;
                    }
                }
                _ => {}
            }
        }

        for nav in &self.navigation {
            let entry = walker.navigation_entry(nav)?;
            if !walker.push(entry) {
                return Ok(());
            }
        }
        for pub_ in &self.publications {
            let entry = walker.publication_entry(pub_)?;
            if !walker.push(entry) {
                return Ok(());
            }
        }
        for group in &self.groups {
            for item in &group.items {
                let entry = match item {
                    GroupItem::Nav(nav) => walker.navigation_entry(nav)?,
                    GroupItem::Pub(pub_) => walker.publication_entry(pub_)?,
                };
                if !walker.push(entry) {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

enum FeedLink {
    Search,
    Next,
    Previous,
    Up,
    Start,
}

impl Walker {
    fn navigation_entry(&mut self, nav: &Nav) -> Result<Option<Entry>> {
        let Some(href_raw) = nav.href.as_deref() else { return Ok(None) };
        let Some(href) = self.resolve(href_raw)? else { return Ok(None) };
        self.charge(&href)?;
        Ok(Some(Entry {
            id: nav.identifier.as_deref().map(id_text).unwrap_or_default(),
            title: nav.title.as_deref().map(field_text).unwrap_or_default(),
            authors: Vec::new(),
            summary: None,
            series: None,
            language: None,
            cover: None,
            thumbnail: None,
            kind: EntryKind::Navigation { href },
        }))
    }

    fn publication_entry(&mut self, pub_: &Pub) -> Result<Option<Entry>> {
        let metadata = pub_.metadata.as_ref();
        let title_of = |key: &str| metadata.and_then(|m| m.get(key)).and_then(J::as_str);
        let id = pub_.identifier.as_deref().or_else(|| title_of("identifier")).map(id_text).unwrap_or_default();
        let title = title_of("title").map(field_text).unwrap_or_default();
        let authors = metadata
            .and_then(|m| m.get("contributors"))
            .map(author_names)
            .or_else(|| metadata.and_then(|m| m.get("author")).map(author_names))
            .unwrap_or_default();
        let summary = title_of("description").map(summary_html).filter(|s| !s.is_empty());
        let series = metadata.and_then(|m| m.get("belongsTo")).and_then(|b| b.get("series")).and_then(series_name);
        let language = metadata.and_then(|m| m.get("language")).and_then(language_text);
        let (cover, thumbnail) = self.image_links(&pub_.images)?;
        let acquisitions = self.acquisitions(&pub_.links)?;
        Ok(Some(Entry {
            id,
            title,
            authors,
            summary,
            series,
            language,
            cover,
            thumbnail,
            kind: EntryKind::Publication { acquisitions },
        }))
    }

    /// Cover and thumbnail from a publication's `images`: the first
    /// image-typed link is the cover, the first thumbnail-typed the
    /// thumbnail, and an untyped or plain-image-MIME link an image of
    /// either kind (the spec's §2.2 example spells covers only with
    /// `image/jpeg`); a lone image of either kind fills both slots,
    /// its URL charged once (Komga serves a single thumbnail-typed
    /// image).
    fn image_links(&mut self, images: &[Link]) -> Result<(Option<String>, Option<String>)> {
        let mut cover: Option<String> = None;
        let mut thumbnail: Option<String> = None;
        for image in images {
            let mime = image.ty().trim().to_ascii_lowercase();
            let typed = !mime.is_empty();
            let is_cover =
                matches!(image.ty(), TYPE_IMAGE | "http://opds-spec.org/image" | "http://opds-spec.org/cover")
                    || image
                        .rel
                        .iter()
                        .any(|r| matches!(r.trim(), "http://opds-spec.org/image" | "http://opds-spec.org/cover"))
                    || (!typed && cover.is_none() && thumbnail.is_none())
                    || mime.starts_with("image/");
            let is_thumbnail = matches!(
                image.ty(),
                TYPE_THUMBNAIL | "http://opds-spec.org/image/thumbnail" | "http://opds-spec.org/thumbnail"
            ) || image
                .rel
                .iter()
                .any(|r| matches!(r.trim(), "http://opds-spec.org/image/thumbnail" | "http://opds-spec.org/thumbnail"));
            let slot = if is_thumbnail {
                &mut thumbnail
            } else if is_cover {
                &mut cover
            } else {
                continue;
            };
            if slot.is_some() {
                continue;
            }
            let Some(href_raw) = image.href.as_deref() else { continue };
            if let Some(resolved) = self.resolve(href_raw)? {
                *slot = Some(resolved.clone());
                self.charge(&resolved)?;
            }
        }
        let (cover, thumbnail) = match (cover, thumbnail) {
            (Some(c), None) => (Some(c.clone()), Some(c)),
            (None, Some(t)) => (Some(t.clone()), Some(t)),
            pair => pair,
        };
        Ok((cover, thumbnail))
    }

    fn acquisitions(&mut self, links: &[Link]) -> Result<Vec<Acquisition>> {
        struct Draft {
            href: String,
            mime: String,
            access: Access,
            length: Option<u64>,
            title: Option<String>,
            has_indirect: bool,
        }
        let mut drafts: Vec<Draft> = Vec::new();
        for link in links {
            let ty = link.ty().trim();
            let mime_like = ty.contains('/') && !is_acquisition_term(ty);
            let indirect = indirect_outer(link.properties.as_ref());
            let wrapped = has_indirect(link.properties.as_ref());
            // An acquisition link, by its kind (in `type` or any
            // `rel`), by an `indirectAcquisition` wrapper, or by
            // naming a book format: a publication's other links
            // (alternate pages, thumbnail previews) carry none of
            // these. A restrictive kind stays restrictive however
            // readable its MIME is — only a kind-free link may be
            // inferred free from its format.
            let access = match link.access() {
                Some(access) => access,
                None if wrapped => Access::Free,
                None if mime_like && format_for_mime(ty).is_some() => Access::Free,
                None => continue,
            };
            let Some(href_raw) = link.href.as_deref() else { continue };
            let Some(href) = self.resolve(href_raw)? else { continue };
            // The outer type alone decides the format (see
            // `acquisition_outer`, shared with Atom): the link's own
            // MIME when it carries one, else the wrapper's outer type.
            let mime = if mime_like { ty.to_owned() } else { indirect.unwrap_or_default() };
            drafts.push(Draft {
                href,
                mime,
                access,
                length: link.bytes(),
                title: link.title.as_deref().map(field_text).filter(|t| !t.is_empty()),
                has_indirect: wrapped,
            });
        }
        // Kepub demotion and its URL-retention refund are shared
        // with Atom (`AcquisitionList`); only kept hrefs are charged.
        let mut out = AcquisitionList::default();
        for draft in drafts {
            let (format, access) = acquisition_outer(&draft.mime, &draft.href, draft.has_indirect, draft.access);
            let kepub = is_kepub_mime(&draft.mime);
            let len = draft.href.len();
            let kept = out.push(
                Acquisition { href: draft.href, format, length: draft.length, access, title: draft.title },
                kepub,
                &mut self.urls_retained,
            );
            if kept {
                self.urls_retained += len;
                ensure!(self.urls_retained <= URLS_LIMIT, "feed URLs are too large");
            }
        }
        Ok(out.into_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::format::BookFormat;

    const BASE: &str = "http://192.168.1.20:8080/opds";

    fn parse_str(body: &str) -> Feed {
        parse(body.as_bytes(), BASE, None).expect("feed")
    }

    fn only_book(feed: &Feed) -> &Entry {
        feed.entries.iter().find(|e| matches!(e.kind, EntryKind::Publication { .. })).expect("a book")
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/opds").join(name))
            .expect("fixture")
    }

    /// One acquisition link in OPDS 2 shape: the kind in `type`, the
    /// file's MIME in `properties.indirectAcquisition`.
    fn acq(href: &str, mime: &str) -> String {
        format!(
            r#"{{"href":"{href}","type":"http://opds-spec.org/type/acquisition/open-access","properties":{{"indirectAcquisition":[{{"type":"{mime}"}}]}}}}"#
        )
    }

    #[test]
    fn komga_fixture() {
        let atom = super::super::atom::parse(
            &fixture("komga.opds.xml"),
            "http://192.168.1.40:25600/opds/v1.2/series/abc/books",
            None,
        )
        .unwrap();
        let json =
            parse(&fixture("komga.opds.json"), "http://192.168.1.40:25600/opds/v2/series/abc/books", None).unwrap();

        // Shared fields: the two parsers give the same model.
        assert_eq!(json.title, atom.title);
        assert_eq!(json.total, atom.total);
        assert_eq!(json.next, atom.next);
        assert_eq!(json.previous, atom.previous);
        assert_eq!(json.up, atom.up);
        assert_eq!(json.start, atom.start);
        assert_eq!(json.entries.len(), atom.entries.len());
        assert_eq!(json.entries, atom.entries);

        let atom_book = only_book(&atom);
        let json_book = only_book(&json);
        assert_eq!(json_book.id, atom_book.id);
        assert_eq!(json_book.title, atom_book.title);
        assert_eq!(json_book.authors, atom_book.authors);
        assert_eq!(json_book.language, atom_book.language);
        assert_eq!(json_book.series, atom_book.series);
        assert_eq!(json_book.cover, atom_book.cover);
        assert_eq!(json_book.thumbnail, atom_book.thumbnail);
        assert_eq!(json_book.acquisitions(), atom_book.acquisitions());
        let nav = json.entries.iter().find(|e| e.navigation_href().is_some()).expect("nav");
        assert_eq!(nav.navigation_href(), atom.entries[0].navigation_href());

        // OPDS-2-only checks: its search spelling, CBZ via wrapper, lone image.
        assert!(json.title.contains("Saga"), "{}", json.title);
        assert_eq!(json_book.title, "Saga");
        assert_eq!(json_book.authors, ["Vaughan, Brian K.", "Staples, Fiona"]);
        assert!(json_book.acquisitions()[0].downloadable(), "{:?}", json_book.acquisitions());
        assert_eq!(json_book.acquisitions()[0].format, Some(BookFormat::Comic));
        assert_eq!(json_book.acquisitions()[0].length, Some(52428800));
        assert!(json_book.thumbnail.is_some() && json_book.cover == json_book.thumbnail, "{json_book:?}");
        match &json.search {
            Some(Search::Template(t)) => {
                assert_eq!(
                    t.search_url("saga").as_deref(),
                    Some("http://192.168.1.40:25600/opds/v2/search?query=saga")
                );
            }
            other => panic!("search: {other:?}"),
        }
    }

    #[test]
    fn standard_ebooks_fixture_matches_its_atom_twin() {
        let atom = super::super::atom::parse(
            &fixture("standard-ebooks.opds.xml"),
            "https://standardebooks.org/feeds/opds/new-releases",
            None,
        )
        .unwrap();
        let json =
            parse(&fixture("standard-ebooks.opds.json"), "https://standardebooks.org/feeds/opds/new-releases", None)
                .unwrap();
        let atom_book = only_book(&atom);
        let json_book = only_book(&json);
        assert_eq!(json_book.title, atom_book.title);
        assert_eq!(json_book.authors, atom_book.authors);
        assert_eq!(json_book.language, atom_book.language);
        assert_eq!(json_book.summary, atom_book.summary);
        let hrefs: Vec<_> = json_book.acquisitions().iter().map(|a| a.href.as_str()).collect();
        assert!(hrefs.iter().any(|h| h.ends_with("example.epub")), "{hrefs:?}");
        assert!(!hrefs.iter().any(|h| h.contains("kepub")), "{hrefs:?}");
        assert!(json_book.acquisitions().iter().any(|a| a.format.is_none() && !a.downloadable()));
        assert_eq!(json_book.cover, atom_book.cover.clone());
        assert_eq!(json_book.thumbnail, atom_book.thumbnail.clone());
    }

    #[test]
    fn calibre_fixture_matches_its_atom_twin() {
        let atom = super::super::atom::parse(
            &fixture("calibre.opds.xml"),
            "http://192.168.1.20:8080/opds/category/authors/x",
            None,
        )
        .unwrap();
        let json =
            parse(&fixture("calibre.opds.json"), "http://192.168.1.20:8080/opds/category/authors/x", None).unwrap();
        let atom_book = only_book(&atom);
        let json_book = only_book(&json);
        assert_eq!(json_book.title, atom_book.title);
        assert_eq!(json_book.authors, atom_book.authors);
        assert_eq!(json.next, atom.next);
        assert_eq!(json.up, atom.up);
        match &json.search {
            Some(Search::Template(t)) => {
                assert_eq!(t.search_url("dune").as_deref(), Some("http://192.168.1.20:8080/opds/search/dune"));
            }
            other => panic!("search: {other:?}"),
        }
        assert_eq!(json.entries.len(), atom.entries.len());
        assert!(json.entries[0].navigation_href().is_some(), "{:?}", json.entries[0]);
        let formats: Vec<_> = json_book.acquisitions().iter().map(|a| a.format).collect();
        assert_eq!(formats, [Some(BookFormat::Epub), Some(BookFormat::Pdf)], "{formats:?}");
        assert_eq!(json_book.acquisitions()[0].length, Some(123456));
        assert_eq!(json_book.cover, atom_book.cover);
        assert_eq!(json_book.thumbnail, atom_book.thumbnail);
    }

    #[test]
    fn parser_choice_by_type_and_by_body() {
        let atom_body = br#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><entry><id>1</id><title>B</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="b.epub"/></entry></feed>"#;
        let json_body = format!(
            r#"{{"metadata":{{"title":"J"}},"publications":[{{"metadata":{{"title":"B","identifier":"urn:b"}},"links":[{}]}}]}}"#,
            acq("b.epub", "application/epub+zip")
        );
        // By type, each way.
        assert_eq!(parse_any(atom_body, BASE, "application/atom+xml").unwrap().title, "T");
        assert_eq!(parse_any(json_body.as_bytes(), BASE, "application/opds+json").unwrap().title, "J");
        assert_eq!(parse_any(json_body.as_bytes(), BASE, "application/opds+json; charset=utf-8").unwrap().title, "J");
        // By body, when the type says neither.
        assert_eq!(parse_any(atom_body, BASE, "").unwrap().title, "T");
        assert_eq!(parse_any(json_body.as_bytes(), BASE, "").unwrap().title, "J");
        assert_eq!(
            parse_any(b"  \n\t{\"metadata\":{\"title\":\"W\"},\"navigation\":[]}", BASE, "text/plain").unwrap().title,
            "W"
        );
        // The HTTP charset reaches the Atom parser (not the whole
        // Content-Type), here with no XML declaration to fall back on.
        let mut cp1251_body = b"<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>".to_vec();
        cp1251_body.extend_from_slice(&[0xCA, 0xE0, 0xF2, 0xE0, 0xEB, 0xEE, 0xE3]);
        cp1251_body.extend_from_slice(b"</title><entry><id>1</id><title>Book</title></entry></feed>");
        assert_eq!(
            parse_any(&cp1251_body, BASE, "application/atom+xml; charset=windows-1251").unwrap().title,
            "Каталог"
        );
        assert_eq!(parse_any(&cp1251_body, BASE, "text/plain; charset=windows-1251").unwrap().title, "Каталог");
        // In JSON a BOM outranks the HTTP charset.
        let mut bom_body = vec![0xEF, 0xBB, 0xBF];
        bom_body.extend_from_slice(json_body.as_bytes());
        assert_eq!(parse_any(&bom_body, BASE, "application/opds+json; charset=windows-1251").unwrap().title, "J");
        // A JSON object that is not a feed, and an HTML body, fail.
        assert!(parse_any(br#"{"error":"nope"}"#, BASE, "application/opds+json").is_err());
        assert!(parse_any(b"<html>login</html>", BASE, "").is_err());
        assert!(parse_any(b"plain text", BASE, "").is_err());
    }

    #[test]
    fn caps_hold_and_entries_truncate() {
        let mut pubs = String::from(r#"{"metadata":{"title":"Big"},"publications":[{"metadata":{"title":""#);
        pubs.push_str(&"é".repeat(400));
        pubs.push_str(r#"","contributors":[{"name":""#);
        pubs.push_str(&"a".repeat(600));
        pubs.push_str(r#""}]},"links":[{"href":"b0.epub","type":"http://opds-spec.org/type/acquisition/open-access","properties":{"indirectAcquisition":[{"type":"application/epub+zip"}]}}]}"#);
        for i in 1..=ENTRY_LIMIT {
            pubs.push_str(&format!(
                r#",{{"metadata":{{"title":"B{i}"}},"links":[{}]}}"#,
                acq(&format!("b{i}.epub"), "application/epub+zip")
            ));
        }
        pubs.push_str("]}");
        let feed = parse_str(&pubs);
        assert_eq!(feed.entries.len(), ENTRY_LIMIT);
        assert!(feed.truncated);
        assert!(
            feed.entries[0].title.len() <= FIELD_LIMIT
                && feed.entries[0].title.is_char_boundary(feed.entries[0].title.len())
        );
        assert!(feed.entries[0].authors[0].len() <= FIELD_LIMIT);

        // Oversized body, over-deep nesting, over-node document.
        assert!(parse(&vec![b'x'; FEED_LIMIT as usize + 1], BASE, None).is_err());
        let deep = format!("{{\"metadata\":{{\"title\":{}}},\"publications\":[]}}", nested_json(DEPTH_LIMIT));
        assert!(parse(deep.as_bytes(), BASE, None).is_err());
        let deep_ok = format!("{{\"metadata\":{{\"title\":{}}},\"navigation\":[]}}", nested_json(4));
        assert!(parse(deep_ok.as_bytes(), BASE, None).is_ok());
        let many = format!(
            "{{\"metadata\":{{\"title\":\"T\"}},\"publications\":[{}]}}",
            (0..NODES_LIMIT).map(|_| r#"{"metadata":{"title":"x"},"links":[]}"#).collect::<Vec<_>>().join(",")
        );
        assert!(parse(many.as_bytes(), BASE, None).is_err());
        let many_ok = format!(
            "{{\"metadata\":{{\"title\":\"T\"}},\"publications\":[{}]}}",
            (0..200).map(|_| r#"{"metadata":{"title":"x"},"links":[]}"#).collect::<Vec<_>>().join(",")
        );
        assert!(parse(many_ok.as_bytes(), BASE, None).is_ok());

        // The final URL and one retained href obey the URL cap.
        let long_base = format!("http://x/{}/", "a".repeat(URL_LIMIT - "http://x//".len()));
        assert!(parse(b"{\"metadata\":{\"title\":\"T\"},\"navigation\":[]}", &long_base, None).is_ok());
        assert!(parse(b"{\"metadata\":{\"title\":\"T\"},\"navigation\":[]}", &format!("{long_base}x"), None).is_err());
        let long_href = format!(
            "{{\"metadata\":{{\"title\":\"T\"}},\"navigation\":[{{\"title\":\"S\",\"href\":\"{}\"}}]}}",
            "a".repeat(URL_LIMIT)
        );
        assert!(parse(long_href.as_bytes(), BASE, None).is_err());
    }

    /// A JSON value built of `n` nested single-key objects around `"x"`.
    fn nested_json(n: usize) -> String {
        let mut out = String::from("\"x\"");
        for _ in 0..n {
            out = format!("{{\"a\":{out}}}");
        }
        out
    }

    #[test]
    fn kepub_and_indirect_rules_match_atom() {
        let open = "http://opds-spec.org/type/acquisition/open-access";
        let nested = |href: &str, outer: &str| {
            format!(
                r#"{{"href":"{href}","type":"{open}","properties":{{"indirectAcquisition":[{{"type":"{outer}","properties":{{"indirectAcquisition":[{{"type":"application/epub+zip"}}]}}}}]}}}}"#
            )
        };
        let bare = |href: &str| format!(r#"{{"href":"{href}","type":"{open}"}}"#);
        let body = format!(
            r#"{{"metadata":{{"title":"T"}},"publications":[
                {{"metadata":{{"title":"A","identifier":"urn:a"}},"links":[{},{}]}},
                {{"metadata":{{"title":"B","identifier":"urn:b"}},"links":[{},{},{},{},{},{{"href":"buy.epub","type":"http://opds-spec.org/type/acquisition/buy","properties":{{"indirectAcquisition":[{{"type":"application/epub+zip"}}]}}}}]}}]}}"#,
            acq("a.kepub.epub", "application/kepub+zip"),
            acq("a.epub", "application/epub+zip"),
            nested("licence.acsm", "application/vnd.adobe.acsm+xml"),
            acq("inner.bin", "application/octet-stream"),
            bare("plain.epub"),
            bare("mystery.bin"),
            bare("story.pdf"),
        );
        let feed = parse_str(&body);
        let by_id = |id: &str| feed.entries.iter().find(|e| e.id == id).expect("book");
        let a = by_id("urn:a");
        assert_eq!(a.acquisitions().len(), 1, "{:?}", a.acquisitions());
        assert_eq!(a.acquisitions()[0].href, "http://192.168.1.20:8080/a.epub");
        let b = by_id("urn:b");
        let got: Vec<_> = b.acquisitions().iter().map(|x| (x.href.as_str(), x.format, x.access)).collect();
        assert_eq!(got.len(), 6, "{got:?}");
        // `.acsm` outer type: never the inner EPUB's format, and Other.
        assert_eq!(got[0].1, None);
        assert_eq!(got[0].2, Access::Other);
        // An octet-stream outer type borrows no inner type: the href
        // decides the format (`.bin`: none), and the wrapper makes it Other.
        assert_eq!(got[1].1, None);
        assert_eq!(got[1].2, Access::Other);
        // No wrapper: the href's extension decides.
        assert_eq!(got[2].1, Some(BookFormat::Epub));
        assert_eq!(got[3].1, None);
        assert_eq!(got[4].1, Some(BookFormat::Pdf));
        // Buy keeps its format but is not downloadable.
        assert_eq!(got[5].1, Some(BookFormat::Epub));
        assert_eq!(got[5].2, Access::Other);
        assert!(!b.acquisitions()[5].downloadable());
    }

    #[test]
    fn same_acquisition_rules_give_same_links_in_atom_and_json() {
        // One table over both parsers: each row is a sequence of
        // (href, outer MIME, wrapped) links for one book, spelled
        // in Atom (the outer MIME is the link's `type`; the wrapper
        // a child naming an EPUB inside, which is never read) and
        // in JSON (an unwrapped MIME is the link's `type` beside an
        // open-access `rel`; a wrapped link's outer MIME is its
        // first `indirectAcquisition` entry's, beside an
        // open-access `type`). The same acquisition rules must give
        // the same links from both.
        type LinkCase = (&'static str, &'static str, bool);
        type ExpectedLink = (&'static str, Option<BookFormat>, Access);
        type Case = (Vec<LinkCase>, Vec<ExpectedLink>);
        let epub = Some(BookFormat::Epub);
        let pdf = Some(BookFormat::Pdf);
        let cases: Vec<Case> = vec![
            (vec![("a.epub", "application/epub+zip", false)], vec![("a.epub", epub, Access::Free)]),
            (
                vec![("params.epub", "application/epub+zip; charset=utf-8", false)],
                vec![("params.epub", epub, Access::Free)],
            ),
            (vec![("wrapped.epub", "application/epub+zip", true)], vec![("wrapped.epub", epub, Access::Free)]),
            (vec![("wrapped.pdf", "application/pdf", true)], vec![("wrapped.pdf", pdf, Access::Free)]),
            (vec![("book.acsm", "application/vnd.adobe.acsm+xml", true)], vec![("book.acsm", None, Access::Other)]),
            (vec![("book.azw3", "application/x-mobipocket-ebook", false)], vec![("book.azw3", None, Access::Free)]),
            (vec![("book.azw3", "application/x-mobipocket-ebook", true)], vec![("book.azw3", None, Access::Other)]),
            (vec![("licence.epub", "application/octet-stream", true)], vec![("licence.epub", epub, Access::Other)]),
            (vec![("licence.bin", "application/octet-stream", true)], vec![("licence.bin", None, Access::Other)]),
            (vec![("story.pdf", "application/octet-stream", false)], vec![("story.pdf", pdf, Access::Free)]),
            (vec![("plain.epub", "", true)], vec![("plain.epub", epub, Access::Free)]),
            (vec![("plain.epub", "", false)], vec![("plain.epub", epub, Access::Free)]),
            (vec![("mystery.bin", "", false)], vec![("mystery.bin", None, Access::Free)]),
            (vec![("a.kepub.epub", "application/kepub+zip", false)], vec![("a.kepub.epub", epub, Access::Free)]),
            (
                vec![("a.kepub.epub", "application/kepub+zip", false), ("a.epub", "application/epub+zip", false)],
                vec![("a.epub", epub, Access::Free)],
            ),
            (
                vec![("a.epub", "application/epub+zip", false), ("a.kepub.epub", "application/kepub+zip", false)],
                vec![("a.epub", epub, Access::Free)],
            ),
            (
                vec![("a.kepub.epub", "application/kepub+zip", true), ("a.epub", "application/epub+zip", true)],
                vec![("a.epub", epub, Access::Free)],
            ),
            (
                vec![
                    ("a.pdf", "application/pdf", false),
                    ("a.kepub.epub", "application/kepub+zip", false),
                    ("a.epub", "application/epub+zip", false),
                ],
                vec![("a.pdf", pdf, Access::Free), ("a.epub", epub, Access::Free)],
            ),
        ];
        let atom_link = |&(href, mime, wrapped): &LinkCase| {
            let ty = if mime.is_empty() { String::new() } else { format!(" type=\"{mime}\"") };
            if wrapped {
                format!(
                    "<link rel=\"http://opds-spec.org/acquisition\"{ty} href=\"{href}\"><opds:indirectAcquisition type=\"application/epub+zip\"/></link>"
                )
            } else {
                format!("<link rel=\"http://opds-spec.org/acquisition\"{ty} href=\"{href}\"/>")
            }
        };
        let open = "http://opds-spec.org/type/acquisition/open-access";
        let json_link = |&(href, mime, wrapped): &LinkCase| {
            if wrapped {
                let outer = if mime.is_empty() { "{}".to_owned() } else { format!("{{\"type\":\"{mime}\"}}") };
                format!(
                    "{{\"href\":\"{href}\",\"type\":\"{open}\",\"properties\":{{\"indirectAcquisition\":[{outer}]}}}}"
                )
            } else if mime.is_empty() {
                format!("{{\"href\":\"{href}\",\"type\":\"{open}\"}}")
            } else {
                format!(
                    "{{\"href\":\"{href}\",\"rel\":\"http://opds-spec.org/acquisition/open-access\",\"type\":\"{mime}\"}}"
                )
            }
        };
        let got = |book: &Entry| -> Vec<(String, Option<BookFormat>, Access)> {
            book.acquisitions().iter().map(|a| (a.href.clone(), a.format, a.access)).collect()
        };
        for (index, (links, expected)) in cases.iter().enumerate() {
            let expected: Vec<(String, Option<BookFormat>, Access)> = expected
                .iter()
                .map(|&(href, format, access)| (format!("http://192.168.1.20:8080/{href}"), format, access))
                .collect();
            let atom_body = format!(
                r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom" xmlns:opds="http://opds-spec.org/2010/catalog"><title>T</title><entry><id>1</id><title>B</title>{}</entry></feed>"#,
                links.iter().map(&atom_link).collect::<Vec<_>>().join("")
            );
            let atom = super::super::atom::parse(atom_body.as_bytes(), BASE, None).expect("atom feed");
            assert_eq!(got(only_book(&atom)), expected, "atom case {index}: {links:?}");
            let mut json_body = String::from(
                r#"{"metadata":{"title":"T"},"publications":[{"metadata":{"title":"B","identifier":"urn:b"},"links":["#,
            );
            json_body.push_str(&links.iter().map(&json_link).collect::<Vec<_>>().join(","));
            json_body.push_str("]}]}");
            let json = parse_str(&json_body);
            assert_eq!(got(only_book(&json)), expected, "json case {index}: {links:?}");
        }
    }

    #[test]
    fn buy_sample_and_open_access_types_map_to_access() {
        let kind = |k: &str| {
            format!(
                r#"{{"href":"{k}.epub","type":"http://opds-spec.org/type/acquisition/{k}","properties":{{"indirectAcquisition":[{{"type":"application/epub+zip"}}]}}}}"#
            )
        };
        let body = format!(
            r#"{{"metadata":{{"title":"T"}},"publications":[{{"metadata":{{"title":"B","identifier":"urn:b"}},"links":[{},{},{},{},{}]}}]}}"#,
            kind("buy"),
            kind("borrow"),
            kind("subscribe"),
            kind("sample"),
            kind("open-access")
        );
        let feed = parse_str(&body);
        let book = only_book(&feed);
        let got: Vec<_> = book.acquisitions().iter().map(|a| a.access).collect();
        assert_eq!(got, [Access::Other, Access::Other, Access::Other, Access::Sample, Access::Free], "{got:?}");
        assert!(!book.acquisitions()[0].downloadable());
        assert!(book.acquisitions()[3].downloadable() && book.acquisitions()[4].downloadable());
    }

    #[test]
    fn groups_flatten_in_order_and_paging_links() {
        let body = format!(
            r#"{{"metadata":{{"title":"G","numberOfItems":9}},"links":[
                {{"href":"next2","type":"http://opds-spec.org/type/page/next"}},
                {{"href":"prev2","type":"http://opds-spec.org/type/page/previous"}},
                {{"href":"up2","type":"http://opds-spec.org/type/page/up"}},
                {{"href":"start2","type":"http://opds-spec.org/type/page/start"}},
                {{"href":"/s?q={{query}}","type":"http://opds-spec.org/type/search","templated":true}}],
               "navigation":[{{"title":"Nav0","href":"n0"}}],
               "publications":[{{"metadata":{{"title":"Pub0","identifier":"urn:p0"}},"links":[{}]}}],
               "groups":[{{"metadata":{{"title":"Grp"}},"publications":[{{"metadata":{{"title":"Pub1","identifier":"urn:p1"}},"links":[{}]}}],"navigation":[{{"title":"Nav1","href":"n1"}}]}}]}}"#,
            acq("p0.epub", "application/epub+zip"),
            acq("p1.epub", "application/epub+zip")
        );
        let feed = parse_str(&body);
        assert_eq!(feed.next.as_deref(), Some("http://192.168.1.20:8080/next2"));
        assert_eq!(feed.previous.as_deref(), Some("http://192.168.1.20:8080/prev2"));
        assert_eq!(feed.up.as_deref(), Some("http://192.168.1.20:8080/up2"));
        assert_eq!(feed.start.as_deref(), Some("http://192.168.1.20:8080/start2"));
        assert_eq!(feed.total, Some(9));
        match &feed.search {
            Some(Search::Template(t)) => {
                assert_eq!(t.search_url("x").as_deref(), Some("http://192.168.1.20:8080/s?q=x"))
            }
            other => panic!("search: {other:?}"),
        }
        let titles: Vec<_> = feed.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Nav0", "Pub0", "Pub1", "Nav1"], "{titles:?}");
    }

    #[test]
    fn standard_acquisition_rels_never_read_as_free_downloads() {
        // The standard spellings: `rel` carries the kind (bare or URI
        // form), the MIME is readable, the href ends in `.epub` —
        // none of it makes a buy/borrow/subscribe/sample a full free
        // download, and missing-MIME sample/buy links still resolve
        // their format from the href where appropriate.
        let body = r#"{"metadata":{"title":"T"},"publications":[
            {"metadata":{"title":"B","identifier":"urn:std"},"links":[
                {"href":"free.pdf","rel":"download","type":"application/pdf"},
                {"href":"sample.epub","rel":"preview","type":"application/epub+zip"},
                {"href":"buy.epub","rel":"buy","type":"application/epub+zip","properties":{"price":{"currency":"USD","value":4.99}}},
                {"href":"borrow.epub","rel":"http://opds-spec.org/acquisition/borrow","type":"application/epub+zip"},
                {"href":"sub.pdf","rel":"http://opds-spec.org/acquisition/subscribe","type":"application/pdf"},
                {"href":"sample2.epub","rel":"http://opds-spec.org/acquisition/sample"},
                {"href":"buy2.epub","rel":"http://opds-spec.org/acquisition/buy"},
                {"href":"plain.epub","rel":"acquisition","type":"application/epub+zip"},
                {"href":"bare.epub","rel":"http://opds-spec.org/acquisition","type":"application/epub+zip"},
                {"href":"both.epub","rel":"buy","type":"http://opds-spec.org/type/acquisition/open-access","properties":{"indirectAcquisition":[{"type":"application/epub+zip"}]}},
                {"href":"arr.epub","rel":["download","preview"],"type":"application/epub+zip"},
                {"href":"mystery.bin","rel":"download"}
            ]}]}"#;
        let feed = parse_str(body);
        let book = only_book(&feed);
        let got: Vec<_> =
            book.acquisitions().iter().map(|a| (a.href.as_str(), a.format, a.access, a.downloadable())).collect();
        assert_eq!(
            got,
            [
                ("http://192.168.1.20:8080/free.pdf", Some(BookFormat::Pdf), Access::Free, true),
                ("http://192.168.1.20:8080/sample.epub", Some(BookFormat::Epub), Access::Sample, true),
                ("http://192.168.1.20:8080/buy.epub", Some(BookFormat::Epub), Access::Other, false),
                ("http://192.168.1.20:8080/borrow.epub", Some(BookFormat::Epub), Access::Other, false),
                ("http://192.168.1.20:8080/sub.pdf", Some(BookFormat::Pdf), Access::Other, false),
                ("http://192.168.1.20:8080/sample2.epub", Some(BookFormat::Epub), Access::Sample, true),
                ("http://192.168.1.20:8080/buy2.epub", Some(BookFormat::Epub), Access::Other, false),
                ("http://192.168.1.20:8080/plain.epub", Some(BookFormat::Epub), Access::Free, true),
                ("http://192.168.1.20:8080/bare.epub", Some(BookFormat::Epub), Access::Free, true),
                ("http://192.168.1.20:8080/both.epub", Some(BookFormat::Epub), Access::Other, false),
                ("http://192.168.1.20:8080/arr.epub", Some(BookFormat::Epub), Access::Sample, true),
                ("http://192.168.1.20:8080/mystery.bin", None, Access::Free, false),
            ],
            "{got:?}"
        );
    }

    #[test]
    fn spec_shaped_feed_search_paging_author_and_images() {
        // The spec's own shapes (§§2.2, 3, 4, 5.2, 5.3): `search{?query}`,
        // a `["first","previous"]` rel array, `itemsPerPage`/`currentPage`
        // paging, the enhanced `author` object alongside plain strings,
        // and covers spelled only by MIME.
        let body = r#"{"metadata":{"title":"P","numberOfItems":5678,"itemsPerPage":50,"currentPage":2},
        "links":[
            {"rel":"search","href":"search{?query}","type":"application/opds+json","templated":true},
            {"rel":["first","previous"],"href":"https://example.com/?page=1","type":"application/opds+json"},
            {"rel":"next","href":"https://example.com/?page=3","type":"application/opds+json"}
        ],
        "publications":[
            {"metadata":{"@type":"http://schema.org/Book","title":"A Journey into the Center of the Earth",
                "author":{"name":"Jules Verne","identifier":"http://isni.org/isni/0000000121400562"},
                "translator":"Frederick Amadeus Malleson","language":"en",
                "description":"<p>The <i>story</i> &amp; more.</p>",
                "belongsTo":{"series":{"name":"The Extraordinary Voyages","position":3}}},
             "links":[
                {"rel":"self","href":"http://example.org/publication.json","type":"application/opds-publication+json"},
                {"rel":"download","href":"http://example.org/file.epub","type":"application/epub+zip"}
             ],
             "images":[
                {"href":"http://example.org/cover.jpg","type":"image/jpeg","height":1400,"width":800},
                {"href":"http://example.org/cover-small.jpg","type":"image/jpeg","height":700,"width":400}
             ]},
            {"metadata":{"title":"Plain Author","author":"Herman Melville","language":"en"},
             "links":[{"href":"moby.epub","rel":"download"}],
             "images":[{"href":"http://example.org/plain.png","type":"image/png"}]},
            {"metadata":{"title":"Array Authors","author":[{"name":"One"},{"name":"Two"}],"language":"en"},
             "links":[{"href":"arr.epub","rel":"download"}]},
            {"metadata":{"title":"Contributors Win","contributors":[{"name":"Listed"}],"author":"Ignored","language":"en"},
             "links":[{"href":"listed.epub","rel":"download"}]}
        ]}"#;
        let feed = parse_str(body);
        assert_eq!(feed.previous.as_deref(), Some("https://example.com/?page=1"));
        assert_eq!(feed.next.as_deref(), Some("https://example.com/?page=3"));
        assert_eq!(feed.total, Some(5678));
        assert_eq!(feed.per_page, Some(50));
        assert_eq!(feed.start_index, Some(51));
        match &feed.search {
            Some(Search::Template(t)) => {
                assert_eq!(t.search_url("moby dick").as_deref(), Some("http://192.168.1.20:8080/search?moby%20dick"))
            }
            other => panic!("search: {other:?}"),
        }
        let by_title = |title: &str| feed.entries.iter().find(|e| e.title == title).expect("book");
        let journey = by_title("A Journey into the Center of the Earth");
        assert_eq!(journey.authors, ["Jules Verne"]);
        assert_eq!(journey.series.as_deref(), Some("The Extraordinary Voyages"));
        assert_eq!(journey.summary.as_deref(), Some("<p>The <i>story</i> &amp; more.</p>"));
        assert_eq!(journey.cover.as_deref(), Some("http://example.org/cover.jpg"));
        assert_eq!(journey.thumbnail.as_deref(), Some("http://example.org/cover.jpg"));
        let acq = journey.acquisitions();
        assert_eq!(acq.len(), 1, "{acq:?}");
        assert_eq!(acq[0].format, Some(BookFormat::Epub));
        assert_eq!(acq[0].access, Access::Free);
        assert!(acq[0].downloadable());
        let plain = by_title("Plain Author");
        assert_eq!(plain.authors, ["Herman Melville"]);
        assert_eq!(plain.cover.as_deref(), Some("http://example.org/plain.png"));
        assert_eq!(plain.thumbnail.as_deref(), Some("http://example.org/plain.png"));
        assert!(plain.acquisitions()[0].downloadable());
        assert_eq!(by_title("Array Authors").authors, ["One", "Two"]);
        assert_eq!(by_title("Contributors Win").authors, ["Listed"]);
    }

    #[test]
    fn a_plain_description_stays_plain_text() {
        // A description with no markup is text: kept as written (the
        // sheet's `synopsis_html` paragraphs it), where a literal
        // `<`/`&` in markup-shaped text stays markup — never escaped
        // a second time into `&lt;`/`&amp;amp;`.
        let body = r#"{"metadata":{"title":"T"},"publications":[
            {"metadata":{"title":"B","identifier":"urn:b","description":"One & two\n\nNext 1 < 2."},"links":[{"href":"b.epub"}]},
            {"metadata":{"title":"C","identifier":"urn:c","description":"<p>Hi &amp; bye</p>"},"links":[{"href":"c.epub"}]}
        ]}"#;
        let feed = parse_str(body);
        assert_eq!(
            feed.entries[0].summary.as_deref(),
            Some("One & two\n\nNext 1 < 2."),
            "{:?}",
            feed.entries[0].summary
        );
        assert_eq!(feed.entries[1].summary.as_deref(), Some("<p>Hi &amp; bye</p>"));
    }
}
