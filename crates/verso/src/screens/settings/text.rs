//! Settings → Reading → Text: global typography controls (`TextSheet` and
//! `FontList`) with a live sample preview above the sheet. Changes save
//! immediately on tap (or on lift after a held stepper) and apply to all books.
use std::time::Instant;

use crate::document::{Alignment, FontFace, PUBLISHER_FONT, Paragraphs, Typography};
use crate::geom::Rect;
use crate::gfx::{Family, HAlign, TextRenderer, TextStyle, Weight};
use crate::i18n::L10n;
use crate::platform::KeyAction;
use crate::screens::downloads::DownloadsScreen;
use crate::screens::text_sheet::{FirstFont, FontEvent, FontList, MoreFonts, TextEvent, TextSheet};
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::Settings;
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK, INK2, PAPER, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::TopBar;

use super::{Env, PageId, PendingSave, SettingsScreen};

/// Current font and size, for Reading's link row and Settings search.
pub(super) fn summary(s: &Settings, l10n: L10n) -> String {
    let font = crate::gfx::isolate_bidi(&s.typography.font);
    l10n.fmt("text-summary", &[("font", font.into()), ("size", (s.typography.size_pt.round() as i32).into())])
}

pub(super) struct TextScreen {
    env: Env,
    screen: Rect,
    top: TopBar,
    typography: Typography,
    sheet: TextSheet,
    font_list: Option<FontList>,
    fonts: Vec<FontFace>,
    fonts_pending: bool,
    pending: PendingSave,
}

impl TextScreen {
    pub(super) fn new(t: &Theme, screen: Rect, env: Env) -> Self {
        let mut top = TopBar::new(PageId::Text.title(env.store.l10n()), true);
        top.show_battery = true;
        top.place(screen, t);
        let typography = env.store.settings().typography;
        let pending = PendingSave::new(&env.store);
        let fonts = env.store.fonts();
        let fonts_pending = env.store.fonts_pending();
        let sheet = TextSheet::embedded(t, screen, &typography, env.store.l10n());
        Self { env, screen, top, typography, sheet, font_list: None, fonts, fonts_pending, pending }
    }

    fn open_fonts(&mut self, t: &Theme) {
        self.fonts = self.env.store.fonts();
        self.fonts_pending = self.env.store.fonts_pending();
        let more = MoreFonts::new(&self.env.store.updates().offers(), self.env.store.l10n());
        self.font_list = Some(
            FontList::embedded(t, self.screen, &self.fonts, FirstFont::Publisher, &self.typography.font, more)
                .with_loading(self.fonts_pending),
        );
    }

    /// Note and sample preview rects between the top bar and the active sheet.
    fn preview_rects(&self, t: &Theme) -> (Rect, Rect) {
        let note_h = (t.small.size * 1.3).ceil() as i32;
        let note = Rect::new(
            self.screen.x + t.margin,
            self.top.rect().bottom() + t.mm(2.0),
            self.screen.w - 2 * t.margin,
            note_h,
        );
        let sample_y = note.bottom() + t.mm(2.0);
        let sample_bottom = self.sheet.top() - t.mm(2.5);
        let sample = Rect::new(
            self.screen.x + t.margin,
            sample_y,
            self.screen.w - 2 * t.margin,
            (sample_bottom - sample_y).max(0),
        );
        (note, sample)
    }

    /// Typeface for the sample preview. `PUBLISHER_FONT` (or an unknown name)
    /// falls back to Literata (`Family::Serif`) rather than registering an
    /// unknown name that cosmic-text would substitute with Inter.
    fn preview_family(&self, text: &mut TextRenderer) -> Family {
        let name = self.typography.font.as_str();
        if name.is_empty() || name == PUBLISHER_FONT {
            return Family::Serif;
        }
        match self.fonts.iter().find(|f| f.name == name) {
            Some(face) => text.book_family(&face.name, face.file.as_deref()),
            None => Family::Serif,
        }
    }

