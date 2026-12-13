//! First-time setup: a few pages over Home on the first launch (Welcome,
//! Library, Turning pages, Your page, From KOReader, Ready), with Back /
//! Skip / Next and "2 of 6". Every choice
//! is saved the moment it is made, through the same settings as Settings;
//! only Skip and Ready set `Settings::setup_done`, so quitting midway
//! shows setup again from Welcome with the choices in place. Settings →
//! Help → *Run setup again* pushes the same screen over Settings.
//!
//! Turning a page redraws the content area (a `Ui` refresh of what
//! changed); trying a zone on the sketch updates the sketch only.
//!
//! Your page is the Layout editor embedded with sample bar values; each
//! change is saved at once, and a reader open underneath picks it up.
//!
//! The Library page is a [`FolderChoice`] that ticks the folders it finds
//! with books on a first setup (the walk starts when setup opens), with
//! Wi-Fi transfer under it while there are no books.
//!
//! From KOReader shows only when KOReader is installed (decided when setup
//! opens, so the page count stays). Leaving the Library page hands the
//! chosen folders to the library worker; the page waits until a scan of
//! exactly those folders has finished (the bulk scan reads `library.json`),
//! then shows the bulk import's preview and *Import*. While a book is open
//! the worker is paused, so the page reads the saved index as it is.

use std::borrow::Cow;
use std::path::PathBuf;

use crate::document::TocEntry;
use crate::geom::{Point, Rect};
use crate::gfx::{HAlign, Icon, TextRenderer};
use crate::i18n::{self, L10n};
use crate::library::worker::Worker as LibraryWorker;
use crate::platform::{DeviceModel, Waker};
use crate::reader::{BOOKMARK_CORNER_MM, Zone, tap_zone};
use crate::screens::folder_choice::FolderChoice;
use crate::screens::folders::FolderPicker;
use crate::screens::koreader_import::{self, Flow};
use crate::screens::reader::layout::{LayoutView, sample_data, sample_toc};
use crate::screens::settings::{draw_zones, switch_row};
use crate::screens::transfer::TransferScreen;
use crate::screens::{Action, EventCx, RelayoutState, Screen, untested};
use crate::store::{Settings, Store, TapZones};
use crate::ui::gesture::Gesture;
use crate::ui::theme::{INK2, Theme};
use crate::ui::widget::{DrawCx, Press, PressEvent};
use crate::ui::widgets::{Button, ButtonKind, MenuEvent, PopupMenu, Segment, Segmented, Toggle, TopBar};
use verso_update::check::CHECK_EVERY;

/// True until setup was finished or skipped once.
pub fn due(settings: &Settings) -> bool {
    !settings.setup_done
}

/// Whether Welcome should show the untested-model line (replacing the
/// startup notice): the model counts as seen once setup shows it.
pub fn take_untested(store: &Store, model: &DeviceModel) -> bool {
    if !untested::due(&store.settings(), model) {
        return false;
    }
    if let Err(e) = untested::mark_seen(store, &model.key) {
        log::warn!("couldn't remember the untested-model notice: {e:#}");
    }
    true
}

/// The pages' content area: under the top bar, above Back and Next.
pub(crate) fn body_rect(t: &Theme, screen: Rect) -> Rect {
    let content = screen.split_top(t.top_bar).1.inset(t.margin);
    let top = content.y + t.mm(4.0);
    Rect::new(content.x, top, content.w, content.bottom() - t.button_h - t.mm(6.0) - top)
}

/// Where setup was before the display turned.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SetupResume {
    pub page: usize,
    /// The untested-model line on Welcome.
    pub untested: bool,
    /// The From KOReader page is shown.
    pub koreader: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Welcome,
    Library,
    Turning,
    Layout,
    Koreader,
    Ready,
}

impl Page {
    fn title(self, l10n: L10n) -> Cow<'static, str> {
        let key = match self {
            Page::Welcome => "setup-page-welcome",
            Page::Library => "setup-page-library",
            Page::Turning => "setup-page-turning",
            Page::Layout => "setup-page-layout",
            Page::Koreader => "setup-page-koreader",
            Page::Ready => "setup-page-ready",
        };
        l10n.t(key)
    }
}

fn gestures(l10n: L10n) -> [(Icon, Cow<'static, str>); 4] {
    [
        (Icon::Menu, l10n.t("setup-gesture-menu")),
        (Icon::Sun, l10n.t("setup-gesture-drawer")),
        (Icon::BookOpen, l10n.t("setup-gesture-lookup")),
        (Icon::BookmarkFilled, l10n.t("setup-gesture-bookmark")),
    ]
}

fn koreader_intro(l10n: L10n) -> Cow<'static, str> {
    l10n.t("setup-koreader-intro")
}

struct WelcomeLayout {
    icon: Rect,
    title: Rect,
    subtitle: Rect,
    note: Option<Rect>,
}

/// Vertically centers the hero icon, "Verso" title, subtitle, and optional
/// untested-model note between `language.bottom() + 3mm` and `start.y - 4mm`.
fn welcome_layout(
    t: &Theme,
    screen: Rect,
    text: &mut TextRenderer,
    lang_bottom: i32,
    start_top: i32,
    subtitle: &str,
    note: Option<&str>,
) -> WelcomeLayout {
    let content = screen.inset(t.margin);
    let w = content.w.min(t.mm(110.0));
    let x = content.x + (content.w - w) / 2;
    let top = lang_bottom + t.mm(3.0);
    let bottom = start_top - t.mm(4.0);

    let icon_h = t.icon;
    let icon_gap = t.mm(3.0);
    let title_h = text.measure("Verso", t.title, None).1.ceil() as i32;
    let title_gap = t.mm(3.0);
    let sub_h = text.measure(subtitle, t.body, Some(w as f32)).1.ceil() as i32;
    let note_gap = t.mm(4.0);
    let note_h = note.map(|n| text.measure(n, t.small.gray(INK2), Some(w as f32)).1.ceil() as i32);

    let total_h = icon_h + icon_gap + title_h + title_gap + sub_h + note_h.map_or(0, |h| note_gap + h);
    let mut y = top + (bottom - top - total_h).max(0) / 2;

    let icon = Rect::new(x, y, w, icon_h);
    y += icon_h + icon_gap;
    let title = Rect::new(x, y, w, title_h);
    y += title_h + title_gap;
    let subtitle = Rect::new(x, y, w, sub_h);
    y += sub_h;
    let note = note_h.map(|h| Rect::new(x, y + note_gap, w, h));
    WelcomeLayout { icon, title, subtitle, note }
}

