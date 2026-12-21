//! Readest clipping offsets: where a start XPointer falls in its chapter's
//! `<body>`, counted in Unicode code points over every character of the
//! body, whitespace included, outside `<head>`, `<style>`, `<script>`,
//! `<title>` and `<rp>`. Readest takes the match nearest `start_offset`,
//! so a repeated phrase would otherwise be marked at its first occurrence.
//!
//! The EPUB is opened through the bounded reader next door; chapters are
//! parsed iteratively (no recursion the file controls) and at most once per
//! call. A missing or unreadable file, chapter or path simply yields no
//! offsets.
use super::{XML_LIMIT, entry, local, open, package, resolve};
use anyhow::{Context, Result, ensure};
use quick_xml::{Reader, events::Event};
use std::collections::HashMap;
use std::path::Path;

/// The deepest element nesting a chapter may have.
const MAX_DEPTH: usize = 64;
/// The most elements a chapter may have.
const MAX_NODES: usize = 50_000;
/// Elements whose text isn't counted in the body offsets.
const SKIPPED: [&str; 5] = ["head", "style", "script", "title", "rp"];

enum Node {
    Element { name: String, children: Vec<usize> },
    Text(String),
}

struct Chapter {
    nodes: Vec<Node>,
    /// The code-point offset in the body for each node's start.
    offsets: Vec<usize>,
    /// Whether the node's text is outside a skipped element.
    counted: Vec<bool>,
    body: usize,
}

impl Chapter {
    fn new(nodes: Vec<Node>, body: Option<usize>) -> Result<Self> {
        let body = body.context("EPUB chapter has no body")?;
        let mut offsets = vec![0; nodes.len()];
        let mut counted = vec![false; nodes.len()];
        let mut stack = vec![(body, false)];
        let mut next = 0usize;
        while let Some((index, skipped)) = stack.pop() {
            match &nodes[index] {
                Node::Text(text) => {
                    offsets[index] = next;
                    counted[index] = !skipped;
                    if !skipped {
                        next += text.chars().count();
                    }
                }
                Node::Element { name, children } => {
                    offsets[index] = next;
                    let child_skipped = skipped || SKIPPED.contains(&name.as_str());
                    for &child in children.iter().rev() {
                        stack.push((child, child_skipped));
                    }
                }
            }
        }
        Ok(Self { nodes, offsets, counted, body })
    }

    fn resolve(&self, path: &str, text: &str) -> Option<(u32, u32)> {
        let mut steps = Vec::new();
        for token in path.split('/').filter(|token| !token.is_empty()) {
            steps.push(parse_step(token)?);
        }
        let body = match &self.nodes[self.body] {
            Node::Element { .. } => self.body,
            Node::Text(_) => return None,
        };
        let skip = usize::from(matches!(steps.first(), Some(Step::Element { name, .. }) if name == "body"));
        let mut current = Some(body);
        let mut location = self.offsets[body];
        for step in &steps[skip..] {
            match step {
                Step::Element { name, index } => {
                    let Some(element) = current else { break };
                    let Node::Element { children, .. } = &self.nodes[element] else { break };
                    let mut found = children.iter().copied().filter(|&child| {
                        matches!(&self.nodes[child], Node::Element { name: child_name, .. } if child_name == name)
                    });
                    match found.nth(*index - 1) {
                        Some(child) => {
                            current = Some(child);
                            location = self.offsets[child];
                        }
                        None => break,
                    }
                }
                Step::Text { index, offset } => {
                    let Some(element) = current else { break };
                    let Node::Element { children, .. } = &self.nodes[element] else { break };
                    let mut texts =
                        children.iter().copied().filter(|&child| matches!(&self.nodes[child], Node::Text(_)));
                    let Some(node) = texts.nth(*index - 1) else { break };
                    let base = self.offsets[node];
                    if !self.counted[node] {
                        location = base;
                    } else if let Node::Text(content) = &self.nodes[node] {
                        let length = content.chars().count();
                        location = base + (*offset).min(length);
                    } else {
                        break;
                    }
                    current = None;
                }
            }
        }
        let start = u32::try_from(location).ok()?;
        let advance = text.chars().count().max(1);
        let end = start.checked_add(u32::try_from(advance).ok()?)?;
        (start < end).then_some((start, end))
    }
}

enum Step {
    Element { name: String, index: usize },
    Text { index: usize, offset: usize },
}

fn parse_index(digits: &str) -> Option<usize> {
    let index = digits.parse::<usize>().ok()?;
    (index > 0).then_some(index)
}