    fn save_typography(&mut self, cx: &mut EventCx) {
        if !self.pending.save_now(&self.env.store, cx, "settings-what-text", |s| s.typography = self.typography.clone())
        {
            self.typography = self.env.store.settings().typography;
            self.sheet.sync(&self.typography);
        }
    }

    fn flush_save(&mut self, cx: &mut EventCx) {
        if !self.pending.flush(&self.env.store, cx, "settings-what-text", |(), s| {
            s.typography = self.typography.clone();
        }) {
            self.typography = self.env.store.settings().typography;
            self.sheet.sync(&self.typography);
        }
    }
}

impl Screen for TextScreen {
    fn name(&self) -> &'static str {
        PageId::Text.log_name()
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(SettingsScreen::Page(PageId::Text));
    }

    fn can_auto_turn(&self) -> bool {
        !self.pending.is_pending() && self.font_list.is_none()
    }

    fn busy(&self) -> bool {
        self.fonts_pending
    }

    fn deadline(&self) -> Option<Instant> {
        self.font_list.is_none().then(|| self.sheet.deadline()).flatten()
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        cx.fill(self.screen, PAPER);
        self.top.draw(cx);
        let (note_rect, sample_rect) = self.preview_rects(t);
        cx.line(&cx.l10n.t("text-applies-all-books"), t.small.gray(INK2), note_rect, HAlign::Left);
        // Held sideways the font list covers the sample.
        let covered = self.font_list.as_ref().and_then(FontList::panel).is_some_and(|p| p.contains_rect(&sample_rect));
        if !sample_rect.is_empty() && !covered {
            let size = self.typography.font_px(t.dpi) as f32;
            let family = self.preview_family(cx.text);
            let weight = if self.typography.weight >= 500 { Weight::SemiBold } else { Weight::Regular };
            let style = TextStyle::new(size, weight, family).gray(INK);
            let line_height = (size * 1.2 * (self.typography.line_spacing as f32 / 100.0)).round();
            let indent = match self.typography.paragraphs {
                Paragraphs::Book | Paragraphs::Indented => true,
                Paragraphs::Spaced => self.typography.spaced_indent,
            };
            let para_gap = match self.typography.paragraphs {
                Paragraphs::Spaced => size * self.typography.paragraph_spacing as f32 / 100.0,
                Paragraphs::Book | Paragraphs::Indented => 0.0,
            };
            let justify = self.typography.alignment != Alignment::Left;
            let sample = [cx.l10n.t("text-sample-1").into_owned(), cx.l10n.t("text-sample-2").into_owned()];
            let sample_refs = [sample[0].as_str(), sample[1].as_str()];
            cx.text.draw_sample(cx.canvas, &sample_refs, style, line_height, indent, para_gap, justify, sample_rect);
        }
        if let Some(fonts) = &mut self.font_list {
            fonts.draw(cx);
        } else {
            self.sheet.draw(cx, &self.typography);
        }
    }

    fn on_key(&mut self, key: KeyAction, cx: &mut EventCx) -> Action {
        if let Some(fonts) = &mut self.font_list
            && fonts.on_key(key)
        {
            cx.redraw();
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        if let Some(fonts) = &mut self.font_list {
            let before = fonts.visual_state();
            let event = fonts.on_gesture(&g);
            if event.is_some() || fonts.visual_state() != before {
                cx.redraw();
            }
            match event {
                Some(FontEvent::Back | FontEvent::Close) => self.font_list = None,
                Some(FontEvent::Chosen(name)) => {
                    self.typography.font = name;
                    self.font_list = None;
                    self.save_typography(cx);
                }
                Some(FontEvent::More) => {
                    return Action::Push(Box::new(DownloadsScreen::new(
                        cx.theme,
                        self.screen,
                        self.env.store.clone(),
                        self.env.waker.clone(),
                    )));
                }
                None => {}
            }
            return Action::None;
        }
        if self.top.on_gesture(&g) {
            self.flush_save(cx);
            return Action::Pop;
        }
        let before = self.sheet.visual_state();
        let event = self.sheet.on_gesture(&g, &mut self.typography);
        if event.is_some() || self.sheet.visual_state() != before {
            cx.redraw();
        }
        match event {
            Some(TextEvent::Fonts) => {
                self.flush_save(cx);
                self.open_fonts(cx.theme);
            }
            Some(TextEvent::Changed) => {
                if self.sheet.deadline().is_some() {
                    self.pending.mark(());
                } else {
                    self.save_typography(cx);
                }
            }
            Some(TextEvent::Close) | None => {
                if self.sheet.deadline().is_none() {
                    self.flush_save(cx);
                }
            }
        }
        Action::None
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        if self.font_list.is_none() && self.sheet.on_tick(cx.now, &mut self.typography) {
            self.pending.mark(());
            cx.redraw();
        }
        Action::None
    }

    fn on_background(&mut self, cx: &mut EventCx) {
        if self.fonts_pending && !self.env.store.fonts_pending() {
            self.fonts = self.env.store.fonts();
            self.fonts_pending = false;
            if self.font_list.is_some() {
                self.open_fonts(cx.theme);
            }
            cx.redraw();
        }
        if self.pending.changed_elsewhere(&self.env.store) {
            self.typography = self.env.store.settings().typography;
            self.sheet.sync(&self.typography);
            cx.redraw();
        }
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        if self.font_list.is_some() {
            self.open_fonts(cx.theme);
        }
        if self.pending.changed_elsewhere(&self.env.store) {
            self.typography = self.env.store.settings().typography;
            self.sheet.sync(&self.typography);
        }
        cx.redraw();
    }

    fn on_sleep(&mut self) {
        self.pending.flush_on_sleep(&self.env.store, "text settings", |(), s| s.typography = self.typography.clone());
    }

    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.pending.flush_on_quit(&self.env.store, |(), s| s.typography = self.typography.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::super::screen::tests::{back, draw, env, tap, with_cx};
    use super::*;
    use crate::store::Store;
    use crate::ui::fit::SCREENS;

    const PW: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

    #[test]
    fn edits_save_and_font_picker_picks_and_waits_for_fonts() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Arc::new(Mutex::new(None));
        let store = Store::at(dir.path().join("data")).with_fonts(shared.clone());
        let t = Theme::for_dpi(300);
        let mut s = TextScreen::new(&t, PW, env(&store));
        assert!(s.busy(), "waiting for verso-book fonts");
        draw(&mut s, &t, PW);

        // Tap Size + saves immediately.
        let size_more = s.sheet.stepper_parts("Size").2;
        let before_size = store.settings().typography.size_pt;
        tap(&mut s, &t, PW, size_more);
        assert_eq!(store.settings().typography.size_pt, before_size + 1.0);

        // Hold-to-repeat on Size saves once when the finger lifts.
        let saves_before = store.settings_saves();
        let p = size_more.center();
        let mut redraw = false;
        with_cx(&t, PW, &mut redraw, |cx| {
            s.on_gesture(Gesture::Down(p), cx);
            s.on_gesture(Gesture::LongPress(p), cx);
        });
        assert!(s.pending.is_pending());
        assert_eq!(store.settings_saves(), saves_before, "not flushed mid-hold");
        let due = s.deadline().expect("repeat deadline");
        with_cx(&t, PW, &mut redraw, |cx| {
            cx.now = due;
            s.on_tick(cx);
        });
        assert_eq!(store.settings_saves(), saves_before, "still held");
        with_cx(&t, PW, &mut redraw, |cx| {
            s.on_gesture(Gesture::End(p), cx);
        });
        assert!(!s.pending.is_pending());
        assert_eq!(store.settings_saves(), saves_before + 1);
        assert_eq!(store.settings().typography.size_pt, before_size + 3.0);

        // Toggle Hyphenation saves immediately.
        let hyph = s.sheet.toggle_rect("Hyphenation");
        tap(&mut s, &t, PW, hyph);
        assert!(!store.settings().typography.hyphenate);

        // Format tab: Alignment & Paragraphs.
        let fmt_tab = s.sheet.tab_rect(1);
        tap(&mut s, &t, PW, fmt_tab);
        let align_left = s.sheet.segmented_rect("Alignment").columns(3, 0)[1];
        tap(&mut s, &t, PW, align_left);
        assert_eq!(store.settings().typography.alignment, Alignment::Left);
        let para_both = s.sheet.segmented_rect("Paragraphs").columns(4, 0)[3];
        tap(&mut s, &t, PW, para_both);
        assert_eq!(
            (store.settings().typography.paragraphs, store.settings().typography.spaced_indent),
            (Paragraphs::Spaced, true)
        );

        // Switch back to Text tab, open FontList while fonts are still pending.
        let text_tab = s.sheet.tab_rect(0);
        tap(&mut s, &t, PW, text_tab);
        let font_pill = s.sheet.font_rect();
        tap(&mut s, &t, PW, font_pill);
        assert!(s.font_list.is_some());
        assert!(!s.can_auto_turn(), "font picker open");
        draw(&mut s, &t, PW);

        // Fonts finish registering: on_background populates FontList.
        *shared.lock().unwrap() = Some(vec![
            FontFace { name: "Bookerly".into(), file: None },
            FontFace { name: "Literata".into(), file: None },
        ]);
        with_cx(&t, PW, &mut redraw, |cx| s.on_background(cx));
        assert!(!s.busy());
        draw(&mut s, &t, PW);

        // Row 0 is "Publisher font", row 1 is "Bookerly".
        let pub_row = s.font_list.as_ref().unwrap().row_rect(0);
        tap(&mut s, &t, PW, pub_row);
        assert!(s.font_list.is_none());
        assert_eq!(store.settings().typography.font, "Publisher font");
        assert_eq!(
            summary(&store.settings(), L10n::default()),
            format!("Publisher font · {} pt", (before_size + 3.0) as i32)
        );
        // Preview draws Publisher font cleanly (falls back to Literata).
        draw(&mut s, &t, PW);

        // Reopen font list, pick Bookerly.
        let font_pill = s.sheet.font_rect();
        tap(&mut s, &t, PW, font_pill);
        let bookerly_row = s.font_list.as_ref().unwrap().row_rect(1);
        tap(&mut s, &t, PW, bookerly_row);
        assert_eq!(store.settings().typography.font, "Bookerly");

        // Back arrow pops the screen.
        assert!(matches!(tap(&mut s, &t, PW, back(&t)).0, Action::Pop));
    }

    #[test]
    fn preview_fits_every_screen() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        for (w, h, dpi) in SCREENS {
            let (t, screen) = (Theme::for_dpi(dpi), Rect::new(0, 0, w, h));
            let mut s = TextScreen::new(&t, screen, env(&store));
            for tab in [0, 1] {
                if tab == 1 {
                    let fmt = s.sheet.tab_rect(1);
                    tap(&mut s, &t, screen, fmt);
                }
                let (note, sample) = s.preview_rects(&t);
                assert!(note.y >= s.top.rect().bottom(), "{w}x{h} tab {tab}");
                assert!(sample.y >= note.bottom() && sample.bottom() <= s.sheet.top(), "{w}x{h} tab {tab}");
                assert!(sample.h >= t.mm(12.0), "{w}x{h} tab {tab}: sample too short ({}px)", sample.h);
                draw(&mut s, &t, screen);
            }
            // Smoke-draw with FontList open too.
            s.open_fonts(&t);
            draw(&mut s, &t, screen);
        }
    }
}
