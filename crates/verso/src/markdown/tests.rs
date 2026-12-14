use super::render::{Lookahead, MAX_FOOTNOTE_EVENTS, MAX_HEADING_PEEK, heading_text, peek_events};
use super::*;
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn frontmatter_scalars_and_lists_and_fixtures() -> Result<()> {
    let rich = read(&fixture_path("rich.md"))?;
    assert_eq!(rich.title, "Field Notes on E-Ink Typography");
    assert_eq!(rich.authors, "Ada Lovelace, Charles Babbage");
    assert_eq!(rich.language, "en");
    assert_eq!(rich.series, "Verso Guides");
    assert_eq!(rich.series_index, "1");
    assert_eq!(rich.cover.as_deref(), Some("markdown-cover.png"));
    assert_eq!(rich.synopsis, Some(true));
    assert!(synopsis(&fixture_path("rich.md"))?.unwrap().contains("Practical notes"));

    let prose = read(&fixture_path("prose.markdown"))?;
    assert_eq!(prose.title, "Plain Prose Notes");
    assert_eq!(prose.authors, "");
    assert_eq!(prose.synopsis, Some(false));
    assert_eq!(synopsis(&fixture_path("prose.markdown"))?, None);

    // Inline list and single/double-quoted scalars.
    let inline = "---\r\ntitle: \"Part 1: 'Quotes' & Colons\"\r\nauthors: [One, \"Two, Jr.\", 'Three''s']\r\nlang: de\r\nsynopsis: 'Short summary'\r\n...\r\nBody\r\n";
    let meta = metadata_from_bytes(inline.as_bytes())?;
    assert_eq!(meta.title, "Part 1: 'Quotes' & Colons");
    assert_eq!(meta.authors, "One, Two, Jr., Three's");
    let names: Vec<_> = meta.creators.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["One", "Two, Jr.", "Three's"]);
    assert_eq!(meta.language, "de");
    assert_eq!(meta.synopsis, Some(true));

    // `author` fills creators too; `tags` as a list or a comma-separated string.
    let meta = metadata_from_bytes(
        b"---
author: Le Guin, Ursula K.
tags: [Fantasy, ' Sea  stories ']
---
Body
",
    )?;
    assert_eq!((meta.creators.len(), meta.creators[0].name.as_str()), (1, "Le Guin, Ursula K."));
    assert_eq!(meta.subjects, ["Fantasy", "Sea stories"]);
    let meta = metadata_from_bytes(
        b"---
tags: horror, ghosts
---
Body
",
    )?;
    assert_eq!(meta.subjects, ["horror", "ghosts"]);
    assert!(meta.creators.is_empty());
    // Length counts the body only, a whitespace run as one character.
    let meta = metadata_from_bytes("---\nsynopsis: Not counted\n---\nOne  two\n\nthrée".as_bytes())?;
    assert_eq!(meta.length, 13);
    Ok(())
}

#[test]
fn title_fallback_chain_frontmatter_then_h1_then_filename() -> Result<()> {
    let dir = tempfile::tempdir()?;

    let with_fm = dir.path().join("fm.md");
    std::fs::write(&with_fm, "---\ntitle: From Frontmatter\n---\n# Heading Title\n")?;
    assert_eq!(read_metadata(&with_fm)?.title, "From Frontmatter");
    assert_eq!(read(&with_fm)?.title, "From Frontmatter");

    let with_h1 = dir.path().join("h1.md");
    std::fs::write(&with_h1, "---\nauthor: Someone\n---\n\n# First *Formatted* `Heading`\n\n## Second\n")?;
    assert_eq!(read_metadata(&with_h1)?.title, "First Formatted Heading");
    assert_eq!(read(&with_h1)?.title, "First Formatted Heading");

    let plain = dir.path().join("untitled-notes.markdown");
    std::fs::write(&plain, "## Subheading only\n\nJust prose.\n")?;
    assert_eq!(read_metadata(&plain)?.title, "");
    assert_eq!(read(&plain)?.title, "untitled-notes");

    // Long titles are cut at a character, from either source.
    let long = "é".repeat(MAX_TITLE_BYTES);
    for (name, text) in [("long-fm.md", format!("---\ntitle: {long}\n---\n")), ("long-h1.md", format!("# a{long}\n"))] {
        let path = dir.path().join(name);
        std::fs::write(&path, text)?;
        let title = read(&path)?.title;
        assert!(title.len() <= MAX_TITLE_BYTES && title.len() > MAX_TITLE_BYTES - 4, "{name}: {}", title.len());
    }
    Ok(())
}

