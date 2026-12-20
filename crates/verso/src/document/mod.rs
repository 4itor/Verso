//! Books. The rest of the app talks to the `Document` trait and never to an
//! engine directly: crengine lays out books, MuPDF draws PDFs (`pdf`).
//!
//! `crengine` owns the C++ wrapper and `fonts.list` registration cache (every
//! discovered font must register so crengine's `font_list_hash` stays stable
//! across runs); `thread` serializes all engine work on `verso-book`;
//! `prelayout` runs an interruptible child process at idle to warm `.cr3`
//! layouts in crengine's disk cache.
//!
//! Page labels resolve through `PageNumbering`, built in one place
//! (`Reader::page_numbering` / `notes_numbering`): publisher page list
//! first, then generated pages (`StablePages`: one page per N characters,
//! a division on text offsets, so no labels move with the layout), then
//! screen pages. A point with no known offset shows no generated label.

mod crengine;
pub mod pdf;
pub mod prelayout;
pub mod thread;

use std::path::PathBuf;

use anyhow::Result;

use crate::page_layout::{PageLayout, PageNumbers};
use crate::reader::hidden::Hidden;

pub use crengine::{CreDocument, CreEngine};

/// Current page's metadata collected in a single engine snapshot.
pub struct PageInfo {
    pub page: usize,
    pub position: Position,
    pub progress: u32,
    pub offset: Option<u64>,
    pub has_images: bool,
    /// A PDF page shown as a panel (Panels view on a comic).
    pub panels: bool,
    /// A PDF page shown as a Grid quarter (Grid view, Panels off).
    pub grid: bool,
    pub links: Vec<(usize, crate::geom::Rect)>,
    /// Where each image is drawn; the index is the image's number for
    /// `CreDocument::image`.
    pub images: Vec<crate::geom::Rect>,
}

/// The most pixels an image decodes to for the viewer: 4 MiB as gray,
/// 12 MiB as RGB. Larger raster images are averaged down to fit.
pub const MAX_IMAGE_PIXELS: u32 = 4_000_000;

/// A book image decoded for the image viewer, on opaque white paper.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewerImage {
    pub width: u32,
    pub height: u32,
    pub pixels: ViewerPixels,
}

/// Packed rows: one byte a pixel on gray panels, three (RGB) on color ones.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewerPixels {
    Gray8(Vec<u8>),
    Rgb8(Vec<u8>),
}

/// Page layout settings, in pixels.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Layout {
    pub width: u32,
    pub height: u32,
    /// Left, top, right, bottom.
    pub margins: [u32; 4],
    pub font_size: u32,
    pub shaping: TextShaping,
    /// The book reads right-to-left (its declared page progression, else
    /// its language's script), whatever the flip-page-turns setting says:
    /// it bars two pages side by side. Resolved per book like `shaping`.
    #[serde(default)]
    pub rtl: bool,
    /// Punctuation hangs into the margin. Settings → Advanced; doesn't move
    /// page breaks, so it isn't part of the pre-layout key.
    pub hanging_punctuation: bool,
}

/// How the engine shapes text: a trade between layout speed and typography.
/// Layout time for a 1220-page book on the Kindle: full 2.9 s, light 2.5 s,
/// FreeType 0.94 s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextShaping {
    /// HarfBuzz with ligatures and complex scripts.
    Full,
    /// HarfBuzz kerning without ligatures; same line breaks as full.
    #[default]
    Light,
    /// FreeType kerning only: fastest, plainest.
    #[serde(rename = "freetype")]
    FreeType,
}
impl TextShaping {
    pub const ALL: [TextShaping; 3] = [TextShaping::Full, TextShaping::Light, TextShaping::FreeType];
}

/// How the engine hints glyphs to the pixel grid. Hinting never moves text
/// (crengine hints up and down only and measures widths from the outlines), so
/// a change only redraws and isn't part of the pre-layout key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontHinting {
    /// FreeType's autohinter.
    #[default]
    Automatic,
    /// The instructions in the font file, where it has them.
    FontsOwn,
}

