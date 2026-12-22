//! `Document` on top of crengine (via crengine-sys).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::time::Instant;

use crate::library::format::BookFormat;
use crate::page_layout::PageLayout;
use anyhow::{Context, Result, bail};
use crengine_sys as sys;

const MARKDOWN_CSS: &str = include_str!("markdown.css");

use super::{
    Alignment, Document, FontFace, FontHinting, Layout, Link, Metadata, Note, Opening, PageInfo, PageList, PageMap,
    PageMapEntry, Paragraphs, Paths, Position, SearchBatch, SearchHit, SearchStatus, Selection, SelectionQuery,
    TextRange, TextShaping, TocEntry, Typography, ViewerImage, ViewerPixels,
};
use crate::geom::Rect;
use crate::gfx::ColorMode;

fn screen_rect(r: &sys::VersoCreRect) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// crengine's gamma table without correction; `Typography::contrast` steps from it.
const GAMMA_NONE: c_int = 15;
/// Target ceiling for crengine's on-disk document cache (256 MiB), capped at
/// a quarter of free space on the cache filesystem.
const CACHE_MAX_BYTES: u64 = 256 << 20;
/// Fallback cache limit when free space on the cache filesystem can't be read.
const CACHE_FALLBACK_BYTES: c_int = 64 << 20;
/// Never let the cache claim more than this fraction of free space.
const CACHE_FREE_DIVISOR: u64 = 4;

/// Picks crengine's cache limit from the filesystem's free space: up to
/// [`CACHE_MAX_BYTES`], capped at a quarter of free space (and `c_int::MAX`).
pub(crate) fn cache_limit_for(free_bytes: Option<u64>) -> c_int {
    let Some(free) = free_bytes else { return CACHE_FALLBACK_BYTES };
    let cap = CACHE_MAX_BYTES.min(free / CACHE_FREE_DIVISOR).min(c_int::MAX as u64);
    cap as c_int
}
/// The font list's file in crengine's cache folder, which crengine leaves
/// alone (it only removes `.cr3` files it doesn't list).
const FONT_LIST: &str = "fonts.list";
/// Bump when crengine's font registration (`RegisterFont`, `inspectFTFace`)
/// records something new about a face: older lists are then ignored.
pub(super) const FONT_LIST_VERSION: u32 = 1;

/// The faces crengine registered from each font file, written on one start
/// and read on the next, so fonts register without opening every file: the
/// 93 on the Kindle took 0.4–1.3 s to open.
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct FontList {
    pub(super) version: u32,
    pub(super) files: Vec<FontFile>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct FontFile {
    pub(super) path: std::path::PathBuf,
    pub(super) len: u64,
    pub(super) modified_ns: u64,
    /// `verso_cre_describe_font`'s text, never empty.
    pub(super) faces: String,
}

/// The registered font faces, read from the shim's snapshot.
fn list_fonts() -> Vec<FontFace> {
    let count = unsafe { sys::verso_cre_font_count() };
    let faces = (0..count)
        .filter_map(|i| {
            let name = read_string(|buf, len| unsafe { sys::verso_cre_font_name(i, buf, len) }).ok()?;
            let file = read_string(|buf, len| unsafe { sys::verso_cre_font_file(i, buf, len) }).ok().map(Into::into);
            Some(FontFace { name, file })
        })
        .collect();
    unsafe { sys::verso_cre_fonts_clear() };
    faces
}

/// Registers every .ttf/.otf file in `dirs`, from `list` where it still
/// describes the file (same size and time) and by opening the file where it
/// doesn't. Every font is always registered: registering fewer would change
/// crengine's font hash, which is part of each cached book's key, and those
/// books would lay out again. Returns the fonts registered and how many of
/// them came from the list.
pub(super) fn register_fonts(dirs: &[std::path::PathBuf], list: Option<&Path>) -> Result<(usize, usize)> {
    let old = list
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice::<FontList>(&bytes).ok())
        .filter(|l| l.version == FONT_LIST_VERSION)
        .unwrap_or_default();
    let known: std::collections::HashMap<_, _> = old.files.iter().map(|f| (f.path.as_path(), f)).collect();
    let mut new = FontList { version: FONT_LIST_VERSION, files: Vec::new() };
    let (mut fonts, mut listed) = (0, 0);
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for path in entries.filter_map(|e| e.ok().map(|e| e.path())) {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext != "ttf" && ext != "otf" {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            let modified_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos() as u64);
            let Ok(file) = cstr(&path) else { continue };
            // An entry without faces is from a list written before failures
            // were left out of it: open the file again.
            if let Some(entry) = known
                .get(path.as_path())
                .filter(|f| f.len == meta.len() && f.modified_ns == modified_ns && !f.faces.is_empty())
                && let Ok(faces) = CString::new(entry.faces.as_str())
            {
                let count = unsafe { sys::verso_cre_register_font_faces(file.as_ptr(), faces.as_ptr()) };
                if count >= 0 {
                    #[cfg(debug_assertions)]
                    {
                        let again =
                            read_string(|buf, len| unsafe { sys::verso_cre_describe_font(file.as_ptr(), buf, len) });
                        if again.as_deref().ok() != Some(entry.faces.as_str()) {
                            log::warn!("font list entry for {} reads back differently: {again:?}", path.display());
                        }
                    }
                    fonts += usize::from(count > 0);
                    listed += usize::from(count > 0);
                    new.files.push((*entry).clone());
                    continue;
                }
                log::warn!("font list entry for {} is unreadable; opening the file", path.display());
            }
            let registered = unsafe { sys::verso_cre_register_font(file.as_ptr()) } == 0;
            fonts += usize::from(registered);
            let faces = read_string(|buf, len| unsafe { sys::verso_cre_describe_font(file.as_ptr(), buf, len) })
                .unwrap_or_default();
            // A font that didn't register, or that crengine can't describe, is
            // opened every time: the failure may not happen again, and a font
            // that always fails costs only that open.
            if registered && !faces.is_empty() {
                new.files.push(FontFile { path, len: meta.len(), modified_ns, faces });
            }
        }
    }
    if let Some(list) = list
        && new != old
    {
        let write = || -> Result<()> {
            let temp = list.with_extension(format!("{}.tmp", std::process::id()));
            std::fs::write(&temp, serde_json::to_vec(&new)?)?;
            std::fs::rename(&temp, list).inspect_err(|_| {
                let _ = std::fs::remove_file(&temp);
            })?;
            Ok(())
        };
        if let Err(e) = write() {
            log::warn!("couldn't save the font list: {e:#}");
        }
    }
    Ok((fonts, listed))
}

/// crengine's error messages, into the app's log.
extern "C" fn log_message(message: *const c_char) {
    // SAFETY: crengine passes a NUL-terminated string that lives for this call.
    let message = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    // The cache's index of embedded blobs, which `ldomBlobCache::loadIndex`
    // reads as empty when missing: every book without blobs says so. Any
    // other missing block is a damaged cache file.
    if message != "CacheFile::read: Block 16:0 not found in file" {
        log::error!(target: "crengine", "{}", message.trim_end());
    }
}

/// crengine's global state (fonts, hyphenation, cache). Create one per process.
pub struct CreEngine {
    paths: Paths,
    dpi: u32,
    faces: Vec<FontFace>,
    available_faces: HashSet<String>,
    fallback: RefCell<String>,
    /// What every book opens in. The engine's mode is shared by all views, so
    /// it outlives a book; this is for the next one.
    hinting: Cell<FontHinting>,
}

/// crengine's hinting mode: 2 is FreeType's autohinter, 1 the font's own.
fn hinting_mode(hinting: FontHinting) -> c_int {
    match hinting {
        FontHinting::Automatic => 2,
        FontHinting::FontsOwn => 1,
    }
}