pub struct SetupScreen {
    store: Store,
    waker: Waker,
    l10n: L10n,
    screen: Rect,
    pages: Vec<Page>,
    page: usize,
    untested: bool,
    top: TopBar,
    skip: Button,
    back: Button,
    next: Button,
    /// The page count between Back and Next.
    count: Rect,
    /// Between the top bar and the buttons.
    body: Rect,
    // Welcome
    language: Button,
    lang_menu: Option<PopupMenu>,
    start: Button,
    skip_setup: Button,
    // Library: the folders as switches, filled in by a walk of the storage.
    folders: FolderChoice,
    intro: Rect,
    transfer: Button,
    add_folder: Button,
    // Turning pages: the zones, a sketch of a page with them drawn in, the
    // zone last tapped on it, and the corner switch.
    zones: Segmented,
    sketch: Rect,
    sketch_press: Press,
    tried: Option<Zone>,
    caption: Rect,
    corner: Toggle,
    /// The column of the switch rows (Turning pages and Ready).
    switches: Rect,
    // Your page, with sample bar values.
    layout: LayoutView,
    sample_toc: Vec<TocEntry>,
    // From KOReader: the library worker (only with the page), the import
    // once the library was scanned, and the folders it scanned.
    library: Option<LibraryWorker>,
    /// The book open in the reader under Settings: the import leaves it out.
    open: Option<String>,
    flow: Option<Flow>,
    flow_folders: Vec<PathBuf>,
    import: Button,
    // Ready
    auto_check: Toggle,
    finish: Button,
}

impl SetupScreen {
    pub fn new(t: &Theme, screen: Rect, store: Store, waker: Waker, untested: bool) -> Self {
        let koreader = crate::koreader::bulk::koreader_dir().is_some_and(|k| k.is_dir());
        let l10n = store.l10n();
        Self::build(t, screen, store, waker, untested, koreader, l10n)
    }

    /// The book open in the reader underneath, which the import leaves out.
    /// A scan started before (setup resumed on From KOReader) starts again.
    pub fn with_open_book(mut self, open: Option<String>) -> Self {
        self.open = open;
        if !self.importing() {
            self.flow = None;
        }
        self.sync_koreader();
        self
    }

