//! Flat YAML frontmatter: scalars and simple lists, parsed from a bounded prefix.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};

use super::MAX_FRONTMATTER_BYTES;

#[derive(Clone, Debug, PartialEq, Eq)]
enum YamlValue {
    Scalar(String),
    List(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Frontmatter {
    fields: BTreeMap<String, YamlValue>,
}

impl Frontmatter {
    pub(super) fn scalar(&self, key: &str) -> Option<&str> {
        match self.fields.get(key)? {
            YamlValue::Scalar(s) => {
                let s = s.trim();
                (!s.is_empty()).then_some(s)
            }
            YamlValue::List(_) => None,
        }
    }

    /// A list's non-empty items, or a non-empty scalar as one item.
    pub(super) fn items(&self, key: &str) -> Vec<&str> {
        match self.fields.get(key) {
            Some(YamlValue::Scalar(s)) => vec![s.trim()],
            Some(YamlValue::List(items)) => items.iter().map(|s| s.trim()).collect(),
            None => Vec::new(),
        }
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect()
    }

    pub(super) fn joined(&self, key: &str) -> Option<String> {
        match self.fields.get(key)? {
            YamlValue::Scalar(s) => {
                let s = s.trim();
                (!s.is_empty()).then(|| s.to_owned())
            }
            YamlValue::List(items) => {
                let joined: Vec<&str> = items.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                (!joined.is_empty()).then(|| joined.join(", "))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// YAML frontmatter parser (flat scalars + simple lists)
// ---------------------------------------------------------------------------

pub(super) fn split_frontmatter(input: &str) -> (Frontmatter, &str) {
    let Some(first_end) = line_end_with_delimiter(input, 0, "---") else {
        return (Frontmatter::default(), input);
    };
    let yaml_start = first_end;
    let mut pos = yaml_start;
    let mut closing: Option<(usize, usize)> = None;

    while pos <= input.len() {
        if pos - yaml_start > MAX_FRONTMATTER_BYTES {
            return (Frontmatter::default(), input);
        }
        if pos == input.len() {
            break;
        }
        let line_start = pos;
        let (line, next_pos) = next_line(input, pos);
        let trimmed = line.trim_matches([' ', '\t']);
        if trimmed == "---" || trimmed == "..." {
            closing = Some((line_start, next_pos));
            break;
        }
        if next_pos - yaml_start > MAX_FRONTMATTER_BYTES {
            return (Frontmatter::default(), input);
        }
        pos = next_pos;
    }

    let Some((yaml_end, body_start)) = closing else {
        return (Frontmatter::default(), input);
    };

    let yaml = &input[yaml_start..yaml_end];
    match parse_yaml_subset(yaml) {
        Ok(fm) => (fm, &input[body_start..]),
        Err(_) => (Frontmatter::default(), input),
    }
}

/// Checks if the line at `offset` equals `delimiter` (with optional horizontal
/// whitespace) AND is terminated by `\n` or `\r\n`. Returns the byte offset of
/// the following line.
fn line_end_with_delimiter(input: &str, offset: usize, delimiter: &str) -> Option<usize> {
    let slice = &input[offset..];
    let nl = slice.find('\n')?;
    let line = slice[..nl].strip_suffix('\r').unwrap_or(&slice[..nl]);
    (line.trim_matches([' ', '\t']) == delimiter).then_some(offset + nl + 1)
}

fn next_line(input: &str, offset: usize) -> (&str, usize) {
    let slice = &input[offset..];
    match slice.find('\n') {
        Some(nl) => {
            let line = slice[..nl].strip_suffix('\r').unwrap_or(&slice[..nl]);
            (line, offset + nl + 1)
        }
        None => {
            let line = slice.strip_suffix('\r').unwrap_or(slice);
            (line, input.len())
        }
    }
}

fn parse_yaml_subset(yaml: &str) -> Result<Frontmatter> {
    let mut fields = BTreeMap::new();
    let mut current_list_key: Option<String> = None;

    for raw_line in yaml.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed_end = line.trim_end_matches([' ', '\t']);
        let trimmed = trimmed_end.trim_start_matches([' ', '\t']);
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if trimmed == "-" || trimmed.starts_with("- ") || trimmed.starts_with("-\t") {
            let key = current_list_key.as_deref().context("YAML list item without key")?;
            let item_raw = trimmed[1..].trim_start_matches([' ', '\t']);
            let item = if item_raw.is_empty() || item_raw.starts_with('#') {
                String::new()
            } else {
                parse_yaml_scalar(item_raw)?
            };
            match fields.get_mut(key) {
                Some(YamlValue::List(items)) => items.push(item),
                _ => bail!("YAML list item following scalar key"),
            }
            continue;
        }

        // Top-level keys cannot be indented; nested YAML blocks fall back to prose.
        ensure!(!line.starts_with([' ', '\t']), "nested YAML keys are unsupported");
        let (key, rest) = split_yaml_key_value(trimmed_end)?;
        let val = rest.trim_start_matches([' ', '\t']);
        if val.is_empty() || val.starts_with('#') {
            fields.insert(key.clone(), YamlValue::List(Vec::new()));
            current_list_key = Some(key);
        } else if val.starts_with('[') {
            current_list_key = None;
            let items = parse_inline_list(val)?;
            fields.insert(key, YamlValue::List(items));
        } else {
            current_list_key = None;
            let scalar = parse_yaml_scalar(val)?;
            fields.insert(key, YamlValue::Scalar(scalar));
        }
    }

    Ok(Frontmatter { fields })
}

fn split_yaml_key_value(line: &str) -> Result<(String, &str)> {
    let colon = line.find(':').context("expected key: value")?;
    let key = &line[..colon];
    let after = &line[colon + 1..];
    ensure!(after.is_empty() || after.starts_with([' ', '\t']), "YAML colon must precede space or end of line");
    ensure!(
        !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')),
        "invalid YAML key"
    );
    Ok((key.to_ascii_lowercase(), after))
}

fn parse_yaml_scalar(raw: &str) -> Result<String> {
    let raw = raw.trim_start_matches([' ', '\t']);
    if let Some(rest) = raw.strip_prefix('"') {
        return parse_double_quoted(rest).map(|(s, _)| s);
    }
    if let Some(rest) = raw.strip_prefix('\'') {
        return parse_single_quoted(rest).map(|(s, _)| s);
    }
    ensure!(!raw.starts_with(['{', '[']), "unsupported YAML collection");
    Ok(strip_unquoted_comment(raw).trim_end_matches([' ', '\t']).to_owned())
}

fn parse_double_quoted(s: &str) -> Result<(String, &str)> {
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => {
                let tail = &s[idx + 1..];
                ensure_trailing_comment_or_empty(tail)?;
                return Ok((out, tail));
            }
            '\\' => {
                let (_, esc) = chars.next().context("unterminated YAML escape")?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    bail!("unterminated double-quoted YAML string")
}

fn parse_single_quoted(s: &str) -> Result<(String, &str)> {
    let mut out = String::new();
    let mut chars = s.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\'' {
            if let Some(&(_, '\'')) = chars.peek() {
                chars.next();
                out.push('\'');
            } else {
                let tail = &s[idx + 1..];
                ensure_trailing_comment_or_empty(tail)?;
                return Ok((out, tail));
            }
        } else {
            out.push(ch);
        }
    }
    bail!("unterminated single-quoted YAML string")
}

fn ensure_trailing_comment_or_empty(tail: &str) -> Result<()> {
    let t = tail.trim_start_matches([' ', '\t']);
    ensure!(t.is_empty() || t.starts_with('#'), "unexpected trailing characters after YAML string");
    Ok(())
}

fn strip_unquoted_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i] == b'#' && matches!(bytes[i - 1], b' ' | b'\t') {
            return &s[..i - 1];
        }
    }
    s
}

/// Tracks single- and double-quoting (with backslash escapes inside
/// double quotes) while scanning an inline list, shared by the search for
/// the closing `]` and the split on commas.
#[derive(Default)]
struct QuoteScanner {
    in_single: bool,
    in_double: bool,
    escaped: bool,
}

impl QuoteScanner {
    /// Feeds one character; returns whether it lies outside any quoted
    /// string, so list delimiters there (`]`, `[`, `,`) count.
    fn feed(&mut self, ch: char) -> bool {
        if self.escaped {
            self.escaped = false;
            return false;
        }
        if self.in_double {
            match ch {
                '\\' => self.escaped = true,
                '"' => self.in_double = false,
                _ => {}
            }
            return false;
        }
        if self.in_single {
            if ch == '\'' {
                self.in_single = false;
            }
            return false;
        }
        match ch {
            '"' => self.in_double = true,
            '\'' => self.in_single = true,
            _ => return true,
        }
        false
    }
}

fn parse_inline_list(s: &str) -> Result<Vec<String>> {
    let inner_start = s.strip_prefix('[').context("expected '['")?;
    let mut scanner = QuoteScanner::default();
    let mut close_idx = None;

    for (idx, ch) in inner_start.char_indices() {
        if scanner.feed(ch) {
            match ch {
                ']' => {
                    close_idx = Some(idx);
                    break;
                }
                '[' => bail!("nested YAML inline lists are unsupported"),
                _ => {}
            }
        }
    }

    let close = close_idx.context("unterminated YAML inline list")?;
    ensure_trailing_comment_or_empty(&inner_start[close + 1..])?;
    let interior = &inner_start[..close];
    if interior.trim().is_empty() {
        return Ok(Vec::new());
    }

    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut scanner = QuoteScanner::default();
    for (idx, ch) in interior.char_indices() {
        if scanner.feed(ch) && ch == ',' {
            parts.push(&interior[start..idx]);
            start = idx + 1;
        }
    }
    parts.push(&interior[start..]);

    let mut items = Vec::with_capacity(parts.len());
    for (idx, part) in parts.iter().enumerate() {
        let trimmed = part.trim();
        if trimmed.is_empty() && idx + 1 == parts.len() {
            // Allow trailing comma: `[a, b,]`.
            break;
        }
        ensure!(!trimmed.is_empty(), "empty element in YAML inline list");
        items.push(parse_inline_list_item(trimmed)?);
    }
    Ok(items)
}

fn parse_inline_list_item(raw: &str) -> Result<String> {
    if let Some(rest) = raw.strip_prefix('"') {
        let (val, tail) = parse_double_quoted(rest)?;
        ensure!(tail.trim().is_empty(), "unexpected text in YAML list item");
        return Ok(val);
    }
    if let Some(rest) = raw.strip_prefix('\'') {
        let (val, tail) = parse_single_quoted(rest)?;
        ensure!(tail.trim().is_empty(), "unexpected text in YAML list item");
        return Ok(val);
    }
    Ok(raw.to_owned())
}
