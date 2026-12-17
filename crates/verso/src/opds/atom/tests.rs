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
fn content_after_the_feed_is_ignored() {
    // Cloudflare appends its challenge script after `</feed>` (chitanka.info).
    let body = feed_with("") + "<script>if(a&&b){x()}</script>";
    assert_eq!(parse_str(&body).title, "Catalogue");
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
    let mut bytes = b"<!-- encoding=\"windows-1251\" --><feed xmlns=\"http://www.w3.org/2005/Atom\"><title>".to_vec();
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
        parse(&fixture("gutenberg-book.opds.xml"), "https://www.gutenberg.org/ebooks/84.opds", Some("utf-8")).unwrap();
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
    let feed =
        parse(&fixture("gutenberg-search.opds.xml"), "https://www.gutenberg.org/ebooks/search.opds/", Some("utf-8"))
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
    let feed = parse(&fixture("calibre.opds.xml"), "http://192.168.1.20:8080/opds/category/authors/x", None).unwrap();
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
    let feed = parse(&fixture("standard-ebooks.opds.xml"), "https://standardebooks.org/feeds/opds/new-releases", None)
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
    assert!(book.acquisitions().iter().any(|a| a.format.is_none() && !a.downloadable()), "{:?}", book.acquisitions());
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