    fn build(t: &Theme, screen: Rect, store: Store, waker: Waker, untested: bool, koreader: bool, l10n: L10n) -> Self {
        let settings = store.settings();
        let mut pages = vec![Page::Welcome, Page::Library, Page::Turning, Page::Layout, Page::Ready];
        if koreader {
            pages.insert(4, Page::Koreader);
        }
        let library = koreader.then(|| store.library_worker(waker.clone()));
        let mut top = TopBar::new("", false);
        top.place(screen, t);
        let content = screen.split_top(t.top_bar).1.inset(t.margin);
        let mut skip = Button::new(l10n.t("setup-skip"), ButtonKind::Secondary);
        let skip_w = t.mm(24.0);
        let skip_h = t.button_h.min(t.top_bar - t.mm(3.0));
        skip.place(Rect::new(screen.right() - t.margin - skip_w, (t.top_bar - skip_h) / 2, skip_w, skip_h), t);
        top.trailing = skip_w + t.mm(2.0);

        let nav = Rect::new(content.x, content.bottom() - t.button_h, content.w, t.button_h);
        let nav_w = t.mm(34.0).min(content.w / 3);
        let mut back = Button::new(l10n.t("setup-back"), ButtonKind::Secondary).with_icon(Icon::ChevronLeft);
        back.place(nav.split_left(nav_w).0, t);
        let mut next = Button::new(l10n.t("setup-next"), ButtonKind::Primary);
        next.place(nav.split_right(nav_w).0, t);
        let mut finish = Button::new(l10n.t("setup-finish"), ButtonKind::Primary);
        finish.place(nav.split_right(nav_w).0, t);
        let count = Rect { x: nav.x + nav_w, w: nav.w - 2 * nav_w, ..nav };
        let body = body_rect(t, screen);
        let layout = LayoutView::embedded(t, screen, body, &settings.page_layout, &settings.typography, l10n);

        // Welcome: globe language selector top-right; Start + Skip setup stacked
        // in portrait (capture compat) or side-by-side at nav.y in landscape.
        let landscape = screen.w > screen.h;
        let lang_w = t.mm(34.0).min(content.w);
        let mut language = Button::new(l10n.name(), ButtonKind::Secondary).with_icon(Icon::Globe);
        language.place(Rect::new(screen.right() - t.margin - lang_w, screen.y + t.margin, lang_w, t.button_h), t);

        let mut skip_setup = Button::new(l10n.t("setup-skip-setup"), ButtonKind::Secondary);
        let mut start = Button::new(l10n.t("setup-start"), ButtonKind::Primary);
        if landscape {
            let w = content.w.min(t.mm(110.0));
            let x = content.x + (content.w - w) / 2;
            let gap = t.mm(3.0);
            let bw = (w - gap) / 2;
            skip_setup.place(Rect::new(x, nav.y, bw, t.button_h), t);
            start.place(Rect::new(x + w - bw, nav.y, bw, t.button_h), t);
        } else {
            let w = content.w.min(t.mm(80.0));
            let x = content.x + (content.w - w) / 2;
            skip_setup.place(Rect::new(x, nav.y, w, t.button_h), t);
            start.place(Rect::new(x, nav.y - t.mm(3.0) - t.button_h, w, t.button_h), t);
        }

        // Turning pages: the sketch below the zones in portrait, with the
        // caption and the corner switch under it; on the left in landscape.
        let (left, right) = if landscape {
            let gap = t.mm(10.0);
            let w = (body.w - gap) / 2;
            (Rect { w, ..body }, Rect { x: body.right() - w, w, ..body })
        } else {
            (body, body)
        };
        let selected = TapZones::ALL.iter().position(|&z| z == settings.tap_zones).unwrap_or(0);
        let mut zones = Segmented::new(
            [l10n.t("zones-standard"), l10n.t("zones-left-handed"), l10n.t("zones-halves")]
                .into_iter()
                .map(|s| Segment::Text(s.into_owned()))
                .collect(),
            selected,
        );
        // The page title names them: no section label above the zones.
        zones.place(Rect::new(right.x, right.y, right.w, t.button_h));
        let (sketch_area, caption, switches_top) = if landscape {
            let caption = Rect::new(right.x, zones.rect().bottom() + t.mm(4.0), right.w, t.mm(10.0));
            (left, caption, caption.bottom() + t.mm(4.0))
        } else {
            // The switch row: a label line and a note.
            let switches_top = body.bottom() - t.mm(14.0);
            let caption = Rect::new(body.x, switches_top - t.mm(12.0), body.w, t.mm(10.0));
            let top = zones.rect().bottom() + t.mm(5.0);
            (Rect::new(body.x, top, body.w, caption.y - t.mm(2.0) - top), caption, switches_top)
        };
        // Shaped like the screen, as large as fits, centred.
        let h = sketch_area.h.min(sketch_area.w * screen.h / screen.w.max(1)).max(0);
        let w = h * screen.w / screen.h.max(1);
        let sketch = Rect::new(sketch_area.x + (sketch_area.w - w) / 2, sketch_area.y, w, h);
        let switches = Rect { y: switches_top, h: body.bottom() - switches_top, ..right };
        let mut corner = Toggle::new(settings.bookmark_corner);
        corner.place(switches.right(), switches.y + t.mm(4.0), t);
        let mut auto_check = Toggle::new(settings.check_updates);
        auto_check.place(body.right(), body.y, t);

        // Library: the intro, the rows with a line of status under them
        // (and Wi-Fi transfer when there are no books), a pager, and the
        // add button at the bottom.
        let intro = Rect::new(body.x, body.y, body.w, t.mm(12.0));
        let mut add_folder = Button::new(l10n.t("setup-add-folder"), ButtonKind::Secondary);
        add_folder.place(Rect::new(body.x, body.bottom() - t.button_h, body.w, t.button_h), t);
        let pager = Rect::new(body.x, add_folder.rect().y - t.mm(13.0), body.w, t.mm(11.0));
        let list_top = intro.bottom() + t.mm(2.0);
        let list_rect = Rect::new(body.x, list_top, body.w, pager.y - list_top);
        // Wi-Fi transfer goes under the status line while there are no books.
        let mut folders = FolderChoice::new(t, store.clone(), waker.clone(), true, l10n);
        folders.place(list_rect, pager, t.mm(2.0) + t.button_h, t);
        let transfer = Button::new(l10n.t("wifi-transfer"), ButtonKind::Primary).with_icon(Icon::Transfer);
        // From KOReader: at the bottom of the body, or of its left column in
        // landscape (the text takes the right one).
        let mut import = Button::new(l10n.t("ko-import-action"), ButtonKind::Primary);
        let import_w = if landscape { (body.w - t.mm(6.0)) / 3 } else { body.w };
        import.place(Rect { w: import_w, ..add_folder.rect() }, t);

        let mut this = Self {
            store,
            waker,
            l10n,
            screen,
            pages,
            page: 0,
            untested,
            top,
            skip,
            back,
            next,
            count,
            body,
            language,
            lang_menu: None,
            start,
            skip_setup,
            folders,
            intro,
            transfer,
            add_folder,
            zones,
            sketch,
            sketch_press: Press::default(),
            tried: None,
            caption,
            corner,
            switches,
            layout,
            sample_toc: sample_toc(),
            library,
            open: None,
            flow: None,
            flow_folders: Vec::new(),
            import,
            auto_check,
            finish,
        };
        this.go(0);
        this
    }

    /// Setup rebuilt after the display turned, on the page it showed.
    pub fn resume(t: &Theme, screen: Rect, store: Store, waker: Waker, state: &SetupResume) -> Self {
        let l10n = store.l10n();
        let mut this = Self::build(t, screen, store, waker, state.untested, state.koreader, l10n);
        this.go(state.page);
        this
    }

    fn current(&self) -> Page {
        self.pages[self.page]
    }

    fn go(&mut self, page: usize) {
        self.page = page.min(self.pages.len() - 1);
        self.top.title = self.current().title(self.l10n).into_owned();
        self.tried = None;
        self.sync_koreader();
    }

    fn save(&self, cx: &mut EventCx, what_key: &str, change: impl FnOnce(&mut Settings)) -> bool {
        match self.store.update_settings(change) {
            Ok(_) => true,
            Err(e) => {
                log::error!("saving {what_key}: {e:#}");
                let msg = cx.l10n.fmt("settings-save-failed", &[("what", cx.l10n.t(what_key).into())]);
                cx.toast(msg, None);
                false
            }
        }
    }

    /// Skip, Skip setup or Start reading: setup is done.
    fn finish(&mut self, cx: &mut EventCx) -> Action {
        self.folders.save(cx);
        if !self.store.settings().setup_done {
            self.save(cx, "settings-what-settings", |s| s.setup_done = true);
        }
        Action::Pop
    }

    fn corner_px(&self, t: &Theme) -> Option<i32> {
        self.corner.on.then(|| t.mm(BOOKMARK_CORNER_MM) * self.sketch.w / self.screen.w.max(1))
    }