fn parse_step(token: &str) -> Option<Step> {
    if let Some(rest) = token.strip_prefix("text()") {
        let (index, rest) = if let Some(after) = rest.strip_prefix('[') {
            let (digits, after) = after.split_once(']')?;
            (parse_index(digits)?, after)
        } else {
            (1, rest)
        };
        let offset = if rest.is_empty() {
            0
        } else {
            let digits = rest.strip_prefix('.')?;
            digits.parse::<usize>().ok()?
        };
        return Some(Step::Text { index, offset });
    }
    let (name, index) = if let Some((name, after)) = token.split_once('[') {
        let (digits, after) = after.split_once(']')?;
        if !after.is_empty() {
            return None;
        }
        (name, parse_index(digits)?)
    } else {
        (token, 1)
    };
    let name = name.rsplit(':').next().unwrap_or(name);
    if name.is_empty() {
        return None;
    }
    Some(Step::Element { name: name.to_ascii_lowercase(), index })
}

fn push_text(nodes: &mut Vec<Node>, parent: usize, pending: &mut String) {
    if pending.is_empty() {
        return;
    }
    let index = nodes.len();
    nodes.push(Node::Text(std::mem::take(pending)));
    if let Node::Element { children, .. } = &mut nodes[parent] {
        children.push(index);
    }
}

fn parse_chapter(bytes: &[u8]) -> Result<Chapter> {
    let mut reader = Reader::from_reader(bytes);
    let mut nodes = vec![Node::Element { name: String::new(), children: Vec::new() }];
    let mut stack = vec![0usize];
    let mut pending = String::new();
    let mut count = 0usize;
    let mut body = None;
    loop {
        let event = reader.read_event()?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let parent = stack.last().copied().context("EPUB chapter XML is incomplete")?;
                count += 1;
                ensure!(count <= MAX_NODES, "EPUB chapter is too complex");
                let name = local(e.name().as_ref()).to_ascii_lowercase();
                push_text(&mut nodes, parent, &mut pending);
                let index = nodes.len();
                nodes.push(Node::Element { name: name.clone(), children: Vec::new() });
                if let Node::Element { children, .. } = &mut nodes[parent] {
                    children.push(index);
                }
                if body.is_none() && name == "body" {
                    body = Some(index);
                }
                if !empty {
                    ensure!(stack.len() <= MAX_DEPTH, "EPUB chapter is too deeply nested");
                    stack.push(index);
                }
            }
            Event::End(_) => {
                ensure!(stack.len() > 1, "unexpected EPUB chapter XML end");
                let current = stack.last().copied().context("EPUB chapter XML is incomplete")?;
                push_text(&mut nodes, current, &mut pending);
                stack.pop();
            }
            Event::Text(e) => {
                pending.push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0)?);
            }
            Event::CData(e) => {
                pending.push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0)?);
            }
            Event::GeneralRef(e) => {
                let value = e.decode()?;
                match quick_xml::escape::unescape(&format!("&{value};")) {
                    Ok(text) => pending.push_str(&text),
                    // An HTML name (`&nbsp;`): one character all the same.
                    Err(_) => pending.push(' '),
                }
            }
            Event::DocType(e) => ensure!(!e.contains(&b'['), "EPUB XML entity declarations are unsupported"),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {
                let parent = stack.last().copied().context("EPUB chapter XML is incomplete")?;
                push_text(&mut nodes, parent, &mut pending);
            }
            Event::Eof => break,
        }
    }
    ensure!(stack.len() == 1, "incomplete EPUB chapter XML");
    Chapter::new(nodes, body)
}

/// The spine index (`N - 1`, clamped at 0) and the path after
/// `DocFragment[N]`, or None when the start has no numbered one.
fn doc_fragment(start: &str) -> Option<(u32, &str)> {
    let (_, rest) = start.split_once("DocFragment[")?;
    let (digits, after) = rest.split_once(']')?;
    let n = digits.parse::<u64>().ok()?;
    let spine = n.saturating_sub(1).min(u64::from(u32::MAX)) as u32;
    Some((spine, after))
}

fn spine_paths(package_path: &str, package: &super::Node) -> Vec<Option<String>> {
    let (Some(manifest), Some(spine)) = (package.find("manifest"), package.find("spine")) else {
        return Vec::new();
    };
    let items = manifest.items_by_id();
    spine
        .all("itemref")
        .map(|itemref| {
            let item = items.get(itemref.attr("idref"))?;
            resolve(package_path, item.attr("href")).ok()
        })
        .collect()
}

