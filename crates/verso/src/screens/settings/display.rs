//! Settings → Display: orientation (the rotation picker, and Auto-rotate's
//! four modes on Kindles with a motion sensor), the link to Full refresh, Page turn animation
//! (on Kindles whose display can), Font's own hinting, and the Interface
//! (font, Dark mode, Top Drawer) and Sleep screen pages.
use crate::document::FontHinting;
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, TextRenderer};
use crate::i18n::{self, L10n};
use crate::platform::Orientation;
use crate::screens::format;
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::{AutoRotate, Settings, Store};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{List, ListEvent, Pager, PagerEvent, RotationPicker, Row as ListRow, TopBar, rotation_picker};

use super::layout::{LABEL_MM, NOTE_GAP_MM};
use super::model::{Page, Row, RowEvent, RowId, Section};
use super::{Env, PageId, SettingsScreen, join, save};

pub(super) fn summary(s: &Settings, store: &Store) -> String {
    let l10n = store.l10n();
    let orientation = if s.auto_rotate.is_on() && store.has_accelerometer() {
        let key = match s.auto_rotate {
            AutoRotate::Portrait => "display-auto-rotate-portrait",
            AutoRotate::Landscape => "display-auto-rotate-landscape",
            _ => "rotation-auto-rotate",
        };
        l10n.t(key)
    } else {
        let key = match store.orientation() {
            Orientation::Portrait => "orientation-portrait",
            Orientation::Landscape => "orientation-landscape",
            Orientation::PortraitFlipped => "orientation-portrait-flipped",
            Orientation::LandscapeFlipped => "orientation-landscape-flipped",
        };
        l10n.t(key)
    };
    join(&[
        Some(orientation.into_owned()),
        Some(super::refresh::pages_summary(s, l10n)),
        s.dark_mode.then(|| l10n.t("display-summary-dark").into_owned()),
    ])
}

pub(super) struct DisplayPage {
    env: Env,
    /// Orientation: the edge tapped becomes the top.
    rotation: RotationPicker,
}

impl DisplayPage {
    pub(super) fn new(env: Env) -> Self {
        let rotation = RotationPicker::new(env.store.orientation());
        Self { env, rotation }
    }

    /// The orientation row: its label and note on the left, the picker on
    /// the right, beside them rather than below (6" screens have no height
    /// to spare). The note's area.
    fn orientation_layout(t: &Theme, text: &mut TextRenderer, rect: Rect, l10n: L10n) -> (Rect, Rect) {
        let (w, h) = RotationPicker::size(t);
        let text_w = rect.w - w - t.mm(3.0);
        let hint_h =
            text.measure(&rotation_picker::hint(l10n), t.small.gray(INK2), Some(text_w as f32)).1.ceil() as i32;
        let note = Rect::new(rect.x, rect.y + t.mm(LABEL_MM + NOTE_GAP_MM), text_w, hint_h);
        let picker = Rect::new(rect.right() - w, rect.y, w, h);
        (picker, note)
    }
}

impl Page for DisplayPage {
    fn id(&self) -> PageId {
        PageId::Display
    }

    fn sections(&self) -> Vec<Section> {
        let store = &self.env.store;
        let s = store.settings();
        let l10n = store.l10n();
        let mut orientation = vec![
            Row::custom("orientation", l10n.t("display-orientation")).keywords(l10n.keywords("display-kw-orientation")),
        ];
        if store.has_accelerometer() {
            let selected = AutoRotate::ALL.iter().position(|&m| m == s.auto_rotate);
            orientation.push(
                Row::choice(
                    "auto_rotate",
                    rotation_picker::auto(l10n),
                    AutoRotate::ALL.map(|m| format::auto_rotate_label(m, l10n)),
                    selected,
                )
                .proportional()
                .note(l10n.t("display-auto-rotate-note"))
                .keywords(l10n.keywords("display-kw-auto-rotate")),
            );
        }
        let mut refresh = vec![
            Row::link("refresh", PageId::Refresh.title(l10n))
                .value(PageId::Refresh.summary(store))
                .opens(PageId::Refresh),
        ];
        if store.has_page_animation() {
            refresh.push(
                Row::switch("page_animation", l10n.t("display-page-animation"), s.page_animation)
                    .note(l10n.t("display-page-animation-note"))
                    .keywords(l10n.keywords("display-kw-animation")),
            );
        }
        refresh.push(
            Row::switch("hinting", l10n.t("display-hinting"), s.font_hinting == FontHinting::FontsOwn)
                .note(l10n.t("display-hinting-note"))
                .keywords(l10n.keywords("display-kw-hinting")),
        );
        vec![
            Section::new(orientation),
            Section::new(refresh),
            Section::new(vec![
                super::interface::link(store, "interface", PageId::Interface),
                Row::link("sleep", PageId::SleepScreen.title(l10n))
                    .value(PageId::SleepScreen.summary(store))
                    .opens(PageId::SleepScreen),
            ]),
        ]
    }

