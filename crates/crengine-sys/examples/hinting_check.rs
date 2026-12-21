//! Checks that the font hinting mode never moves text: each book is laid out
//! fresh in the autohinter (2) and in the font's own hinting (1), for every
//! font face given, shaping mode, weight and screen, and both must give the
//! same page count and the same start of every page. Then switches the mode on
//! an open book and checks the next draw reuses the layout, timed against a
//! contrast change. Exits 1 on any difference.
//!
//!   hinting_check BOOK.epub... FONT.ttf...
//!
//! Books are files that don't end in .ttf or .otf; every face registered is
//! tried. Env: VERSO_CRE_DATA (epub.css, hyph; the default is this checkout's,
//! so set it on a device), VERSO_CHECK_QUICK (one shaping mode, one weight and
//! one screen: the first of each), VERSO_CHECK_MODE=1|2 (lay out in that mode
//! only and print its numbers, to compare two processes by hand).

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::time::Instant;

use crengine_sys::*;

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// FNV-1a over every page's start position and text offset.
fn page_starts(doc: *mut VersoCreDoc) -> (i32, u64) {
    let mut hash = 0xcbf29ce484222325u64;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            hash = (hash ^ *b as u64).wrapping_mul(0x100000001b3);
        }
    };
    unsafe {
        let pages = verso_cre_page_count(doc);
        let mut pos = vec![0 as c_char; 4096];
        for page in 0..pages {
            verso_cre_go_to_page(doc, page);
            let mut info = VersoCrePageInfo::default();
            assert_eq!(verso_cre_page_info(doc, std::ptr::null(), pos.as_mut_ptr(), 4096, &mut info), 0);
            eat(CStr::from_ptr(pos.as_ptr()).to_bytes());
            eat(&info.text_offset.to_le_bytes());
        }
        (pages, hash)
    }
}

#[derive(Clone, Copy)]
struct Screen {
    w: i32,
    h: i32,
    dpi: i32,
    px: i32,
}

fn typography(face: &CStr, weight: i32, s: &Screen) -> VersoCreTypography {
    let mm = |v: f32| (v * s.dpi as f32 / 25.4).round() as i32;
    VersoCreTypography {
        face: face.as_ptr(),
        px: s.px,
        line_spacing: 100,
        margin: mm(4.0),
        top: mm(6.0),
        bottom: mm(12.0),
        alignment: 2,
        publisher: 0,
        weight,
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
    }
}