/// Pipe-separated fallback faces for `language`, keeping only faces registered
/// in `available`. Han picks by book language: Japanese → TBMincho, traditional
/// Chinese → STSongTC, else STBShusong (with simulator Noto CJK fallbacks).
pub(crate) fn fallback_faces_for(available: &HashSet<String>, language: &str) -> String {
    let lang = language.trim().to_ascii_lowercase().replace('_', "-");
    // Declared tags may be ISO 639-2 ("jpn", "zho"): compare the normalized primary subtag.
    let primary = crate::dictionary::languages::normalize_language(&lang);
    let han: &[&str] = if primary == "ja" {
        &["TBMincho", "TBGothic", "Noto Serif CJK JP", "Noto Sans CJK JP"]
    } else if lang.contains("hant")
        || (primary == "zh" && !lang.contains("hans") && crate::gfx::is_traditional_chinese(&lang))
    {
        &["STSongTC", "STHeitiTC", "Noto Serif CJK TC", "Noto Sans CJK TC"]
    } else {
        &["STBShusong", "STHeiti", "Noto Serif CJK SC", "Noto Sans CJK SC"]
    };

    // Other scripts in preference order (first available face per group).
    let groups: &[&[&str]] = &[
        han,
        // Remaining CJK (e.g. Kana in a non-Japanese book, or other Han if primary absent).
        &["TBMincho", "TBGothic", "Noto Serif CJK JP", "Noto Sans CJK JP"],
        &["STBShusong", "STHeiti", "Noto Serif CJK SC", "Noto Sans CJK SC"],
        &["STSongTC", "STHeitiTC", "Noto Serif CJK TC", "Noto Sans CJK TC"],
        &["NotoSerifKR", "NotoSansKR", "Noto Sans CJK KR"],
        // Kindle built-in non-CJK scripts.
        &["Noto Naskh Arabic", "Noto Naskh Arabic UI"],
        &["Noto Sans Hebrew", "Noto Sans Hebrew Light", "Noto Serif Hebrew"],
        &["Noto Sans Devanagari"],
        &["Noto Sans Bengali"],
        &["Noto Sans Gujarati"],
        &["Noto Sans Kannada"],
        &["Noto Sans Malayalam", "RIT Meera New"],
        &["Noto Sans Tamil"],
        &["Noto Sans Telugu"],
        // Optional `fonts-scripts` pack (`verso/fonts/scripts/`).
        &["Noto Serif Thai"],
        &["Noto Serif Armenian"],
        &["Noto Serif Georgian"],
        &["Noto Serif Khmer"],
        &["Padauk"],
        &["Noto Serif Ethiopic"],
        &["Noto Serif Sinhala"],
        &["Noto Serif Gurmukhi"],
        &["Noto Serif Oriya"],
        // Letters and marks the reading font lacks (ȝ, ⸺, or ō in Atkinson
        // Hyperlegible Next): without a face that has them they vanish.
        // Charis has more, but only with the serif pack; Literata is built in.
        &["Charis", "Literata"],
        // Symbols and dingbats (✦, ✧) that no reading font has, after every
        // script: Amazon's Code2000 covers them (the simulator's stand-in
        // otherwise). Last, so Word's bullets get replaced in it.
        &["Code2000", "Noto Sans Symbols 2"],
    ];

    let mut chosen: Vec<&str> = Vec::new();
    for group in groups {
        if let Some(&face) = group.iter().find(|&&f| available.contains(f))
            && !chosen.contains(&face)
        {
            chosen.push(face);
        }
    }
    chosen.join("|")
}

impl CreEngine {
    /// The mode books open in from now on.
    pub fn set_hinting(&self, hinting: FontHinting) {
        self.hinting.set(hinting);
    }

    pub fn new(paths: Paths, dpi: u32) -> Result<Self> {
        let free = paths.cache.as_deref().and_then(|dir| {
            let _ = std::fs::create_dir_all(dir);
            crate::update::download::free_space(dir).ok()
        });
        Self::with_cache_limit(paths, dpi, cache_limit_for(free))
    }

    pub(crate) fn with_cache_limit(paths: Paths, dpi: u32, cache_max_bytes: c_int) -> Result<Self> {
        let started = Instant::now();
        let hyph = cstr(&paths.engine_data.join("hyph"))?;
        let cache = match &paths.cache {
            Some(dir) => {
                std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
                Some(cstr(dir)?)
            }
            None => None,
        };
        let cache_ptr = cache.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
        unsafe { sys::verso_cre_set_logger(log_message) };
        if unsafe { sys::verso_cre_init(hyph.as_ptr(), cache_ptr, cache_max_bytes) } != 0 {
            bail!("crengine failed to start");
        }
        let fonts_started = Instant::now();
        let list = paths.cache.as_ref().map(|dir| dir.join(FONT_LIST));
        let (fonts, listed) = register_fonts(&paths.font_dirs, list.as_deref())?;
        if fonts == 0 {
            bail!("no fonts found in {:?}", paths.font_dirs);
        }
        let faces = list_fonts();
        let available_faces = faces.iter().map(|f| f.name.clone()).collect();
        let engine = Self {
            paths,
            dpi,
            faces,
            available_faces,
            fallback: RefCell::new(String::new()),
            hinting: Cell::default(),
        };
        engine.apply_fallback("");
        log::info!(
            "crengine ready: {fonts} fonts registered ({listed} from the font list) in {:?}, total {:?}, \
             font hash {:08x}, cache limit {} MiB",
            fonts_started.elapsed(),
            started.elapsed(),
            unsafe { sys::verso_cre_font_list_hash() },
            cache_max_bytes >> 20
        );
        Ok(engine)
    }

    fn apply_fallback(&self, language: &str) {
        let next = fallback_faces_for(&self.available_faces, language);
        if next.is_empty() || *self.fallback.borrow() == next {
            return;
        }
        if let Ok(c) = CString::new(next.as_str()) {
            let rc = unsafe { sys::verso_cre_set_fallback_font_faces(c.as_ptr()) };
            if rc == 0 {
                *self.fallback.borrow_mut() = next;
            }
        }
    }

    pub(crate) fn set_fallback_language(&self, doc: &mut CreDocument, language: &str) {
        let declared = doc.metadata().language;
        self.apply_fallback(if declared.is_empty() { language } else { &declared });
    }

    /// The hash of every registered font, part of each cached layout's key.
    pub fn font_hash(&self) -> u32 {
        unsafe { sys::verso_cre_font_list_hash() }
    }
    /// Reads crengine's cache index again: the pre-layout process changed it.
    pub fn reload_cache(&self) -> Result<()> {
        if self.paths.cache.is_some() {
            anyhow::ensure!(unsafe { sys::verso_cre_cache_reload() } == 0, "couldn't reload the book cache index");
        }
        Ok(())
    }

    /// Keeps MRU index 0 pinned in crengine's cache index so background
    /// pre-layout never evicts or displaces the reader's last-opened book.
    pub fn keep_cache_top(&self, keep: bool) {
        unsafe { sys::verso_cre_cache_keep_top(keep as c_int) };
    }