    fn on_row(&mut self, id: RowId, event: RowEvent, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        match (id, event) {
            ("hinting", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-font-hinting", |s| {
                    s.font_hinting = if on { FontHinting::FontsOwn } else { FontHinting::Automatic }
                });
            }
            ("page_animation", RowEvent::Switch(on)) => {
                save(store, cx, "settings-what-page-animation", |s| s.page_animation = on);
            }
            ("auto_rotate", RowEvent::Choose(i)) => {
                // Off locks the screen where it is now.
                let (mode, shown) = (AutoRotate::ALL[i], store.orientation());
                let saved = save(store, cx, "settings-what-auto-rotate", |s| {
                    s.auto_rotate = mode;
                    if !mode.is_on() {
                        s.orientation = shown;
                    }
                });
                return if saved { Action::AutoRotate(mode) } else { Action::None };
            }
            ("interface", RowEvent::Tap) => {
                return Action::Push(PageId::Interface.open(cx.theme, cx.screen, &self.env));
            }
            ("refresh", RowEvent::Tap) => {
                return Action::Push(PageId::Refresh.open(cx.theme, cx.screen, &self.env));
            }
            ("sleep", RowEvent::Tap) => return Action::Push(PageId::SleepScreen.open(cx.theme, cx.screen, &self.env)),
            _ => {}
        }
        Action::None
    }

    fn custom_height(&self, _id: RowId, w: i32, t: &Theme, text: &mut TextRenderer) -> i32 {
        let (picker, note) = Self::orientation_layout(t, text, Rect::new(0, 0, w, 0), self.env.store.l10n());
        picker.bottom().max(note.bottom())
    }

    fn draw_custom(&mut self, _id: RowId, rect: Rect, cx: &mut DrawCx) {
        let t = cx.theme;
        let (picker, note) = Self::orientation_layout(t, cx.text, rect, cx.l10n);
        cx.section_label(&cx.l10n.t("display-orientation"), Rect::new(rect.x, rect.y, note.w, t.mm(LABEL_MM)));
        cx.paragraph(&rotation_picker::hint(cx.l10n), t.small.gray(INK2), note, HAlign::Left);
        self.rotation.orientation = self.env.store.orientation();
        self.rotation.place(Point::new(picker.x, picker.y), t);
        self.rotation.draw(cx);
    }

    fn custom_pressed(&self) -> u32 {
        self.rotation.pressed().map_or(0, |edge| edge as u32 + 1)
    }

    /// An arrow locks the screen that way, ▲ too while auto-rotate is on.
    fn custom_gesture(&mut self, _id: RowId, _rect: Rect, g: &Gesture, cx: &mut EventCx) -> Action {
        let store = &self.env.store;
        let auto = store.has_accelerometer() && store.settings().auto_rotate.is_on();
        if let Some(orientation) = self.rotation.on_gesture(g)
            && (orientation != self.rotation.orientation || auto)
            && save(store, cx, "settings-what-orientation", |s| {
                s.orientation = orientation;
                s.auto_rotate = AutoRotate::Off;
            })
        {
            return Action::Orientation(orientation);
        }
        Action::None
    }
}

pub(super) struct LanguageScreen {
    env: Env,
    screen: Rect,
    top: TopBar,
    list: List,
    pager: Pager,
}

impl LanguageScreen {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env) -> Self {
        let mut top = TopBar::new(PageId::Language.title(env.store.l10n()), true);
        top.show_battery = true;
        top.place(screen, t);
        let mut this = Self { env, screen, top, list: List::new(Vec::new()), pager: Pager::new(1) };
        this.reload(t);
        this
    }

    fn reload(&mut self, t: &Theme) {
        let current = self.env.store.l10n().code();
        let rows = i18n::locales()
            .iter()
            .map(|&loc| {
                let row = ListRow::new(loc.name());
                if loc.code() == current { row.check() } else { row }
            })
            .collect();
        let page = self.list.page;
        self.list = List::new(rows);
        self.list.page = page;
        let below = self.screen.split_top(t.top_bar).1;
        let pager_h = t.button_h + t.margin;
        let (list_rect, pager_rect) = (
            Rect { h: below.h - pager_h, ..below },
            Rect::new(below.x + t.margin, below.bottom() - pager_h, below.w - 2 * t.margin, t.button_h),
        );
        self.list.place(list_rect, t.row, t.margin);
        self.pager.place(pager_rect, t);
        self.pager.set(self.list.page, self.list.paging().pages());
    }
}

