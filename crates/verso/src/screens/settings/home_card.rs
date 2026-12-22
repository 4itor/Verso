//! Settings → Library → Home → Continue reading: a sketch of the card
//! with its five slots, drawn with Home's own card code
//! (`screens::books::continue_card`). The book is the current Continue
//! reading one from the small home summary, or a sample; tapping a slot
//! opens its picker and a choice saves at once.
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId};
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, TextRenderer};
use crate::home_card::{HomeCard, HomeItem};
use crate::i18n::L10n;
use crate::library::Book;
use crate::reader::reading_info::ReadingInfo;
use crate::screens::books::continue_card::{self, CardData, CardStyle, PreviewCover};
use crate::screens::format;
use crate::screens::{Action, EventCx};
use crate::store::Store;
use crate::ui::gesture::Gesture;
use crate::ui::theme::Theme;
use crate::ui::widget::DrawCx;
use crate::ui::widget::{Press, PressEvent};
use crate::ui::widgets::{MenuEvent, PopupMenu};

/// One of the card's five slots, as the page addresses them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Under,
    Row(usize, usize),
}
impl Slot {
    const ALL: [Slot; 5] = [Slot::Under, Slot::Row(0, 0), Slot::Row(0, 1), Slot::Row(1, 0), Slot::Row(1, 1)];

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).expect("a known slot")
    }
    fn item(self, card: &HomeCard) -> Option<HomeItem> {
        match self {
            Self::Under => card.under_author,
            Self::Row(r, c) => card.rows[r][c],
        }
    }
    fn set(self, card: &mut HomeCard, item: Option<HomeItem>) {
        match self {
            Self::Under => card.under_author = item,
            Self::Row(r, c) => card.rows[r][c] = item,
        }
    }
    /// The items this slot may hold: every one under the author, and
    /// everything but the synopsis in a row.
    fn items(self) -> impl Iterator<Item = HomeItem> {
        HomeItem::ALL.into_iter().filter(move |i| self == Self::Under || i.in_row())
    }
    /// The right half of a row.
    fn right(self) -> bool {
        matches!(self, Self::Row(_, 1))
    }
}

/// The sketch's geometry in the custom row's `rect`: the card's cover and
/// text half, and every slot. Slots never collapse; each is a touch target
/// tall.
struct Sketch {
    height: i32,
    cover: Rect,
    section: Rect,
    title: Rect,
    title_lines: usize,
    author: Rect,
    /// The progress line and the percentage's box.
    bar: Rect,
    percent: Rect,
    slots: [Rect; 5],
}
impl Sketch {
    fn new(t: &Theme, text: &mut TextRenderer, rect: Rect, title: &str) -> Self {
        let style = CardStyle::sketch(t);
        let gap = t.mm(3.2);
        let cover_w = (rect.w * 26 / 100).clamp(t.mm(12.0), t.mm(24.0));
        let text_x = rect.x + cover_w + gap;
        let text_w = (rect.right() - text_x).max(1);
        let (_, measured) = text.measure(title, style.title, Some(text_w as f32));
        let title_lines = ((measured / style.title.line_height()).round() as i32).clamp(1, 2) as usize;
        let lh = style.title.line_height().round() as i32;
        let section = Rect::new(text_x, rect.y + style.pad_top, text_w, style.section_h);
        let title = Rect::new(text_x, section.bottom() + style.title_gap, text_w, title_lines as i32 * lh);
        let author = Rect::new(text_x, title.bottom() + style.author_gap, text_w, style.author_h);
        let mut slots = [Rect::default(); 5];
        let mut y = author.bottom() + style.under_gap;
        slots[0] = Rect::new(text_x, y, text_w, style.slot_h);
        y += style.slot_h + style.under_gap;
        let half = (text_w - gap).max(1) / 2;
        for r in 0..2 {
            slots[1 + 2 * r] = Rect::new(text_x, y, half, style.slot_h);
            slots[2 + 2 * r] = Rect::new(text_x + text_w - half, y, half, style.slot_h);
            y += style.slot_h + style.under_gap;
        }
        // The progress band, as in the real card: the line and the percent.
        let pct_w = text.width("100%", style.percent).ceil() as i32 + 2;
        let bar = Rect::new(
            text_x,
            y + style.band_h / 2 - style.line_h / 2,
            (text_w - pct_w - style.band_h / 2).max(1),
            style.line_h,
        );
        let percent = Rect::new(text_x + text_w - pct_w, y, pct_w, style.band_h);
        let height = (y + style.band_h + style.pad_top - rect.y).max(cover_w * 3 / 2);
        Self {
            height,
            cover: Rect::new(rect.x, rect.y, cover_w, cover_w * 3 / 2),
            section,
            title,
            title_lines,
            author,
            bar,
            percent,
            slots,
        }
    }
}