    #[cfg(test)]
    pub(crate) fn set_cache_for_test(&self, dir: &Path, max_bytes: c_int) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let c = cstr(dir)?;
        anyhow::ensure!(unsafe { sys::verso_cre_cache_init(c.as_ptr(), max_bytes) } == 0, "couldn't switch book cache");
        Ok(())
    }

    /// Scales crengine's in-memory storage limits for books opened after this.
    #[cfg(test)]
    pub(crate) fn set_storage_factor_for_test(&self, factor: f32) {
        unsafe { sys::verso_cre_set_storage_factor(factor) };
    }

    /// The registered font faces, listed once at start: fonts are registered
    /// only then.
    pub fn fonts(&self) -> &[FontFace] {
        &self.faces
    }

    /// Opens and lays out a book. Slow for big books (seconds on the Kindle).
    #[cfg(test)]
    pub fn open(
        &self,
        path: &Path,
        layout: &Layout,
        typography: Option<(&Typography, &PageLayout)>,
    ) -> Result<CreDocument> {
        self.open_with_language(path, "", layout, typography)
    }

    /// [`Self::open`], hyphenating in `language` (the library's language for
    /// the book) when the book declares none, as a TXT never does. The reader
    /// and pre-layout pass the same, so they lay out the same pages.
    pub fn open_with_language(
        &self,
        path: &Path,
        language: &str,
        layout: &Layout,
        typography: Option<(&Typography, &PageLayout)>,
    ) -> Result<CreDocument> {
        let format = BookFormat::from_path(path);
        let markdown =
            if format == Some(BookFormat::Markdown) { Some(crate::markdown::render_file(path)?) } else { None };
        let raw = unsafe { sys::verso_cre_new(layout.width as c_int, layout.height as c_int, self.dpi as c_int) };
        if raw.is_null() {
            bail!("crengine could not create a document view");
        }
        let mut doc = CreDocument {
            raw,
            stats: OpenStats::default(),
            width: layout.width,
            height: layout.height,
            known_progress: None,
            counted: false,
            contrast: 0,
            rtl: layout.rtl,
            two_pages: false,
            metadata: None,
            hinting: self.hinting.get(),
        };
        // FB2 needs its own sheet: epub.css imports html5.css, which hides
        // `title` and `style` (FB2 headings and inline text). fb2.css also
        // marks every `<body>` after the first non-linear (the notes).
        let css_path =
            self.paths.engine_data.join(if format == Some(BookFormat::Fb2) { "fb2.css" } else { "epub.css" });
        let css = cstr(&css_path)?;
        let face = CString::new(self.paths.font_face.as_str())?;
        let [l, t, r, b] = layout.margins.map(|m| m as c_int);
        unsafe {
            if sys::verso_cre_set_stylesheet_file(raw, css.as_ptr()) != 0 {
                log::warn!("could not load {}", css_path.display());
            }
            if markdown.is_some() {
                let md_css = CString::new(MARKDOWN_CSS)?;
                if sys::verso_cre_append_stylesheet(raw, md_css.as_ptr()) != 0 {
                    log::warn!("could not append Markdown stylesheet");
                }
            }
            sys::verso_cre_set_shaping(
                raw,
                match layout.shaping {
                    TextShaping::FreeType => 1,
                    TextShaping::Light => 2,
                    TextShaping::Full => 3,
                },
            );
            sys::verso_cre_set_hinting(raw, hinting_mode(self.hinting.get()));
            sys::verso_cre_set_hanging_punctuation(raw, layout.hanging_punctuation as c_int);
            sys::verso_cre_set_font_face(raw, face.as_ptr());
            sys::verso_cre_set_font_size(raw, layout.font_size as c_int);
            sys::verso_cre_set_margins(raw, l, t, r, b);
        }

        if let Some((t, page)) = typography {
            doc.set_typography(t, self.dpi, page)?;
        }
        let (t, cpu) = (Instant::now(), crate::perf::thread_cpu());
        let loaded = if let Some(ref rendered) = markdown {
            let base_dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
            let file_name = path.file_name().context("Markdown file has no filename")?;
            let html_len = c_int::try_from(rendered.xhtml.len()).context("Markdown XHTML too large")?;
            let c_dir = cstr(base_dir)?;
            let c_name = CString::new(file_name.as_encoded_bytes())?;
            let c_lang =
                CString::new(if rendered.language.is_empty() { language } else { rendered.language.as_str() })?;
            unsafe {
                sys::verso_cre_load_html(
                    raw,
                    rendered.xhtml.as_ptr().cast(),
                    html_len,
                    c_dir.as_ptr(),
                    c_name.as_ptr(),
                    c_lang.as_ptr(),
                )
            }
        } else {
            let c_lang = CString::new(language)?;
            unsafe { sys::verso_cre_load(raw, cstr(path)?.as_ptr(), c_lang.as_ptr()) }
        };
        if loaded != 0 {
            bail!("could not open {}", path.display());
        }
        self.set_fallback_language(&mut doc, language);
        doc.stats.load_ms = t.elapsed().as_millis() as u32;
        let (t, parsed_cpu) = (Instant::now(), crate::perf::thread_cpu());
        unsafe { sys::verso_cre_render(raw) };
        doc.stats.layout_ms = t.elapsed().as_millis() as u32;
        doc.stats.layout_cached = unsafe { sys::verso_cre_laid_out(raw) } == 0;
        let layout_cpu = crate::perf::thread_cpu().saturating_sub(parsed_cpu);
        anyhow::ensure!(doc.page_count() > 0, "book has no readable pages");
        let pages = doc.page_count();
        log::info!(
            "opened {}: parse {} ms, layout {} ms, {} pages, CPU {} + {} ms{}",
            path.display(),
            doc.stats.load_ms,
            doc.stats.layout_ms,
            pages,
            parsed_cpu.saturating_sub(cpu).as_millis(),
            layout_cpu.as_millis(),
            if doc.stats.layout_cached { ", cached layout" } else { "" },
        );
        Ok(doc)
    }
}

/// How long opening a book took.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenStats {
    /// Parsing the file (or reading it back from the cache).
    pub load_ms: u32,
    /// Laying out all pages.
    pub layout_ms: u32,
    /// The layout came from the cache file.
    pub layout_cached: bool,
}

pub struct CreDocument {
    raw: *mut sys::VersoCreDoc,
    pub stats: OpenStats,
    /// The page size in pixels.
    width: u32,
    height: u32,
    /// A saved position and its progress, so reopening a book doesn't count
    /// the whole text before the first page.
    known_progress: Option<(Position, u32)>,
    /// The engine has its table of text offsets (built on first use, about
    /// 45–70 ms for a 1200-page book, kept across re-layouts).
    counted: bool,
    /// The `Typography::contrast` pages are drawn with.
    contrast: i32,
    /// The book's direction (`Layout::rtl`), for the two-page decision in
    /// `apply`; no shim state, so `Command::Layout` relayouts carry it.
    rtl: bool,
    /// Whether the last applied typography showed two pages per screen.
    two_pages: bool,
    /// The title, authors and language, read once after the load.
    metadata: Option<Metadata>,
    /// The hinting it draws in.
    hinting: FontHinting,
}

impl CreDocument {
    fn prop(&mut self, key: &CStr) -> String {
        read_string(|buf, len| unsafe { sys::verso_cre_get_prop(self.raw, key.as_ptr(), buf, len) }).unwrap_or_default()
    }

    /// Calls `f` with the engine's form of these text settings, keeping
    /// their contrast for later draws.
    fn apply(
        &mut self,
        t: &Typography,
        dpi: u32,
        layout: &PageLayout,
        f: impl FnOnce(*mut sys::VersoCreDoc, &sys::VersoCreTypography) -> c_int,
    ) -> Result<c_int> {
        let face = CString::new(if t.font == super::PUBLISHER_FONT { "Literata" } else { &t.font })?;
        let mut t = t.clone();
        t.normalize();
        let px = t.font_px(dpi as f32);
        let mut layout = layout.clone();
        layout.normalize();
        let g = layout.geometry(self.width as i32, self.height as i32, dpi as f32);
        let two_pages = self.two_pages_for(&t, dpi, &layout);
        let settings = sys::VersoCreTypography {
            face: face.as_ptr(),
            px,
            line_spacing: t.line_spacing,
            margin: g.side,
            top: g.top,
            bottom: g.bottom,
            alignment: match t.alignment {
                Alignment::Book => 0,
                Alignment::Left => 1,
                Alignment::Justify => 2,
            },
            publisher: (t.font == super::PUBLISHER_FONT) as c_int,
            weight: t.weight,
            two_pages: two_pages as c_int,
            gamma_index: GAMMA_NONE + t.contrast,
            word_spacing: t.word_spacing,
            paragraphs: match t.paragraphs {
                Paragraphs::Book => 0,
                Paragraphs::Indented => 1,
                Paragraphs::Spaced if t.spaced_indent => 3,
                Paragraphs::Spaced => 2,
            },
            paragraph_spacing: t.paragraph_spacing,
            hyphenate: t.hyphenate as c_int,
            book_styles: t.book_styles as c_int,
            book_margins: t.book_margins as c_int,
            book_line_spacing: t.book_line_spacing as c_int,
            text_to_footer: layout.text_reaches_footer() as c_int,
        };
        let rc = f(self.raw, &settings);
        if rc == 0 {
            self.contrast = t.contrast;
            self.two_pages = two_pages;
        }
        Ok(rc)
    }
}

