//! Deterministic XHTML rendering of a Markdown body for crengine.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, LinkType, Parser, Tag, TagEnd};

use super::frontmatter::split_frontmatter;
use super::{
    GFM_OPTIONS, MAX_TITLE_BYTES, Rendered, confine_with_canon_parent, floor_char_boundary_slice, resolve_title,
    sanitize_relative_cover,
};

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = (*bytes.get(i + 1)? as char).to_digit(16)?;
            let lo = (*bytes.get(i + 2)? as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The directory image paths must stay inside, canonicalized once per
/// render instead of once per `<img>`. `Failed` (a base directory that
/// cannot be canonicalized) rejects every image, as the per-image check
/// did; `None` (rendering from a string) allows any syntactically clean
/// relative path.
enum ImageBase {
    None,
    Canonical(PathBuf),
    Failed,
}

impl ImageBase {
    fn new(base_dir: Option<&Path>) -> Self {
        match base_dir {
            None => Self::None,
            Some(dir) => match std::fs::canonicalize(dir) {
                Ok(canon) => Self::Canonical(canon),
                Err(_) => Self::Failed,
            },
        }
    }

    fn allows(&self, rel: &str) -> bool {
        match self {
            Self::None => true,
            Self::Failed => false,
            Self::Canonical(dir) => confine_with_canon_parent(dir, dir, rel),
        }
    }
}

/// Validates a Markdown `![](src)` target as a local relative path confined
/// to the render's base directory (when rendering from disk). Invalid or
/// escaping URLs return `None` so the caller blanks `src=""`.
fn sanitize_image_src(dest_url: &str, base: &ImageBase) -> Option<String> {
    let raw = dest_url.trim();
    if raw.is_empty() || raw.chars().any(|c| c.is_ascii_control()) || raw.contains(['\\', ':']) || raw.starts_with('/')
    {
        return None;
    }
    let decoded = percent_decode(raw)?;
    let rel = sanitize_relative_cover(&decoded).ok()?;
    if !base.allows(&rel) {
        return None;
    }
    // Escape `%` so crengine's single DecodeHTMLUrlString pass keeps literal `%` intact.
    Some(rel.replace('%', "%25"))
}

pub(super) fn to_xhtml_in_dir(input: &str, fallback_title: &str, base_dir: Option<&Path>) -> Rendered {
    let (fm, body) = split_frontmatter(input);
    let title = resolve_title(&fm, body, fallback_title);
    let language = fm.scalar("lang").or_else(|| fm.scalar("language")).unwrap_or_default().to_owned();
    let body_html = render_body(body, &ImageBase::new(base_dir));

    let mut xhtml = String::with_capacity(body_html.len() + 256);
    xhtml.push_str("<!DOCTYPE html><html");
    if !language.is_empty() {
        xhtml.push_str(" lang=\"");
        escape_attr(&mut xhtml, &language);
        xhtml.push('"');
    }
    xhtml.push_str("><head><meta charset=\"utf-8\"/><title>");
    escape_text(&mut xhtml, &title);
    xhtml.push_str("</title></head><body>\n");
    xhtml.push_str(&body_html);
    xhtml.push_str("</body></html>");

    Rendered { xhtml, title, language }
}

// ---------------------------------------------------------------------------
// Deterministic XHTML renderer
// ---------------------------------------------------------------------------

struct FootnoteDef<'a> {
    label: String,
    events: Vec<Event<'a>>,
}

struct FootnoteTracker {
    defined: HashMap<String, usize>,
    ref_number: HashMap<String, usize>,
    ref_counts: HashMap<usize, usize>,
    ref_order: Vec<usize>,
}