/// Effective shaping for a book: promotes `Light` to `Full` when the book's
/// language (or title when untagged) uses a script that needs contextual
/// shaping (joining, reordering, stacking: Arabic, Hebrew, Indic, Thai and
/// their kin), leaving explicit `Full` and `FreeType` choices unchanged.
/// Scripts that `Light` sets well (Latin, CJK, Hangul, Armenian, Ethiopic…)
/// stay `Light`, so their cached layouts stay valid and they lay out faster.
pub fn effective_shaping(setting: TextShaping, language: &str, title: &str) -> TextShaping {
    use unicode_script::{Script, UnicodeScript};
    if setting != TextShaping::Light {
        return setting;
    }
    let needs_full = |s: Script| {
        matches!(
            s,
            Script::Arabic
                | Script::Hebrew
                | Script::Syriac
                | Script::Thaana
                | Script::Nko
                | Script::Mongolian
                | Script::Devanagari
                | Script::Bengali
                | Script::Gurmukhi
                | Script::Gujarati
                | Script::Oriya
                | Script::Tamil
                | Script::Telugu
                | Script::Kannada
                | Script::Malayalam
                | Script::Sinhala
                | Script::Thai
                | Script::Lao
                | Script::Khmer
                | Script::Myanmar
                | Script::Tibetan
        )
    };
    if let Some(script) = crate::gfx::script_for_language(language) {
        if needs_full(script) { TextShaping::Full } else { TextShaping::Light }
    } else if title.chars().any(|c| needs_full(c.script())) {
        TextShaping::Full
    } else {
        TextShaping::Light
    }
}

/// Whether a book reads right-to-left: its declared page progression
/// when it has one, else whether its language's script is right-to-left.
/// The direction itself, without the flip-page-turns setting: the reader
/// gates page turns on that setting, but the two-page decision, opens and
/// pre-layout always use this.
pub fn book_is_rtl(progression: Option<crate::library::PageProgression>, language: &str) -> bool {
    match progression {
        Some(crate::library::PageProgression::Rtl) => true,
        Some(crate::library::PageProgression::Ltr) => false,
        None => crate::gfx::script_for_language(language).is_some_and(crate::gfx::is_rtl_script),
    }
}

/// `Typography::font` for the book's own fonts. A saved value, never
/// translated: the font rows show `font-publisher` in its place.
pub const PUBLISHER_FONT: &str = "Publisher font";

/// An open book, laid out into pages for one screen size and typography.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Typography {
    pub font: String,
    pub size_pt: f32,
    /// CSS weight of regular text (400); bold text moves with it.
    pub weight: i32,
    /// Steps of glyph gamma from none (0); higher is darker. Only redraws.
    pub contrast: i32,
    /// Line height, percent of the font's or of the book's own (see
    /// `book_line_spacing`).
    pub line_spacing: i32,
    /// Width of spaces, percent of the font's.
    pub word_spacing: i32,
    pub paragraphs: Paragraphs,
    /// With `Paragraphs::Spaced`, keep a first-line indent too ("Both"). A
    /// field of its own, not a `Paragraphs` value: an older version after a
    /// rollback ignores it, but an unknown value would reset all of
    /// `typography`.
    pub spaced_indent: bool,
    /// With `Paragraphs::Spaced`, the gap after a paragraph in percent of an
    /// em. A field of its own for the same reason as `spaced_indent`.
    pub paragraph_spacing: i32,
    pub alignment: Alignment,
    pub hyphenate: bool,
    /// The book's own CSS (sizes, indents, colours); off uses only Verso's.
    pub book_styles: bool,
    /// The book's own page margins (on `body`); off leaves only Verso's.
    pub book_margins: bool,
    /// The book's own line heights, which `line_spacing` then scales; off
    /// scales only the font's, so every book is spaced alike.
    pub book_line_spacing: bool,
    /// The old Narrow/Normal/Wide preset, read once to migrate settings into
    /// `PageLayout` and never written again.
    #[serde(rename = "margins", skip_serializing)]
    pub legacy_margins: Option<usize>,
    /// Line spacing before beta.11: 0, 1 or 2 for 100, 120 or 140 percent.
    /// Read once into `line_spacing` and never written again.
    #[serde(rename = "spacing", skip_serializing)]
    pub legacy_spacing: Option<usize>,
    /// Justification before beta.12; false (left) becomes `Alignment::Left`.
    /// Read once into `alignment` and never written again.
    #[serde(rename = "justify", skip_serializing)]
    pub legacy_justify: Option<bool>,
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            font: "Literata".into(),
            size_pt: 10.0,
            weight: 400,
            contrast: 0,
            line_spacing: 120,
            word_spacing: 100,
            paragraphs: Paragraphs::Book,
            spaced_indent: false,
            paragraph_spacing: 60,
            alignment: Alignment::Book,
            hyphenate: true,
            book_styles: true,
            book_margins: true,
            book_line_spacing: true,
            legacy_margins: None,
            legacy_spacing: None,
            legacy_justify: None,
        }
    }
}