#[test]
fn unclosed_or_malformed_frontmatter_falls_back_to_prose() {
    let unclosed = "---\ntitle: Never Closed\n\n# Real Heading\n\nParagraph.\n";
    let rendered = to_xhtml(unclosed, "fallback");
    assert_eq!(rendered.title, "Real Heading");
    assert!(rendered.xhtml.contains("<hr/>"));
    assert!(rendered.xhtml.contains("title: Never Closed"));

    let prose_between_rules = "---\nThis line is prose, not YAML.\n---\n\nBody text.\n";
    let rendered = to_xhtml(prose_between_rules, "fallback");
    assert_eq!(rendered.title, "fallback");
    assert!(rendered.xhtml.contains("This line is prose, not YAML."));

    let unclosed_quote = "---\ntitle: \"oops\n---\n# After\n";
    let rendered = to_xhtml(unclosed_quote, "fallback");
    assert_eq!(rendered.title, "After");
    assert!(rendered.xhtml.contains("title: \"oops"));

    // Over 64 KiB frontmatter without a closer in range falls back to prose.
    let huge_fm = format!("---\ntitle: {}\n---\n# Title\n", "a".repeat(MAX_FRONTMATTER_BYTES + 10));
    let rendered = to_xhtml(&huge_fm, "fallback");
    assert_eq!(rendered.title, "Title");
    assert!(rendered.xhtml.contains("<hr/>"));
}

#[test]
fn cover_validation_rejects_traversal_absolute_urls_and_escaping_symlinks() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let book_dir = dir.path().join("books");
    let outside = dir.path().join("secret.png");
    std::fs::create_dir_all(book_dir.join("images"))?;
    std::fs::write(&outside, b"secret")?;
    std::fs::write(book_dir.join("images/ok.png"), b"ok")?;
    let book_path = book_dir.join("notes.md");

    for bad in [
        "",
        "../secret.png",
        "images/../../secret.png",
        "/etc/passwd",
        "https://example.com/cover.png",
        "file:///tmp/cover.png",
        "images\\ok.png",
        "C:cover.png",
        ".",
    ] {
        assert!(sanitize_relative_cover(bad).is_err(), "should reject {bad:?}");
        assert!(resolve_cover_path(&book_path, bad).is_err(), "should reject {bad:?}");
        let md = format!("---\ncover: {bad}\n---\n# Title\n");
        std::fs::write(&book_path, md)?;
        assert_eq!(read_metadata(&book_path)?.cover, None, "metadata should drop {bad:?}");
    }

    // Valid relative path inside parent directory.
    assert_eq!(sanitize_relative_cover("./images/ok.png")?, "images/ok.png");
    assert_eq!(
        resolve_cover_path(&book_path, "images/ok.png")?,
        std::fs::canonicalize(book_dir.join("images/ok.png"))?
    );
    std::fs::write(&book_path, "---\ncover: ./images/ok.png\n---\n# Title\n")?;
    assert_eq!(read_metadata(&book_path)?.cover.as_deref(), Some("images/ok.png"));

    // Symlink escaping the parent directory is rejected.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, book_dir.join("escape.png"))?;
        assert!(resolve_cover_path(&book_path, "escape.png").is_err());
        std::fs::write(&book_path, "---\ncover: escape.png\n---\n# Title\n")?;
        assert_eq!(read_metadata(&book_path)?.cover, None);

        std::os::unix::fs::symlink(dir.path(), book_dir.join("escape_dir"))?;
        std::fs::write(&book_path, "---\ncover: escape_dir/secret.png\n---\n# Title\n")?;
        assert_eq!(read_metadata(&book_path)?.cover, None);
    }
    Ok(())
}

