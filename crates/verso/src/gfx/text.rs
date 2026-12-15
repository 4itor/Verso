//! Text layout and drawing with cosmic-text.
//!
//! The UI fonts are compiled into the binary, so the app can always draw text,
//! even if its folder on the device is incomplete: Inter for controls and
//! labels, Literata for titles, and a subset of Noto Sans for the phonetic
//! letters and marks both lack. Laid-out text is cached, so redrawing a whole
//! screen every frame stays cheap.
//!
//! `Family::Sans` is configurable: `set_ui_font` points it at a font file the
//! reader chose (loaded memory-mapped, with its sibling weights), with Inter
//! kept as the fallback for missing glyphs. Sans text is shaped at the nominal
//! size times 0.727 over the font's cap height (clamped to 0.8-1.25), so
//! capitals match Inter's and widgets keep their geometry. Changing the font
//! clears the layout, sample and glyph caches. `Family::Note` does the same
//! for a footnote's text with the book's font and Literata (`set_note_font`).

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cosmic_text::{
    Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Fallback, Family as CtFamily, FontSystem, LineIter, Metrics,
    PhysicalGlyph, Shaping, SwashCache, SwashContent, Wrap, fontdb,
};
use unicode_script::Script;

use super::Canvas;
use crate::geom::Rect;

mod scripts;
pub use scripts::{is_rtl_script, is_traditional_chinese, script_for_language};
pub mod styled;

const INTER_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf");
const LITERATA_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/Literata-Regular.ttf");
const LITERATA_SEMIBOLD: &[u8] = include_bytes!("../../../../assets/fonts/Literata-SemiBold.ttf");
const LITERATA_ITALIC: &[u8] = include_bytes!("../../../../assets/fonts/Literata-Italic.ttf");
const LITERATA_SEMIBOLD_ITALIC: &[u8] = include_bytes!("../../../../assets/fonts/Literata-SemiBoldItalic.ttf");
/// Noto Sans cut down with `hb-subset --instance=wght=400 --no-hinting` and
/// `--layout-features=mark,mkmk,ccmp` to U+0250-036F, U+1D00-1DBF and the plain
/// letters: a mark is only placed on a letter of its own font.
const NOTO_IPA: &[u8] = include_bytes!("../../../../assets/fonts/NotoSans-IPA.ttf");

/// Inter before the rest, so Noto only draws what Inter can't.
struct InterFirst;

impl Fallback for InterFirst {
    fn common_fallback(&self) -> &[&'static str] {
        scripts::COMMON_FALLBACK
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }

    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        scripts::fallback_families(script, locale)
    }
}

/// Laid-out texts kept at most, in two generations: when the newer one is
/// full it becomes the older one, and texts still drawn move back from it,
/// so a full cache never makes a frame shape everything again.
const CACHE_LIMIT: usize = 512;
/// Rasterized glyphs kept between frames (`trim_glyphs`): a few screens
/// of mixed sizes and scripts, a few megabytes at most.
const GLYPH_CACHE_LIMIT: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Inter, or the interface font chosen in its place
    /// (`TextRenderer::set_ui_font`): controls, labels, everything you tap.
    Sans,
    /// Literata: screen titles and book titles.
    Serif,
    Book(u16),
    /// The book's font for the text of a footnote
    /// (`TextRenderer::set_note_font`), or Literata. Only for styled text:
    /// plain layouts are cached and wouldn't notice the font changing.
    Note,
}