/// A fresh doc laid out in `hinting`.
fn open(book: &str, face: &CStr, shaping: i32, weight: i32, s: &Screen, hinting: i32, css: &str) -> *mut VersoCreDoc {
    unsafe {
        let doc = verso_cre_new(s.w, s.h, s.dpi);
        assert!(!doc.is_null());
        verso_cre_set_shaping(doc, shaping);
        verso_cre_set_hinting(doc, hinting);
        verso_cre_set_stylesheet_file(doc, c(css).as_ptr());
        assert_eq!(verso_cre_typography(doc, &typography(face, weight, s)), 0);
        assert_eq!(verso_cre_load(doc, c(book).as_ptr(), std::ptr::null()), 0, "load {book}");
        verso_cre_render(doc);
        doc
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_font = |a: &String| {
        let a = a.to_ascii_lowercase();
        a.ends_with(".ttf") || a.ends_with(".otf")
    };
    let books: Vec<&String> = args.iter().filter(|a| !is_font(a)).collect();
    let fonts: Vec<&String> = args.iter().filter(|a| is_font(a)).collect();
    let quick = std::env::var("VERSO_CHECK_QUICK").is_ok();
    let data = std::env::var("VERSO_CRE_DATA")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/crengine/cr3gui/data").into());
    let css = format!("{data}/epub.css");
    let screens = [Screen { w: 758, h: 1024, dpi: 212, px: 29 }, Screen { w: 1272, h: 1696, dpi: 300, px: 42 }];
    let shapings = [2, 1, 3];
    let weights = [400, 475];
    let take = |n: usize| if quick { 1 } else { n };
    let only: Option<i32> = std::env::var("VERSO_CHECK_MODE").ok().and_then(|m| m.parse().ok());
    unsafe {
        assert_eq!(verso_cre_init(c(&format!("{data}/hyph")).as_ptr(), std::ptr::null(), 0), 0);
        for f in &fonts {
            assert_eq!(verso_cre_register_font(c(f).as_ptr()), 0, "font {f}");
        }
        let mut faces = Vec::new();
        for i in 0..verso_cre_font_count() {
            let mut buf = [0 as c_char; 256];
            verso_cre_font_name(i, buf.as_mut_ptr(), 256);
            faces.push(CStr::from_ptr(buf.as_ptr()).to_owned());
        }
        let (mut runs, mut failed) = (0, 0);
        for book in &books {
            for face in &faces {
                for &shaping in &shapings[..take(3)] {
                    for &weight in &weights[..take(2)] {
                        for s in &screens[..take(2)] {
                            let mut seen = Vec::new();
                            for hinting in [2, 1].into_iter().filter(|m| only.is_none_or(|o| o == *m)) {
                                let doc = open(book, face, shaping, weight, s, hinting, &css);
                                seen.push(page_starts(doc));
                                verso_cre_free(doc);
                            }
                            if only.is_some() {
                                println!(
                                    "{} {:?} shaping={shaping} weight={weight} {}x{}: pages={} {:016x}",
                                    book.rsplit('/').next().unwrap(),
                                    face,
                                    s.w,
                                    s.h,
                                    seen[0].0,
                                    seen[0].1
                                );
                                continue;
                            }
                            let same = seen[0] == seen[1];
                            runs += 1;
                            failed += !same as i32;
                            println!(
                                "{} {} {:?} shaping={shaping} weight={weight} {}x{}: auto pages={} {:016x}, own pages={} {:016x}",
                                if same { "same" } else { "DIFF" },
                                book.rsplit('/').next().unwrap(),
                                face,
                                s.w,
                                s.h,
                                seen[0].0,
                                seen[0].1,
                                seen[1].0,
                                seen[1].1
                            );
                        }
                    }
                }
            }
        }
        // A switch on an open book: the next draw must not lay out again.
        for book in books.iter().filter(|_| only.is_none()) {
            let s = &screens[1];
            for face in &faces {
                let doc = open(book, face, 2, 400, s, 2, &css);
                verso_cre_render(doc); // nothing changed: it reuses, which clears the "laid out" flag
                let page = verso_cre_page_count(doc) / 2;
                verso_cre_go_to_page(doc, page);
                let mut buf = vec![255u8; (s.w * s.h) as usize];
                let mut shot = vec![255u8; (s.w * s.h) as usize];
                verso_cre_draw(doc, buf.as_mut_ptr(), s.w, s.h, s.w, 0);
                let before = page_starts(doc);
                verso_cre_go_to_page(doc, page);
                let place = |doc| {
                    let mut pos = vec![0 as c_char; 4096];
                    verso_cre_position(doc, pos.as_mut_ptr(), 4096);
                    (verso_cre_current_page(doc), CStr::from_ptr(pos.as_ptr()).to_owned())
                };
                let at = place(doc);

                let t = Instant::now();
                verso_cre_gamma(24);
                verso_cre_draw(doc, shot.as_mut_ptr(), s.w, s.h, s.w, 0);
                let contrast = ms(t);
                verso_cre_gamma(15);

                let t = Instant::now();
                verso_cre_set_hinting(doc, 1);
                verso_cre_draw(doc, shot.as_mut_ptr(), s.w, s.h, s.w, 0);
                let switch = ms(t);
                let laid_out = verso_cre_laid_out(doc);
                let stayed = place(doc) == at;
                let after = page_starts(doc);
                let changed = shot != buf;
                verso_cre_set_hinting(doc, 2);
                // Control: a size change does lay out, so the flag can tell.
                let bigger = Screen { px: s.px + 2, ..*s };
                verso_cre_typography(doc, &typography(face, 400, &bigger));
                let control = verso_cre_laid_out(doc);
                let ok = laid_out == 0 && control == 1 && before == after && stayed && changed;
                runs += 1;
                failed += !ok as i32;
                println!(
                    "{} switch {} {:?}: laid_out={laid_out} (control {control}) pages {}->{} same_starts={} \
                     same_place={stayed} pixels_changed={changed} switch={switch:.0} ms, contrast={contrast:.0} ms",
                    if ok { "same" } else { "DIFF" },
                    book.rsplit('/').next().unwrap(),
                    face,
                    before.0,
                    after.0,
                    before == after
                );
                verso_cre_free(doc);
            }
        }
        println!("{}: {runs} checks, {failed} differ", if failed == 0 { "PASS" } else { "FAIL" });
        std::process::exit((failed != 0) as i32);
    }
}
