//! Settings → Reading: links to Text, Page layout, Page numbers, Tap zones,
//! Highlights and Progress sync, the page buttons (on Kindles with buttons)
//! and KOReader's progress; plus the Page numbers, Tap zones and Highlights
//! pages.
use std::borrow::Cow;

use crate::annotations::{Color, Style};
use crate::geom::Rect;
use crate::gfx::{HAlign, TextRenderer};
use crate::i18n::L10n;
use crate::page_layout::PageNumbers;
use crate::screens::format::{color_name, style_name};
use crate::screens::{Action, EventCx};
use crate::store::{Settings, Store, TapZones};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{SideLabel, Step, Stepper};
use std::time::Instant;

use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, PendingSave, draw_zones, join, save};

fn zone_names(l10n: L10n) -> [Cow<'static, str>; 3] {
    [l10n.t("zones-standard"), l10n.t("zones-left-handed"), l10n.t("zones-halves")]
}
fn page_number_names(l10n: L10n) -> [Cow<'static, str>; 2] {
    [l10n.t("pages-screen"), l10n.t("pages-book")]
}

fn page_numbers_index(mode: PageNumbers) -> usize {
    PageNumbers::ALL.iter().position(|&m| m == mode).unwrap_or(0)
}

/// The note beside the tap-zones picture.
fn zones_note(zones: TapZones, l10n: L10n) -> String {
    let key = match zones {
        TapZones::Standard => "zones-standard-note",
        TapZones::Mirrored => "zones-left-handed-note",
        TapZones::Halves => "zones-halves-note",
    };
    let note = l10n.t(key);
    let tail = l10n.t("zones-swipe-tail");
    format!("{note} {tail}")
}

fn zones_index(zones: TapZones) -> usize {
    TapZones::ALL.iter().position(|&z| z == zones).unwrap_or(0)
}

/// The zones, and each of the page's three switches that is off, named:
/// with them on (the defaults) the line is the zones alone, and an off
/// switch is the only thing that hides a setting here.
pub(super) fn tap_zones_summary(s: &Settings, l10n: L10n) -> String {
    join(&[
        Some(zone_names(l10n)[zones_index(s.tap_zones)].clone().into_owned()),
        (!s.bookmark_corner).then(|| l10n.t("zones-summary-corner").into_owned()),
        (!s.reading_mark).then(|| l10n.t("zones-summary-mark").into_owned()),
        (!s.rtl_page_turns).then(|| l10n.t("zones-rtl-turned-off").into_owned()),
    ])
}

pub(super) fn pages_summary(s: &Settings, l10n: L10n) -> String {
    join(&[
        Some(page_number_names(l10n)[page_numbers_index(s.page_numbers())].clone().into_owned()),
        s.hide_notes.then(|| l10n.t("pages-summary-notes-out").into_owned()),
        s.skip_hidden.then(|| l10n.t("pages-summary-notes-skipped").into_owned()),
    ])
}

pub(super) fn summary(s: &Settings, l10n: L10n) -> String {
    let zone = &zone_names(l10n)[zones_index(s.tap_zones)];
    let zones_str = l10n.fmt("reading-summary-zones", &[("zone", zone.as_ref().into())]);
    join(&[
        Some(l10n.fmt(
            "reading-summary-font",
            &[("font", s.typography.font.as_str().into()), ("size", (s.typography.size_pt.round() as i32).into())],
        )),
        Some(zones_str),
        (!s.bookmark_corner).then(|| l10n.t("zones-summary-corner").into_owned()),
        (!s.reading_mark).then(|| l10n.t("zones-summary-mark").into_owned()),
        (!s.rtl_page_turns).then(|| l10n.t("zones-rtl-turned-off").into_owned()),
        s.koreader_progress.then(|| l10n.t("reading-summary-koreader").into_owned()),
        s.progress_sync.on.then(|| l10n.t("reading-summary-sync").into_owned()),
    ])
}

pub(super) struct ReadingPage {
    env: Env,
}

impl ReadingPage {
    pub(super) fn new(env: Env) -> Self {
        Self { env }
    }
}

