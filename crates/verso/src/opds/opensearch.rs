//! Search templates (OpenSearch 1.1): an Atom `rel="search"` link may
//! already be a template (`/opds/search/{searchTerms}`), or it may point
//! at an OpenSearch description whose `Url` elements hold the template.
//! Either way the result is a [`Template`] that fills in the reader's
//! query and builds the search URL. A template with a required parameter
//! Verso can't supply (an unknown one, or a qualified extension one)
//! makes [`Template::search_url`] return `None`, and 🔍 stays hidden.
use super::url;
use anyhow::{Result, ensure};
use quick_xml::Reader;
use quick_xml::events::Event;

/// The most bytes of an OpenSearch description that are read.
pub const DESCRIPTION_LIMIT: u64 = 64 * 1024;
/// The most elements one description may have (the plan's XML cap).
const NODES_LIMIT: usize = 20_000;
/// Deeper nesting than any real description has.
const DEPTH_LIMIT: usize = 64;
/// The most bytes of a search query (the plan's cap).
pub const QUERY_LIMIT: usize = 256;
/// The most bytes of one resolved URL (the plan's cap, as for feed
/// hrefs). A template that resolves or substitutes past it is no
/// search template at all.
const URL_LIMIT: usize = 8 * 1024;

/// A search URL template, as written by the catalogue or its
/// description. Substitution happens in [`Template::search_url`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template(String);

impl Template {
    /// A template taken as-is, for an Atom search link. The caller has
    /// already made it absolute.
    pub fn new(template: &str) -> Self {
        Self(template.trim().to_owned())
    }

    /// The template as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The search URL for `query`: at most [`QUERY_LIMIT`] bytes of it,
    /// cut at a character boundary, percent-encoded. Optional
    /// parameters (`{name?}`) become empty; a required known parameter
    /// takes its OpenSearch default (`startIndex`/`startPage` are `1`
    /// here, or the description's offset where [`parse`] read the
    /// template; `language` is `*`, the encodings are `UTF-8`);
    /// anything else required — including a qualified `{ns:name}` —
    /// returns `None`. `count` has no default, so a required `{count}`
    /// is refused too. A template without `{searchTerms}` (required or
    /// optional) is no search template. Substitution is checked
    /// against [`URL_LIMIT`] as it goes, so a template repeating
    /// `{searchTerms}` cannot expand an encoded query without bound.
    pub fn search_url(&self, query: &str) -> Option<String> {
        let query = &query[..query.floor_char_boundary(QUERY_LIMIT)];
        let encoded = url::encode_query(query);
        let mut out = String::with_capacity(self.0.len().min(URL_LIMIT));
        let mut rest = self.0.as_str();
        let mut has_terms = false;
        while let Some(open) = rest.find('{') {
            push_within(&mut out, &rest[..open])?;
            let close = rest[open + 1..].find('}')?;
            let inside = &rest[open + 1..open + 1 + close];
            let (name, optional) = match inside.strip_suffix('?') {
                Some(name) => (name, true),
                None => (inside, false),
            };
            if name == "searchTerms" {
                has_terms = true;
                push_within(&mut out, &encoded)?;
            } else if !optional {
                // Optional parameters become empty, known or not.
                push_within(&mut out, known_default(name)?)?;
            }
            rest = &rest[open + 1 + close + 1..];
        }
        if !has_terms {
            return None;
        }
        push_within(&mut out, rest)?;
        Some(out)
    }
}

/// Appends `part` only while the result stays within [`URL_LIMIT`],
/// so an oversized expansion is refused without ever being built.
fn push_within(out: &mut String, part: &str) -> Option<()> {
    if out.len() + part.len() > URL_LIMIT {
        return None;
    }
    out.push_str(part);
    Some(())
}

/// The value a required known OpenSearch parameter takes when Verso has
/// none of its own. `count` deliberately has none.
fn known_default(name: &str) -> Option<&'static str> {
    match name {
        "startIndex" | "startPage" => Some("1"),
        "language" => Some("*"),
        "inputEncoding" | "outputEncoding" => Some("UTF-8"),
        _ => None,
    }
}

/// Replaces every `needle` in `template` with `value`, checking
/// [`URL_LIMIT`] as it goes, so a repeated placeholder cannot expand
/// past the cap through an unchecked intermediate. `None` when the
/// result would exceed it. Both arguments are short literals here
/// (a bounded offset and its placeholder), so scanning is linear.
fn replace_checked(template: &str, needle: &str, value: &str) -> Option<String> {
    let mut out = String::with_capacity(template.len().min(URL_LIMIT));
    let mut rest = template;
    while let Some(at) = rest.find(needle) {
        push_within(&mut out, &rest[..at])?;
        push_within(&mut out, value)?;
        rest = &rest[at + needle.len()..];
    }
    push_within(&mut out, rest)?;
    Some(out)
}

