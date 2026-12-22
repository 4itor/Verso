//! Bounded Markdown inspection and deterministic XHTML rendering.
//!
//! Reads UTF-8 Markdown files up to [`MAX_BYTES`] (stripping a leading BOM and
//! rejecting embedded NUL bytes), parses an optional flat YAML frontmatter block
//! (capped at [`MAX_FRONTMATTER_BYTES`], falling back to normal prose if unclosed
//! or unparseable), extracts [`Metadata`] / synopses / plain-text language
//! samples, validates relative `cover:` paths inside the document's parent
//! directory, and renders CommonMark + GFM + footnotes into deterministic XHTML
//! for crengine. Headings get GitHub-style ids (`HeadingIds`), so a
//! `[text](#section)` link jumps there as it does on GitHub.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::library::{Metadata, squash};

mod frontmatter;
mod render;
#[cfg(test)]
mod tests;

use frontmatter::{Frontmatter, split_frontmatter};
use render::{heading_text, to_xhtml_in_dir};

/// Maximum Markdown file size Verso will open or index (16 MiB).
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Maximum YAML frontmatter size (64 KiB).
pub const MAX_FRONTMATTER_BYTES: usize = 64 * 1024;

/// The most of a title kept, from the frontmatter or the first heading: it
/// is stored whole in `books/<id>.json`.
const MAX_TITLE_BYTES: usize = 1024;

const GFM_OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS);

/// Rendered XHTML together with resolved document title and language tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendered {
    pub xhtml: String,
    #[cfg_attr(not(test), allow(dead_code))]
    pub title: String,
    pub language: String,
}

/// Validates and normalizes in-memory Markdown bytes: checks [`MAX_BYTES`],
/// rejects embedded NUL bytes and invalid UTF-8, and strips a leading UTF-8 BOM.
pub fn normalize_bytes(bytes: &[u8]) -> Result<&str> {
    ensure!(bytes.len() <= MAX_BYTES, "Markdown file exceeds {MAX_BYTES} bytes");
    ensure!(!bytes.contains(&0), "Markdown file contains NUL bytes");
    let text = std::str::from_utf8(bytes).context("Markdown file is not valid UTF-8")?;
    Ok(text.strip_prefix('\u{FEFF}').unwrap_or(text))
}

/// Reads a bounded UTF-8 Markdown file, stripping a leading UTF-8 BOM and
/// rejecting embedded NUL bytes or files over [`MAX_BYTES`].
pub fn read_file(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    ensure!(meta.len() <= MAX_BYTES as u64, "Markdown file exceeds {MAX_BYTES} bytes");
    let mut bytes = Vec::with_capacity(meta.len().min(MAX_BYTES as u64) as usize);
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    let had_bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
    normalize_bytes(&bytes)?;
    if had_bom {
        bytes.drain(..3);
    }
    Ok(String::from_utf8(bytes).expect("validated UTF-8"))
}

/// Reads at most `prefix_limit` bytes of a Markdown file without loading
/// the entire document into memory. Bytes past the prefix are not checked,
/// so a file that is invalid only there still yields its prefix; a UTF-8
/// character cut by the truncation point is dropped whole.
fn read_prefix(path: &Path, prefix_limit: usize) -> Result<String> {
    let prefix_limit = prefix_limit.min(MAX_BYTES);
    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    ensure!(meta.len() <= MAX_BYTES as u64, "Markdown file exceeds {MAX_BYTES} bytes");
    let mut bytes = Vec::with_capacity(meta.len().min(prefix_limit as u64) as usize);
    file.take(prefix_limit.saturating_add(1) as u64).read_to_end(&mut bytes)?;
    let truncated = bytes.len() > prefix_limit;
    if truncated {
        bytes.truncate(prefix_limit);
    }
    ensure!(!bytes.contains(&0), "Markdown file contains NUL bytes");
    let valid_len = match std::str::from_utf8(&bytes) {
        Ok(_) => bytes.len(),
        Err(e) if truncated && e.error_len().is_none() => e.valid_up_to(),
        Err(e) => return Err(e).context("Markdown file is not valid UTF-8"),
    };
    bytes.truncate(valid_len);
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }
    Ok(String::from_utf8(bytes).expect("validated UTF-8"))
}

