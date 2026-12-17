//! `SettingsPage`: a settings page as a screen on the app stack. It draws
//! the top bar (back, title, battery), builds and lays out the page's rows
//! (`layout::page`), keeps their widgets by `RowId` so that pressed states
//! survive a rebuild, and hands touches back to the page as row events.
//! The rows are built and laid out again only when something they show may
//! have changed (`Laid`), and a touch redraws only when it changed
//! something: a press, the page or the search mark. It turns with the screen when nothing would be lost
//! (no overlay, nothing pending), and notes its page for the rebuild.
//! Opened from a search result, it marks the row found with a bar in the
//! margin until the next touch.
use std::borrow::Cow;
use std::collections::HashMap;
use std::time::Instant;

use crate::geom::Rect;
use crate::gfx::{HAlign, TextRenderer};
use crate::platform::TextInput;
use crate::screens::{Action, EventCx, RelayoutState, Screen};
use crate::store::Store;
use crate::ui::gesture::{Direction, Gesture};
use crate::ui::theme::{INK, INK2, Theme};
use crate::ui::widget::DrawCx;
use crate::ui::widgets::{Button, List, ListEvent, Pager, PagerEvent, Segment, Segmented, Toggle, TopBar, list};

use super::layout::{self, PageLayout, Placed};
use super::model::{Face, Kind, Opt, Page, Row, RowEvent, RowId, Section, Window};

pub(super) struct SettingsPage<P: Page> {
    top: TopBar,
    content: Rect,
    /// Landscape: the sections in two columns.
    two_columns: bool,
    store: Store,
    /// `Store::settings_saves` when last drawn.
    settings_seen: u64,
    pub(super) page: P,
    widgets: HashMap<RowId, Widget>,
    /// The rows as last drawn, for touches.
    placed: Vec<(RowId, Placed)>,
    /// The row a search result opened the page at, marked until the next
    /// touch.
    pub(super) mark: Option<RowId>,
    /// A title other than the page's (one catalogue's editor, whose
    /// `PageId` cannot carry its id).
    pub(super) title: Option<Cow<'static, str>>,
    /// The rows as last built and laid out.
    laid: Option<Laid>,
    /// Something reached the page (a touch, a key, a worker's news) since
    /// `laid` was built, so its own state may have changed.
    pub(super) stale: bool,
    /// The whole screen, for a paging page's orientation.
    screen: Rect,
    /// A paged page's pager, shown under the rows (see `Page::window`).
    pager: Pager,
    /// The pager strip reserved under the rows, while the page is paged.
    pager_rect: Rect,
}

/// A page's rows and their layout, kept between draws so that a press,
/// which only inverts a control, doesn't build the rows and measure every
/// note again. Built again when the page is `stale` or `key` changed.
/// Turning the screen builds a new `SettingsPage` (`relayout_state`).
struct Laid {
    key: LaidKey,
    sections: Vec<Section>,
    layout: PageLayout,
}

/// What a layout depends on besides the page's own state.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LaidKey {
    /// `Store::settings_saves`: the rows show the stored settings.
    saves: u64,
    /// `TextRenderer::ui_font_changes`: the interface font measures the text.
    font: u32,
    /// The theme, which `Theme::for_dpi` makes from the dpi alone.
    dpi: u32,
    /// Active UI locale code.
    locale: &'static str,
}

enum Widget {
    Choice(Segmented),
    Switch(Toggle),
    Button(Button),
    Link(List),
}

impl<P: Page> SettingsPage<P> {
    pub(super) fn new(t: &Theme, screen: Rect, store: Store, page: P) -> Self {
        let mut top = TopBar::new(page.id().title(store.l10n()), true);
        top.show_battery = true;
        top.place(screen, t);
        Self {
            top,
            content: screen.split_top(t.top_bar).1.inset(t.margin),
            two_columns: screen.w > screen.h,
            settings_seen: store.settings_saves(),
            store,
            page,
            widgets: HashMap::new(),
            placed: Vec::new(),
            mark: None,
            title: None,
            laid: None,
            stale: true,
            screen,
            pager: Pager::new(1),
            pager_rect: Rect::default(),
        }
    }

    /// The page's window, if it pages: its pager strip is reserved under
    /// the rows, so the rows are laid out in what is left.
    fn paged(&self, t: &Theme) -> Option<(Window, Rect)> {
        let window = self.page.window(t, self.content)?;
        if window.pages <= 1 {
            return None;
        }
        let strip_h = t.button_h + t.margin;
        let strip = Rect::new(self.content.x, self.content.bottom() - strip_h, self.content.w, t.button_h);
        Some((window, strip))
    }