#[test]
fn bom_stripping_and_binary_or_oversize_rejection() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let bom_path = dir.path().join("bom.md");
    let mut content = vec![0xEF, 0xBB, 0xBF];
    content.extend_from_slice(b"---\ntitle: BOM Title\n---\n# Ignored\nHello");
    std::fs::write(&bom_path, &content)?;
    assert_eq!(read(&bom_path)?.title, "BOM Title");
    assert!(render_file(&bom_path)?.xhtml.contains("<p>Hello</p>"));

    let nul_path = dir.path().join("nul.md");
    std::fs::write(&nul_path, b"hello\0world")?;
    assert!(read(&nul_path).is_err());

    let bad_utf8 = dir.path().join("latin1.md");
    std::fs::write(&bad_utf8, [0xFF, 0xFE, b'a'])?;
    assert!(read(&bad_utf8).is_err());

    let mut too_big = vec![b'a'; MAX_BYTES + 1];
    too_big[MAX_BYTES] = b'\n';
    assert!(normalize_bytes(&too_big).is_err());
    Ok(())
}

#[test]
fn deterministic_xhtml_gfm_raw_html_escaping_and_footnotes() -> Result<()> {
    let input = std::fs::read_to_string(fixture_path("rich.md"))?;
    let first = to_xhtml(&input, "fallback");
    let second = to_xhtml(&input, "fallback");
    assert_eq!(first, second, "XHTML output must be deterministic");

    let html = &first.xhtml;
    assert!(html.starts_with("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"/><title>Field Notes on E-Ink Typography</title></head><body>"));
    assert!(html.ends_with("</body></html>"));
    assert!(html.contains("<del>deprecated</del>"));
    assert!(html.contains("<table>"));
    assert!(html.contains("<th style=\"text-align: left\">Element</th>"));
    assert!(html.contains("<th style=\"text-align: center\">Alignment</th>"));
    assert!(html.contains("<th style=\"text-align: right\">Behavior</th>"));
    assert!(html.contains("<li class=\"task-item\">[x] Verify monospace code preservation</li>"));
    assert!(html.contains("<li class=\"task-item\">[ ] Inspect wrapped table cells on Kindle</li>"));
    assert!(!html.contains("<input"));
    assert!(html.contains("<img src=\"markdown-cover.png\" alt=\"Checkerboard sample\"/>"));
    assert!(html.contains("<sup><a id=\"fnref-1\" href=\"#fn-1\" role=\"doc-noteref\">1</a></sup>"));
    assert!(html.contains("<sup><a id=\"fnref-2\" href=\"#fn-2\" role=\"doc-noteref\">2</a></sup>"));
    assert!(html.contains("<section role=\"doc-endnotes\">"));
    assert!(html.contains("<aside id=\"fn-1\" role=\"doc-footnote\">"));
    assert!(html.contains("<aside id=\"fn-2\" role=\"doc-footnote\">"));

    // Raw HTML blocks and inline HTML are escaped as text, never emitted as tags.
    let xss = "<script>alert(1)</script>\n\nInline <span onclick=\"x\">tag</span> & ampersand.\n";
    let rendered = to_xhtml(xss, "Safe");
    assert!(!rendered.xhtml.contains("<script>"));
    assert!(!rendered.xhtml.contains("<span"));
    assert!(rendered.xhtml.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(rendered.xhtml.contains("&lt;span onclick=\"x\"&gt;tag&lt;/span&gt; &amp; ampersand."));

    // Untagged Markdown does not force lang="en", so Arabic/Hebrew books can auto-detect.
    let arabic = to_xhtml("مرحبا بالعالم\n", "Arabic");
    assert!(arabic.language.is_empty());
    assert!(arabic.xhtml.starts_with("<!DOCTYPE html><html><head>"));

    // Sample text strips frontmatter, markup, and code blocks cleanly.
    let sample = sample_text(&fixture_path("rich.md"), 256)?;
    assert!(!sample.contains("Ada Lovelace"));
    assert!(!sample.contains("very_long_identifier"));
    assert!(sample.contains("Paper-like screens"));
    Ok(())
}

#[test]
fn image_src_confinement_rejects_traversal_schemes_and_escaping_symlinks() -> Result<()> {
    for bad in [
        "../secret.png",
        "sub/../../secret.png",
        "%2e%2e%2fsecret.png",
        "%2e%2e/secret.png",
        "/etc/passwd",
        "%2fetc/passwd",
        "sub\\ok.png",
        "sub%5cok.png",
        "img%00.png",
        "https://example.com/a.png",
        "file:///tmp/a.png",
        "javascript:alert(1)",
        "data:text/html,hi",
    ] {
        let md = format!("![Bad alt]({bad})");
        let html = to_xhtml(&md, "img").xhtml;
        assert!(html.contains("<img src=\"\" alt=\"Bad alt\"/>"), "expected blanked src for {bad:?}: {html}");
    }

    assert!(
        to_xhtml("![Ok](markdown-cover.png)", "img").xhtml.contains("<img src=\"markdown-cover.png\" alt=\"Ok\"/>")
    );
    assert!(to_xhtml("![Sub](./sub/img.png)", "img").xhtml.contains("<img src=\"sub/img.png\" alt=\"Sub\"/>"));
    assert!(to_xhtml("![Sp](sub/my%20img.png)", "img").xhtml.contains("<img src=\"sub/my img.png\" alt=\"Sp\"/>"));
    assert!(
        to_xhtml("![Double](%252e%252e%252fsecret.png)", "img")
            .xhtml
            .contains("<img src=\"%252e%252e%252fsecret.png\" alt=\"Double\"/>")
    );

    let dir = tempfile::tempdir()?;
    let book_dir = dir.path().join("books");
    let outside = dir.path().join("secret.png");
    std::fs::create_dir_all(book_dir.join("sub"))?;
    std::fs::write(&outside, b"secret")?;
    std::fs::write(book_dir.join("markdown-cover.png"), b"ok")?;
    std::fs::write(book_dir.join("sub/img.png"), b"ok")?;
    let book_path = book_dir.join("notes.md");

    std::fs::write(&book_path, "![Root](markdown-cover.png)\n\n![Sub](./sub/img.png)\n")?;
    let ok_html = render_file(&book_path)?.xhtml;
    assert!(ok_html.contains("<img src=\"markdown-cover.png\" alt=\"Root\"/>"));
    assert!(ok_html.contains("<img src=\"sub/img.png\" alt=\"Sub\"/>"));

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, book_dir.join("escape.png"))?;
        std::os::unix::fs::symlink(dir.path(), book_dir.join("escape_dir"))?;
        std::fs::write(&book_path, "![E1](escape.png)\n\n![E2](escape_dir/secret.png)\n")?;
        let esc_html = render_file(&book_path)?.xhtml;
        assert!(esc_html.contains("<img src=\"\" alt=\"E1\"/>"), "{esc_html}");
        assert!(esc_html.contains("<img src=\"\" alt=\"E2\"/>"), "{esc_html}");
    }
    Ok(())
}

#[test]
fn footnotes_omit_unreferenced_and_duplicate_definitions() {
    let md = "Text[^dup] and[^a].\n\n[^dup]: First def.\n\n[^dup]: Second def.\n\n[^a]: Calls[^b].\n\n[^b]: Nested target.\n\n[^u1]: Unreferenced calls[^u2].\n\n[^u2]: Orphan.\n";
    let html = to_xhtml(md, "fn").xhtml;
    assert!(html.contains("<aside id=\"fn-1\" role=\"doc-footnote\">\n<p>First def.</p>\n</aside>"));
    assert!(!html.contains("Second def."));
    assert!(html.contains("<aside id=\"fn-2\" role=\"doc-footnote\">\n<p>Calls<sup><a id=\"fnref-3\" href=\"#fn-3\" role=\"doc-noteref\">3</a></sup>.</p>\n</aside>"));
    assert!(html.contains("<aside id=\"fn-3\" role=\"doc-footnote\">\n<p>Nested target.</p>\n</aside>"));
    assert!(!html.contains("Unreferenced calls"));
    assert!(!html.contains("Orphan."));
    assert!(!html.contains("id=\"fn-4\""));

    // A definition past the event budget is dropped whole; its reference reads as text.
    let huge = format!("Small[^s] big[^b].\n\n[^s]: Kept.\n\n[^b]: {}\n", "*a* ".repeat(MAX_FOOTNOTE_EVENTS));
    let huge_html = to_xhtml(&huge, "fn").xhtml;
    assert!(huge_html.contains("<aside id=\"fn-1\" role=\"doc-footnote\">\n<p>Kept.</p>"));
    assert!(huge_html.contains("big[b]."));
    assert!(!huge_html.contains("<em>a</em>"));

    let unref_only = "Plain text.\n\n[^u1]: Calls[^u2].\n\n[^u2]: Orphan.\n";
    let unref_html = to_xhtml(unref_only, "fn").xhtml;
    assert!(!unref_html.contains("doc-endnotes"));
    assert!(!unref_html.contains("id=\"fn-"));
}

#[test]
fn headings_get_github_style_ids() {
    let md = "# Hello, World!\n\n## 11. Settings, sleep screen\n\n## Café *crème* `x_y`\n\n\
              ## Ünïcode ![logo](a.png) Привет 日本\n\n## Hello, World\n\n## hello-world-1\n\n## Hello World\n\n\
              ## fn 1\n\n## fnref 1\n\n## !!!\n\n## a - b\n\nNote[^n].\n\n[^n]: ### In a note\n";
    let html = to_xhtml(md, "ids").xhtml;
    let ids: Vec<&str> = html.match_indices(" id=\"").map(|(i, _)| html[i + 5..].split('"').next().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "hello-world",
            "11-settings-sleep-screen",
            "café-crème-x_y",
            "ünïcode--привет-日本",
            "hello-world-1",
            // github-slugger steps past an id a heading already took.
            "hello-world-1-1",
            "hello-world-2",
            // Footnote-shaped ids are left to the footnotes.
            "fn-1-heading",
            "fnref-1-heading",
            "a---b",
            "fnref-1",
            "fn-1",
            "in-a-note",
        ],
        "{html}"
    );
    assert!(html.contains("<h2>!!!</h2>"), "no id when nothing is left: {html}");
}