/// Folds a description's offsets into its template: every required
/// `{startIndex}` takes `index` and every `{startPage}` takes `page`
/// (each `1` when absent or unusable, per [`offset_usable`]), checked
/// against [`URL_LIMIT`] placeholder by placeholder. Optional
/// `{startIndex?}` forms are left for [`Template::search_url`], which
/// empties them. `None` when the folded template would exceed the cap.
fn apply_offsets(template: &str, index: Option<&str>, page: Option<&str>) -> Option<String> {
    fn offset(value: Option<&str>) -> &str {
        if offset_usable(value) { value.expect("usable offset is present") } else { "1" }
    }
    let with_index = replace_checked(template, "{startIndex}", offset(index))?;
    replace_checked(&with_index, "{startPage}", offset(page))
}

/// Whether a `Url`'s offset is usable: ASCII digits only, and short
/// enough that a URL built from it stays obviously in bounds. Longer
/// or non-numeric offsets fall back to `1` in [`Template::search_url`].
fn offset_usable(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v.len() <= 10 && v.bytes().all(|b| b.is_ascii_digit()))
}

/// Readable as a search at all: a well-formed-enough `{...}` chain with
/// a `searchTerms` (required or optional) somewhere in it, and the raw
/// template itself within [`URL_LIMIT`] — a longer one is refused by
/// any substitution, so it cannot mask a later valid template.
fn usable(template: &str) -> bool {
    if template.len() > URL_LIMIT {
        return false;
    }
    let mut rest = template;
    let mut found = false;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open + 1..].find('}') else { return false };
        let inside = &rest[open + 1..open + 1 + close];
        if inside.strip_suffix('?').unwrap_or(inside) == "searchTerms" {
            found = true;
        }
        rest = &rest[open + 1 + close + 1..];
    }
    found
}

/// Whether `Template::search_url` could fill this template: the
/// `{...}` chain is well-formed, carries `searchTerms`, and every
/// required parameter is one [`known_default`] supplies, or a
/// start offset the description itself provides (within
/// [`offset_usable`]). Optional parameters need nothing.
fn substitutable(template: &str, index_offset: Option<&str>, page_offset: Option<&str>) -> bool {
    if !usable(template) {
        return false;
    }
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let close = rest[open + 1..].find('}').expect("usable checked the chain");
        let inside = &rest[open + 1..open + 1 + close];
        let (name, optional) = match inside.strip_suffix('?') {
            Some(name) => (name, true),
            None => (inside, false),
        };
        if !optional && name != "searchTerms" {
            let known = known_default(name).is_some()
                || (name == "startIndex" && offset_usable(index_offset))
                || (name == "startPage" && offset_usable(page_offset));
            if !known {
                return false;
            }
        }
        rest = &rest[open + 1 + close + 1..];
    }
    true
}

