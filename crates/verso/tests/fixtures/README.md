reader.epub is an original, generated two-chapter test book (100 numbered paragraphs per chapter), licensed with Verso. It contains no third-party book text or fonts. Used to check TOC, layout, positions and progress without private testbooks/.

selection.epub is original English/Russian text with punctuation, apostrophes,
inline formatting, a soft hyphen, and enough text to span pages. Regenerate with
`python3 scripts/gen-selection-fixture.py`. Licensed with Verso.

lookup.epub is original Chinese, Thai (with vowel and tone marks), Khmer
(with a subscript consonant), Japanese
with `<ruby>` furigana, and English text with clause punctuation, for the
long-press lookup context. Regenerate with
`python3 scripts/gen-lookup-fixture.py`. Licensed with Verso.

library2.epub and library3.epub are tiny original EPUB 2/3 package/cover fixtures,
licensed with Verso. Regenerate with `python3 scripts/gen-library-fixtures.py`.
They contain a nested OPF, multiple creators, escaped text, a percent-encoded PNG
path (EPUB 2) and a self-contained SVG (EPUB 3). Tests also generate malformed and
oversized inputs in temporary directories.

search.epub is original text with a name recurring in 200 paragraphs over two
chapters, plus inline markup, case, Unicode canonical/compatibility forms,
apostrophes, spaces, Cyrillic, accents, Devanagari vowel signs, kana voicing
marks, a soft hyphen and regular-expression characters.
Regenerate with `python3 scripts/gen-search-fixture.py`. Licensed with Verso.

footnotes.epub is original text with one link of each kind the footnote rules
handle: a bracketed marker to a note section in another file, a raised marker
to an endnote list item, an `epub:type` noteref to an aside, a starred marker to
a whole file, a phrase to a note that links back, a contents entry, a
cross-reference to a chapter heading and a web link. Regenerate with
`python3 scripts/gen-footnotes-fixture.py`. Licensed with Verso.

dictionary-words.epub is an original test book of selectable single words and
short passages for manual dictionary and base-form checks: exact entries,
regular and irregular English inflections, possessives, function words,
exact-only inputs, and selection across markup, punctuation and special
characters. Each group says what it exercises. Regenerate with
`python3 scripts/gen-dictionary-fixture.py`. Licensed with Verso.

images.epub is an original book of pictures for the image viewer: a wide
diagram in broad blank margins, an inline SVG drawing, a small inline icon in
running text and a linked photograph-like gradient. Regenerate with
`python3 scripts/gen-images-fixture.py`. Licensed with Verso.

page-list.epub is an original EPUB 3 with an unnumbered title page before the
first marker, roman-numbered front matter (`iv`–`v`), and a publisher
`page-list` (`1`–`12`) across three chapters. Regenerate with
`python3 scripts/gen-page-list-fixture.py`. Licensed with Verso.

rich.md, prose.markdown, and markdown-cover.png are small original Markdown
fixtures licensed with Verso. rich.md exercises YAML frontmatter, GFM tables,
strikethrough, task lists, footnotes, code blocks, and a relative image;
prose.markdown exercises a minimal `.markdown` document without frontmatter.

text.pdf, odd-even.pdf, columns.pdf, image.pdf, locked.pdf and truncated.pdf
are small original PDFs: a book with wide margins, an outline, title and author;
mirrored odd and even margins; a two-column paper; one full-bleed image; a page
with the user password "verso"; and a file cut off before its catalog. The text
is generated and the fonts are the standard 14, not embedded. Regenerate with
`python3 scripts/gen-pdf-fixtures.py` (`--perf DIR` writes larger pages for
render timings, not kept here). Licensed with Verso.

comic.cbz, comic.cbt, webp.cbz and no-images.cbz are small original comics
drawn by the same script (with Pillow): JPEG and PNG pages with white margins
and a two-page spread, stored out of order, with a `ComicInfo.xml` (a title,
writers and language in the ZIP; a series and number in the TAR); a lossy WebP
page and a lossless one with transparency; and a ZIP with no images.

panels.cbz is an original five-page comic drawn by the same script for panel
detection: a 3×3 grid on white gutters, a 2×2 grid on black gutters, uneven
rows with a tiny panel, a borderless splash page, and a two-page spread.

tale.fb2, tale.fbz, prose.txt and russian.txt are original FB2 and TXT books.
tale.fb2 is windows-1251 Russian with two authors (one a nickname), a sequence,
nested sections, a notes body and a base64 PNG cover; tale.fbz is the same
zipped. prose.txt is UTF-8 English and russian.txt is windows-1251 Russian.
The unzipped files are over 30 KB, the smallest crengine caches. Regenerate with
`python3 scripts/gen-fb2-txt-fixtures.py`. Licensed with Verso.

rtl.epub is an original Arabic, Hebrew, Persian, and mixed RTL/English EPUB
with `<html dir="rtl">`, vocalized Arabic and Hebrew, Persian ZWNJ compounds,
an LTR epigraph, and enough text to trigger `.cr3` caching. Regenerate with
`python3 scripts/gen-rtl-fixture.py`. Licensed with Verso.

opds/gutenberg-search.opds.xml and opds/gutenberg-book.opds.xml are saved
once (2026-12-12) from the live Project Gutenberg catalogues
(`ebooks/search.opds/` and `ebooks/84.opds`). Gutenberg's feeds are public
domain; the saved copies are fixtures, not a mirror. The search feed's
random order and timestamps will differ if re-saved. The other files in
opds/ are hand-written from each server's source or docs, as noted in each
file: calibre.opds.xml (Calibre `src/calibre/srv/opds.py`), calibre-web.opds.xml
(calibre-web `cps/templates/feed.xml`), cops.opds.xml (COPS
`lib/OPDS_renderer.php`, shape-checked against the live COPS demo),
kavita.opds.xml (Kavita `OpdsService.cs`), standard-ebooks.opds.xml
(Standard Ebooks `templates/OpdsAcquisitionEntry.php`) and the
windows-1251 / UTF-16 encoding feeds. None of them carry book text beyond
short titles.
