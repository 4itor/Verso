//! Tests for the Text sheet and the font list, and their fit samples.

use super::menu::{KINDLE_FONTS, SCRIPTS_FONTS};
use super::*;
use crate::gfx::{Canvas, IconRenderer, TextRenderer};

/// The Text sheet (both tabs) and a font list of several pages, for `screens/fit_tests.rs`.
pub(in crate::screens) fn fit_samples(t: &Theme, screen: Rect, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use crate::ui::fit::Parts;
    let text = TextSheet::new(t, screen, &Typography::default(), l10n);
    let fonts: Vec<_> = (0..40).map(|i| FontFace { name: format!("Font {i:02}"), file: None }).collect();
    let more = MoreFonts::new(
        &[
            module("fonts-serif", "Charis, Source Serif 4 and EB Garamond"),
            module("fonts-sans", "Atkinson Hyperlegible Next"),
        ],
        l10n,
    );
    let list = FontList::new(t, screen, &fonts, FirstFont::Publisher, "Font 20", "", more);
    // More fonts… ends the last page, two lines in a row.
    let per = (list.area.h / t.row).max(1) as usize;
    let more = list.text_rect(t, (list.list.rows.len() - 1) % per);
    let two_lines = ((t.body.size * 1.2) as i32) + (t.small.size * 1.2) as i32;

    let mut text_buttons = vec![
        text.tabs_rects[TAB_TEXT],
        text.close_rects[TAB_TEXT],
        text.font_rect,
        text.hyphenate.cell,
        text.book_styles.cell,
    ];
    let mut format_buttons = vec![
        text.tabs_rects[TAB_FORMAT],
        text.close_rects[TAB_FORMAT],
        text.alignment.rect(),
        text.paragraphs.rect(),
        text.book_margins.cell,
        text.book_line_spacing.cell,
    ];
    for (tab, n) in &text.numbers {
        if *tab == TAB_TEXT {
            text_buttons.push(n.stepper.rect());
        } else {
            format_buttons.push(n.stepper.rect());
        }
    }
    vec![
        Parts::new("TextSheet Text", text.sheets[TAB_TEXT].rect(), text_buttons),
        Parts::new("TextSheet Format", text.sheets[TAB_FORMAT].rect(), format_buttons),
        // The list's rows reach the screen edges by design; header buttons and pager are checked.
        Parts::new("FontList", list.sheet.rect(), [list.back_rect, list.close.rect(), list.pager.rect()])
            .body(more, two_lines),
    ]
}

/// A font pack as `state.json` has it.
fn module(id: &str, description: &str) -> Module {
    Module {
        id: id.into(),
        name: String::new(),
        description: description.into(),
        download: 2_550_000,
        unpacked: 0,
        min_app: None,
        hash: String::new(),
        install: format!("verso/fonts/{id}"),
    }
}

fn tap(sheet: &mut TextSheet, typography: &mut Typography, p: Point) -> Option<TextEvent> {
    sheet.on_gesture(&Gesture::Down(p), typography);
    sheet.on_gesture(&Gesture::Tap(p), typography)
}