impl Page for ReadingPage {
    fn id(&self) -> PageId {
        PageId::Reading
    }

    fn sections(&self) -> Vec<Section> {
        let store = &self.env.store;
        let s = store.settings();
        let l10n = store.l10n();
        let mut rest = vec![
            Row::link("highlights", PageId::Highlights.title(l10n))
                .value(PageId::Highlights.summary(store))
                .opens(PageId::Highlights),
            Row::link("progress_sync", PageId::ProgressSync.title(l10n))
                .value(PageId::ProgressSync.summary(store))
                .keywords(l10n.keywords("reading-kw-sync"))
                .opens(PageId::ProgressSync),
        ];
        if store.has_page_buttons() {
            rest.push(
                Row::switch("swap", l10n.t("reading-swap-buttons"), s.swap_page_buttons)
                    .note(l10n.t("reading-swap-buttons-note"))
                    .keywords(l10n.keywords("reading-kw-swap")),
            );
        }
        if store.has_frame_tap() {
            rest.push(
                Row::switch("double_tap", l10n.t("reading-double-tap"), s.double_tap_turn)
                    .note(l10n.t("reading-double-tap-note"))
                    .keywords(l10n.keywords("reading-kw-double-tap")),
            );
        }
        rest.push(
            Row::switch("koreader", l10n.t("reading-koreader"), s.koreader_progress)
                .note(l10n.t("reading-koreader-note"))
                .keywords(l10n.keywords("reading-kw-koreader")),
        );
        vec![
            Section::new(vec![
                Row::link("text", PageId::Text.title(l10n)).value(PageId::Text.summary(store)).opens(PageId::Text),
                Row::link("page_layout", PageId::PageLayout.title(l10n))
                    .value(PageId::PageLayout.summary(store))
                    .opens(PageId::PageLayout),
                Row::link("pages", PageId::Pages.title(l10n)).value(PageId::Pages.summary(store)).opens(PageId::Pages),
                Row::link("tap_zones", PageId::TapZones.title(l10n))
                    .value(PageId::TapZones.summary(store))
                    .opens(PageId::TapZones),
            ]),
            Section::new(rest),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        match (id, event) {
            ("text", RowEvent::Tap) => return Action::Push(PageId::Text.open(cx.theme, cx.screen, &self.env)),
            ("page_layout", RowEvent::Tap) => {
                return Action::Push(PageId::PageLayout.open(cx.theme, cx.screen, &self.env));
            }
            ("pages", RowEvent::Tap) => {
                return Action::Push(PageId::Pages.open(cx.theme, cx.screen, &self.env));
            }
            ("tap_zones", RowEvent::Tap) => {
                return Action::Push(PageId::TapZones.open(cx.theme, cx.screen, &self.env));
            }
            ("highlights", RowEvent::Tap) => {
                return Action::Push(PageId::Highlights.open(cx.theme, cx.screen, &self.env));
            }
            ("progress_sync", RowEvent::Tap) => {
                return Action::Push(PageId::ProgressSync.open(cx.theme, cx.screen, &self.env));
            }
            ("swap", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-page-buttons", |s| s.swap_page_buttons = on)
            }
            ("double_tap", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-double-tap", |s| s.double_tap_turn = on)
            }
            ("koreader", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-koreader", |s| s.koreader_progress = on)
            }
            _ => false,
        };
        Action::None
    }
}

/// Settings → Reading → Pages: Screen pages or Book pages, and the notes
/// left out of progress (the default for books without their own choice)
/// and skipped by page turns.
pub(super) struct PagesPage {
    store: Store,
    page_chars: Stepper,
    pending_chars: PendingSave<u32>,
}

impl PagesPage {
    pub(super) fn new(store: Store) -> Self {
        let pending_chars = PendingSave::new(&store);
        Self {
            store,
            page_chars: Stepper::new(
                SideLabel {
                    text: "−".into(),
                    style: crate::gfx::TextStyle::new(14.0, crate::gfx::Weight::Regular, crate::gfx::Family::Sans),
                },
                SideLabel {
                    text: "+".into(),
                    style: crate::gfx::TextStyle::new(14.0, crate::gfx::Weight::Regular, crate::gfx::Family::Sans),
                },
                "",
            ),
            pending_chars,
        }
    }

