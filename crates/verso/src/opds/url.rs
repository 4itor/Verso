//! RFC 3986 §5.2 reference resolution, and percent-encoding for query
//! values.
//!
//! Catalogues give hrefs that are often relative (and sometimes carry
//! them under an `xml:base`), so every href is made absolute before use.
//! This is our own resolver rather than the `url` crate: that one brings
//! `idna` and its Unicode tables into the Kindle binary. Resolution is
//! strict (no backward-compatibility loophole for a repeated scheme),
//! and components are kept exactly as written: no case or
//! percent-encoding normalization, only dot-segment removal where
//! §5.2.2 calls for it.
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// The set left unencoded in a query value: everything but the
/// unreserved characters (RFC 3986 §2.3).
const QUERY_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// Percent-encodes `value` for one query component: its UTF-8 octets,
/// with only unreserved characters (`A-Za-z0-9-._~`) left as they are.
pub fn encode_query(value: &str) -> String {
    utf8_percent_encode(value, QUERY_COMPONENT).to_string()
}

/// The parts of a URI reference, split at `scheme:`, `//`, `?` and `#`.
/// `None` is an absent component (its delimiter never appeared), which
/// §5.2 distinguishes from present-but-empty.
struct Parts<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn scheme_of(prefix: &str) -> bool {
    let mut bytes = prefix.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn parse(reference: &str) -> Parts<'_> {
    let (rest, fragment) = match reference.find('#') {
        Some(i) => (&reference[..i], Some(&reference[i + 1..])),
        None => (reference, None),
    };
    let colon = rest.find(':').filter(|&c| rest[..c].find(['/', '?']).is_none() && scheme_of(&rest[..c]));
    let (scheme, rest) = match colon {
        Some(c) => (Some(&rest[..c]), &rest[c + 1..]),
        None => (None, rest),
    };
    let (authority, rest) = if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?']).unwrap_or(after.len());
        (Some(&after[..end]), &after[end..])
    } else {
        (None, rest)
    };
    let (path, query) = match rest.find('?') {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    Parts { scheme, authority, path, query, fragment }
}

/// The §5.2.3 merge: the reference path appended to all but the last
/// segment of the base path (or `/` plus the reference path when the
/// base has an authority and no path).
fn merge(base: &Parts<'_>, path: &str) -> String {
    if base.authority.is_some() && base.path.is_empty() {
        format!("/{path}")
    } else if let Some(i) = base.path.rfind('/') {
        format!("{}{path}", &base.path[..=i])
    } else {
        path.to_owned()
    }
}

/// The §5.2.4 algorithm, on an output buffer plus a borrowed view of
/// the input: advancing that view is linear, where draining a
/// `String` from the front shifts the rest of the path each time and
/// makes slash-heavy paths quadratic.
fn remove_dot_segments(path: &str) -> String {
    fn drop_last(output: &mut String) {
        if let Some(i) = output.rfind('/') {
            output.truncate(i);
        } else {
            output.clear();
        }
    }
    let mut input = path;
    let mut output = String::with_capacity(path.len());
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest;
        } else if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            input = &input[3..];
            drop_last(&mut output);
        } else if input == "/.." {
            input = "/";
            drop_last(&mut output);
        } else if input == "." || input == ".." {
            input = "";
        } else {
            // Move the first segment, with its leading `/` if any.
            let from = usize::from(input.starts_with('/'));
            let end = input[from..].find('/').map_or(input.len(), |i| from + i);
            output.push_str(&input[..end]);
            input = &input[end..];
        }
    }
    output
}

/// Resolves `reference` against `base` (§5.2.2, strict), returning the
/// target URI. Surrounding whitespace is trimmed, as href attributes
/// allow it. `None` when neither side gives the result a scheme: a
/// network-path or relative reference against a schemeless base.
pub fn resolve(base: &str, reference: &str) -> Option<String> {
    let base = parse(base.trim());
    let reference = parse(reference.trim());
    let (scheme, authority, path, query) = if reference.scheme.is_some() {
        (reference.scheme, reference.authority, remove_dot_segments(reference.path), reference.query)
    } else if reference.authority.is_some() {
        (base.scheme, reference.authority, remove_dot_segments(reference.path), reference.query)
    } else if reference.path.is_empty() {
        (base.scheme, base.authority, base.path.to_owned(), reference.query.or(base.query))
    } else if reference.path.starts_with('/') {
        (base.scheme, base.authority, remove_dot_segments(reference.path), reference.query)
    } else {
        let merged = merge(&base, reference.path);
        (base.scheme, base.authority, remove_dot_segments(&merged), reference.query)
    };
    let mut target = String::new();
    target.push_str(scheme?);
    target.push(':');
    if let Some(authority) = authority {
        target.push_str("//");
        target.push_str(authority);
    }
    target.push_str(&path);
    if let Some(query) = query {
        target.push('?');
        target.push_str(query);
    }
    if let Some(fragment) = reference.fragment {
        target.push('#');
        target.push_str(fragment);
    }
    Some(target)
}

/// The base URI as `xml:base` elements redefine it while a feed is
/// walked: the feed's final URL, then each enclosing element's
/// `xml:base` resolved against the one outside it. A value that does
/// not resolve leaves the stack as it was.
#[derive(Clone, Debug)]
pub struct Base {
    stack: Vec<String>,
}

impl Base {
    /// A stack holding only the retrieval (final) URL.
    pub fn new(url: &str) -> Self {
        Self { stack: vec![url.trim().to_owned()] }
    }

    /// The current base: the innermost `xml:base`, or the URL it
    /// resolved against.
    pub fn current(&self) -> &str {
        self.stack.last().map(String::as_str).unwrap_or_default()
    }