#[test]
fn fits_all_device_sizes_portrait_and_landscape() {
    let mut text = TextRenderer::new();
    let devices = [
        (1272, 1696, 300),
        (1696, 1272, 300),
        (600, 800, 167),
        (800, 600, 167),
        (1860, 2480, 300),
        (2480, 1860, 300),
        (1072, 1448, 300),
        (1448, 1072, 300),
    ];
    for (w, h, dpi) in devices {
        let t = Theme::for_dpi(dpi);
        let screen = Rect::new(0, 0, w, h);
        let l10n = L10n::default();
        let mut sheet = TextSheet::new(&t, screen, &Typography::default(), l10n);
        for parts in fit_samples(&t, screen, l10n) {
            let errs = crate::ui::fit::check(&t, screen, &parts);
            assert!(errs.is_empty(), "{w}x{h}@{dpi}: {}", errs.join("\n"));
        }
        assert!(sheet.tabs_rects[TAB_TEXT].w <= t.mm(60.0), "{w}x{h}: tabs wider than 60 mm");
        if w <= h {
            assert!(
                sheet.stepper_parts("Word spacing").0.w
                    + sheet.stepper_parts("Word spacing").1.w
                    + sheet.stepper_parts("Word spacing").2.w
                    <= t.mm(62.0),
                "{w}x{h}: portrait Word spacing wider than 62 mm"
            );
        }
        for (_, n) in &sheet.numbers {
            let (less, _, more) = n.stepper.parts();
            assert!(less.w >= t.target && more.w >= t.target, "{w}x{h} {}: side < target", n.label);
        }
        for (labels, rect) in [
            (&[l10n.t("text-sheet-tab-text"), l10n.t("text-sheet-tab-format")][..], sheet.tabs_rects[TAB_TEXT]),
            (
                &[l10n.t("text-sheet-align-book"), l10n.t("text-sheet-align-left"), l10n.t("text-sheet-align-justify")]
                    [..],
                sheet.alignment.rect(),
            ),
            (&paragraph_labels(l10n)[..], sheet.paragraphs.rect()),
        ] {
            for (label, seg) in labels.iter().zip(rect.columns(labels.len(), 0)) {
                assert!(Segmented::label_fits(&t, &mut text, label.as_ref(), seg), "{w}x{h}@{dpi}: {label:?}");
            }
        }
        // Smoke-draw both tabs and FontList (with a selected row).
        let (mut canvas, mut icons) = (Canvas::new(w as u32, h as u32), IconRenderer::default());
        for tab in [TAB_TEXT, TAB_FORMAT] {
            sheet.set_tab(tab);
            sheet.draw(
                &mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()),
                &Typography::default(),
            );
        }
        let fonts: Vec<_> = (0..12).map(|i| FontFace { name: format!("Font {i:02}"), file: None }).collect();
        let mut list = FontList::new(&t, screen, &fonts, FirstFont::Publisher, "Font 01", "", None);
        list.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, &t, &mut Vec::new()));
    }
}

#[test]
fn tab_switching_by_tap_and_swipe_isolates_touches() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut typography = Typography::default();
    let mut sheet = TextSheet::new(&t, screen, &typography, L10n::default());

    assert_eq!(sheet.active_tab(), TAB_TEXT);

    // On Text tab, tapping Format's controls never mutates Format settings.
    let ws_more = sheet.stepper_parts("Word spacing").2.center();
    let align_left = sheet.segmented_rect("Alignment").columns(3, 0)[1].center();
    let para_both = sheet.segmented_rect("Paragraphs").columns(4, 0)[3].center();
    let _ = tap(&mut sheet, &mut typography, ws_more);
    let _ = tap(&mut sheet, &mut typography, align_left);
    let _ = tap(&mut sheet, &mut typography, para_both);
    let defaults = Typography::default();
    assert_eq!(typography.word_spacing, defaults.word_spacing, "Format Word spacing isolated on Text tab");
    assert_eq!(typography.alignment, defaults.alignment, "Format Alignment isolated on Text tab");
    assert_eq!(
        (typography.paragraphs, typography.spaced_indent),
        (defaults.paragraphs, defaults.spaced_indent),
        "Format Paragraphs isolated on Text tab"
    );

    // Tap the Format tab; visual_state changes.
    let before = sheet.visual_state();
    let fmt_tab = sheet.tab_rect(TAB_FORMAT).center();
    assert!(tap(&mut sheet, &mut typography, fmt_tab).is_none());
    assert_eq!(sheet.active_tab(), TAB_FORMAT);
    assert_ne!(sheet.visual_state(), before);

    // On Format tab, tapping Text's controls never mutates Text settings,
    // and tapping above the Format sheet closes it.
    let text_before = (
        typography.size_pt,
        typography.weight,
        typography.line_spacing,
        typography.contrast,
        typography.hyphenate,
        typography.book_styles,
    );
    for p in [
        sheet.stepper_parts("Line spacing").2.center(),
        sheet.stepper_parts("Contrast").2.center(),
        sheet.toggle_rect("Hyphenation").center(),
        sheet.toggle_rect("Book styles").center(),
    ] {
        let _ = tap(&mut sheet, &mut typography, p);
    }
    assert_eq!(
        (
            typography.size_pt,
            typography.weight,
            typography.line_spacing,
            typography.contrast,
            typography.hyphenate,
            typography.book_styles
        ),
        text_before,
        "Text tab controls isolated on Format tab"
    );
    let font_p = sheet.font_rect().center();
    assert!(!matches!(tap(&mut sheet, &mut typography, font_p), Some(TextEvent::Fonts)));
    let above = Point::new(screen.w / 2, sheet.sheet_rect().y - 10);
    assert!(matches!(tap(&mut sheet, &mut typography, above), Some(TextEvent::Close)));

    // Swipe right on the sheet switches back to Text; swipe outside does not.
    let outside = Point::new(screen.w / 2, 100);
    sheet.on_gesture(
        &Gesture::Swipe { dir: Direction::Right, from: outside, to: Point::new(outside.x + 200, 100) },
        &mut typography,
    );
    assert_eq!(sheet.active_tab(), TAB_FORMAT, "swipe outside sheet ignored");

    let inside = sheet.sheet_rect().center();
    sheet.on_gesture(
        &Gesture::Swipe { dir: Direction::Right, from: inside, to: Point::new(inside.x + 200, inside.y) },
        &mut typography,
    );
    assert_eq!(sheet.active_tab(), TAB_TEXT);

    let inside = sheet.sheet_rect().center();
    sheet.on_gesture(
        &Gesture::Swipe { dir: Direction::Left, from: inside, to: Point::new(inside.x - 200, inside.y) },
        &mut typography,
    );
    assert_eq!(sheet.active_tab(), TAB_FORMAT);
}