impl Family {
    /// Height of capital letters, as a fraction of the font size. Text is
    /// centred on its capitals, so labels look centred in their boxes.
    fn cap_height(self) -> f32 {
        match self {
            Family::Sans => 0.727,
            Family::Serif | Family::Book(_) | Family::Note => 0.700,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    SemiBold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size in pixels.
    pub size: f32,
    pub weight: Weight,
    pub family: Family,
    /// 0 = black, 255 = white.
    pub gray: u8,
    /// Extra space between letters, in em (0.08 = 8% of the font size).
    pub tracking: f32,
}

impl TextStyle {
    pub const fn new(size: f32, weight: Weight, family: Family) -> Self {
        Self { size, weight, family, gray: 0, tracking: 0.0 }
    }

    pub const fn gray(self, gray: u8) -> Self {
        Self { gray, ..self }
    }

    pub const fn weight(self, weight: Weight) -> Self {
        Self { weight, ..self }
    }

    #[allow(dead_code)] // for screens still to come
    pub const fn size(self, size: f32) -> Self {
        Self { size, ..self }
    }

    #[allow(dead_code)] // for screens still to come
    pub const fn family(self, family: Family) -> Self {
        Self { family, ..self }
    }

    pub const fn tracking(self, tracking: f32) -> Self {
        Self { tracking, ..self }
    }

    /// Distance between baselines of wrapped lines.
    pub fn line_height(&self) -> f32 {
        (self.size * 1.25).round()
    }
}

/// Everything besides the text that changes how it is laid out (colour
/// doesn't).
#[derive(PartialEq, Eq, Hash)]
struct Params {
    size: u32,
    weight: Weight,
    family: Family,
    tracking: u32,
    width: Option<u32>,
    /// 0 = no limit.
    max_lines: usize,
    align: HAlign,
}

impl Params {
    fn new(style: TextStyle, width: Option<f32>, max_lines: usize, align: HAlign) -> Self {
        Self {
            size: style.size.to_bits(),
            weight: style.weight,
            family: style.family,
            tracking: style.tracking.to_bits(),
            width: width.map(|w| w.to_bits()),
            max_lines,
            align,
        }
    }

    /// The cache key of `text` laid out with these.
    fn key(&self, text: &str) -> u64 {
        let mut hasher = std::hash::DefaultHasher::new();
        (text, self).hash(&mut hasher);
        hasher.finish()
    }
}

/// A shaped text, stored under the hash of its text and `Params` so that
/// looking it up copies nothing.
struct Layout {
    text: String,
    params: Params,
    buffer: Buffer,
    lines: Lines,
}

/// What drawing and measuring read from a layout, gathered once when it is
/// shaped.
#[derive(Clone, Copy, Default)]
struct Lines {
    count: usize,
    /// The widest line.
    width: f32,
    /// The bottom of the last line.
    height: f32,
    /// The baselines of the first and last lines.
    first_y: f32,
    last_y: f32,
    /// Some line runs right to left.
    rtl: bool,
}

impl Lines {
    fn of(buffer: &Buffer) -> Self {
        let mut lines = Self::default();
        for run in buffer.layout_runs() {
            if lines.count == 0 {
                lines.first_y = run.line_y;
            }
            lines.count += 1;
            lines.width = lines.width.max(run.line_w);
            lines.height = lines.height.max(run.line_top + run.line_height);
            lines.last_y = run.line_y;
            lines.rtl |= run.rtl;
        }
        lines
    }
}

/// A font the reader chose, in place of Inter for `Family::Sans` or of
/// Literata for `Family::Note`.
struct ChosenFace {
    family: String,
    /// Text is shaped at its size times this, so the font's capitals are as
    /// tall as those of the font it replaces.
    scale: f32,
    /// The weights of its upright and its italic faces: cosmic-text takes
    /// only a face of the exact weight asked for, so text asks for the
    /// nearest of these. Empty for a variable font, which draws any weight.
    upright: Vec<u16>,
    italic: Vec<u16>,
}

/// The font family names each `Family` shapes with, apart from the font
/// system so a name can be borrowed while shaping.
#[derive(Default)]
struct Families {
    ui: Option<ChosenFace>,
    note: Option<ChosenFace>,
    books: Vec<String>,
}

impl Families {
    /// The font chosen for `family`, if one is.
    fn chosen(&self, family: Family) -> Option<&ChosenFace> {
        match family {
            Family::Sans => self.ui.as_ref(),
            Family::Note => self.note.as_ref(),
            Family::Serif | Family::Book(_) => None,
        }
    }

    fn name(&self, family: Family) -> &str {
        if let Some(face) = self.chosen(family) {
            return &face.family;
        }
        match family {
            Family::Sans => "Inter",
            Family::Serif | Family::Note => "Literata",
            Family::Book(i) => self.books.get(i as usize).map_or("Literata", String::as_str),
        }
    }

    /// The weight `family` is shaped at: Inter's Regular or SemiBold, or
    /// a chosen font's nearest (SemiBold is usually its Bold). Italic text
    /// in a font without italics gets its upright faces, slanted.
    fn weight(&self, family: Family, semibold: bool, italic: bool) -> fontdb::Weight {
        let want = if semibold { fontdb::Weight::SEMIBOLD } else { fontdb::Weight::NORMAL };
        let Some(face) = self.chosen(family) else { return want };
        let weights = if italic && !face.italic.is_empty() { &face.italic } else { &face.upright };
        // A tie goes to the heavier face.
        let nearest = weights.iter().min_by_key(|&&w| (w.abs_diff(want.0), w < want.0));
        nearest.map_or(want, |&w| fontdb::Weight(w))
    }

    /// The size `style` is shaped at: its own, except for a chosen font,
    /// which is scaled.
    fn size(&self, style: &TextStyle) -> f32 {
        self.chosen(style.family).map_or(style.size, |face| style.size * face.scale)
    }
}

pub struct TextRenderer {
    fonts: FontSystem,
    families: Families,
    /// The interface font last asked for, so asking again does nothing.
    ui_request: Option<(String, PathBuf)>,
    /// The same for the footnotes' font.
    note_request: Option<(String, PathBuf)>,
    /// Font names whose file didn't load: not read (or logged) again.
    failed_book_fonts: HashSet<String>,
    script_dirs: Vec<PathBuf>,
    attempted_scripts: HashSet<Script>,
    loaded_script_files: HashSet<PathBuf>,
    glyphs: SwashCache,
    layouts: HashMap<u64, Layout>,
    /// The generation before `layouts` (`CACHE_LIMIT`).
    older: HashMap<u64, Layout>,
    /// The paragraphs `draw_sample` shaped last.
    sample: Option<Sample>,
    /// Times the interface font changed, for screens that keep measurements.
    ui_font_changes: u32,
}

/// `draw_sample`'s paragraphs shaped, one buffer each, and what for: the
/// Text settings preview draws the same sample on every press.
struct Sample {
    paragraphs: Vec<String>,
    /// The style without its gray, which shaping doesn't use.
    style: TextStyle,
    line_height: f32,
    indent: bool,
    justify: bool,
    width: i32,
    buffers: Vec<Buffer>,
}

impl TextRenderer {
    pub fn new() -> Self {
        Self::with_script_dirs(scripts::default_dirs())
    }

    /// Creates a renderer that loads on-demand script fonts from `script_dirs`.
    pub fn with_script_dirs(script_dirs: Vec<PathBuf>) -> Self {
        let mut db = fontdb::Database::new();
        for data in [
            INTER_REGULAR,
            INTER_SEMIBOLD,
            LITERATA_REGULAR,
            LITERATA_SEMIBOLD,
            LITERATA_ITALIC,
            LITERATA_SEMIBOLD_ITALIC,
            NOTO_IPA,
        ] {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
        }
        db.set_sans_serif_family("Inter");
        db.set_serif_family("Literata");
        Self {
            fonts: FontSystem::new_with_locale_and_db_and_fallback("en-US".into(), db, InterFirst),
            families: Families::default(),
            ui_request: None,
            note_request: None,
            failed_book_fonts: HashSet::new(),
            script_dirs,
            attempted_scripts: HashSet::new(),
            loaded_script_files: HashSet::new(),
            glyphs: SwashCache::new(),
            layouts: HashMap::new(),
            older: HashMap::new(),
            sample: None,
            ui_font_changes: 0,
        }
    }

    fn ensure_scripts(&mut self, text: &str) {
        scripts::ensure_for_text(
            text,
            &self.script_dirs,
            &mut self.attempted_scripts,
            &mut self.loaded_script_files,
            &mut self.fonts,
        );
    }

    /// Load a selected font locally, without copying any Kindle font off the device.
    pub fn book_family(&mut self, name: &str, path: Option<&std::path::Path>) -> Family {
        if let Some(i) = self.families.books.iter().position(|f| f == name) {
            return Family::Book(i as u16);
        }
        if self.failed_book_fonts.contains(name) {
            return Family::Serif;
        }
        if let Some(path) = path
            && let Err(e) = self.fonts.db_mut().load_font_file(path)
        {
            log::warn!("loading font preview {}: {e}", path.display());
            self.failed_book_fonts.insert(name.into());
            return Family::Serif;
        }
        let id = self.families.books.len();
        self.families.books.push(name.into());
        Family::Book(id as u16)
    }

    /// Draws `Family::Sans` in the font `name` from `file` instead of
    /// Inter, or in Inter again for `None`. Characters the font lacks still
    /// come from Inter. False when the file can't be read as a font: Inter
    /// stays. Cached layouts are dropped, so screens must measure again.
    pub fn set_ui_font(&mut self, font: Option<(&str, &Path)>) -> bool {
        let request = font.map(|(name, file)| (name.to_owned(), file.to_owned()));
        if request == self.ui_request {
            return font.is_none() || self.families.ui.is_some();
        }
        self.ui_request = request;
        self.families.ui = font.and_then(|(name, file)| self.load_chosen(name, file, Family::Sans));
        let sans = self.families.name(Family::Sans).to_owned();
        self.fonts.db_mut().set_sans_serif_family(sans);
        self.layouts.clear();
        self.older.clear();
        self.sample = None;
        self.glyphs.image_cache.clear();
        self.ui_font_changes = self.ui_font_changes.wrapping_add(1);
        font.is_none() || self.families.ui.is_some()
    }

    /// Draws `Family::Note` in the font `name` from `file`, or in Literata
    /// for `None` or a file that can't be read. Asking again for the same
    /// font does nothing, so a footnote sets it whenever it draws.
    pub fn set_note_font(&mut self, font: Option<(&str, &Path)>) {
        if font == self.note_request.as_ref().map(|(name, file)| (name.as_str(), file.as_path())) {
            return;
        }
        self.note_request = font.map(|(name, file)| (name.to_owned(), file.to_owned()));
        self.families.note = font.and_then(|(name, file)| self.load_chosen(name, file, Family::Note));
    }

    /// Drops the rasterized glyphs, all together, once they pass
    /// `GLYPH_CACHE_LIMIT`: cosmic-text never evicts, and rasterizing again
    /// is cheap next to a long session's worth of glyphs. Called before a
    /// frame draws, never during one, so a frame that needs more glyphs than
    /// the limit (CJK, many sizes) still reuses its own.
    pub fn trim_glyphs(&mut self) {
        if self.glyphs.image_cache.len() > GLYPH_CACHE_LIMIT {
            self.glyphs.image_cache.clear();
        }
    }

    /// Changes with each interface font `set_ui_font` switches to, so a
    /// screen that keeps measured text knows to measure it again.
    pub fn ui_font_changes(&self) -> u32 {
        self.ui_font_changes
    }

    /// Loads the font `name` from `file`, with its other weights and italics,
    /// to take the place of `role`'s own font.
    fn load_chosen(&mut self, name: &str, file: &Path, role: Family) -> Option<ChosenFace> {
        let what = if role == Family::Sans { "interface font" } else { "footnote font" };
        let from_file = |source: &fontdb::Source| match source {
            fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path == file,
            fontdb::Source::Binary(_) => false,
        };
        // A book font preview may have loaded the file already.
        let mut ids: Vec<_> = self.fonts.db().faces().filter(|f| from_file(&f.source)).map(|f| f.id).collect();
        if ids.is_empty() {
            ids = self.fonts.db_mut().load_font_source(fontdb::Source::File(file.to_owned())).to_vec();
        }
        let db = self.fonts.db();
        let faces: Vec<_> = ids.iter().filter_map(|&id| db.face(id)).collect();
        let named = |f: &&&fontdb::FaceInfo| f.families.iter().any(|(n, _)| n == name);
        let Some(face) = faces.iter().find(named).or(faces.first()) else {
            log::warn!("{what} {name}: {} isn't a readable font, using the default", file.display());
            return None;
        };
        let family = face.families.iter().find(|(n, _)| n == name).unwrap_or(&face.families[0]).0.clone();
        let (id, weight) = (face.id, face.weight);
        self.load_siblings(file, &family);
        let cap = self.fonts.get_font(id, weight).map_or(0.0, |font| {
            let metrics = font.as_swash().metrics(&[]);
            metrics.cap_height / f32::from(metrics.units_per_em.max(1))
        });
        // Broken or extreme metrics: no more than a quarter larger or smaller.
        let scale = if cap > 0.0 { (role.cap_height() / cap).clamp(0.8, 1.25) } else { 1.0 };
        // A variable font draws any weight itself.
        let variable = self
            .fonts
            .get_font(id, weight)
            .is_some_and(|font| font.as_swash().variations().any(|v| v.tag() == u32::from_be_bytes(*b"wght")));
        let (mut upright, mut italic) = (Vec::new(), Vec::new());
        if !variable {
            for f in self.fonts.db().faces().filter(|f| f.families.iter().any(|(n, _)| *n == family)) {
                let weights = if f.style == fontdb::Style::Normal { &mut upright } else { &mut italic };
                weights.push(f.weight.0);
            }
        }
        log::info!(
            "{what} {family} from {}, scaled {scale:.3}, weights {upright:?}, italic {italic:?}",
            file.display()
        );
        Some(ChosenFace { family, scale, upright, italic })
    }

    /// The rest of `family` beside `file` (Charis-Bold.ttf beside
    /// Charis-Regular.ttf), so bold and italic text stays in the chosen font
    /// rather than falling back to another. Only files whose names start like
    /// `file`'s are opened, and faces of another family are dropped again.
    fn load_siblings(&mut self, file: &Path, family: &str) {
        let (Some(dir), Some(stem)) = (file.parent(), file.file_stem().and_then(|s| s.to_str())) else { return };
        let prefix = stem.split(['-', '_']).next().unwrap_or(stem);
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        if prefix.len() < 3 {
            return;
        }
        let loaded: HashSet<PathBuf> = (self.fonts.db().faces())
            .filter_map(|f| match &f.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => Some(path.clone()),
                fontdb::Source::Binary(_) => None,
            })
            .collect();
        for path in entries.flatten().map(|e| e.path()) {
            let is_font = (path.extension().and_then(|e| e.to_str()))
                .is_some_and(|e| ["ttf", "otf", "ttc"].contains(&e.to_ascii_lowercase().as_str()));
            let named = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix));
            if !is_font || !named || loaded.contains(&path) {
                continue;
            }
            let ids = self.fonts.db_mut().load_font_source(fontdb::Source::File(path)).to_vec();
            for id in ids {
                let ours = self.fonts.db().face(id).is_some_and(|f| f.families.iter().any(|(n, _)| n == family));
                if !ours {
                    self.fonts.db_mut().remove_face(id);
                }
            }
        }
    }

    /// Size of the laid-out text: the widest line, and lines × line height.
    /// Lines wrap at `max_width`, if given.
    pub fn measure(&mut self, text: &str, style: TextStyle, max_width: Option<f32>) -> (f32, f32) {
        let key = self.ensure_layout(text, style, max_width, 0, HAlign::Left);
        let lines = self.layouts[&key].lines;
        (lines.width, lines.height)
    }

    /// Width of one line of text.
    pub fn width(&mut self, text: &str, style: TextStyle) -> f32 {
        self.measure(text, style, None).0
    }

    /// Width of the widest word of `text` (split at whitespace), each set
    /// on one line: `width` of each word, from one layout of the whole text
    /// rather than one cached layout per word.
    pub fn longest_word(&mut self, text: &str, style: TextStyle) -> f32 {
        let buffer = self.layout(text, style, None, 0, HAlign::Left);
        let mut longest = 0.0f32;
        for run in buffer.layout_runs() {
            let mut word = 0.0;
            for g in run.glyphs {
                if run.text[g.start..g.end].chars().all(char::is_whitespace) {
                    longest = longest.max(word);
                    word = 0.0;
                } else {
                    word += g.w;
                }
            }
            longest = longest.max(word);
        }
        longest
    }

    /// Split at shaped line boundaries, including empty paragraph lines.
    /// Shape at most 16 KiB at once, keeping long dictionary entries bounded.
    /// A piece's last, partial page is shaped again with the next piece, so
    /// the cut between pieces doesn't end a page early.
    pub fn pages(&mut self, source: &str, style: TextStyle, width: i32, height: i32) -> Vec<String> {
        let lines = (height as f32 / style.line_height()).floor().max(1.0) as usize;
        let mut pages = Vec::new();
        let mut remaining = source;
        while !remaining.is_empty() {
            let mut end = remaining.len().min(16384);
            while !remaining.is_char_boundary(end) {
                end -= 1;
            }
            if end < remaining.len()
                && let Some(space) = remaining[..end].rfind(char::is_whitespace)
                && space > end / 2
            {
                end = space + remaining[space..].chars().next().unwrap().len_utf8();
                // One CRLF is one break: never cut between its two bytes.
                if remaining[..end].ends_with('\r') && remaining[end..].starts_with('\n') {
                    end += 1;
                }
            }
            let text = &remaining[..end];
            let buffer = self.shape(text, style, Some(width.max(1) as f32), 0, HAlign::Left);
            let offsets = paragraph_offsets(text);
            let mut start = 0;
            for (i, run) in buffer.layout_runs().enumerate() {
                if i > 0 && i % lines == 0 {
                    let boundary = offsets[run.line_i] + run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
                    if boundary > start {
                        pages.push(text[start..boundary].to_owned());
                        start = boundary;
                    }
                }
            }
            if end < remaining.len() && start > 0 {
                remaining = &remaining[start..];
                continue;
            }
            if start < text.len() {
                pages.push(text[start..].to_owned());
            }
            remaining = &remaining[end..];
        }
        if pages.is_empty() {
            pages.push(String::new());
        }
        pages
    }

    /// Byte offsets where each wrapped line of `text` starts (at least `[0]`).
    /// Hard paragraph breaks start a new line too.
    pub fn line_starts(&mut self, text: &str, style: TextStyle, width: i32) -> Vec<usize> {
        let offsets = paragraph_offsets(text);
        let buffer = self.layout(text, style, Some(width.max(1) as f32), 0, HAlign::Left);
        let mut starts = vec![0];
        starts.extend(wrapped_rows(buffer, &offsets).map(|(_, start, _)| start).filter(|&s| s > 0));
        starts
    }

    /// Draws rows `rows` of `text` wrapped at `width` (the rows
    /// `line_starts` finds), one per `style.line_height()` from the top of
    /// `rect`. Each row is placed and clipped as `line` draws its text
    /// alone (without the space it wrapped at or trailing spaces), but from
    /// the one wrapped layout, so the text is shaped once.
    pub fn draw_wrapped(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        style: TextStyle,
        width: i32,
        rows: Range<usize>,
        rect: Rect,
    ) {
        let line_h = style.line_height() as i32;
        let row_rect = |row: usize| Rect::new(rect.x, rect.y + (row - rows.start) as i32 * line_h, rect.w, line_h);
        let key = self.ensure_layout(text, style, Some(width.max(1) as f32), 0, HAlign::Left);
        let offsets = paragraph_offsets(text);
        let cap = style.family.cap_height() * style.size;
        let Self { fonts, glyphs, layouts, .. } = self;
        for (row, _, run) in wrapped_rows(&layouts[&key].buffer, &offsets) {
            if row < rows.start {
                continue;
            }
            if row >= rows.end {
                break;
            }
            let rect = row_rect(row);
            // `line`'s vertical centring of a one-line layout, whose top is 0.
            let line_y = run.line_y - run.line_top;
            let top = (rect.y as f32 + rect.h as f32 / 2.0 - (line_y - cap + line_y) / 2.0).round();
            let x = rect.x as f32 - wrapped_space(&run, HAlign::Left);
            for glyph in run.glyphs {
                let phys = glyph.physical((x, top + line_y), 1.0);
                draw_glyph(glyphs, fonts, canvas, phys, style.gray, rect);
            }
        }
    }

    /// Visual x-offset from the left edge of `text` (drawn left-aligned in
    /// `max_width` via `line`) for the logical byte offset `cursor`.
    pub fn line_caret_x(&mut self, text: &str, cursor: usize, style: TextStyle, max_width: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        if !may_reorder(text) {
            // Pure left-to-right text, as `wrapped_caret_x` measures it.
            return self.width(&text[..cursor], style);
        }
        let key = if !text.contains(['\n', '\r']) {
            let key = self.ensure_layout(text, style, None, 0, HAlign::Left);
            let lines = self.layouts[&key].lines;
            if lines.count == 1 && !lines.rtl && max_width - lines.width >= 0.0 { Some(key) } else { None }
        } else {
            None
        };
        let key = key.unwrap_or_else(|| {
            let width = Some(max_width);
            let unlimited = self.find(text, &Params::new(style, width, 0, HAlign::Left));
            match unlimited {
                Some(key) if self.layouts[&key].lines.count <= 1 => key,
                _ => self.ensure_layout(text, style, width, 1, HAlign::Left),
            }
        });
        let Some(run) = self.layouts[&key].buffer.layout_runs().next() else {
            return 0.0;
        };
        let pos = run.cursor_position(&cosmic_text::Cursor::new(run.line_i, cursor)).unwrap_or(if run.rtl {
            0.0
        } else {
            run.line_w
        });
        (pos - wrapped_space(&run, HAlign::Left)).max(0.0)
    }

    /// Visual x-offset from the left edge of row `row` (of `text` wrapped at
    /// `width` via `draw_wrapped`) for the logical byte offset `cursor`.
    pub fn wrapped_caret_x(&mut self, text: &str, style: TextStyle, width: i32, row: usize, cursor: usize) -> f32 {
        let key = self.ensure_layout(text, style, Some(width.max(1) as f32), 0, HAlign::Left);
        let offsets = paragraph_offsets(text);
        let Some((_, start, run)) = wrapped_rows(&self.layouts[&key].buffer, &offsets).find(|(r, _, _)| *r == row)
        else {
            return 0.0;
        };
        if !run.rtl && !run.glyphs.iter().any(|g| g.level.is_rtl()) {
            let shown = shown_start_at(text, start, row).min(cursor);
            return self.width(&text[shown..cursor], style);
        }
        let local_cursor = cursor.saturating_sub(offsets[run.line_i]);
        let pos = run.cursor_position(&cosmic_text::Cursor::new(run.line_i, local_cursor)).unwrap_or(if run.rtl {
            0.0
        } else {
            run.line_w
        });
        (pos - wrapped_space(&run, HAlign::Left)).max(0.0)
    }

    /// Draws one line of text in `rect`, cut short with "…" if it's too wide,
    /// and centred vertically on its capital letters.
    ///
    /// A line that fits is drawn from the layout `width` uses, moved into
    /// place, so measuring a text and drawing it, or drawing it in boxes of
    /// different widths, shapes it once. Cosmic-text aligns a line by the
    /// same offset, so the glyphs land where its own alignment puts them.
    pub fn line(&mut self, canvas: &mut Canvas, text: &str, style: TextStyle, rect: Rect, align: HAlign) {
        if rect.is_empty() || text.is_empty() {
            return;
        }
        if !text.contains(['\n', '\r']) {
            let key = self.ensure_layout(text, style, None, 0, HAlign::Left);
            let lines = self.layouts[&key].lines;
            let room = rect.w as f32 - lines.width;
            if lines.count == 1 && !lines.rtl && room >= 0.0 {
                let dx = match align {
                    HAlign::Left => 0.0,
                    HAlign::Center => room / 2.0,
                    HAlign::Right => room,
                };
                self.paint(canvas, key, style, rect, HAlign::Left, dx);
                return;
            }
        }
        self.draw_lines(canvas, text, style, rect, align, 1);
    }

    /// Draws text wrapped to the width of `rect`, as many lines as fit (the
    /// last one ends in "…" if there's more), centred vertically.
    pub fn draw(&mut self, canvas: &mut Canvas, text: &str, style: TextStyle, rect: Rect, align: HAlign) {
        let fit = ((rect.h as f32 / style.line_height()).floor() as usize).max(1);
        self.draw_lines(canvas, text, style, rect, align, fit);
    }

    /// Draws at most `max_lines` lines (0 = no limit), centred vertically.
    pub fn draw_lines(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        style: TextStyle,
        rect: Rect,
        align: HAlign,
        max_lines: usize,
    ) {
        if rect.is_empty() || text.is_empty() {
            return;
        }
        let width = Some(rect.w as f32);
        // A layout without a line limit that is already cached, from
        // `measure` or an earlier draw, is the same layout when it fits.
        let unlimited = self.find(text, &Params::new(style, width, 0, align));
        let key = match unlimited {
            Some(key) if max_lines > 0 && self.layouts[&key].lines.count <= max_lines => key,
            _ => self.ensure_layout(text, style, width, max_lines, align),
        };
        self.paint(canvas, key, style, rect, align, 0.0);
    }

    /// Draws sample book paragraphs top-aligned inside `rect`, clipped strictly
    /// to `rect`, with explicit `line_height`, optional first-line `indent`,
    /// `para_gap` between paragraphs, and `justify` alignment. Lines that would
    /// be cut across the bottom edge are skipped after the first line.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sample(
        &mut self,
        canvas: &mut Canvas,
        paragraphs: &[&str],
        style: TextStyle,
        line_height: f32,
        indent: bool,
        para_gap: f32,
        justify: bool,
        rect: Rect,
    ) {
        if rect.is_empty() || paragraphs.is_empty() {
            return;
        }
        let line_height = line_height.max(1.0);
        let shaped = Sample {
            paragraphs: Vec::new(),
            style: style.gray(0),
            line_height,
            indent,
            justify,
            width: rect.w,
            buffers: Vec::new(),
        };
        let same = |s: &Sample| {
            (s.style, s.line_height, s.indent, s.justify, s.width)
                == (shaped.style, shaped.line_height, shaped.indent, shaped.justify, shaped.width)
                && s.paragraphs.iter().map(String::as_str).eq(paragraphs.iter().copied())
        };
        if !self.sample.as_ref().is_some_and(same) {
            self.sample = Some(self.shape_sample(paragraphs, shaped));
        }
        let Self { fonts, glyphs, sample, .. } = self;
        let Some(sample) = sample else { return };
        let mut y = rect.y as f32;
        let mut drew_any = false;
        for (i, buffer) in sample.buffers.iter().enumerate() {
            if i > 0 {
                y += para_gap;
            }
            if y >= rect.bottom() as f32 {
                break;
            }
            let mut para_bottom = 0.0_f32;
            for run in buffer.layout_runs() {
                let run_bottom = y + run.line_top + run.line_height;
                if drew_any && run_bottom > rect.bottom() as f32 + 2.0 {
                    return;
                }
                drew_any = true;
                para_bottom = para_bottom.max(run.line_top + run.line_height);
                for glyph in run.glyphs {
                    let phys = glyph.physical((rect.x as f32, y + run.line_y), 1.0);
                    draw_glyph(glyphs, fonts, canvas, phys, style.gray, rect);
                }
            }
            y += para_bottom;
        }
    }

    /// `paragraphs` shaped for `draw_sample` as `sample` says.
    fn shape_sample(&mut self, paragraphs: &[&str], mut sample: Sample) -> Sample {
        for &para in paragraphs {
            self.ensure_scripts(para);
        }
        let style = sample.style;
        let weight = self.families.weight(style.family, style.weight == Weight::SemiBold, false);
        let attrs = Attrs::new().family(CtFamily::Name(self.families.name(style.family))).weight(weight);
        let size = self.families.size(&style);
        let align = if sample.justify { Align::Justified } else { Align::Left };
        for &para in paragraphs {
            let text: std::borrow::Cow<'_, str> =
                if sample.indent { format!("    {para}").into() } else { para.into() };
            let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, sample.line_height));
            buffer.set_size(Some(sample.width as f32), None);
            buffer.set_text(&text, &attrs, Shaping::Advanced, Some(align));
            buffer.shape_until_scroll(&mut self.fonts, false);
            sample.paragraphs.push(para.to_owned());
            sample.buffers.push(buffer);
        }
        sample
    }

    /// Draws one line laid out without a width limit, from the left of
    /// `rect` and clipped to it. It shares its layout with `width`, so
    /// measuring a text and then drawing it shapes it only once.
    pub fn line_measured(&mut self, canvas: &mut Canvas, text: &str, style: TextStyle, rect: Rect) {
        if rect.is_empty() || text.is_empty() {
            return;
        }
        let key = self.ensure_layout(text, style, None, 0, HAlign::Left);
        self.paint(canvas, key, style, rect, HAlign::Left, 0.0);
    }

    /// Draws a layout in `rect`, `dx` to the right of its left edge.
    fn paint(&mut self, canvas: &mut Canvas, key: u64, style: TextStyle, rect: Rect, align: HAlign, dx: f32) {
        let Self { fonts, glyphs, layouts, .. } = self;
        let Layout { buffer, lines, .. } = &layouts[&key];
        if lines.count == 0 {
            return;
        }

        // Centre the block from the top of the first line's capitals to the
        // last baseline.
        let cap = style.family.cap_height() * style.size;
        let top = rect.y as f32 + rect.h as f32 / 2.0 - (lines.first_y - cap + lines.last_y) / 2.0;
        let top = top.round();

        for run in buffer.layout_runs() {
            let x = rect.x as f32 + dx - wrapped_space(&run, align);
            for glyph in run.glyphs {
                let phys = glyph.physical((x, top + run.line_y), 1.0);
                draw_glyph(glyphs, fonts, canvas, phys, style.gray, rect);
            }
        }
    }

    /// Layouts in the cache, both generations.
    #[cfg(test)]
    pub fn cached_layouts(&self) -> usize {
        self.layouts.len() + self.older.len()
    }

    #[cfg(test)]
    fn runs(&mut self, text: &str, style: TextStyle, width: f32, max_lines: usize) -> Vec<(String, f32)> {
        let buffer = self.shape(text, style, Some(width), max_lines, HAlign::Left);
        buffer
            .layout_runs()
            .map(|r| {
                let first = r.glyphs.first();
                (first.map_or(String::new(), |g| r.text[g.start..g.end].to_owned()), wrapped_space(&r, HAlign::Left))
            })
            .collect()
    }

    fn layout(&mut self, text: &str, style: TextStyle, width: Option<f32>, max_lines: usize, align: HAlign) -> &Buffer {
        let key = self.ensure_layout(text, style, width, max_lines, align);
        &self.layouts[&key].buffer
    }

    fn ensure_layout(
        &mut self,
        text: &str,
        style: TextStyle,
        width: Option<f32>,
        max_lines: usize,
        align: HAlign,
    ) -> u64 {
        let params = Params::new(style, width, max_lines, align);
        if let Some(key) = self.find(text, &params) {
            return key;
        }
        let buffer = self.shape(text, style, width, max_lines, align);
        let lines = Lines::of(&buffer);
        self.insert(params.key(text), Layout { text: text.to_owned(), params, buffer, lines })
    }

    /// The key of `text` laid out with `params` if it is cached, moved
    /// into the newer generation.
    fn find(&mut self, text: &str, params: &Params) -> Option<u64> {
        let key = params.key(text);
        // A colliding hash replaces the other layout: rare, and still right.
        let same = |l: &Layout| l.text == text && l.params == *params;
        if self.layouts.get(&key).is_some_and(same) {
            return Some(key);
        }
        let layout = self.older.remove(&key).filter(same)?;
        Some(self.insert(key, layout))
    }

    fn insert(&mut self, key: u64, layout: Layout) -> u64 {
        if self.layouts.len() >= CACHE_LIMIT / 2 {
            self.older = std::mem::take(&mut self.layouts);
        }
        self.layouts.insert(key, layout);
        key
    }

    fn shape(&mut self, text: &str, style: TextStyle, width: Option<f32>, max_lines: usize, align: HAlign) -> Buffer {
        self.ensure_scripts(text);
        // Sans text in a scaled interface font keeps Inter's line height.
        let metrics = Metrics::new(self.families.size(&style), style.line_height());
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(width, None);
        if max_lines == 1 {
            buffer.set_wrap(Wrap::None);
        }
        if max_lines > 0 && width.is_some() {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(max_lines)));
        }
        let weight = self.families.weight(style.family, style.weight == Weight::SemiBold, false);
        let mut attrs = Attrs::new().family(CtFamily::Name(self.families.name(style.family))).weight(weight);
        if style.tracking != 0.0 {
            attrs = attrs.letter_spacing(style.tracking);
        }
        let align = match align {
            HAlign::Left => Align::Left,
            HAlign::Center => Align::Center,
            HAlign::Right => Align::Right,
        };
        buffer.set_text(text, &attrs, Shaping::Advanced, Some(align));
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }
}