/// The description's search template: the best usable `Url` with
/// `rel` absent or `results` — `application/atom+xml` first, then
/// `application/rss+xml`, then `text/html`, then any other declared
/// type (MIME parameters ignored) — anywhere in the document, first
/// such wins within a rank. A required unknown parameter makes a
/// template unusable, so it cannot mask a later valid one.
/// `SyndicationRight` `closed` means no search, wherever it appears.
/// Templates are made absolute against `base` (the description's
/// final URL) and taken only when the resolved form fits
/// [`URL_LIMIT`]. `None` when the document has no usable template.
pub fn parse(bytes: &[u8], base: &str) -> Result<Option<Template>> {
    ensure!(bytes.len() as u64 <= DESCRIPTION_LIMIT, "OpenSearch description is too large");
    let mut reader = Reader::from_reader(bytes);
    let mut stack: Vec<String> = Vec::new();
    let mut nodes = 0usize;
    let mut root = false;
    let mut closed = false;
    let mut chosen: Option<(u8, String, Option<String>, Option<String>)> = None;
    loop {
        let event = reader.read_event()?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                nodes += 1;
                // An element at depth D occupies stack index D-1, so
                // exactly DEPTH_LIMIT nested elements are allowed:
                // the (DEPTH_LIMIT+1)-th is refused.
                ensure!(nodes <= NODES_LIMIT && stack.len() < DEPTH_LIMIT, "OpenSearch description is too complex");
                let name = local_name(e.name().as_ref());
                if stack.is_empty() {
                    ensure!(!root && name == "OpenSearchDescription", "not an OpenSearch description");
                    root = true;
                }
                if stack.len() == 1 && name == "Url" {
                    let mut ty = None;
                    let mut rel = None;
                    let mut template = None;
                    let mut index_offset = None;
                    let mut page_offset = None;
                    for attr in e.attributes() {
                        let attr = attr?;
                        let value = attr
                            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())?
                            .into_owned();
                        match attr.key.as_ref() {
                            b"type" => ty = Some(value),
                            b"rel" => rel = Some(value),
                            b"template" => template = Some(value),
                            b"indexOffset" => index_offset = Some(value),
                            b"pageOffset" => page_offset = Some(value),
                            _ => {}
                        }
                    }
                    let results = rel.as_deref().is_none_or(|r| r.split_whitespace().any(|t| t == "results"));
                    // MIME parameters never change the rank, and Atom
                    // outranks RSS outranks HTML within the usable set.
                    let mime =
                        ty.as_deref().map(|t| t.split(';').next().unwrap_or_default().trim().to_ascii_lowercase());
                    let rank = match mime.as_deref() {
                        Some("application/atom+xml") => 0,
                        Some("application/rss+xml") => 1,
                        Some("text/html") => 2,
                        Some(_) => 3,
                        None => 4,
                    };
                    if results
                        && let Some(template) =
                            template.filter(|t| substitutable(t, index_offset.as_deref(), page_offset.as_deref()))
                        && chosen.as_ref().is_none_or(|(best, _, _, _)| rank < *best)
                    {
                        // Resolve now, so an oversized resolved form
                        // is skipped here rather than chosen.
                        if let Some(resolved) = url::resolve(base, &template).filter(|r| r.len() <= URL_LIMIT) {
                            chosen = Some((rank, resolved, index_offset, page_offset));
                        }
                    }
                }
                if !empty {
                    stack.push(name);
                }
            }
            Event::End(_) => {
                ensure!(!stack.is_empty(), "unexpected XML end in OpenSearch description");
                stack.pop();
            }
            Event::Text(e) => {
                if stack.len() == 2
                    && stack.last().is_some_and(|n| n == "SyndicationRight")
                    && e.xml_content(quick_xml::XmlVersion::Implicit1_0)?.trim().eq_ignore_ascii_case("closed")
                {
                    closed = true;
                }
            }
            Event::DocType(e) => ensure!(!e.contains(&b'['), "OpenSearch description declares entities"),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(root, "not an OpenSearch description");
    ensure!(stack.is_empty(), "unclosed OpenSearch description");
    if closed {
        return Ok(None);
    }
    // Offsets differing from the `1` default are folded in here, each
    // checked against URL_LIMIT; a fold that would exceed it leaves
    // no template rather than an unchecked intermediate.
    Ok(match chosen {
        Some((_, template, index, page)) => apply_offsets(&template, index.as_deref(), page.as_deref()).map(Template),
        None => None,
    })
}