#[test]
fn all_controls_edit_typography_and_hold_repeats() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let mut typography = Typography::default();
    let mut sheet = TextSheet::new(&t, screen, &typography, L10n::default());

    // 1. Font pill opens font picker.
    let p = sheet.font_rect().center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Fonts)));

    // 2-5. Size, Weight, Line spacing, Contrast steppers.
    let size_before = typography.size_pt;
    let size_more = sheet.stepper_parts("Size").2.center();
    assert!(matches!(tap(&mut sheet, &mut typography, size_more), Some(TextEvent::Changed)));
    assert!(typography.size_pt > size_before);

    // Hold-to-repeat on Size.
    sheet.on_gesture(&Gesture::Down(size_more), &mut typography);
    assert!(matches!(sheet.on_gesture(&Gesture::LongPress(size_more), &mut typography), Some(TextEvent::Changed)));
    let held_size = typography.size_pt;
    let due = sheet.deadline().expect("repeat deadline");
    assert!(sheet.on_tick(due, &mut typography));
    assert!(typography.size_pt > held_size);
    sheet.on_gesture(&Gesture::End(size_more), &mut typography);
    assert!(sheet.deadline().is_none());

    let weight_before = typography.weight;
    let p = sheet.stepper_parts("Weight").2.center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert!(typography.weight > weight_before);

    let ls_before = typography.line_spacing;
    let p = sheet.stepper_parts("Line spacing").2.center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert!(typography.line_spacing > ls_before);

    let contrast_before = typography.contrast;
    let p = sheet.stepper_parts("Contrast").2.center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert!(typography.contrast > contrast_before);

    // 6-7. Full-cell toggles: tapping near the left edge (label) flips them.
    let hyph_left = Point::new(sheet.toggle_rect("Hyphenation").x + 8, sheet.toggle_rect("Hyphenation").center().y);
    assert!(matches!(tap(&mut sheet, &mut typography, hyph_left), Some(TextEvent::Changed)));
    assert!(!typography.hyphenate);

    let bs_left = Point::new(sheet.toggle_rect("Book styles").x + 8, sheet.toggle_rect("Book styles").center().y);
    assert!(matches!(tap(&mut sheet, &mut typography, bs_left), Some(TextEvent::Changed)));
    assert!(!typography.book_styles);

    // Switch to Format tab.
    let fmt = sheet.tab_rect(TAB_FORMAT).center();
    assert!(tap(&mut sheet, &mut typography, fmt).is_none());

    // 8. Word spacing stepper.
    let ws_before = typography.word_spacing;
    let p = sheet.stepper_parts("Word spacing").2.center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert!(typography.word_spacing > ws_before);

    // 9. Alignment segmented.
    let align_left = sheet.segmented_rect("Alignment").columns(3, 0)[1].center();
    assert!(matches!(tap(&mut sheet, &mut typography, align_left), Some(TextEvent::Changed)));
    assert_eq!(typography.alignment, Alignment::Left);

    // 10. Paragraphs segmented ("Both" = Spaced + spaced_indent), and the
    // spacing stepper that only works with a gap.
    let spacing_more = sheet.stepper_parts("Paragraph spacing").2.center();
    assert!(tap(&mut sheet, &mut typography, spacing_more).is_none(), "no gap to space");
    let para_both = sheet.segmented_rect("Paragraphs").columns(4, 0)[3].center();
    assert!(matches!(tap(&mut sheet, &mut typography, para_both), Some(TextEvent::Changed)));
    assert_eq!((typography.paragraphs, typography.spaced_indent), (Paragraphs::Spaced, true));
    assert!(matches!(tap(&mut sheet, &mut typography, spacing_more), Some(TextEvent::Changed)));
    assert_eq!(typography.paragraph_spacing, 70);

    // 11-12. Book margins and Book line spacing toggles.
    let p = sheet.toggle_rect("Book margins").center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert_eq!((typography.book_margins, typography.book_line_spacing), (false, true));
    let p = sheet.toggle_rect("Book line spacing").center();
    assert!(matches!(tap(&mut sheet, &mut typography, p), Some(TextEvent::Changed)));
    assert_eq!((typography.book_margins, typography.book_line_spacing), (false, false));

    // Close button emits Close.
    let close = sheet.close_rect().center();
    assert!(matches!(tap(&mut sheet, &mut typography, close), Some(TextEvent::Close)));
}