/// The sketch's book: the Continue reading book from the small home
/// summary, or a sample when there is none.
struct PreviewBook {
    /// None for the sample.
    book: Option<Book>,
    title: String,
    author: String,
    series: Option<String>,
    progress: u32,
    info: Option<ReadingInfo>,
    synopsis: Option<String>,
}
impl PreviewBook {
    fn read(store: &Store, l10n: L10n) -> Self {
        let summary = store.home_summary();
        if let Some(entry) = summary.as_ref().and_then(|s| s.resume()) {
            let saved = store
                .home_synopsis()
                .filter(|s| s.id == entry.book.id && s.stamp == entry.book.stamp && !s.text.is_empty());
            return Self {
                book: Some(entry.book.clone()),
                title: entry.book.metadata.title.clone(),
                author: entry.book.metadata.authors.clone(),
                series: format::series_label(&entry.book.metadata, l10n),
                progress: entry.status.progress,
                info: entry.status.reading_info.as_deref().cloned(),
                synopsis: saved.map(|s| s.text),
            };
        }
        Self {
            book: None,
            title: l10n.t("home-card-sample-title").into_owned(),
            author: l10n.t("home-card-sample-author").into_owned(),
            series: Some(l10n.fmt(
                "book-series-number",
                &[("series", l10n.t("home-card-sample-series").into()), ("number", "2".into())],
            )),
            progress: 3_400,
            info: Some(ReadingInfo {
                chapter_head: l10n.t("home-card-sample-chapter").into_owned(),
                left: 12,
                chapter_page: "3 / 15".into(),
                page_total: "41 / 320".into(),
                chapter_minutes: Some(14),
                book_minutes: Some(260),
                ..ReadingInfo::default()
            }),
            synopsis: Some(l10n.t("home-card-sample-synopsis").into_owned()),
        }
    }
    /// The book whose cover the sketch draws; the sample has only its names,
    /// so it shows as a title card.
    fn cover_book(&self) -> Book {
        self.book.clone().unwrap_or_else(|| Book {
            path: Default::default(),
            id: String::new(),
            annotation_id: Default::default(),
            legacy_id: Default::default(),
            fingerprint: Default::default(),
            fingerprint_attempted: false,
            stamp: Default::default(),
            metadata: crate::library::Metadata {
                title: self.title.clone(),
                authors: self.author.clone(),
                ..Default::default()
            },
            error: None,
            cover: crate::library::Cover::Pending,
            available: false,
            metadata_pending: false,
            drm_protected: false,
        })
    }
    fn data(&self) -> CardData<'_> {
        CardData {
            title: &self.title,
            author: &self.author,
            series: self.series.as_deref(),
            progress: self.progress,
            info: self.info.as_ref(),
            synopsis: self.synopsis.as_deref(),
        }
    }
}

/// Settings → Library → Home → Continue reading.
pub(super) struct HomeCardPage {
    env: Env,
    /// The sketch's book, read when the page opens.
    book: PreviewBook,
    cover: PreviewCover,
    /// The slot being chosen, with its menu.
    picker: Option<(Slot, PopupMenu)>,
    /// The slot the finger is on, for the pressed sketch.
    pressed: Option<Slot>,
    press: Press,
    /// The slot rects from the last draw, where touches are taken.
    drawn: [Rect; 5],
}