impl Screen for LanguageScreen {
    fn name(&self) -> &'static str {
        PageId::Language.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::Language));
    }

    fn can_auto_turn(&self) -> bool {
        true
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        cx.fill(self.screen, PAPER);
        self.top.draw(cx);
        self.list.draw(cx);
        if self.list.paging().pages() > 1 {
            self.pager.draw(cx);
        }
    }

    /// Page buttons page the list, as the pager's arrows do.
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if let Some(p) = self.pager.on_key(key) {
            self.list.page = p;
            cx.redraw();
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if self.top.on_gesture(&g) {
            return Action::Pop;
        }
        if self.list.paging().pages() > 1
            && let Some(PagerEvent::Changed(p)) = self.pager.on_gesture(&g)
        {
            self.list.page = p;
            self.pager.set(p, self.list.paging().pages());
            cx.redraw();
            return Action::None;
        }
        let before = self.list.visual_state();
        let event = self.list.on_gesture(&g);
        if event.is_some() || self.list.visual_state() != before {
            cx.redraw();
        }
        // A swipe on the list turns its page, after the list has let the
        // touch go so no row stays pressed.
        if let Gesture::Swipe { dir, from, .. } = g
            && self.list.rect().contains(from)
            && let Some(p) = self.pager.on_swipe(dir)
        {
            self.list.page = p;
            cx.redraw();
            return Action::None;
        }
        if let Some(ListEvent::Tapped(i)) = event
            && let Some(&loc) = i18n::locales().get(i)
            && loc != cx.l10n
        {
            if save(&self.env.store, cx, "settings-what-language", |s| s.set_language(loc.code())) {
                self.reload(cx.theme);
                return Action::Language;
            }
            self.reload(cx.theme);
        }
        Action::None
    }
}

#[cfg(test)]
mod tests {
    use super::super::screen::SettingsPage;
    use super::super::screen::tests::{draw, env, tap};
    use super::*;
    use crate::platform::Edge;

    #[test]
    fn rotation_picker_saves_and_turns_the_screen() {
        use crate::platform::Orientation::*;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut page = SettingsPage::new(&t, screen, store.clone(), DisplayPage::new(env(&store)));
        draw(&mut page, &t, screen);
        let turned = |page: &mut SettingsPage<DisplayPage>, edge| {
            let arrow = page.page.rotation.arrow_rect(edge);
            match tap(page, &t, screen, arrow).0 {
                Action::Orientation(o) => Some(o),
                _ => None,
            }
        };
        // ▲ is the way it is already: nothing to save.
        assert_eq!(turned(&mut page, Edge::Top), None);
        assert_eq!(turned(&mut page, Edge::Left), Some(Landscape));
        assert_eq!(store.settings().orientation, Landscape);
        assert!(!page.row_ids().contains(&"auto_rotate"), "no sensor, no auto-rotate");
        assert!(!page.row_ids().contains(&"page_animation"), "no animating display, no switch");
        // With the sensor: auto-rotate turned the screen without saving, and
        // switching it off saves where it is.
        let store = store.with_accelerometer(true).with_page_animation(true);
        store.update_settings(|s| (s.orientation, s.auto_rotate) = (Portrait, AutoRotate::All)).unwrap();
        store.set_orientation_shown(PortraitFlipped);
        assert!(summary(&store.settings(), &store).starts_with("Auto-rotate · "));
        let mut page = SettingsPage::new(&t, screen, store.clone(), DisplayPage::new(env(&store)));
        draw(&mut page, &t, screen);
        assert_eq!(page.page.rotation.orientation, PortraitFlipped, "▲ is the way it's shown");
        let off = page.control("auto_rotate").columns(AutoRotate::ALL.len(), 0)[0];
        assert!(matches!(tap(&mut page, &t, screen, off).0, Action::AutoRotate(AutoRotate::Off)));
        let settings = store.settings();
        assert_eq!((settings.auto_rotate, settings.orientation), (AutoRotate::Off, PortraitFlipped));
        for (mode, want) in
            [(AutoRotate::Portrait, "Auto-rotate in portrait"), (AutoRotate::Landscape, "Auto-rotate in landscape")]
        {
            store.update_settings(|s| s.auto_rotate = mode).unwrap();
            assert!(summary(&store.settings(), &store).starts_with(&format!("{want} · ")));
        }
        store.update_settings(|s| s.auto_rotate = AutoRotate::Portrait).unwrap();
        assert_eq!(turned(&mut page, Edge::Top), Some(PortraitFlipped));
        assert_eq!(store.settings().auto_rotate, AutoRotate::Off);
        let switch = page.control("page_animation");
        tap(&mut page, &t, screen, switch);
        assert!(store.settings().page_animation);
    }
}