/// Blends one glyph at its pen position, clipped to `clip`. Colour glyphs
/// (emoji) use their alpha as coverage.
fn draw_glyph(
    glyphs: &mut SwashCache,
    fonts: &mut FontSystem,
    canvas: &mut Canvas,
    phys: PhysicalGlyph,
    gray: u8,
    clip: Rect,
) {
    let Some(image) = glyphs.get_image(fonts, phys.cache_key) else { return };
    let p = image.placement;
    let (x, y) = (phys.x + p.left, phys.y - p.top);
    match image.content {
        SwashContent::Mask => canvas.blend_mask(x, y, p.width, p.height, &image.data, gray, clip),
        SwashContent::Color => canvas.blend_rgba_alpha(x, y, p.width, p.height, &image.data, gray, clip),
        SwashContent::SubpixelMask => {}
    }
}

/// The rows of a wrapped layout: row index, byte offset where it starts in
/// `text` (`offsets` from `paragraph_offsets`), and its run. A run that starts
/// where the one before it did is skipped, and row 0 starts at 0 even if its
/// run doesn't.
fn wrapped_rows<'a>(
    buffer: &'a Buffer,
    offsets: &'a [usize],
) -> impl Iterator<Item = (usize, usize, cosmic_text::LayoutRun<'a>)> + 'a {
    let mut last = None;
    let mut row = 0;
    buffer.layout_runs().filter_map(move |run| {
        let start = offsets[run.line_i] + run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        if last == Some(start) {
            return None;
        }
        if last.is_none() && start > 0 {
            row = 1;
        }
        last = Some(start);
        row += 1;
        Some((row - 1, start, run))
    })
}

/// Where row `row` starting at `start` shows its first character: a wrapped
/// (not hard-broken) row doesn't show the spaces it broke at.
fn shown_start_at(text: &str, start: usize, row: usize) -> usize {
    if row > 0 && !text[..start].ends_with('\n') {
        start + text[start..].len() - text[start..].trim_start_matches(' ').len()
    } else {
        start
    }
}

/// Whether `c` has a strong right-to-left bidi class (R or AL): Hebrew and
/// Arabic letters and the other right-to-left scripts, but not the weak
/// characters used inside them (Arabic-Indic digits, Arabic commas and
/// separators, combining marks), which take the direction around them.
pub fn is_rtl_char(c: char) -> bool {
    matches!(
        c as u32,
        0x05BE | 0x05C0 | 0x05C3 | 0x05C6 | 0x05D0..=0x05FF // Hebrew
        | 0x0608 | 0x060B | 0x060D | 0x061B..=0x064A // Arabic
        | 0x066D..=0x066F | 0x0671..=0x06D5 | 0x06E5..=0x06E6 | 0x06EE..=0x06EF
        | 0x06FA..=0x0710 | 0x0712..=0x072F // Arabic and Syriac
        | 0x074D..=0x07A5 | 0x07B1 // Arabic Supplement, Thaana
        | 0x07C0..=0x07EA | 0x07F4..=0x07F5 | 0x07FA | 0x07FE..=0x0815 // NKo, Samaritan
        | 0x081A | 0x0824 | 0x0828 | 0x0830..=0x083E
        | 0x0840..=0x0858 | 0x085E // Mandaic
        | 0x0860..=0x086A // Syriac Supplement
        | 0x0870..=0x088E | 0x08A0..=0x08C9 // Arabic Extended-B and -A
        | 0xFB1D | 0xFB1F..=0xFB28 | 0xFB2A..=0xFD3D // Hebrew and Arabic Presentation Forms-A
        | 0xFD40..=0xFDCE | 0xFDF0..=0xFDFC
        | 0xFE70..=0xFEFC // Arabic Presentation Forms-B
        | 0x10800..=0x10CFF // Right-to-left scripts of the supplementary plane:
        | 0x10D00..=0x10D23 | 0x10D40..=0x10E5F // Hanifi Rohingya, Garay,
        | 0x10E80..=0x10EA9 | 0x10EAD | 0x10EB0..=0x10EB1 // Yezidi,
        | 0x10EC0..=0x10EFB | 0x10F00..=0x10F45 // Arabic Extended-C, Sogdian,
        | 0x10F51..=0x10FFF // Old Uyghur and others
        | 0x1E800..=0x1E8CF | 0x1E8D7..=0x1E943 | 0x1E94B..=0x1E95F // Mende Kikakui, Adlam
        | 0x1EC70..=0x1ED4F | 0x1EE00..=0x1EEEF // Siyaq numbers, Arabic Mathematical Alphabetic Symbols
    )
}

/// Whether a paragraph made of `text` is right-to-left: its first strong
/// character (skipping digits, punctuation and spaces) is.
pub fn starts_rtl(text: &str) -> bool {
    for c in text.chars() {
        if is_rtl_char(c) {
            return true;
        }
        if c.is_alphabetic() {
            return false;
        }
    }
    false
}

/// Whether the bidi algorithm could lay `text` out other than left to right:
/// it has strong right-to-left characters or an explicit right-to-left mark.
fn may_reorder(text: &str) -> bool {
    text.chars().any(|c| is_rtl_char(c) || matches!(c, '\u{200F}' | '\u{202B}' | '\u{202E}' | '\u{2067}' | '\u{2068}'))
}

/// Wraps `text` in Unicode First Strong Isolate (`FSI` / `PDI`) when it
/// contains strong RTL characters, so joined LTR metadata stays in logical
/// order. Pure-LTR strings are returned borrowed and byte-identical.
pub fn isolate_bidi(text: &str) -> Cow<'_, str> {
    if text.chars().any(is_rtl_char) { Cow::Owned(format!("\u{2068}{text}\u{2069}")) } else { Cow::Borrowed(text) }
}