    fn draw_welcome(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let subtitle = l10n.t("setup-welcome-subtitle");
        let untested = self.untested.then(|| {
            let model = self.store.model_name().unwrap_or_else(|| crate::platform::device_name().to_owned());
            l10n.fmt("untested-message", &[("model", model.into())])
        });
        let layout = welcome_layout(
            t,
            self.screen,
            cx.text,
            self.language.rect().bottom(),
            self.start.rect().y,
            &subtitle,
            untested.as_deref(),
        );
        cx.icon(Icon::BookOpen, layout.icon, t.icon, crate::ui::theme::INK);
        cx.line("Verso", t.title, layout.title, HAlign::Center);
        cx.paragraph(&subtitle, t.body, layout.subtitle, HAlign::Center);
        if let (Some(rect), Some(note)) = (layout.note, untested.as_deref()) {
            cx.paragraph(note, t.small.gray(INK2), rect, HAlign::Center);
        }
        self.language.draw(cx);
        self.start.draw(cx);
        self.skip_setup.draw(cx);
        if let Some(menu) = &self.lang_menu {
            menu.draw(cx);
        }
    }

    // ---- Library ----

    fn draw_library(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let intro = cx.l10n.t("setup-library-intro");
        cx.paragraph(&intro, t.body, self.intro, HAlign::Left);
        self.folders.draw(cx);
        if self.folders.no_books() {
            let status = self.folders.status_rect(t);
            let w = status.w.min(t.mm(70.0));
            self.transfer.place(Rect::new(status.x, status.bottom() + t.mm(2.0), w, t.button_h), t);
            self.transfer.draw(cx);
        }
        self.add_folder.enabled = !Store::library_folders_overridden();
        self.add_folder.draw(cx);
    }

    fn library_gesture(&mut self, g: &Gesture, cx: &mut EventCx) -> Action {
        if self.folders.on_gesture(g, cx) {
            return Action::None;
        }
        if self.folders.no_books() && self.transfer.on_gesture(g) {
            self.folders.save(cx);
            return Action::Push(Box::new(TransferScreen::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.waker.clone(),
            )));
        }
        if self.add_folder.on_gesture(g) {
            self.folders.save(cx);
            return Action::Push(Box::new(FolderPicker::new(
                cx.theme,
                self.screen,
                self.store.clone(),
                self.folders.folders().to_vec(),
                cx.l10n,
            )));
        }
        Action::None
    }

    fn draw_turning(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        self.zones.draw(cx);
        let zones = TapZones::ALL[self.zones.selected];
        draw_zones(cx, self.sketch, zones, self.corner_px(t), self.tried);
        let key = match self.tried {
            None if self.screen.w > self.screen.h => "setup-turning-hint-landscape",
            None => "setup-turning-hint-portrait",
            Some(Zone::Back) => "setup-zone-back",
            Some(Zone::Forward) => "setup-zone-next",
            Some(Zone::Menu) => "setup-zone-menu",
            Some(Zone::Bookmark) => "setup-zone-bookmark",
        };
        cx.paragraph(&l10n.t(key), t.small.gray(INK2), self.caption, HAlign::Left);
        let s = self.switches;
        let corner_label = l10n.t("zones-corner");
        let corner_note = l10n.t("setup-corner-note");
        switch_row(cx, &mut self.corner, (&corner_label, &corner_note), s.x, s.y, s.w);
    }

    fn draw_ready(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let c = self.body;
        let mut y = c.y;
        let text_x = c.x + t.icon + t.mm(4.0);
        let text_w = c.right() - text_x;
        // Each icon centred on its text's first line.
        let line_h = cx.text.measure("Tap", t.body, None).1.ceil() as i32;
        for (icon, text) in gestures(l10n) {
            let h = (cx.text.measure(&text, t.body, Some(text_w as f32)).1.ceil() as i32).max(t.icon);
            cx.icon(icon, Rect::new(c.x, y, t.icon, line_h), t.icon, crate::ui::theme::INK);
            cx.paragraph(&text, t.body, Rect::new(text_x, y, text_w, h), HAlign::Left);
            y += h + t.mm(5.0);
        }
        y += t.mm(3.0);
        let hours = CHECK_EVERY / 3600;
        let every = l10n.fmt("setup-updates-every", &[("hours", hours.into())]);
        let updates_label = l10n.t("updates-auto-check");
        y = switch_row(cx, &mut self.auto_check, (&updates_label, &every), c.x, y, c.w);
        cx.paragraph(&l10n.t("setup-ready-rerun"), t.small.gray(INK2), Rect::new(c.x, y, c.w, t.mm(6.0)), HAlign::Left);
    }

    // ---- From KOReader ----

    /// Hands the chosen folders to the library and, on the page, starts the
    /// KOReader scan once the library scanned them. A preview for other
    /// folders (the user went back and changed them) starts again.
    fn sync_koreader(&mut self) {
        let Some(library) = &self.library else { return };
        let folders = self.store.library_folders();
        library.set_roots(folders.clone());
        if self.current() != Page::Koreader {
            return;
        }
        if self.flow.as_ref().is_some_and(|f| !f.importing()) && self.flow_folders != folders {
            self.flow = None;
        }
        if self.flow.is_none() && (library.scanned().as_ref() == Some(&folders) || library.paused()) {
            self.flow = Some(Flow::scan(self.store.clone(), self.waker.clone(), self.open.clone()));
            self.flow_folders = folders;
        }
    }

    fn importing(&self) -> bool {
        self.flow.as_ref().is_some_and(Flow::importing)
    }

    fn sync_nav_enabled(&mut self) {
        let enabled = !self.importing();
        self.skip.enabled = enabled;
        self.back.enabled = enabled;
        self.next.enabled = enabled;
    }

    /// From KOReader's intro, and the area for the import's text under it.
    /// In landscape the intro and *Import* share the left column.
    fn koreader_areas(&self, text: &mut TextRenderer, t: &Theme, l10n: L10n) -> (Rect, Rect) {
        let c = self.body;
        let w = self.import.rect().w;
        let h = text.measure(&koreader_intro(l10n), t.body, Some(w as f32)).1.ceil() as i32;
        let intro = Rect { w, h, ..c };
        if w < c.w {
            // No button under the text: it may run to just above Back / Next.
            let x = c.x + w + t.mm(6.0);
            return (intro, Rect { x, w: c.right() - x, h: self.back.rect().y - t.mm(2.0) - c.y, ..c });
        }
        let y = c.y + h + t.mm(6.0);
        (intro, Rect::new(c.x, y, c.w, self.import.rect().y - t.mm(3.0) - y))
    }

    fn draw_koreader(&mut self, cx: &mut DrawCx) {
        let t = cx.theme;
        let l10n = cx.l10n;
        let (intro, text) = self.koreader_areas(cx.text, t, l10n);
        cx.paragraph(&koreader_intro(l10n), t.body, intro, HAlign::Left);
        match &self.flow {
            None => koreader_import::draw_text(cx, &l10n.t("setup-waiting-library"), "", text),
            Some(flow) => {
                let (main, note) = flow.text(l10n);
                koreader_import::draw_text(cx, &main, &note, text);
            }
        }
        if self.flow.as_ref().is_some_and(Flow::importable) {
            self.import.draw(cx);
        }
    }

    fn koreader_gesture(&mut self, g: &Gesture) {
        if let Some(flow) = &mut self.flow
            && flow.importable()
            && self.import.on_gesture(g)
        {
            flow.import();
            self.sync_nav_enabled();
        }
    }

    /// Your page: the editor takes the gesture; a change is saved at once.
    fn layout_gesture(&mut self, g: &Gesture, cx: &mut EventCx) {
        self.layout.on_gesture(g, cx.theme, &sample_data(&self.sample_toc, cx.l10n));
        let layout = self.layout.layout.clone();
        let saved = self.store.settings().page_layout;
        if layout != saved && !self.save(cx, "settings-what-page-layout", |s| s.page_layout = layout) {
            self.layout.reset(&saved);
        }
    }

    fn turning_gesture(&mut self, g: &Gesture, cx: &mut EventCx) {
        if let Some(i) = self.zones.on_gesture(g) {
            if self.save(cx, "settings-what-tap-zones", |s| s.tap_zones = TapZones::ALL[i]) {
                self.tried = None;
            } else {
                let current = self.store.settings().tap_zones;
                self.zones.selected = TapZones::ALL.iter().position(|&z| z == current).unwrap_or(0);
            }
        }
        if let Some(on) = self.corner.on_gesture(g)
            && !self.save(cx, "settings-what-corner-tap", |s| s.bookmark_corner = on)
        {
            self.corner.on = !on;
        }
        if let Some(PressEvent::Tap) = self.sketch_press.on_gesture(g, self.sketch) {
            let inner = self.sketch.inset(cx.theme.border);
            let zones = TapZones::ALL[self.zones.selected];
            self.tried = Some(tap_zone(inner, g.pos(), zones, self.corner_px(cx.theme), false));
        }
    }
}