impl FootnoteTracker {
    fn new(defs: &[FootnoteDef<'_>]) -> Self {
        let mut defined = HashMap::new();
        for (idx, def) in defs.iter().enumerate() {
            defined.entry(def.label.clone()).or_insert(idx);
        }
        Self { defined, ref_number: HashMap::new(), ref_counts: HashMap::new(), ref_order: Vec::new() }
    }

    /// Assigns/looks up a sequential 1-based footnote number and unique `fnref`
    /// occurrence id for a referenced label. Returns `None` if undefined.
    fn reference(&mut self, label: &str) -> Option<(usize, usize)> {
        let &def_idx = self.defined.get(label)?;
        let num = if let Some(&num) = self.ref_number.get(label) {
            num
        } else {
            let num = self.ref_order.len() + 1;
            self.ref_number.insert(label.to_owned(), num);
            self.ref_order.push(def_idx);
            num
        };
        let occ = self.ref_counts.entry(num).and_modify(|c| *c += 1).or_insert(1);
        Some((num, *occ))
    }
}

/// The most events kept for footnote definitions (10 MiB on the Kindle). A
/// definition that doesn't fit is dropped whole, so its references read as
/// plain `[label]` text.
pub(super) const MAX_FOOTNOTE_EVENTS: usize = 1 << 18;

/// Renders in two passes over the parser so the body's events are never all
/// held at once: a token-dense file has about one event per byte, 40 bytes
/// each on the Kindle. The first pass keeps only footnote definitions, which
/// references need before the definition appears; the second streams the rest.
fn render_body(body: &str, base: &ImageBase) -> String {
    let mut defs = footnote_definitions(body);
    let mut tracker = FootnoteTracker::new(&defs);
    let mut ids = HeadingIds::default();

    let mut out = String::with_capacity(body.len() + body.len() / 4);
    render_events(
        without_footnote_definitions(Parser::new_ext(body, GFM_OPTIONS)),
        &mut tracker,
        &mut ids,
        base,
        &mut out,
    );

    // Render referenced footnote definitions in order of first reference (a loop
    // handles footnotes referencing other footnotes). Unreferenced and duplicate
    // definitions are omitted (matching GFM/Pandoc). Each definition is
    // referenced at most once in `ref_order`, so its events can be taken.
    let mut endnotes = String::new();
    let mut cursor = 0usize;
    while cursor < tracker.ref_order.len() {
        let def_idx = tracker.ref_order[cursor];
        let num = cursor + 1;
        cursor += 1;
        let events = std::mem::take(&mut defs[def_idx].events);
        write_footnote_aside(num, events, &mut tracker, &mut ids, base, &mut endnotes);
    }

    if !endnotes.is_empty() {
        out.push_str("<section role=\"doc-endnotes\">\n<hr/>\n");
        out.push_str(&endnotes);
        out.push_str("</section>\n");
    }
    out
}

fn write_footnote_aside<'a>(
    num: usize,
    events: Vec<Event<'a>>,
    tracker: &mut FootnoteTracker,
    ids: &mut HeadingIds,
    base: &ImageBase,
    out: &mut String,
) {
    use std::fmt::Write;
    let _ = writeln!(out, "<aside id=\"fn-{num}\" role=\"doc-footnote\">");
    render_events(events.into_iter(), tracker, ids, base, out);
    out.push_str("</aside>\n");
}

/// The body's footnote definitions with their events, up to
/// [`MAX_FOOTNOTE_EVENTS`] in all.
fn footnote_definitions(body: &str) -> Vec<FootnoteDef<'_>> {
    let mut defs = Vec::new();
    // Every definition starts with `[^`: most files skip the extra pass.
    if !body.contains("[^") {
        return defs;
    }
    let mut budget = MAX_FOOTNOTE_EVENTS;
    let mut iter = Parser::new_ext(body, GFM_OPTIONS);
    while let Some(event) = iter.next() {
        let Event::Start(Tag::FootnoteDefinition(label)) = event else { continue };
        let mut events = Vec::new();
        let mut fits = budget > 0;
        let mut depth = 1usize;
        for inner in iter.by_ref() {
            match &inner {
                Event::Start(Tag::FootnoteDefinition(_)) => depth += 1,
                Event::End(TagEnd::FootnoteDefinition) => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            if !fits {
                continue;
            }
            if events.len() < budget {
                events.push(inner);
            } else {
                fits = false;
                events = Vec::new();
            }
        }
        if fits {
            budget = (budget - events.len()).saturating_sub(1);
            defs.push(FootnoteDef { label: label.into_string(), events });
        }
    }
    defs
}