    fn displayed_chars(&self) -> u32 {
        self.pending_chars.pending().copied().unwrap_or_else(|| self.store.settings().page_chars())
    }

    fn step_chars(&mut self, step: Step, cx: &mut EventCx) {
        let cur = self.displayed_chars();
        let next = match step {
            Step::Less => cur.saturating_sub(Settings::PAGE_CHARS_STEP).max(Settings::PAGE_CHARS_MIN),
            Step::More => cur.saturating_add(Settings::PAGE_CHARS_STEP).min(Settings::PAGE_CHARS_MAX),
        };
        if next != cur {
            if self.page_chars.deadline().is_some() {
                self.pending_chars.mark(next);
                cx.redraw();
            } else {
                self.pending_chars.save_now(&self.store, cx, "settings-what-page-chars", |s| s.page_chars = Some(next));
            }
        }
    }
}

impl Page for PagesPage {
    fn id(&self) -> PageId {
        PageId::Pages
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store.settings();
        let l10n = self.store.l10n();
        vec![
            Section::new(vec![
                Row::choice(
                    "page_numbers",
                    l10n.t("pages-numbers"),
                    page_number_names(l10n),
                    Some(page_numbers_index(s.page_numbers())),
                )
                .note(l10n.t("pages-numbers-note"))
                .keywords(l10n.keywords("pages-kw-numbers")),
                Row::custom("page_chars", l10n.t("pages-chars"))
                    .note(l10n.t("pages-chars-note"))
                    .keywords(l10n.keywords("pages-kw-chars")),
            ]),
            Section::new(vec![
                Row::switch("hide_notes", l10n.t("pages-hide-notes"), s.hide_notes)
                    .note(l10n.t("pages-hide-notes-note"))
                    .keywords(l10n.keywords("pages-kw-hide-notes")),
                Row::switch("skip_hidden", l10n.t("pages-skip-hidden"), s.skip_hidden)
                    .note(l10n.t("pages-skip-hidden-note"))
                    .keywords(l10n.keywords("pages-kw-skip-hidden")),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("page_numbers", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-page-numbers", |s| s.page_numbers = Some(PageNumbers::ALL[i]))
            }
            ("hide_notes", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-notes-progress", |s| s.hide_notes = on)
            }
            ("skip_hidden", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-skip-hidden", |s| s.skip_hidden = on)
            }
            _ => false,
        };
        Action::None
    }

    fn custom_height(&self, id: RowId, _w: i32, t: &Theme, _text: &mut TextRenderer) -> i32 {
        if id != "page_chars" {
            return 0;
        }
        // Label line plus the stepper (SettingsLayout's note sits below the
        // custom control and is measured from the row's note).
        t.mm(5.5) + t.mm(1.5) + t.button_h.max(t.mm(10.0))
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        if id != "page_chars" {
            return;
        }
        let t = cx.theme;
        let l10n = cx.l10n;
        let label_h = t.mm(5.5);
        cx.section_label(&l10n.t("pages-chars"), Rect::new(rect.x, rect.y, rect.w, label_h));
        let chars = self.displayed_chars();
        let stepper = &mut self.page_chars;
        stepper.less.style = t.heading;
        stepper.more.style = t.heading;
        stepper.value = chars.to_string();
        stepper.can_less = chars > Settings::PAGE_CHARS_MIN;
        stepper.can_more = chars < Settings::PAGE_CHARS_MAX;
        let ctrl = Rect::new(rect.x, rect.y + label_h + t.mm(1.5), rect.w, t.button_h.max(t.mm(10.0)));
        stepper.place(ctrl, t.mm(16.0));
        stepper.draw(cx);
    }

    fn custom_pressed(&self) -> u32 {
        match self.page_chars.pressed() {
            Some(Step::Less) => 1,
            Some(Step::More) => 2,
            None => 0,
        }
    }

    fn custom_gesture(&mut self, id: RowId, _rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        if id != "page_chars" {
            return Action::None;
        }
        if let Some(step) = self.page_chars.on_gesture(g) {
            self.step_chars(step, cx);
        } else if self.page_chars.deadline().is_none() {
            self.pending_chars.flush(&self.store, cx, "settings-what-page-chars", |v, s| s.page_chars = Some(v));
        }
        Action::None
    }

    fn deadline(&self) -> Option<Instant> {
        self.page_chars.deadline()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if let Some(step) = self.page_chars.on_tick(cx.now) {
            self.step_chars(step, cx);
        }
        Action::None
    }

    fn on_sleep(&mut self) {
        self.pending_chars.flush_on_sleep(&self.store, "page chars", |v, s| s.page_chars = Some(v));
    }

    fn flush(&mut self, cx: Option<&mut EventCx>) -> anyhow::Result<()> {
        match cx {
            Some(cx) => {
                self.pending_chars.flush(&self.store, cx, "settings-what-page-chars", |v, s| s.page_chars = Some(v));
                Ok(())
            }
            None => self.pending_chars.flush_on_quit(&self.store, |v, s| s.page_chars = Some(v)),
        }
    }

    fn can_auto_turn(&self) -> bool {
        !self.pending_chars.is_pending()
    }
}

/// Settings → Reading → Tap zones: tap zone layout with a live picture of the
/// page and the top-right bookmark corner switch.
pub(super) struct TapZonesPage {
    store: Store,
    /// The whole screen, whose shape the picture takes.
    screen: Rect,
}

impl TapZonesPage {
    pub(super) fn new(screen: Rect, store: Store) -> Self {
        Self { store, screen }
    }

    /// The picture's size: a page shaped like the screen, a quarter of the
    /// screen's height (20–32 mm), and no wider than `w`.
    fn picture(&self, t: &Theme, w: i32) -> (i32, i32) {
        let s = self.screen;
        let h = (s.h / 4).clamp(t.mm(20.0), t.mm(32.0));
        let pw = (h * s.w / s.h.max(1)).min(w);
        (pw, pw * s.h / s.w.max(1))
    }

    /// The picture and its note in `rect`: the note beside it where it
    /// keeps 40 mm, else below it.
    fn zones_layout(&self, t: &Theme, text: &mut TextRenderer, rect: Rect, l10n: L10n) -> (Rect, Rect) {
        let (pw, ph) = self.picture(t, rect.w);
        let picture = Rect::new(rect.x, rect.y, pw, ph);
        let gap = t.mm(5.0);
        let note_h = |text: &mut TextRenderer, w: i32| {
            TapZones::ALL.iter().map(|&z| note_height(t, text, &zones_note(z, l10n), w)).max().unwrap_or(0)
        };
        let beside = rect.w - pw - gap;
        if beside >= t.mm(40.0) {
            (picture, Rect::new(picture.right() + gap, rect.y, beside, note_h(text, beside)))
        } else {
            let y = picture.bottom() + t.mm(3.0);
            (picture, Rect::new(rect.x, y, rect.w, note_h(text, rect.w)))
        }
    }
}

impl Page for TapZonesPage {
    fn id(&self) -> PageId {
        PageId::TapZones
    }

    fn sections(&self) -> Vec<Section> {
        let s = self.store.settings();
        let l10n = self.store.l10n();
        vec![
            Section::new(vec![
                Row::choice("zones", l10n.t("zones-label"), zone_names(l10n), Some(zones_index(s.tap_zones)))
                    .keywords(l10n.keywords("zones-kw-label")),
                Row::custom("zones_picture", ""),
            ]),
            Section::new(vec![
                Row::switch("corner", l10n.t("zones-corner"), s.bookmark_corner)
                    .keywords(l10n.keywords("zones-kw-corner")),
                Row::switch("reading_mark", l10n.t("zones-reading-mark"), s.reading_mark)
                    .keywords(l10n.keywords("zones-kw-reading-mark")),
                Row::switch("rtl_page_turns", l10n.t("zones-rtl"), s.rtl_page_turns)
                    .note(l10n.t("zones-rtl-note"))
                    .keywords(l10n.keywords("zones-kw-rtl")),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("zones", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-tap-zones", |s| s.tap_zones = TapZones::ALL[i])
            }
            ("corner", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-corner-tap", |s| s.bookmark_corner = on)
            }
            ("reading_mark", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-reading-mark", |s| s.reading_mark = on)
            }
            ("rtl_page_turns", RowEvent::Switch(on)) => {
                save(&self.store, cx, "settings-what-rtl-turns", |s| s.rtl_page_turns = on)
            }
            _ => false,
        };
        Action::None
    }

    fn custom_height(&self, _id: RowId, w: i32, t: &Theme, text: &mut TextRenderer) -> i32 {
        let (picture, note) = self.zones_layout(t, text, Rect::new(0, 0, w, 0), self.store.l10n());
        picture.bottom().max(note.bottom())
    }

    fn draw_custom(&mut self, _id: RowId, rect: Rect, cx: &mut DrawCx) {
        let t = cx.theme;
        let s = self.store.settings();
        let (picture, note) = self.zones_layout(t, cx.text, rect, cx.l10n);
        // The corner square at the picture's scale.
        let corner = s.bookmark_corner.then(|| t.mm(crate::reader::BOOKMARK_CORNER_MM) * picture.w / self.screen.w);
        draw_zones(cx, picture, s.tap_zones, corner, None);
        cx.paragraph(&zones_note(s.tap_zones, cx.l10n), t.small.gray(INK2), note, HAlign::Left);
    }
}

/// Whether highlights show their colours: only colour screens pick one.
pub(super) fn colour_screen(store: &Store) -> bool {
    store.color_mode() == crate::gfx::ColorMode::Color32
}

/// What Highlight saves with: "Underline · Blue", or the style alone where
/// colours don't show.
pub(super) fn highlights_summary(s: &Settings, colour: bool, l10n: L10n) -> String {
    let mark = s.highlight;
    join(&[Some(style_name(mark.style, l10n).into_owned()), colour.then(|| color_name(mark.color, l10n).into_owned())])
}

/// Settings → Reading → Highlights: the style and, on colour screens, the
/// colour that Highlight saves with (`Settings::highlight`), which picking
/// in a highlight's details also changes.
pub(super) struct HighlightsPage {
    store: Store,
}

impl HighlightsPage {
    pub(super) fn new(store: Store) -> Self {
        Self { store }
    }
}

impl Page for HighlightsPage {
    fn id(&self) -> PageId {
        PageId::Highlights
    }

    fn sections(&self) -> Vec<Section> {
        let mark = self.store.settings().highlight;
        let l10n = self.store.l10n();
        let styles = Style::ALL.map(|s| style_name(s, l10n));
        let mut rows = vec![
            Row::choice("style", l10n.t("highlights-style"), styles, Style::ALL.iter().position(|&s| s == mark.style))
                .keywords(l10n.keywords("highlights-kw-style")),
        ];
        if colour_screen(&self.store) {
            let colours = Color::ALL.map(|c| color_name(c, l10n));
            rows.push(
                Row::choice(
                    "color",
                    l10n.t("highlights-colour"),
                    colours,
                    Color::ALL.iter().position(|&c| c == mark.color),
                )
                .swatches(Color::ALL.map(Color::tint))
                .keywords(l10n.keywords("highlights-kw-colour")),
            );
        }
        let note = l10n.t(if rows.len() > 1 { "highlights-note-colour" } else { "highlights-note-mono" });
        rows.push(Row::text("highlights_note", note));
        vec![Section::new(rows)]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        match (id, event) {
            ("style", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-highlight-style", |s| s.highlight.style = Style::ALL[i])
            }
            ("color", RowEvent::Choose(i)) => {
                save(&self.store, cx, "settings-what-highlight-colour", |s| s.highlight.color = Color::ALL[i])
            }
            _ => false,
        };
        Action::None
    }
}

fn note_height(t: &Theme, text: &mut TextRenderer, note: &str, w: i32) -> i32 {
    text.measure(note, t.small.gray(INK2), Some(w as f32)).1.ceil() as i32
}

#[cfg(test)]
mod tests {
    use super::super::screen::SettingsPage;
    use super::super::screen::tests::{draw, env, tap};
    use super::*;
    use crate::screens::Screen;

    #[test]
    fn rows_save_and_device_switches_show_with_their_hardware() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, store.clone(), ReadingPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert!(!page.row_ids().contains(&"swap") && !page.row_ids().contains(&"double_tap"));
        for on in [false, true] {
            let koreader = page.control("koreader");
            tap(&mut page, &t, screen, koreader);
            assert_eq!(store.settings().koreader_progress, on);
            draw(&mut page, &t, screen);
        }
        let mut numbers = SettingsPage::new(&t, screen, store.clone(), PagesPage::new(store.clone()));
        draw(&mut numbers, &t, screen);
        let book = numbers.control("page_numbers").columns(2, 0)[1];
        tap(&mut numbers, &t, screen, book);
        assert_eq!(store.settings().page_numbers(), PageNumbers::Book);
        for id in ["hide_notes", "skip_hidden"] {
            let switch = numbers.control(id);
            tap(&mut numbers, &t, screen, switch);
        }
        assert!(store.settings().hide_notes && store.settings().skip_hidden);
        assert_eq!(
            pages_summary(&store.settings(), L10n::default()),
            "Book pages · notes out of progress · notes skipped"
        );
        // Characters per page steps by 100 within 500..5 000 (default 1 800).
        assert_eq!(store.settings().page_chars(), 1_800);
        let chars_rect = numbers.control("page_chars");
        let less = crate::geom::Point::new(chars_rect.x + t.mm(8.0), chars_rect.center().y);
        let more = crate::geom::Point::new(chars_rect.right() - t.mm(8.0), chars_rect.center().y);
        use crate::ui::gesture::Gesture;
        let gesture = |page: &mut SettingsPage<PagesPage>, g| {
            let mut redraw = false;
            super::super::screen::tests::with_cx(&t, screen, &mut redraw, |cx| {
                page.on_gesture(g, cx);
            });
            if redraw {
                draw(page, &t, screen);
            }
        };
        let tap_at = |page: &mut SettingsPage<PagesPage>, p| {
            gesture(page, Gesture::Down(p));
            gesture(page, Gesture::Tap(p));
        };
        tap_at(&mut numbers, more);
        assert_eq!(store.settings().page_chars(), 1_900, "steps up by 100");
        draw(&mut numbers, &t, screen);
        tap_at(&mut numbers, less);
        tap_at(&mut numbers, less);
        assert_eq!(store.settings().page_chars(), 1_700, "steps down by 100");
        // Holding Characters per page saves once on lift, shows the pending
        // value, blocks auto-rotation while held, and flushes on sleep, pop
        // and quit.
        assert!(numbers.can_auto_turn());
        let saves_before = store.settings_saves();
        gesture(&mut numbers, Gesture::Down(more));
        gesture(&mut numbers, Gesture::LongPress(more));
        assert_eq!(store.settings_saves(), saves_before, "not flushed mid-hold");
        assert_eq!(store.settings().page_chars(), 1_700, "store still has old value");
        assert_eq!(numbers.page.page_chars.value, "1800", "row shows pending value");
        assert!(!numbers.can_auto_turn(), "auto-rotation waits while held");
        let repeat = numbers.deadline().expect("a held stepper repeats after redraw");
        let mut tick_redraw = false;
        super::super::screen::tests::with_cx(&t, screen, &mut tick_redraw, |cx| {
            cx.now = repeat;
            numbers.on_tick(cx);
        });
        assert!(tick_redraw);
        draw(&mut numbers, &t, screen);
        assert_eq!(store.settings_saves(), saves_before, "still held");
        assert_eq!(numbers.page.page_chars.value, "1900", "row shows updated pending value");
        assert!(!numbers.can_auto_turn());
        gesture(&mut numbers, Gesture::End(more));
        assert_eq!(store.settings_saves(), saves_before + 1, "saved once on lift");
        assert_eq!(store.settings().page_chars(), 1_900);
        assert!(numbers.can_auto_turn());
        assert!(numbers.deadline().is_none());

        // Sleep while held saves the pending value.
        let saves_before = store.settings_saves();
        gesture(&mut numbers, Gesture::Down(more));
        gesture(&mut numbers, Gesture::LongPress(more));
        assert_eq!(store.settings_saves(), saves_before);
        assert!(!numbers.can_auto_turn());
        numbers.on_sleep();
        assert_eq!(store.settings_saves(), saves_before + 1);
        assert_eq!(store.settings().page_chars(), 2_000);
        assert!(numbers.can_auto_turn());

        // Pop (Back) while held saves the pending value.
        let saves_before = store.settings_saves();
        gesture(&mut numbers, Gesture::Down(more));
        gesture(&mut numbers, Gesture::LongPress(more));
        assert_eq!(store.settings_saves(), saves_before);
        let (action, _) = tap(&mut numbers, &t, screen, super::super::screen::tests::back(&t));
        assert!(matches!(action, Action::Pop));
        assert_eq!(store.settings_saves(), saves_before + 1);
        assert_eq!(store.settings().page_chars(), 2_100);
        assert!(numbers.can_auto_turn());

        // Quit while held saves the pending value.
        let saves_before = store.settings_saves();
        gesture(&mut numbers, Gesture::Down(more));
        gesture(&mut numbers, Gesture::LongPress(more));
        assert_eq!(store.settings_saves(), saves_before);
        numbers.on_quit().unwrap();
        assert_eq!(store.settings_saves(), saves_before + 1);
        assert_eq!(store.settings().page_chars(), 2_200);
        assert!(numbers.can_auto_turn());
        // At the extremes the stepper refuses to move.
        store.update_settings(|s| s.page_chars = Some(500)).unwrap();
        draw(&mut numbers, &t, screen);
        tap_at(&mut numbers, less);
        assert_eq!(store.settings().page_chars(), 500);
        store.update_settings(|s| s.page_chars = Some(5_000)).unwrap();
        draw(&mut numbers, &t, screen);
        tap_at(&mut numbers, more);
        assert_eq!(store.settings().page_chars(), 5_000);
        let both = store.clone().with_page_buttons(true).with_frame_tap(true);
        let mut page = SettingsPage::new(&t, screen, both.clone(), ReadingPage::new(env(&both)));
        draw(&mut page, &t, screen);
        assert!(!store.settings().double_tap_turn, "off by default");
        for id in ["swap", "double_tap"] {
            let switch = page.control(id);
            tap(&mut page, &t, screen, switch);
            draw(&mut page, &t, screen);
        }
        assert!(store.settings().swap_page_buttons && store.settings().double_tap_turn);

        let mut zones = SettingsPage::new(&t, screen, store.clone(), TapZonesPage::new(screen, store.clone()));
        draw(&mut zones, &t, screen);
        let left_handed = zones.control("zones").columns(3, 0)[1];
        tap(&mut zones, &t, screen, left_handed);
        assert_eq!(store.settings().tap_zones, TapZones::Mirrored);
        let corner = zones.control("corner");
        tap(&mut zones, &t, screen, corner);
        assert!(!store.settings().bookmark_corner);
        let mark = zones.control("reading_mark");
        tap(&mut zones, &t, screen, mark);
        assert!(!store.settings().reading_mark);
    }

    /// Choosing saves the default at once; the colour row is there only on
    /// colour screens.
    #[test]
    fn highlights_save_the_default_and_the_colour_row_shows_only_on_colour_screens() {
        use crate::annotations::Mark;
        let dir = tempfile::tempdir().unwrap();
        let gray = Store::at(dir.path().join("data"));
        let colour = gray.clone().with_color(crate::gfx::ColorMode::Color32);
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, colour.clone(), HighlightsPage::new(colour.clone()));
        draw(&mut page, &t, screen);
        let underline = page.control("style").columns(3, 0)[1];
        tap(&mut page, &t, screen, underline);
        draw(&mut page, &t, screen);
        let blue = page.control("color").columns(5, 0)[2];
        tap(&mut page, &t, screen, blue);
        assert_eq!(colour.settings().highlight, Mark { style: Style::Underline, color: Color::Blue });
        let page = SettingsPage::new(&t, screen, gray.clone(), HighlightsPage::new(gray));
        assert!(!page.row_ids().contains(&"color"));
    }
}
