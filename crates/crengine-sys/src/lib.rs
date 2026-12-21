//! Raw bindings to Verso's C interface over crengine (`shim/verso_cre.h`).
//! Hand-written: the interface is small. See that header for what each
//! function does. Use crengine from one thread at a time.

use std::os::raw::{c_char, c_int, c_longlong};

// `verso_cre_selection_text` fields.
pub const VERSO_CRE_SELECTION_START: c_int = 0;
pub const VERSO_CRE_SELECTION_END: c_int = 1;
pub const VERSO_CRE_SELECTION_TEXT: c_int = 2;
pub const VERSO_CRE_SELECTION_ENDPOINTS: c_int = 3;
pub const VERSO_CRE_SELECTION_PAGE: c_int = 4;

// `verso_cre_link_text` fields.
pub const VERSO_CRE_LINK_TARGET: c_int = 0;
pub const VERSO_CRE_LINK_NOTE: c_int = 1;
pub const VERSO_CRE_LINK_LABEL: c_int = 2;
pub const VERSO_CRE_LINK_RULE: c_int = 3;

// `verso_cre_search_hit` fields.
pub const VERSO_CRE_HIT_START: c_int = 0;
pub const VERSO_CRE_HIT_END: c_int = 1;
pub const VERSO_CRE_HIT_BEFORE: c_int = 2;
pub const VERSO_CRE_HIT_MATCH: c_int = 3;
pub const VERSO_CRE_HIT_AFTER: c_int = 4;
pub const VERSO_CRE_HIT_PAGE: c_int = 5;
pub const VERSO_CRE_HIT_OFFSET: c_int = 6;

// `verso_cre_toc_entry` fields.
pub const VERSO_CRE_TOC_NAME: c_int = 0;
pub const VERSO_CRE_TOC_POSITION: c_int = 1;
pub const VERSO_CRE_TOC_PAGE: c_int = 2;
pub const VERSO_CRE_TOC_LEVEL: c_int = 3;
pub const VERSO_CRE_TOC_Y: c_int = 4;

// `verso_cre_pagemap_entry` fields.
pub const VERSO_CRE_PAGEMAP_LABEL: c_int = 0;
pub const VERSO_CRE_PAGEMAP_PAGE: c_int = 1;

// `verso_cre_page_opening_text` fields.
pub const VERSO_CRE_OPENING_START: c_int = 0;
pub const VERSO_CRE_OPENING_END: c_int = 1;
pub const VERSO_CRE_OPENING_TEXT: c_int = 2;

#[repr(C)]
pub struct VersoCreDoc {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VersoCreRect {
    pub left: c_int,
    pub top: c_int,
    pub right: c_int,
    pub bottom: c_int,
}

/// A selection rectangle's text line (see `verso_cre_selection_lines`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VersoCreLine {
    pub baseline: c_int,
    pub x_height: c_int,
    pub underline: c_int,
}

