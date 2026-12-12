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
    /// optional) is no search template.
    pub fn search_url(&self, query: &str) -> Option<String> {
        let query = &query[..query.floor_char_boundary(QUERY_LIMIT)];
        let encoded = url::encode_query(query);
        let mut out = String::with_capacity(self.0.len() + encoded.len());
        let mut rest = self.0.as_str();
        let mut has_terms = false;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let close = rest[open + 1..].find('}')?;
            let inside = &rest[open + 1..open + 1 + close];
            let (name, optional) = match inside.strip_suffix('?') {
                Some(name) => (name, true),
                None => (inside, false),
            };
            if name == "searchTerms" {
                has_terms = true;
                out.push_str(&encoded);
            } else if !optional {
                // Optional parameters become empty, known or not.
                out.push_str(known_default(name)?);
            }
            rest = &rest[open + 1 + close + 1..];
        }
        if !has_terms {
            return None;
        }
        out.push_str(rest);
        Some(out)
    }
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

/// Readable as a search at all: a well-formed-enough `{...}` chain with
/// a `searchTerms` (required or optional) somewhere in it.
fn usable(template: &str) -> bool {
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

/// A required `{startIndex}`/`{startPage}` in a description template
/// takes the containing `Url`'s offset (`1` when absent or not a
/// number), by rewriting it to that literal before substitution.
fn apply_offsets(template: &str, index: Option<&str>, page: Option<&str>) -> String {
    fn offset(value: Option<&str>) -> &str {
        match value.filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())) {
            Some(v) => v,
            None => "1",
        }
    }
    template.replace("{startIndex}", offset(index)).replace("{startPage}", offset(page))
}

/// The description's search template: the first `application/atom+xml`
/// or `application/rss+xml` `Url` with `rel` absent or `results`, else
/// the first `text/html` one, else the first results one of any type.
/// `SyndicationRight` `closed` means no search. Templates are made
/// absolute against `base` (the description's final URL). `None` when
/// the document has no usable template.
pub fn parse(bytes: &[u8], base: &str) -> Result<Option<Template>> {
    ensure!(bytes.len() as u64 <= DESCRIPTION_LIMIT, "OpenSearch description is too large");
    let mut reader = Reader::from_reader(bytes);
    let mut stack: Vec<String> = Vec::new();
    let mut nodes = 0usize;
    let mut root = false;
    let mut closed = false;
    let mut chosen: Option<(u8, String)> = None;
    loop {
        let event = reader.read_event()?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                nodes += 1;
                ensure!(nodes <= NODES_LIMIT && stack.len() <= DEPTH_LIMIT, "OpenSearch description is too complex");
                let name = local_name(e.name().as_ref());
                if stack.is_empty() {
                    ensure!(!root && name == "OpenSearchDescription", "not an OpenSearch description");
                    root = true;
                }
                if stack.len() == 1 && name == "Url" && !closed {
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
                    let rank = match ty.as_deref() {
                        Some("application/atom+xml") | Some("application/rss+xml") => 0,
                        Some("text/html") => 1,
                        _ => 2,
                    };
                    if results
                        && let Some(template) = template.filter(|t| usable(t))
                        && chosen.as_ref().is_none_or(|(best, _)| rank < *best)
                    {
                        chosen =
                            Some((rank, apply_offsets(&template, index_offset.as_deref(), page_offset.as_deref())));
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
    Ok(chosen.map(|(_, template)| Template(url::resolve(base, &template).unwrap_or(template))))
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
}