impl HomeCardPage {
    pub(super) fn new(env: Env) -> Self {
        let book = PreviewBook::read(&env.store, env.store.l10n());
        let cover = PreviewCover::new(book.cover_book());
        Self { env, book, cover, picker: None, pressed: None, press: Press::default(), drawn: [Rect::default(); 5] }
    }

    fn card(&self) -> HomeCard {
        self.env.store.settings().home_card
    }

    fn slot_at(&self, p: Point) -> Option<Slot> {
        Slot::ALL.into_iter().zip(self.drawn).find(|(_, r)| r.contains(p)).map(|(s, _)| s)
    }

    fn open_picker(&mut self, slot: Slot, anchor: Point, cx: &mut EventCx) {
        let current = slot.item(&self.card());
        let items = std::iter::once(cx.l10n.t("layout-picker-nothing"))
            .chain(slot.items().map(|i| format::home_item_label(i, cx.l10n)))
            .map(|label| (None, label.into_owned()))
            .collect();
        let mut menu = PopupMenu::open(items, anchor, cx.screen, cx.theme);
        menu.set_checked(Some(current.and_then(|c| slot.items().position(|i| i == c)).map_or(0, |i| i + 1)));
        self.picker = Some((slot, menu));
        cx.redraw();
    }

    fn draw_sketch(&mut self, cx: &mut DrawCx, rect: Rect) {
        let t = cx.theme;
        let card = self.card();
        let data = self.book.data();
        let sketch = Sketch::new(t, cx.text, rect, data.title);
        self.drawn = sketch.slots;
        let style = CardStyle::sketch(t);
        self.cover.draw(cx, sketch.cover, &self.env.store);
        cx.section_label(&cx.l10n.t("home-continue-reading"), sketch.section);
        cx.text.draw_lines(cx.canvas, data.title, style.title, sketch.title, HAlign::Left, sketch.title_lines);
        cx.line(data.author, style.author, sketch.author, HAlign::Left);
        for (i, slot) in Slot::ALL.into_iter().enumerate() {
            let item = slot.item(&card);
            let text = item.and_then(|i| continue_card::slot_text_sketch(i, &data, cx.l10n));
            let pressed = self.pressed == Some(slot) && self.press.is_down();
            continue_card::draw_slot_sketch(cx, sketch.slots[i], item, text.as_ref(), slot.right(), pressed);
        }
        continue_card::draw_progress(cx, sketch.bar, sketch.percent, data.progress, &style);
    }
}

impl Page for HomeCardPage {
    fn id(&self) -> PageId {
        PageId::HomeCard
    }

    fn sections(&self) -> Vec<Section> {
        let l10n = self.env.store.l10n();
        vec![Section::new(vec![Row::custom("card", ""), Row::text("hint", l10n.t("home-card-hint"))]).wide()]
    }

    fn on_row(&mut self, _id: RowId, _event: RowEvent, _cx: &mut EventCx) -> Action {
        Action::None
    }

    fn custom_height(&self, id: RowId, w: i32, t: &Theme, text: &mut TextRenderer) -> i32 {
        if id != "card" {
            return 0;
        }
        Sketch::new(t, text, Rect::new(0, 0, w, 0), &self.book.title).height
    }

    fn draw_custom(&mut self, id: RowId, rect: Rect, cx: &mut DrawCx) {
        if id == "card" {
            self.draw_sketch(cx, rect);
        }
    }

    fn custom_gesture(&mut self, id: RowId, _rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        if id != "card" {
            return Action::None;
        }
        if let Gesture::Down(p) = *g {
            self.pressed = self.slot_at(p);
        }
        let Some(slot) = self.pressed else { return Action::None };
        let event = self.press.on_gesture(g, self.drawn[slot.index()]);
        if !self.press.is_down() {
            self.pressed = None;
        }
        if matches!(event, Some(PressEvent::Tap | PressEvent::LongPressEnd)) {
            let anchor = self.drawn[slot.index()].center();
            self.open_picker(slot, anchor, cx);
        }
        Action::None
    }