#[test]
fn more_fonts_ends_the_last_page() {
    let t = Theme::for_dpi(300);
    let fonts: Vec<_> = (0..12).map(|i| FontFace { name: format!("Font {i:02}"), file: None }).collect();
    let words = Module { install: "verso/wordforms".into(), ..module("wordforms-ru", "Lookup") };
    let l10n = L10n::default();
    assert!(MoreFonts::new(std::slice::from_ref(&words), l10n).is_none());
    let more = MoreFonts::new(
        &[module("fonts-serif", "Charis and EB Garamond"), words, module("fonts-sans", "Atkinson")],
        l10n,
    );
    let more = more.unwrap();
    assert_eq!((more.faces.join(", "), more.download.as_str()), ("Charis, EB Garamond, Atkinson".into(), "5.1 MB"));
    let mut list = FontList::new(&t, Rect::new(0, 0, 1272, 1696), &fonts, FirstFont::None, "Font 00", "", Some(more));
    let pages = list.list.paging().pages();
    list.pager.page = pages - 1;
    list.list.page = pages - 1;
    let per = (list.area.h / t.row) as usize;
    let p = list.list.row_rect(fonts.len() % per).center();
    list.on_gesture(&Gesture::Down(p));
    assert!(matches!(list.on_gesture(&Gesture::Tap(p)), Some(FontEvent::More)));
}

#[test]
fn kindle_reading_families_include_only_recognized_variants() {
    let dir = Path::new("/usr/java/lib/fonts");
    let names = [
        "Amazon Ember",
        "Amazon Ember Bold",
        "Amazon Ember Light",
        "Bookerly Display",
        "Futura Medium",
        "Palatino Condensed Italic",
        "Amazon Emberish",
        "Bookerly Display Symbols",
    ];
    let fonts = names.map(|name| FontFace { name: name.into(), file: Some(dir.join("f.ttf")) });
    let listed = menu_fonts(&fonts, &[(dir, KINDLE_FONTS)], "", "");
    assert_eq!(listed.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), &names[..6]);
}

