//! crengine's document cache across repeated layouts of one book. Its own
//! test binary: crengine's logger and cache folder are per process.

use std::ffi::{CStr, CString, c_char};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crengine_sys::*;

static ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static ROUND: AtomicUsize = AtomicUsize::new(0);

extern "C" fn logger(message: *const c_char) {
    let message = unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned();
    ERRORS.lock().unwrap().push(format!("layout {}: {message}", ROUND.load(Ordering::Relaxed)));
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// A generated book: varied paragraph lengths give layout blocks of varying
/// sizes, so each layout at a new size frees and reallocates blocks in the file.
fn book() -> String {
    let words = ["river", "lantern", "harbour", "quietly", "morning", "stone", "letter", "window", "silver", "orchard"];
    let mut html = String::from("<html><head><title>Churn</title></head><body>");
    let mut seed = 1u32;
    for chapter in 0..6 {
        html.push_str(&format!("<h1>Chapter {chapter}</h1>"));
        for _ in 0..50 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let len = 20 + (seed >> 16) as usize % 160;
            html.push_str("<p>");
            for w in 0..len {
                html.push_str(words[(w * 7 + seed as usize) % words.len()]);
                html.push(' ');
            }
            html.push_str("</p>");
        }
    }
    html.push_str("</body></html>");
    html
}

#[test]
fn relayouts_keep_the_cache_file_valid() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let dir = std::env::temp_dir().join(format!("verso-cache-file-test-{}", std::process::id()));
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    let path = dir.join("book.html");
    std::fs::write(&path, book()).unwrap();
    unsafe {
        verso_cre_set_logger(logger);
        let hyph = format!("{root}/third_party/crengine/cr3gui/data/hyph");
        assert_eq!(verso_cre_init(c(&hyph).as_ptr(), c(cache.to_str().unwrap()).as_ptr(), 64 << 20), 0);
        assert_eq!(verso_cre_register_font(c(&format!("{root}/assets/fonts/Literata-Regular.ttf")).as_ptr()), 0);
        // Before the `writeIndex` fix in build.rs, the 10th layout found a damaged file.
        for round in 0..24 {
            ROUND.store(round, Ordering::Relaxed);
            let doc = verso_cre_new(600, 800, 300);
            verso_cre_set_font_face(doc, c("Literata").as_ptr());
            let px = [30, 34, 38, 42, 46, 50, 36, 44][round % 8];
            verso_cre_set_font_size(doc, px);
            // Every third round lays out two pages wide, set before loading.
            if round % 3 == 2 {
                let face = c("Literata");
                let typo = VersoCreTypography {
                    face: face.as_ptr(),
                    px,
                    line_spacing: 120,
                    margin: 30,
                    top: 30,
                    bottom: 30,
                    alignment: 0,
                    publisher: 0,
                    weight: 400,
                    two_pages: 1,
                    gamma_index: 15,
                    word_spacing: 100,
                    paragraphs: 0,
                    paragraph_spacing: 60,
                    hyphenate: 0,
                    book_styles: 1,
                    book_margins: 1,
                    book_line_spacing: 1,
                    text_to_footer: 0,
                };
                assert_eq!(verso_cre_typography(doc, &typo), 0);
            }
            assert_eq!(verso_cre_load(doc, c(path.to_str().unwrap()).as_ptr(), std::ptr::null()), 0);
            verso_cre_render(doc);
            assert!(verso_cre_page_count(doc) > 0, "round {round}");
            verso_cre_save_cache(doc);
            verso_cre_free(doc);
        }
        // Two pages set before load, reopened from the cache (.cr3): the
        // 1-page cache is rejected by its page width, the 2-page one then
        // reused, and Contents/page-list pages stay screens.
        {
            // crengine only caches books of 30 KB or more (swapToCache in
            // lvdocview.cpp) and the fixture is 17 KB, so this copy is padded
            // past the threshold with trailing zeros, which its zip reader
            // tolerates, and used for the reopen checks below.
            let fixture_path = dir.join("page-list-padded.epub");
            {
                let mut bytes = std::fs::read(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../crates/verso/tests/fixtures/page-list.epub"
                ))
                .unwrap();
                bytes.resize(31_000, 0);
                std::fs::write(&fixture_path, &bytes).unwrap();
            }
            let fixture = fixture_path.to_str().unwrap();
            let css = c(&format!("{root}/third_party/crengine/cr3gui/data/epub.css"));
            let face = c("Literata");
            let typo = |two: i32| VersoCreTypography {
                face: face.as_ptr(),
                px: 28,
                line_spacing: 120,
                margin: 40,
                top: 30,
                bottom: 30,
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
            };
            let pagemap = |doc: *mut VersoCreDoc| -> Vec<i32> {
                let pc = verso_cre_pagemap_count(doc);
                (0..pc)
                    .map(|i| verso_cre_pagemap_entry(doc, i, VERSO_CRE_PAGEMAP_PAGE, std::ptr::null_mut(), 0))
                    .collect()
            };
            let open = |two: i32| -> *mut VersoCreDoc {
                let doc = verso_cre_new(1200, 800, 200);
                assert!(!doc.is_null());
                assert_eq!(verso_cre_set_stylesheet_file(doc, css.as_ptr()), 0);
                assert_eq!(verso_cre_typography(doc, &typo(two)), 0);
                assert_eq!(verso_cre_load(doc, c(fixture).as_ptr(), std::ptr::null()), 0);
                verso_cre_render(doc);
                doc
            };
            let d = open(0);
            let pm1 = pagemap(d);
            assert!(verso_cre_page_count(d) > 0 && !pm1.is_empty());
            verso_cre_save_cache(d);
            verso_cre_free(d);
            let d = open(1);
            assert_eq!(verso_cre_laid_out(d), 1, "the 1-page cache does not fit two pages");
            let count2 = verso_cre_page_count(d);
            let pm2 = pagemap(d);
            assert_eq!(pm2[0], 0);
            assert!(pm2.iter().all(|&x| x >= 0 && x < count2), "{pm2:?} of {count2}");
            assert!(pm2.windows(2).all(|w| w[0] <= w[1]));
            let tc = verso_cre_toc_count(d);
            for i in 0..tc {
                let pg = verso_cre_toc_entry(d, i, VERSO_CRE_TOC_PAGE, std::ptr::null_mut(), 0);
                assert!(pg >= 0 && pg < count2, "toc {i} page {pg} of {count2}");
            }
            verso_cre_save_cache(d);
            verso_cre_free(d);
            let d = open(1);
            assert_eq!(verso_cre_laid_out(d), 0, "the 2-page cache is reused on reopen");
            assert_eq!(verso_cre_page_count(d), count2);
            assert_eq!(pagemap(d), pm2);
            verso_cre_free(d);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let errors = ERRORS.lock().unwrap();
    let damaged: Vec<_> = errors.iter().filter(|m| m.contains("CRC doesn't match")).collect();
    assert!(damaged.is_empty(), "cache file damaged: {damaged:?}");
}