/// Readest's `(start_offset, end_offset)` code points for each
/// `(start XPointer, sent text)` in `requests`, from the EPUB at `path`:
/// `None` where the file, chapter or start can't be resolved (the highlight
/// then goes without offsets). The archive is opened once and each chapter
/// parsed at most once.
pub fn offsets(path: &Path, requests: &[(&str, &str)]) -> Vec<Option<(u32, u32)>> {
    if requests.is_empty() {
        return Vec::new();
    }
    let Ok(mut zip) = open(path) else { return vec![None; requests.len()] };
    let Ok((package_path, package)) = package(&mut zip) else { return vec![None; requests.len()] };
    let spines = spine_paths(&package_path, &package);
    let mut chapters: HashMap<u32, Option<Chapter>> = HashMap::new();
    let mut result = Vec::with_capacity(requests.len());
    for &(start, text) in requests {
        let Some((spine, after)) = doc_fragment(start) else {
            result.push(None);
            continue;
        };
        let chapter = chapters.entry(spine).or_insert_with(|| {
            let path = spines.get(spine as usize).and_then(Option::as_deref)?;
            let bytes = entry(&mut zip, path, XML_LIMIT).ok()?;
            parse_chapter(&bytes).ok()
        });
        result.push(chapter.as_ref().and_then(|chapter| chapter.resolve(after, text)));
    }
    result
}

/// How many code points `from` is before `to`, two XPointers in the same
/// chapter of the EPUB at `path`: 0 at the same place, None when it is after
/// it, in another chapter, or either can't be resolved.
pub fn behind(path: &Path, from: &str, to: &str) -> Option<u32> {
    if doc_fragment(from)?.0 != doc_fragment(to)?.0 {
        return None;
    }
    match offsets(path, &[(from, ""), (to, "")])[..] {
        [Some((from, _)), Some((to, _))] => to.checked_sub(from),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;

    #[test]
    fn offsets_table() -> Result<()> {
        let path = std::env::temp_dir().join(format!("verso-offsets-{}.epub", std::process::id()));
        let opf = r#"<package><manifest><item id="ch" href="ch.xhtml" media-type="application/xhtml+xml"/><item id="gone" href="gone.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="ch"/><itemref idref="gone"/></spine></package>"#;
        let chapter = r#"<html><head><title>Head text</title></head><body><div><p>One</p><p>Two <b>bold</b> tail</p></div><p>AT&amp;T &#233; 世界</p><script>var x = 1;</script><p>After<ruby>漢<rp>(</rp><rt>kan</rt><rp>)</rp></ruby> end</p><p>a&nbsp;b <i>x</i></p></body></html>"#;
        crate::library::epub::tests::fixture(&path, opf, &[("OPS/ch.xhtml", chapter.as_bytes())])?;
        let cases = [
            (
                "nested elements and same-named siblings",
                "/body/DocFragment[1]/body/div/p[2]/text()[1].0",
                "Two ",
                Some((3, 7)),
            ),
            (
                "a later text node after an inline element",
                "/body/DocFragment[1]/body/div/p[2]/text()[2].1",
                "tail",
                Some((12, 16)),
            ),
            ("entities and non-ASCII text", "/body/DocFragment[1]/body/p[1]/text().5", "é 世界", Some((21, 25))),
            ("a skipped script isn't counted", "/body/DocFragment[1]/body/p[2]/text()[1].0", "After", Some((25, 30))),
            (
                "a skipped rp isn't counted before rt",
                "/body/DocFragment[1]/body/p[2]/ruby/rt/text().0",
                "kan",
                Some((31, 34)),
            ),
            ("text after the ruby", "/body/DocFragment[1]/body/p[2]/text()[2].0", " end", Some((34, 38))),
            ("an HTML entity is one character", "/body/DocFragment[1]/body/p[3]/i/text().0", "x", Some((42, 43))),
            (
                "an unresolvable step uses the deepest place reached",
                "/body/DocFragment[1]/body/div/p[2]/blockquote/text().0",
                "Two",
                Some((3, 6)),
            ),
            ("a missing chapter", "/body/DocFragment[2]/body/p[1]/text().0", "x", None),
            ("a start with no DocFragment", "/body/p[1]/text().0", "x", None),
            ("empty text still advances one", "/body/DocFragment[1]/body/p[1]/text().0", "", Some((16, 17))),
        ];
        for (name, start, text, want) in cases {
            assert_eq!(offsets(&path, &[(start, text)]), vec![want], "{name}");
        }
        let (early, late) =
            ("/body/DocFragment[1]/body/div/p[2]/text()[1].0", "/body/DocFragment[1]/body/p[2]/text()[1].0");
        assert_eq!(behind(&path, early, late), Some(22));
        assert_eq!(behind(&path, late, late), Some(0));
        assert_eq!(behind(&path, late, early), None, "ahead");
        assert_eq!(behind(&path, early, "/body/DocFragment[2]/body/p[1]/text().0"), None, "another chapter");
        std::fs::remove_file(path)?;
        Ok(())
    }
}