impl Screen for SetupScreen {
    fn allows_top_drawer(&self) -> bool {
        true
    }

    /// Takes the folders the walk found and saves the ticked ones when it
    /// ends; follows the library scan and the KOReader import.
    fn on_background(&mut self, cx: &mut EventCx) {
        let waiting = self.flow.is_none();
        self.sync_koreader();
        let (moved, _) = self.flow.as_mut().map_or((false, None), |f| f.on_background(cx.l10n));
        self.sync_nav_enabled();
        if self.current() == Page::Koreader && (moved || waiting != self.flow.is_none()) {
            cx.redraw();
        }
        if self.folders.on_background(cx) && self.current() == Page::Library {
            cx.redraw();
        }
    }

    /// Back from the folder picker or Wi-Fi transfer: count again.
    fn on_return(&mut self, cx: &mut EventCx) {
        self.folders.reload(cx.theme);
        cx.redraw();
    }

    /// Scripted screenshots wait for the walk, and on From KOReader for the
    /// library scan and the KOReader scan.
    fn busy(&self) -> bool {
        let koreader = self.current() == Page::Koreader && self.flow.as_ref().is_none_or(Flow::busy);
        self.folders.busy() || koreader
    }

    fn relayout_state(&self, state: &mut RelayoutState) {
        let koreader = self.library.is_some();
        state.setup = Some(SetupResume { page: self.page, untested: self.untested, koreader });
    }

    /// Not during the KOReader import, which a rebuild would cancel, or
    /// with the slot picker open on Your page.
    fn can_auto_turn(&self) -> bool {
        !self.importing() && !self.layout.picker_open()
    }

    fn draw(&mut self, cx: &mut DrawCx) {
        let page = self.current();
        if page == Page::Welcome {
            self.draw_welcome(cx);
            return;
        }
        self.sync_nav_enabled();
        self.top.draw(cx);
        if page != Page::Ready {
            self.skip.draw(cx);
        }
        match page {
            Page::Welcome => {}
            Page::Library => self.draw_library(cx),
            Page::Turning => self.draw_turning(cx),
            // Below: its slot picker opens over the buttons.
            Page::Layout => {}
            Page::Koreader => self.draw_koreader(cx),
            Page::Ready => self.draw_ready(cx),
        }
        self.back.draw(cx);
        let count =
            cx.l10n.fmt("setup-page-count", &[("current", (self.page + 1).into()), ("total", self.pages.len().into())]);
        cx.line(&count, cx.theme.small.gray(INK2), self.count, HAlign::Center);
        if page == Page::Ready {
            self.finish.draw(cx)
        } else {
            self.next.draw(cx)
        }
        if page == Page::Layout {
            self.layout.draw(cx, &sample_data(&self.sample_toc, cx.l10n));
        }
    }

    fn on_key(&mut self, key: crate::platform::KeyAction, cx: &mut EventCx) -> Action {
        if self.current() == Page::Library && self.folders.on_key(key) {
            cx.redraw();
        }
        Action::None
    }

    fn on_gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let before = self.visual_state();
        let action = self.gesture(g, cx);
        if !matches!(g, Gesture::Move(_)) || !matches!(action, Action::None) || self.visual_state() != before {
            cx.redraw();
        }
        action
    }
}