/// Where row `row` of `starts` (from `line_starts`) shows its first
/// character: a wrapped (not hard-broken) row doesn't show the spaces it
/// broke at.
#[cfg(test)]
pub fn shown_start(text: &str, starts: &[usize], row: usize) -> usize {
    shown_start_at(text, starts[row], row)
}

/// Use the same hard-line splitter as `Buffer::set_text`, so run indices and
/// byte offsets agree for CR, LF, CRLF, and LFCR.
fn paragraph_offsets(text: &str) -> Vec<usize> {
    let mut offsets: Vec<_> = LineIter::new(text).map(|(range, _)| range.start).collect();
    // Buffer::set_text adds a final empty line after a trailing hard break,
    // and one empty line when the input itself is empty.
    if offsets.is_empty() || text.ends_with('\r') || text.ends_with('\n') {
        offsets.push(text.len());
    }
    offsets
}

/// How far to shift a wrapped line left so it doesn't start with a space
/// (or right, for RTL runs whose wrapped space sits on the right).
/// With a line limit, cosmic-text lays out the last line again for the "…"
/// and keeps the space it wrapped at.
fn wrapped_space(run: &cosmic_text::LayoutRun, align: HAlign) -> f32 {
    let continues = !run.glyphs.is_empty() && run.glyphs.iter().all(|g| g.start > 0);
    if !continues {
        return 0.0;
    }
    let space: f32 = run
        .glyphs
        .iter()
        .take_while(|g| g.start < g.end && run.text[g.start..g.end].chars().all(char::is_whitespace))
        .map(|g| g.w)
        .sum();
    if run.rtl {
        match align {
            HAlign::Left => 0.0,
            HAlign::Center => -space / 2.0,
            HAlign::Right => -space,
        }
    } else {
        match align {
            HAlign::Left => space,
            HAlign::Center => space / 2.0,
            HAlign::Right => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: TextStyle = TextStyle::new(40.0, Weight::Regular, Family::Sans);

    #[test]
    fn longest_word_is_the_widest_word_measured_alone() {
        let mut t = TextRenderer::new();
        let serif = TextStyle::new(40.0, Weight::SemiBold, Family::Serif);
        for (text, style) in [
            ("The Way of Kings", serif),
            ("  Extraordinarily  long\ttitle ", serif),
            ("AVAST Ye, To Wit: Tea", STYLE),
            ("Two\nparagraphs here", STYLE),
            ("", STYLE),
        ] {
            let alone = text.split_whitespace().map(|w| t.width(w, style)).fold(0.0, f32::max);
            assert_eq!(t.longest_word(text, style), alone, "{text:?}");
        }
    }

    fn ink(c: &Canvas) -> Vec<u8> {
        let mut gray = vec![0u8; (c.width() * c.height()) as usize];
        c.copy_gray(c.bounds(), &mut gray, c.width() as usize, false);
        gray
    }

    #[test]
    fn all_six_embedded_faces_are_available() {
        let mut t = TextRenderer::new();
        let faces: Vec<_> = t.fonts.db().faces().map(|f| (f.families[0].0.clone(), f.weight.0, f.style)).collect();
        for (name, weight, style) in [
            ("Inter", 400, fontdb::Style::Normal),
            ("Inter", 600, fontdb::Style::Normal),
            ("Literata", 400, fontdb::Style::Normal),
            ("Literata", 600, fontdb::Style::Normal),
            ("Literata", 400, fontdb::Style::Italic),
            ("Literata", 600, fontdb::Style::Italic),
        ] {
            assert!(
                faces.iter().any(|(n, w, s)| n == name && *w == weight && *s == style),
                "{name} {weight} {style:?} missing: {faces:?}"
            );
        }
        let regular = t.width("Verso", STYLE);
        let bold = t.width("Verso", STYLE.weight(Weight::SemiBold));
        assert!(bold > regular, "semibold should be wider: {bold} vs {regular}");
        let serif = t.width("Verso", STYLE.family(Family::Serif));
        assert!((serif - regular).abs() > 1.0, "Literata should differ from Inter");
        for weight in [fontdb::Weight::NORMAL, fontdb::Weight::SEMIBOLD] {
            let mut shape = |style| {
                let mut buffer = Buffer::new(&mut t.fonts, Metrics::new(40.0, 50.0));
                let attrs = Attrs::new().family(CtFamily::Name("Literata")).weight(weight).style(style);
                buffer.set_text("Verso office", &attrs, Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut t.fonts, false);
                let run = buffer.layout_runs().next().unwrap();
                (run.line_w, run.glyphs.iter().map(|g| (g.font_id, g.glyph_id)).collect::<Vec<_>>())
            };
            let (upright_w, upright) = shape(fontdb::Style::Normal);
            let (italic_w, italic) = shape(fontdb::Style::Italic);
            assert!((upright_w - italic_w).abs() > 1.0, "italic {weight:?} should have its own advances");
            assert!(upright.iter().zip(&italic).all(|(a, b)| a.0 != b.0), "italic {weight:?} should use its own face");
        }
    }

    #[test]
    fn phonetic_marks_fall_back_to_noto_and_letters_to_inter() {
        let mut t = TextRenderer::new();
        for family in ["Literata", "Inter"] {
            for (weight, style) in [
                (fontdb::Weight::NORMAL, fontdb::Style::Normal),
                (fontdb::Weight::SEMIBOLD, fontdb::Style::Normal),
                (fontdb::Weight::NORMAL, fontdb::Style::Italic),
            ] {
                let text = "mɐˈs̪kvä ɕt̪ɽ";
                let mut buffer = Buffer::new(&mut t.fonts, Metrics::new(40.0, 50.0));
                let attrs = Attrs::new().family(CtFamily::Name(family)).weight(weight).style(style);
                buffer.set_text(text, &attrs, Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut t.fonts, false);
                for g in buffer.layout_runs().next().unwrap().glyphs {
                    let face = &t.fonts.db().face(g.font_id).unwrap().families[0].0;
                    let expected = match &text[g.start..g.end] {
                        "s̪" | "t̪" | "ɕ" | "ɽ" => "Noto Sans",
                        "ɐ" => "Inter",
                        _ => family,
                    };
                    assert_ne!(g.glyph_id, 0, "{family} {weight:?} {style:?}");
                    assert_eq!(face, expected, "{:?} {family} {weight:?} {style:?}", &text[g.start..g.end]);
                }
            }
        }
    }

    #[test]
    fn wrapped_lines_never_start_with_a_space() {
        let mut t = TextRenderer::new();
        let style = crate::ui::theme::Theme::for_dpi(300).body;
        let text = "No dictionaries installed. Add a StarDict dictionary to the app data dictionaries/ folder, then open Dictionaries and tap Rescan.";
        // Without a line limit, wrapped lines start at their first word.
        assert!(t.runs(text, style, 812.0, 0).iter().all(|(first, shift)| first != " " && *shift == 0.0));
        // With a limit, cosmic-text lays out the last line again and keeps
        // the space it wrapped at; drawing skips it.
        let runs = t.runs(text, style, 812.0, 3);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[2].0, " ");
        assert!(runs[2].1 > 9.0, "the leading space is skipped");
        assert_eq!(runs[0].1, 0.0, "a paragraph's own first character is kept");
    }

    fn literata() -> PathBuf {
        scripts::repo_path("assets/fonts/Literata-Regular.ttf")
    }

    /// Rows of ink in a capital H drawn in Sans at `size`.
    fn cap_rows(t: &mut TextRenderer, size: f32) -> i32 {
        let mut c = Canvas::new(400, 240);
        t.line(&mut c, "H", STYLE.size(size), Rect::new(0, 0, 400, 240), HAlign::Center);
        let gray = ink(&c);
        (0..240).filter(|&y| (0..400).any(|x| gray[y * 400 + x] < 128)).count() as i32
    }

    #[test]
    fn an_interface_font_replaces_inter_with_inters_capital_height() {
        let mut t = TextRenderer::new();
        let inter_w = t.width("Verso", STYLE);
        let inter_caps = [40.0, 160.0].map(|size| cap_rows(&mut t, size));
        assert!(t.set_ui_font(Some(("Literata", &literata()))));
        assert!(t.glyphs.image_cache.is_empty(), "Inter's glyphs are dropped");
        // A width cached before the switch isn't reused.
        let w = t.width("Verso", STYLE);
        assert!((w - inter_w).abs() > 1.0, "Literata {w} vs Inter {inter_w}");
        // Literata's capitals are 4% lower than Inter's: only scaling keeps
        // them within a pixel at 160 px.
        for (size, inter_cap) in [40.0, 160.0].into_iter().zip(inter_caps) {
            let cap = cap_rows(&mut t, size);
            assert!((cap - inter_cap).abs() <= 1, "at {size} px: capitals {cap} px tall, Inter's {inter_cap}");
        }
        assert!(t.set_ui_font(None));
        assert_eq!(t.width("Verso", STYLE), inter_w);
    }

    #[test]
    fn bold_interface_text_comes_from_the_fonts_own_bold_file() {
        let mut t = TextRenderer::new();
        let charis = scripts::repo_path("assets/font-packs/serif/Charis-Regular.ttf");
        assert!(t.set_ui_font(Some(("Charis", &charis))));
        let bold = TextStyle::new(STYLE.size, Weight::SemiBold, Family::Sans);
        let buffer = t.shape("Verso", bold, None, 0, HAlign::Left);
        let faces: Vec<_> = (buffer.layout_runs().flat_map(|run| run.glyphs.iter()))
            .map(|g| t.fonts.db().face(g.font_id).map(|f| (f.families[0].0.clone(), f.weight.0)).unwrap())
            .collect();
        assert!(faces.iter().all(|f| *f == ("Charis".to_owned(), 700)), "{faces:?}");
    }

    #[test]
    fn an_unreadable_interface_font_keeps_inter() {
        let mut t = TextRenderer::new();
        let inter_w = t.width("Verso", STYLE);
        for file in ["assets/fonts/Missing-Regular.ttf", "Cargo.toml"] {
            assert!(!t.set_ui_font(Some(("Missing", &scripts::repo_path(file)))), "{file}");
            assert_eq!(t.width("Verso", STYLE), inter_w, "{file}");
        }
    }

    #[test]
    fn characters_the_interface_font_lacks_come_from_inter() {
        let mut t = TextRenderer::new();
        assert!(t.set_ui_font(Some(("Literata", &literata()))));
        let buffer = t.shape("aɐ", STYLE, None, 0, HAlign::Left);
        let glyphs: Vec<_> = buffer.layout_runs().flat_map(|run| run.glyphs.iter()).collect();
        let faces: Vec<_> =
            glyphs.iter().map(|g| t.fonts.db().face(g.font_id).unwrap().families[0].0.as_str()).collect();
        assert_eq!(faces, ["Literata", "Inter"]);
        assert!(glyphs.iter().all(|g| g.glyph_id != 0));
    }

    #[test]
    fn tracking_widens_text() {
        let mut t = TextRenderer::new();
        assert!(t.width("BUTTONS", STYLE.tracking(0.08)) > t.width("BUTTONS", STYLE) + 10.0);
    }

    #[test]
    fn text_wraps_and_draws() {
        let mut t = TextRenderer::new();
        let (w1, h1) = t.measure("hello e-ink", STYLE, None);
        let (w2, h2) = t.measure("hello e-ink", STYLE, Some(w1 / 2.0 + 10.0));
        assert!(h2 > h1 && w2 < w1);

        let mut c = Canvas::new(300, 100);
        let bounds = c.bounds();
        t.draw(&mut c, "Hi", STYLE, bounds, HAlign::Center);
        assert!(ink(&c).iter().any(|&v| v < 64), "some ink should be drawn");
    }

    #[test]
    fn paged_text_preserves_every_byte_and_fits_without_ellipses() {
        let mut renderer = TextRenderer::new();
        for text in [
            "Paragraph one has some words.\n\nParagraph two.\n\n".repeat(1200),
            "Длинное определение с переносами строк.\n\n".repeat(300),
            "word ".repeat(20000),
            "verylongunbrokenword".repeat(100),
            "עברית العربية café e\u{301} שלום\n".repeat(20),
        ] {
            let pages = renderer.pages(&text, STYLE, 300, 250);
            assert_eq!(pages.concat(), text);
            assert!(pages.len() > 1);
            if text.starts_with("word ") {
                // Only the last page is short, not the ones ending a 16 KiB piece.
                let full = renderer.measure(pages[0].trim_end(), STYLE, Some(300.0)).1;
                for page in &pages[..pages.len() - 1] {
                    assert_eq!(renderer.measure(page.trim_end(), STYLE, Some(300.0)).1, full);
                }
            }
            for page in pages {
                let height = renderer.measure(page.trim_end(), STYLE, Some(300.0)).1;
                assert!(height <= 250.0, "page exceeds its area: {height}: {page:?}");
            }
        }
    }

    #[test]
    fn hard_break_offsets_match_shaped_paragraphs() {
        let mut renderer = TextRenderer::new();
        for (source, starts) in [("a\rb", vec![0, 2]), ("a\n\rb", vec![0, 3]), ("a\r\nb", vec![0, 3])] {
            assert_eq!(renderer.line_starts(source, STYLE, 300), starts, "{source:?}");
            let pages = renderer.pages(source, STYLE, 300, 50);
            assert_eq!(pages.concat(), source, "{source:?}");
            assert!(pages.len() > 1, "hard breaks should paginate: {source:?}");
        }
    }

    #[test]
    fn long_lines_are_cut_short_inside_the_rect() {
        let mut t = TextRenderer::new();
        let mut c = Canvas::new(400, 100);
        let rect = Rect::new(0, 0, 200, 100);
        t.line(&mut c, "A very long title that does not fit at all", STYLE, rect, HAlign::Left);
        let gray = ink(&c);
        let inked_cols: Vec<usize> = (0..400).filter(|&x| (0..100).any(|y| gray[y * 400 + x] < 128)).collect();
        assert!(!inked_cols.is_empty());
        assert!(*inked_cols.last().unwrap() < 200, "text spilled out of its rect");
        assert!(*inked_cols.last().unwrap() > 150, "text should fill most of the width");
    }

    /// The limited layout cosmic-text aligns itself, painted as before.
    fn own_layout(t: &mut TextRenderer, text: &str, rect: Rect, align: HAlign, max_lines: usize) -> Vec<u8> {
        let mut c = Canvas::new(400, rect.bottom() as u32);
        let key = t.ensure_layout(text, STYLE, Some(rect.w as f32), max_lines, align);
        t.paint(&mut c, key, STYLE, rect, align, 0.0);
        ink(&c)
    }

    #[test]
    fn a_line_measured_then_drawn_is_shaped_once_where_cosmic_would_align_it() {
        let mut t = TextRenderer::new();
        for text in ["On", "Verso", "Reading settings", "Æ ŋ ɪ"] {
            for align in [HAlign::Left, HAlign::Center, HAlign::Right] {
                t.layouts.clear();
                t.older.clear();
                // An odd width leaves half a pixel when centred.
                let rect = Rect::new(3, 5, t.width(text, STYLE).ceil() as i32 + 37, 60);
                let mut c = Canvas::new(400, rect.bottom() as u32);
                t.line(&mut c, text, STYLE, rect, align);
                assert_eq!(t.layouts.len(), 1, "{text:?} {align:?} shaped again");
                assert!(ink(&c) == own_layout(&mut t, text, rect, align, 1), "{text:?} {align:?} moved");
            }
        }
    }

    #[test]
    fn a_text_measured_then_drawn_in_its_width_is_shaped_once() {
        let mut t = TextRenderer::new();
        let text = "Wrapped onto a few lines";
        let rect = Rect::new(0, 0, 300, 200);
        let (_, height) = t.measure(text, STYLE, Some(rect.w as f32));
        assert!(height > STYLE.line_height() && height < rect.h as f32, "{height}");
        let mut c = Canvas::new(400, 200);
        t.draw(&mut c, text, STYLE, rect, HAlign::Left);
        assert_eq!(t.layouts.len(), 1);
        assert!(ink(&c) == own_layout(&mut t, text, rect, HAlign::Left, 4));
    }

    #[test]
    fn the_glyph_cache_stays_under_its_bound() {
        let mut t = TextRenderer::new();
        let mut c = Canvas::new(1600, 60);
        let text = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let mut frame = |t: &mut TextRenderer, sizes: std::ops::Range<i32>| {
            t.trim_glyphs();
            for size in sizes {
                t.line(&mut c, text, STYLE.size(size as f32), Rect::new(0, 0, 1600, 60), HAlign::Left);
            }
            t.glyphs.image_cache.len()
        };
        let small = frame(&mut t, 10..12);
        assert_eq!(frame(&mut t, 10..12), small, "a frame under the bound keeps the glyphs for the next");
        // A frame past the bound keeps all of its own glyphs; the next starts afresh.
        let big = frame(&mut t, 10..50);
        assert!(big > GLYPH_CACHE_LIMIT, "only {big} glyphs");
        assert_eq!(frame(&mut t, 10..12), small);
    }

    #[test]
    fn capitals_are_centred_vertically() {
        let mut t = TextRenderer::new();
        let mut c = Canvas::new(200, 120);
        t.line(&mut c, "HI", STYLE, Rect::new(0, 0, 200, 120), HAlign::Center);
        let gray = ink(&c);
        let rows: Vec<usize> = (0..120).filter(|&y| (0..200).any(|x| gray[y * 200 + x] < 128)).collect();
        let (top, bottom) = (rows[0] as i32, *rows.last().unwrap() as i32);
        let centre = (top + bottom) / 2;
        assert!((centre - 60).abs() <= 2, "capitals span {top}..{bottom}");
    }

    #[test]
    fn script_fallback_loads_only_when_used_and_picks_each_scripts_face() {
        let dirs =
            vec![scripts::repo_path("assets/fonts/sim-scripts"), scripts::repo_path("assets/font-packs/scripts")];
        // Latin, Cyrillic and Greek load no external script fonts.
        let mut lazy = TextRenderer::with_script_dirs(dirs.clone());
        let _ = lazy.measure("Hello, Привет, Ελληνικά!", STYLE, None);
        assert!(lazy.loaded_script_files.is_empty(), "Latin/Cyrillic/Greek loaded {:?}", lazy.loaded_script_files);

        // Shaping one script loads only that script's file(s).
        let _ = lazy.measure("العربية", STYLE, None);
        assert_eq!(lazy.loaded_script_files.len(), 1, "loaded {:?}", lazy.loaded_script_files);
        assert!(
            lazy.loaded_script_files.iter().all(|p| p.file_name().unwrap() == "NotoNaskh-Regular.ttf"),
            "unexpected files {:?}",
            lazy.loaded_script_files
        );

        // Every supported script picks one of its configured fallback faces with real glyphs.
        let mut all = TextRenderer::with_script_dirs(dirs);
        for &(script, sample) in scripts::supported_scripts() {
            let buffer = all.shape(sample, STYLE, None, 0, HAlign::Left);
            let expected = scripts::fallback_families(script, "en-US");
            let mut families = Vec::new();
            for run in buffer.layout_runs() {
                for glyph in run.glyphs {
                    assert_ne!(glyph.glyph_id, 0, "{script:?} ({sample}) shaped missing glyph");
                    let face = all.fonts.db().face(glyph.font_id).expect("shaped face in db");
                    families.push(face.families[0].0.clone());
                }
            }
            assert!(!families.is_empty(), "{script:?} ({sample}) produced no glyphs");
            assert!(
                families.iter().all(|f| expected.contains(&f.as_str())),
                "{script:?} ({sample}) used {families:?}, expected one of {expected:?}"
            );
        }
    }

    #[test]
    fn wrapped_rtl_preserves_paragraph_bidi_direction() {
        let mut t = TextRenderer::new();
        let text = "كتاب عنوانه: Hello world!";
        let width = 260;
        let starts = t.line_starts(text, STYLE, width);
        assert_eq!(starts.len(), 2, "expected 2 wrapped rows: {starts:?}");

        let line_h = STYLE.line_height() as i32;
        let mut wrapped = Canvas::new(width as u32, line_h as u32);
        t.draw_wrapped(&mut wrapped, text, STYLE, width, 1..2, Rect::new(0, 0, width, line_h));

        let row_text = text[shown_start(text, &starts, 1)..].trim_end();
        let mut rtl_para = Canvas::new(width as u32, line_h as u32);
        t.line(&mut rtl_para, &format!("\u{200F}{row_text}"), STYLE, Rect::new(0, 0, width, line_h), HAlign::Left);
        let mut ltr_para = Canvas::new(width as u32, line_h as u32);
        t.line(&mut ltr_para, row_text, STYLE, Rect::new(0, 0, width, line_h), HAlign::Left);

        assert_eq!(ink(&wrapped), ink(&rtl_para), "wrapped row lost RTL paragraph direction");
        assert_ne!(ink(&wrapped), ink(&ltr_para), "wrapped row was re-shaped as LTR");
    }

    #[test]
    fn wrapped_space_shifts_rtl_runs_for_all_alignments() {
        let mut t = TextRenderer::new();
        let text = "ألف باء تاء ثاء جيم حاء";
        let width = 200.0;
        let buffer = t.shape(text, STYLE, Some(width), 2, HAlign::Right);
        let runs: Vec<_> = buffer.layout_runs().collect();
        assert_eq!(runs.len(), 2);
        let last = &runs[1];
        assert!(last.rtl);

        let left = wrapped_space(last, HAlign::Left);
        let center = wrapped_space(last, HAlign::Center);
        let right = wrapped_space(last, HAlign::Right);
        assert_eq!(left, 0.0);
        assert!(right < -5.0, "expected negative shift for RTL right alignment, got {right}");
        assert!((center - right / 2.0).abs() < 1e-3, "center {center} vs half right {right}");

        let line_h = STYLE.line_height() as i32;
        let rect = Rect::new(0, 0, width as i32, line_h * 2);
        let mut c = Canvas::new(width as u32, (line_h * 2) as u32);
        t.draw_lines(&mut c, text, STYLE, rect, HAlign::Right, 2);
        let gray = ink(&c);
        let rightmost = |y0: usize, y1: usize| {
            (0..width as usize).rfind(|&x| (y0..y1).any(|y| gray[y * width as usize + x] < 128)).unwrap()
        };
        let r0 = rightmost(0, line_h as usize);
        let r1 = rightmost(line_h as usize, (line_h * 2) as usize);
        assert!((r0 as i32 - r1 as i32).abs() <= 2, "line 2 right edge {r1} drifted from line 1 {r0}");
    }

    #[test]
    fn single_line_rtl_ellipsizes_on_the_left() {
        let mut t = TextRenderer::new();
        let text = "ألف باء تاء ثاء جيم حاء خاء دال";
        let rect = Rect::new(0, 0, 200, 100);
        for align in [HAlign::Left, HAlign::Right] {
            let mut c = Canvas::new(400, 100);
            t.line(&mut c, text, STYLE, rect, align);
            let gray = ink(&c);
            let inked_cols: Vec<usize> = (0..400).filter(|&x| (0..100).any(|y| gray[y * 400 + x] < 128)).collect();
            assert!(!inked_cols.is_empty());
            assert!(*inked_cols.last().unwrap() < 200, "RTL line spilled out of rect ({align:?})");
            assert!(*inked_cols.last().unwrap() > 150, "RTL line should fill most of width ({align:?})");

            // The "…" is on the left of what is drawn: the first few columns hold
            // only its dots, within the rows a lone "…" inks.
            let mut lone = Canvas::new(40, 100);
            t.line(&mut lone, "…", STYLE, Rect::new(0, 0, 40, 100), HAlign::Left);
            let lone_gray = ink(&lone);
            let lone_rows: Vec<usize> = (0..100).filter(|&y| (0..40).any(|x| lone_gray[y * 40 + x] < 128)).collect();
            let lone_cols: Vec<usize> = (0..40).filter(|&x| (0..100).any(|y| lone_gray[y * 40 + x] < 128)).collect();
            let (top, bottom) = (*lone_rows.first().unwrap(), *lone_rows.last().unwrap());
            let dots_w = lone_cols.last().unwrap() - lone_cols.first().unwrap() + 1;
            let left = inked_cols[0];
            for y in (0..100).filter(|y| !(top..=bottom).contains(y)) {
                assert!(
                    (left..left + dots_w).all(|x| gray[y * 400 + x] >= 128),
                    "the left end of the line should be the ellipsis alone ({align:?}, row {y})"
                );
            }
        }

        let buffer = t.shape(text, STYLE, Some(rect.w as f32), 1, HAlign::Right);
        let runs: Vec<_> = buffer.layout_runs().collect();
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert!(run.rtl);
        let first = run.glyphs.first().unwrap();
        let last = run.glyphs.last().unwrap();
        assert_eq!(last.start, last.end, "ellipsis should sit at the visual left (end of RTL glyphs)");
        assert!(first.x > last.x, "logical start ({}) should sit right of ellipsis ({})", first.x, last.x);
    }

    #[test]
    fn strong_rtl_characters_cover_the_right_to_left_blocks_but_not_weak_ones() {
        for c in [
            'א',
            'ب',
            'ܐ',
            'ޅ',
            'ߊ',
            'ࠀ',
            'ࡀ',
            'ࡠ',
            'ࢠ',
            'ﭐ',
            'ﻻ',
            '\u{10800}',
            '\u{10D00}',
            '\u{10EC4}',
            '\u{1E800}',
            '\u{1E900}',
            '\u{1EE00}',
        ] {
            assert!(is_rtl_char(c), "{c:?} is strong right-to-left");
        }
        for c in [
            'a',
            '1',
            ' ',
            '·',
            '٠',
            '٣',
            '۰',
            '۹',
            '،',
            '٫',
            '٬',
            '٪',
            '\u{05B0}',
            '\u{064B}',
            '\u{10D30}',
            '\u{1EEF0}',
        ] {
            assert!(!is_rtl_char(c), "{c:?} is not strong right-to-left");
        }
        assert!(starts_rtl("12 ألف Hello") && !starts_rtl("12 Hello ألف") && !starts_rtl("٣٤ · 5"));
    }

    #[test]
    fn isolate_bidi_wraps_only_rtl_segments() {
        assert!(matches!(isolate_bidi("Mistborn · Book 3"), Cow::Borrowed("Mistborn · Book 3")));
        assert!(matches!(isolate_bidi("1234 — 56%"), Cow::Borrowed("1234 — 56%")));
        assert_eq!(isolate_bidi("نجيب محفوظ"), "\u{2068}نجيب محفوظ\u{2069}");
        assert_eq!(isolate_bidi("ספר שלום"), "\u{2068}ספר שלום\u{2069}");
        assert_eq!(isolate_bidi("كتاب Alpha"), "\u{2068}كتاب Alpha\u{2069}");

        let mut t = TextRenderer::new();
        let joined = format!("{} · {} · Book 1", isolate_bidi("نجيب محفوظ"), isolate_bidi("الثلاثية"));
        let buffer = t.shape(&joined, STYLE, None, 1, HAlign::Left);
        let run = buffer.layout_runs().next().unwrap();
        assert!(!run.rtl, "isolated RTL segments should keep outer LTR paragraph direction");
        let first_sep = joined.find(" · ").unwrap();
        let second_sep = joined.rfind(" · ").unwrap();
        let first_x = run.glyphs.iter().filter(|g| g.end <= first_sep).map(|g| g.x).fold(f32::NEG_INFINITY, f32::max);
        let second_x = run
            .glyphs
            .iter()
            .filter(|g| g.start > first_sep && g.end <= second_sep)
            .map(|g| g.x)
            .fold(f32::INFINITY, f32::min);
        let third_x = run.glyphs.iter().filter(|g| g.start > second_sep).map(|g| g.x).fold(f32::INFINITY, f32::min);
        assert!(first_x < second_x, "first segment ({first_x}) should sit left of second ({second_x})");
        assert!(second_x < third_x, "second segment ({second_x}) should sit left of Book 1 ({third_x})");
    }
}