#[test]
fn huge_heading_reads_ahead_only_its_start() {
    let cases = [
        ("token-dense", format!("# {}", "*a* ".repeat(MAX_HEADING_PEEK * 4))),
        ("one long text", format!("# {}", "é".repeat(MAX_TITLE_BYTES))),
    ];
    for (name, md) in cases {
        let mut events = Lookahead { iter: Parser::new_ext(&md, GFM_OPTIONS), ahead: Default::default() };
        assert!(matches!(events.next(), Some(Event::Start(Tag::Heading { .. }))), "{name}");
        let text = heading_text(peek_events(&mut events), MAX_HEADING_PEEK);
        assert!(events.ahead.len() <= MAX_HEADING_PEEK, "{name}: {} buffered", events.ahead.len());
        assert!(!text.is_empty() && text.len() <= MAX_TITLE_BYTES, "{name}: {}", text.len());
    }
}

#[test]
fn user_guide_links_reach_its_headings() {
    let html = to_xhtml(include_str!("../../../../docs/user-guide.md"), "guide").xhtml;
    let targets: Vec<&str> =
        html.match_indices("href=\"#").map(|(i, _)| html[i + 7..].split('"').next().unwrap()).collect();
    assert!(!targets.is_empty());
    for target in targets {
        assert!(html.contains(&format!(" id=\"{target}\"")), "no heading for #{target}");
    }
}