/// Validates a Markdown `cover:` reference syntactically as a clean relative
/// path inside the document's folder (no leading `/`, no `..`, no `\`, no URL
/// scheme, no NUL). Returns a normalized `/`-separated relative path.
pub fn sanitize_relative_cover(cover_ref: &str) -> Result<String> {
    let raw = cover_ref.trim();
    ensure!(!raw.is_empty(), "empty cover path");
    ensure!(!raw.contains(['\0', '\\', ':']), "invalid characters in cover path");
    ensure!(!raw.starts_with('/'), "cover path must be relative");
    let mut parts = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => bail!("cover path cannot traverse parent directories"),
            _ => parts.push(part),
        }
    }
    ensure!(!parts.is_empty(), "empty cover path");
    Ok(parts.join("/"))
}

/// Resolves `cover_ref` relative to `book_path`'s parent directory, rejecting
/// absolute paths, URL schemes, `..` traversal, missing files, directories, and
/// symlinks that escape the parent directory.
pub fn resolve_cover_path(book_path: &Path, cover_ref: &str) -> Result<PathBuf> {
    let rel = sanitize_relative_cover(cover_ref)?;
    let parent = parent_dir(book_path);
    let canon_parent = std::fs::canonicalize(parent).context("canonicalizing book directory")?;
    let candidate = parent.join(&rel);
    let canon_target = std::fs::canonicalize(&candidate).context("resolving cover file")?;
    ensure!(canon_target.starts_with(&canon_parent) && canon_target != canon_parent, "cover escapes book directory");
    ensure!(std::fs::metadata(&canon_target)?.is_file(), "cover is not a regular file");
    Ok(canon_target)
}

fn parent_dir(book_path: &Path) -> &Path {
    book_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."))
}

/// Checks whether a normalized relative path `rel` stays confined inside
/// `base_dir` (rejecting escaping symlinks, broken symlinks, and directories,
/// while allowing missing non-escaping files).
fn confine_relative_path(base_dir: &Path, rel: &str, fail_closed_on_parent_err: bool) -> bool {
    let Ok(canon_parent) = std::fs::canonicalize(base_dir) else {
        return !fail_closed_on_parent_err;
    };
    confine_with_canon_parent(base_dir, &canon_parent, rel)
}