/// The events outside footnote definitions.
fn without_footnote_definitions<'a>(mut events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = Event<'a>> {
    std::iter::from_fn(move || {
        loop {
            match events.next()? {
                Event::Start(Tag::FootnoteDefinition(_)) => {
                    let mut depth = 1usize;
                    while depth > 0 {
                        match events.next()? {
                            Event::Start(Tag::FootnoteDefinition(_)) => depth += 1,
                            Event::End(TagEnd::FootnoteDefinition) => depth -= 1,
                            _ => {}
                        }
                    }
                }
                event => return Some(event),
            }
        }
    })
}

/// An event stream that can look a couple of events ahead.
pub(super) struct Lookahead<'a, I: Iterator<Item = Event<'a>>> {
    pub(super) iter: I,
    pub(super) ahead: std::collections::VecDeque<Event<'a>>,
}

impl<'a, I: Iterator<Item = Event<'a>>> Lookahead<'a, I> {
    pub(super) fn next(&mut self) -> Option<Event<'a>> {
        self.ahead.pop_front().or_else(|| self.iter.next())
    }

    /// The event `n` places after the last one taken.
    pub(super) fn peek(&mut self, n: usize) -> Option<&Event<'a>> {
        while self.ahead.len() <= n {
            self.ahead.push_back(self.iter.next()?);
        }
        self.ahead.get(n)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TableState {
    Head,
    Body,
}

struct TableContext {
    state: TableState,
    alignments: Vec<Alignment>,
    cell_index: usize,
}