#[test]
fn synopsis_reads_bounded_prefix_on_large_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let pad_len = MAX_FRONTMATTER_BYTES + 4096;

    let mut with_fm = String::from("---\ndescription: Bounded summary\n---\n");
    with_fm.push_str(&"a".repeat(MAX_FRONTMATTER_BYTES + 1024 - with_fm.len() - 1));
    with_fm.push('é'); // 2-byte UTF-8 char straddling the prefix truncation point
    with_fm.push_str(&"b".repeat(4096));
    let fm_path = dir.path().join("with-fm.md");
    std::fs::write(&fm_path, &with_fm)?;
    assert_eq!(synopsis(&fm_path)?.as_deref(), Some("Bounded summary"));

    let no_fm = "x".repeat(pad_len);
    let no_fm_path = dir.path().join("no-fm.md");
    std::fs::write(&no_fm_path, &no_fm)?;
    assert_eq!(synopsis(&no_fm_path)?, None);

    let unclosed = format!("---\ndescription: Never closed\n{}", "x".repeat(pad_len));
    let unclosed_path = dir.path().join("unclosed.md");
    std::fs::write(&unclosed_path, &unclosed)?;
    assert_eq!(synopsis(&unclosed_path)?, None);
    Ok(())
}

#[test]
fn sample_text_reads_a_prefix_sized_from_the_limit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut content = String::from("---\ntitle: Sampling\n---\n");
    content.push_str(&"alpha beta gamma delta ".repeat(10_000));
    let path = dir.path().join("large.md");
    std::fs::write(&path, &content)?;
    let limit = 64;
    let expected = sample_text_from_str(&content, limit);
    assert_eq!(sample_text(&path, limit)?, expected);

    // Bad bytes past the prefix are never read, so the sample still succeeds.
    let mut bytes = content.into_bytes();
    bytes.extend_from_slice(&[0xFF, 0]);
    let bad_past_path = dir.path().join("bad-past.md");
    std::fs::write(&bad_past_path, &bytes)?;
    assert_eq!(sample_text(&bad_past_path, limit)?, expected);

    // Bad bytes inside the prefix still fail.
    bytes[30] = 0xFF;
    let bad_inside_path = dir.path().join("bad-inside.md");
    std::fs::write(&bad_inside_path, &bytes)?;
    assert!(sample_text(&bad_inside_path, limit).is_err());
    Ok(())
}