/// Text settings for `verso_cre_typography` (see `verso_cre.h`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VersoCreTypography {
    pub face: *const c_char,
    pub px: c_int,
    pub line_spacing: c_int,
    pub margin: c_int,
    pub top: c_int,
    pub bottom: c_int,
    pub alignment: c_int,
    pub publisher: c_int,
    pub weight: c_int,
    pub two_pages: c_int,
    pub gamma_index: c_int,
    pub word_spacing: c_int,
    pub paragraphs: c_int,
    pub paragraph_spacing: c_int,
    pub hyphenate: c_int,
    pub book_styles: c_int,
    pub book_margins: c_int,
    pub book_line_spacing: c_int,
    pub text_to_footer: c_int,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VersoCreRange {
    pub start: u64,
    pub end: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VersoCrePageInfo {
    pub page: c_int,
    pub progress: c_int,
    pub text_offset: std::os::raw::c_longlong,
    pub has_images: c_int,
    pub position_len: c_int,
    pub link_rects: c_int,
    pub image_rects: c_int,
}

unsafe extern "C" {
    pub fn verso_cre_select(
        doc: *mut VersoCreDoc,
        page: c_int,
        mode: c_int,
        x: c_int,
        y: c_int,
        start: *const c_char,
        end: *const c_char,
    ) -> c_int;
    pub fn verso_cre_annotation_clear(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_annotation_check(doc: *mut VersoCreDoc, start: *const c_char, end: *const c_char) -> c_int;
    pub fn verso_cre_annotation_checked_text(doc: *mut VersoCreDoc, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_annotation_keep(
        doc: *mut VersoCreDoc,
        id: c_int,
        painted: c_int,
        last: *mut c_int,
        offset: *mut c_longlong,
    ) -> c_int;
    pub fn verso_cre_annotation_kept(
        doc: *mut VersoCreDoc,
        index: c_int,
        page: *mut c_int,
        last: *mut c_int,
        offset: *mut c_longlong,
    ) -> c_int;
    pub fn verso_cre_annotation_finish(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_annotation_order(doc: *mut VersoCreDoc, index: c_int) -> c_int;
    pub fn verso_cre_annotation_page(
        doc: *mut VersoCreDoc,
        page: c_int,
        ids: *mut c_int,
        kept: *mut c_int,
        capacity: c_int,
    ) -> c_int;
    pub fn verso_cre_annotation_geometry(doc: *mut VersoCreDoc, page: c_int, kept: c_int) -> c_int;
    pub fn verso_cre_page_opening(doc: *mut VersoCreDoc, start: *const c_char, max_chars: c_int) -> c_int;
    pub fn verso_cre_page_opening_text(doc: *mut VersoCreDoc, field: c_int, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_page_opening_offset(doc: *mut VersoCreDoc) -> c_longlong;
    pub fn verso_cre_bookmark_check(doc: *mut VersoCreDoc, start: *const c_char, end: *const c_char) -> c_int;
    pub fn verso_cre_selection_text(doc: *mut VersoCreDoc, field: c_int, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_selection_offset(doc: *mut VersoCreDoc) -> c_longlong;
    pub fn verso_cre_selection_context(doc: *mut VersoCreDoc, anchor: *mut c_int, spaced: *mut c_int) -> c_int;
    pub fn verso_cre_selection_unit(
        doc: *mut VersoCreDoc,
        index: c_int,
        field: c_int,
        buf: *mut c_char,
        len: c_int,
    ) -> c_int;
    pub fn verso_cre_page_links(
        doc: *mut VersoCreDoc,
        page: c_int,
        rects: *mut VersoCreRect,
        links: *mut c_int,
        capacity: c_int,
    ) -> c_int;
    pub fn verso_cre_link(doc: *mut VersoCreDoc, page: c_int, link: c_int) -> c_int;
    pub fn verso_cre_page_images(
        doc: *mut VersoCreDoc,
        page: c_int,
        rects: *mut VersoCreRect,
        capacity: c_int,
    ) -> c_int;
    #[allow(clippy::too_many_arguments)]
    pub fn verso_cre_image_decode(
        doc: *mut VersoCreDoc,
        page: c_int,
        image: c_int,
        channels: c_int,
        max_pixels: c_int,
        scalable_pixels: c_int,
        width: *mut c_int,
        height: *mut c_int,
        buf: *mut u8,
        len: c_int,
    ) -> c_int;
    pub fn verso_cre_link_text(doc: *mut VersoCreDoc, field: c_int, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_selection_rects(doc: *mut VersoCreDoc, rects: *mut VersoCreRect, capacity: c_int) -> c_int;
    pub fn verso_cre_selection_lines(doc: *mut VersoCreDoc, lines: *mut VersoCreLine, capacity: c_int) -> c_int;
    pub fn verso_cre_search_start(doc: *mut VersoCreDoc, query: *const c_char) -> c_int;
    pub fn verso_cre_search_step(doc: *mut VersoCreDoc, max_ms: c_int) -> c_int;
    pub fn verso_cre_search_state(doc: *mut VersoCreDoc, searched_pages: *mut c_int) -> c_int;
    pub fn verso_cre_search_hit(
        doc: *mut VersoCreDoc,
        index: c_int,
        field: c_int,
        buf: *mut c_char,
        len: c_int,
    ) -> c_int;
    pub fn verso_cre_set_logger(logger: extern "C" fn(*const c_char));
    pub fn verso_cre_init(hyph_dir: *const c_char, cache_dir: *const c_char, cache_max_bytes: c_int) -> c_int;
    pub fn verso_cre_hyphenate(lang: *const c_char, word: *const c_char, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_cache_reload() -> c_int;
    pub fn verso_cre_cache_init(cache_dir: *const c_char, cache_max_bytes: c_int) -> c_int;
    pub fn verso_cre_cache_keep_top(keep: c_int);
    pub fn verso_cre_save_cache(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_register_font(path: *const c_char) -> c_int;
    pub fn verso_cre_describe_font(path: *const c_char, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_register_font_faces(path: *const c_char, description: *const c_char) -> c_int;
    pub fn verso_cre_font_list_hash() -> std::os::raw::c_uint;
    pub fn verso_cre_set_fallback_font_faces(faces: *const c_char) -> c_int;
    pub fn verso_cre_get_fallback_font_faces(buf: *mut c_char, len: c_int) -> c_int;

    pub fn verso_cre_new(width: c_int, height: c_int, dpi: c_int) -> *mut VersoCreDoc;
    pub fn verso_cre_set_shaping(doc: *mut VersoCreDoc, mode: c_int);
    pub fn verso_cre_set_hinting(doc: *mut VersoCreDoc, mode: c_int);
    pub fn verso_cre_free(doc: *mut VersoCreDoc);

    pub fn verso_cre_set_stylesheet_file(doc: *mut VersoCreDoc, path: *const c_char) -> c_int;
    pub fn verso_cre_append_stylesheet(doc: *mut VersoCreDoc, css: *const c_char) -> c_int;
    pub fn verso_cre_set_font_face(doc: *mut VersoCreDoc, face: *const c_char);
    pub fn verso_cre_set_font_size(doc: *mut VersoCreDoc, px: c_int);
    pub fn verso_cre_get_font_size(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_set_margins(doc: *mut VersoCreDoc, left: c_int, top: c_int, right: c_int, bottom: c_int);
    pub fn verso_cre_set_line_spacing(doc: *mut VersoCreDoc, percent: c_int);
    pub fn verso_cre_set_size(doc: *mut VersoCreDoc, width: c_int, height: c_int);
    pub fn verso_cre_set_hanging_punctuation(doc: *mut VersoCreDoc, on: c_int);

    pub fn verso_cre_load(doc: *mut VersoCreDoc, path: *const c_char, fallback_lang: *const c_char) -> c_int;
    pub fn verso_cre_load_html(
        doc: *mut VersoCreDoc,
        html: *const c_char,
        html_len: c_int,
        base_dir: *const c_char,
        file_name: *const c_char,
        lang: *const c_char,
    ) -> c_int;
    pub fn verso_cre_render(doc: *mut VersoCreDoc);
    pub fn verso_cre_laid_out(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_set_storage_factor(factor: f32);

    pub fn verso_cre_page_count(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_current_page(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_go_to_page(doc: *mut VersoCreDoc, page: c_int) -> c_int;

    pub fn verso_cre_draw(
        doc: *mut VersoCreDoc,
        buf: *mut u8,
        width: c_int,
        height: c_int,
        stride: c_int,
        dark: c_int,
    ) -> c_int;
    pub fn verso_cre_draw_rgba(
        doc: *mut VersoCreDoc,
        buf: *mut u8,
        width: c_int,
        height: c_int,
        stride: c_int,
        dark: c_int,
    ) -> c_int;
    pub fn verso_cre_get_prop(doc: *mut VersoCreDoc, key: *const c_char, buf: *mut c_char, buf_len: c_int) -> c_int;
}

unsafe extern "C" {
    pub fn verso_cre_position(doc: *mut VersoCreDoc, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_page_info(
        doc: *mut VersoCreDoc,
        skip_pos: *const c_char,
        pos_buf: *mut c_char,
        pos_len: c_int,
        out: *mut VersoCrePageInfo,
    ) -> c_int;
    pub fn verso_cre_page_position(doc: *mut VersoCreDoc, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_restore(doc: *mut VersoCreDoc, position: *const c_char) -> c_int;
    pub fn verso_cre_progress(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_text_offset(doc: *mut VersoCreDoc, position: *const c_char) -> std::os::raw::c_longlong;
    pub fn verso_cre_text_length(doc: *mut VersoCreDoc) -> std::os::raw::c_longlong;
    pub fn verso_cre_hidden_ranges(doc: *mut VersoCreDoc, out: *mut VersoCreRange, capacity: c_int) -> c_int;
    pub fn verso_cre_pages(doc: *mut VersoCreDoc, starts: *mut u16, flows: *mut u16, capacity: c_int) -> c_int;
    pub fn verso_cre_has_non_linear_flows(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_typography(doc: *mut VersoCreDoc, t: *const VersoCreTypography) -> c_int;
    pub fn verso_cre_partial_begin(doc: *mut VersoCreDoc, position: *const c_char) -> c_int;
    pub fn verso_cre_partial_active(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_typography_partial(doc: *mut VersoCreDoc, t: *const VersoCreTypography) -> c_int;
    pub fn verso_cre_partial_finish(doc: *mut VersoCreDoc, t: *const VersoCreTypography) -> c_int;
    pub fn verso_cre_gamma(gamma_index: c_int) -> c_int;
    pub fn verso_cre_toc_count(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_toc_resolve(doc: *mut VersoCreDoc, restart: c_int, count: c_int) -> c_int;
    pub fn verso_cre_toc_entry(
        doc: *mut VersoCreDoc,
        index: c_int,
        field: c_int,
        buf: *mut c_char,
        len: c_int,
    ) -> c_int;
    pub fn verso_cre_pagemap_count(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_pagemap_entry(
        doc: *mut VersoCreDoc,
        index: c_int,
        field: c_int,
        buf: *mut c_char,
        len: c_int,
    ) -> c_int;
    pub fn verso_cre_images(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_embedded_fonts(doc: *mut VersoCreDoc) -> c_int;
    pub fn verso_cre_font_count() -> c_int;
    pub fn verso_cre_font_file(index: c_int, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_font_name(index: c_int, buf: *mut c_char, len: c_int) -> c_int;
    pub fn verso_cre_fonts_clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::sync::{Mutex, Once};

    static INIT: Once = Once::new();
    static CRE_LOCK: Mutex<()> = Mutex::new(());

    fn init_cre() {
        INIT.call_once(|| unsafe {
            // The patterns folder as the app passes it: no trailing slash.
            let hyph =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/hyph");
            let hyph = CString::new(hyph.to_str().unwrap()).unwrap();
            assert_eq!(verso_cre_init(hyph.as_ptr(), std::ptr::null(), 0), 0);
            let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/Literata-Regular.ttf");
            let cfont = CString::new(font.to_str().unwrap()).unwrap();
            assert_eq!(verso_cre_register_font(cfont.as_ptr()), 0);
        });
    }

    fn base64(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
            let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(T[((n >> 18) & 63) as usize] as char);
            out.push(T[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
            out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
        }
        out
    }

    fn png_crc32(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xffff_ffff;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }

    fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + payload.len());
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        let crc = png_crc32(&out[4..]);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    /// PNG with a valid IHDR (so libpng reaches row/image allocation) and a
    /// corrupt IDAT payload (so libpng longjmps during decode).
    fn corrupt_png(width: u32, height: u32, interlace: u8) -> Vec<u8> {
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, interlace]); // 8-bit RGB
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(b"IDAT", b"\x78\x9c\xff\xff\xff\xff"));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));
        png
    }

    /// Minimal valid 1x1 RGB PNG (stored zlib block, single white pixel).
    fn valid_png_1x1() -> Vec<u8> {
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        // zlib stream for 4 raw bytes: [0x00 (filter), 0xff, 0xff, 0xff].
        // adler32([0, 255, 255, 255]) = s1=766 (0x02fe), s2=1534 (0x05fe).
        let zlib = [0x78, 0x01, 0x01, 0x04, 0x00, 0xfb, 0xff, 0x00, 0xff, 0xff, 0xff, 0x05, 0xfe, 0x02, 0xfe];
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));
        png
    }

    /// Corrupt JPEG: valid SOI + APP0, then an invalid marker that forces
    /// libjpeg's error_exit -> longjmp.
    fn corrupt_jpeg() -> Vec<u8> {
        vec![
            0xff, 0xd8, // SOI
            0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10, 0x00, 0x10, 0x01, 0x01, 0x11, 0x00, // SOF0 16x16
            0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, // SOS (missing DHT -> longjmp)
            0x00, 0xff, 0xd9,
        ]
    }

    #[test]
    fn hyphenation_uses_each_languages_patterns() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let hyphenate = |lang: &str, word: &str| {
            let (lang, word) = (CString::new(lang).unwrap(), CString::new(word).unwrap());
            let mut buf = [0u8; 64];
            let n = unsafe { verso_cre_hyphenate(lang.as_ptr(), word.as_ptr(), buf.as_mut_ptr().cast(), 64) };
            String::from_utf8(buf[..n as usize].to_vec()).unwrap()
        };
        // Guessed (algorithmic) breaks give "lig-htho-u-se".
        assert_eq!(hyphenate("en", "lighthouse"), "light-house");
        assert_eq!(hyphenate("en", "responsibilities"), "re-spon-si-bil-i-ties");
        assert_eq!(hyphenate("ru", "достопримечательность"), "до-сто-при-ме-ча-тель-ность");
    }

    #[test]
    fn register_font_faces_rejects_out_of_range_css_family() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let path = CString::new("/nonexistent/test-font.ttf").unwrap();
        let line = |family: i64, name: &str| {
            CString::new(format!("0\t0\t{family}\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t{name}\n"))
                .unwrap()
        };

        for bad in [-1, 9, 999_999] {
            let desc = line(bad, "BadFamily");
            let rc = unsafe { verso_cre_register_font_faces(path.as_ptr(), desc.as_ptr()) };
            assert_eq!(rc, -1, "expected -1 for out-of-range css_font_family_t={bad}");
        }

        for (good, name) in [(0, "ValidInheritFamily"), (8, "ValidFangsongFamily")] {
            let desc = line(good, name);
            let rc = unsafe { verso_cre_register_font_faces(path.as_ptr(), desc.as_ptr()) };
            assert!(rc >= 0, "expected valid css_font_family_t={good} to be accepted, got {rc}");
        }
    }

    #[test]
    fn corrupt_and_extreme_images_do_not_crash() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let svg_zero = br#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0"/>"#;
        let svg_huge = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="4000"><rect width="4000" height="4000" fill="#333"/></svg>"##;

        let fb2 = format!(
            concat!(
                r#"<?xml version="1.0" encoding="utf-8"?>"#,
                r#"<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">"#,
                r#"<body><section>"#,
                r##"<image l:href="#bad.jpg"/>"##,
                r##"<image l:href="#bad.png"/>"##,
                r##"<image l:href="#bad_interlaced.png"/>"##,
                r##"<image l:href="#good.png"/>"##,
                r##"<image l:href="#zero.svg"/>"##,
                r##"<image l:href="#huge.svg"/>"##,
                r#"</section></body>"#,
                r#"<binary id="bad.jpg" content-type="image/jpeg">{}</binary>"#,
                r#"<binary id="bad.png" content-type="image/png">{}</binary>"#,
                r#"<binary id="bad_interlaced.png" content-type="image/png">{}</binary>"#,
                r#"<binary id="good.png" content-type="image/png">{}</binary>"#,
                r#"<binary id="zero.svg" content-type="image/svg+xml">{}</binary>"#,
                r#"<binary id="huge.svg" content-type="image/svg+xml">{}</binary>"#,
                r#"</FictionBook>"#,
            ),
            base64(&corrupt_jpeg()),
            base64(&corrupt_png(300, 300, 0)),
            base64(&corrupt_png(300, 300, 1)),
            base64(&valid_png_1x1()),
            base64(svg_zero),
            base64(svg_huge),
        );

        let path = std::env::temp_dir().join(format!("verso-cre-img-test-{}.fb2", std::process::id()));
        std::fs::write(&path, fb2).unwrap();
        let cpath = CString::new(path.to_str().unwrap()).unwrap();

        unsafe {
            let doc = verso_cre_new(200, 300, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_load(doc, cpath.as_ptr(), std::ptr::null()), 0);
            verso_cre_render(doc);

            let pages = verso_cre_page_count(doc);
            assert!(pages >= 1);
            let mut gray = vec![0u8; 200 * 300];
            let mut rgba = vec![0u8; 200 * 300 * 4];
            for p in 0..pages {
                assert_eq!(verso_cre_go_to_page(doc, p), 0);
                assert_eq!(verso_cre_draw(doc, gray.as_mut_ptr(), 200, 300, 200, 0), 0);
                assert_eq!(verso_cre_draw_rgba(doc, rgba.as_mut_ptr(), 200, 300, 200 * 4, 0), 0);
            }
            verso_cre_free(doc);
        }

        let _ = std::fs::remove_file(&path);
    }

    fn valid_rgb_png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut row = Vec::with_capacity(1 + width as usize * 3);
        row.push(0); // filter: None
        for _ in 0..width {
            row.extend_from_slice(&rgb);
        }
        let mut raw = Vec::with_capacity(row.len() * height as usize);
        for _ in 0..height {
            raw.extend_from_slice(&row);
        }
        assert!(raw.len() <= 65535);
        let len = raw.len() as u16;
        let mut zlib = vec![0x78, 0x01, 0x01];
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw);
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &b in &raw {
            s1 = (s1 + b as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(b"IDAT", &zlib));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));
        png
    }

    #[test]
    fn dark_mode_preserves_images_and_flips_colored_text_luma() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let dir = std::env::temp_dir().join(format!("verso-cre-dark-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let swatch = [30u8, 150, 210];
        std::fs::write(dir.join("swatch.png"), valid_rgb_png(40, 40, swatch)).unwrap();

        let html = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>"#,
            r#"html, body { margin: 0; padding: 0; background: #ffffff; }"#,
            r#"div { margin: 0; padding: 0; font-size: 14px; line-height: 16px; }"#,
            r#"</style></head><body>"#,
            r##"<div style="background-color:#231f20;color:#231f20">a</div>"##,
            r##"<div style="background-color:#003388;color:#003388">a</div>"##,
            r##"<div style="background-color:#990000;color:#990000">a</div>"##,
            r##"<div style="background-color:#FFAA00;color:#FFAA00">a</div>"##,
            r##"<div style="background-color:#000001;color:#000001">a</div>"##,
            r##"<div style="background-color:#FEFFFF;color:#FEFFFF">a</div>"##,
            r##"<div style="background-color:#808080;color:#808080">a</div>"##,
            r#"<div style="background-color:rgba(0,0,1,0.25);color:transparent">a</div>"#,
            r##"<div style="background-color:#2060a0"><div style="background-color:rgba(180,40,20,0.0);color:transparent">a</div></div>"##,
            r#"<div><img src="swatch.png" width="40" height="40"/></div>"#,
            r#"</body></html>"#,
        );

        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let cdir = CString::new(dir.to_str().unwrap()).unwrap();
        let cname = CString::new("dark.xhtml").unwrap();
        let clang = CString::new("en").unwrap();

        let luma = |r: u8, g: u8, b: u8| (77 * r as i32 + 150 * g as i32 + 29 * b as i32 + 128) >> 8;
        unsafe {
            let (w, h) = (240, 800);
            let doc = verso_cre_new(w, h, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            verso_cre_set_margins(doc, 0, 0, 0, 0);
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cdir.as_ptr(),
                    cname.as_ptr(),
                    clang.as_ptr()
                ),
                0
            );
            verso_cre_render(doc);
            assert_eq!(verso_cre_page_count(doc), 1);

            // Test both fast (stride == width / width*4) and fallback (padded stride) drawbuf branches.
            for extra in [0i32, 16] {
                let gstride = w + extra;
                let mut g_light = vec![0u8; (gstride * h) as usize];
                let mut g_dark = vec![0u8; (gstride * h) as usize];
                assert_eq!(verso_cre_draw(doc, g_light.as_mut_ptr(), w, h, gstride, 0), 0);
                assert_eq!(verso_cre_draw(doc, g_dark.as_mut_ptr(), w, h, gstride, 1), 0);

                let cstride = w * 4 + extra * 4;
                let mut c_light = vec![0u8; (cstride * h) as usize];
                let mut c_dark = vec![0u8; (cstride * h) as usize];
                assert_eq!(verso_cre_draw_rgba(doc, c_light.as_mut_ptr(), w, h, cstride, 0), 0);
                assert_eq!(verso_cre_draw_rgba(doc, c_dark.as_mut_ptr(), w, h, cstride, 1), 0);

                let at = |buf: &[u8], x: i32, y: i32, flip: bool| -> [u8; 3] {
                    let i = (y * cstride + x * 4) as usize;
                    assert_eq!(buf[i + 3], 255);
                    let f = if flip { 0xff } else { 0 };
                    [buf[i] ^ f, buf[i + 1] ^ f, buf[i + 2] ^ f]
                };
                let find_rgb = |target: [u8; 3]| -> (i32, i32) {
                    for y in 0..h {
                        for x in 0..w {
                            if at(&c_light, x, y, false) == target {
                                return (x, y);
                            }
                        }
                    }
                    panic!("missing swatch {target:?} in light render");
                };

                // RGB & gray image pixels survive flip identically.
                let (ix, iy) = find_rgb(swatch);
                assert_eq!(at(&c_dark, ix, iy, true), swatch, "color image differs (extra={extra})");
                let gpx_l = g_light[(iy * gstride + ix) as usize];
                let gpx_d = g_dark[(iy * gstride + ix) as usize] ^ 0xff;
                assert_eq!(gpx_d, gpx_l, "gray image differs after flip (extra={extra})");

                // Rich black (#231f20): flips to light on both gray (plain flip) and color (patched).
                let (rx, ry) = find_rgb([0x23, 0x1f, 0x20]);
                assert!(g_dark[(ry * gstride + rx) as usize] ^ 0xff > 210);
                let rich = at(&c_dark, rx, ry, true);
                assert!(luma(rich[0], rich[1], rich[2]) >= 220, "rich black stayed dark: {rich:?}");

                // Colored blocks keep hue ordering and land at luma 255 - Y within rounding.
                let (nx, ny) = find_rgb([0x00, 0x33, 0x88]);
                let navy = at(&c_dark, nx, ny, true);
                assert!(navy[2] > navy[1] && navy[1] > navy[0], "navy hue lost: {navy:?}");
                assert!((luma(navy[0], navy[1], navy[2]) - (255 - luma(0x00, 0x33, 0x88))).abs() <= 2);

                let (kx, ky) = find_rgb([0x99, 0x00, 0x00]);
                let red = at(&c_dark, kx, ky, true);
                assert!(red[0] > red[1] && red[0] > red[2], "red hue lost: {red:?}");
                assert!((luma(red[0], red[1], red[2]) - (255 - luma(0x99, 0x00, 0x00))).abs() <= 2);

                let (gx, gy) = find_rgb([0xFF, 0xAA, 0x00]);
                let gold = at(&c_dark, gx, gy, true);
                assert!(gold[0] > gold[1] && gold[1] > gold[2], "gold hue lost: {gold:?}");
                assert!((luma(gold[0], gold[1], gold[2]) - (255 - luma(0xFF, 0xAA, 0x00))).abs() <= 2);

                // Near-extreme non-grays (#000001 / #FEFFFF) handle Y=0 / Y=255 without div-by-zero.
                let (zx, zy) = find_rgb([0x00, 0x00, 0x01]);
                assert_eq!(at(&c_dark, zx, zy, true), [255, 255, 255]);
                let (fx, fy) = find_rgb([0xFE, 0xFF, 0xFF]);
                assert_eq!(at(&c_dark, fx, fy, true), [0, 0, 0]);

                // Pure gray (#808080) skips pre-inversion -> panel flips 0x80 to 0x7f.
                let (mx, my) = find_rgb([0x80, 0x80, 0x80]);
                assert_eq!(at(&c_dark, mx, my, true), [0x7f, 0x7f, 0x7f]);

                // Semi-transparent rgba(0,0,1,0.25) over white blends with preserved alpha onto paper.
                let (ax, ay) = (0..h)
                    .flat_map(|y| (0..w).map(move |x| (x, y)))
                    .find(|&(x, y)| {
                        let p = at(&c_light, x, y, false);
                        p[0] == p[1] && p[1] == p[2] && (185..=198).contains(&p[0])
                    })
                    .expect("missing semi-transparent swatch");
                let semi = at(&c_dark, ax, ay, true);
                assert!((57..=70).contains(&semi[0]) && semi[0] == semi[1] && semi[1] == semi[2], "semi={semi:?}");

                // Fully transparent child over #2060a0 leaves #2060a0 intact (flipped luma, blue hue).
                let (tx, ty) = find_rgb([0x20, 0x60, 0xa0]);
                let trans = at(&c_dark, tx, ty, true);
                assert!(trans[2] > trans[1] && trans[1] > trans[0], "transparent clobbered parent: {trans:?}");
            }

            verso_cre_free(doc);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn object_fit_keeps_a_pictures_shape() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let dir = std::env::temp_dir().join(format!("verso-cre-object-fit-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (wide, tall, filled) = ([220u8, 40, 40], [40u8, 180, 40], [40u8, 80, 220]);
        std::fs::write(dir.join("wide.png"), valid_rgb_png(80, 40, wide)).unwrap();
        std::fs::write(dir.join("tall.png"), valid_rgb_png(40, 80, tall)).unwrap();
        std::fs::write(dir.join("filled.png"), valid_rgb_png(80, 40, filled)).unwrap();
        // The last picture's later, more specific rule sets fill again.
        let html = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>"#,
            r#"html, body, div { margin: 0; padding: 0; background: #ffffff; } "#,
            r#"img { width: 100%; height: 160px; object-fit: contain; } .fill img { object-fit: fill; }"#,
            r#"</style></head><body><div><img src="wide.png"/></div><div><img src="tall.png"/></div>"#,
            r#"<div class="fill"><img src="filled.png"/></div></body></html>"#,
        );

        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let cdir = CString::new(dir.to_str().unwrap()).unwrap();
        let (w, h) = (200, 600);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let doc = verso_cre_new(w, h, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            verso_cre_set_margins(doc, 0, 0, 0, 0);
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cdir.as_ptr(),
                    c"fit.xhtml".as_ptr(),
                    c"en".as_ptr()
                ),
                0
            );
            assert_eq!(verso_cre_draw_rgba(doc, rgba.as_mut_ptr(), w, h, w * 4, 0), 0);
            verso_cre_free(doc);
        }
        // Left edge, width and height of a picture's color.
        let bounds = |color: [u8; 3]| {
            let at: Vec<i32> =
                (0..w * h).filter(|i| (0..3).all(|c| rgba[*i as usize * 4 + c].abs_diff(color[c]) <= 4)).collect();
            let (x0, x1) = (at.iter().map(|i| i % w).min().unwrap(), at.iter().map(|i| i % w).max().unwrap());
            (x0, x1 - x0 + 1, (at[at.len() - 1] / w) - (at[0] / w) + 1)
        };
        assert_eq!(bounds(wide), (0, 200, 100), "fills the width, without the spare height");
        assert_eq!(bounds(tall), (60, 80, 160), "fills the height, centered");
        assert_eq!(bounds(filled), (0, 200, 160), "fill stretches");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn standalone_images_ignore_paragraph_indent() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let dir = std::env::temp_dir().join(format!("verso-cre-img-indent-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let left_rgb = [220u8, 40, 40];
        let wide_rgb = [40u8, 180, 40];
        let center_rgb = [40u8, 80, 220];
        let inline_rgb = [200u8, 150, 20];
        std::fs::write(dir.join("left.png"), valid_rgb_png(60, 20, left_rgb)).unwrap();
        std::fs::write(dir.join("wide.png"), valid_rgb_png(260, 20, wide_rgb)).unwrap();
        std::fs::write(dir.join("center.png"), valid_rgb_png(60, 20, center_rgb)).unwrap();
        std::fs::write(dir.join("inline.png"), valid_rgb_png(16, 16, inline_rgb)).unwrap();

        let html = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>"#,
            r#"html, body { margin: 0; padding: 0; background: #ffffff; } body { margin-left: 30px; }"#,
            r#"</style></head><body>"#,
            r#"<p><img src="left.png"/></p>"#,
            r#"<p><img src="wide.png"/></p>"#,
            r#"<p style="text-align:center"><img src="center.png"/></p>"#,
            r#"<p><img src="inline.png"/> hello</p>"#,
            r#"</body></html>"#,
        );

        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let cdir = CString::new(dir.to_str().unwrap()).unwrap();
        let cname = CString::new("indent.xhtml").unwrap();
        let clang = CString::new("en").unwrap();
        let cface = CString::new("serif").unwrap();

        let x_bounds = |buf: &[u8], w: i32, h: i32, target: [u8; 3]| -> (i32, i32) {
            let mut min_x = w;
            let mut max_x = -1;
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    if (buf[i] as i32 - target[0] as i32).abs() <= 4
                        && (buf[i + 1] as i32 - target[1] as i32).abs() <= 4
                        && (buf[i + 2] as i32 - target[2] as i32).abs() <= 4
                    {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                    }
                }
            }
            assert!(max_x >= min_x, "missing swatch {target:?}");
            (min_x, max_x)
        };

        unsafe {
            let (w, h, margin) = (240, 600, 20);
            let doc = verso_cre_new(w, h, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cdir.as_ptr(),
                    cname.as_ptr(),
                    clang.as_ptr()
                ),
                0
            );

            // The book's 30 px body margin goes with book styles or book margins off.
            for (book_styles, book_margins) in [(1, 1), (1, 0), (0, 1)] {
                let typo = VersoCreTypography {
                    face: cface.as_ptr(),
                    px: 20,
                    line_spacing: 120,
                    margin,
                    top: 10,
                    bottom: 10,
                    alignment: 0,
                    publisher: 1,
                    weight: 400,
                    two_pages: 0,
                    gamma_index: 15,
                    word_spacing: 100,
                    paragraphs: 1, // Indent: p { text-indent: 1.2em !important; ... }
                    paragraph_spacing: 60,
                    hyphenate: 0,
                    book_styles,
                    book_margins,
                    book_line_spacing: 1,
                    text_to_footer: 0,
                };
                assert_eq!(verso_cre_typography(doc, &typo), 0);
                assert_eq!(verso_cre_page_count(doc), 1);

                let mut rgba = vec![0u8; (w * h * 4) as usize];
                assert_eq!(verso_cre_draw_rgba(doc, rgba.as_mut_ptr(), w, h, w * 4, 0), 0);

                // Standalone left-aligned image sits flush at left margin.
                let (lx0, lx1) = x_bounds(&rgba, w, h, left_rgb);
                if book_margins == 1 && book_styles == 1 {
                    assert_eq!(lx0, margin + 30, "the book's body margin adds to Verso's");
                    continue;
                }
                assert_eq!((lx0, lx1), (margin, margin + 60 - 1), "left (book_styles={book_styles})");

                // Standalone wide image fits strictly inside [margin, w - margin).
                let (wx0, wx1) = x_bounds(&rgba, w, h, wide_rgb);
                assert_eq!((wx0, wx1), (margin, w - margin - 1), "wide (book_styles={book_styles})");

                // Centered standalone image stays centered when book styles are on.
                if book_styles == 1 {
                    let (cx0, cx1) = x_bounds(&rgba, w, h, center_rgb);
                    assert_eq!((cx0, cx1), (90, 149), "center (book_styles=1)");
                }

                // Inline image alongside text keeps normal paragraph indentation.
                let (ix0, _) = x_bounds(&rgba, w, h, inline_rgb);
                assert!(ix0 >= margin + 16, "inline image lost indent: ix0={ix0} (book_styles={book_styles})");
            }

            verso_cre_free(doc);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Only a paragraph that follows another gets the Paragraphs indent, and
    /// no indent (the setting's or the book's) moves a centered or
    /// right-aligned line; Spaced puts `paragraph_spacing` between them.
    /// Each paragraph starts with a swatch to measure.
    #[test]
    fn paragraph_indent_skips_first_and_centered_paragraphs() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let dir = std::env::temp_dir().join(format!("verso-cre-para-indent-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let colors: [[u8; 3]; 6] =
            [[220, 40, 40], [40, 180, 40], [40, 80, 220], [200, 150, 20], [150, 40, 200], [20, 170, 170]];
        for (i, rgb) in colors.iter().enumerate() {
            std::fs::write(dir.join(format!("s{i}.png")), valid_rgb_png(16, 16, *rgb)).unwrap();
        }
        // s0: first paragraph; s1: one after it; s2/s3: centered, the book's
        // indent on s3 only; s4/s5: right-aligned, likewise.
        let html = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>"#,
            r#"html, body { margin: 0; padding: 0; background: #ffffff; } p { text-indent: 0; margin: 0; }"#,
            r#".c { text-align: center; } .r { text-align: right; } .i { text-indent: 3em; }"#,
            r#"</style></head><body>"#,
            r#"<h2>Title</h2>"#,
            r#"<p><img src="s0.png"/> one</p>"#,
            r#"<p><img src="s1.png"/> two</p>"#,
            r#"<p class="c"><img src="s2.png"/> mid</p>"#,
            r#"<p class="c i"><img src="s3.png"/> mid</p>"#,
            r#"<p class="r"><img src="s4.png"/> end</p>"#,
            r#"<p class="r i"><img src="s5.png"/> end</p>"#,
            r#"</body></html>"#,
        );
        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let cdir = CString::new(dir.to_str().unwrap()).unwrap();
        let cname = CString::new("para.xhtml").unwrap();
        let clang = CString::new("en").unwrap();
        let cface = CString::new("serif").unwrap();

        // A swatch's top left corner.
        let corner = |buf: &[u8], w: i32, h: i32, target: [u8; 3]| -> (i32, i32) {
            (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    let i = ((y * w + x) * 4) as usize;
                    (0..3).all(|c| (buf[i + c] as i32 - target[c] as i32).abs() <= 4)
                })
                .unwrap_or_else(|| panic!("missing swatch {target:?}"))
        };

        unsafe {
            let (w, h, margin) = (300, 600, 20);
            let doc = verso_cre_new(w, h, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cdir.as_ptr(),
                    cname.as_ptr(),
                    clang.as_ptr()
                ),
                0
            );
            // Book, Indent, Spaced, Both, then Spaced with wider gaps.
            let mut spaced_gaps = Vec::new();
            for (paragraphs, paragraph_spacing) in [(0, 60), (1, 60), (2, 60), (3, 60), (2, 100), (2, 200)] {
                let typo = VersoCreTypography {
                    face: cface.as_ptr(),
                    px: 20,
                    line_spacing: 120,
                    margin,
                    top: 10,
                    bottom: 10,
                    alignment: 0,
                    publisher: 1,
                    weight: 400,
                    two_pages: 0,
                    gamma_index: 15,
                    word_spacing: 100,
                    paragraphs,
                    paragraph_spacing,
                    hyphenate: 0,
                    book_styles: 1,
                    book_margins: 1,
                    book_line_spacing: 1,
                    text_to_footer: 0,
                };
                assert_eq!(verso_cre_typography(doc, &typo), 0);
                let mut rgba = vec![0u8; (w * h * 4) as usize];
                assert_eq!(verso_cre_draw_rgba(doc, rgba.as_mut_ptr(), w, h, w * 4, 0), 0);
                let (x, y): (Vec<i32>, Vec<i32>) = colors.iter().map(|c| corner(&rgba, w, h, *c)).unzip();
                if paragraphs == 2 {
                    spaced_gaps.push(y[1] - y[0]);
                }

                assert_eq!(x[0], margin, "first paragraph stays flush (paragraphs={paragraphs})");
                let indents = paragraphs == 1 || paragraphs == 3;
                assert_eq!(x[1] > margin, indents, "a following paragraph is indented (paragraphs={paragraphs})");
                assert_eq!(x[3], x[2], "centered line ignores the indent (paragraphs={paragraphs})");
                assert_eq!(x[5], x[4], "right-aligned line ignores the indent (paragraphs={paragraphs})");
            }
            assert!(spaced_gaps.is_sorted() && spaced_gaps[0] < spaced_gaps[2], "gaps grow: {spaced_gaps:?}");
            verso_cre_free(doc);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With the book's line spacing off, a paragraph with its own line height
    /// is spaced like one without. Each starts with a swatch to measure.
    #[test]
    fn book_line_spacing_off_ignores_the_books_line_heights() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let dir = std::env::temp_dir().join(format!("verso-cre-line-spacing-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let colors: [[u8; 3]; 4] = [[220, 40, 40], [40, 180, 40], [40, 80, 220], [200, 150, 20]];
        for (i, rgb) in colors.iter().enumerate() {
            std::fs::write(dir.join(format!("s{i}.png")), valid_rgb_png(8, 8, *rgb)).unwrap();
        }
        let html = concat!(
            r#"<?xml version="1.0" encoding="utf-8"?>"#,
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>"#,
            r#"html, body { margin: 0; padding: 0; background: #ffffff; } p { text-indent: 0; margin: 0; }"#,
            r#".own { line-height: 2 !important; }"#,
            r#"</style></head><body>"#,
            r#"<p class="own"><img src="s0.png"/> one</p><p class="own"><img src="s1.png"/> two</p>"#,
            r#"<p><img src="s2.png"/> three</p><p><img src="s3.png"/> four</p>"#,
            r#"</body></html>"#,
        );
        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let cdir = CString::new(dir.to_str().unwrap()).unwrap();
        let cname = CString::new("lines.xhtml").unwrap();
        let clang = CString::new("en").unwrap();
        let cface = CString::new("serif").unwrap();

        unsafe {
            let (w, h) = (300, 600);
            let doc = verso_cre_new(w, h, 96);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cdir.as_ptr(),
                    cname.as_ptr(),
                    clang.as_ptr()
                ),
                0
            );
            // The height of a line with the book's line height, and without.
            let line_heights = |book_line_spacing| {
                let typo = VersoCreTypography {
                    face: cface.as_ptr(),
                    px: 20,
                    line_spacing: 120,
                    margin: 20,
                    top: 10,
                    bottom: 10,
                    alignment: 0,
                    publisher: 1,
                    weight: 400,
                    two_pages: 0,
                    gamma_index: 15,
                    word_spacing: 100,
                    paragraphs: 0,
                    paragraph_spacing: 60,
                    hyphenate: 0,
                    book_styles: 1,
                    book_margins: 1,
                    book_line_spacing,
                    text_to_footer: 0,
                };
                assert_eq!(verso_cre_typography(doc, &typo), 0);
                let mut rgba = vec![0u8; (w * h * 4) as usize];
                assert_eq!(verso_cre_draw_rgba(doc, rgba.as_mut_ptr(), w, h, w * 4, 0), 0);
                let y = colors.map(|c| {
                    let found = rgba.as_chunks::<4>().0.iter().position(|p| (0..3).all(|i| p[i].abs_diff(c[i]) <= 4));
                    found.unwrap_or_else(|| panic!("missing swatch {c:?}")) as i32 / w
                });
                (y[1] - y[0], y[3] - y[2])
            };
            let (own, plain) = line_heights(1);
            assert!(own > plain, "the book's line height applies: {own} {plain}");
            assert_eq!(line_heights(0), (plain, plain), "every line follows the font");
            verso_cre_free(doc);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Literata page of generated paragraphs, laid out for a Paperwhite 2.
    /// The hinting mode is the engine's, so it is set per call.
    fn hinting_doc(hinting: Option<c_int>) -> *mut VersoCreDoc {
        let words = ["river", "lantern", "harbour", "quietly", "morning", "stone", "letter", "window", "silver", "o"];
        let mut html = String::from("<html><head><title>Hinting</title></head><body>");
        for p in 0..60usize {
            html.push_str("<p>");
            for w in 0..(30 + p * 7 % 90) {
                html.push_str(words[(w * 7 + p) % words.len()]);
                html.push(' ');
            }
            html.push_str("</p>");
        }
        html.push_str("</body></html>");
        let css =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/crengine/cr3gui/data/epub.css");
        let ccss = CString::new(css.to_str().unwrap()).unwrap();
        let (dir, name, lang, face) = (c"/tmp", c"hinting.xhtml", c"en", c"Literata");
        unsafe {
            let doc = verso_cre_new(758, 1024, 212);
            assert!(!doc.is_null());
            if let Some(mode) = hinting {
                verso_cre_set_hinting(doc, mode);
            }
            assert_eq!(verso_cre_set_stylesheet_file(doc, ccss.as_ptr()), 0);
            let typo = VersoCreTypography {
                face: face.as_ptr(),
                px: 29,
                line_spacing: 100,
                margin: 60,
                top: 60,
                bottom: 60,
                alignment: 2,
                publisher: 0,
                weight: 400,
                two_pages: 0,
                gamma_index: 15,
                word_spacing: 100,
                paragraphs: 0,
                paragraph_spacing: 60,
                hyphenate: 1,
                book_styles: 1,
                book_margins: 1,
                book_line_spacing: 1,
                text_to_footer: 0,
            };
            assert_eq!(verso_cre_typography(doc, &typo), 0);
            let rc = verso_cre_load_html(
                doc,
                html.as_ptr().cast(),
                html.len() as c_int,
                dir.as_ptr(),
                name.as_ptr(),
                lang.as_ptr(),
            );
            assert_eq!(rc, 0);
            verso_cre_render(doc);
            doc
        }
    }

    /// Puts the engine's shared hinting mode back, even when a test fails
    /// (without asserting: it may run while a panic unwinds).
    struct AutohintAgain;
    impl Drop for AutohintAgain {
        fn drop(&mut self) {
            unsafe {
                let doc = verso_cre_new(758, 1024, 212);
                if !doc.is_null() {
                    verso_cre_set_hinting(doc, 2);
                    verso_cre_free(doc);
                }
            }
        }
    }

    /// The reason a hinting change only redraws: crengine hints up and down
    /// only and measures widths from the outlines, so no page starts elsewhere
    /// (`hinting_check` runs the wider matrix: other fonts, shaping, weights).
    #[test]
    fn hinting_mode_moves_no_page_break() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let _reset = AutohintAgain;
        let starts = |hinting| unsafe {
            let doc = hinting_doc(Some(hinting));
            let mut pos = vec![0 as c_char; 4096];
            let starts: Vec<String> = (0..verso_cre_page_count(doc))
                .map(|page| {
                    verso_cre_go_to_page(doc, page);
                    let mut info = VersoCrePageInfo::default();
                    assert_eq!(verso_cre_page_info(doc, std::ptr::null(), pos.as_mut_ptr(), 4096, &mut info), 0);
                    std::ffi::CStr::from_ptr(pos.as_ptr()).to_string_lossy().into_owned()
                })
                .collect();
            verso_cre_free(doc);
            starts
        };
        let (auto, own) = (starts(2), starts(1));
        assert!(auto.len() > 5, "{} pages", auto.len());
        assert_eq!(auto, own);
    }

    /// The mode is the font manager's, not the view's: a book opened later
    /// keeps what the reader chose.
    #[test]
    fn hinting_mode_survives_the_next_doc() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let _reset = AutohintAgain;
        let draw = |doc| unsafe {
            let mut buf = vec![255u8; 758 * 1024];
            verso_cre_go_to_page(doc, 1);
            assert_eq!(verso_cre_draw(doc, buf.as_mut_ptr(), 758, 1024, 758, 0), 0);
            buf
        };
        unsafe {
            let first = hinting_doc(Some(1));
            let own = draw(first);
            verso_cre_free(first);
            // Opened as the app opens a book: no hinting call of its own.
            let next = hinting_doc(None);
            assert!(draw(next) == own, "a new doc reset the hinting mode");
            verso_cre_set_hinting(next, 2);
            assert_ne!(draw(next), own, "the two modes draw alike");
            verso_cre_free(next);
        }
    }

    // ---- Two pages as one screen (Phase 1 of the two-page plan) ----

    fn two_typo(face: *const c_char, two: c_int) -> VersoCreTypography {
        VersoCreTypography {
            face,
            px: 28,
            line_spacing: 120,
            margin: 40,
            top: 40,
            bottom: 40,
            alignment: 0,
            publisher: 0,
            weight: 400,
            two_pages: two,
            gamma_index: 15,
            word_spacing: 100,
            paragraphs: 0,
            paragraph_spacing: 60,
            hyphenate: 0,
            book_styles: 1,
            book_margins: 0,
            book_line_spacing: 1,
            text_to_footer: 0,
        }
    }

    fn two_get<F: Fn(*mut c_char, c_int) -> c_int>(f: F) -> String {
        let mut buf = vec![0u8; 16384];
        let n = f(buf.as_mut_ptr().cast(), 16384);
        if n <= 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buf[..(n as usize).min(16383)]).into_owned()
    }

    fn two_book_html() -> String {
        let words = ["alpha", "bravo", "cedar", "delta", "ember", "flint", "garnet", "harbor", "indigo", "juniper"];
        let mut html = String::from("<html><head><title>Probe</title></head><body>");
        let mut idx = 0;
        for ch in 0..3 {
            html.push_str(&format!("<h1>Chapter {ch}</h1>"));
            for _ in 0..15 {
                html.push_str(&format!("<p>tok{idx} "));
                for w in 0..(25 + (idx * 7) % 45) {
                    html.push_str(words[(idx + w) % words.len()]);
                    html.push(' ');
                }
                if idx % 7 == 3 {
                    html.push_str(&format!("<a href=\"#target\">linktok{idx}</a> "));
                }
                if idx % 7 == 5 {
                    html.push_str("<img src=\"sw.png\" width=\"60\" height=\"60\"/> ");
                }
                html.push_str("</p>");
                idx += 1;
            }
        }
        html.push_str("<p id=\"target\">targetpara landing words alpha bravo cedar delta ember flint garnet harbor indigo juniper alpha bravo cedar delta ember flint.</p></body></html>");
        html
    }

    fn two_breaks_html(n: usize) -> String {
        let mut html = String::from("<html><head><title>Breaks</title></head><body>");
        for i in 0..n {
            html.push_str(&format!(
                "<p style=\"page-break-after: always;\">brk{i} alpha bravo cedar words here now.</p>"
            ));
        }
        html.push_str("</body></html>");
        html
    }

    fn two_open_html(html: &str, dir: &std::path::Path, face: &CString, css: &CString, two: c_int) -> *mut VersoCreDoc {
        unsafe {
            let doc = verso_cre_new(1200, 800, 200);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, css.as_ptr()), 0);
            assert_eq!(verso_cre_typography(doc, &two_typo(face.as_ptr(), two)), 0);
            let (cd, cn, cl) = (
                CString::new(dir.to_str().unwrap()).unwrap(),
                CString::new("two.xhtml").unwrap(),
                CString::new("en").unwrap(),
            );
            assert_eq!(
                verso_cre_load_html(
                    doc,
                    html.as_ptr().cast(),
                    html.len() as c_int,
                    cd.as_ptr(),
                    cn.as_ptr(),
                    cl.as_ptr()
                ),
                0
            );
            verso_cre_render(doc);
            doc
        }
    }

    fn two_open_file(path: &str, css_path: &str, face: &CString, two: c_int) -> *mut VersoCreDoc {
        unsafe {
            let doc = verso_cre_new(1200, 800, 200);
            assert!(!doc.is_null());
            assert_eq!(verso_cre_set_stylesheet_file(doc, CString::new(css_path).unwrap().as_ptr()), 0);
            assert_eq!(verso_cre_typography(doc, &two_typo(face.as_ptr(), two)), 0);
            assert_eq!(verso_cre_load(doc, CString::new(path).unwrap().as_ptr(), std::ptr::null()), 0);
            verso_cre_render(doc);
            doc
        }
    }

    fn two_info(doc: *mut VersoCreDoc, s: c_int) -> (VersoCrePageInfo, String) {
        unsafe {
            assert_eq!(verso_cre_go_to_page(doc, s), 0, "go to screen {s}");
            let mut inf = VersoCrePageInfo::default();
            let mut buf = vec![0u8; 4096];
            assert_eq!(verso_cre_page_info(doc, std::ptr::null(), buf.as_mut_ptr().cast(), 4096, &mut inf), 0);
            let pos = String::from_utf8_lossy(&buf[..(inf.position_len.max(0) as usize).min(4095)]).into_owned();
            (inf, pos)
        }
    }

    fn two_opening(doc: *mut VersoCreDoc, start: Option<&CString>, max: c_int) -> (c_int, String) {
        unsafe {
            let r = verso_cre_page_opening(doc, start.map_or(std::ptr::null(), |c| c.as_ptr()), max);
            let t = two_get(|b, l| verso_cre_page_opening_text(doc, VERSO_CRE_OPENING_TEXT, b, l));
            (r, t)
        }
    }

    fn two_search(doc: *mut VersoCreDoc, q: &str, max_ms: c_int) -> (Vec<(String, String, c_int)>, c_int, c_int) {
        unsafe {
            assert_eq!(verso_cre_search_start(doc, CString::new(q).unwrap().as_ptr()), 0);
            let (mut hits, mut steps) = (Vec::new(), 0);
            loop {
                let n = verso_cre_search_step(doc, max_ms);
                steps += 1;
                for i in 0..n {
                    let st = two_get(|b, l| verso_cre_search_hit(doc, i, VERSO_CRE_HIT_START, b, l));
                    let en = two_get(|b, l| verso_cre_search_hit(doc, i, VERSO_CRE_HIT_END, b, l));
                    let pg = verso_cre_search_hit(doc, i, VERSO_CRE_HIT_PAGE, std::ptr::null_mut(), 0);
                    hits.push((st, en, pg));
                }
                let mut sp = -1;
                if verso_cre_search_state(doc, &mut sp) != 0 {
                    return (hits, steps, sp);
                }
                assert!(steps < 500, "search for {q} never finished");
            }
        }
    }

    fn two_rects(doc: *mut VersoCreDoc) -> Vec<VersoCreRect> {
        unsafe {
            let n = verso_cre_selection_rects(doc, std::ptr::null_mut(), 0);
            if n <= 0 {
                return vec![];
            }
            let mut v = vec![VersoCreRect::default(); n as usize];
            let m = verso_cre_selection_rects(doc, v.as_mut_ptr(), n);
            v.truncate(m.max(0) as usize);
            v
        }
    }

    fn two_toc_pages(doc: *mut VersoCreDoc) -> Vec<c_int> {
        unsafe {
            let n = verso_cre_toc_count(doc);
            loop {
                if verso_cre_toc_resolve(doc, 0, 1000) != 0 {
                    break;
                }
            }
            (0..n).map(|i| verso_cre_toc_entry(doc, i, VERSO_CRE_TOC_PAGE, std::ptr::null_mut(), 0)).collect()
        }
    }

    fn two_pagemap_pages(doc: *mut VersoCreDoc) -> Vec<c_int> {
        unsafe {
            let n = verso_cre_pagemap_count(doc);
            (0..n).map(|i| verso_cre_pagemap_entry(doc, i, VERSO_CRE_PAGEMAP_PAGE, std::ptr::null_mut(), 0)).collect()
        }
    }

    /// A page takes a line when only its blank half-leading doesn't fit, and
    /// a forced break after such a line adds no empty page.
    #[test]
    fn text_to_footer_hangs_only_the_blank_part_of_the_last_line() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let face = CString::new("Literata").unwrap();
        let name = CString::new("a.html").unwrap();
        let dir = CString::new(std::env::temp_dir().to_str().unwrap()).unwrap();
        // Screens for two chapters of eight one-line paragraphs (a picture
        // line can't hang), at a bottom margin of `bottom`.
        let pages = |line: &str, bottom: c_int, on: c_int| unsafe {
            let chapter = format!("<div>{}</div>", format!("<p>{line}</p>").repeat(8));
            let html = format!(
                "<html><head><style>p {{ margin: 0; text-indent: 0 }} div + div {{ page-break-before: always }}\
                 </style></head><body>{chapter}{chapter}</body></html>"
            );
            let doc = verso_cre_new(600, 800, 300);
            let typo = VersoCreTypography {
                px: 40,
                line_spacing: 150,
                bottom,
                text_to_footer: on,
                ..two_typo(face.as_ptr(), 0)
            };
            assert_eq!(verso_cre_typography(doc, &typo), 0);
            let (data, len) = (html.as_ptr().cast(), html.len() as c_int);
            assert_eq!(verso_cre_load_html(doc, data, len, dir.as_ptr(), name.as_ptr(), std::ptr::null()), 0);
            verso_cre_render(doc);
            let n = verso_cre_page_count(doc);
            verso_cre_free(doc);
            n
        };
        // The largest bottom margin at which each chapter still fits a page.
        let fits = |line: &str, on: c_int| {
            let (mut yes, mut no) = (40, 500);
            while no - yes > 1 {
                let b = (yes + no) / 2;
                if pages(line, b, on) == 2 { yes = b } else { no = b }
            }
            yes
        };
        let hang = fits("Hpxg", 1) - fits("Hpxg", 0);
        // Half of what 150% spacing adds to Literata's own line height (about
        // 1.5 em), give or take rounding.
        assert!((12..=17).contains(&hang), "hung {hang} px");
        let boxed = "<span style=\"display: inline-block\">Hpxg</span>";
        assert_eq!(fits(boxed, 1), fits(boxed, 0), "only plain text hangs");
    }

    /// With the switch on, the book's `orphans` and `widows` don't push lines
    /// to the next page, also when it is turned on in an open book.
    #[test]
    fn text_to_footer_ignores_orphans_and_widows() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let face = CString::new("Literata").unwrap();
        let name = CString::new("a.html").unwrap();
        let dir = CString::new(std::env::temp_dir().to_str().unwrap()).unwrap();
        // Pages for 40 three-line paragraphs that keep `lines` together, with
        // the switch off, then on.
        let pages = |lines: c_int| unsafe {
            let html = format!(
                "<html><head><style>body {{ orphans: {lines}; widows: {lines} }} p {{ margin: 0; text-indent: 0 }}\
                 </style></head><body>{}</body></html>",
                "<p>One<br/>two<br/>three</p>".repeat(40)
            );
            let doc = verso_cre_new(600, 800, 300);
            let typo = |on| VersoCreTypography { px: 40, text_to_footer: on, ..two_typo(face.as_ptr(), 0) };
            assert_eq!(verso_cre_typography(doc, &typo(0)), 0);
            let (data, len) = (html.as_ptr().cast(), html.len() as c_int);
            assert_eq!(verso_cre_load_html(doc, data, len, dir.as_ptr(), name.as_ptr(), std::ptr::null()), 0);
            verso_cre_render(doc);
            let off = verso_cre_page_count(doc);
            assert_eq!(verso_cre_typography(doc, &typo(1)), 0);
            verso_cre_render(doc);
            let on = verso_cre_page_count(doc);
            verso_cre_free(doc);
            (off, on)
        };
        let (kept, filled) = pages(3);
        let (free_off, free_on) = pages(1);
        assert!(kept > free_off, "the rule holds lines back with the switch off: {kept} and {free_off}");
        assert_eq!(filled, free_on, "the switch fills those pages");
    }

    /// One paragraph per internal page (page breaks), so the internal count
    /// is known exactly: screens are its ceiling half, and an odd count
    /// leaves the last screen with only its left page.
    #[test]
    fn two_pages_halve_the_count_and_last_screen_may_be_single() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let dir = std::env::temp_dir().join(format!("verso-cre-two-breaks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let css = CString::new(root.join("third_party/crengine/cr3gui/data/epub.css").to_str().unwrap()).unwrap();
        let face = CString::new("Literata").unwrap();
        unsafe {
            for (n, screens) in [(24usize, 12), (25, 13)] {
                let doc = two_open_html(&two_breaks_html(n), &dir, &face, &css, 0);
                assert_eq!(verso_cre_page_count(doc), n as c_int, "one page per break");
                verso_cre_free(doc);
                let doc = two_open_html(&two_breaks_html(n), &dir, &face, &css, 1);
                assert_eq!(verso_cre_page_count(doc), screens, "screens halve the internal count");
                assert_eq!(verso_cre_pages(doc, std::ptr::null_mut(), std::ptr::null_mut(), 0), screens);
                for s in 0..screens {
                    let (inf, _) = two_info(doc, s);
                    assert_eq!(inf.page, s);
                    assert_eq!(verso_cre_current_page(doc), s, "screen {s} reads back");
                }
                let (_, last_text) = two_opening(doc, None, 200);
                if n % 2 == 0 {
                    assert!(
                        last_text.contains(&format!("brk{}", n - 2)),
                        "last screen starts at its left page: {last_text:?}"
                    );
                    assert!(
                        last_text.contains(&format!("brk{} ", n - 1)) || last_text.contains(&format!("brk{}", n - 1)),
                        "last screen runs to its right page's end: {last_text:?}"
                    );
                } else {
                    assert!(
                        last_text.starts_with(&format!("brk{} ", n - 1)),
                        "odd last screen is its single left page: {last_text:?}"
                    );
                    assert!(
                        !last_text.contains(&format!("brk{} ", n - 2)),
                        "no page bleeds into the last screen: {last_text:?}"
                    );
                }
                // Past the end is the last screen, from its left page.
                verso_cre_go_to_page(doc, screens);
                assert_eq!(two_opening(doc, None, 200).1, last_text);
                let (hits, _, searched) = two_search(doc, &format!("brk{} ", n - 1), 1000);
                assert_eq!(hits[0].2, screens - 1, "search reports screens");
                assert_eq!(searched, screens);
                if n % 2 == 1 {
                    // Dragging a selection into the blank right half of the
                    // odd last screen pulls the point into its left page
                    // (there is no right page to map to).
                    let (st, en, pg) = hits[0].clone();
                    let (cs, ce) = (CString::new(st).unwrap(), CString::new(en).unwrap());
                    assert_eq!(verso_cre_select(doc, pg, 2, 0, 0, cs.as_ptr(), ce.as_ptr()), 1);
                    assert_eq!(
                        verso_cre_select(doc, pg, 1, 1150, 700, cs.as_ptr(), ce.as_ptr()),
                        1,
                        "extend into the blank right half"
                    );
                    let rr = two_rects(doc);
                    assert!(
                        !rr.is_empty() && rr.iter().all(|r| r.right <= 600),
                        "pulled into the left page: {:?}",
                        rr.iter().map(|r| r.right).collect::<Vec<_>>()
                    );
                }
                verso_cre_free(doc);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A screen is non-linear only when both its pages are: the app skips
    /// non-linear screens, so one with main text on its right page must be main.
    #[test]
    fn two_pages_with_main_text_on_either_page_are_main() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let dir = std::env::temp_dir();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let css = CString::new(root.join("third_party/crengine/cr3gui/data/epub.css").to_str().unwrap()).unwrap();
        let face = CString::new("Literata").unwrap();
        let page = |i: usize| format!("<p style=\"page-break-after: always\">brk{i} alpha bravo cedar.</p>");
        let notes = |pages: std::ops::Range<usize>| {
            format!("<div style=\"-cr-hint: non-linear\">{}</div>", pages.map(page).collect::<String>())
        };
        // Screens: notes + main, main + notes, notes + notes, main alone.
        let body = [notes(0..1), page(1), page(2), notes(3..6), page(6)].concat();
        let html = format!("<html><head><title>Flows</title></head><body>{body}</body></html>");
        unsafe {
            for (two, main) in
                [(0, vec![false, true, true, false, false, false, true]), (1, vec![true, true, false, true])]
            {
                let doc = two_open_html(&html, &dir, &face, &css, two);
                let mut flows = vec![0u16; main.len()];
                let n = verso_cre_pages(doc, std::ptr::null_mut(), flows.as_mut_ptr(), main.len() as c_int);
                assert_eq!(n as usize, main.len());
                assert_eq!(flows.iter().map(|&f| f == 0).collect::<Vec<_>>(), main, "{flows:?}");
                verso_cre_free(doc);
            }
        }
    }

    /// A screen's range runs from its left page's start to its right page's
    /// end: offsets advance screen by screen, going to a screen reads back,
    /// a selection can cross the gutter, a highlight on the right page (and
    /// across it) belongs to that screen only, a bookmark on the right page
    /// gets its opening words, links and images are found on the right page,
    /// search slices by screens and ends at the last one, and a 1->2
    /// relayout keeps the reading position's text on screen.
    #[test]
    fn two_pages_screen_ranges_cover_both_pages() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let dir = std::env::temp_dir().join(format!("verso-cre-two-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sw.png"), valid_rgb_png(60, 60, [200, 30, 30])).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let css = CString::new(root.join("third_party/crengine/cr3gui/data/epub.css").to_str().unwrap()).unwrap();
        let face = CString::new("Literata").unwrap();
        let html = two_book_html();
        unsafe {
            let doc = two_open_html(&html, &dir, &face, &css, 0);
            let one_count = verso_cre_page_count(doc);
            assert!(one_count > 8);
            let (_, pos3) = two_info(doc, 3);
            let pos_off = verso_cre_text_offset(doc, CString::new(pos3.clone()).unwrap().as_ptr());
            // Toggle after load: the position's text stays on the current screen.
            assert_eq!(verso_cre_typography(doc, &two_typo(face.as_ptr(), 1)), 0);
            let screens = verso_cre_page_count(doc);
            assert_eq!(verso_cre_pages(doc, std::ptr::null_mut(), std::ptr::null_mut(), 0), screens);
            let cur = verso_cre_current_page(doc);
            let mut offs = Vec::new();
            let mut positions = Vec::new();
            let mut last_opening = String::new();
            for s in 0..screens {
                let (inf, pos) = two_info(doc, s);
                assert_eq!(inf.page, s);
                assert_eq!(verso_cre_current_page(doc), s, "screen {s} reads back");
                offs.push(inf.text_offset);
                positions.push(pos);
                if s == screens - 1 {
                    last_opening = two_opening(doc, None, 60).1;
                }
            }
            assert_eq!(offs[0], 0);
            assert!(offs.windows(2).all(|w| w[0] < w[1]), "screen starts advance: {offs:?}");
            assert!(
                offs[cur as usize] <= pos_off && (cur as usize + 1 >= offs.len() || pos_off < offs[cur as usize + 1]),
                "relayout kept position text (off {pos_off}) on screen {cur}: {offs:?}"
            );
            assert!(*offs.last().unwrap() < verso_cre_text_length(doc));
            // The last screen's range is its own, asked while elsewhere.
            verso_cre_go_to_page(doc, 0);
            let (_, from_elsewhere) =
                two_opening(doc, Some(&CString::new(positions.last().unwrap().clone()).unwrap()), 60);
            assert_eq!(from_elsewhere, last_opening, "last screen opening seen from screen 0");

            // Find a left->right pair of word tokens on one screen.
            let mid = 600; // half of the 1200px screen
            let mut pair: Option<(c_int, String, String, String, String)> = None;
            let mut prev: Option<(String, String, c_int)> = None;
            for idx in 0..20 {
                let (hits, _, _) = two_search(doc, &format!("tok{idx} "), 1000);
                let Some((st, en, pg)) = hits.into_iter().next() else { continue };
                let (cs, ce) = (CString::new(st.clone()).unwrap(), CString::new(en.clone()).unwrap());
                assert_eq!(verso_cre_select(doc, pg, 2, 0, 0, cs.as_ptr(), ce.as_ptr()), 1, "geometry select tok{idx}");
                let rr = two_rects(doc);
                assert!(!rr.is_empty(), "tok{idx} has geometry");
                if rr[0].left >= mid
                    && let Some((pst, pen, ppg)) = &prev
                    && *ppg == pg
                {
                    pair = Some((pg, pst.clone(), pen.clone(), st.clone(), en.clone()));
                    break;
                }
                prev = if rr[0].left < mid { Some((st, en, pg)) } else { None };
            }
            let (page, a_start, _a_end, b_start, b_end) = pair.expect("a left->right token pair on one screen");
            let (cs, ce) = (CString::new(a_start.clone()).unwrap(), CString::new(b_end.clone()).unwrap());
            assert_eq!(verso_cre_select(doc, page, 2, 0, 0, cs.as_ptr(), ce.as_ptr()), 1);
            let ends = verso_cre_selection_text(doc, VERSO_CRE_SELECTION_ENDPOINTS, std::ptr::null_mut(), 0);
            assert_eq!(ends & 3, 3, "both handles visible on the screen (bits {ends:b})");
            assert_eq!(verso_cre_selection_text(doc, VERSO_CRE_SELECTION_PAGE, std::ptr::null_mut(), 0), page);
            let rr = two_rects(doc);
            assert!(
                rr.iter().any(|r| r.left < mid) && rr.iter().any(|r| r.left >= mid),
                "rects on both pages: {:?}",
                rr.iter().map(|r| r.left).collect::<Vec<_>>()
            );

            // Highlight across the gutter belongs to this screen only.
            assert_eq!(verso_cre_annotation_clear(doc), 0);
            assert!(verso_cre_annotation_check(doc, cs.as_ptr(), ce.as_ptr()) > 0);
            let mut last = -1;
            assert_eq!(verso_cre_annotation_keep(doc, 77, 1, &mut last, std::ptr::null_mut()), page);
            assert_eq!(last, page);
            assert_eq!(verso_cre_annotation_finish(doc), 0);
            let page_ids = |p: c_int| -> Vec<c_int> {
                let mut ids = vec![0i32; 32];
                let n = verso_cre_annotation_page(doc, p, ids.as_mut_ptr(), std::ptr::null_mut(), 32);
                ids.truncate(n.max(0) as usize);
                ids
            };
            assert!(page_ids(page).contains(&77), "highlight listed on its screen");
            if page + 1 < screens {
                assert!(!page_ids(page + 1).contains(&77), "highlight not on the next screen");
            }
            verso_cre_go_to_page(doc, page);
            let mut kept = vec![0i32; 32];
            let mut ids = vec![0i32; 32];
            let n = verso_cre_annotation_page(doc, page, ids.as_mut_ptr(), kept.as_mut_ptr(), 32);
            let kid = (0..n.max(0)).find(|&j| ids[j as usize] == 77).map(|j| kept[j as usize]).expect("kept index");
            assert!(verso_cre_annotation_geometry(doc, page, kid) > 0);
            let gr = two_rects(doc);
            assert!(
                gr.iter().any(|r| r.left < mid) && gr.iter().any(|r| r.left >= mid),
                "highlight draws on both pages: {:?}",
                gr.iter().map(|r| r.left).collect::<Vec<_>>()
            );

            // Opening words from a bookmark on the right page.
            let (_, text) = two_opening(doc, Some(&CString::new(b_start.clone()).unwrap()), 120);
            assert!(text.starts_with("tok"), "opening at right-page bookmark: {text:?}");
            assert!(!text.is_empty());

            // Search slices by screens (max_ms=0: one chunk per step) and ends at the last screen.
            let (hits, steps, searched) = two_search(doc, "targetpara", 0);
            assert!(steps > 1, "zero-ms steps slice the search ({steps} steps)");
            assert_eq!(searched, screens);
            assert!(
                hits.iter().all(|h| h.2 >= 0 && h.2 < screens),
                "hit pages are screens: {:?}",
                hits.iter().map(|h| h.2).collect::<Vec<_>>()
            );
            assert!(hits.iter().any(|h| h.2 == screens - 1), "last-screen hit found");

            // A link and an image on the right page are found and usable.
            let (mut link_ok, mut image_ok) = (false, false);
            for s in 0..screens {
                if !link_ok {
                    let n = verso_cre_page_links(doc, s, std::ptr::null_mut(), std::ptr::null_mut(), 0);
                    if n > 0 {
                        let mut rb = vec![VersoCreRect::default(); n as usize];
                        let mut lb = vec![0i32; n as usize];
                        let m = verso_cre_page_links(doc, s, rb.as_mut_ptr(), lb.as_mut_ptr(), n);
                        for i in 0..m.max(0) {
                            if rb[i as usize].left >= mid {
                                let kind = verso_cre_link(doc, s, lb[i as usize]);
                                let tgt = two_get(|b, l| verso_cre_link_text(doc, VERSO_CRE_LINK_TARGET, b, l));
                                assert_eq!(kind, 2, "right-page link resolves as a jump");
                                assert!(!tgt.is_empty(), "right-page link target");
                                link_ok = true;
                            }
                        }
                    }
                }
                if !image_ok {
                    let n = verso_cre_page_images(doc, s, std::ptr::null_mut(), 0);
                    if n > 0 {
                        let mut rb = vec![VersoCreRect::default(); n as usize];
                        let m = verso_cre_page_images(doc, s, rb.as_mut_ptr(), n);
                        for i in 0..m.max(0) {
                            if rb[i as usize].left >= mid {
                                verso_cre_go_to_page(doc, s);
                                assert!(verso_cre_images(doc) >= 1, "screen image count includes the right page");
                                let (mut w, mut h) = (0, 0);
                                assert_eq!(
                                    verso_cre_image_decode(
                                        doc,
                                        s,
                                        i,
                                        1,
                                        1_000_000,
                                        1_000_000,
                                        &mut w,
                                        &mut h,
                                        std::ptr::null_mut(),
                                        0
                                    ),
                                    0
                                );
                                assert!(w > 0 && h > 0);
                                image_ok = true;
                            }
                        }
                    }
                }
                if link_ok && image_ok {
                    break;
                }
            }
            assert!(link_ok, "a link on a right page");
            assert!(image_ok, "an image on a right page");
            verso_cre_free(doc);

            // Set before load: same screens.
            let doc = two_open_html(&html, &dir, &face, &css, 1);
            assert_eq!(verso_cre_page_count(doc), screens);
            verso_cre_free(doc);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An FB2 cover is internal page 0 with no range: the first screen
    /// starts at its right page, so its opening words are the first text
    /// page's (in one-page mode the cover screen's opening is empty).
    #[test]
    fn two_pages_fb2_cover_screen_starts_at_right_page() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fb2 = root.join("crates/verso/tests/fixtures/tale.fb2");
        let fb2css = root.join("third_party/crengine/cr3gui/data/fb2.css");
        let face = CString::new("Literata").unwrap();
        unsafe {
            let doc = two_open_file(fb2.to_str().unwrap(), fb2css.to_str().unwrap(), &face, 0);
            let (r0, t0) = two_opening(doc, None, 80);
            assert_eq!(r0, 0, "cover screen has no words in one page");
            assert!(t0.is_empty());
            let (_, first_text) = {
                two_info(doc, 1);
                two_opening(doc, None, 80)
            };
            assert!(!first_text.is_empty());
            verso_cre_free(doc);
            let doc = two_open_file(fb2.to_str().unwrap(), fb2css.to_str().unwrap(), &face, 1);
            let (inf, _) = two_info(doc, 0);
            assert_eq!(inf.page, 0);
            let (r2, t2) = two_opening(doc, None, 200);
            assert!(r2 > 0, "cover screen shows its right page's words");
            let head = first_text.lines().next().unwrap_or("");
            assert!(t2.contains(head), "screen 0 starts at its right page ({t2:?} contains {head:?})");
            verso_cre_free(doc);
        }
    }

    /// Contents and publisher page-list pages are screens after a relayout
    /// and when two pages are set before load.
    #[test]
    fn two_pages_toc_and_pagemap_are_screens() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("crates/verso/tests/fixtures/page-list.epub");
        let css = root.join("third_party/crengine/cr3gui/data/epub.css");
        let face = CString::new("Literata").unwrap();
        unsafe {
            let doc = two_open_file(path.to_str().unwrap(), css.to_str().unwrap(), &face, 0);
            let (toc1, pm1) = (two_toc_pages(doc), two_pagemap_pages(doc));
            assert!(!pm1.is_empty() && !toc1.is_empty());
            assert_eq!(verso_cre_typography(doc, &two_typo(face.as_ptr(), 1)), 0);
            let screens = verso_cre_page_count(doc);
            let (toc2, pm2) = (two_toc_pages(doc), two_pagemap_pages(doc));
            assert_ne!(pm2, pm1, "page-list pages follow the layout");
            assert_eq!(pm2[0], 0, "front matter sits on screen 0 in two pages");
            assert_eq!(pm1[0], 1);
            assert!(pm2.iter().all(|&p| p >= 0 && p < screens), "page-list pages are screens: {pm2:?} of {screens}");
            assert!(pm2.windows(2).all(|w| w[0] <= w[1]), "page-list stays ordered: {pm2:?}");
            assert!(toc2.iter().all(|&p| p >= 0 && p < screens), "contents pages are screens: {toc2:?}");
            assert_ne!(toc2, toc1);
            verso_cre_free(doc);
            let doc = two_open_file(path.to_str().unwrap(), css.to_str().unwrap(), &face, 1);
            assert_eq!(verso_cre_page_count(doc), screens);
            assert_eq!(two_pagemap_pages(doc), pm2, "set before load, page-list agrees");
            assert_eq!(two_toc_pages(doc), toc2, "set before load, contents agree");
            verso_cre_free(doc);
        }
    }

    #[test]
    fn every_font_in_scripts_pack_registers_and_fallback_updates_font_hash() {
        let _guard = CRE_LOCK.lock().unwrap();
        init_cre();

        let pack_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/font-packs/scripts");
        let mut font_files: Vec<_> = std::fs::read_dir(&pack_dir)
            .expect("assets/font-packs/scripts exists")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                matches!(
                    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                    Some("ttf" | "otf")
                )
            })
            .collect();
        font_files.sort();
        assert_eq!(font_files.len(), 18, "expected 9 scripts × Regular/Bold in scripts pack");

        for path in &font_files {
            let c = CString::new(path.to_str().unwrap()).unwrap();
            assert_eq!(
                unsafe { verso_cre_register_font(c.as_ptr()) },
                0,
                "scripts pack font failed to register: {}",
                path.display()
            );
        }

        // Setting fallback faces updates GetFallbackFontFaces and changes GetFontListHash.
        let hash_before = unsafe { verso_cre_font_list_hash() };
        let faces = CString::new("Noto Serif Thai|Padauk").unwrap();
        assert_eq!(unsafe { verso_cre_set_fallback_font_faces(faces.as_ptr()) }, 0);
        let mut buf = vec![0u8; 256];
        let n = unsafe { verso_cre_get_fallback_font_faces(buf.as_mut_ptr().cast(), buf.len() as c_int) };
        assert!(n > 0);
        assert_eq!(&buf[..n as usize], b"Noto Serif Thai|Padauk");
        let hash_after = unsafe { verso_cre_font_list_hash() };
        assert_ne!(hash_before, hash_after, "fallback list must fold into font list hash");
    }
}