/// How paragraphs are set apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paragraphs {
    /// As the book's CSS says.
    #[default]
    Book,
    /// A first-line indent and no gap.
    Indented,
    /// A gap, and no indent unless `Typography::spaced_indent`.
    Spaced,
}

/// Text alignment for body copy; overrides preserve `center` and `right`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    /// As the book's CSS says (justified by default via `epub.css` or `fb2.css`).
    #[default]
    Book,
    /// Ragged right (replaces `justify`, keeps `center` and `right`).
    Left,
    /// Justified (replaces `left`/`start` on `p, li`, keeps `center` and `right`).
    Justify,
}
impl Alignment {
    pub const ALL: [Alignment; 3] = [Alignment::Book, Alignment::Left, Alignment::Justify];
}

/// A setting's range and step.
#[derive(Clone, Copy, Debug)]
pub struct Steps {
    pub min: i32,
    pub max: i32,
    pub step: i32,
    /// From this value up, steps of `coarse_step` instead.
    pub coarse_from: i32,
    pub coarse_step: i32,
}
impl Steps {
    pub const fn new(min: i32, max: i32, step: i32) -> Self {
        Self { min, max, step, coarse_from: max, coarse_step: step }
    }
    /// Steps of `step` from `from` up.
    pub const fn coarse(self, from: i32, step: i32) -> Self {
        Self { coarse_from: from, coarse_step: step, ..self }
    }
    pub fn clamp(self, v: i32) -> i32 {
        v.clamp(self.min, self.max)
    }
    /// One step up (`more`) or down, within the range.
    pub fn next(self, v: i32, more: bool) -> i32 {
        let coarse = if more { v >= self.coarse_from } else { v > self.coarse_from };
        let step = if coarse { self.coarse_step } else { self.step };
        self.clamp(v + if more { step } else { -step })
    }
}

impl Typography {
    /// Points: 1 pt steps up to 24, then 2 pt steps for large print.
    pub const SIZE: Steps = Steps::new(6, 48, 1).coarse(24, 2);
    pub const WEIGHT: Steps = Steps::new(300, 700, 25);
    /// Gamma 0.8 to 8.0 (crengine's table index 10 to 49). Past +16 a step jumps 6.
    pub const CONTRAST: Steps = Steps::new(-5, 34, 1).coarse(16, 6);
    pub const LINE_SPACING: Steps = Steps::new(90, 200, 5);
    pub const WORD_SPACING: Steps = Steps::new(50, 200, 10);
    pub const PARAGRAPH_SPACING: Steps = Steps::new(20, 200, 10);