fn render_events<'a>(
    events: impl Iterator<Item = Event<'a>>,
    footnotes: &mut FootnoteTracker,
    ids: &mut HeadingIds,
    base: &ImageBase,
    out: &mut String,
) {
    let mut table_stack: Vec<TableContext> = Vec::new();
    let mut events = Lookahead { iter: events, ahead: Default::default() };

    while let Some(event) = events.next() {
        match &event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { level, .. } => {
                    out.push('<');
                    out.push_str(heading_tag(*level));
                    let id = ids.heading(&heading_text(peek_events(&mut events), MAX_HEADING_PEEK));
                    if !id.is_empty() {
                        out.push_str(" id=\"");
                        escape_attr(out, &id);
                        out.push('"');
                    }
                    out.push('>');
                }
                Tag::BlockQuote(_) => out.push_str("<blockquote>\n"),
                Tag::CodeBlock(kind) => {
                    out.push_str("<pre><code");
                    if let CodeBlockKind::Fenced(info) = kind {
                        let lang = info.split_whitespace().next().unwrap_or("");
                        if !lang.is_empty() {
                            out.push_str(" class=\"language-");
                            escape_attr(out, lang);
                            out.push('"');
                        }
                    }
                    out.push('>');
                }
                Tag::HtmlBlock => out.push_str("<p>"),
                Tag::List(None) => out.push_str("<ul>\n"),
                Tag::List(Some(1)) => out.push_str("<ol>\n"),
                Tag::List(Some(start)) => {
                    use std::fmt::Write;
                    let _ = writeln!(out, "<ol start=\"{start}\">");
                }
                Tag::Item => {
                    let is_task = matches!(events.peek(0), Some(Event::TaskListMarker(_)))
                        || (matches!(events.peek(0), Some(Event::Start(Tag::Paragraph)))
                            && matches!(events.peek(1), Some(Event::TaskListMarker(_))));
                    if is_task {
                        out.push_str("<li class=\"task-item\">");
                    } else {
                        out.push_str("<li>");
                    }
                }
                Tag::FootnoteDefinition(_) => {}
                Tag::DefinitionList => out.push_str("<dl>\n"),
                Tag::DefinitionListTitle => out.push_str("<dt>"),
                Tag::DefinitionListDefinition => out.push_str("<dd>"),
                Tag::Table(alignments) => {
                    table_stack.push(TableContext {
                        state: TableState::Head,
                        alignments: alignments.clone(),
                        cell_index: 0,
                    });
                    out.push_str("<table>\n");
                }
                Tag::TableHead => {
                    if let Some(ctx) = table_stack.last_mut() {
                        ctx.state = TableState::Head;
                        ctx.cell_index = 0;
                    }
                    out.push_str("<thead><tr>");
                }
                Tag::TableRow => {
                    if let Some(ctx) = table_stack.last_mut() {
                        ctx.cell_index = 0;
                    }
                    out.push_str("<tr>");
                }
                Tag::TableCell => {
                    let (tag_name, align) = table_stack.last().map_or(("td", Alignment::None), |ctx| {
                        let tag_name = match ctx.state {
                            TableState::Head => "th",
                            TableState::Body => "td",
                        };
                        let align = ctx.alignments.get(ctx.cell_index).copied().unwrap_or(Alignment::None);
                        (tag_name, align)
                    });
                    out.push('<');
                    out.push_str(tag_name);
                    match align {
                        Alignment::Left => out.push_str(" style=\"text-align: left\""),
                        Alignment::Center => out.push_str(" style=\"text-align: center\""),
                        Alignment::Right => out.push_str(" style=\"text-align: right\""),
                        Alignment::None => {}
                    }
                    out.push('>');
                }
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<del>"),
                Tag::Superscript => out.push_str("<sup>"),
                Tag::Subscript => out.push_str("<sub>"),
                Tag::Link { link_type, dest_url, title, .. } => {
                    out.push_str("<a href=\"");
                    if *link_type == LinkType::Email {
                        out.push_str("mailto:");
                    }
                    escape_attr(out, sanitize_href(dest_url));
                    if !title.is_empty() {
                        out.push_str("\" title=\"");
                        escape_attr(out, title);
                    }
                    out.push_str("\">");
                }
                Tag::Image { dest_url, title, .. } => {
                    let alt = collect_image_alt(&mut events);
                    let src = sanitize_image_src(dest_url, base).unwrap_or_default();
                    out.push_str("<img src=\"");
                    escape_attr(out, &src);
                    out.push_str("\" alt=\"");
                    escape_attr(out, &alt);
                    if !title.is_empty() {
                        out.push_str("\" title=\"");
                        escape_attr(out, title);
                    }
                    out.push_str("\"/>");
                }
                Tag::MetadataBlock(_) => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph => out.push_str("</p>\n"),
                TagEnd::Heading(level) => {
                    out.push_str("</");
                    out.push_str(heading_tag(*level));
                    out.push_str(">\n");
                }
                TagEnd::BlockQuote(_) => out.push_str("</blockquote>\n"),
                TagEnd::CodeBlock => out.push_str("</code></pre>\n"),
                TagEnd::HtmlBlock => out.push_str("</p>\n"),
                TagEnd::List(true) => out.push_str("</ol>\n"),
                TagEnd::List(false) => out.push_str("</ul>\n"),
                TagEnd::Item => out.push_str("</li>\n"),
                TagEnd::FootnoteDefinition => {}
                TagEnd::DefinitionList => out.push_str("</dl>\n"),
                TagEnd::DefinitionListTitle => out.push_str("</dt>\n"),
                TagEnd::DefinitionListDefinition => out.push_str("</dd>\n"),
                TagEnd::Table => {
                    table_stack.pop();
                    out.push_str("</tbody></table>\n");
                }
                TagEnd::TableHead => {
                    if let Some(ctx) = table_stack.last_mut() {
                        ctx.state = TableState::Body;
                    }
                    out.push_str("</tr></thead><tbody>\n");
                }
                TagEnd::TableRow => out.push_str("</tr>\n"),
                TagEnd::TableCell => {
                    let tag_name = if let Some(ctx) = table_stack.last_mut() {
                        ctx.cell_index += 1;
                        match ctx.state {
                            TableState::Head => "th",
                            TableState::Body => "td",
                        }
                    } else {
                        "td"
                    };
                    out.push_str("</");
                    out.push_str(tag_name);
                    out.push('>');
                }
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</del>"),
                TagEnd::Superscript => out.push_str("</sup>"),
                TagEnd::Subscript => out.push_str("</sub>"),
                TagEnd::Link => out.push_str("</a>"),
                TagEnd::Image => {}
                TagEnd::MetadataBlock(_) => {}
            },
            Event::Text(text) => escape_text(out, text),
            Event::Code(code) => {
                out.push_str("<code>");
                escape_text(out, code);
                out.push_str("</code>");
            }
            // Escape raw HTML blocks and inline HTML as literal text.
            Event::Html(html) | Event::InlineHtml(html) => escape_text(out, html),
            Event::InlineMath(math) | Event::DisplayMath(math) => escape_text(out, math),
            Event::FootnoteReference(label) => {
                use std::fmt::Write;
                if let Some((num, occ)) = footnotes.reference(label) {
                    if occ == 1 {
                        let _ = write!(
                            out,
                            "<sup><a id=\"fnref-{num}\" href=\"#fn-{num}\" role=\"doc-noteref\">{num}</a></sup>"
                        );
                    } else {
                        let _ = write!(
                            out,
                            "<sup><a id=\"fnref-{num}-{occ}\" href=\"#fn-{num}\" role=\"doc-noteref\">{num}</a></sup>"
                        );
                    }
                } else {
                    out.push('[');
                    escape_text(out, label);
                    out.push(']');
                }
            }
            Event::SoftBreak => out.push('\n'),
            Event::HardBreak => out.push_str("<br/>\n"),
            Event::Rule => out.push_str("<hr/>\n"),
            Event::TaskListMarker(checked) => {
                // Literata and Kindle built-in reading fonts lack U+2610/U+2611.
                out.push_str(if *checked { "[x] " } else { "[ ] " });
            }
        }
    }
}