/// `confine_relative_path` against an already-canonicalized parent, for
/// callers that canonicalize the parent once and check many paths against it.
fn confine_with_canon_parent(base_dir: &Path, canon_parent: &Path, rel: &str) -> bool {
    let mut cur = base_dir.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for (idx, part) in parts.iter().enumerate() {
        cur.push(part);
        match std::fs::symlink_metadata(&cur) {
            Ok(_) => {
                let is_last = idx + 1 == parts.len();
                let Ok(canon) = std::fs::canonicalize(&cur) else {
                    return false;
                };
                if !canon.starts_with(canon_parent) || canon == canon_parent {
                    return false;
                }
                if is_last && !std::fs::metadata(&canon).is_ok_and(|m| m.is_file()) {
                    return false;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(_) => return false,
        }
    }
    true
}

/// Checks whether a validated relative `cover` path is safe to keep in
/// `Metadata::cover`: rejects escaping symlinks (including intermediate symlink
/// directories or broken symlinks) and directories, while allowing a missing
/// non-escaping file so later additions still match.
fn validated_cover_for_metadata(book_path: Option<&Path>, raw_cover: &str) -> Option<String> {
    let rel = sanitize_relative_cover(raw_cover).ok()?;
    let Some(book_path) = book_path else { return Some(rel) };
    confine_relative_path(parent_dir(book_path), &rel, false).then_some(rel)
}

/// Reads metadata from a Markdown file without filling an empty title from the
/// filename. Callers reading a temporary `.part` file fill the title from the
/// final filename after renaming.
pub fn read_metadata(path: &Path) -> Result<Metadata> {
    let input = read_file(path)?;
    Ok(extract_metadata(Some(path), &input))
}

/// Reads metadata from a Markdown file, falling back to its filename stem when
/// neither frontmatter nor a level-1 heading provides a title.
pub fn read(path: &Path) -> Result<Metadata> {
    let mut meta = read_metadata(path)?;
    if meta.title.is_empty() {
        meta.title = filename_stem(path);
    }
    Ok(meta)
}

/// Reads metadata directly from validated Markdown bytes (no disk cover check).
#[cfg_attr(not(test), allow(dead_code))]
pub fn metadata_from_bytes(bytes: &[u8]) -> Result<Metadata> {
    let input = normalize_bytes(bytes)?;
    Ok(extract_metadata(None, input))
}

/// Returns the trimmed plain-text synopsis from frontmatter (`description` or
/// `synopsis`), or `None` when absent or empty.
pub fn synopsis(path: &Path) -> Result<Option<String>> {
    let input = read_prefix(path, MAX_FRONTMATTER_BYTES + 1024)?;
    let (fm, _) = split_frontmatter(&input);
    Ok(extract_synopsis(&fm))
}

/// Extracts up to `limit` bytes of plain prose text from a Markdown file (with
/// frontmatter and syntax stripped) for language detection.
pub fn sample_text(path: &Path, limit: usize) -> Result<String> {
    // Frontmatter, plus the scan budget `sample_text_from_str` reads past it.
    let prefix_limit = (MAX_FRONTMATTER_BYTES + 1024).saturating_add(limit.saturating_mul(2).max(16 * 1024));
    let input = read_prefix(path, prefix_limit)?;
    Ok(sample_text_from_str(&input, limit))
}

/// Extracts up to `limit` bytes of plain prose text from a Markdown string
/// (with frontmatter and syntax stripped).
pub fn sample_text_from_str(input: &str, limit: usize) -> String {
    if limit == 0 {
        return String::new();
    }
    let (_, body) = split_frontmatter(input);
    // Bound parser work to a safe prefix of the body (at least 16 KiB or 2x limit).
    let scan_budget = limit.saturating_mul(2).max(16 * 1024);
    let prefix = floor_char_boundary_slice(body, scan_budget);
    let mut out = String::new();
    let mut code_depth = 0usize;
    let mut html_depth = 0usize;
    for event in Parser::new_ext(prefix, GFM_OPTIONS) {
        if out.len() >= limit {
            break;
        }
        match event {
            Event::Start(Tag::CodeBlock(_)) => code_depth += 1,
            Event::End(TagEnd::CodeBlock) => code_depth = code_depth.saturating_sub(1),
            Event::Start(Tag::HtmlBlock) => html_depth += 1,
            Event::End(TagEnd::HtmlBlock) => html_depth = html_depth.saturating_sub(1),
            Event::Text(text) if code_depth == 0 && html_depth == 0 => {
                push_bounded_sample(&mut out, &text, limit);
            }
            Event::SoftBreak | Event::HardBreak if code_depth == 0 && html_depth == 0 => {
                push_bounded_sample(&mut out, " ", limit);
            }
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::BlockQuote(_)
                | TagEnd::Item
                | TagEnd::TableRow
                | TagEnd::FootnoteDefinition,
            ) if code_depth == 0 && html_depth == 0 && !out.ends_with([' ', '\n']) && !out.is_empty() => {
                push_bounded_sample(&mut out, "\n", limit);
            }
            _ => {}
        }
    }
    out.trim().to_owned()
}

/// Reads and renders a Markdown file to deterministic XHTML.
pub fn render_file(path: &Path) -> Result<Rendered> {
    let input = read_file(path)?;
    let fallback = filename_stem(path);
    Ok(to_xhtml_in_dir(&input, &fallback, Some(parent_dir(path))))
}

/// Converts Markdown text (with optional YAML frontmatter) into deterministic
/// XHTML wrapped in `<!DOCTYPE html><html ...>...</html>`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn to_xhtml(input: &str, fallback_title: &str) -> Rendered {
    to_xhtml_in_dir(input, fallback_title, None)
}