    pub fn normalize(&mut self) {
        if let Some(spacing) = self.legacy_spacing.take() {
            self.line_spacing = [100, 120, 140][spacing.min(2)];
        }
        if self.legacy_justify.take() == Some(false) {
            self.alignment = Alignment::Left;
        }
        self.size_pt = self.clamped_size();
        self.weight = Self::WEIGHT.clamp(self.weight);
        self.contrast = Self::CONTRAST.clamp(self.contrast);
        self.line_spacing = Self::LINE_SPACING.clamp(self.line_spacing);
        self.word_spacing = Self::WORD_SPACING.clamp(self.word_spacing);
        self.paragraph_spacing = Self::PARAGRAPH_SPACING.clamp(self.paragraph_spacing);
    }
    /// The automatic size, in whole points, of text read beside the book:
    /// nine tenths of the book's, so the default 10 pt gives the interface's
    /// 9 pt, and at most 14 pt, so a small card still holds a few lines.
    pub fn companion_pt(&self) -> i32 {
        ((self.clamped_size() * 0.9).round() as i32).clamp(9, 14)
    }
    /// The engine's font size in pixels.
    pub fn font_px(&self, dpi: f32) -> i32 {
        (self.clamped_size() * dpi / 72.0).round() as i32
    }
    fn clamped_size(&self) -> f32 {
        let (min, max) = (Self::SIZE.min as f32, Self::SIZE.max as f32);
        if self.size_pt.is_finite() { self.size_pt.clamp(min, max) } else { 10.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Position(pub String);

/// Stable DOM positions, with an exclusive end. Never pixel offsets or page numbers.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TextRange {
    pub start: Position,
    pub end: Position,
}

/// A page's opening words, for a page bookmark (`CreDocument::page_opening`).
/// The range runs from where the page starts to the end of `text`; on a page
/// without text the end and the text are empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub range: TextRange,
    pub text: String,
    /// Characters of text before the start, for generated page labels.
    /// None until the book's text offsets have been collected, and for PDFs.
    pub offset: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub range: TextRange,
    pub text: String,
    /// Screen coordinates on the explicitly requested page.
    pub rects: Vec<crate::geom::Rect>,
    pub start_page: usize,
    pub start_visible: bool,
    pub end_visible: bool,
    /// Whether the character at the start, and the last one before the end,
    /// were laid out right to left: each handle sits on its endpoint's logical edge.
    pub start_rtl: bool,
    pub end_rtl: bool,
    /// What a long-press ([`SelectionQuery::Word`]) found around the selected
    /// unit, for dictionary lookup to find a longer match; `None` for other
    /// queries and documents without it.
    pub context: Option<LookupContext>,
    /// Characters of text before the selection's start, for generated page
    /// labels on a new highlight. None until the book's text offsets have
    /// been collected, and for PDFs.
    pub offset: Option<u64>,
}

/// The units around a long-pressed word, in reading order within its
/// paragraph: grapheme clusters in scripts written without spaces (Chinese,
/// Japanese, Thai, Lao, Khmer, Burmese), where the selection is one cluster,
/// and words in the same clause otherwise. Furigana are left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookupContext {
    /// The units' text: words joined by one space, clusters joined directly.
    pub text: String,
    pub units: Vec<ContextUnit>,
    /// The selected unit's index.
    pub anchor: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextUnit {
    /// Its bytes in [`LookupContext::text`].
    pub span: std::ops::Range<usize>,
    pub range: TextRange,
}

/// The text under a highlight rectangle, for placing underlines and
/// strikethroughs: its baseline (screen y), and its font's x-height and
/// underline offset below the baseline, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLine {
    pub baseline: i32,
    pub x_height: i32,
    pub underline: i32,
}

#[derive(Clone, Debug)]
pub enum SelectionQuery {
    Word(crate::geom::Point),
    /// Union a word with the fixed anchor; a collapsed anchor adjusts a handle.
    Extend {
        anchor: TextRange,
        focus: crate::geom::Point,
    },
    #[allow(dead_code)] // Public extraction API for subsequent reading tools; exercised by engine tests.
    Range(TextRange),
    Geometry(TextRange),
    /// A PDF search hit's rectangles (page points) on the part `at` names;
    /// answered with their screen rects only.
    Boxes {
        at: Position,
        boxes: Vec<[f32; 4]>,
    },
}

/// Where a link in the book leads (see `CreDocument::link`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub target: Position,
    /// Set when the target is a footnote to show in place rather than jump to.
    pub note: Option<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The marker's text without brackets: "12", "*", or a linked phrase.
    pub label: String,
    /// The note as simple HTML: blocks, line breaks, bold, italic, scripts.
    pub html: String,
}

/// One match from book search, with the text around it in the same block.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub range: TextRange,
    /// Valid for the layout that produced it.
    pub page: usize,
    pub before: String,
    pub matched: String,
    pub after: String,
    /// A PDF hit's rectangles on its page, in points (`[x0, y0, x1, y1]`,
    /// one per line it spans). Empty for books.
    pub boxes: Vec<[f32; 4]>,
    /// Characters of text before the match, for generated page labels.
    /// None until the book's text offsets have been collected, and for
    /// PDFs.
    pub offset: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchStatus {
    #[default]
    Searching,
    Finished,
    /// Stopped at the engine's hit limit.
    Limited,
}