fn local_name(name: &[u8]) -> String {
    String::from_utf8_lossy(name.rsplit(|&b| b == b':').next().unwrap_or_default()).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn description(body: &str) -> Vec<u8> {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/"><ShortName>Example</ShortName><Description>Search the example catalogue.</Description>{body}</OpenSearchDescription>"#
        )
        .into_bytes()
    }

    fn template(body: &str) -> Template {
        parse(&description(body), "http://example.com/osd.xml").unwrap().expect("a template")
    }

    #[test]
    fn calibre_style_atom_template() {
        let t = Template::new("http://192.168.1.10:8080/opds/search/{searchTerms}");
        assert_eq!(
            t.search_url("dune & more").as_deref(),
            Some("http://192.168.1.10:8080/opds/search/dune%20%26%20more")
        );
    }

    #[test]
    fn description_prefers_atom_then_html_then_any_type() {
        let t = template(
            r##"<Url type="text/html" template="http://example.com/search?q={searchTerms}"/><Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}&amp;pw={startPage?}"/><Url type="application/json" template="http://example.com/json?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/feed?q={searchTerms}&pw={startPage?}");
        // With no feed type, HTML wins over the rest.
        let t = template(
            r##"<Url type="application/json" template="http://example.com/json?q={searchTerms}"/><Url type="text/html" template="http://example.com/search?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/search?q={searchTerms}");
    }

    #[test]
    fn suggestions_and_self_urls_are_not_search() {
        let t = template(
            r##"<Url type="application/x-suggestions+json" rel="suggestions" template="http://example.com/suggest?q={searchTerms}"/><Url type="application/opensearchdescription+xml" rel="self" template="http://example.com/osd.xml"/><Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/feed?q={searchTerms}");
    }

    #[test]
    fn closed_syndication_means_no_search() {
        let doc = description(
            r##"<SyndicationRight>closed</SyndicationRight><Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}"/>"##,
        );
        assert_eq!(parse(&doc, "http://example.com/osd.xml").unwrap(), None);
    }

    #[test]
    fn optional_parameters_become_empty() {
        let t = Template::new("http://x/feed?q={searchTerms}&pw={startPage?}&c={example:color?}&lang={unknown?}");
        assert_eq!(t.search_url("a b").as_deref(), Some("http://x/feed?q=a%20b&pw=&c=&lang="));
    }

    #[test]
    fn unknown_required_parameters_are_refused() {
        for template in [
            "http://x/s?q={searchTerms}&f={unknown}",
            "http://x/s?q={searchTerms}&c={count}",
            "http://x/s?q={searchTerms}&c={example:color}",
            "http://x/s?q={searchTerms",
        ] {
            assert_eq!(Template::new(template).search_url("a"), None, "{template}");
        }
    }

    #[test]
    fn known_required_parameters_take_their_defaults() {
        let t = Template::new(
            "http://x/s?q={searchTerms}&i={startIndex}&p={startPage}&l={language}&ie={inputEncoding}&oe={outputEncoding}",
        );
        assert_eq!(t.search_url("x").as_deref(), Some("http://x/s?q=x&i=1&p=1&l=*&ie=UTF-8&oe=UTF-8"));
    }

    #[test]
    fn description_offsets_become_the_defaults() {
        let t = template(
            r##"<Url type="application/atom+xml" indexOffset="0" pageOffset="3" template="http://example.com/s?q={searchTerms}&amp;i={startIndex}&amp;p={startPage}"/>"##,
        );
        assert_eq!(t.search_url("x").as_deref(), Some("http://example.com/s?q=x&i=0&p=3"));
    }

    #[test]
    fn relative_template_resolves_against_the_description_url() {
        let t = template(r##"<Url type="application/atom+xml" template="/search/feed?q={searchTerms}"/>"##);
        assert_eq!(t.as_str(), "http://example.com/search/feed?q={searchTerms}");
    }

    #[test]
    fn no_search_terms_means_no_template() {
        assert_eq!(Template::new("http://x/s?q={title}").search_url("a"), None);
        assert_eq!(
            parse(
                &description(r##"<Url type="application/atom+xml" template="http://example.com/feed"/>"##),
                "http://x/osd.xml"
            )
            .unwrap(),
            None
        );
    }

    #[test]
    fn query_is_capped_at_a_character_boundary() {
        let t = Template::new("http://x/s?q={searchTerms}");
        let long = format!("{}éé", "a".repeat(255));
        // 255 ASCII bytes, then a 2-byte é that would pass the cap.
        let expected = format!("http://x/s?q={}", "a".repeat(255));
        assert_eq!(t.search_url(&long).as_deref(), Some(expected.as_str()));
        let caps = "b".repeat(QUERY_LIMIT);
        assert_eq!(t.search_url(&caps).unwrap().len(), "http://x/s?q=".len() + QUERY_LIMIT);
    }

    #[test]
    fn malformed_descriptions_fail_or_yield_nothing() {
        assert!(parse(b"<html/>", "http://x/").is_err());
        assert!(parse(b"not xml at all", "http://x/").is_err());
        let entities = description(r##"<Url type="application/atom+xml" template="http://x/?q={searchTerms}"/>"##);
        let mut with_doctype = b"<!DOCTYPE OpenSearchDescription [<!ENTITY x 'boom'>]>".to_vec();
        with_doctype.extend(entities);
        assert!(parse(&with_doctype, "http://x/").is_err());
        let huge = vec![b'x'; DESCRIPTION_LIMIT as usize + 1];
        assert!(parse(&huge, "http://x/").is_err());
        let deep = format!("<OpenSearchDescription>{}</OpenSearchDescription>", "<a>".repeat(70));
        assert!(parse(deep.as_bytes(), "http://x/").is_err());
    }

    #[test]
    fn depth_64_parses_and_65_fails_and_unclosed_fails() {
        // Exactly DEPTH_LIMIT nested elements parse (balanced XML);
        // one more fails, and an unclosed root fails outright.
        fn nested(n: usize) -> String {
            format!("<OpenSearchDescription>{}{}</OpenSearchDescription>", "<a>".repeat(n), "</a>".repeat(n))
        }
        assert!(parse(nested(DEPTH_LIMIT - 1).as_bytes(), "http://x/").is_ok(), "64 nested elements");
        assert!(parse(nested(DEPTH_LIMIT).as_bytes(), "http://x/").is_err(), "65 nested elements");
        assert!(parse(b"<OpenSearchDescription>", "http://x/").is_err());
        assert!(
            parse(
                b"<OpenSearchDescription><Url type=\"application/atom+xml\" template=\"http://x/?q={searchTerms}\"/>",
                "http://x/"
            )
            .is_err()
        );
    }

    #[test]
    fn closed_after_url_still_means_no_search() {
        let doc = description(
            r##"<Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}"/><SyndicationRight>closed</SyndicationRight>"##,
        );
        assert_eq!(parse(&doc, "http://example.com/osd.xml").unwrap(), None);
    }

    #[test]
    fn required_unknown_does_not_mask_a_later_valid_template() {
        // A required unknown parameter in the first (Atom) template
        // makes it unusable, so the later HTML template is chosen.
        let t = template(
            r##"<Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}&amp;f={unknown}"/><Url type="text/html" template="http://example.com/search?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/search?q={searchTerms}");
        // Same within one rank: the second Atom template wins.
        let t = template(
            r##"<Url type="application/atom+xml" template="http://example.com/feed?q={searchTerms}&amp;c={count}"/><Url type="application/atom+xml" template="http://example.com/feed2?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/feed2?q={searchTerms}");
    }

    #[test]
    fn mime_parameters_rank_atom_above_rss_above_html() {
        let t = template(
            r##"<Url type="application/rss+xml; charset=utf-8" template="http://example.com/rss?q={searchTerms}"/><Url type="application/atom+xml;profile=opds-catalog" template="http://example.com/atom?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/atom?q={searchTerms}");
        let t = template(
            r##"<Url type="text/html; charset=utf-8" template="http://example.com/html?q={searchTerms}"/><Url type="application/rss+xml" template="http://example.com/rss?q={searchTerms}"/>"##,
        );
        assert_eq!(t.as_str(), "http://example.com/rss?q={searchTerms}");
    }

    #[test]
    fn offsets_are_bounded_and_fold_within_the_limit() {
        // A long or non-numeric offset falls back to 1.
        let t = template(
            r##"<Url type="application/atom+xml" indexOffset="99999999999" pageOffset="abc" template="http://example.com/s?q={searchTerms}&amp;i={startIndex}&amp;p={startPage}"/>"##,
        );
        assert_eq!(t.search_url("x").as_deref(), Some("http://example.com/s?q=x&i=1&p=1"));
        // Repeated placeholders fold once each, checked per
        // placeholder: a template padded near the cap whose folds
        // would pass it yields no template at all.
        let pad = "a".repeat(URL_LIMIT - 40);
        let body = format!(
            r##"<Url type="application/atom+xml" indexOffset="12345" template="http://example.com/s?q={{searchTerms}}&amp;pad={pad}&amp;i={{startIndex}}{{startIndex}}"/>"##
        );
        assert_eq!(parse(&description(&body), "http://example.com/osd.xml").unwrap(), None);
    }

    #[test]
    fn resolved_and_substituted_urls_obey_the_limit() {
        // A template whose resolved form exceeds the cap is skipped,
        // not chosen; the later valid one wins.
        let long = format!("http://example.com/{}/s?q={{searchTerms}}", "a".repeat(URL_LIMIT));
        let body = format!(
            r##"<Url type="application/atom+xml" template="{long}"/><Url type="application/atom+xml" template="http://example.com/ok?q={{searchTerms}}"/>"##
        );
        let t = template(&body);
        assert_eq!(t.as_str(), "http://example.com/ok?q={searchTerms}");
        // Substitution: a repeated {searchTerms} that would expand
        // past the cap is refused, while a single use still works.
        let repeated = format!("http://x/s?q={pad}{{searchTerms}}{{searchTerms}}", pad = "a".repeat(URL_LIMIT - 20));
        assert_eq!(Template::new(&repeated).search_url("hello"), None);
        let single = format!("http://x/s?q={pad}{{searchTerms}}", pad = "a".repeat(URL_LIMIT - 30));
        assert!(Template::new(&single).search_url("hello").is_some());
    }
}