#[test]
fn menus_list_known_kindle_fonts_by_book_script_and_the_chosen_font() {
    let folders =
        [(Path::new("/usr/java/lib/fonts"), KINDLE_FONTS), (Path::new("/mnt/us/verso/fonts/scripts"), SCRIPTS_FONTS)];
    let face = |name: &str, dir: &str| FontFace { name: name.into(), file: Some(Path::new(dir).join("f.ttf")) };
    let kindle = |name: &str| face(name, "/usr/java/lib/fonts");
    let fonts = [
        kindle("Bookerly"),
        kindle("Amazon Ember"),
        kindle("Ankle Biter"),
        kindle("STBShusong-Bold"),
        kindle("Noto Naskh Arabic"),
        kindle("STBShusong"),
        kindle("STSongTC"),
        kindle("TBMincho"),
        face("Literata", "/mnt/us/verso/fonts"),
        face("Literata", "/mnt/us/fonts"),
        face("Charis", "/mnt/us/verso/fonts/serif"),
        face("Noto Serif Thai", "/mnt/us/verso/fonts/scripts"),
        face("Padauk", "/mnt/us/verso/fonts/scripts"),
    ];
    let names = |language: &str, current: &str| {
        let listed = menu_fonts(&fonts, &folders, language, current);
        listed.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ")
    };
    let common = "Amazon Ember, Bookerly, Charis, Literata";
    for (language, current, expected) in [
        ("", "Bookerly", common),
        ("en-US", "Bookerly", common),
        ("fa", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, Noto Naskh Arabic"),
        ("zh", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, STBShusong"),
        ("zh-TW", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, STSongTC"),
        ("ja", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, TBMincho"),
        ("th", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, Noto Serif Thai"),
        ("my", "Bookerly", "Amazon Ember, Bookerly, Charis, Literata, Padauk"),
        ("", "Ankle Biter", "Amazon Ember, Ankle Biter, Bookerly, Charis, Literata"),
        ("hy", "Noto Serif Thai", "Amazon Ember, Bookerly, Charis, Literata, Noto Serif Thai"),
    ] {
        assert_eq!(names(language, current), expected, "{language} {current}");
    }
    // Without the folders (or a file) every font is listed.
    assert_eq!(menu_fonts(&fonts, &[], "", "").len(), 12);
}

#[test]
fn font_list_back_close_and_pick_routing() {
    let t = Theme::for_dpi(300);
    let screen = Rect::new(0, 0, 1272, 1696);
    let fonts = vec![
        FontFace { name: "Bookerly".into(), file: None },
        FontFace { name: "Literata".into(), file: None },
        FontFace { name: "Source Serif 4".into(), file: None },
    ];
    let mut list = FontList::new(&t, screen, &fonts, FirstFont::None, "Literata", "", None);
    let tap_list = |list: &mut FontList, p: Point| {
        list.on_gesture(&Gesture::Down(p));
        list.on_gesture(&Gesture::Tap(p))
    };

    // Pressing `← Font` updates visual_state and emits Back on release.
    let back = list.back_rect().center();
    let before = list.visual_state();
    assert!(list.on_gesture(&Gesture::Down(back)).is_none());
    assert_ne!(list.visual_state(), before);
    assert!(matches!(list.on_gesture(&Gesture::Tap(back)), Some(FontEvent::Back)));

    // `×` and tapping outside both emit Close.
    let close = list.close_rect().center();
    assert!(matches!(tap_list(&mut list, close), Some(FontEvent::Close)));
    let outside = Point::new(screen.w / 2, list.sheet_rect().y / 2);
    assert!(matches!(tap_list(&mut list, outside), Some(FontEvent::Close)));

    // Tapping a font row emits Chosen with its name.
    let pick = list.row_rect(2).center();
    assert!(matches!(tap_list(&mut list, pick), Some(FontEvent::Chosen(name)) if name == "Source Serif 4"));
}