/// The hits found by one bounded search step.
#[derive(Clone, Debug, Default)]
pub struct SearchBatch {
    pub hits: Vec<SearchHit>,
    pub searched_pages: usize,
    pub pages: usize,
    pub status: SearchStatus,
}

#[derive(Clone, Debug)]
pub struct TocEntry {
    pub title: String,
    pub level: usize,
    pub page: usize,
    pub position: Position,
    /// Where the entry starts, in ten-thousandths of the book's height (the
    /// units of `PageList::starts`); None when unknown.
    pub y: Option<u16>,
}

/// The pages of a layout, for main page numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageList {
    /// Where each page starts, in ten-thousandths of the book's height.
    pub starts: Vec<u16>,
    /// Each page's flow (0 main text, above 0 a non-linear flow); empty when
    /// every page is main text.
    pub flows: Vec<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageMapEntry {
    pub label: String,
    pub page: usize,
}

/// The publisher's page numbers (EPUB page-list / pageMap / NCX pageList),
/// sorted by screen page. Empty when the book has none: everything that
/// would show book pages shows screen pages then.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageMap {
    pub entries: Vec<PageMapEntry>,
}

impl PageMap {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The last entry's label when it is a plain ASCII number (e.g. `"340"`).
    pub fn total_label(&self) -> Option<&str> {
        let last = strip_label_prefix(self.entries.last()?.label.as_str());
        (!last.is_empty() && last.len() <= MAX_PAGE_LABEL_CHARS && last.bytes().all(|b| b.is_ascii_digit()))
            .then_some(last)
    }

    /// First and last book-page labels visible on 0-based `screen_page`,
    /// assuming `entries` is sorted by `page`.
    pub fn labels_on(&self, screen_page: usize) -> Option<(&str, &str)> {
        let start = self.entries.partition_point(|e| e.page < screen_page);
        let end = self.entries.partition_point(|e| e.page <= screen_page);
        if start < end {
            Some((self.entries[start].label.as_str(), self.entries[end - 1].label.as_str()))
        } else if start > 0 {
            let label = self.entries[start - 1].label.as_str();
            Some((label, label))
        } else {
            None
        }
    }

    /// Book page label(s) for `screen_page`: `"12"` or `"12–13"`.
    pub fn format_page(&self, screen_page: usize) -> Option<String> {
        let (first, last) = self.labels_on(screen_page)?;
        let first = clean_label(first);
        let last = clean_label(last);
        if first.is_empty() || last.is_empty() {
            return None;
        }
        Some(if first == last { first } else { format!("{first}–{last}") })
    }

    /// Status-bar form for `screen_page`: `"12 / 340"`, `"12–13 / 340"`, or
    /// `"iv"` when the active label or total is non-numeric.
    pub fn format_bar(&self, screen_page: usize) -> Option<String> {
        let (first, last) = self.labels_on(screen_page)?;
        let first = clean_label(first);
        let last = clean_label(last);
        if first.is_empty() || last.is_empty() {
            return None;
        }
        let page = if first == last { first } else { format!("{first}–{last}") };
        if let Some(total) = self.total_label()
            && last.bytes().all(|b| b.is_ascii_digit())
        {
            Some(format!("{page} / {total}"))
        } else {
            Some(page)
        }
    }

    /// Label for one point (Contents entry, search hit, highlight, return
    /// label): 1-based screen page in `Screen` mode or with an empty map;
    /// the first cleaned book-page label on `screen_page` in `Book` mode
    /// (`None` before the first marker).
    pub fn point_label(&self, mode: PageNumbers, screen_page: usize) -> Option<String> {
        if mode == PageNumbers::Screen || self.is_empty() {
            return Some((screen_page + 1).to_string());
        }
        let (first, _) = self.labels_on(screen_page)?;
        let label = clean_label(first);
        (!label.is_empty()).then_some(label)
    }

    /// Label for the current reading position (Contents header, Reader Menu):
    /// `"N / total"` in `Screen` mode or with an empty map; `format_bar`
    /// (`"12–13 / 340"` or `"iv"`, `None` before the first marker) in `Book`
    /// mode. Returns `None` while `screen_pages == 0`.
    pub fn position_label(&self, mode: PageNumbers, screen_page: usize, screen_pages: usize) -> Option<String> {
        if screen_pages == 0 {
            return None;
        }
        let page = screen_page.min(screen_pages - 1);
        if mode == PageNumbers::Screen || self.is_empty() {
            return Some(format!("{} / {screen_pages}", page + 1));
        }
        self.format_bar(page)
    }
}