impl SetupScreen {
    /// What shows pressed, picked or open on the page shown: the language
    /// menu, the navigation and page buttons, the folder switches, the
    /// tap zones and sketch, the layout editor and the import button.
    #[allow(clippy::type_complexity)]
    fn visual_state(
        &self,
    ) -> (
        usize,
        Option<(Option<usize>, usize, Option<usize>)>,
        [bool; 7],
        ((usize, Option<usize>, bool), (usize, usize, bool, bool, bool)),
        bool,
        bool,
        usize,
        bool,
        bool,
        (
            Option<(usize, usize, Option<usize>)>,
            bool,
            Option<(usize, usize)>,
            bool,
            crate::page_layout::PageLayout,
            Vec<Option<crate::ui::widgets::Step>>,
        ),
        bool,
        bool,
    ) {
        (
            self.page,
            self.lang_menu.as_ref().map(|m| m.visual_state()),
            [
                self.language.is_pressed(),
                self.start.is_pressed(),
                self.skip_setup.is_pressed(),
                self.skip.is_pressed(),
                self.back.is_pressed(),
                self.next.is_pressed(),
                self.finish.is_pressed(),
            ],
            self.folders.visual_state(),
            self.transfer.is_pressed(),
            self.add_folder.is_pressed(),
            self.zones.visual_state(),
            self.sketch_press.is_down(),
            self.corner.on,
            self.layout.visual_state(),
            self.import.is_pressed(),
            self.auto_check.on,
        )
    }

    fn gesture(&mut self, g: Gesture, cx: &mut EventCx) -> Action {
        let page = self.current();
        if page == Page::Welcome {
            if let Some(menu) = &mut self.lang_menu {
                match menu.on_gesture(&g, cx.theme) {
                    Some(MenuEvent::Chosen(i)) => {
                        self.lang_menu = None;
                        if let Some(&loc) = i18n::locales().get(i)
                            && loc != self.l10n
                            && self.save(cx, "settings-what-language", |s| s.set_language(loc.code()))
                        {
                            return Action::Language;
                        }
                    }
                    Some(MenuEvent::Dismissed | MenuEvent::Switched(_) | MenuEvent::Paged) => self.lang_menu = None,
                    None => {}
                }
                return Action::None;
            }
            if self.language.on_gesture(&g) {
                let items = i18n::locales().iter().map(|loc| (None, loc.name().to_owned())).collect();
                let r = self.language.rect();
                let mut menu = PopupMenu::open(items, Point::new(r.x + r.w / 2, r.bottom()), self.screen, cx.theme);
                let selected = i18n::locales().iter().position(|&loc| loc == self.l10n);
                menu.set_checked(selected);
                self.lang_menu = Some(menu);
                return Action::None;
            }
            if self.start.on_gesture(&g) {
                self.go(self.page + 1);
            }
            if self.skip_setup.on_gesture(&g) {
                return self.finish(cx);
            }
            return Action::None;
        }
        // Nothing leaves the page while the import writes (it takes seconds).
        if self.importing() {
            return Action::None;
        }
        // An open slot picker takes every gesture, also over the buttons.
        if page == Page::Layout && self.layout.picker_open() {
            self.layout_gesture(&g, cx);
            return Action::None;
        }
        if page != Page::Ready && self.skip.on_gesture(&g) {
            return self.finish(cx);
        }
        if self.back.on_gesture(&g) {
            self.go(self.page.saturating_sub(1));
            return Action::None;
        }
        if page == Page::Ready {
            if self.finish.on_gesture(&g) {
                return self.finish(cx);
            }
            if let Some(on) = self.auto_check.on_gesture(&g)
                && !self.save(cx, "settings-what-update-checks", |s| s.check_updates = on)
            {
                self.auto_check.on = !on;
            }
            return Action::None;
        }
        if self.next.on_gesture(&g) {
            self.go(self.page + 1);
            return Action::None;
        }
        match page {
            Page::Library => return self.library_gesture(&g, cx),
            Page::Turning => self.turning_gesture(&g, cx),
            Page::Layout => self.layout_gesture(&g, cx),
            Page::Koreader => self.koreader_gesture(&g),
            _ => {}
        }
        Action::None
    }
}