/// The most events [`heading_text`] reads ahead. Every peeked event stays
/// buffered until rendering takes it, so a token-dense heading of megabytes
/// would otherwise be held whole.
pub(super) const MAX_HEADING_PEEK: usize = 256;

/// The events after a heading's start, peeked without taking them, for
/// [`heading_text`]: rendering still emits them afterwards. Peeked events
/// are cloned out (a borrowed slice for parser text in practice); a
/// peeked reference cannot escape the `&mut Lookahead` it borrows.
pub(super) struct PeekEvents<'b, 'a, I: Iterator<Item = Event<'a>>> {
    events: &'b mut Lookahead<'a, I>,
    n: usize,
}

impl<'a, 'b, I: Iterator<Item = Event<'a>>> Iterator for PeekEvents<'b, 'a, I> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Event<'a>> {
        let event = self.events.peek(self.n)?.clone();
        self.n += 1;
        Some(event)
    }
}

pub(super) fn peek_events<'b, 'a, I: Iterator<Item = Event<'a>>>(
    events: &'b mut Lookahead<'a, I>,
) -> PeekEvents<'b, 'a, I> {
    PeekEvents { events, n: 0 }
}

/// The text of the heading whose events follow, up to its end: image alt
/// text is left out, as GitHub does. Stops after `max_events` events or
/// [`MAX_TITLE_BYTES`] of text, so a huge heading gets its id and title
/// from its start. The rendering caller passes [`MAX_HEADING_PEEK`], since
/// every peeked event stays buffered there; the title caller passes no
/// event bound.
pub(super) fn heading_text<'a>(mut events: impl Iterator<Item = Event<'a>>, max_events: usize) -> String {
    let mut text = String::new();
    let mut image_depth = 0usize;
    let mut n = 0;
    while n < max_events && text.len() < MAX_TITLE_BYTES {
        let Some(event) = events.next() else { break };
        n += 1;
        match event {
            Event::End(TagEnd::Heading(_)) => break,
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(TagEnd::Image) => image_depth = image_depth.saturating_sub(1),
            Event::Text(t) | Event::Code(t) if image_depth == 0 => {
                let room = MAX_TITLE_BYTES - text.len();
                text.push_str(floor_char_boundary_slice(&t, room));
            }
            Event::SoftBreak | Event::HardBreak if image_depth == 0 => text.push(' '),
            _ => {}
        }
    }
    text
}