/// Generated pages for a book with no publisher page list: one page per
/// `chars` characters of its text, so a label is a division on a text
/// offset and doesn't move with font, size, margins or spacing. The total
/// counts all of the book's text, notes included, so leaving notes out of
/// progress can't move it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StablePages {
    /// Characters of text before a page.
    pub length: u64,
    /// Characters per generated page.
    pub chars: u32,
}

impl StablePages {
    /// Total generated pages: `max(1, ceil(length / chars))`.
    pub fn total(self) -> u64 {
        let chars = u64::from(self.chars.max(1));
        (self.length.div_ceil(chars)).max(1)
    }

    /// The generated page a point at text offset `offset` is on:
    /// `offset / chars + 1`, clamped to the total.
    pub fn page_at(self, offset: u64) -> u64 {
        let chars = u64::from(self.chars.max(1));
        (offset / chars + 1).min(self.total())
    }

    /// Point label for a point at `offset`: its generated page.
    pub fn point_label(self, offset: u64) -> String {
        self.page_at(offset).to_string()
    }

    /// Position label for a screen page starting at `offset`: `"N / total"`.
    /// The book's last screen page (`last`) reads the total even before the
    /// last generated page starts.
    pub fn position_label(self, offset: u64, last: bool) -> String {
        let total = self.total();
        format!("{} / {total}", if last { total } else { self.page_at(offset) })
    }
}

/// Whether a book with no publisher page list gets generated pages, screen
/// pages, or neither yet. While the text map is unknown the book may still
/// turn out to have generated pages, so labels wait blank instead of
/// showing screen pages and then flipping when the map arrives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GeneratedPages {
    /// Screen pages: a PDF, a book with no text, or a picture book.
    #[default]
    Screen,
    /// The text map hasn't arrived yet.
    Waiting,
    /// Generated pages from the book's text length.
    Generated(StablePages),
}

/// Page-number inputs shared by UI that formats page labels.
#[derive(Clone, Copy)]
pub struct PageNumbering<'a> {
    pub map: &'a PageMap,
    pub mode: PageNumbers,
    /// Hidden pages: screen page numbers count main pages only, and a hidden
    /// page shows its place in its run. `Hidden::none()` for raw numbers
    /// (highlights and exports).
    pub hidden: &'a Hidden,
    /// Generated pages for a book with no publisher page list: screen
    /// pages, the text map still to come, or generated pages.
    pub stable: GeneratedPages,
}

impl PageNumbering<'_> {
    pub fn uses_generated(self) -> bool {
        self.mode == PageNumbers::Book && self.map.is_empty() && matches!(self.stable, GeneratedPages::Generated(_))
    }

    /// Screen pages: `Screen` mode.
    fn screen_mode(self) -> bool {
        self.mode == PageNumbers::Screen
    }

    /// `PageMap::point_label`, with main screen page numbers (`"[i]"` on a
    /// hidden page). A generated page needs the point's text offset; a point
    /// with none shows no label, as front matter before the first publisher
    /// page already does. While the text map is outstanding there is no
    /// label either; screen pages show where generated pages don't apply
    /// (a PDF, a picture book, a book with no text), offset or not.
    pub fn point_label(self, screen_page: usize, offset: Option<u64>) -> Option<String> {
        if self.screen_mode() {
            return Some(self.hidden.point_label(screen_page));
        }
        if !self.map.is_empty() {
            return self.map.point_label(self.mode, screen_page);
        }
        match self.stable {
            GeneratedPages::Screen => Some(self.hidden.point_label(screen_page)),
            GeneratedPages::Waiting => None,
            GeneratedPages::Generated(stable) => Some(stable.point_label(offset?)),
        }
    }

    /// `PageMap::position_label`, with main screen page numbers and total
    /// (`"[i / n]"` on a hidden page). On the book's last screen page a
    /// generated label reads the total even before the last generated page
    /// starts; pass the point's text offset where known.
    pub fn position_label(self, screen_page: usize, offset: Option<u64>, screen_pages: usize) -> Option<String> {
        if self.screen_mode() {
            if screen_pages == 0 {
                return None;
            }
            return Some(self.hidden.label(screen_page.min(screen_pages - 1), screen_pages));
        }
        if !self.map.is_empty() {
            return self.map.position_label(self.mode, screen_page, screen_pages);
        }
        if screen_pages == 0 {
            return None;
        }
        match self.stable {
            GeneratedPages::Screen => Some(self.hidden.label(screen_page.min(screen_pages - 1), screen_pages)),
            GeneratedPages::Waiting => None,
            GeneratedPages::Generated(stable) => Some(stable.position_label(offset?, screen_page + 1 >= screen_pages)),
        }
    }
}