// Partial re-layout for live text previews (`Command::Layout` with `preview`).
impl CreDocument {
    /// Starts partial re-layout for trying text settings, anchored at
    /// `anchor`: each draw then lays out only the sections it shows. False
    /// when the book can't (no cache file, a single section, or the anchor's
    /// section holds most of the book): use `set_typography` instead. While
    /// on, draw without `go_to_page` and don't read the contents.
    pub fn begin_partial(&mut self, anchor: &Position) -> Result<bool> {
        let anchor = CString::new(anchor.0.as_str())?;
        let rc = unsafe { sys::verso_cre_partial_begin(self.raw, anchor.as_ptr()) };
        anyhow::ensure!(rc >= 0, "couldn't start partial layout");
        Ok(rc == 1)
    }

    pub fn is_partial(&self) -> bool {
        (unsafe { sys::verso_cre_partial_active(self.raw) }) == 1
    }

    /// Draws in this mode from now on: no new layout, so the page is drawn
    /// again (see `verso_cre_set_hinting`).
    pub fn set_hinting(&mut self, hinting: FontHinting) {
        unsafe { sys::verso_cre_set_hinting(self.raw, hinting_mode(hinting)) }
        self.hinting = hinting;
    }

    pub fn hinting(&self) -> FontHinting {
        self.hinting
    }

    /// The book's direction for the two-page decision (`Layout::rtl`):
    /// no shim state, just the next `apply`'s decision.
    pub fn set_rtl(&mut self, rtl: bool) {
        self.rtl = rtl;
    }

    /// Whether the last applied typography showed two pages per screen.
    pub fn two_pages(&self) -> bool {
        self.two_pages
    }

    /// Whether `t` at `dpi` with `layout` would show two pages per screen
    /// for this book at its size and direction: the decision `apply`
    /// passes to the shim, so the book thread can tell a preview that
    /// would cross it (and must lay out in full) from one that would not.
    pub fn two_pages_for(&self, t: &Typography, dpi: u32, layout: &PageLayout) -> bool {
        layout.effective_two_pages(self.width as i32, self.height as i32, t.font_px(dpi as f32), self.rtl)
    }

    pub fn set_shaping(&mut self, shaping: TextShaping) {
        unsafe {
            sys::verso_cre_set_shaping(
                self.raw,
                match shaping {
                    TextShaping::FreeType => 1,
                    TextShaping::Light => 2,
                    TextShaping::Full => 3,
                },
            );
        }
    }

    /// Applies text settings in partial mode: the next draw lays out the
    /// section it shows, at the anchor.
    pub fn set_typography_partial(&mut self, t: &Typography, dpi: u32, layout: &PageLayout) -> Result<()> {
        let (wall, cpu) = (Instant::now(), crate::perf::thread_cpu());
        let rc =
            self.apply(t, dpi, layout, |raw, settings| unsafe { sys::verso_cre_typography_partial(raw, settings) })?;
        anyhow::ensure!(rc == 0, "partial layout isn't on");
        log::info!("typography applied for partial layout in {:?}, CPU {} ms", wall.elapsed(), cpu_ms(cpu));
        Ok(())
    }

    /// Ends partial mode with the final text settings: one full layout when
    /// anything changed, back at the anchor.
    pub fn finish_partial(&mut self, t: &Typography, dpi: u32, layout: &PageLayout) -> Result<()> {
        let (wall, cpu) = (Instant::now(), crate::perf::thread_cpu());
        let rc = self.apply(t, dpi, layout, |raw, settings| unsafe { sys::verso_cre_partial_finish(raw, settings) })?;
        anyhow::ensure!(rc == 0, "partial layout isn't on");
        log::info!("partial layout finished in {:?}, CPU {} ms", wall.elapsed(), cpu_ms(cpu));
        Ok(())
    }
}

/// This thread's CPU time since `since` (`perf::thread_cpu`), in ms.
fn cpu_ms(since: std::time::Duration) -> u128 {
    crate::perf::thread_cpu().saturating_sub(since).as_millis()
}

fn read_string(f: impl Fn(*mut c_char, c_int) -> c_int) -> Result<String> {
    let mut stack = [0u8; 256];
    let len = f(stack.as_mut_ptr().cast(), stack.len() as c_int);
    anyhow::ensure!((0..=1_048_576).contains(&len), "engine string getter failed");
    if (len as usize) < stack.len() {
        return Ok(String::from_utf8(stack[..len as usize].to_vec())?);
    }
    let mut buf = vec![0u8; len as usize + 1];
    anyhow::ensure!(f(buf.as_mut_ptr().cast(), buf.len() as c_int) == len, "engine string changed");
    buf.pop();
    Ok(String::from_utf8(buf)?)
}

impl Document for CreDocument {
    fn select(&mut self, page: usize, query: &SelectionQuery) -> Result<Option<Selection>> {
        use crate::geom::Point;
        let (mode, point, range) = match query {
            SelectionQuery::Word(p) => (0, *p, None),
            SelectionQuery::Extend { anchor, focus } => (1, *focus, Some(anchor)),
            SelectionQuery::Range(range) => (2, Point::default(), Some(range)),
            SelectionQuery::Geometry(range) => (3, Point::default(), Some(range)),
            SelectionQuery::Boxes { .. } => return Ok(None),
        };
        let start = range.map(|r| CString::new(r.start.0.as_str())).transpose()?;
        let end = range.map(|r| CString::new(r.end.0.as_str())).transpose()?;
        let rc = unsafe {
            sys::verso_cre_select(
                self.raw,
                c_int::try_from(page)?,
                mode,
                point.x,
                point.y,
                start.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                end.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            )
        };
        anyhow::ensure!(rc >= 0, "couldn't resolve selection");
        if rc == 0 {
            return Ok(None);
        }
        let string =
            |field| read_string(|buf, len| unsafe { sys::verso_cre_selection_text(self.raw, field, buf, len) });
        let rects = self.selection_rects()?;
        let endpoints = unsafe {
            sys::verso_cre_selection_text(self.raw, sys::VERSO_CRE_SELECTION_ENDPOINTS, std::ptr::null_mut(), 0)
        }
        .max(0);
        Ok(Some(Selection {
            range: TextRange {
                start: Position(string(sys::VERSO_CRE_SELECTION_START)?),
                end: Position(string(sys::VERSO_CRE_SELECTION_END)?),
            },
            text: string(sys::VERSO_CRE_SELECTION_TEXT)?,
            start_page: unsafe {
                sys::verso_cre_selection_text(self.raw, sys::VERSO_CRE_SELECTION_PAGE, std::ptr::null_mut(), 0)
            }
            .max(0) as usize,
            start_visible: endpoints & 1 != 0,
            end_visible: endpoints & 2 != 0,
            start_rtl: endpoints & 4 != 0,
            end_rtl: endpoints & 8 != 0,
            rects,
            context: if mode == 0 { self.selection_context()? } else { None },
            offset: u64::try_from(unsafe { sys::verso_cre_selection_offset(self.raw) }).ok(),
        }))
    }

    fn search_start(&mut self, query: &str) -> Result<()> {
        let query = CString::new(query)?;
        anyhow::ensure!(unsafe { sys::verso_cre_search_start(self.raw, query.as_ptr()) } == 0, "couldn't search");
        Ok(())
    }

    fn search_step(&mut self, budget: std::time::Duration) -> Result<SearchBatch> {
        let ms = c_int::try_from(budget.as_millis()).unwrap_or(c_int::MAX).max(1);
        let n = unsafe { sys::verso_cre_search_step(self.raw, ms) };
        anyhow::ensure!(n >= 0, "search failed");
        let mut hits = Vec::with_capacity(n as usize);
        for i in 0..n {
            let string =
                |field| read_string(|buf, len| unsafe { sys::verso_cre_search_hit(self.raw, i, field, buf, len) });
            let page =
                unsafe { sys::verso_cre_search_hit(self.raw, i, sys::VERSO_CRE_HIT_PAGE, std::ptr::null_mut(), 0) };
            let offset =
                unsafe { sys::verso_cre_search_hit(self.raw, i, sys::VERSO_CRE_HIT_OFFSET, std::ptr::null_mut(), 0) };
            hits.push(SearchHit {
                range: TextRange {
                    start: Position(string(sys::VERSO_CRE_HIT_START)?),
                    end: Position(string(sys::VERSO_CRE_HIT_END)?),
                },
                page: page.max(0) as usize,
                before: string(sys::VERSO_CRE_HIT_BEFORE)?,
                matched: string(sys::VERSO_CRE_HIT_MATCH)?,
                after: string(sys::VERSO_CRE_HIT_AFTER)?,
                boxes: Vec::new(),
                offset: u64::try_from(offset).ok(),
            });
        }
        let mut searched: c_int = 0;
        let status = match unsafe { sys::verso_cre_search_state(self.raw, &mut searched) } {
            0 => SearchStatus::Searching,
            1 => SearchStatus::Finished,
            2 => SearchStatus::Limited,
            _ => bail!("search failed"),
        };
        Ok(SearchBatch { hits, searched_pages: searched.max(0) as usize, pages: self.page_count(), status })
    }