/// GitHub-style heading ids, so `[Downloads](#downloads)` works here as on
/// GitHub: the text lowercased, everything but letters, digits, marks, `-`,
/// `_` and spaces dropped, each space a `-`. A repeat gets `-1`, `-2`, …
/// (github-slugger's rule, which also steps past a heading that already took
/// `foo-1`). A slug shaped like a footnote's id (`fn-N`, `fnref-N`,
/// `fnref-N-M`) gets `-heading` added, so a heading never takes a note's
/// target; numbering it instead would keep `fnref-N-M` footnote-shaped.
#[derive(Default)]
struct HeadingIds {
    seen: HashMap<String, usize>,
}

impl HeadingIds {
    /// The id for a heading with `text`, or empty when nothing is left of it.
    fn heading(&mut self, text: &str) -> String {
        let mut slug = slug(text);
        if slug.is_empty() {
            return slug;
        }
        if is_footnote_id(&slug) {
            slug.push_str("-heading");
        }
        let mut id = slug.clone();
        while self.seen.contains_key(&id) {
            let count = self.seen.entry(slug.clone()).or_insert(0);
            *count += 1;
            id = format!("{slug}-{count}");
        }
        self.seen.insert(id.clone(), 0);
        id
    }
}

fn slug(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// Whether `id` has the shape of an id the footnotes use.
fn is_footnote_id(id: &str) -> bool {
    let numbers = |rest: &str, most: usize| {
        let parts: Vec<&str> = rest.split('-').collect();
        parts.len() <= most && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    };
    id.strip_prefix("fn-").is_some_and(|rest| numbers(rest, 1))
        || id.strip_prefix("fnref-").is_some_and(|rest| numbers(rest, 2))
}

/// Takes an image's events up to its end, returning their text.
fn collect_image_alt<'a, I: Iterator<Item = Event<'a>>>(events: &mut Lookahead<'a, I>) -> String {
    let mut alt = String::new();
    let mut nest = 0usize;
    while let Some(event) = events.next() {
        match event {
            Event::Start(_) => nest += 1,
            Event::End(_) => {
                if nest == 0 {
                    return alt;
                }
                nest -= 1;
            }
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) => alt.push_str(&t),
            Event::SoftBreak | Event::HardBreak | Event::Rule => alt.push(' '),
            Event::FootnoteReference(label) => {
                alt.push('[');
                alt.push_str(&label);
                alt.push(']');
            }
            Event::TaskListMarker(true) => alt.push_str("[x]"),
            Event::TaskListMarker(false) => alt.push_str("[ ]"),
            Event::Html(_) | Event::InlineMath(_) | Event::DisplayMath(_) => {}
        }
    }
    alt
}

fn heading_tag(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "h1",
        HeadingLevel::H2 => "h2",
        HeadingLevel::H3 => "h3",
        HeadingLevel::H4 => "h4",
        HeadingLevel::H5 => "h5",
        HeadingLevel::H6 => "h6",
    }
}

fn sanitize_href(url: &str) -> &str {
    let trimmed = url.trim_start_matches(|c: char| c.is_ascii_whitespace() || c.is_ascii_control());
    let lower: String = trimmed.chars().take(16).map(|c| c.to_ascii_lowercase()).collect();
    if lower.starts_with("javascript:") || lower.starts_with("vbscript:") || lower.starts_with("data:text/html") {
        "#"
    } else {
        url
    }
}

fn escape_text(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn escape_attr(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
}