/// Maximum characters kept in a cleaned publisher page label.
const MAX_PAGE_LABEL_CHARS: usize = 12;

/// Maximum raw UTF-8 bytes inspected when cleaning a publisher page label.
const MAX_RAW_PAGE_LABEL_BYTES: usize = 256;

fn bound_raw_label(raw: &str) -> &str {
    if raw.len() <= MAX_RAW_PAGE_LABEL_BYTES {
        return raw;
    }
    let mut end = MAX_RAW_PAGE_LABEL_BYTES;
    while !raw.is_char_boundary(end) {
        end -= 1;
    }
    &raw[..end]
}

fn strip_label_prefix(raw: &str) -> &str {
    let mut s = bound_raw_label(raw).trim_matches(|c: char| c.is_whitespace() || c.is_control());
    loop {
        let mut stripped = false;
        for prefix in ["page", "p."] {
            if let Some(head) = s.get(..prefix.len())
                && head.eq_ignore_ascii_case(prefix)
                && s[prefix.len()..].chars().next().is_some_and(char::is_whitespace)
            {
                s = s[prefix.len()..].trim_start_matches(|c: char| c.is_whitespace() || c.is_control());
                stripped = true;
                break;
            }
        }
        if !stripped {
            return s;
        }
    }
}

fn clean_label(raw: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut in_space = false;
    // Control characters are dropped before the prefix is stripped: dropping
    // them after could join a new prefix ("Pa\0ge 12"), and cleaning twice
    // (at build and at display) would then disagree.
    let kept: String = bound_raw_label(raw).chars().filter(|&c| c.is_whitespace() || !c.is_control()).collect();
    for ch in strip_label_prefix(&kept).chars() {
        if ch.is_whitespace() {
            in_space = !out.is_empty();
        } else if !ch.is_control() {
            if in_space {
                if count == MAX_PAGE_LABEL_CHARS {
                    return truncate_label(&out);
                }
                out.push(' ');
                count += 1;
                in_space = false;
            }
            if count == MAX_PAGE_LABEL_CHARS {
                return truncate_label(&out);
            }
            out.push(ch);
            count += 1;
        }
    }
    out
}

fn truncate_label(s: &str) -> String {
    let prefix: String = s.chars().take(MAX_PAGE_LABEL_CHARS - 1).collect();
    format!("{}…", prefix.trim_end())
}

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    pub title: String,
    pub authors: String,
    pub language: String,
    pub publisher_fonts: bool,
    /// A comic's `Manga` in ComicInfo.xml; `None` for books and PDFs.
    pub page_progression: Option<crate::library::PageProgression>,
}

#[derive(Clone, Debug)]
pub struct FontFace {
    pub name: String,
    pub file: Option<PathBuf>,
}