    /// The page's rows as they are now, and where they go.
    fn layout(&self, t: &Theme, text: &mut TextRenderer) -> (Vec<Section>, PageLayout) {
        let sections = self.page.shown(t, self.content, self.screen);
        let rows_area = match self.paged(t) {
            Some((_, strip)) => Rect { h: (strip.y - self.content.y).max(0), ..self.content },
            None => self.content,
        };
        let page = &self.page;
        let mut custom = |id, w, text: &mut TextRenderer| page.custom_height(id, w, t, text);
        let layout = layout::page(t, text, &sections, rows_area, self.two_columns, &mut custom);
        (sections, layout)
    }

    /// What shows pressed: the back arrow, a row's button or link, and the
    /// custom rows' controls (`Page::custom_pressed`).
    fn pressed(&self) -> (bool, Option<RowId>, u32) {
        let row = self.placed.iter().map(|(id, _)| *id).find(|id| self.widgets.get(id).is_some_and(Widget::pressed));
        (self.top.is_pressed(), row, self.page.custom_pressed())
    }

    /// Hands a touch to the top bar and the rows: what it asks for, and
    /// whether it reached the page (a row event, or a custom row's action).
    fn route(&mut self, g: &Gesture, cx: &mut EventCx) -> (Action, bool) {
        if self.top.on_gesture(g) {
            let _ = self.page.flush(Some(cx));
            return (Action::Pop, false);
        }
        for i in 0..self.placed.len() {
            let (id, placed) = self.placed[i];
            let event = match self.widgets.get_mut(id) {
                Some(Widget::Choice(s)) => s.on_gesture(g).map(RowEvent::Choose),
                Some(Widget::Switch(toggle)) => toggle.on_gesture(g).map(RowEvent::Switch),
                Some(Widget::Button(button)) => button.on_gesture(g).then_some(RowEvent::Tap),
                Some(Widget::Link(link)) => {
                    matches!(link.on_gesture(g), Some(ListEvent::Tapped(_))).then_some(RowEvent::Tap)
                }
                None if placed.control.h == 0 => None,
                None => match self.page.custom_gesture(id, placed.control, g, cx) {
                    Action::None => None,
                    action => return (action, true),
                },
            };
            if let Some(event) = event {
                return (self.page.on_row(id, event, cx), true);
            }
        }
        (Action::None, false)
    }
}

impl Widget {
    /// Whether it draws a press now; choices and switches draw none.
    fn pressed(&self) -> bool {
        match self {
            Widget::Button(button) => button.is_pressed(),
            Widget::Link(link) => link.is_pressed(0),
            Widget::Choice(_) | Widget::Switch(_) => false,
        }
    }
}

/// The search mark beside a row: a black bar in the margin to its left.
fn mark_bar(t: &Theme, row: Rect) -> Rect {
    Rect::new(row.x - t.mm(3.0), row.y, t.mm(1.0), row.h)
}

/// What a choice's option shows on its segment.
fn segment(option: &Opt) -> Segment {
    match option.face {
        Face::Text => Segment::Text(option.name.clone().into_owned()),
        Face::Swatch(tint) => Segment::Swatch(tint),
    }
}