#[test]
fn images_resolve_against_the_render_base() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let book_dir = dir.path().join("books");
    let outside = dir.path().join("secret.png");
    std::fs::create_dir_all(book_dir.join("sub"))?;
    std::fs::write(&outside, b"secret")?;
    std::fs::write(book_dir.join("cover.png"), b"ok")?;
    std::fs::write(book_dir.join("sub/img.png"), b"ok")?;
    let book_path = book_dir.join("notes.md");
    std::fs::write(
        &book_path,
        "![Root](cover.png) ![Sub](./sub/img.png) ![Again](cover.png) ![Trav](../secret.png)\n\nText[^n].\n\n[^n]: ![Note](cover.png)\n",
    )?;
    let html = render_file(&book_path)?.xhtml;
    assert!(html.contains("<img src=\"cover.png\" alt=\"Root\"/>"), "{html}");
    assert!(html.contains("<img src=\"sub/img.png\" alt=\"Sub\"/>"), "{html}");
    assert!(html.contains("<img src=\"cover.png\" alt=\"Again\"/>"), "{html}");
    assert!(html.contains("<img src=\"\" alt=\"Trav\"/>"), "{html}");
    assert!(html.contains("<img src=\"cover.png\" alt=\"Note\"/>"), "{html}");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, book_dir.join("escape.png"))?;
        std::fs::write(&book_path, "![Esc](escape.png) ![After](cover.png)\n")?;
        let html = render_file(&book_path)?.xhtml;
        assert!(html.contains("<img src=\"\" alt=\"Esc\"/>"), "{html}");
        assert!(html.contains("<img src=\"cover.png\" alt=\"After\"/>"), "{html}");
    }

    // A base directory that cannot be canonicalized blanks every image,
    // while rendering from a string (no base) keeps clean relative paths.
    let missing = dir.path().join("missing");
    let html = to_xhtml_in_dir("![Root](cover.png)", "img", Some(&missing)).xhtml;
    assert!(html.contains("<img src=\"\" alt=\"Root\"/>"), "{html}");
    assert!(to_xhtml("![Root](cover.png)", "img").xhtml.contains("<img src=\"cover.png\" alt=\"Root\"/>"));
    Ok(())
}

#[test]
fn first_h1_skips_an_image_only_heading() -> Result<()> {
    let meta = metadata_from_bytes(b"# ![logo](a.png)\n\n# Real Title\n")?;
    assert_eq!(meta.title, "Real Title");
    let meta = metadata_from_bytes(b"# ![logo](a.png)\n\n## Subheading\n")?;
    assert_eq!(meta.title, "");
    // A heading whose text hits MAX_TITLE_BYTES with only whitespace stops
    // heading_text before End(Heading); skipping the rest still finds the
    // next H1.
    let mut ws = String::from("# ");
    ws.push_str(&"&#32;".repeat(MAX_TITLE_BYTES + 10));
    ws.push_str("\n\n# After Whitespace\n");
    let meta = metadata_from_bytes(ws.as_bytes())?;
    assert_eq!(meta.title, "After Whitespace");
    Ok(())
}