    fn page_info(&mut self) -> Result<PageInfo> {
        let skip_pos = if !self.counted {
            self.known_progress.as_ref().and_then(|(p, _)| CString::new(p.0.as_str()).ok())
        } else {
            None
        };
        let mut pos_buf = [0u8; 512];
        let mut raw = sys::VersoCrePageInfo::default();
        let rc = unsafe {
            sys::verso_cre_page_info(
                self.raw,
                skip_pos.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                pos_buf.as_mut_ptr().cast(),
                pos_buf.len() as c_int,
                &mut raw,
            )
        };
        anyhow::ensure!(rc == 0, "couldn't read page info");
        anyhow::ensure!((0..=1_048_576).contains(&raw.position_len), "invalid page position length");
        let position = if (raw.position_len as usize) < pos_buf.len() {
            Position(String::from_utf8(pos_buf[..raw.position_len as usize].to_vec())?)
        } else {
            let mut buf = vec![0u8; raw.position_len as usize + 1];
            let n = unsafe { sys::verso_cre_page_position(self.raw, buf.as_mut_ptr().cast(), buf.len() as c_int) };
            anyhow::ensure!(n == raw.position_len, "page position changed");
            buf.pop();
            Position(String::from_utf8(buf)?)
        };
        let page = raw.page.max(0) as usize;
        let (progress, offset) = if page == 0 {
            (0, Some(0))
        } else if raw.progress < 0 {
            (self.known_progress.as_ref().map_or(0, |(_, p)| *p), None)
        } else {
            self.counted = true;
            let progress = if let Some((kp, saved)) = &self.known_progress
                && position == *kp
            {
                *saved
            } else {
                raw.progress.clamp(0, 10000) as u32
            };
            (progress, u64::try_from(raw.text_offset).ok())
        };
        let links = if (1..=10000).contains(&raw.link_rects) {
            let n = raw.link_rects;
            let mut rects = vec![sys::VersoCreRect::default(); n as usize];
            let mut ids = vec![0; n as usize];
            let copied =
                unsafe { sys::verso_cre_page_links(self.raw, raw.page, rects.as_mut_ptr(), ids.as_mut_ptr(), n) };
            if copied == n {
                ids.into_iter().zip(rects).map(|(id, r)| (id as usize, screen_rect(&r))).collect()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        let images = if (1..=10000).contains(&raw.image_rects) {
            let n = raw.image_rects;
            let mut rects = vec![sys::VersoCreRect::default(); n as usize];
            let copied = unsafe { sys::verso_cre_page_images(self.raw, raw.page, rects.as_mut_ptr(), n) };
            if copied == n { rects.iter().map(screen_rect).collect() } else { Vec::new() }
        } else {
            Vec::new()
        };
        Ok(PageInfo {
            page,
            position,
            progress,
            offset,
            has_images: raw.has_images > 0,
            panels: false,
            grid: false,
            links,
            images,
        })
    }

    fn go_to_position(&mut self, p: &Position) -> Result<()> {
        let p = CString::new(p.0.as_str())?;
        anyhow::ensure!(
            unsafe { sys::verso_cre_restore(self.raw, p.as_ptr()) } == 0,
            "saved position isn't in this book"
        );
        Ok(())
    }

    fn text_offsets(&mut self, positions: &[Position]) -> Option<(Vec<Option<u64>>, u64)> {
        self.counted = true;
        // A book with no text comes back with length 0, sent all the same:
        // the reader tells it from a map that hasn't arrived yet.
        let length = u64::try_from(unsafe { sys::verso_cre_text_length(self.raw) }).ok()?;
        let offsets = positions
            .iter()
            .map(|p| {
                let p = CString::new(p.0.as_str()).ok()?;
                u64::try_from(unsafe { sys::verso_cre_text_offset(self.raw, p.as_ptr()) }).ok()
            })
            .collect();
        Some((offsets, length))
    }

    fn resolve_toc(&mut self, restart: bool, budget: std::time::Duration) -> Result<bool> {
        // Entries per call: on a huge book the Kindle took 2–6 ms each.
        const STEP: c_int = 8;
        let started = Instant::now();
        let mut restart = restart;
        loop {
            let r = unsafe { sys::verso_cre_toc_resolve(self.raw, c_int::from(restart), STEP) };
            anyhow::ensure!(r >= 0, "couldn't work out the contents' pages");
            if r == 1 {
                return Ok(true);
            }
            restart = false;
            if started.elapsed() >= budget {
                return Ok(false);
            }
        }
    }

    fn hidden_ranges(&mut self) -> Vec<(u64, u64)> {
        self.counted = true;
        let n = unsafe { sys::verso_cre_hidden_ranges(self.raw, std::ptr::null_mut(), 0) };
        if n <= 0 {
            return Vec::new();
        }
        let mut buf = vec![sys::VersoCreRange::default(); n as usize];
        let got = unsafe { sys::verso_cre_hidden_ranges(self.raw, buf.as_mut_ptr(), n) }.clamp(0, n) as usize;
        buf.truncate(got);
        buf.into_iter().map(|r| (r.start, r.end)).collect()
    }

    fn page_list(&mut self) -> PageList {
        let n = unsafe { sys::verso_cre_pages(self.raw, std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        if n <= 0 {
            return PageList::default();
        }
        // Only a book with non-linear flows has pages outside the main one.
        let with_flows = self.has_non_linear_flows();
        let mut starts = vec![0u16; n as usize];
        let mut flows = vec![0u16; if with_flows { n as usize } else { 0 }];
        let flows_out = if with_flows { flows.as_mut_ptr() } else { std::ptr::null_mut() };
        let got = unsafe { sys::verso_cre_pages(self.raw, starts.as_mut_ptr(), flows_out, n) }.clamp(0, n) as usize;
        starts.truncate(got);
        flows.truncate(got);
        if flows.iter().all(|&f| f == 0) {
            flows.clear();
        }
        PageList { starts, flows }
    }

    fn has_non_linear_flows(&mut self) -> bool {
        unsafe { sys::verso_cre_has_non_linear_flows(self.raw) != 0 }
    }

    fn toc(&mut self) -> Result<Vec<TocEntry>> {
        let n = unsafe { sys::verso_cre_toc_count(self.raw) };
        anyhow::ensure!(n >= 0, "couldn't read contents");
        let mut entries = Vec::new();
        for i in 0..n {
            let string =
                |field| read_string(|buf, len| unsafe { sys::verso_cre_toc_entry(self.raw, i, field, buf, len) });
            let page =
                unsafe { sys::verso_cre_toc_entry(self.raw, i, sys::VERSO_CRE_TOC_PAGE, std::ptr::null_mut(), 0) };
            if page < 0 {
                continue;
            }
            entries.push(TocEntry {
                title: string(sys::VERSO_CRE_TOC_NAME)?,
                position: Position(string(sys::VERSO_CRE_TOC_POSITION)?),
                page: page as usize,
                level: unsafe {
                    sys::verso_cre_toc_entry(self.raw, i, sys::VERSO_CRE_TOC_LEVEL, std::ptr::null_mut(), 0)
                }
                .max(1) as usize,
                y: u16::try_from(unsafe {
                    sys::verso_cre_toc_entry(self.raw, i, sys::VERSO_CRE_TOC_Y, std::ptr::null_mut(), 0)
                })
                .ok()
                .filter(|&y| y <= 10_000),
            });
        }
        entries.sort_by_key(|e| e.page);
        Ok(entries)
    }

    fn page_map(&mut self) -> PageMap {
        let n = unsafe { sys::verso_cre_pagemap_count(self.raw) };
        let mut entries = Vec::with_capacity(n.max(0) as usize);
        for i in 0..n {
            let page = unsafe {
                sys::verso_cre_pagemap_entry(self.raw, i, sys::VERSO_CRE_PAGEMAP_PAGE, std::ptr::null_mut(), 0)
            };
            if page < 0 {
                continue;
            }
            let Ok(raw) = read_string(|buf, len| unsafe {
                sys::verso_cre_pagemap_entry(self.raw, i, sys::VERSO_CRE_PAGEMAP_LABEL, buf, len)
            }) else {
                continue;
            };
            let label = super::clean_label(&raw);
            if label.is_empty() {
                continue;
            }
            entries.push(PageMapEntry { label, page: page as usize });
        }
        PageMap { entries }
    }

    fn metadata(&mut self) -> Metadata {
        let read = match &self.metadata {
            Some(m) => m.clone(),
            None => {
                let m = Metadata {
                    title: self.prop(c"title"),
                    authors: self.prop(c"authors"),
                    language: self.prop(c"language"),
                    publisher_fonts: false,
                    page_progression: None,
                };
                self.metadata.insert(m).clone()
            }
        };
        // Asked each time: a length, and the font list is the engine's state.
        Metadata { publisher_fonts: unsafe { sys::verso_cre_embedded_fonts(self.raw) } > 0, ..read }
    }

    fn set_typography(&mut self, t: &Typography, dpi: u32, layout: &PageLayout) -> Result<()> {
        let (wall, cpu) = (Instant::now(), crate::perf::thread_cpu());
        let rc = self.apply(t, dpi, layout, |raw, settings| unsafe { sys::verso_cre_typography(raw, settings) })?;
        anyhow::ensure!(rc == 0, "couldn't apply text settings");
        log::info!("typography applied in {:?}, CPU {} ms", wall.elapsed(), cpu_ms(cpu));
        Ok(())
    }

    fn set_contrast(&mut self, contrast: i32) {
        let contrast = Typography::CONTRAST.clamp(contrast);
        if unsafe { sys::verso_cre_gamma(GAMMA_NONE + contrast) } == 0 {
            self.contrast = contrast;
        }
    }

    fn contrast(&self) -> i32 {
        self.contrast
    }

    fn page_count(&mut self) -> usize {
        unsafe { sys::verso_cre_page_count(self.raw) }.max(0) as usize
    }

    fn current_page(&mut self) -> usize {
        unsafe { sys::verso_cre_current_page(self.raw) }.max(0) as usize
    }

    fn go_to_page(&mut self, page: usize) {
        unsafe { sys::verso_cre_go_to_page(self.raw, page as c_int) };
    }

    fn draw(&mut self, out: &mut [u8], stride: usize, dark: bool) -> Result<()> {
        anyhow::ensure!(stride > 0 && !out.is_empty() && out.len().is_multiple_of(stride), "invalid page buffer");
        let (w, h) = (c_int::try_from(stride)?, c_int::try_from(out.len() / stride)?);
        if unsafe { sys::verso_cre_draw(self.raw, out.as_mut_ptr(), w, h, stride as c_int, c_int::from(dark)) } != 0 {
            bail!("crengine failed to draw the page");
        }
        Ok(())
    }

    fn draw_rgba(&mut self, out: &mut [u8], stride: usize, dark: bool) -> Result<()> {
        anyhow::ensure!(
            stride >= 4 && stride.is_multiple_of(4) && !out.is_empty() && out.len().is_multiple_of(stride),
            "invalid color page buffer"
        );
        let (w, h) = (c_int::try_from(stride / 4)?, c_int::try_from(out.len() / stride)?);
        if unsafe { sys::verso_cre_draw_rgba(self.raw, out.as_mut_ptr(), w, h, stride as c_int, c_int::from(dark)) }
            != 0
        {
            bail!("crengine failed to draw the color page");
        }
        Ok(())
    }
}

impl Drop for CreDocument {
    fn drop(&mut self) {
        // Also writes the document cache.
        unsafe { sys::verso_cre_free(self.raw) };
    }
}

fn cstr(path: &Path) -> Result<CString> {
    Ok(CString::new(path.as_os_str().as_encoded_bytes())?)
}

impl CreDocument {
    /// Writes the layout to the cache file now (closing saves later changes
    /// too), so a process killed after this keeps the layout.
    pub fn save_cache(&mut self) -> Result<()> {
        anyhow::ensure!(unsafe { sys::verso_cre_save_cache(self.raw) } == 0, "couldn't save the book cache");
        Ok(())
    }
    /// `progress` was computed for `position` in this book; reuse it there.
    /// The progress at the top of the current page (0–10000), counting the
    /// book's text if it hasn't been yet.
    pub fn page_progress(&mut self) -> u32 {
        if self.current_page() == 0 {
            return 0;
        }
        self.counted = true;
        unsafe { sys::verso_cre_progress(self.raw) }.clamp(0, 10000) as u32
    }

    pub fn remember_progress(&mut self, position: Position, progress: u32) {
        self.known_progress = (!position.0.is_empty()).then_some((position, progress));
    }

    /// The position the book opened at, when it has one.
    pub fn saved_position(&self) -> Option<&Position> {
        self.known_progress.as_ref().map(|(p, _)| p)
    }

    pub fn position(&mut self) -> Result<Position> {
        Ok(Position(read_string(|buf, len| unsafe { sys::verso_cre_position(self.raw, buf, len) })?))
    }

    #[cfg(test)]
    pub fn progress(&mut self) -> u32 {
        if self.current_page() == 0 {
            return 0;
        }
        if self.known_progress.is_some() {
            let here = self.position().ok();
            if let Some((position, progress)) = &self.known_progress
                && here.as_ref() == Some(position)
            {
                return *progress;
            }
        }
        self.counted = true;
        unsafe { sys::verso_cre_progress(self.raw) }.clamp(0, 10000) as u32
    }

    #[cfg(test)]
    pub fn text_offset(&mut self) -> Option<u64> {
        if self.current_page() == 0 {
            return Some(0);
        }
        if !self.counted && self.known_progress.is_some() {
            let here = self.position().ok();
            if self.known_progress.as_ref().is_some_and(|(position, _)| here.as_ref() == Some(position)) {
                return None;
            }
        }
        self.counted = true;
        u64::try_from(unsafe { sys::verso_cre_text_offset(self.raw, std::ptr::null()) }).ok()
    }

    #[cfg(test)]
    pub fn has_images(&mut self) -> bool {
        (unsafe { sys::verso_cre_images(self.raw) }) > 0
    }
    pub fn annotation_clear(&mut self) {
        unsafe {
            sys::verso_cre_annotation_clear(self.raw);
        }
    }
    /// Whether `range` is still valid text that reads as `quotation`. Never
    /// searches for another location when the book or engine changed.
    /// A true result can then be kept with [`Self::annotation_keep`].
    pub fn annotation_check(&mut self, range: &TextRange, quotation: &str) -> Result<bool> {
        let a = CString::new(range.start.0.as_str())?;
        let b = CString::new(range.end.0.as_str())?;
        if unsafe { sys::verso_cre_annotation_check(self.raw, a.as_ptr(), b.as_ptr()) } < 0 {
            return Ok(false);
        }
        let text = read_string(|buf, len| unsafe { sys::verso_cre_annotation_checked_text(self.raw, buf, len) })?;
        Ok(crate::annotations::same_quotation(&text, quotation))
    }
    /// Whether a saved page bookmark still holds: its start exists and the
    /// text up to its end still reads as its opening words. A bookmark on a
    /// page without text (empty end and quotation) checks only the start; the
    /// caller also requires an unchanged book. Never searches elsewhere.
    /// A true result can then be kept with [`Self::annotation_keep`].
    pub fn bookmark_check(&mut self, range: &TextRange, quotation: &str) -> Result<bool> {
        let a = CString::new(range.start.0.as_str())?;
        let b = CString::new(range.end.0.as_str())?;
        let length = unsafe { sys::verso_cre_bookmark_check(self.raw, a.as_ptr(), b.as_ptr()) };
        if length < 0 {
            return Ok(false);
        }
        if quotation.is_empty() || range.end.0.is_empty() {
            return Ok(quotation.is_empty() && range.end.0.is_empty());
        }
        let text = read_string(|buf, len| unsafe { sys::verso_cre_annotation_checked_text(self.raw, buf, len) })?;
        Ok(crate::annotations::same_quotation(&text, quotation))
    }
    /// The current page's opening words for a page bookmark: up to about
    /// `max_chars` characters from where the page starts, ending on a word
    /// boundary and within the page. Empty end and text on a page without text.
    pub fn page_opening(&mut self, max_chars: usize) -> Result<Opening> {
        self.opening(None, max_chars)
    }
    /// The opening words of an imported page bookmark: from `start` (its
    /// first text at or after it) up to about `max_chars` characters, within
    /// the page that holds it. Fails when `start` isn't in this book.
    pub fn opening_at(&mut self, start: &Position, max_chars: usize) -> Result<Opening> {
        anyhow::ensure!(!start.0.is_empty(), "the bookmark has no position");
        self.opening(Some(start), max_chars)
    }
    fn opening(&mut self, start: Option<&Position>, max_chars: usize) -> Result<Opening> {
        let start = start.map(|p| CString::new(p.0.as_str())).transpose()?;
        let at = start.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        let n = unsafe { sys::verso_cre_page_opening(self.raw, at, max_chars.try_into()?) };
        anyhow::ensure!(n >= 0, "couldn't read the page's opening words");
        let field = |f| read_string(|buf, len| unsafe { sys::verso_cre_page_opening_text(self.raw, f, buf, len) });
        let start = Position(field(sys::VERSO_CRE_OPENING_START)?);
        anyhow::ensure!(!start.0.is_empty(), "the page has no position");
        Ok(Opening {
            range: TextRange { start, end: Position(field(sys::VERSO_CRE_OPENING_END)?) },
            text: field(sys::VERSO_CRE_OPENING_TEXT)?,
            offset: u64::try_from(unsafe { sys::verso_cre_page_opening_offset(self.raw) }).ok(),
        })
    }
    /// Adds the range the last successful check accepted as annotation `id`,
    /// returning its first and last page and start offset if already counted.
    /// An unpainted entry (a page bookmark) counts for reading order but is
    /// never listed by [`Self::annotation_page`].
    pub fn annotation_keep(&mut self, id: usize, painted: bool) -> Result<(usize, usize, Option<u64>)> {
        let (mut last, mut offset) = (0, -1);
        let page =
            unsafe { sys::verso_cre_annotation_keep(self.raw, id.try_into()?, painted.into(), &mut last, &mut offset) };
        anyhow::ensure!(page >= 0, "no checked annotation range");
        Ok((page as usize, last.max(page) as usize, u64::try_from(offset).ok()))
    }
    /// The `index`-th finished annotation in reading order, as (id, first
    /// page, last page, start text offset) in the current layout; None past
    /// the end. Finished ranges stay valid when the same open book is laid
    /// out again.
    pub fn annotation_kept(&mut self, index: usize) -> Option<(usize, usize, usize, Option<u64>)> {
        let (mut page, mut last, mut offset) = (0, 0, -1);
        let id = unsafe {
            sys::verso_cre_annotation_kept(self.raw, c_int::try_from(index).ok()?, &mut page, &mut last, &mut offset)
        };
        (id >= 0)
            .then(|| (id as usize, page.max(0) as usize, last.max(page).max(0) as usize, u64::try_from(offset).ok()))
    }
    pub fn annotation_finish(&mut self, count: usize) -> Vec<usize> {
        unsafe {
            sys::verso_cre_annotation_finish(self.raw);
        }
        (0..count)
            .map_while(|i| {
                let id = unsafe { sys::verso_cre_annotation_order(self.raw, i as c_int) };
                (id >= 0).then_some(id as usize)
            })
            .collect()
    }
    /// The internal links on `page`, as (link number, screen rectangle) for
    /// each piece of link text. Empty when the engine can't list them.
    #[cfg(test)]
    pub fn page_links(&mut self, page: usize) -> Vec<(usize, crate::geom::Rect)> {
        let Ok(page) = c_int::try_from(page) else { return Vec::new() };
        let n = unsafe { sys::verso_cre_page_links(self.raw, page, std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        if !(1..=10000).contains(&n) {
            return Vec::new();
        }
        let mut rects = vec![sys::VersoCreRect::default(); n as usize];
        let mut ids = vec![0; n as usize];
        let copied = unsafe { sys::verso_cre_page_links(self.raw, page, rects.as_mut_ptr(), ids.as_mut_ptr(), n) };
        if copied != n {
            return Vec::new();
        }
        ids.into_iter().zip(rects).map(|(id, r)| (id as usize, screen_rect(&r))).collect()
    }

    /// Where the images on `page` are drawn, listed like `PageInfo::images`.
    #[cfg(test)]
    pub fn page_images(&mut self, page: usize) -> Vec<Rect> {
        let Ok(page) = c_int::try_from(page) else { return Vec::new() };
        let n = unsafe { sys::verso_cre_page_images(self.raw, page, std::ptr::null_mut(), 0) };
        if !(1..=10000).contains(&n) {
            return Vec::new();
        }
        let mut rects = vec![sys::VersoCreRect::default(); n as usize];
        if unsafe { sys::verso_cre_page_images(self.raw, page, rects.as_mut_ptr(), n) } != n {
            return Vec::new();
        }
        rects.iter().map(screen_rect).collect()
    }

    /// Decodes image `image` of `page` (an index into `PageInfo::images`)
    /// onto white for the viewer: gray, or RGB for a color screen. Raster
    /// images keep their own size up to `MAX_IMAGE_PIXELS`; SVGs render at
    /// up to twice the screen's pixels, so zooming in stays sharp.
    pub fn image(&mut self, page: usize, image: usize, color: ColorMode) -> Result<ViewerImage> {
        let started = Instant::now();
        let (page, image) = (c_int::try_from(page)?, c_int::try_from(image)?);
        let channels: c_int = match color {
            ColorMode::Gray8 => 1,
            ColorMode::Color32 => 3,
        };
        let max = super::MAX_IMAGE_PIXELS;
        let scalable = (2 * u64::from(self.width) * u64::from(self.height)).min(u64::from(max)) as c_int;
        let decode = |buf: &mut [u8], w: &mut c_int, h: &mut c_int| unsafe {
            let ptr = if buf.is_empty() { std::ptr::null_mut() } else { buf.as_mut_ptr() };
            sys::verso_cre_image_decode(
                self.raw,
                page,
                image,
                channels,
                max as c_int,
                scalable,
                w,
                h,
                ptr,
                c_int::try_from(buf.len()).unwrap_or(c_int::MAX),
            )
        };
        let (mut w, mut h) = (0, 0);
        anyhow::ensure!(decode(&mut [], &mut w, &mut h) == 0, "no image {image} on page {}", page + 1);
        anyhow::ensure!(
            w > 0 && h > 0 && w as u64 * h as u64 <= u64::from(max),
            "image {image} on page {} has a bad size {w}x{h}",
            page + 1
        );
        // Zeroed, not white: the shim fills it with white before decoding.
        let mut buf = vec![0u8; w as usize * h as usize * channels as usize];
        anyhow::ensure!(decode(&mut buf, &mut w, &mut h) == 0, "image {image} on page {} doesn't decode", page + 1);
        log::info!("image {image} on page {}: {w}x{h} decoded in {:?}", page + 1, started.elapsed());
        let pixels = if channels == 1 { ViewerPixels::Gray8(buf) } else { ViewerPixels::Rgb8(buf) };
        Ok(ViewerImage { width: w as u32, height: h as u32, pixels })
    }

    /// Where link number `link` of `page` (from `page_links`) leads, and
    /// whether it's a footnote. None when it leads nowhere in the book.
    pub fn link(&mut self, page: usize, link: usize) -> Result<Option<Link>> {
        let kind = unsafe { sys::verso_cre_link(self.raw, c_int::try_from(page)?, c_int::try_from(link)?) };
        anyhow::ensure!(kind >= 0, "couldn't resolve link");
        if kind == 0 {
            return Ok(None);
        }
        let field = |f| read_string(|buf, len| unsafe { sys::verso_cre_link_text(self.raw, f, buf, len) });
        let target = Position(field(sys::VERSO_CRE_LINK_TARGET)?);
        let rule = field(sys::VERSO_CRE_LINK_RULE)?;
        let note = if kind == 1 {
            Some(Note { label: field(sys::VERSO_CRE_LINK_LABEL)?, html: field(sys::VERSO_CRE_LINK_NOTE)? })
        } else {
            None
        };
        log::info!("link {link} on page {}: {} ({rule})", page + 1, if note.is_some() { "footnote" } else { "jump" });
        Ok(Some(Link { target, note }))
    }

    /// The text line under each rectangle of the last geometry selection
    /// (`SelectionQuery::Geometry`) or annotation geometry, in the same
    /// order; None where crengine has no line for it. Empty after other
    /// selections.
    pub fn selection_lines(&mut self) -> Vec<Option<super::TextLine>> {
        let n = unsafe { sys::verso_cre_selection_lines(self.raw, std::ptr::null_mut(), 0) };
        if !(1..=10000).contains(&n) {
            return vec![];
        }
        let mut lines = vec![sys::VersoCreLine::default(); n as usize];
        if unsafe { sys::verso_cre_selection_lines(self.raw, lines.as_mut_ptr(), n) } != n {
            return vec![];
        }
        lines
            .into_iter()
            .map(|l| {
                (l.baseline >= 0).then_some(super::TextLine {
                    baseline: l.baseline,
                    x_height: l.x_height,
                    underline: l.underline,
                })
            })
            .collect()
    }

    /// The painted annotations on `page`, as (id, kept index) pairs: the id
    /// given to [`Self::annotation_keep`], and the index
    /// [`Self::annotation_geometry`] takes.
    pub fn annotation_page(&mut self, page: usize) -> Vec<(usize, usize)> {
        let n = unsafe {
            sys::verso_cre_annotation_page(self.raw, page as c_int, std::ptr::null_mut(), std::ptr::null_mut(), 0)
        };
        if n <= 0 {
            return vec![];
        }
        let (mut ids, mut kept) = (vec![0; n as usize], vec![0; n as usize]);
        let n =
            unsafe { sys::verso_cre_annotation_page(self.raw, page as c_int, ids.as_mut_ptr(), kept.as_mut_ptr(), n) };
        ids.into_iter().zip(kept).take(n.max(0) as usize).map(|(id, k)| (id as usize, k as usize)).collect()
    }

    /// The screen rectangles of kept annotation `kept` (from
    /// [`Self::annotation_page`]) on `page`, the page shown, and with
    /// `lined` their text lines: what a [`SelectionQuery::Geometry`] select
    /// of its range gives, without re-reading the range or its text. None
    /// when it can't be drawn there.
    pub fn annotation_geometry(
        &mut self,
        page: usize,
        kept: usize,
        lined: bool,
    ) -> Option<(Vec<crate::geom::Rect>, Vec<Option<super::TextLine>>)> {
        let rc = unsafe {
            sys::verso_cre_annotation_geometry(self.raw, c_int::try_from(page).ok()?, c_int::try_from(kept).ok()?)
        };
        if rc < 0 {
            return None;
        }
        let rects = self.selection_rects().ok()?;
        Some((rects, if lined { self.selection_lines() } else { Vec::new() }))
    }

    /// The lookup context of the last word select.
    fn selection_context(&self) -> Result<Option<super::LookupContext>> {
        let (mut anchor, mut spaced) = (0, 0);
        let n = unsafe { sys::verso_cre_selection_context(self.raw, &mut anchor, &mut spaced) };
        anyhow::ensure!((0..=64).contains(&n) && (0..n.max(1)).contains(&anchor), "invalid lookup context");
        if n == 0 {
            return Ok(None);
        }
        let mut text = String::new();
        let mut units = Vec::with_capacity(n as usize);
        for i in 0..n {
            let field =
                |field| read_string(|buf, len| unsafe { sys::verso_cre_selection_unit(self.raw, i, field, buf, len) });
            if i > 0 && spaced != 0 {
                text.push(' ');
            }
            let start = text.len();
            text.push_str(&field(sys::VERSO_CRE_SELECTION_TEXT)?);
            units.push(super::ContextUnit {
                span: start..text.len(),
                range: TextRange {
                    start: Position(field(sys::VERSO_CRE_SELECTION_START)?),
                    end: Position(field(sys::VERSO_CRE_SELECTION_END)?),
                },
            });
        }
        Ok(Some(super::LookupContext { text, units, anchor: anchor as usize }))
    }

    /// The screen rectangles of the last select or annotation geometry.
    fn selection_rects(&self) -> Result<Vec<crate::geom::Rect>> {
        let n = unsafe { sys::verso_cre_selection_rects(self.raw, std::ptr::null_mut(), 0) };
        anyhow::ensure!((0..=10000).contains(&n), "invalid selection rectangles");
        let mut rects = vec![sys::VersoCreRect::default(); n as usize];
        anyhow::ensure!(
            unsafe { sys::verso_cre_selection_rects(self.raw, rects.as_mut_ptr(), n) } == n,
            "selection rectangles changed"
        );
        Ok(rects
            .into_iter()
            .map(|r| crate::geom::Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn han_fallback_follows_book_language() {
        let kindle: HashSet<String> = [
            "Code2000",
            "Charis",
            "STBShusong",
            "STSongTC",
            "TBMincho",
            "NotoSerifKR",
            "Noto Naskh Arabic",
            "Noto Serif Thai",
            "Padauk",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let first = |lang: &str| fallback_faces_for(&kindle, lang).split('|').next().unwrap_or("").to_string();
        assert_eq!(first("ja"), "TBMincho");
        assert_eq!(first("ja-JP"), "TBMincho");
        assert_eq!(first("jpn"), "TBMincho");
        assert_eq!(first("jpn-JP"), "TBMincho");
        assert_eq!(first("zho-TW"), "STSongTC");
        assert_eq!(first("chi-HK"), "STSongTC");
        assert_eq!(first("zh_Hant"), "STSongTC");
        assert_eq!(first("zh-Hant-TW"), "STSongTC");
        assert_eq!(first("zho"), "STBShusong");
        assert_eq!(first("zh-Hans-HK"), "STBShusong");
        assert_eq!(first("en-HK"), "STBShusong");
        assert_eq!(first("zh-Hant"), "STSongTC");
        assert_eq!(first("zh-TW"), "STSongTC");
        assert_eq!(first("zh-HK"), "STSongTC");
        assert_eq!(first("zh-Hans"), "STBShusong");
        assert_eq!(first("zh"), "STBShusong");
        assert_eq!(first("en"), "STBShusong");
        assert_eq!(first(""), "STBShusong");

        // Unregistered faces are omitted; registered ones appear once.
        let joined = fallback_faces_for(&kindle, "ja");
        let list: Vec<_> = joined.split('|').collect();
        assert!(list.contains(&"Noto Naskh Arabic"));
        assert!(list.contains(&"Noto Serif Thai"));
        assert!(list.contains(&"Padauk"));
        assert!(!list.contains(&"Noto Sans Hebrew"));
        assert_eq!(list[list.len() - 2..], ["Charis", "Code2000"], "serif, then symbols, after every script");
        let bundled: HashSet<String> = ["Literata", "Code2000"].into_iter().map(String::from).collect();
        assert_eq!(fallback_faces_for(&bundled, "en"), "Literata|Code2000", "Literata without the serif pack");
        let unique: HashSet<_> = list.iter().copied().collect();
        assert_eq!(unique.len(), list.len());

        // Simulator Noto CJK faces follow the same language rules.
        let sim: HashSet<String> =
            ["Noto Sans CJK SC", "Noto Sans CJK TC", "Noto Sans CJK JP"].into_iter().map(String::from).collect();
        assert_eq!(fallback_faces_for(&sim, "ja").split('|').next(), Some("Noto Sans CJK JP"));
        assert_eq!(fallback_faces_for(&sim, "zh-Hant").split('|').next(), Some("Noto Sans CJK TC"));
        assert_eq!(fallback_faces_for(&sim, "en").split('|').next(), Some("Noto Sans CJK SC"));
    }
}