fn filename_stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn extract_synopsis(fm: &Frontmatter) -> Option<String> {
    fm.scalar("description").or_else(|| fm.scalar("synopsis")).map(str::to_owned)
}

fn extract_metadata(book_path: Option<&Path>, input: &str) -> Metadata {
    let (fm, body) = split_frontmatter(input);
    let title = resolve_title(&fm, body, "");
    let authors = fm.joined("authors").or_else(|| fm.joined("author")).unwrap_or_default();
    let author_key = if fm.items("authors").is_empty() { "author" } else { "authors" };
    let creators = fm
        .items(author_key)
        .into_iter()
        .map(|name| crate::library::Creator { name: squash(name), sort: String::new() })
        .collect();
    // `tags: a, b` lists two tags, like `tags: [a, b]`.
    let mut subjects = Vec::new();
    for tag in fm.items("tags").into_iter().flat_map(|t| t.split(',')) {
        crate::library::push_subject(&mut subjects, tag);
    }
    let language = fm.scalar("lang").or_else(|| fm.scalar("language")).unwrap_or_default().to_owned();
    let synopsis = Some(extract_synopsis(&fm).is_some());
    let series = fm.scalar("series").unwrap_or_default().to_owned();
    let series_index = fm.scalar("series_index").unwrap_or_default().to_owned();
    let cover = fm.scalar("cover").and_then(|c| validated_cover_for_metadata(book_path, c));

    Metadata {
        identifier: String::new(),
        title,
        title_sort: String::new(),
        authors,
        language,
        cover,
        synopsis,
        series,
        series_index,
        author_sort: String::new(),
        creators,
        subjects,
        length: text_length(body),
        page_progression: None,
        drm_protected: false,
        version: Metadata::VERSION,
    }
}

/// The body's length in characters, a run of ASCII whitespace counting as
/// one, like an EPUB's text. Markup characters count too: close enough.
fn text_length(body: &str) -> u32 {
    let mut space = false;
    let count = body
        .chars()
        .filter(|c| {
            let was = std::mem::replace(&mut space, c.is_ascii_whitespace());
            !(space && was)
        })
        .count();
    count.min(u32::MAX as usize) as u32
}

fn resolve_title(fm: &Frontmatter, body: &str, fallback_title: &str) -> String {
    if let Some(title) = fm.scalar("title") {
        return floor_char_boundary_slice(title, MAX_TITLE_BYTES).trim_end().to_owned();
    }
    if let Some(h1) = first_h1_text(body) {
        return h1;
    }
    fallback_title.to_owned()
}

fn first_h1_text(body: &str) -> Option<String> {
    let mut events = Parser::new_ext(body, GFM_OPTIONS);
    while let Some(event) = events.next() {
        if !matches!(event, Event::Start(Tag::Heading { level: HeadingLevel::H1, .. })) {
            continue;
        }
        let mut closed = false;
        let text = heading_text(
            events.by_ref().inspect(|e| {
                if matches!(e, Event::End(TagEnd::Heading(HeadingLevel::H1))) {
                    closed = true;
                }
            }),
            usize::MAX,
        );
        let squashed = squash(&text);
        if !squashed.is_empty() {
            return Some(squashed);
        }
        // An empty first heading: if `heading_text` stopped at the byte
        // budget before its end, skip the rest of it before looking for
        // the next level-1 heading.
        if !closed {
            for event in events.by_ref() {
                if matches!(event, Event::End(TagEnd::Heading(HeadingLevel::H1))) {
                    break;
                }
            }
        }
    }
    None
}

fn floor_char_boundary_slice(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn push_bounded_sample(out: &mut String, piece: &str, limit: usize) {
    let remaining = limit.saturating_sub(out.len());
    if remaining == 0 {
        return;
    }
    out.push_str(floor_char_boundary_slice(piece, remaining));
}