    fn custom_pressed(&self) -> u32 {
        self.pressed.map_or(0, |s| s.index() as u32 + 1)
    }

    fn has_overlay(&self) -> bool {
        self.picker.is_some()
    }

    fn draw_overlay(&mut self, cx: &mut DrawCx) {
        if let Some((_, menu)) = &self.picker {
            menu.draw(cx);
        }
    }

    fn overlay_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if let Some((slot, menu)) = &mut self.picker {
            let slot = *slot;
            match menu.on_gesture(g, cx.theme) {
                Some(MenuEvent::Chosen(i)) => {
                    let item = i.checked_sub(1).and_then(|k| slot.items().nth(k));
                    super::save(&self.env.store, cx, "settings-what-home-card", |s| slot.set(&mut s.home_card, item));
                    self.picker = None;
                }
                Some(MenuEvent::Dismissed) => self.picker = None,
                _ => {}
            }
            cx.redraw();
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen::tests::{env, with_cx};
    use super::*;
    use crate::gfx::{Canvas, IconRenderer};
    use crate::store::Store;

    /// Draws the sketch once, as the page's own draw does, so its slots are
    /// placed for touches.
    fn draw_sketch(page: &mut HomeCardPage, t: &Theme, screen: Rect) -> Rect {
        let rect = Rect::new(t.margin, t.top_bar, screen.w - 2 * t.margin, screen.h - t.top_bar - t.margin);
        let (mut canvas, mut text, mut icons) =
            (Canvas::new(screen.w as u32, screen.h as u32), TextRenderer::new(), IconRenderer::default());
        let mut hints = Vec::new();
        page.draw_custom("card", rect, &mut DrawCx::english(&mut canvas, &mut text, &mut icons, t, &mut hints));
        rect
    }

    fn tap_slot(page: &mut HomeCardPage, t: &Theme, screen: Rect, rect: Rect, slot: Slot) {
        let at = page.drawn[slot.index()].center();
        with_cx(t, screen, &mut false, |cx| {
            page.custom_gesture("card", rect, &Gesture::Down(at), cx);
            page.custom_gesture("card", rect, &Gesture::Tap(at), cx);
        });
    }

    fn tap_menu(page: &mut HomeCardPage, t: &Theme, screen: Rect, item: usize) {
        let rect = page.picker.as_ref().expect("a picker is open").1.item_rects(t)[item];
        with_cx(t, screen, &mut false, |cx| {
            page.overlay_gesture(&Gesture::Down(rect.center()), cx);
            page.overlay_gesture(&Gesture::Tap(rect.center()), cx);
        });
    }

    #[test]
    fn tapping_a_slot_picks_its_item_and_saves() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let t = Theme::for_dpi(300);
        let screen = Rect::new(0, 0, 1272, 1696);
        let mut page = HomeCardPage::new(env(&store));
        assert_eq!(page.card(), HomeCard::default());
        let rect = draw_sketch(&mut page, &t, screen);
        // Under the author: "Nothing" and all ten items; the second is Series.
        tap_slot(&mut page, &t, screen, rect, Slot::Under);
        assert!(page.has_overlay());
        assert_eq!(page.picker.as_ref().unwrap().1.item_rects(&t).len(), HomeItem::ALL.len() + 1);
        tap_menu(&mut page, &t, screen, 1);
        assert!(!page.has_overlay());
        assert_eq!(store.settings().home_card.under_author, Some(HomeItem::Series));
        // A row slot has no synopsis among its items.
        tap_slot(&mut page, &t, screen, rect, Slot::Row(1, 0));
        assert_eq!(page.picker.as_ref().unwrap().1.item_rects(&t).len(), HomeItem::ALL.len());
        tap_menu(&mut page, &t, screen, 1);
        assert_eq!(store.settings().home_card.rows[1][0], Some(HomeItem::Series));
        // "Nothing" empties a slot again.
        tap_slot(&mut page, &t, screen, rect, Slot::Under);
        tap_menu(&mut page, &t, screen, 0);
        assert_eq!(store.settings().home_card.under_author, None);
    }
}