pub trait Document {
    fn select(&mut self, page: usize, query: &SelectionQuery) -> Result<Option<Selection>>;
    /// Starts a literal, case-insensitive search from the start of the book.
    fn search_start(&mut self, query: &str) -> Result<()>;
    /// Continues the search for about `budget`, returning only the new hits.
    fn search_step(&mut self, budget: std::time::Duration) -> Result<SearchBatch>;
    fn page_info(&mut self) -> Result<PageInfo>;
    fn go_to_position(&mut self, position: &Position) -> Result<()>;
    /// Text offsets of `positions` (e.g. chapter starts) and the book's
    /// text length — 0 for a book with no text, sent all the same so the
    /// empty book is told apart from one whose map hasn't arrived. None
    /// where offsets don't apply (e.g. PDF); such a book never gets a map.
    fn text_offsets(&mut self, positions: &[Position]) -> Option<(Vec<Option<u64>>, u64)>;
    /// Merged, sorted `[start, end)` character-offset ranges of marked
    /// non-linear blocks (footnotes, endnotes, `linear="no"` spine items).
    /// Empty when the format has none (e.g. PDF).
    fn hidden_ranges(&mut self) -> Vec<(u64, u64)> {
        Vec::new()
    }
    /// Where each page of the current layout starts and its flow, in one
    /// pass over the pages. Empty where the format has neither (e.g. PDF).
    fn page_list(&mut self) -> PageList {
        PageList::default()
    }
    /// Whether the engine recorded any non-linear flows for this document.
    fn has_non_linear_flows(&mut self) -> bool {
        false
    }
    fn toc(&mut self) -> Result<Vec<TocEntry>>;
    /// Works out the contents' pages for about `budget` (`restart` after a
    /// layout); true once `toc()` reads them without more work.
    fn resolve_toc(&mut self, _restart: bool, _budget: std::time::Duration) -> Result<bool> {
        Ok(true)
    }
    /// The publisher's page map; empty when the book has none.
    fn page_map(&mut self) -> PageMap {
        PageMap::default()
    }
    fn metadata(&mut self) -> Metadata;
    fn set_typography(&mut self, t: &Typography, dpi: u32, layout: &PageLayout) -> Result<()>;
    /// Sets only `Typography::contrast`: pages draw lighter or darker in the
    /// same layout.
    fn set_contrast(&mut self, contrast: i32);
    /// The contrast pages are drawn with now.
    fn contrast(&self) -> i32;

    fn page_count(&mut self) -> usize;
    /// 0-based.
    fn current_page(&mut self) -> usize;
    fn go_to_page(&mut self, page: usize);
    /// Draws the current page as 8-bit gray (0 = black), `stride` bytes per row.
    fn draw(&mut self, out: &mut [u8], stride: usize, dark: bool) -> Result<()>;
    /// Draws the current page as 32-bit opaque RGBA (`[R, G, B, 255]`), `stride` bytes per row.
    fn draw_rgba(&mut self, out: &mut [u8], stride: usize, dark: bool) -> Result<()>;
}

/// Where the engine finds its data and the books, per device.
#[derive(Clone, Debug)]
pub struct Paths {
    /// crengine's CSS files and `hyph/` patterns.
    pub engine_data: PathBuf,
    /// crengine's document cache (makes re-opening big books fast).
    pub cache: Option<PathBuf>,
    /// Folders scanned for .ttf/.otf files.
    pub font_dirs: Vec<PathBuf>,
    /// Default reading font family.
    pub font_face: String,
}

impl Paths {
    /// Device defaults, overridable with VERSO_FONT_DIRS
    /// (colon-separated), VERSO_FONT_FACE and VERSO_CACHE.
    pub fn for_device() -> Self {
        let device = crate::platform::storage::paths();
        let font_dirs = match std::env::var("VERSO_FONT_DIRS") {
            Ok(v) => v.split(':').filter(|s| !s.is_empty()).map(PathBuf::from).collect(),
            Err(_) => with_font_packs(&device.font_dirs, device.font_packs.as_deref()),
        };
        let mut p = Self {
            engine_data: device.engine_data.clone(),
            cache: Some(device.cache.clone()),
            font_dirs,
            font_face: "Literata".into(),
        };
        if let Ok(v) = std::env::var("VERSO_FONT_FACE") {
            p.font_face = v;
        }
        if let Some(v) = std::env::var_os("VERSO_CACHE") {
            p.cache = Some(v.into());
        }
        p
    }
}

/// `dirs` with each subfolder of `packs` (sorted) right after it, so
/// installed font packs register.
fn with_font_packs(dirs: &[PathBuf], packs: Option<&std::path::Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in dirs {
        out.push(dir.clone());
        if Some(dir.as_path()) == packs {
            let mut subs: Vec<PathBuf> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_dir())
                .collect();
            subs.sort();
            out.extend(subs);
        }
    }
    out
}

#[cfg(all(test, feature = "desktop"))]
mod tests;