/// Welcome (plain and untested), From KOReader with the fullest preview,
/// and Library status notes, for `screens/fit_tests.rs`.
#[cfg(test)]
pub(super) fn fit_samples(t: &Theme, screen: Rect, text: &mut TextRenderer, l10n: L10n) -> Vec<crate::ui::fit::Parts> {
    use crate::library::discovery::COUNT_CAP;
    use crate::screens::folder_choice;
    use crate::ui::fit::{Parts, text_h};
    let store = Store::at(std::env::temp_dir().join("verso-setup-fit"))
        .with_model_name("Kindle Paperwhite Signature Edition (2024)".into());
    let s = SetupScreen::build(t, screen, store.clone(), Waker::new(|| {}), false, false, l10n);
    let subtitle = l10n.t("setup-welcome-subtitle");
    let model = store.model_name().unwrap_or_else(|| crate::platform::device_name().to_owned());
    let untested_msg = l10n.fmt("untested-message", &[("model", model.into())]);
    let mut samples = Vec::new();
    for (name, note) in [("Setup: Welcome", None), ("Setup: Welcome (untested)", Some(untested_msg.as_str()))] {
        let wl = welcome_layout(t, screen, text, s.language.rect().bottom(), s.start.rect().y, &subtitle, note);
        let mut parts = Parts::new(name, screen, [s.language.rect(), s.start.rect(), s.skip_setup.rect()])
            .body(wl.icon, t.icon)
            .body(wl.title, text_h(text, "Verso", t.title, wl.title.w))
            .body(wl.subtitle, text_h(text, &subtitle, t.body, wl.subtitle.w));
        if let (Some(r), Some(n)) = (wl.note, note) {
            parts = parts.body(r, text_h(text, n, t.small, r.w));
        }
        samples.push(parts);
    }
    let (_, area) = s.koreader_areas(text, t, l10n);
    let (main, note) = koreader_import::fullest_text(l10n);
    let needed = text_h(text, &main, t.body, area.w) + t.mm(3.0) + text_h(text, &note, t.small, area.w);
    let buttons = [s.import.rect(), s.back.rect(), s.next.rect(), s.skip.rect()];
    // The longest statuses under the Library page's rows, from the top.
    let status = s.folders.status_rect(t);
    let status = Rect { y: status.y - t.mm(3.0), ..status };
    let loose = folder_choice::loose_text(COUNT_CAP, l10n);
    samples.extend([
        Parts::new("Setup: From KOReader", screen, buttons).body(area, needed),
        Parts::new("Setup: no books", screen, [])
            .body(status, text_h(text, &folder_choice::no_books_text(l10n), t.small, status.w)),
        Parts::new("Setup: loose books", screen, []).body(status, text_h(text, &loose, t.small, status.w)),
    ]);
    samples
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point;
    use std::path::Path;
    use std::time::Instant;

    const SCREEN: Rect = Rect { x: 0, y: 0, w: 1272, h: 1696 };

    fn setup(store: &Store) -> (SetupScreen, Theme) {
        let t = Theme::for_dpi(300);
        (SetupScreen::new(&t, SCREEN, store.clone(), Waker::new(|| {}), false), t)
    }

    fn draw(s: &mut SetupScreen, t: &Theme) {
        use crate::gfx::{Canvas, IconRenderer, TextRenderer};
        let (mut canvas, mut text, mut icons) =
            (Canvas::new(SCREEN.w as u32, SCREEN.h as u32), TextRenderer::new(), IconRenderer::default());
        s.draw(&mut DrawCx::english(&mut canvas, &mut text, &mut icons, t, &mut vec![]));
    }

    fn with_cx<R>(t: &Theme, f: impl FnOnce(&mut EventCx) -> R) -> R {
        let mut cx = EventCx {
            theme: t,
            screen: SCREEN,
            now: Instant::now(),
            battery: None,
            toast: &mut None,
            forced: &mut vec![],
            needs_redraw: &mut false,
            swipe: &mut None,
            dark: false,
            l10n: L10n::default(),
        };
        f(&mut cx)
    }

    /// Draws (which places the switches), then taps the middle of \`rect\`.
    fn tap(s: &mut SetupScreen, t: &Theme, rect: impl Fn(&SetupScreen) -> Rect) -> Action {
        draw(s, t);
        let p = rect(s).center();
        let p = Point::new(p.x, p.y);
        with_cx(t, |cx| {
            s.on_gesture(Gesture::Down(p), cx);
            s.on_gesture(Gesture::Tap(p), cx)
        })
    }

    #[test]
    fn choices_save_at_once_and_only_finishing_ends_setup() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        assert!(due(&store.settings()));
        let (mut s, t) = setup(&store);
        tap(&mut s, &t, |s| s.start.rect());
        assert_eq!(s.current(), Page::Library);
        tap(&mut s, &t, |s| s.next.rect());
        assert_eq!(s.current(), Page::Turning);
        tap(&mut s, &t, |s| s.zones.rect().columns(3, 0)[2]);
        tap(&mut s, &t, |s| s.corner.rect());
        tap(&mut s, &t, |s| s.next.rect());
        assert_eq!(s.current(), Page::Layout);
        tap(&mut s, &t, |s| s.next.rect());
        tap(&mut s, &t, |s| s.auto_check.rect());
        let settings = store.settings();
        assert_eq!(
            (settings.tap_zones, settings.bookmark_corner, settings.check_updates),
            (TapZones::Halves, false, false),
            "saved before setup ends"
        );
        // Quitting midway: setup shows again next time.
        s.on_quit()?;
        assert!(due(&store.settings()));
        assert!(matches!(tap(&mut s, &t, |s| s.finish.rect()), Action::Pop));
        assert!(!due(&store.settings()), "Ready ends setup");

        // Skip setup on Welcome, and Skip on a later page, end it too.
        for page in [0, 1] {
            let mut settings = store.settings();
            settings.setup_done = false;
            store.save_settings(&settings)?;
            let (mut s, t) = setup(&store);
            s.go(page);
            let action = tap(&mut s, &t, |s| if page == 0 { s.skip_setup.rect() } else { s.skip.rect() });
            assert!(matches!(action, Action::Pop) && !due(&store.settings()), "page {page}");
        }
        Ok(())
    }

    #[test]
    fn run_again_shows_current_values_and_stays_done() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let mut settings = store.settings();
        (settings.setup_done, settings.tap_zones, settings.bookmark_corner, settings.check_updates) =
            (true, TapZones::Mirrored, false, false);
        store.save_settings(&settings)?;
        let (mut s, t) = setup(&store);
        assert_eq!((s.zones.selected, s.corner.on, s.auto_check.on), (1, false, false));
        s.go(4);
        assert!(matches!(tap(&mut s, &t, |s| s.back.rect()), Action::None));
        assert!(matches!(tap(&mut s, &t, |s| s.skip.rect()), Action::Pop));
        assert!(store.settings().setup_done);
        Ok(())
    }

    #[test]
    fn your_page_saves_each_change_and_its_picker_takes_every_tap() -> anyhow::Result<()> {
        use crate::page_layout::BarItem;
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let (mut s, t) = setup(&store);
        s.go(3);
        assert_eq!(s.current(), Page::Layout);
        tap(&mut s, &t, |s| s.layout.bar_toggle(0));
        assert!(store.settings().page_layout.top.on, "saved at once");
        // The top bar's empty centre slot opens the picker; a tap on Next
        // while it is open only closes it.
        tap(&mut s, &t, |s| s.layout.slot(&t, 0, 1));
        assert!(s.layout.picker_open());
        tap(&mut s, &t, |s| s.next.rect());
        assert!(!s.layout.picker_open() && s.current() == Page::Layout);
        tap(&mut s, &t, |s| s.layout.slot(&t, 0, 1));
        tap(&mut s, &t, |s| s.layout.picker_item(&t, BarItem::Author));
        assert_eq!(store.settings().page_layout.top.slots[1], Some(BarItem::Author));
        Ok(())
    }

    #[test]
    fn from_koreader_shows_with_koreader_and_waits_for_the_chosen_folders() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let t = Theme::for_dpi(300);
        let store = Store::at(dir.path().join("data"));
        let without = SetupScreen::build(&t, SCREEN, store.clone(), Waker::new(|| {}), false, false, L10n::default());
        assert_eq!(without.pages.len(), 5, "no KOReader, no page");

        // A book in each folder; only the second has KOReader progress.
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let (first, second) = (dir.path().join("us/First"), dir.path().join("us/Second"));
        for (folder, name) in [(&first, "library2.epub"), (&second, "library3.epub")] {
            std::fs::create_dir_all(folder)?;
            std::fs::copy(fixtures.join(name), folder.join(name))?;
        }
        let sidecar = crate::koreader::metadata_path(&second.join("library3.epub")).unwrap();
        std::fs::create_dir_all(sidecar.parent().unwrap())?;
        std::fs::write(&sidecar, "return { last_xpointer = '/k', percent_finished = 0.5 }")?;
        store.save_library_folders(vec![first.clone()])?;

        let mut s = SetupScreen::build(&t, SCREEN, store.clone(), Waker::new(|| {}), false, true, L10n::default());
        assert_eq!(s.pages[4], Page::Koreader);
        // The Library page added the second folder.
        store.save_library_folders(vec![first, second])?;
        s.go(4);
        assert!(s.flow.is_none() && s.busy(), "waits for the library scan");
        let started = Instant::now();
        while s.flow.as_ref().is_none_or(|f| f.preview().is_none()) {
            assert!(started.elapsed().as_secs() < 20, "no preview");
            std::thread::sleep(std::time::Duration::from_millis(10));
            with_cx(&t, |cx| s.on_background(cx));
        }
        let preview = s.flow.as_ref().and_then(Flow::preview).unwrap();
        assert_eq!(preview.not_started, 1, "the second folder's book is in the scan");

        // Starting the import disables Skip, Back and Next until it finishes.
        assert!(s.skip.enabled && s.back.enabled && s.next.enabled);
        tap(&mut s, &t, |s| s.import.rect());
        assert!(s.importing());
        assert!(!s.skip.enabled && !s.back.enabled && !s.next.enabled);
        assert!(matches!(tap(&mut s, &t, |s| s.skip.rect()), Action::None));
        assert!(matches!(tap(&mut s, &t, |s| s.back.rect()), Action::None));
        assert!(matches!(tap(&mut s, &t, |s| s.next.rect()), Action::None));
        assert_eq!(s.current(), Page::Koreader);

        let started = Instant::now();
        while s.importing() {
            assert!(started.elapsed().as_secs() < 20, "import did not finish");
            std::thread::sleep(std::time::Duration::from_millis(10));
            with_cx(&t, |cx| s.on_background(cx));
        }
        assert!(s.skip.enabled && s.back.enabled && s.next.enabled);
        tap(&mut s, &t, |s| s.next.rect());
        assert_eq!(s.current(), Page::Ready);
        Ok(())
    }

    #[test]
    fn welcome_takes_the_untested_notice_and_marks_it_seen() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let model =
            DeviceModel { name: "Kindle X".into(), key: "Kindle X".into(), untested: true, ..Default::default() };
        assert!(take_untested(&store, &model));
        assert!(!untested::due(&store.settings(), &model), "no notice after setup");
        assert!(!take_untested(&store, &model));
        let tested = DeviceModel { untested: false, ..model };
        assert!(!take_untested(&store, &tested));
        Ok(())
    }

    #[test]
    fn welcome_language_picker_saves_and_requests_rebuild() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store::at(dir.path().to_path_buf());
        let t = Theme::for_dpi(167);
        let mut s = SetupScreen::build(
            &t,
            Rect::new(0, 0, 600, 800),
            store.clone(),
            Waker::new(|| {}),
            false,
            false,
            L10n::default(),
        );
        assert!(matches!(tap(&mut s, &t, |s| s.language.rect()), Action::None));
        let ru_index = i18n::locales().iter().position(|l| l.code() == "ru").unwrap();
        let ru_rect = s.lang_menu.as_ref().unwrap().item_rects(&t)[ru_index];
        let action = tap(&mut s, &t, |_| ru_rect);
        assert!(matches!(action, Action::Language));
        assert_eq!(store.settings().language, "ru");
        assert!(
            store.settings().keyboard_layouts.contains(&crate::ui::widgets::KeyboardLayout::Ru),
            "and its keyboard"
        );
        Ok(())
    }

    #[test]
    fn welcome_layout_fits_across_locales_and_orientations() {
        let mut text = crate::gfx::TextRenderer::new();
        let store = Store::at(std::env::temp_dir().join("verso-setup-welcome-fit"))
            .with_model_name("Kindle Paperwhite Signature Edition (2024)".into());
        let model = store.model_name().unwrap_or_default();
        for &l10n in i18n::locales() {
            let subtitle = l10n.t("setup-welcome-subtitle");
            let note = l10n.fmt("untested-message", &[("model", model.clone().into())]);
            for (dpi, w, h) in [(167, 600, 800), (167, 800, 600), (300, 1272, 1696), (300, 1696, 1272)] {
                let t = Theme::for_dpi(dpi);
                let screen = Rect::new(0, 0, w, h);
                let s = SetupScreen::build(&t, screen, store.clone(), Waker::new(|| {}), false, false, l10n);
                let lang = s.language.rect();
                let start = s.start.rect();
                let skip = s.skip_setup.rect();
                assert!(lang.x >= t.margin && lang.right() <= screen.right() - t.margin);
                assert!(start.intersect(&skip).is_none());
                for note in [None, Some(note.as_str())] {
                    let wl = welcome_layout(&t, screen, &mut text, lang.bottom(), start.y, &subtitle, note);
                    assert!(wl.icon.y >= lang.bottom());
                    assert!(wl.title.y >= wl.icon.bottom());
                    assert!(wl.subtitle.y >= wl.title.bottom());
                    let content_bottom = wl.note.map_or(wl.subtitle.bottom(), |r| {
                        assert!(r.y >= wl.subtitle.bottom());
                        r.bottom()
                    });
                    assert!(content_bottom <= start.y && content_bottom <= skip.y);
                }
            }
        }
    }
}