    /// Enters an element's `xml:base`.
    pub fn push(&mut self, xml_base: &str) -> bool {
        if let Some(resolved) = resolve(self.current(), xml_base) {
            self.stack.push(resolved);
            return true;
        }
        false
    }

    /// Leaves the element's `xml:base`.
    pub fn pop(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    /// Makes `reference` absolute against the current base.
    pub fn resolve(&self, reference: &str) -> Option<String> {
        resolve(self.current(), reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_3986_section_5_4_examples() {
        let base = "http://a/b/c/d;p?q";
        // §5.4.1, normal examples.
        for (reference, expected) in [
            ("g:h", "g:h"),
            ("g", "http://a/b/c/g"),
            ("./g", "http://a/b/c/g"),
            ("g/", "http://a/b/c/g/"),
            ("/g", "http://a/g"),
            ("//g", "http://g"),
            ("?y", "http://a/b/c/d;p?y"),
            ("g?y", "http://a/b/c/g?y"),
            ("#s", "http://a/b/c/d;p?q#s"),
            ("g#s", "http://a/b/c/g#s"),
            ("g?y#s", "http://a/b/c/g?y#s"),
            (";x", "http://a/b/c/;x"),
            ("g;x", "http://a/b/c/g;x"),
            ("g;x?y#s", "http://a/b/c/g;x?y#s"),
            ("", "http://a/b/c/d;p?q"),
            (".", "http://a/b/c/"),
            ("./", "http://a/b/c/"),
            ("..", "http://a/b/"),
            ("../", "http://a/b/"),
            ("../g", "http://a/b/g"),
            ("../..", "http://a/"),
            ("../../", "http://a/"),
            ("../../g", "http://a/g"),
            // §5.4.2, abnormal examples.
            ("../../../g", "http://a/g"),
            ("../../../../g", "http://a/g"),
            ("/./g", "http://a/g"),
            ("/../g", "http://a/g"),
            ("g.", "http://a/b/c/g."),
            (".g", "http://a/b/c/.g"),
            ("g..", "http://a/b/c/g.."),
            ("..g", "http://a/b/c/..g"),
            ("./../g", "http://a/b/g"),
            ("./g/.", "http://a/b/c/g/"),
            ("g/./h", "http://a/b/c/g/h"),
            ("g/../h", "http://a/b/c/h"),
            ("g;x=1/./y", "http://a/b/c/g;x=1/y"),
            ("g;x=1/../y", "http://a/b/c/y"),
            ("g?y/./x", "http://a/b/c/g?y/./x"),
            ("g?y/../x", "http://a/b/c/g?y/../x"),
            ("g#s/./x", "http://a/b/c/g#s/./x"),
            ("g#s/../x", "http://a/b/c/g#s/../x"),
            // Strict parsing keeps the repeated scheme (§5.4.2's loophole).
            ("http:g", "http:g"),
        ] {
            assert_eq!(resolve(base, reference).as_deref(), Some(expected), "{reference:?}");
        }
    }

    #[test]
    fn catalogue_hrefs_resolve_against_the_feed_url() {
        let feed = "http://192.168.1.10:8080/opds/author/1?page=2";
        assert_eq!(
            resolve(feed, "book.epub?id=1").as_deref(),
            Some("http://192.168.1.10:8080/opds/author/book.epub?id=1")
        );
        assert_eq!(
            resolve(feed, "/opds/search/{searchTerms}").as_deref(),
            Some("http://192.168.1.10:8080/opds/search/{searchTerms}")
        );
        assert_eq!(resolve(feed, "//vault.example/feeds/x.opds").as_deref(), Some("http://vault.example/feeds/x.opds"));
        // An authority with an empty path merges as `/` plus the path.
        assert_eq!(resolve("http://g", "x").as_deref(), Some("http://g/x"));
        // Whitespace around an href is trimmed.
        assert_eq!(resolve(feed, "  next.opds  ").as_deref(), Some("http://192.168.1.10:8080/opds/author/next.opds"));
        // A relative reference against a schemeless base has no target.
        assert_eq!(resolve("opds/feed", "x"), None);
        assert_eq!(resolve("opds/feed", "//cdn.example/x"), None);
    }

    #[test]
    fn xml_base_stacking() {
        let mut base = Base::new("http://a/opds/");
        assert_eq!(base.resolve("books").as_deref(), Some("http://a/opds/books"));
        base.push("author/");
        assert_eq!(base.current(), "http://a/opds/author/");
        assert_eq!(base.resolve("1").as_deref(), Some("http://a/opds/author/1"));
        base.push("../");
        assert_eq!(base.current(), "http://a/opds/");
        base.push("https://cdn.example/x/");
        assert_eq!(base.resolve("c.epub").as_deref(), Some("https://cdn.example/x/c.epub"));
        base.pop();
        assert_eq!(base.current(), "http://a/opds/");
        base.pop();
        base.pop();
        // The retrieval URL is never popped off.
        assert_eq!(base.current(), "http://a/opds/");
        assert_eq!(base.resolve("books").as_deref(), Some("http://a/opds/books"));
    }

    #[test]
    fn query_encoding_keeps_only_unreserved() {
        assert_eq!(
            encode_query("War & Peace: a/b?c=d#e%f+g\"h"),
            "War%20%26%20Peace%3A%20a%2Fb%3Fc%3Dd%23e%25f%2Bg%22h"
        );
        assert_eq!(encode_query("AZaz09-._~"), "AZaz09-._~");
        assert_eq!(encode_query("\u{041a}\u{00f6}ln"), "%D0%9A%C3%B6ln");
    }
}