/// `widget` (made when missing or of another kind) set to show `row`, and
/// placed; None for a custom or note row.
fn update(widget: Option<Widget>, row: &Row, placed: &Placed, t: &Theme) -> Option<Widget> {
    Some(match (&row.kind, widget) {
        (Kind::Choice { options, selected, proportional }, widget) => {
            let shows = |item: &Segment, o: &Opt| match (item, o.face) {
                (Segment::Text(text), Face::Text) => text == o.name.as_ref(),
                (Segment::Swatch(tint), Face::Swatch(face)) => *tint == face,
                _ => false,
            };
            let same = |s: &Segmented| {
                s.is_proportional() == *proportional
                    && s.items.len() == options.len()
                    && s.items.iter().zip(options).all(|(i, o)| shows(i, o))
            };
            let mut s = match widget {
                Some(Widget::Choice(s)) if same(&s) => s,
                _ => {
                    let s = Segmented::new(options.iter().map(segment).collect(), 0);
                    if *proportional { s.proportional() } else { s }
                }
            };
            s.selected = selected.unwrap_or(options.len());
            s.disabled = if row.enabled { Vec::new() } else { (0..options.len()).collect() };
            s.place(placed.control);
            Widget::Choice(s)
        }
        (&Kind::Switch { on }, widget) => {
            let mut toggle = match widget {
                Some(Widget::Switch(toggle)) => toggle,
                _ => Toggle::new(on),
            };
            (toggle.on, toggle.enabled) = (on, row.enabled);
            toggle.place(placed.control.right(), placed.control.center().y, t);
            Widget::Switch(toggle)
        }
        (&Kind::Button { kind }, widget) => {
            let mut button = match widget {
                Some(Widget::Button(button)) => button,
                _ => Button::new(row.label.clone(), kind),
            };
            (button.kind, button.enabled) = (kind, row.enabled);
            button.label.clone_from(&row.label);
            button.place(placed.control, t);
            Widget::Button(button)
        }
        (Kind::Link { value, sub }, widget) => {
            let mut link = match widget {
                Some(Widget::Link(link)) => link,
                _ => List::new(vec![list::Row::new("").chevron()]),
            };
            let shown = &mut link.rows[0];
            shown.label.clone_from(&row.label);
            (shown.value, shown.sub, shown.enabled) = (value.clone(), sub.clone(), row.enabled);
            link.place(placed.control, placed.control.h, 0);
            Widget::Link(link)
        }
        (Kind::Note | Kind::Custom, _) => return None,
    })
}

impl<P: Page> Screen for SettingsPage<P> {
    fn name(&self) -> &'static str {
        self.page.screen_name()
    }

    fn on_return(&mut self, cx: &mut EventCx) {
        self.page.on_return(cx);
        self.stale = true;
        cx.redraw();
    }

    fn on_leave(&mut self) {
        self.page.on_leave();
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        state.settings.push(self.page.relayout_screen());
    }

    /// The page comes back as it is (`relayout_state`), but an overlay,
    /// typed text or pending work would be lost.
    fn can_auto_turn(&self) -> bool {
        !self.page.has_overlay() && !self.page.has_pending_work() && self.page.can_auto_turn()
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        // A long title gives way to its short one where it doesn't fit
        // beside the battery.
        let id = self.page.id();
        let l10n = cx.l10n;
        let title = self.title.clone().unwrap_or_else(|| id.title(l10n));
        let room = self.top.rect().w - 2 * t.margin - t.target + t.mm(1.0) - t.mm(32.0);
        let fits = cx.text.width(&title, t.title) <= room as f32;
        self.top.title = if fits { title } else { id.short_title(l10n) }.into();
        self.top.draw(cx);
        self.settings_seen = self.store.settings_saves();
        let key = LaidKey {
            saves: self.settings_seen,
            font: cx.text.ui_font_changes(),
            dpi: t.dpi.to_bits(),
            locale: l10n.code(),
        };
        if self.stale || self.laid.as_ref().is_none_or(|laid| laid.key != key) {
            match self.paged(t) {
                Some((window, strip)) => {
                    self.pager_rect = strip;
                    self.pager.place(strip, t);
                    self.pager.set(window.page, window.pages);
                }
                None => self.pager_rect = Rect::default(),
            }
            let (sections, layout) = self.layout(t, cx.text);
            self.placed.clear();
            for (row, placed) in sections.iter().flat_map(|s| &s.rows).zip(&layout.rows) {
                self.placed.push((row.id, *placed));
                if let Some(widget) = update(self.widgets.remove(row.id), row, placed, t) {
                    self.widgets.insert(row.id, widget);
                }
            }
            self.laid = Some(Laid { key, sections, layout });
            self.stale = false;
        }
        let Some(laid) = &self.laid else { unreachable!("laid out above") };
        for (label, rect) in &laid.layout.labels {
            cx.section_label(label, *rect);
        }
        for (row, placed) in laid.sections.iter().flat_map(|s| &s.rows).zip(&laid.layout.rows) {
            match row.kind {
                Kind::Choice { .. } => cx.section_label(&row.label, placed.label),
                // On two lines when it needs them.
                Kind::Switch { .. } if cx.text.width(&row.label, t.body) > placed.label.w as f32 => {
                    cx.paragraph(&row.label, t.body, placed.label, HAlign::Left);
                }
                Kind::Switch { .. } => cx.line(&row.label, t.body, placed.label, HAlign::Left),
                Kind::Button { .. } | Kind::Link { .. } | Kind::Note => {}
                Kind::Custom => self.page.draw_custom(row.id, placed.control, cx),
            }
            match self.widgets.get(row.id) {
                Some(Widget::Choice(s)) => s.draw(cx),
                Some(Widget::Switch(toggle)) => toggle.draw(cx),
                Some(Widget::Button(button)) => button.draw(cx),
                Some(Widget::Link(link)) => link.draw(cx),
                None => {}
            }
            if let Some(note) = &row.note {
                cx.paragraph(note, t.small.gray(INK2), placed.note, HAlign::Left);
            }
        }
        if let Some((_, placed)) = self.placed.iter().find(|(id, _)| Some(*id) == self.mark) {
            cx.fill(mark_bar(t, placed.rect), INK);
        }
        if self.pager.visible() {
            self.pager.draw(cx);
        }
        if self.page.has_overlay() {
            self.page.draw_overlay(cx);
        }
    }

    /// Pages have no pages of their own; an overlay may. A paged page's
    /// pager turns with the page-turn keys.
    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.page.has_overlay() {
            self.page.overlay_key(key, cx);
            self.stale = true;
        } else if self.pager.visible() && self.pager.on_key(key).is_some() {
            self.stale = true;
            cx.redraw();
        }
        Action::None
    }

    /// Redraws only for a change: a press shown or lifted, the page's state
    /// or settings, or the search mark going. An overlay draws its own
    /// presses and keys without saying, so its touches always redraw.
    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let marked = self.mark.take().is_some();
        if self.page.has_overlay() {
            self.stale = true;
            cx.redraw();
            return self.page.overlay_gesture(&g, cx);
        }
        // A paged page's pager: its arrows, and a swipe across the rows.
        if self.pager.visible() {
            let paged = match &g {
                Gesture::Swipe { dir, from, .. }
                    if matches!(dir, Direction::Left | Direction::Right) && self.content.contains(*from) =>
                {
                    self.pager.on_swipe(*dir).is_some()
                }
                _ => matches!(self.pager.on_gesture(&g), Some(PagerEvent::Changed(_))),
            };
            if paged {
                self.stale = true;
                cx.redraw();
                return Action::None;
            }
        }
        let before = self.pressed();
        let before_pager = self.pager.visual_state();
        let (action, reached) = self.route(&g, cx);
        let after = self.pressed();
        // A custom row's press may start work its rows show (Sync now),
        // and a pager's arrow press shows without a page change.
        let page_changed = reached
            || after.2 != before.2
            || self.page.has_overlay()
            || self.pager.visual_state() != before_pager
            || self.store.settings_saves() != self.settings_seen;
        self.stale |= page_changed;
        if page_changed || marked || after != before || !matches!(action, Action::None) {
            cx.redraw();
        }
        action
    }

    fn on_text_input(&mut self, input: &TextInput, cx: &mut EventCx) -> bool {
        let used = self.page.on_text_input(input, cx);
        self.stale |= used;
        used
    }

    /// Settings saved elsewhere (the Top Drawer, Wi-Fi transfer) show at once.
    fn on_background(&mut self, cx: &mut EventCx) {
        self.page.on_background(cx);
        self.stale = true;
        if self.store.settings_saves() != self.settings_seen {
            cx.redraw();
        }
    }

    fn deadline(&self) -> Option<Instant> {
        self.page.deadline()
    }

    fn on_tick(&mut self, cx: &mut EventCx) -> Action {
        self.stale = true;
        self.page.on_tick(cx)
    }

    fn on_sleep(&mut self) {
        self.stale = true;
        self.page.on_sleep();
    }

    fn on_quit(&mut self) -> anyhow::Result<()> {
        self.page.flush(None)
    }

    fn after_present(&mut self) {
        self.page.after_present();
    }

    fn on_wake(&mut self, now: Instant) {
        self.page.on_wake(now);
    }

    fn set_covered(&mut self, covered: bool) {
        self.page.set_covered(covered);
    }

    fn has_pending_work(&self) -> bool {
        self.page.has_pending_work()
    }

    fn run_pending_work(&mut self, cx: &mut EventCx) -> Action {
        self.stale = true;
        self.page.run_pending_work(cx)
    }

    fn busy(&self) -> bool {
        self.page.busy()
    }

    fn exit_refused(&mut self) {
        self.stale = true;
        self.page.exit_refused();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::SettingsScreen;
    use super::*;
    use crate::ui::fit::text_h;

    pub(in crate::screens::settings) fn draw(s: &mut dyn Screen, t: &Theme, screen: Rect) -> crate::gfx::Canvas {
        use crate::gfx::{Canvas, IconRenderer};
        let (mut canvas, mut text, mut icons) =
            (Canvas::new(screen.w as u32, screen.h as u32), TextRenderer::new(), IconRenderer::default());
        s.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, t, &mut vec![]));
        canvas
    }

    /// Runs `f` with an event context; the toast it left.
    pub(in crate::screens::settings) fn with_cx(
        t: &Theme,
        screen: Rect,
        needs_redraw: &mut bool,
        f: impl FnOnce(&mut EventCx),
    ) -> Option<String> {
        let mut toast = None;
        let mut cx = EventCx {
            theme: t,
            screen,
            l10n: crate::i18n::L10n::default(),
            now: Instant::now(),
            toast: &mut toast,
            forced: &mut vec![],
            needs_redraw,
            swipe: &mut None,
            battery: None,
            dark: false,
        };
        f(&mut cx);
        toast.map(|t| t.text)
    }

    /// The top bar's back arrow.
    pub(in crate::screens::settings) fn back(t: &Theme) -> Rect {
        Rect::new(t.margin + t.target / 2 - t.mm(2.0), t.top_bar / 2, 1, 1)
    }

    pub(in crate::screens::settings) fn env(store: &Store) -> super::super::Env {
        let waker = crate::platform::Waker::new(|| {});
        let net = std::sync::Arc::new(crate::screens::top_drawer::DrawerWorker::new(
            std::sync::Arc::new(crate::screens::top_drawer::DeviceNet),
            store.wifi(),
            waker.clone(),
        ));
        super::super::Env { store: store.clone(), waker, net, open_book: None, library: None }
    }

    /// Hands `s` the workers' news until it's no longer busy, as the main
    /// loop would; the last toast.
    pub(in crate::screens::settings) fn settle(s: &mut dyn Screen, t: &Theme, screen: Rect) -> Option<String> {
        let mut toast = None;
        for _ in 0..1000 {
            let mut cx = EventCx {
                theme: t,
                screen,
                l10n: crate::i18n::L10n::default(),
                now: Instant::now(),
                toast: &mut toast,
                forced: &mut vec![],
                needs_redraw: &mut false,
                swipe: &mut None,
                battery: None,
                dark: false,
            };
            s.on_background(&mut cx);
            if !s.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        toast.map(|t| t.text)
    }

    /// A tap in the middle of `rect`: what it did, and its toast.
    pub(in crate::screens::settings) fn tap(
        s: &mut dyn Screen,
        t: &Theme,
        screen: Rect,
        rect: Rect,
    ) -> (Action, Option<String>) {
        let mut toast = None;
        let mut cx = EventCx {
            theme: t,
            screen,
            l10n: crate::i18n::L10n::default(),
            now: Instant::now(),
            toast: &mut toast,
            forced: &mut vec![],
            needs_redraw: &mut false,
            swipe: &mut None,
            battery: None,
            dark: false,
        };
        s.on_gesture(Gesture::Down(rect.center()), &mut cx);
        let action = s.on_gesture(Gesture::Tap(rect.center()), &mut cx);
        (action, toast.map(|t| t.text))
    }

    /// A touch: whether it asked for a redraw.
    fn redraws(s: &mut dyn Screen, t: &Theme, screen: Rect, g: Gesture) -> bool {
        let mut redraw = false;
        with_cx(t, screen, &mut redraw, |cx| {
            s.on_gesture(g, cx);
        });
        redraw
    }

    /// A press and its release redraw, and so does the search mark going;
    /// touches that change nothing don't.
    #[test]
    fn only_touches_that_change_something_redraw() {
        use super::super::{help::HelpPage, library::LibraryPage};
        use crate::geom::Point;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let mut help = SettingsPage::new(&t, screen, store.clone(), HelpPage::new(env(&store)));
        help.mark = Some("report");
        let marked = draw(&mut help, &t, screen);
        let blank = Point::new(screen.w / 2, screen.bottom() - t.mm(10.0));
        assert!(redraws(&mut help, &t, screen, Gesture::Down(blank)), "the mark goes");
        let plain = draw(&mut help, &t, screen);
        assert_ne!(marked.gray_data(), plain.gray_data());
        assert!(!redraws(&mut help, &t, screen, Gesture::Tap(blank)));

        // A button: pressed, the press lost on moving, and nothing more.
        let setup = help.control("setup").center();
        assert!(redraws(&mut help, &t, screen, Gesture::Down(setup)));
        assert_ne!(draw(&mut help, &t, screen).gray_data(), plain.gray_data(), "drawn pressed");
        assert!(redraws(&mut help, &t, screen, Gesture::Move(setup)));
        assert_eq!(draw(&mut help, &t, screen).gray_data(), plain.gray_data(), "drawn released");
        assert!(!redraws(&mut help, &t, screen, Gesture::Move(setup)));
        assert!(!redraws(&mut help, &t, screen, Gesture::Cancel(setup)));

        // A link row: pressed, then lifted elsewhere.
        let mut library = SettingsPage::new(&t, screen, store.clone(), LibraryPage::new(env(&store)));
        let plain = draw(&mut library, &t, screen);
        let folders = library.control("folders").center();
        assert!(redraws(&mut library, &t, screen, Gesture::Down(folders)));
        assert_ne!(draw(&mut library, &t, screen).gray_data(), plain.gray_data(), "drawn pressed");
        assert!(redraws(&mut library, &t, screen, Gesture::Cancel(folders)));
        assert_eq!(draw(&mut library, &t, screen).gray_data(), plain.gray_data(), "drawn released");
    }
    /// The screens that used to redraw on every touch: a finger move
    /// redraws only when it lifts a press — a move over nothing held, and
    /// a second move after the lift, change no pressed state and redraw
    /// nothing. The press point is each screen's back arrow unless its
    /// name says otherwise (UsbPrompt's Exit, SetupScreen's language
    /// button on Welcome, UpdateScreen's Cancel while it waits).
    #[test]
    fn move_redraws_only_when_pressed_state_changes() {
        use crate::geom::Point;
        use crate::i18n::L10n;
        use crate::platform::Waker;
        use crate::screens::{
            calibre::CalibreScreen,
            developer::DeveloperScreen,
            dictionary_folders::DictionaryFolders,
            downloads::DownloadsScreen,
            folders::{FolderPicker, LibraryFolders},
            gallery::Gallery,
            get_dictionaries::GetDictionaries,
            prompts::UsbPrompt,
            setup::SetupScreen,
            stats::StatsScreen,
            transfer::TransferScreen,
            update::UpdateScreen,
        };
        use std::rc::Rc;
        use std::sync::{Arc, Mutex};

        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, screen) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696));
        let waker = || Waker::new(|| {});
        let back_p = back(&t).center();

        // A transfer session that serves nothing, as its own tests fake it.
        let net = Arc::new(Mutex::new(crate::transfer::fake::Net {
            wifi: true,
            address: Some(std::net::Ipv4Addr::LOCALHOST),
            ..Default::default()
        }));
        let mut device = crate::transfer::fake::device(&net, dir.path().join("markers"));
        device.forced = Some(crate::transfer::Phase::Stopped(crate::transfer::Stop::Idle));

        // UpdateScreen reads a job's start from its event context.
        let version: verso_update::Version = "0.3.0".parse().unwrap();
        let mut update_redraw = false;
        let mut update = None;
        with_cx(&t, screen, &mut update_redraw, |cx| {
            update =
                Some(UpdateScreen::new(&t, screen, store.updates(), waker(), crate::update::Job::Update(version), cx));
        });

        let lang_w = t.mm(34.0).min(screen.w - 2 * t.margin);
        let rows: Vec<(&str, Box<dyn Screen>, Point)> = vec![
            ("Developer", Box::new(DeveloperScreen::new(&t, screen, L10n::default())), back_p),
            (
                "FolderPicker",
                Box::new(FolderPicker::at(
                    &t,
                    screen,
                    Box::new(LibraryFolders { store: store.clone(), folders: Vec::new() }),
                    dir.path().to_path_buf(),
                    dir.path().to_path_buf(),
                    L10n::default(),
                )),
                back_p,
            ),
            ("Downloads", Box::new(DownloadsScreen::new(&t, screen, store.clone(), waker())), back_p),
            ("GetDictionaries", Box::new(GetDictionaries::new(&t, screen, store.clone(), waker())), back_p),
            (
                "SettingsSearch",
                Box::new(super::super::search::SettingsSearch::new(&t, screen, env(&store), "")),
                back_p,
            ),
            (
                "DictionaryFolders",
                Box::new(DictionaryFolders::new(&t, screen, store.clone(), waker(), L10n::default())),
                back_p,
            ),
            (
                "Dictionaries",
                Box::new(crate::screens::dictionaries::Dictionaries::new(&t, screen, store.clone(), waker(), None)),
                back_p,
            ),
            (
                "UsbPrompt",
                Box::new(UsbPrompt::new(&t, screen, L10n::default())),
                Point::new(screen.w / 2, screen.bottom() - t.mm(24.0) + t.button_h / 2),
            ),
            ("Gallery", Box::new(Gallery::new(&t, screen, Rc::new(crate::document::thread::Worker::stub()))), back_p),
            ("Stats", Box::new(StatsScreen::new(&t, screen, store.clone(), waker())), back_p),
            (
                "Setup",
                Box::new(SetupScreen::new(&t, screen, store.clone(), waker(), false)),
                Point::new(screen.right() - t.margin - lang_w / 2, screen.y + t.margin + t.button_h / 2),
            ),
            ("Transfer", Box::new(TransferScreen::with_device(&t, screen, store.clone(), device, waker())), back_p),
            (
                "Calibre",
                Box::new(CalibreScreen::with_platform(
                    &t,
                    screen,
                    store.clone(),
                    waker(),
                    Box::new(crate::calibre::connection::Platform::current),
                    Some(crate::calibre::connection::Status::default()),
                )),
                back_p,
            ),
            (
                "Update",
                Box::new(update.expect("built above")),
                Point::new(screen.w / 2, screen.bottom() - t.margin - t.button_h / 2),
            ),
            ("Drawer", Box::new(super::super::drawer::DrawerScreen::new(&t, screen, store.clone())), back_p),
            (
                "Folders",
                Box::new(super::super::library::FoldersScreen::new(&t, screen, store.clone(), waker())),
                back_p,
            ),
        ];

        for (name, mut s, p) in rows {
            draw(&mut *s, &t, screen);
            assert!(!redraws(&mut *s, &t, screen, Gesture::Move(p)), "{name}: a move with nothing held");
            assert!(redraws(&mut *s, &t, screen, Gesture::Down(p)), "{name}: pressing redraws");
            assert!(redraws(&mut *s, &t, screen, Gesture::Move(p)), "{name}: the move lifting the press");
            assert!(!redraws(&mut *s, &t, screen, Gesture::Move(p)), "{name}: a second move changes nothing");
        }
    }
    /// The rows kept between draws are built again for a save made
    /// elsewhere, and a page rebuilt after a turn lays itself out anew.
    #[test]
    fn rows_are_built_again_after_a_save_and_a_turn() {
        use super::super::advanced::AdvancedPage;
        use super::super::{PageId, rebuild};
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("data"));
        let (t, tall, wide) = (Theme::for_dpi(300), Rect::new(0, 0, 1272, 1696), Rect::new(0, 0, 1696, 1272));
        let mut page = SettingsPage::new(&t, tall, store.clone(), AdvancedPage::new(store.clone()));
        let confirm = |page: &SettingsPage<AdvancedPage>| match page.widgets.get("confirm_exit") {
            Some(Widget::Switch(toggle)) => toggle.on,
            _ => panic!("a switch"),
        };
        draw(&mut page, &t, tall);
        assert!(!confirm(&page) && !page.placed.iter().any(|(id, _)| *id == "developer"));
        store.update_settings(|s| (s.confirm_exit, s.developer) = (true, true)).unwrap();
        draw(&mut page, &t, tall);
        assert!(confirm(&page) && page.placed.iter().any(|(id, _)| *id == "developer"));

        // Turned, the page comes back laid out sideways: a tap where the
        // switch is now reaches it.
        let mut state = RelayoutState::default();
        page.relayout_state(&mut state);
        assert_eq!(state.settings, [SettingsScreen::Page(PageId::Advanced)]);
        let mut turned = rebuild(&state.settings, &t, wide, &env(&store)).pop().unwrap();
        draw(turned.as_mut(), &t, wide);
        let mut sideways = SettingsPage::new(&t, wide, store.clone(), AdvancedPage::new(store.clone()));
        draw(&mut sideways, &t, wide);
        let switch = sideways.control("confirm_exit");
        assert_ne!(switch, page.control("confirm_exit"));
        tap(turned.as_mut(), &t, wide, switch);
        assert!(!store.settings().confirm_exit);
    }

    impl<P: Page> SettingsPage<P> {
        /// Where row `id`'s control was last drawn: its segments, switch,
        /// button or custom area.
        pub(in crate::screens::settings) fn control(&self, id: RowId) -> Rect {
            match self.widgets.get(id) {
                Some(Widget::Choice(s)) => s.rect(),
                Some(Widget::Switch(toggle)) => toggle.rect(),
                Some(Widget::Button(button)) => button.rect(),
                Some(Widget::Link(link)) => link.row_rect(0),
                None => self.placed.iter().find(|(row, _)| *row == id).map(|(_, p)| p.control).unwrap(),
            }
        }

        /// The rows shown now, by id.
        pub(in crate::screens::settings) fn row_ids(&self) -> Vec<RowId> {
            self.page.sections().iter().flat_map(|s| s.rows.iter().map(|r| r.id)).collect()
        }

        /// What doesn't fit, one line per broken rule: every row inside
        /// the content area and clear of the others, touch areas inside the
        /// margins and apart, and every note with room for its text.
        pub(in crate::screens::settings) fn fit_errors(&self, t: &Theme, screen: Rect) -> Vec<String> {
            let mut text = TextRenderer::new();
            let (sections, layout) = self.layout(t, &mut text);
            let name = self.page.id().log_name();
            let mut errors = Vec::new();
            let mut fail = |what: String| errors.push(format!("{name} at {}x{}: {what}", screen.w, screen.h));
            let margins = screen.inset(t.margin);
            let mut targets: Vec<Rect> = Vec::new();
            let rows: Vec<_> = sections.iter().flat_map(|s| &s.rows).zip(&layout.rows).collect();
            for (i, &(row, placed)) in rows.iter().enumerate() {
                if !self.content.contains_rect(&placed.rect) {
                    fail(format!("{} {:?} leaves the content area {:?}", row.id, placed.rect, self.content));
                }
                if let Some((other, _)) = rows[i + 1..].iter().find(|(_, p)| p.rect.intersect(&placed.rect).is_some()) {
                    fail(format!("{} and {} overlap", row.id, other.id));
                }
                let target = match row.kind {
                    Kind::Switch { .. } => {
                        let mut toggle = Toggle::new(false);
                        toggle.place(placed.control.right(), placed.control.center().y, t);
                        Some(toggle.rect().at_least(t.target, t.target))
                    }
                    Kind::Note => None,
                    _ => Some(placed.control),
                };
                if let Some(target) = target {
                    if !margins.contains_rect(&Rect { y: margins.y, h: 1, ..target }) {
                        fail(format!("{} {target:?} leaves the margins", row.id));
                    }
                    if let Some(other) = targets.iter().find(|o| o.intersect(&target).is_some()) {
                        fail(format!("{} {target:?} overlaps {other:?}", row.id));
                    }
                    targets.push(target);
                }
                if let Kind::Choice { options, proportional, .. } = &row.kind {
                    let mut s = Segmented::new(options.iter().map(segment).collect(), 0);
                    if *proportional {
                        s = s.proportional();
                    }
                    s.place(placed.control);
                    for (option, seg) in options.iter().zip(s.segments()) {
                        if matches!(option.face, Face::Text) && !Segmented::label_fits(t, &mut text, &option.name, seg)
                        {
                            fail(format!("{}'s option {:?} doesn't fit {}x{} px", row.id, option.name, seg.w, seg.h));
                        }
                    }
                }
                if let Kind::Link { value: Some(value), .. } = &row.kind {
                    // As `List::draw` lays out a chevron row: the value takes
                    // at most half, the label the rest. Beside a value shown
                    // whole the label is whole too; a longer value (About's)
                    // cuts both.
                    let value_w = text.width(value, t.body).ceil() as i32;
                    let room = placed.control.w - t.icon_small - t.mm(1.0) - value_w - t.mm(3.0);
                    let needed = text.width(&row.label, t.body).ceil() as i32;
                    if value_w <= placed.control.w / 2 && needed > room {
                        fail(format!(
                            "{}'s label {:?} needs {needed} px beside its value, it has {room}",
                            row.id, row.label
                        ));
                    }
                }
                if let Some(note) = &row.note {
                    let needed = text_h(&mut text, note, t.small, placed.note.w);
                    if needed > placed.note.h {
                        fail(format!("{}'s note needs {needed} px, it has {}", row.id, placed.note.h));
                    }
                }
            }
            errors
        }
    }
}
